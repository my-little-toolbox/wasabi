//! Coller : copier ou déplacer un élément dans un dossier, en décidant quoi
//! faire si son nom y est déjà pris ([`OnConflict`]). Rien n'est jamais
//! écrasé : un élément remplacé part à la corbeille.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use super::operations::{
    self, Monitor, Moved, conflict, copy_tree, is_cancellation, remove_staging, rename_no_replace,
    staging_path, sync_parent,
};
use rustix::fs::{Access, access};

use super::removal;
use crate::model::clipboard::{ClipMode, OnConflict};

/// Ce qu'est devenu un élément collé.
#[derive(Debug, PartialEq, Eq)]
pub enum Pasted {
    /// Collé, à cet emplacement.
    Done(PathBuf),
    /// Déplacé dans le dossier où il était déjà : rien à faire.
    AlreadyThere,
    /// Nom déjà pris, et l'utilisateur a choisi de ne pas le coller.
    Skipped,
    /// Interrompu à la demande : rien n'a changé pour cet élément.
    Cancelled,
}

/// Où arrive l'élément.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arrival {
    /// Sous son nom, libre.
    Exact,
    /// Sous le premier nom libre : « nom », « nom (copie) », « nom (copie 2) »…
    FirstFree,
    /// Sous son nom, après avoir mis à la corbeille l'élément qui le porte.
    Replace,
}

/// Noms essayés pour garder les deux éléments, au-delà : erreur.
const MAX_COPIES: u32 = 1000;

/// Copie (`ClipMode::Copy`) ou déplace (`ClipMode::Cut`) `source` dans le
/// dossier `destination`. Une copie dans son propre dossier prend un nom
/// libre, sans conflit. L'emplacement rendu est dans `destination` tel
/// qu'il est écrit (liens non résolus).
pub fn paste(
    source: &Path,
    destination: &Path,
    mode: ClipMode,
    on_conflict: OnConflict,
    monitor: &mut dyn Monitor,
) -> io::Result<Pasted> {
    paste_real(source, destination, mode, on_conflict, monitor).map(|pasted| match pasted {
        Pasted::Done(target) => match target.file_name() {
            Some(name) => Pasted::Done(destination.join(name)),
            None => Pasted::Done(target),
        },
        other => other,
    })
}

fn paste_real(
    source: &Path,
    destination: &Path,
    mode: ClipMode,
    on_conflict: OnConflict,
    monitor: &mut dyn Monitor,
) -> io::Result<Pasted> {
    if monitor.cancelled() {
        return Ok(Pasted::Cancelled);
    }
    let (Some(name), Some(parent)) = (source.file_name(), source.parent()) else {
        return Err(io::Error::other("cet élément ne peut pas être collé"));
    };
    let metadata = fs::symlink_metadata(source)?;
    // Elle a pu disparaître pendant que la demande attendait son tour.
    if !fs::metadata(destination).is_ok_and(|m| m.is_dir()) {
        return Err(io::Error::other(
            "le dossier de destination n'existe pas ou plus",
        ));
    }
    // Chemins réels, sauf le dernier élément : un lien collé reste un lien.
    let real_destination = fs::canonicalize(destination)?;
    let real_source = fs::canonicalize(parent)?.join(name);
    if real_source.parent() == Some(real_destination.as_path()) {
        return match mode {
            ClipMode::Cut => Ok(Pasted::AlreadyThere),
            ClipMode::Copy => copy(source, &real_destination, Arrival::FirstFree, monitor),
        };
    }
    if metadata.is_dir() && real_destination.starts_with(&real_source) {
        return Err(io::Error::other(
            "impossible de coller un dossier dans lui-même",
        ));
    }
    let target = real_destination.join(name);
    let arrival = if fs::symlink_metadata(&target).is_err() {
        Arrival::Exact
    } else {
        match on_conflict {
            OnConflict::Refuse => return Err(conflict()),
            OnConflict::Skip => return Ok(Pasted::Skipped),
            OnConflict::KeepBoth => Arrival::FirstFree,
            OnConflict::Replace if real_source.starts_with(&target) => {
                return Err(io::Error::other(
                    "l'élément à remplacer contient celui qui est collé",
                ));
            }
            OnConflict::Replace => {
                // Sans droit d'écrire ici, l'élément en place partirait à la
                // corbeille pour rien.
                access(&real_destination, Access::WRITE_OK | Access::EXEC_OK)?;
                Arrival::Replace
            }
        }
    };
    match mode {
        ClipMode::Copy => copy(source, &real_destination, arrival, monitor),
        ClipMode::Cut => move_to(source, &real_destination, arrival, monitor),
    }
}

/// Emplacements de `destination` déjà pris par le nom d'un élément de
/// `sources`. Une copie dans son propre dossier n'est pas un conflit : elle
/// prend un nom libre.
pub fn conflicts(sources: &[PathBuf], destination: &Path) -> Vec<PathBuf> {
    let real = |p: &Path| fs::canonicalize(p).ok();
    let real_destination = real(destination);
    sources
        .iter()
        .filter(|source| source.parent().and_then(real) != real_destination)
        .filter_map(|source| source.file_name())
        .map(|name| destination.join(name))
        .filter(|target| fs::symlink_metadata(target).is_ok())
        .collect()
}

/// Volume à recopier pour coller `source` dans `destination`.
pub fn bytes_to_copy(
    source: &Path,
    destination: &Path,
    mode: ClipMode,
    monitor: &dyn Monitor,
) -> u64 {
    match mode {
        ClipMode::Copy => operations::tree_size(source, monitor),
        ClipMode::Cut => operations::bytes_to_copy(source, destination, monitor),
    }
}

fn move_to(
    source: &Path,
    destination: &Path,
    arrival: Arrival,
    monitor: &mut dyn Monitor,
) -> io::Result<Pasted> {
    let name = source.file_name().unwrap_or_default();
    let is_dir = fs::symlink_metadata(source)?.is_dir();
    let done = |moved: Moved, target: PathBuf| match moved {
        Moved::Done => Pasted::Done(target),
        Moved::AlreadyThere => Pasted::AlreadyThere,
        Moved::Cancelled => Pasted::Cancelled,
    };
    match arrival {
        Arrival::Exact => {
            let target = destination.join(name);
            Ok(done(operations::move_as(source, &target, monitor)?, target))
        }
        Arrival::Replace => {
            let target = destination.join(name);
            // Contrôlé avant de toucher à l'élément remplacé.
            super::guard::ensure_removable(source)?;
            removal::move_to_trash(&target).map_err(replace_error)?;
            Ok(done(operations::move_as(source, &target, monitor)?, target))
        }
        Arrival::FirstFree => {
            for n in 1..=MAX_COPIES {
                let target = destination.join(copy_name(name, n, is_dir));
                if fs::symlink_metadata(&target).is_ok() {
                    continue;
                }
                match operations::move_as(source, &target, monitor) {
                    // Pris entre-temps : nom suivant.
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                    other => return Ok(done(other?, target)),
                }
            }
            Err(no_free_name())
        }
    }
}

/// Copie dans un nom temporaire, puis met en place sans rien écraser.
/// Annulée ou en échec, il ne reste rien de la copie.
fn copy(
    source: &Path,
    destination: &Path,
    arrival: Arrival,
    monitor: &mut dyn Monitor,
) -> io::Result<Pasted> {
    let name = source.file_name().unwrap_or_default();
    let metadata = fs::symlink_metadata(source)?;
    let staging = staging_path(&destination.join(name))?;
    let copied = copy_tree(source, &staging, metadata.dev(), monitor);
    if monitor.cancelled() || copied.as_ref().is_err_and(is_cancellation) {
        return match remove_staging(&staging) {
            Ok(()) => Ok(Pasted::Cancelled),
            Err(e) => Err(io::Error::other(format!(
                "annulé, mais la copie partielle {} n'a pas pu être supprimée : {e}",
                staging.display()
            ))),
        };
    }
    let installed = copied.and_then(|()| install(&staging, destination, name, &metadata, arrival));
    match installed {
        Ok(target) => {
            let _ = sync_parent(&target);
            Ok(Pasted::Done(target))
        }
        Err(error) => Err(match remove_staging(&staging) {
            Ok(()) => error,
            Err(e) => io::Error::other(format!(
                "{error} ; la copie partielle {} n'a pas pu être supprimée : {e}",
                staging.display()
            )),
        }),
    }
}

/// Renomme la copie terminée à sa place. L'élément remplacé ne part à la
/// corbeille qu'une fois la copie complète.
fn install(
    staging: &Path,
    destination: &Path,
    name: &OsStr,
    metadata: &fs::Metadata,
    arrival: Arrival,
) -> io::Result<PathBuf> {
    match arrival {
        Arrival::Exact | Arrival::Replace => {
            let target = destination.join(name);
            if arrival == Arrival::Replace && fs::symlink_metadata(&target).is_ok() {
                removal::move_to_trash(&target).map_err(replace_error)?;
            }
            rename_no_replace(staging, &target)?;
            Ok(target)
        }
        Arrival::FirstFree => {
            for n in 0..=MAX_COPIES {
                let target = destination.join(copy_name(name, n, metadata.is_dir()));
                match rename_no_replace(staging, &target) {
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                    other => return other.map(|()| target),
                }
            }
            Err(no_free_name())
        }
    }
}

fn replace_error(error: io::Error) -> io::Error {
    io::Error::other(format!(
        "l'élément à remplacer n'a pas pu aller à la corbeille : {error}"
    ))
}

fn no_free_name() -> io::Error {
    io::Error::other("aucun nom libre pour garder les deux éléments")
}

/// Nom de la `n`-ième copie : `photo.jpg`, `photo (copie).jpg`,
/// `photo (copie 2).jpg`… L'extension d'un fichier reste à la fin
/// (`.tar.gz` comprise) ; un dossier n'en a pas.
pub fn copy_name(name: &OsStr, n: u32, is_dir: bool) -> OsString {
    if n == 0 {
        return name.to_owned();
    }
    let bytes = name.as_bytes();
    let split = if is_dir {
        bytes.len()
    } else {
        extension_start(bytes)
    };
    let (stem, extension) = bytes.split_at(split);
    let suffix = if n == 1 {
        " (copie)".to_owned()
    } else {
        format!(" (copie {n})")
    };
    let mut out = stem.to_vec();
    out.extend_from_slice(suffix.as_bytes());
    out.extend_from_slice(extension);
    OsString::from_vec(out)
}

/// Début de l'extension (longueur du nom s'il n'y en a pas). Un fichier
/// caché (`.bashrc`) n'a pas d'extension.
pub fn extension_start(name: &[u8]) -> usize {
    let Some(dot) = name.iter().rposition(|&b| b == b'.').filter(|&i| i > 0) else {
        return name.len();
    };
    let stem = &name[..dot];
    match stem.strip_suffix(b".tar") {
        Some(rest) if !rest.is_empty() => dot - 4,
        _ => dot,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    /// Annule après un nombre d'octets donné (`u64::MAX` : jamais).
    struct Probe {
        cancel_after: u64,
        copied: u64,
    }

    impl Monitor for Probe {
        fn cancelled(&self) -> bool {
            self.copied >= self.cancel_after
        }
        fn working_on(&mut self, _path: &Path) {}
        fn copied(&mut self, bytes: u64) {
            self.copied += bytes;
        }
    }

    fn never() -> Probe {
        Probe {
            cancel_after: u64::MAX,
            copied: 0,
        }
    }

    fn fresh(base: &Path, name: &str) -> PathBuf {
        let dir = base.join(format!("wasabi-paste-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn run(source: &Path, destination: &Path, mode: ClipMode, on: OnConflict) -> Pasted {
        paste(source, destination, mode, on, &mut never()).unwrap()
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn names_copies_like_a_file_manager() {
        let name = |s: &str, n, dir| copy_name(OsStr::new(s), n, dir).into_string().unwrap();
        assert_eq!(name("photo.jpg", 0, false), "photo.jpg");
        assert_eq!(name("photo.jpg", 1, false), "photo (copie).jpg");
        assert_eq!(name("photo.jpg", 2, false), "photo (copie 2).jpg");
        assert_eq!(name("a.tar.gz", 1, false), "a (copie).tar.gz");
        assert_eq!(name(".tar.gz", 1, false), ".tar (copie).gz");
        assert_eq!(name(".bashrc", 1, false), ".bashrc (copie)");
        assert_eq!(name("Makefile", 1, false), "Makefile (copie)");
        assert_eq!(name("v1.2", 1, true), "v1.2 (copie)");
    }

    #[test]
    fn copies_without_ever_overwriting() {
        let base = fresh(&std::env::temp_dir(), "copy");
        let (a, b) = (base.join("a"), base.join("b"));
        fs::create_dir_all(a.join("dossier/sous")).unwrap();
        fs::create_dir(&b).unwrap();
        fs::write(a.join("f.txt"), "source").unwrap();
        fs::write(a.join("dossier/sous/g"), "g").unwrap();
        symlink("f.txt", a.join("lien")).unwrap();
        fs::write(b.join("f.txt"), "cible").unwrap();

        // Conflit non prévu : refusé, rien ne change.
        let error = paste(
            &a.join("f.txt"),
            &b,
            ClipMode::Copy,
            OnConflict::Refuse,
            &mut never(),
        );
        assert_eq!(error.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(b.join("f.txt")).unwrap(), "cible");
        assert_eq!(names(&b), ["f.txt"]);

        // Ignorer : rien ne change non plus.
        let skipped = run(&a.join("f.txt"), &b, ClipMode::Copy, OnConflict::Skip);
        assert_eq!(skipped, Pasted::Skipped);

        // Garder les deux.
        let kept = run(&a.join("f.txt"), &b, ClipMode::Copy, OnConflict::KeepBoth);
        assert_eq!(kept, Pasted::Done(b.join("f (copie).txt")));
        let again = run(&a.join("f.txt"), &b, ClipMode::Copy, OnConflict::KeepBoth);
        assert_eq!(again, Pasted::Done(b.join("f (copie 2).txt")));
        assert_eq!(fs::read_to_string(b.join("f.txt")).unwrap(), "cible");
        assert_eq!(fs::read_to_string(a.join("f.txt")).unwrap(), "source");

        // Un dossier entier et un lien, qui reste un lien.
        let done = run(&a.join("dossier"), &b, ClipMode::Copy, OnConflict::Refuse);
        assert_eq!(done, Pasted::Done(b.join("dossier")));
        assert_eq!(fs::read_to_string(b.join("dossier/sous/g")).unwrap(), "g");
        run(&a.join("lien"), &b, ClipMode::Copy, OnConflict::Refuse);
        assert_eq!(fs::read_link(b.join("lien")).unwrap(), Path::new("f.txt"));
        assert!(a.join("dossier/sous/g").exists());

        // Dans son propre dossier : une copie à côté, sans question.
        let beside = run(&a.join("dossier"), &a, ClipMode::Copy, OnConflict::Refuse);
        assert_eq!(beside, Pasted::Done(a.join("dossier (copie)")));
        // Couper-coller au même endroit : rien à faire.
        let same = run(&a.join("f.txt"), &a, ClipMode::Cut, OnConflict::Refuse);
        assert_eq!(same, Pasted::AlreadyThere);

        // Jamais dans lui-même.
        for mode in [ClipMode::Copy, ClipMode::Cut] {
            let inside = paste(
                &a,
                &a.join("dossier"),
                mode,
                OnConflict::KeepBoth,
                &mut never(),
            );
            assert!(inside.is_err());
        }
        // Remplacer ce qui contient l'élément collé : refusé.
        fs::create_dir(base.join("x")).unwrap();
        fs::write(base.join("x/x"), "x").unwrap();
        for mode in [ClipMode::Copy, ClipMode::Cut] {
            let nested = paste(
                &base.join("x/x"),
                &base,
                mode,
                OnConflict::Replace,
                &mut never(),
            );
            assert!(nested.is_err());
            assert!(base.join("x/x").is_file());
        }
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn finds_the_names_already_taken() {
        let base = fresh(&std::env::temp_dir(), "conflicts");
        let (a, b) = (base.join("a"), base.join("b"));
        fs::create_dir_all(&a).unwrap();
        fs::create_dir(&b).unwrap();
        for name in ["f", "g"] {
            fs::write(a.join(name), "").unwrap();
        }
        fs::write(b.join("f"), "").unwrap();
        let sources = [a.join("f"), a.join("g")];
        assert_eq!(conflicts(&sources, &b), [b.join("f")]);
        // Dans leur propre dossier : pas de conflit.
        assert!(conflicts(&sources, &a).is_empty());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn moves_with_the_chosen_answer() {
        let base = fresh(&std::env::temp_dir(), "move");
        let (a, b) = (base.join("a"), base.join("b"));
        fs::create_dir_all(&a).unwrap();
        fs::create_dir(&b).unwrap();
        for name in ["f", "g", "h"] {
            fs::write(a.join(name), format!("{name} source")).unwrap();
            fs::write(b.join(name), format!("{name} cible")).unwrap();
        }
        let refused = paste(
            &a.join("f"),
            &b,
            ClipMode::Cut,
            OnConflict::Refuse,
            &mut never(),
        );
        assert!(refused.is_err());
        assert!(a.join("f").exists());
        assert_eq!(
            run(&a.join("f"), &b, ClipMode::Cut, OnConflict::Skip),
            Pasted::Skipped
        );
        assert!(a.join("f").exists());
        let kept = run(&a.join("g"), &b, ClipMode::Cut, OnConflict::KeepBoth);
        assert_eq!(kept, Pasted::Done(b.join("g (copie)")));
        assert!(!a.join("g").exists());
        assert_eq!(fs::read_to_string(b.join("g")).unwrap(), "g cible");
        assert_eq!(fs::read_to_string(b.join("g (copie)")).unwrap(), "g source");
        fs::remove_dir_all(base).unwrap();
    }

    /// La corbeille de l'utilisateur ne doit pas servir aux tests : seul le
    /// cas où elle est inutilisable est vérifié (rien n'est remplacé).
    #[test]
    fn replace_keeps_everything_when_the_trash_fails() {
        let base = fresh(&std::env::temp_dir(), "replace");
        let (a, b) = (base.join("a"), base.join("b"));
        fs::create_dir_all(&a).unwrap();
        fs::create_dir(&b).unwrap();
        fs::write(a.join("f"), "source").unwrap();
        fs::write(b.join("f"), "cible").unwrap();
        // Dossier de destination en lecture seule : l'élément en place ne
        // part pas à la corbeille pour rien.
        fs::set_permissions(&b, fs::Permissions::from_mode(0o555)).unwrap();
        for mode in [ClipMode::Copy, ClipMode::Cut] {
            let result = paste(&a.join("f"), &b, mode, OnConflict::Replace, &mut never());
            assert!(result.is_err());
            assert_eq!(fs::read_to_string(b.join("f")).unwrap(), "cible");
            assert_eq!(fs::read_to_string(a.join("f")).unwrap(), "source");
        }
        fs::set_permissions(&b, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(names(&b), ["f"]);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn cancelled_copy_leaves_nothing() {
        let base = fresh(&std::env::temp_dir(), "cancel");
        let (a, b) = (base.join("a"), base.join("b"));
        fs::create_dir_all(&a).unwrap();
        fs::create_dir(&b).unwrap();
        fs::write(a.join("gros"), vec![7; 3 * 1024 * 1024]).unwrap();
        let mut probe = Probe {
            cancel_after: 1024 * 1024,
            copied: 0,
        };
        let outcome = paste(&a, &b, ClipMode::Copy, OnConflict::Refuse, &mut probe).unwrap();
        assert_eq!(outcome, Pasted::Cancelled);
        assert!(names(&b).is_empty());
        assert_eq!(fs::metadata(a.join("gros")).unwrap().len(), 3 * 1024 * 1024);
        fs::remove_dir_all(base).unwrap();
    }

    /// Utilise `/dev/shm` pour disposer d'un second système de fichiers.
    #[test]
    fn copies_across_filesystems() {
        let shm = Path::new("/dev/shm");
        let temp = std::env::temp_dir();
        let device = |p: &Path| fs::metadata(p).map(|m| m.dev()).ok();
        if device(shm).is_none() || device(shm) == device(&temp) {
            eprintln!("test ignoré : pas de second système de fichiers");
            return;
        }
        let from = fresh(&temp, "xdev-from");
        let to = fresh(shm, "xdev-to");
        fs::create_dir(from.join("arbre")).unwrap();
        fs::write(from.join("arbre/f"), "contenu").unwrap();
        fs::write(to.join("arbre"), "fichier du même nom").unwrap();
        let kept = run(
            &from.join("arbre"),
            &to,
            ClipMode::Copy,
            OnConflict::KeepBoth,
        );
        assert_eq!(kept, Pasted::Done(to.join("arbre (copie)")));
        assert_eq!(
            fs::read_to_string(to.join("arbre (copie)/f")).unwrap(),
            "contenu"
        );
        assert_eq!(
            fs::read_to_string(to.join("arbre")).unwrap(),
            "fichier du même nom"
        );
        assert!(from.join("arbre/f").exists());
        fs::remove_dir_all(from).unwrap();
        fs::remove_dir_all(to).unwrap();
    }
}
