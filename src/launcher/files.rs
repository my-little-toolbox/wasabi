//! Fichiers du menu des applications, aux emplacements d'`install.sh` :
//! lecture, ajout, retrait. Lance aussi les outils qui préviennent le bureau :
//! hors du fil de l'interface.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use super::{Entry, Status, default_app, entry, xfce};
use crate::fs::conf::{read_optional, remove_if_exists, write_config};
use crate::fs::path;

const DESKTOP_ID: &str = "wasabi.desktop";
const ICON: &str = include_str!("../../assets/icons/app.svg");
const METAINFO: &str = include_str!("../../packaging/linux/wasabi.metainfo.xml");

pub struct Places {
    /// `~/.local/share`.
    data: PathBuf,
    /// Dossiers de données du système, où un lanceur a pu être installé.
    system: Vec<PathBuf>,
    /// `~/.config/mimeapps.list`.
    mimeapps: PathBuf,
    /// `~/.config/xfce4/helpers.rc`.
    xfce_choices: PathBuf,
    /// Le bureau est XFCE.
    xfce: bool,
}

impl Places {
    pub fn of_user() -> Option<Self> {
        let config = path::xdg_config_home()?;
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        Some(Self {
            data: path::xdg_data_home()?,
            system: path::xdg_data_dirs(),
            mimeapps: config.join("mimeapps.list"),
            xfce_choices: config.join("xfce4/helpers.rc"),
            xfce: desktop.split(':').any(|d| d.eq_ignore_ascii_case("xfce")),
        })
    }

    fn desktop(&self) -> PathBuf {
        desktop_in(&self.data)
    }

    fn icon(&self) -> PathBuf {
        self.data.join("icons/hicolor/scalable/apps/wasabi.svg")
    }

    fn metainfo(&self) -> PathBuf {
        self.data.join("metainfo/wasabi.metainfo.xml")
    }

    pub fn status(&self, appimage: &Path) -> io::Result<Status> {
        let mut text = read(&self.desktop())?;
        for dir in &self.system {
            // Celui de l'utilisateur cache ceux du système.
            text = text.or(read(&desktop_in(dir)).unwrap_or_default());
        }
        let entry = match text {
            None => Entry::Absent,
            Some(text) => {
                let program = entry::program(&text).unwrap_or_default();
                if !entry::is_ours(&text) {
                    Entry::Foreign(program)
                } else if same_file(Path::new(&program), appimage) {
                    Entry::Ours
                } else {
                    Entry::OtherAppImage(program)
                }
            }
        };
        let mimeapps = read(&self.mimeapps)?.unwrap_or_default();
        Ok(Status {
            entry,
            opens_folders: default_app::is_default(&mimeapps, DESKTOP_ID)
                && (!self.xfce || self.is_xfce_choice(appimage)?),
        })
    }

    /// Corrige le lanceur créé par Wasabi si l'AppImage qu'il lance n'existe
    /// plus : elle a été déplacée ou renommée. Rend `true` s'il a changé.
    pub fn follow(&self, appimage: &Path) -> io::Result<bool> {
        self.follow_in_xfce(appimage)?;
        let desktop = self.desktop();
        let Some(text) = read(&desktop)?.filter(|text| entry::is_ours(text)) else {
            return Ok(false);
        };
        if !entry::program(&text).is_some_and(|program| entry::is_gone(&program)) {
            return Ok(false);
        }
        write_config(&desktop, &entry::moved(&text, appimage)?)?;
        Ok(true)
    }

    pub fn register(&self, appimage: &Path) -> io::Result<()> {
        let launcher = entry::text(appimage)?;
        write_config(&self.icon(), ICON)?;
        write_config(&self.metainfo(), METAINFO)?;
        // En dernier : c'est lui qui fait apparaître Wasabi.
        write_config(&self.desktop(), &launcher)
    }

    /// Retire ce que `register` a écrit. Le lanceur d'un autre reste.
    pub fn remove(&self, appimage: &Path) -> io::Result<()> {
        if !read(&self.desktop())?.is_some_and(|text| entry::is_ours(&text)) {
            return Ok(());
        }
        self.set_opens_folders(appimage, false)?;
        remove_if_exists(&self.desktop())?;
        remove_if_exists(&self.icon())?;
        remove_if_exists(&self.metainfo())
    }

    pub fn set_opens_folders(&self, appimage: &Path, enabled: bool) -> io::Result<()> {
        self.set_xfce_choice(appimage, enabled)?;
        let file = target(&self.mimeapps);
        let before = read(&file)?.unwrap_or_default();
        if default_app::is_default(&before, DESKTOP_ID) == enabled {
            return Ok(());
        }
        write_config(
            &file,
            &default_app::with_default(&before, DESKTOP_ID, enabled),
        )
    }

    fn xfce_helper(&self, id: &str) -> PathBuf {
        self.data.join(format!("xfce4/helpers/{id}.desktop"))
    }

    /// XFCE lance-t-il cette AppImage, par le fichier de Wasabi ou un autre
    /// que l'utilisateur a réglé lui-même ?
    fn is_xfce_choice(&self, appimage: &Path) -> io::Result<bool> {
        let choices = read(&self.xfce_choices)?.unwrap_or_default();
        // Un nom, jamais un chemin.
        let Some(id) = xfce::choice(&choices).filter(|id| !id.contains('/')) else {
            return Ok(false);
        };
        let program = read(&self.xfce_helper(id))?.and_then(|text| xfce::program(&text));
        Ok(program.is_some_and(|program| same_file(Path::new(&program), appimage)))
    }

    /// Choisit cette AppImage dans XFCE, ou rétablit le choix d'avant. Sous un
    /// autre bureau, ne fait que rétablir.
    fn set_xfce_choice(&self, appimage: &Path, enabled: bool) -> io::Result<()> {
        if enabled && !self.xfce || self.is_xfce_choice(appimage)? == enabled {
            return Ok(());
        }
        let file = target(&self.xfce_choices);
        let choices = read(&file)?.unwrap_or_default();
        let helper = self.xfce_helper(xfce::ID);
        if enabled {
            let former = match xfce::choice(&choices) {
                // Une autre AppImage de Wasabi : garder ce qu'elle remplaçait.
                Some(xfce::ID) => read(&helper)?.and_then(|t| xfce::former(&t).map(str::to_owned)),
                other => other.map(str::to_owned),
            };
            let text = xfce::helper(appimage, former.as_deref()).ok_or_else(|| {
                io::Error::other(format!(
                    "XFCE n'accepte pas le chemin {} (caractère ; % ou \")",
                    appimage.display()
                ))
            })?;
            write_config(&helper, &text)?;
            write_config(&file, &xfce::with_choice(&choices, Some(xfce::ID)))
        } else {
            let former = read(&helper)?.and_then(|t| xfce::former(&t).map(str::to_owned));
            // Un choix fait à la main n'est pas ce que Wasabi a remplacé.
            let former = former.filter(|_| xfce::choice(&choices) == Some(xfce::ID));
            write_config(&file, &xfce::with_choice(&choices, former.as_deref()))?;
            remove_if_exists(&helper)
        }
    }

    /// Comme `follow`, pour le fichier de Wasabi dans XFCE.
    fn follow_in_xfce(&self, appimage: &Path) -> io::Result<()> {
        let helper = self.xfce_helper(xfce::ID);
        if let Some(text) = read(&helper)?
            && xfce::program(&text).is_some_and(|program| entry::is_gone(&program))
            && let Some(moved) = xfce::helper(appimage, xfce::former(&text))
        {
            write_config(&helper, &moved)?;
        }
        Ok(())
    }

    /// Prévient le bureau, comme `install.sh`. Sans ces outils, il verra les
    /// changements plus tard.
    pub fn refresh_caches(&self) {
        run(
            "update-desktop-database",
            &["-q"],
            &self.data.join("applications"),
        );
        // Un cache existant masque toute icône qu'il ne connaît pas.
        let hicolor = self.data.join("icons/hicolor");
        if hicolor.join("icon-theme.cache").exists() || hicolor.join("index.theme").exists() {
            run("gtk-update-icon-cache", &["-q", "-f", "-t"], &hicolor);
        }
    }
}

fn desktop_in(data: &Path) -> PathBuf {
    data.join("applications").join(DESKTOP_ID)
}

fn read(path: &Path) -> io::Result<Option<String>> {
    let error = |e| io::Error::other(format!("{} : {e}", path.display()));
    match read_optional(path).map_err(error)? {
        None => Ok(None),
        // Le réécrire perdrait ce qui ne se lit pas.
        Some(bytes) => String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| io::Error::other(format!("{} n'est pas en UTF-8", path.display()))),
    }
}

/// Fichier à écrire : un lien (configuration rangée ailleurs) reste un lien.
fn target(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

fn same_file(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

fn run(program: &str, options: &[&str], dir: &Path) {
    let mut command = Command::new(program);
    command.args(options).arg(dir).stdin(Stdio::null());
    let _ = crate::util::process::capture_within(command, Duration::from_secs(20));
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Bench {
        dir: PathBuf,
        places: Places,
    }

    impl Bench {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("wasabi-launcher-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let places = Places {
                data: dir.join("share"),
                system: vec![dir.join("system")],
                mimeapps: dir.join("config/mimeapps.list"),
                xfce_choices: dir.join("config/xfce4/helpers.rc"),
                xfce: false,
            };
            Self { dir, places }
        }

        fn appimage(&self, name: &str) -> PathBuf {
            let path = self.dir.join(name);
            std::fs::write(&path, "").unwrap();
            path
        }

        fn entry(&self, appimage: &Path) -> Entry {
            self.places.status(appimage).unwrap().entry
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn registers_then_leaves_nothing() {
        let bench = Bench::new("register");
        let (places, app) = (&bench.places, bench.appimage("w.AppImage"));
        assert_eq!(bench.entry(&app), Entry::Absent);
        places.register(&app).unwrap();
        places.set_opens_folders(&app, true).unwrap();
        let status = places.status(&app).unwrap();
        assert_eq!((status.entry, status.opens_folders), (Entry::Ours, true));
        assert!(places.icon().exists() && places.metainfo().exists());

        places.remove(&app).unwrap();
        let status = places.status(&app).unwrap();
        assert_eq!((status.entry, status.opens_folders), (Entry::Absent, false));
        assert!(!places.icon().exists() && !places.metainfo().exists());
    }

    /// Essayer une seconde AppImage ne détourne pas le menu.
    #[test]
    fn follows_only_an_appimage_that_is_gone() {
        let bench = Bench::new("follow");
        let (first, second) = (bench.appimage("1.AppImage"), bench.appimage("2.AppImage"));
        bench.places.register(&first).unwrap();
        assert!(!bench.places.follow(&second).unwrap());
        let other = Entry::OtherAppImage(first.display().to_string());
        assert_eq!(bench.entry(&second), other);

        std::fs::remove_file(&first).unwrap();
        assert!(bench.places.follow(&second).unwrap());
        assert_eq!(bench.entry(&second), Entry::Ours);
        assert!(!bench.places.follow(&second).unwrap());
    }

    #[test]
    fn leaves_the_launcher_of_someone_else() {
        let bench = Bench::new("foreign");
        let (places, app) = (&bench.places, bench.appimage("w.AppImage"));
        let foreign = "[Desktop Entry]\nExec=/disparu/wasabi %f\n";
        std::fs::create_dir_all(places.data.join("applications")).unwrap();
        std::fs::write(places.desktop(), foreign).unwrap();
        assert!(!places.follow(&app).unwrap());
        places.remove(&app).unwrap();
        assert_eq!(std::fs::read_to_string(places.desktop()).unwrap(), foreign);
        assert_eq!(bench.entry(&app), Entry::Foreign("/disparu/wasabi".into()));
    }

    #[test]
    fn sees_a_launcher_installed_for_everyone() {
        let bench = Bench::new("system");
        let app = bench.appimage("w.AppImage");
        let dir = bench.dir.join("system/applications");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(DESKTOP_ID), "[Desktop Entry]\nExec=wasabi %f\n").unwrap();
        assert_eq!(bench.entry(&app), Entry::Foreign("wasabi".into()));
        bench.places.register(&app).unwrap();
        assert_eq!(bench.entry(&app), Entry::Ours);
    }

    #[test]
    fn keeps_a_linked_or_unreadable_mimeapps() {
        let bench = Bench::new("mimeapps");
        let app = bench.appimage("w.AppImage");
        let real = bench.dir.join("dotfiles.list");
        std::fs::write(&real, "[Default Applications]\ntext/plain=a.desktop\n").unwrap();
        std::fs::create_dir_all(bench.dir.join("config")).unwrap();
        std::os::unix::fs::symlink(&real, &bench.places.mimeapps).unwrap();
        bench.places.set_opens_folders(&app, true).unwrap();
        assert!(bench.places.mimeapps.is_symlink());
        let text = std::fs::read_to_string(&real).unwrap();
        assert!(text.contains("text/plain=a.desktop") && text.contains(DESKTOP_ID));

        std::fs::write(&real, b"\xff").unwrap();
        assert!(bench.places.set_opens_folders(&app, true).is_err());
        assert_eq!(std::fs::read(&real).unwrap(), b"\xff");
    }

    #[test]
    fn follows_the_choice_in_xfce() {
        let mut bench = Bench::new("xfce");
        bench.places.xfce = true;
        let app = bench.appimage("w.AppImage");
        let places = &bench.places;
        let choices = || std::fs::read_to_string(&places.xfce_choices).unwrap();
        let opens = |app: &Path| places.status(app).unwrap().opens_folders;
        write_config(&places.xfce_choices, "FileManager=thunar\nA=b\n").unwrap();
        places.register(&app).unwrap();
        // Le choix standard ne suffit pas : c'est celui de la 0.56.0.
        write_config(
            &places.mimeapps,
            "[Default Applications]\ninode/directory=wasabi.desktop;\n",
        )
        .unwrap();
        assert!(!opens(&app));
        places.set_opens_folders(&app, true).unwrap();
        assert!(opens(&app));
        assert_eq!(choices(), "FileManager=wasabi\nA=b\n");

        let moved = bench.dir.join("moved.AppImage");
        std::fs::rename(&app, &moved).unwrap();
        assert!(places.follow(&moved).unwrap());
        assert!(opens(&moved));

        places.remove(&moved).unwrap();
        assert_eq!(choices(), "FileManager=thunar\nA=b\n");
        assert!(!places.xfce_helper(xfce::ID).exists());
    }

    /// « Autre… » dans les paramètres de XFCE.
    #[test]
    fn knows_a_choice_made_by_hand_in_xfce() {
        let mut bench = Bench::new("xfce-hand");
        bench.places.xfce = true;
        let app = bench.appimage("w.AppImage");
        let places = &bench.places;
        write_config(&places.xfce_choices, "FileManager=custom-FileManager\n").unwrap();
        let custom = places.xfce_helper("custom-FileManager");
        let text = format!("X-XFCE-CommandsWithParameter={} \"%s\"\n", app.display());
        write_config(&custom, &text).unwrap();
        places.set_opens_folders(&app, true).unwrap();
        assert!(places.status(&app).unwrap().opens_folders);
        assert!(!places.xfce_helper(xfce::ID).exists());

        places.set_opens_folders(&app, false).unwrap();
        assert!(!places.status(&app).unwrap().opens_folders);
        assert_eq!(std::fs::read_to_string(&places.xfce_choices).unwrap(), "");
        assert!(custom.exists());
    }
}
