//! Lecture des dossiers.
//!
//! Les lectures sont synchrones : le contenu affiché passe par
//! `app/loading.rs`, qui les fait hors du fil de l'interface. L'arborescence
//! (`fs/tree.rs`) les appelle encore directement.

use std::io;
use std::path::{Path, PathBuf};

use super::entry::{FileEntry, is_hidden};

/// Tous les éléments d'un dossier (cachés compris, non triés).
pub fn read_entries(dir: &Path) -> io::Result<Vec<FileEntry>> {
    Ok(std::fs::read_dir(dir)?
        .filter_map(Result::ok)
        .filter_map(|e| FileEntry::from_path(e.path()))
        .collect())
}

/// Chemins des sous-dossiers (liens vers des dossiers compris).
pub fn subdirectories(dir: &Path) -> io::Result<impl Iterator<Item = PathBuf>> {
    Ok(std::fs::read_dir(dir)?
        .filter_map(Result::ok)
        .filter(|e| match e.file_type() {
            Ok(t) if t.is_symlink() => e.path().is_dir(),
            Ok(t) => t.is_dir(),
            Err(_) => false,
        })
        .map(|e| e.path()))
}

/// Indique si un dossier a des sous-dossiers : `(visibles, quelconques)`.
pub fn probe_subdirectories(dir: &Path) -> (bool, bool) {
    let Ok(dirs) = subdirectories(dir) else {
        return (false, false);
    };
    let mut any = false;
    for path in dirs {
        if !is_hidden(&path) {
            return (true, true);
        }
        any = true;
    }
    (false, any)
}
