//! Fichiers du menu des applications, aux emplacements d'`install.sh` :
//! lecture, ajout, retrait. Lance aussi les outils qui préviennent le bureau :
//! hors du fil de l'interface.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use super::{Entry, Status, default_app, entry};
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
}

impl Places {
    pub fn of_user() -> Option<Self> {
        Some(Self {
            data: path::xdg_data_home()?,
            system: path::xdg_data_dirs(),
            mimeapps: path::xdg_config_home()?.join("mimeapps.list"),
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
            opens_folders: default_app::is_default(&mimeapps, DESKTOP_ID),
        })
    }

    /// Corrige le lanceur créé par Wasabi si l'AppImage qu'il lance n'existe
    /// plus : elle a été déplacée ou renommée. Rend `true` s'il a changé.
    pub fn follow(&self, appimage: &Path) -> io::Result<bool> {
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
    pub fn remove(&self) -> io::Result<()> {
        if !read(&self.desktop())?.is_some_and(|text| entry::is_ours(&text)) {
            return Ok(());
        }
        self.set_opens_folders(false)?;
        remove_if_exists(&self.desktop())?;
        remove_if_exists(&self.icon())?;
        remove_if_exists(&self.metainfo())
    }

    pub fn set_opens_folders(&self, enabled: bool) -> io::Result<()> {
        // Un lien (fichiers de configuration rangés ailleurs) reste un lien.
        let file = self
            .mimeapps
            .canonicalize()
            .unwrap_or_else(|_| self.mimeapps.clone());
        let before = read(&file)?.unwrap_or_default();
        if default_app::is_default(&before, DESKTOP_ID) == enabled {
            return Ok(());
        }
        write_config(
            &file,
            &default_app::with_default(&before, DESKTOP_ID, enabled),
        )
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
        places.set_opens_folders(true).unwrap();
        let status = places.status(&app).unwrap();
        assert_eq!((status.entry, status.opens_folders), (Entry::Ours, true));
        assert!(places.icon().exists() && places.metainfo().exists());

        places.remove().unwrap();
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
        places.remove().unwrap();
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
        let real = bench.dir.join("dotfiles.list");
        std::fs::write(&real, "[Default Applications]\ntext/plain=a.desktop\n").unwrap();
        std::fs::create_dir_all(bench.dir.join("config")).unwrap();
        std::os::unix::fs::symlink(&real, &bench.places.mimeapps).unwrap();
        bench.places.set_opens_folders(true).unwrap();
        assert!(bench.places.mimeapps.is_symlink());
        let text = std::fs::read_to_string(&real).unwrap();
        assert!(text.contains("text/plain=a.desktop") && text.contains(DESKTOP_ID));

        std::fs::write(&real, b"\xff").unwrap();
        assert!(bench.places.set_opens_folders(true).is_err());
        assert_eq!(std::fs::read(&real).unwrap(), b"\xff");
    }
}
