//! Propriétés d'un élément : lecture, et changement de ses droits, de son
//! propriétaire ou de son groupe. Appelé par un fil d'arrière-plan
//! (`app/properties.rs`), jamais par celui de l'interface.
//!
//! Une modification ne suit jamais un lien symbolique et ne touche que
//! l'élément affiché : il est ouvert sans le suivre (`O_PATH | O_NOFOLLOW`),
//! puis reconnu par son disque, son numéro d'inode et sa date de création
//! avant tout changement.

use std::fs::{File, Metadata};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use rustix::fs::{AtFlags, CWD, OFlags};
use rustix::process::{Gid, Uid};

use super::accounts::Accounts;
use super::entry::FileEntry;
use super::trash_bin;
use crate::model::properties::{Account, Change, Identity, Mode, Properties};

impl Identity {
    fn of(metadata: &Metadata) -> Self {
        Self {
            device: metadata.dev(),
            inode: metadata.ino(),
            created: metadata.created().ok(),
        }
    }
}

pub fn read(path: &Path) -> io::Result<Properties> {
    let own = std::fs::symlink_metadata(path)?;
    let entry = FileEntry::from_path(path.to_path_buf())
        .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
    let is_link = own.file_type().is_symlink();
    let is_folder = entry.is_dir();
    // Un dossier illisible n'a pas de nombre d'éléments.
    let children = is_folder
        .then(|| std::fs::read_dir(path).ok().map(Iterator::count))
        .flatten();

    let accounts = Accounts::read();
    let me = rustix::process::geteuid();
    let root = me.is_root();
    let owns = root || me.as_raw() == own.uid();
    let in_trash = trash_bin::contains(path);
    let editable = owns && !is_link && !in_trash;
    let owner = accounts.user(own.uid());
    let group = accounts.group(own.gid());
    let owners = if root {
        accounts.users.clone()
    } else {
        vec![owner.clone()]
    };
    let groups = choosable_groups(&accounts, root, &group);

    Ok(Properties {
        identity: Identity::of(&own),
        is_link,
        is_folder,
        size: if is_folder { 0 } else { entry.size },
        children,
        modified: own.modified().ok(),
        accessed: own.accessed().ok(),
        created: own.created().ok(),
        mode: Mode::new(own.mode()),
        owner,
        group,
        owners,
        groups,
        can_change_mode: editable,
        can_change_group: editable,
        can_change_owner: editable && root,
        in_trash,
        entry,
    })
}

/// Groupes que l'utilisateur peut donner à un élément qui lui appartient :
/// les siens (tous pour root), et toujours le groupe actuel.
fn choosable_groups(accounts: &Accounts, root: bool, current: &Account) -> Vec<Account> {
    let mut groups: Vec<Account> = if root {
        accounts.groups.clone()
    } else {
        let mut ids: Vec<u32> = rustix::process::getgroups()
            .unwrap_or_default()
            .into_iter()
            .map(Gid::as_raw)
            .collect();
        ids.push(rustix::process::getegid().as_raw());
        ids.into_iter().map(|id| accounts.group(id)).collect()
    };
    groups.push(current.clone());
    groups.sort_by(|a, b| a.name.cmp(&b.name));
    groups.dedup_by_key(|g| g.id);
    groups
}

/// Applique `change` à l'élément `path`, s'il est toujours celui qui a été
/// lu. Le propriétaire et le groupe d'abord : leur changement peut retirer
/// les bits setuid et setgid, que les droits demandés remettent.
pub fn apply(path: &Path, change: &Change) -> io::Result<()> {
    let file = File::from(rustix::fs::open(
        path,
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        rustix::fs::Mode::empty(),
    )?);
    let metadata = file.metadata()?;
    if Identity::of(&metadata) != change.identity {
        return Err(io::Error::other(
            "l'élément a été remplacé depuis l'ouverture de la fenêtre",
        ));
    }
    if metadata.file_type().is_symlink() {
        return Err(io::Error::other(
            "un lien symbolique n'a pas de droits propres",
        ));
    }
    if change.owner.is_some() || change.group.is_some() {
        rustix::fs::chownat(
            &file,
            "",
            change.owner.map(Uid::from_raw),
            change.group.map(Gid::from_raw),
            AtFlags::EMPTY_PATH,
        )?;
    }
    if let Some(mode) = change.mode {
        // `fchmod` refuse un descripteur `O_PATH` : passer par son lien
        // dans /proc, qui désigne l'inode ouvert et non un chemin.
        let proc = format!("/proc/self/fd/{}", file.as_raw_fd());
        let mode = rustix::fs::Mode::from_raw_mode(mode.0);
        rustix::fs::chmodat(CWD, proc.as_str(), mode, AtFlags::empty())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("wasabi-properties-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn mode_of(path: &Path) -> u32 {
        std::fs::symlink_metadata(path)
            .unwrap()
            .permissions()
            .mode()
            & 0o7777
    }

    #[test]
    fn reads_a_file_and_changes_its_mode() {
        let dir = scratch("mode");
        let file = dir.join("a.txt");
        std::fs::write(&file, "bonjour").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        let properties = read(&file).unwrap();
        assert_eq!(properties.size, 7);
        assert_eq!(properties.mode, Mode(0o644));
        assert!(properties.can_change_mode);
        assert!(!properties.is_link);
        assert!(
            properties
                .groups
                .iter()
                .any(|g| g.id == properties.group.id)
        );

        let mut mode = properties.mode;
        mode.0 = 0o600;
        let id = properties.owner.id;
        let change = Change::between(&properties, mode, id, properties.group.id).unwrap();
        apply(&file, &change).unwrap();
        assert_eq!(mode_of(&file), 0o600);
        // Rien de changé : pas de demande.
        let properties = read(&file).unwrap();
        assert!(Change::between(&properties, properties.mode, id, properties.group.id).is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn counts_the_children_of_a_folder() {
        let dir = scratch("folder");
        std::fs::write(dir.join("a"), "").unwrap();
        std::fs::create_dir(dir.join("b")).unwrap();
        let properties = read(&dir).unwrap();
        assert!(properties.is_folder);
        assert_eq!(properties.children, Some(2));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn never_follows_a_link_nor_touches_a_replacement() {
        let dir = scratch("link");
        let target = dir.join("cible");
        std::fs::write(&target, "").unwrap();
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o644)).unwrap();
        let link = dir.join("lien");
        std::os::unix::fs::symlink(&target, &link).unwrap();

        let properties = read(&link).unwrap();
        assert!(properties.is_link);
        assert!(!properties.can_change_mode && !properties.can_change_group);
        let change = Change {
            identity: properties.identity,
            mode: Some(Mode(0o600)),
            owner: None,
            group: None,
        };
        assert!(apply(&link, &change).is_err());
        assert_eq!(mode_of(&target), 0o644);

        // Le fichier lu a été remplacé par un autre du même nom, qui peut
        // recevoir son numéro d'inode. Les dates de création avancent par
        // pas de quelques millisecondes : attendre qu'elles diffèrent.
        let properties = read(&target).unwrap();
        std::fs::remove_file(&target).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        std::fs::write(&target, "").unwrap();
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o644)).unwrap();
        let change = Change {
            identity: properties.identity,
            ..change
        };
        assert!(apply(&target, &change).is_err());
        assert_eq!(mode_of(&target), 0o644);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
