//! Renommer un élément dans son dossier, sans jamais rien écraser.

use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::operations::{self, Monitor, Moved};
use crate::model::rename::check_name;

/// Renomme `source` en `name`, dans le même dossier. Rend le nouveau chemin.
///
/// Passe par `operations::move_as` : mêmes garde-fous qu'un déplacement
/// (dossier personnel, points de montage, aucun écrasement). Sur un système
/// de fichiers insensible à la casse (clé FAT), `Photo.JPG` → `photo.jpg`
/// désigne le même fichier : le renommage passe par un nom temporaire.
pub fn rename(
    source: &Path,
    name: &str,
    monitor: &mut dyn Monitor,
) -> io::Result<(Moved, PathBuf)> {
    check_name(name).map_err(io::Error::other)?;
    let Some(parent) = source.parent().filter(|_| source.file_name().is_some()) else {
        return Err(io::Error::other("cet élément ne peut pas être renommé"));
    };
    let target = parent.join(name);
    match operations::move_as(source, &target, monitor) {
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists && same_file(source, &target) => {
            through_temporary(source, &target, monitor).map(|moved| (moved, target))
        }
        other => other.map(|moved| (moved, target)),
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.symlink_metadata(), b.symlink_metadata()) {
        (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
        _ => false,
    }
}

/// `source` → nom temporaire → `target`. Si la seconde étape échoue,
/// l'élément reprend son nom.
fn through_temporary(source: &Path, target: &Path, monitor: &mut dyn Monitor) -> io::Result<Moved> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let temporary = source.with_file_name(format!(".wasabi-renommage-{}-{n}", std::process::id()));
    match operations::move_as(source, &temporary, monitor)? {
        Moved::Done => {}
        other => return Ok(other),
    }
    operations::move_as(&temporary, target, monitor).or_else(|e| {
        operations::move_as(&temporary, source, monitor)?;
        Err(e)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    struct Quiet(bool);

    impl Monitor for Quiet {
        fn cancelled(&self) -> bool {
            self.0
        }
        fn working_on(&mut self, _: &Path) {}
        fn copied(&mut self, _: u64) {}
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("wasabi-rename-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn renames_without_overwriting() {
        let dir = scratch("conflict");
        std::fs::write(dir.join("a.txt"), "a").unwrap();
        std::fs::write(dir.join("b.txt"), "b").unwrap();
        let mut monitor = Quiet(false);

        let error = rename(&dir.join("a.txt"), "b.txt", &mut monitor).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read_to_string(dir.join("b.txt")).unwrap(), "b");

        let (moved, target) = rename(&dir.join("a.txt"), "c.txt", &mut monitor).unwrap();
        assert_eq!((moved, target.clone()), (Moved::Done, dir.join("c.txt")));
        assert_eq!(std::fs::read_to_string(target).unwrap(), "a");
        assert!(!dir.join("a.txt").exists());

        for bad in ["", ".", "..", "x/y"] {
            assert!(
                rename(&dir.join("c.txt"), bad, &mut monitor).is_err(),
                "{bad:?}"
            );
        }
        assert!(dir.join("c.txt").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn renames_links_and_folders_themselves() {
        let dir = scratch("links");
        std::fs::create_dir(dir.join("dossier")).unwrap();
        std::fs::write(dir.join("dossier/f"), "f").unwrap();
        symlink("dossier", dir.join("lien")).unwrap();
        let mut monitor = Quiet(false);

        rename(&dir.join("lien"), "autre lien", &mut monitor).unwrap();
        let link = dir.join("autre lien");
        assert!(link.symlink_metadata().unwrap().is_symlink());
        assert_eq!(std::fs::read_link(&link).unwrap(), Path::new("dossier"));

        rename(&dir.join("dossier"), "renommé", &mut monitor).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("renommé/f")).unwrap(), "f");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn cancelled_leaves_everything_in_place() {
        let dir = scratch("cancel");
        std::fs::write(dir.join("a"), "a").unwrap();
        let (moved, _) = rename(&dir.join("a"), "b", &mut Quiet(true)).unwrap();
        assert_eq!(moved, Moved::Cancelled);
        assert!(dir.join("a").exists() && !dir.join("b").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn same_name_is_nothing_to_do() {
        let dir = scratch("same");
        std::fs::write(dir.join("a"), "a").unwrap();
        let (moved, _) = rename(&dir.join("a"), "a", &mut Quiet(false)).unwrap();
        assert_eq!(moved, Moved::AlreadyThere);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
