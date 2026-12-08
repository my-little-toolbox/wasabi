//! Contenu d'un fichier au dernier commit, pour montrer ses changements
//! (aperçu texte).

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use super::command::{Git, find_root};
use super::porcelain::{self, Record};

/// Version de référence d'un fichier qui a changé depuis le dernier commit.
#[derive(Debug, PartialEq, Eq)]
pub enum Committed {
    /// Absent du dernier commit (non suivi, ajouté, ou dépôt sans commit) :
    /// tout le fichier est nouveau.
    Absent,
    /// Contenu au dernier commit (`HEAD`).
    Content(Vec<u8>),
}

/// `None` si le fichier n'a pas changé depuis le dernier commit, s'il est
/// ignoré, hors d'un dépôt, si sa version commitée dépasse `max_bytes`, ou si
/// Git échoue.
pub fn read(path: &Path, max_bytes: u64) -> Option<Committed> {
    if !std::fs::symlink_metadata(path).ok()?.is_file() {
        return None;
    }
    let directory = path.parent()?;
    let name = path.file_name()?;
    find_root(directory)?;
    let git = Git::in_directory(directory)?;

    let output = git.run([
        OsStr::new("status"),
        OsStr::new("--porcelain=v2"),
        OsStr::new("-z"),
        OsStr::new("--untracked-files=all"),
        OsStr::new("--ignore-submodules=all"),
        OsStr::new("--"),
        name,
    ])?;
    let change = porcelain::records(&output).find_map(|record| match record {
        Record::Change(change) => Some(change),
        Record::Branch { .. } => None,
    })?;
    if change.kind == b'?' {
        return Some(Committed::Absent);
    }
    // Chemin depuis la racine. Limité à ce seul nom, `status` ne voit pas
    // un renommage : le fichier renommé paraît ajouté, donc tout nouveau.
    let mut object = OsString::from("HEAD:");
    object.push(OsStr::from_bytes(change.path));

    // Absent de `HEAD` (ajouté, ou aucun commit) : `cat-file` échoue.
    let Some(size) = git.run([OsStr::new("cat-file"), OsStr::new("-s"), &object]) else {
        return Some(Committed::Absent);
    };
    let size: u64 = String::from_utf8_lossy(&size).trim().parse().ok()?;
    if size > max_bytes {
        return None;
    }
    // Sans `--filters` ni `--textconv` : aucun programme du dépôt n'est lancé.
    let content = git.run([OsStr::new("cat-file"), OsStr::new("blob"), &object])?;
    Some(Committed::Content(content))
}
