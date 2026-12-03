//! État d'ensemble du dépôt.

use std::path::Path;
use std::sync::Arc;

use super::command::Git;
use super::porcelain::{self, Record};
use super::{Mark, Marks, RepoStatus};

pub fn read(root: &Path) -> Option<RepoStatus> {
    let git = Git::in_directory(root)?;
    let output = git.run([
        "status",
        "--porcelain=v2",
        "--branch",
        "-z",
        "--untracked-files=normal",
        // N'entre pas dans les sous-modules, qui ont leur propre configuration.
        "--ignore-submodules=dirty",
    ])?;
    let (mut status, mut marks, compared) = parse(&output);
    add_unpushed(&git, compared, &mut status, &mut marks);
    status.marks = Arc::new(marks);
    Some(status)
}

/// Le dépôt a-t-il des changements : fichiers modifiés, indexés ou non suivis,
/// ou commits à pousser sur la branche courante ? Pour le badge des dossiers.
pub fn has_changes(root: &Path) -> bool {
    let Some(git) = Git::in_directory(root) else {
        return false;
    };
    let status = git.run([
        "status",
        "--porcelain",
        "-z",
        "--untracked-files=normal",
        "--ignore-submodules=dirty",
    ]);
    status.is_some_and(|s| !s.is_empty()) || has_unpushed(&git)
}

/// La branche courante a-t-elle des commits à pousser ? Ne lit que
/// l'historique.
fn has_unpushed(git: &Git) -> bool {
    let count = git
        .run(["rev-list", "--count", "@{upstream}..HEAD"])
        .or_else(|| {
            // Pas de suivi : comparer aux branches distantes, s'il y en a.
            let remotes = git.run(["for-each-ref", "--count=1", "refs/remotes"])?;
            if remotes.is_empty() {
                return None;
            }
            git.run(["rev-list", "--count", "HEAD", "--not", "--remotes"])
        });
    count.is_some_and(|c| String::from_utf8_lossy(&c).trim() != "0")
}

/// Marque les fichiers des commits qui restent à pousser.
fn add_unpushed(git: &Git, compared: bool, status: &mut RepoStatus, marks: &mut Marks) {
    let output = if compared {
        if status.ahead == 0 {
            return;
        }
        git.run([
            "diff",
            "--name-only",
            "-z",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            "@{upstream}...HEAD",
        ])
    } else {
        // Branche sans suivi : ce qu'aucune branche distante ne contient. Sans
        // dépôt distant, il n'y a rien à pousser.
        let remotes = git.run(["for-each-ref", "--count=1", "refs/remotes"]);
        if remotes.is_none_or(|r| r.is_empty()) {
            return;
        }
        let count = git.run(["rev-list", "--count", "HEAD", "--not", "--remotes"]);
        status.ahead = count
            .and_then(|c| String::from_utf8_lossy(&c).trim().parse().ok())
            .unwrap_or(0);
        git.run([
            "log",
            "--format=",
            "--name-only",
            "-z",
            "--no-renames",
            "--no-show-signature",
            "--no-ext-diff",
            "--no-textconv",
            "HEAD",
            "--not",
            "--remotes",
        ])
    };
    for path in output.iter().flat_map(|o| o.split(|&b| b == 0)) {
        let path = path.strip_prefix(b"\n").unwrap_or(path);
        if !path.is_empty() {
            marks.add(path, Mark::Ready);
        }
    }
}

/// Le booléen dit si la branche a pu être comparée à celle qu'elle suit.
fn parse(output: &[u8]) -> (RepoStatus, Marks, bool) {
    let mut marks = Marks::default();
    let mut compared = false;
    let mut status = RepoStatus::default();
    let mut commit = String::new();
    for record in porcelain::records(output) {
        match record {
            Record::Branch { key, value } => match key {
                "oid" => commit = value.chars().take(7).collect(),
                "head" => {
                    status.detached = value == "(detached)";
                    status.branch = value.to_owned();
                }
                "upstream" => status.upstream = true,
                "ab" => {
                    compared = true;
                    for part in value.split(' ') {
                        let count = part.get(1..).and_then(|n| n.parse().ok()).unwrap_or(0);
                        match part.chars().next() {
                            Some('+') => status.ahead = count,
                            Some('-') => status.behind = count,
                            _ => {}
                        }
                    }
                }
                _ => {}
            },
            // Un fichier ignoré n'est pas une modification.
            Record::Change(change) if change.kind == b'!' => {}
            Record::Change(change) => {
                status.changes += 1;
                if change.kind == b'u' {
                    status.conflicts += 1;
                }
                // Verte si tout est indexé, orange s'il reste quelque chose
                // hors de l'index.
                let mark = if change.fully_staged() {
                    Mark::Ready
                } else {
                    Mark::Pending
                };
                marks.add(change.path, mark);
                if let Some(original) = change.original {
                    marks.add(original, mark);
                }
            }
        }
    }
    if status.detached {
        status.branch = commit;
    }
    (status, marks, compared)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::RepoState;

    #[test]
    fn reads_porcelain_v2() {
        let output = b"# branch.oid 0123456789abcdef\0# branch.head main\0\
# branch.upstream origin/main\0# branch.ab +2 -1\0\
1 .M N... 100644 100644 100644 a a f\0\
2 R. N... 100644 100644 100644 a a R100 neuf\0? piege\0\
? autre\0";
        let (status, marks, compared) = parse(output);
        assert!(compared);
        assert!(marks.get(Path::new("neuf")).is_some());
        assert_eq!(status.branch, "main");
        assert_eq!((status.ahead, status.behind, status.changes), (2, 1, 3));
        assert_eq!(status.state(), RepoState::ToCommit);

        let (detached, ..) = parse(b"# branch.oid 0123456789abcdef\0# branch.head (detached)\0");
        assert_eq!(detached.branch, "0123456");
        assert_eq!(detached.state(), RepoState::UpToDate);
    }
}
