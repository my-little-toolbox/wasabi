//! Mise à la corbeille (norme freedesktop) et suppression définitive.

use std::ffi::{CStr, CString, OsStr};
use std::io;
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use rustix::fs::{
    Access, AtFlags, CWD, Dir, FileType, Mode, OFlags, access, fchmod, fstat, openat, statat,
    unlinkat,
};

use super::guard::{ensure_removable, mount_point_of};
use super::operations::{Monitor, Moved, cancelled, is_cancellation};

pub fn move_to_trash(path: &Path) -> io::Result<()> {
    if super::trash_bin::contains(path) {
        return Err(io::Error::other(
            "déjà dans la corbeille. Maj+Suppr supprime définitivement.",
        ));
    }
    ensure_removable(path)?;
    ensure_trash_on_same_disk(path)?;
    trash::delete(path).map_err(|e| {
        io::Error::other(format!(
            "mise à la corbeille impossible ({e}). Maj+Suppr supprime définitivement."
        ))
    })
}

/// La crate `trash` se replie sur la corbeille personnelle quand celle du
/// disque est inaccessible, en recopiant l'élément sans précaution ni
/// annulation. On refuse ce cas avant de lui confier quoi que ce soit.
fn ensure_trash_on_same_disk(path: &Path) -> io::Result<()> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(io::Error::other("la racine ne peut pas être retirée"));
    };
    let real = std::fs::canonicalize(parent)?.join(name);
    let device = std::fs::symlink_metadata(&real)?.dev();
    if home_trash_device() == Some(device) {
        return Ok(());
    }
    let topdir = mount_point_of(&real)?;
    if volume_trash_usable(&topdir) {
        return Ok(());
    }
    Err(io::Error::other(format!(
        "ce disque n'a pas de corbeille utilisable ({}). Maj+Suppr supprime définitivement.",
        topdir.display()
    )))
}

/// Disque de `$XDG_DATA_HOME/Trash` (ou de son premier parent existant).
fn home_trash_device() -> Option<u64> {
    super::trash_bin::home_trash()?
        .ancestors()
        .find_map(|p| std::fs::metadata(p).ok())
        .map(|m| m.dev())
}

/// `$topdir/.Trash/$uid`, `$topdir/.Trash-$uid`, ou un `$topdir` où l'on peut
/// créer ce dernier (norme freedesktop).
fn volume_trash_usable(topdir: &Path) -> bool {
    let uid = rustix::process::getuid().as_raw();
    let writable_dir = |p: &Path| {
        std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir())
            && access(p, Access::WRITE_OK | Access::EXEC_OK).is_ok()
    };
    let shared = topdir.join(".Trash");
    let shared_ok = std::fs::symlink_metadata(&shared)
        .is_ok_and(|m| m.is_dir() && m.mode() & 0o1000 != 0)
        && writable_dir(&shared.join(uid.to_string()));
    shared_ok || writable_dir(&topdir.join(format!(".Trash-{uid}"))) || writable_dir(topdir)
}

/// Supprime définitivement, sans jamais suivre un lien ni entrer dans un autre
/// système de fichiers. Chaque dossier est ouvert depuis son parent : un lien
/// substitué en cours de route ne détourne pas la suppression.
///
/// Une annulation laisse en place ce qui n'a pas encore été supprimé.
pub fn delete_permanently(path: &Path, monitor: &mut dyn Monitor) -> io::Result<Moved> {
    ensure_removable(path)?;
    let (parent, name) = open_parent(path)?;
    let device = statat(&parent, name.as_c_str(), AtFlags::SYMLINK_NOFOLLOW)?.st_dev;
    let walk = Walk {
        device,
        unlock: false,
    };
    match walk.delete_at(parent.as_fd(), &name, path, monitor) {
        Err(e) if is_cancellation(&e) => Ok(Moved::Cancelled),
        other => other.map(|()| Moved::Done),
    }
}

/// Supprime l'original d'un déplacement une fois sa copie en place (ou une
/// copie partielle). Va jusqu'au bout quoi que dise `monitor` et débloque les
/// dossiers en lecture seule, que la copie a reproduits à l'identique.
pub(super) fn remove_original(
    path: &Path,
    device: u64,
    monitor: &mut dyn Monitor,
) -> io::Result<()> {
    struct Uncancellable<'a>(&'a mut dyn Monitor);
    impl Monitor for Uncancellable<'_> {
        fn cancelled(&self) -> bool {
            false
        }
        fn working_on(&mut self, path: &Path) {
            self.0.working_on(path);
        }
        fn copied(&mut self, bytes: u64) {
            self.0.copied(bytes);
        }
    }
    let (parent, name) = open_parent(path)?;
    let walk = Walk {
        device,
        unlock: true,
    };
    walk.delete_at(parent.as_fd(), &name, path, &mut Uncancellable(monitor))
}

fn open_parent(path: &Path) -> io::Result<(rustix::fd::OwnedFd, CString)> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(io::Error::other("la racine ne peut pas être supprimée"));
    };
    let parent = openat(CWD, parent, directory_flags(), Mode::empty())?;
    Ok((parent, CString::new(name.as_bytes())?))
}

fn directory_flags() -> OFlags {
    OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC
}

/// Parcours de suppression par descripteurs.
struct Walk {
    /// On ne sort jamais de ce système de fichiers.
    device: u64,
    /// Rendre modifiables les dossiers en lecture seule avant de les vider.
    unlock: bool,
}

impl Walk {
    fn delete_at(
        &self,
        parent: BorrowedFd<'_>,
        name: &CStr,
        shown: &Path,
        monitor: &mut dyn Monitor,
    ) -> io::Result<()> {
        if monitor.cancelled() {
            return Err(cancelled());
        }
        let stat = statat(parent, name, AtFlags::SYMLINK_NOFOLLOW)?;
        if FileType::from_raw_mode(stat.st_mode) != FileType::Directory {
            monitor.working_on(shown);
            unlinkat(parent, name, AtFlags::empty())?;
            return Ok(());
        }
        let other_disk = || {
            io::Error::other(format!(
                "{} est sur un autre système de fichiers",
                shown.display()
            ))
        };
        if stat.st_dev != self.device {
            return Err(other_disk());
        }
        let directory = openat(
            parent,
            name,
            directory_flags() | OFlags::NOFOLLOW,
            Mode::empty(),
        )?;
        // Ce qu'on a ouvert doit être ce qu'on a examiné : un disque monté
        // entre-temps à cet endroit n'est pas vidé.
        let opened = fstat(&directory)?;
        if opened.st_dev != stat.st_dev || opened.st_ino != stat.st_ino {
            return Err(other_disk());
        }
        if self.unlock && opened.st_mode & 0o300 != 0o300 {
            fchmod(&directory, Mode::from_raw_mode(opened.st_mode | 0o700))?;
        }
        let mut children = Vec::new();
        for entry in Dir::read_from(&directory)? {
            let entry = entry?;
            let child = entry.file_name();
            if child != c"." && child != c".." {
                children.push(child.to_owned());
            }
        }
        for child in children {
            let path = shown.join(OsStr::from_bytes(child.to_bytes()));
            self.delete_at(directory.as_fd(), &child, &path, monitor)?;
        }
        unlinkat(parent, name, AtFlags::REMOVEDIR)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::symlink;

    struct Probe {
        /// Annule avant le fichier de ce rang.
        stop_after: usize,
        seen: usize,
    }

    impl Monitor for Probe {
        fn cancelled(&self) -> bool {
            self.seen >= self.stop_after
        }
        fn working_on(&mut self, _path: &Path) {
            self.seen += 1;
        }
        fn copied(&mut self, _bytes: u64) {}
    }

    #[test]
    fn deletes_without_following_links() {
        let base = std::env::temp_dir().join(format!("wasabi-delete-{}", std::process::id()));
        let (victim, kept) = (base.join("victime"), base.join("garde"));
        fs::create_dir_all(victim.join("sous")).unwrap();
        fs::create_dir_all(&kept).unwrap();
        fs::write(kept.join("precieux"), "x").unwrap();
        fs::write(victim.join("a"), "a").unwrap();
        fs::write(victim.join("sous/b"), "b").unwrap();
        symlink(&kept, victim.join("sous/lien")).unwrap();

        let mut stopped = Probe {
            stop_after: 1,
            seen: 0,
        };
        let outcome = delete_permanently(&victim, &mut stopped).unwrap();
        assert_eq!(outcome, Moved::Cancelled);
        assert!(victim.exists());

        let mut full = Probe {
            stop_after: usize::MAX,
            seen: 0,
        };
        assert_eq!(delete_permanently(&victim, &mut full).unwrap(), Moved::Done);
        assert!(!victim.exists());
        assert!(kept.join("precieux").exists());

        // Un lien sélectionné : seul le lien disparaît.
        symlink(&kept, base.join("raccourci")).unwrap();
        delete_permanently(&base.join("raccourci"), &mut full).unwrap();
        assert!(kept.join("precieux").exists());
        assert!(fs::symlink_metadata(base.join("raccourci")).is_err());
        fs::remove_dir_all(base).unwrap();
    }
}
