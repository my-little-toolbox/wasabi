//! Fichiers d'un dépôt qui ont quelque chose en attente.

use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// Du moins au plus pressant : un dossier prend la marque la plus forte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mark {
    /// Indexé (`git add`) ou commité, pas encore poussé.
    Ready,
    /// Des changements ne sont pas indexés : modifié, non suivi, en conflit.
    Pending,
}

/// Chemins relatifs à la racine du dépôt. Un fichier absent est à jour.
#[derive(Debug, Default, PartialEq)]
pub struct Marks {
    paths: HashMap<PathBuf, Mark>,
    /// Dossiers non suivis, que Git ne détaille pas.
    whole: HashSet<PathBuf>,
}

impl Marks {
    /// Marque un chemin tel que Git l'écrit, ainsi que ses dossiers parents.
    pub fn add(&mut self, git_path: &[u8], mark: Mark) {
        let (bytes, folder) = match git_path.strip_suffix(b"/") {
            Some(bytes) => (bytes, true),
            None => (git_path, false),
        };
        let path = Path::new(OsStr::from_bytes(bytes));
        if folder {
            self.whole.insert(path.to_path_buf());
        }
        for part in path.ancestors().filter(|p| !p.as_os_str().is_empty()) {
            let known = self.paths.entry(part.to_path_buf()).or_insert(mark);
            *known = (*known).max(mark);
        }
    }

    pub fn get(&self, relative: &Path) -> Option<Mark> {
        if relative.ancestors().any(|p| self.whole.contains(p)) {
            return Some(Mark::Pending);
        }
        self.paths.get(relative).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_take_the_strongest_mark() {
        let mut marks = Marks::default();
        marks.add(b"a/b/commite", Mark::Ready);
        marks.add(b"a/modifie", Mark::Pending);
        marks.add(b"neuf/", Mark::Pending);
        let get = |p: &str| marks.get(Path::new(p));
        assert_eq!(get("a/b"), Some(Mark::Ready));
        assert_eq!(get("a"), Some(Mark::Pending));
        assert_eq!(get("neuf/dedans/f"), Some(Mark::Pending));
        assert_eq!(get("a/propre"), None);
    }
}
