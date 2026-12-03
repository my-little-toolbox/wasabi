//! Applications installées et associations entre types MIME et
//! applications (norme « Association between MIME types and applications ») :
//! `MimeType=` des fichiers `.desktop`, et les sections `Default
//! Applications`, `Added Associations` et `Removed Associations` des
//! `mimeapps.list`.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use super::desktop_entry::{self, Context, DesktopApp, Entry};
use super::mime::MimeDb;
use crate::fs::path;

/// Un fichier `mimeapps.list`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MimeApps {
    defaults: HashMap<String, Vec<String>>,
    added: HashMap<String, Vec<String>>,
    removed: HashMap<String, Vec<String>>,
}

impl MimeApps {
    pub fn parse(text: &str, db: &MimeDb) -> Self {
        let mut list = Self::default();
        let mut section = None;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                section = Section::named(line);
                continue;
            }
            let (Some(section), Some((mime, ids))) = (section, line.split_once('=')) else {
                continue;
            };
            let target = match section {
                Section::Defaults => &mut list.defaults,
                Section::Added => &mut list.added,
                Section::Removed => &mut list.removed,
            };
            let entry = target.entry(db.unalias(mime.trim())).or_default();
            for id in desktop_entry::list(ids) {
                if !entry.contains(&id) {
                    entry.push(id);
                }
            }
        }
        list
    }
}

#[derive(Clone, Copy)]
enum Section {
    Defaults,
    Added,
    Removed,
}

impl Section {
    fn named(header: &str) -> Option<Self> {
        match header {
            "[Default Applications]" => Some(Self::Defaults),
            "[Added Associations]" => Some(Self::Added),
            "[Removed Associations]" => Some(Self::Removed),
            _ => None,
        }
    }
}

/// Applications et associations du système et de l'utilisateur.
#[derive(Default)]
pub struct Catalog {
    apps: HashMap<String, DesktopApp>,
    /// Applications qui déclarent un type (`MimeType=`), par type.
    declared: HashMap<String, Vec<String>>,
    /// `mimeapps.list`, du plus prioritaire au moins prioritaire.
    lists: Vec<MimeApps>,
}

/// Applications pour un ou plusieurs fichiers.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Handlers {
    /// Celle du double-clic, si on la connaît.
    pub default: Option<DesktopApp>,
    /// Les autres, par ordre alphabétique.
    pub others: Vec<DesktopApp>,
}

impl Catalog {
    /// Lit les fichiers `.desktop` et `mimeapps.list` du système et de
    /// l'utilisateur.
    pub fn load(db: &MimeDb) -> Self {
        let context = Context::from_env();
        let data_dirs: Vec<PathBuf> = path::xdg_data_home()
            .into_iter()
            .chain(path::xdg_data_dirs())
            .collect();
        let mut catalog = Self::default();
        let mut seen = HashSet::new();
        for dir in &data_dirs {
            let root = dir.join("applications");
            for (id, file) in desktop_files(&root) {
                // Le premier trouvé l'emporte, même caché.
                if !seen.insert(id.clone()) {
                    continue;
                }
                let Ok(text) = fs::read_to_string(&file) else {
                    continue;
                };
                if let Entry::App(app) =
                    desktop_entry::parse(&id, &file, &text, &context, |p| find_program(p).is_some())
                {
                    catalog.add(app, db);
                }
            }
        }
        for file in mimeapps_files(&context.desktops, &data_dirs) {
            if let Ok(text) = fs::read_to_string(&file) {
                catalog.lists.push(MimeApps::parse(&text, db));
            }
        }
        catalog
    }

    fn add(&mut self, app: DesktopApp, db: &MimeDb) {
        for mime in &app.mime_types {
            let ids = self.declared.entry(db.unalias(mime)).or_default();
            if !ids.contains(&app.id) {
                ids.push(app.id.clone());
            }
        }
        self.apps.insert(app.id.clone(), app);
    }

    /// Applications associées à un seul type, préférées d'abord.
    fn associated(&self, mime: &str) -> Vec<&str> {
        let mut removed: HashSet<&str> = HashSet::new();
        let mut found: Vec<&str> = Vec::new();
        for list in &self.lists {
            for id in list.added.get(mime).into_iter().flatten() {
                if self.apps.contains_key(id) && !removed.contains(id.as_str()) {
                    found.push(id);
                }
            }
            // Un retrait vaut pour les fichiers moins prioritaires.
            removed.extend(
                list.removed
                    .get(mime)
                    .into_iter()
                    .flatten()
                    .map(String::as_str),
            );
        }
        for id in self.declared.get(mime).into_iter().flatten() {
            if !removed.contains(id.as_str()) {
                found.push(id);
            }
        }
        dedup(found)
    }

    /// Application par défaut déclarée pour ce type, si installée.
    fn explicit_default(&self, mime: &str) -> Option<&str> {
        self.lists
            .iter()
            .flat_map(|list| list.defaults.get(mime).into_iter().flatten())
            .find(|id| self.apps.contains_key(id.as_str()))
            .map(String::as_str)
    }

    /// Applications pour un type et ses parents (`lineage`, du plus précis
    /// au plus général), et celle par défaut.
    fn for_lineage<'a>(&'a self, lineage: &[String]) -> (Option<&'a str>, Vec<&'a str>) {
        let mut all = dedup(lineage.iter().flat_map(|m| self.associated(m)).collect());
        let explicit = lineage.iter().find_map(|m| self.explicit_default(m));
        // Une application par défaut n'a pas à déclarer le type
        // (`xfce4-file-manager.desktop` pour les dossiers).
        if let Some(id) = explicit.filter(|id| !all.contains(id)) {
            all.insert(0, id);
        }
        (explicit.or_else(|| all.first().copied()), all)
    }

    /// Applications qui ouvrent tous ces types (chacun avec ses parents).
    /// L'application par défaut est celle du premier type, si elle convient
    /// à tous.
    pub fn handlers(&self, lineages: &[Vec<String>]) -> Handlers {
        let mut lists = lineages.iter().map(|l| self.for_lineage(l));
        let Some((default, mut common)) = lists.next() else {
            return Handlers::default();
        };
        for (_, ids) in lists {
            common.retain(|id| ids.contains(id));
        }
        let default = default
            .filter(|id| common.contains(id))
            .or_else(|| common.first().copied());
        let mut others: Vec<DesktopApp> = common
            .iter()
            .filter(|id| Some(**id) != default)
            .filter_map(|id| self.apps.get(*id).cloned())
            .collect();
        others.sort_by_key(|app| app.name.to_lowercase());
        Handlers {
            default: default.and_then(|id| self.apps.get(id).cloned()),
            others,
        }
    }
}

fn dedup(ids: Vec<&str>) -> Vec<&str> {
    let mut seen = HashSet::new();
    ids.into_iter().filter(|id| seen.insert(*id)).collect()
}

/// Fichiers `.desktop` sous `root`, avec leur identifiant (sous-dossiers
/// joints par `-`).
fn desktop_files(root: &Path) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    let mut pending = vec![(root.to_path_buf(), String::new())];
    while let Some((dir, prefix)) = pending.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            let file = entry.path();
            if file.is_dir() {
                // Un dossier caché ou en boucle n'apporte rien.
                if !name.starts_with('.') && prefix.matches('-').count() < 8 {
                    pending.push((file, format!("{prefix}{name}-")));
                }
            } else if name.ends_with(".desktop") {
                found.push((format!("{prefix}{name}"), file));
            }
        }
    }
    found
}

/// `mimeapps.list` dans l'ordre de la norme : configuration de
/// l'utilisateur, du système, puis dossiers `applications` ; chaque fois
/// `<bureau>-mimeapps.list` avant `mimeapps.list`. Dans les dossiers
/// `applications`, l'ancien `defaults.list` vient en dernier (GIO le lit
/// encore, et des distributions y mettent leurs choix).
fn mimeapps_files(desktops: &[String], data_dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut names: Vec<String> = desktops
        .iter()
        .map(|d| format!("{}-mimeapps.list", d.to_lowercase()))
        .collect();
    names.push("mimeapps.list".to_owned());
    let mut files = Vec::new();
    for dir in path::xdg_config_home()
        .into_iter()
        .chain(path::xdg_config_dirs())
    {
        files.extend(names.iter().map(|name| dir.join(name)));
    }
    for dir in data_dirs.iter().map(|d| d.join("applications")) {
        files.extend(names.iter().map(|name| dir.join(name)));
        files.push(dir.join("defaults.list"));
    }
    files.retain(|file| file.is_file());
    files
}

/// Programme : chemin absolu exécutable, ou nom trouvé dans `$PATH`.
pub fn find_program(program: &str) -> Option<PathBuf> {
    let executable = |path: &Path| {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if program.contains('/') {
        let path = PathBuf::from(program);
        return (path.is_absolute() && executable(&path)).then_some(path);
    }
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .map(|dir| dir.join(program))
        .find(|path| executable(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, name: &str, mimes: &[&str]) -> DesktopApp {
        DesktopApp {
            id: id.to_owned(),
            name: name.to_owned(),
            exec: format!("{id} %f"),
            terminal: false,
            icon: None,
            working_dir: None,
            file: PathBuf::from(id),
            mime_types: mimes.iter().map(|m| (*m).to_owned()).collect(),
        }
    }

    fn catalog(lists: &[&str]) -> Catalog {
        let db = MimeDb::default();
        let mut catalog = Catalog::default();
        catalog.add(app("parole.desktop", "Parole", &["video/mp4"]), &db);
        catalog.add(app("vlc.desktop", "VLC", &["video/mp4", "audio/ogg"]), &db);
        catalog.add(app("mousepad.desktop", "Mousepad", &["text/plain"]), &db);
        catalog.add(app("gimp.desktop", "GIMP", &["image/png"]), &db);
        catalog.lists = lists.iter().map(|t| MimeApps::parse(t, &db)).collect();
        catalog
    }

    fn names(handlers: &Handlers) -> (Option<&str>, Vec<&str>) {
        (
            handlers.default.as_ref().map(|a| a.name.as_str()),
            handlers.others.iter().map(|a| a.name.as_str()).collect(),
        )
    }

    fn lineage(mimes: &[&str]) -> Vec<String> {
        mimes.iter().map(|m| (*m).to_owned()).collect()
    }

    #[test]
    fn declared_applications_without_preferences() {
        let catalog = catalog(&[]);
        let handlers = catalog.handlers(&[lineage(&["video/mp4"])]);
        assert_eq!(names(&handlers), (Some("Parole"), vec!["VLC"]));
    }

    #[test]
    fn user_default_wins() {
        let catalog = catalog(&["[Default Applications]\nvideo/mp4=absent.desktop;vlc.desktop;\n"]);
        let handlers = catalog.handlers(&[lineage(&["video/mp4"])]);
        assert_eq!(names(&handlers), (Some("VLC"), vec!["Parole"]));
    }

    #[test]
    fn default_need_not_declare_the_type() {
        let catalog = catalog(&["[Default Applications]\nvideo/mp4=gimp.desktop\n"]);
        let handlers = catalog.handlers(&[lineage(&["video/mp4"])]);
        assert_eq!(names(&handlers), (Some("GIMP"), vec!["Parole", "VLC"]));
    }

    #[test]
    fn added_and_removed_associations() {
        let catalog = catalog(&[
            "[Added Associations]\nvideo/mp4=gimp.desktop;\n\
             [Removed Associations]\nvideo/mp4=parole.desktop;\n",
            "[Added Associations]\nvideo/mp4=parole.desktop;\n",
        ]);
        let handlers = catalog.handlers(&[lineage(&["video/mp4"])]);
        // Ajout en tête ; retrait valable pour les listes suivantes.
        assert_eq!(names(&handlers), (Some("GIMP"), vec!["VLC"]));
    }

    #[test]
    fn parents_add_applications() {
        let catalog = catalog(&[]);
        let handlers = catalog.handlers(&[lineage(&["text/x-rust", "text/plain"])]);
        assert_eq!(names(&handlers), (Some("Mousepad"), vec![]));
    }

    #[test]
    fn several_types_keep_common_applications() {
        let catalog = catalog(&["[Default Applications]\nvideo/mp4=parole.desktop\n"]);
        let both = [lineage(&["video/mp4"]), lineage(&["audio/ogg"])];
        // Parole n'ouvre pas l'audio : VLC devient l'application par défaut.
        assert_eq!(names(&catalog.handlers(&both)), (Some("VLC"), vec![]));
        let none = [lineage(&["video/mp4"]), lineage(&["image/png"])];
        assert_eq!(names(&catalog.handlers(&none)), (None, vec![]));
    }

    #[test]
    fn desktop_ids_join_subfolders() {
        let root = std::env::temp_dir().join(format!("wasabi-apps-{}", std::process::id()));
        fs::create_dir_all(root.join("kde4")).unwrap();
        fs::write(root.join("a.desktop"), "").unwrap();
        fs::write(root.join("kde4/b.desktop"), "").unwrap();
        fs::write(root.join("notes.txt"), "").unwrap();
        let mut ids: Vec<String> = desktop_files(&root).into_iter().map(|(id, _)| id).collect();
        ids.sort();
        assert_eq!(ids, ["a.desktop", "kde4-b.desktop"]);
        fs::remove_dir_all(&root).unwrap();
    }
}
