//! Lignes ajoutées et retirées depuis le dernier commit, cumulées pour chaque
//! élément d'un dossier (colonne de la vue « Détails »).

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path};

use super::command::{Git, find_root};
use super::porcelain::{self, Record};

/// Limites pour compter les lignes des fichiers que Git ne suit pas encore.
pub const MAX_FILE: u64 = 2 * 1024 * 1024;
pub const MAX_FILES: usize = 200;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Lines {
    pub added: u64,
    pub removed: u64,
    /// Contenu binaire ou trop volumineux : le compte est partiel.
    pub partial: bool,
}

impl Lines {
    fn add(&mut self, other: Lines) {
        self.added += other.added;
        self.removed += other.removed;
        self.partial |= other.partial;
    }
}

/// Comptes des éléments d'un dossier ; un élément absent n'a pas changé.
#[derive(Debug, Default, PartialEq)]
pub struct LineCounts {
    children: HashMap<OsString, Lines>,
}

impl LineCounts {
    pub fn child(&self, name: &OsStr) -> Option<Lines> {
        self.children.get(name).copied()
    }

    /// `path` part de la racine du dépôt ; `prefix` est le dossier lu.
    fn add(&mut self, prefix: &Path, path: &[u8], lines: Lines) {
        let path = Path::new(OsStr::from_bytes(path));
        let Ok(inside) = path.strip_prefix(prefix) else {
            return;
        };
        if let Some(Component::Normal(name)) = inside.components().next() {
            self.children.entry(name.to_owned()).or_default().add(lines);
        }
    }
}

/// `None` hors d'un dépôt ou si Git échoue.
pub fn read(directory: &Path) -> Option<LineCounts> {
    let root = find_root(directory)?;
    let prefix = std::fs::canonicalize(directory)
        .ok()?
        .strip_prefix(&root)
        .ok()?
        .to_path_buf();
    let git = Git::in_directory(directory)?;
    let here = OsStr::new(".");

    let mut counts = LineCounts::default();
    for (path, lines) in numstat(&git, here)? {
        counts.add(&prefix, &path, lines);
    }
    for (index, path) in untracked(&git, here)?.iter().enumerate() {
        let lines = match (index < MAX_FILES)
            .then(|| count_lines(&root.join(OsStr::from_bytes(path))))
            .flatten()
        {
            Some(added) => Lines {
                added,
                ..Lines::default()
            },
            None => Lines {
                partial: true,
                ..Lines::default()
            },
        };
        counts.add(&prefix, path, lines);
    }
    Some(counts)
}

/// Différences des fichiers suivis par rapport au dernier commit, chemin par
/// chemin (depuis la racine du dépôt).
pub fn numstat(git: &Git, spec: &OsStr) -> Option<Vec<(Vec<u8>, Lines)>> {
    let base = match git.run(["rev-parse", "--verify", "-q", "HEAD"]) {
        Some(_) => "HEAD".to_owned(),
        // Aucun commit : on compare à l'arbre vide.
        None => {
            let id = git.run(["hash-object", "-t", "tree", "/dev/null"])?;
            String::from_utf8_lossy(&id).trim().to_owned()
        }
    };
    let output = git.run([
        OsStr::new("diff"),
        OsStr::new("--numstat"),
        OsStr::new("-z"),
        // `diff.relative` du dépôt changerait l'origine des chemins.
        OsStr::new("--no-relative"),
        OsStr::new("--no-renames"),
        OsStr::new("--no-ext-diff"),
        OsStr::new("--no-textconv"),
        OsStr::new("--submodule=short"),
        OsStr::new("--ignore-submodules=dirty"),
        OsStr::new(&base),
        OsStr::new("--"),
        spec,
    ])?;
    Some(parse_numstat(&output))
}

fn parse_numstat(output: &[u8]) -> Vec<(Vec<u8>, Lines)> {
    let mut result = Vec::new();
    for record in output.split(|&b| b == 0).filter(|r| !r.is_empty()) {
        let mut columns = record.splitn(3, |&b| b == b'\t');
        let mut number =
            || -> Option<u64> { std::str::from_utf8(columns.next()?).ok()?.parse().ok() };
        let lines = match (number(), number()) {
            (Some(added), Some(removed)) => Lines {
                added,
                removed,
                partial: false,
            },
            // « - » : fichier binaire.
            _ => Lines {
                partial: true,
                ..Lines::default()
            },
        };
        if let Some(path) = columns.next() {
            result.push((path.to_vec(), lines));
        }
    }
    result
}

/// Fichiers non suivis (et non ignorés), depuis la racine du dépôt. Un dépôt
/// imbriqué, que Git ne détaille pas, est omis.
fn untracked(git: &Git, spec: &OsStr) -> Option<Vec<Vec<u8>>> {
    let output = git.run([
        OsStr::new("status"),
        OsStr::new("--porcelain=v2"),
        OsStr::new("-z"),
        OsStr::new("--untracked-files=all"),
        OsStr::new("--ignore-submodules=dirty"),
        OsStr::new("--"),
        spec,
    ])?;
    Some(
        porcelain::records(&output)
            .filter_map(|record| match record {
                Record::Change(change) if change.kind == b'?' && !change.path.ends_with(b"/") => {
                    Some(change.path.to_vec())
                }
                _ => None,
            })
            .collect(),
    )
}

/// Lignes d'un fichier texte ordinaire ; `None` s'il est binaire, trop gros ou
/// d'une autre nature (les liens ne sont pas suivis).
pub fn count_lines(path: &Path) -> Option<u64> {
    let metadata = std::fs::symlink_metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_FILE {
        return None;
    }
    let mut content = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX_FILE)
        .read_to_end(&mut content)
        .ok()?;
    if content.contains(&0) {
        return None;
    }
    let newlines = content.iter().filter(|&&b| b == b'\n').count() as u64;
    let unfinished = content.last().is_some_and(|&b| b != b'\n');
    Some(newlines + u64::from(unfinished))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_changes_per_child() {
        let output = b"3\t1\tsrc/a/x.rs\0\
2\t0\tsrc/a/y.rs\0\
-\t-\tsrc/image.png\0\
1\t1\tsrc/b.rs\0\
5\t5\tailleurs/z.rs\0";
        let mut counts = LineCounts::default();
        for (path, lines) in parse_numstat(output) {
            counts.add(Path::new("src"), &path, lines);
        }
        let get = |name: &str| counts.child(OsStr::new(name));
        assert_eq!(
            get("a"),
            Some(Lines {
                added: 5,
                removed: 1,
                partial: false
            })
        );
        assert_eq!(get("image.png").map(|l| l.partial), Some(true));
        assert_eq!(get("b.rs").map(|l| (l.added, l.removed)), Some((1, 1)));
        assert_eq!(get("ailleurs"), None);
        assert_eq!(get("z.rs"), None);
    }
}
