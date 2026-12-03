//! État d'un fichier (ou d'un dossier) et lignes ajoutées ou retirées.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use super::command::{Git, find_root};
use super::lines::{self, MAX_FILES, count_lines};
use super::porcelain::{self, Record};
use super::{FileState, FileStatus};

/// `None` hors d'un dépôt.
pub fn read(path: &Path) -> Option<FileStatus> {
    let metadata = std::fs::symlink_metadata(path).ok()?;
    let name = path.file_name()?;
    if name == ".git" {
        return None;
    }
    // Un dossier qui est lui-même un dépôt se lit de l'intérieur.
    let (directory, spec) = if metadata.is_dir() && path.join(".git").exists() {
        (path, OsStr::new("."))
    } else {
        (path.parent()?, name)
    };
    let root = find_root(directory)?;
    let git = Git::in_directory(directory)?;

    let output = git.run([
        OsStr::new("status"),
        OsStr::new("--porcelain=v2"),
        OsStr::new("-z"),
        OsStr::new("--ignored=matching"),
        OsStr::new("--untracked-files=all"),
        OsStr::new("--ignore-submodules=dirty"),
        OsStr::new("--"),
        spec,
    ])?;
    let entries = parse(&output);
    let changed: Vec<&Entry<'_>> = entries
        .iter()
        .filter(|e| e.state != FileState::Ignored)
        .collect();

    if changed.is_empty() {
        let tracked = git.run([
            OsStr::new("ls-files"),
            OsStr::new("-z"),
            OsStr::new("--"),
            spec,
        ])?;
        let state = match (tracked.is_empty(), entries.is_empty()) {
            (false, _) => FileState::Clean,
            (true, false) => FileState::Ignored,
            // Dossier vide : Git ne le voit pas.
            (true, true) => FileState::Untracked,
        };
        return Some(FileStatus::only(state));
    }

    let first = changed[0].state;
    let state = if changed.iter().any(|e| e.state == FileState::Conflict) {
        FileState::Conflict
    } else if changed.iter().all(|e| e.state == first) {
        first
    } else {
        FileState::Modified
    };
    let mut status = FileStatus::only(state);
    status.staged = changed.iter().any(|e| e.staged);
    status.unstaged = changed.iter().any(|e| e.unstaged);
    status.files = changed.len();

    count_tracked(&git, spec, &mut status)?;
    let untracked = changed.iter().filter(|e| e.state == FileState::Untracked);
    for (index, entry) in untracked.enumerate() {
        // Les chemins de Git partent de la racine du dépôt.
        match (index < MAX_FILES)
            .then(|| count_lines(&root.join(OsStr::from_bytes(entry.path))))
            .flatten()
        {
            Some(lines) => status.added += lines,
            None => status.partial = true,
        }
    }
    Some(status)
}

/// Différences des fichiers suivis par rapport au dernier commit.
fn count_tracked(git: &Git, spec: &OsStr, status: &mut FileStatus) -> Option<()> {
    for (_, lines) in lines::numstat(git, spec)? {
        status.added += lines.added;
        status.removed += lines.removed;
        status.partial |= lines.partial;
    }
    Some(())
}

struct Entry<'a> {
    state: FileState,
    staged: bool,
    unstaged: bool,
    path: &'a [u8],
}

fn parse(output: &[u8]) -> Vec<Entry<'_>> {
    porcelain::records(output)
        .filter_map(|record| match record {
            Record::Change(change) => Some(change),
            Record::Branch { .. } => None,
        })
        .map(|change| {
            let (index, tree) = (change.index, change.tree);
            let state = match change.kind {
                b'?' => FileState::Untracked,
                b'!' => FileState::Ignored,
                b'u' => FileState::Conflict,
                _ if index == b'A' => FileState::Added,
                _ if index == b'D' || tree == b'D' => FileState::Deleted,
                _ if index == b'R' => FileState::Renamed,
                _ => FileState::Modified,
            };
            Entry {
                state,
                staged: index != b'.',
                unstaged: tree != b'.' || matches!(change.kind, b'?' | b'u'),
                path: change.path,
            }
        })
        .collect()
}
