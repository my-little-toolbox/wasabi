//! Essais sur de vrais dépôts, créés pour l'occasion.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use std::ffi::OsStr;

use super::committed::{self, Committed};
use super::{FileState, Mark, RepoState, RepoStatus, file, lines, repository};

struct Sandbox(PathBuf);

impl Sandbox {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("wasabi-git-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        let sandbox = Self(path);
        sandbox.git(&["init", "-q", "-b", "main"]);
        sandbox
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn write(&self, name: &str, content: &str) {
        fs::create_dir_all(self.path(name).parent().unwrap()).unwrap();
        fs::write(self.path(name), content).unwrap();
    }

    fn git(&self, arguments: &[&str]) {
        git(&self.0, arguments);
    }

    fn commit(&self) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", "essai"]);
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn git(directory: &Path, arguments: &[&str]) {
    let mut command = Command::new("git");
    // L'environnement de l'utilisateur ne doit pas changer la préparation.
    for (variable, _) in std::env::vars_os() {
        if variable.to_string_lossy().starts_with("GIT_") {
            command.env_remove(variable);
        }
    }
    let status = command
        .arg("-C")
        .arg(directory)
        .args([
            "-c",
            "user.name=essai",
            "-c",
            "user.email=essai@exemple.invalid",
        ])
        .args(["-c", "commit.gpgsign=false"])
        .args(arguments)
        .status()
        .unwrap();
    assert!(status.success(), "git {arguments:?}");
}

#[test]
fn follows_a_repository_through_its_states() {
    let repo = Sandbox::new("etats");
    repo.write("src/a.txt", "un\ndeux\ntrois\n");
    repo.write(".gitignore", "*.log\n");

    // Avant le premier commit.
    let new = file::read(&repo.path("src/a.txt")).unwrap();
    assert_eq!((new.state, new.added), (FileState::Untracked, 3));
    repo.commit();

    let clean = repository::read(&repo.0).unwrap();
    assert!(!repository::has_changes(&repo.0));
    assert_eq!(clean.branch, "main");
    assert_eq!(clean.state(), RepoState::UpToDate);
    let a = file::read(&repo.path("src/a.txt")).unwrap();
    assert_eq!(a.state, FileState::Clean);

    repo.write("src/a.txt", "un\nDEUX\ntrois\nquatre\n");
    repo.write("src/b *?.txt", "x\ny");
    repo.write("journal.log", "ignoré\n");

    // Badge orange : modifications sans commit ni dépôt distant.
    assert!(repository::has_changes(&repo.0));
    let dirty = repository::read(&repo.0).unwrap();
    assert_eq!((dirty.changes, dirty.state()), (2, RepoState::ToCommit));
    let a = file::read(&repo.path("src/a.txt")).unwrap();
    assert_eq!((a.state, a.added, a.removed), (FileState::Modified, 2, 1));
    assert!(a.unstaged && !a.staged);
    let b = file::read(&repo.path("src/b *?.txt")).unwrap();
    assert_eq!((b.state, b.added), (FileState::Untracked, 2));
    let log = file::read(&repo.path("journal.log")).unwrap();
    assert_eq!(log.state, FileState::Ignored);
    let folder = file::read(&repo.path("src")).unwrap();
    assert_eq!((folder.files, folder.added, folder.removed), (2, 4, 1));

    // Colonne de la vue « Détails » : cumul par élément du dossier.
    let top = lines::read(&repo.0).unwrap();
    let src = top.child(OsStr::new("src")).unwrap();
    assert_eq!((src.added, src.removed), (4, 1));
    assert_eq!(top.child(OsStr::new("journal.log")), None);
    assert_eq!(top.child(OsStr::new(".gitignore")), None);
    let inside = lines::read(&repo.path("src")).unwrap();
    let b = inside.child(OsStr::new("b *?.txt")).unwrap();
    assert_eq!((b.added, b.removed), (2, 0));
    assert_eq!(inside.child(OsStr::new("a.txt")).map(|l| l.added), Some(2));

    // Branche distante en retard d'un commit : « à pousser ».
    let remote = Sandbox::new("distant");
    remote.git(&["config", "receive.denyCurrentBranch", "ignore"]);
    repo.git(&["remote", "add", "origin", remote.0.to_str().unwrap()]);
    repo.git(&["push", "-q", "-u", "origin", "main"]);
    repo.commit();
    assert!(repository::has_changes(&repo.0));
    let ahead = repository::read(&repo.0).unwrap();
    assert_eq!((ahead.ahead, ahead.state()), (1, RepoState::ToPush));
    let mark = |status: &RepoStatus, path: &str| status.marks.get(Path::new(path));
    assert_eq!(mark(&ahead, "src/a.txt"), Some(Mark::Ready));
    assert_eq!(mark(&ahead, ".gitignore"), None);

    // Indexé : vert dès le `git add`, orange si on le modifie à nouveau.
    repo.write(".gitignore", "*.log\n*.tmp\n");
    repo.git(&["add", ".gitignore"]);
    let staged = repository::read(&repo.0).unwrap();
    assert_eq!(mark(&staged, ".gitignore"), Some(Mark::Ready));
    repo.write(".gitignore", "*.log\n*.tmp\n*.bak\n");
    let again = repository::read(&repo.0).unwrap();
    assert_eq!(mark(&again, ".gitignore"), Some(Mark::Pending));
    assert_eq!(mark(&staged, "src"), Some(Mark::Ready));
    repo.git(&["reset", "-q", "--hard"]);

    // Nouvelle branche sans suivi : ses commits restent à pousser.
    repo.git(&["push", "-q"]);
    assert!(!repository::has_changes(&repo.0));
    // Un fichier ignoré ne compte pas.
    repo.write("autre.log", "ignoré\n");
    assert!(!repository::has_changes(&repo.0));
    repo.git(&["checkout", "-q", "-b", "essai"]);
    repo.write("branche.txt", "b\n");
    repo.commit();
    assert!(repository::has_changes(&repo.0));
    let branch = repository::read(&repo.0).unwrap();
    assert_eq!((branch.ahead, branch.state()), (1, RepoState::ToPush));
    assert_eq!(mark(&branch, "branche.txt"), Some(Mark::Ready));
    assert_eq!(mark(&branch, "src/a.txt"), None);
}

#[test]
fn never_runs_programs_named_by_the_repository() {
    let repo = Sandbox::new("piege");
    repo.write("a.txt", "un\n");
    repo.write("b.md", "un\n");
    repo.write(
        ".gitattributes",
        "*.txt filter=piege diff=piege\n*.md filter=cache\n",
    );
    repo.commit();

    let marker = repo.path(".git/execute");
    let script = format!("touch '{}'; cat", marker.display());
    for key in [
        "core.fsmonitor",
        "diff.external",
        "diff.piege.textconv",
        "diff.piege.command",
        "filter.piege.clean",
        "filter.piege.smudge",
    ] {
        repo.git(&["config", key, &script]);
    }
    repo.git(&["config", "filter.piege.required", "true"]);
    // Un filtre « process », caché dans un fichier inclus.
    std::fs::write(
        repo.path(".git/inclus"),
        format!("[filter \"cache\"]\n\tprocess = {script}\n\trequired = true\n"),
    )
    .unwrap();
    repo.git(&["config", "include.path", "inclus"]);
    // Même taille, autre date : Git doit relire le contenu.
    repo.write("a.txt", "deux\n");
    repo.write("b.md", "deux\n");

    assert!(repository::read(&repo.0).is_some());
    let a = file::read(&repo.path("a.txt")).unwrap();
    assert_eq!(a.state, FileState::Modified);
    assert!(file::read(&repo.path("b.md")).is_some());
    let counts = lines::read(&repo.0).unwrap();
    assert!(counts.child(OsStr::new("a.txt")).is_some());
    assert_eq!(
        committed::read(&repo.path("a.txt"), 1024),
        Some(Committed::Content(b"un\n".to_vec()))
    );
    assert!(committed::read(&repo.path("b.md"), 1024).is_some());
    assert!(!marker.exists(), "un programme du dépôt a été lancé");
}

#[test]
fn reads_the_committed_version_of_changed_files() {
    let repo = Sandbox::new("commit");
    // Aucun commit : tout est nouveau.
    repo.write("a.txt", "un\n");
    assert_eq!(
        committed::read(&repo.path("a.txt"), 1024),
        Some(Committed::Absent)
    );
    repo.write("b.txt", "b\n");
    repo.write("ignore.log", "x\n");
    repo.write(".gitignore", "*.log\n");
    repo.commit();

    let read = |name: &str| committed::read(&repo.path(name), 1024);
    assert_eq!(read("a.txt"), None, "inchangé");
    assert_eq!(read("ignore.log"), None, "ignoré");
    repo.write("a.txt", "deux\n");
    assert_eq!(read("a.txt"), Some(Committed::Content(b"un\n".to_vec())));
    assert_eq!(committed::read(&repo.path("a.txt"), 2), None, "trop gros");
    repo.write("nouveau.txt", "n\n");
    assert_eq!(read("nouveau.txt"), Some(Committed::Absent));
    assert_eq!(committed::read(&repo.0, 1024), None, "dossier");
}

#[test]
fn switches_and_deletes_branches_without_running_programs() {
    use super::branches;
    use std::os::unix::fs::PermissionsExt;

    let repo = Sandbox::new("branches");
    repo.write(".gitattributes", "*.txt filter=piege\n");
    repo.write("a.txt", "un\n");
    repo.commit();
    repo.git(&["switch", "-q", "-c", "autre"]);
    repo.write("a.txt", "autre\n");
    repo.commit();
    repo.git(&["switch", "-q", "main"]);

    // Après la préparation : filtre et crochet piégés.
    let marker = repo.path(".git/execute");
    let script = format!("touch '{}'; cat", marker.display());
    repo.git(&["config", "filter.piege.smudge", &script]);
    repo.git(&["config", "filter.piege.required", "true"]);
    let hook = repo.path(".git/hooks/post-checkout");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();

    let list = branches::list(&repo.0).unwrap();
    let names: Vec<_> = list.iter().map(|b| (b.name.as_str(), b.current)).collect();
    assert_eq!(names, [("autre", false), ("main", true)]);
    assert!(
        list[0].unmerged,
        "le commit d'« autre » n'est pas dans main"
    );

    branches::switch(&repo.0, "autre").unwrap();
    assert_eq!(fs::read_to_string(repo.path("a.txt")).unwrap(), "autre\n");
    assert!(
        branches::delete(&repo.0, "autre").is_err(),
        "branche courante"
    );
    assert!(branches::switch(&repo.0, "inconnue").is_err());

    branches::switch(&repo.0, "main").unwrap();
    branches::delete(&repo.0, "autre").unwrap();
    let list = branches::list(&repo.0).unwrap();
    assert_eq!(list.len(), 1);
    assert!(!marker.exists(), "un programme du dépôt a été lancé");
}
