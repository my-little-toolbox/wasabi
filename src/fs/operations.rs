//! Opérations qui modifient le disque.
//!
//! Règle commune : on n'écrase jamais un fichier existant.

use std::ffi::OsStr;
use std::fs::{self, File, FileTimes, Metadata, OpenOptions, Permissions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use rustix::fs::{CWD, OFlags, RenameFlags, renameat_with};
use rustix::io::Errno;

#[derive(Debug, PartialEq, Eq)]
pub enum Moved {
    Done,
    /// L'élément était déjà dans le dossier de destination.
    AlreadyThere,
    /// Interrompu à la demande : ce qui n'était pas fait reste en place.
    Cancelled,
}

/// Suit une opération en cours et permet de l'interrompre.
pub trait Monitor {
    fn cancelled(&self) -> bool;
    /// Début du travail sur un élément (copie ou suppression).
    fn working_on(&mut self, path: &Path);
    /// Octets copiés depuis le dernier appel.
    fn copied(&mut self, bytes: u64);
}

/// Erreur qui signale une annulation demandée, et rien d'autre.
#[derive(Debug)]
struct CancelledError;

impl std::fmt::Display for CancelledError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("opération annulée")
    }
}

impl std::error::Error for CancelledError {}

pub(super) fn cancelled() -> io::Error {
    io::Error::other(CancelledError)
}

/// Vrai seulement pour l'erreur produite par [`cancelled`] : une vraie erreur
/// survenue pendant qu'on annulait reste une erreur.
pub(super) fn is_cancellation(error: &io::Error) -> bool {
    error
        .get_ref()
        .is_some_and(|inner| inner.is::<CancelledError>())
}

const BLOCK: usize = 1024 * 1024;
/// Intervalle de vidage sur le disque : la progression reste proche de la
/// réalité, même sur une clé USB lente.
const SYNC_EVERY: u64 = 32 * 1024 * 1024;

/// Volume à recopier pour déplacer `source` vers `destination` : zéro sur le
/// même système de fichiers, où un renommage suffit.
pub fn bytes_to_copy(source: &Path, destination: &Path, monitor: &dyn Monitor) -> u64 {
    match (fs::symlink_metadata(source), fs::metadata(destination)) {
        (Ok(a), Ok(b)) if a.dev() != b.dev() => tree_size(source, monitor),
        _ => 0,
    }
}

fn tree_size(path: &Path, monitor: &dyn Monitor) -> u64 {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return 0;
    };
    if metadata.is_file() {
        return metadata.len();
    }
    if !metadata.is_dir() || monitor.cancelled() {
        return 0;
    }
    fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|child| tree_size(&child.path(), monitor))
        .sum()
}

/// Déplace `source` dans le dossier `destination`, en gardant son nom.
///
/// Entre deux systèmes de fichiers, l'élément est copié en entier puis
/// l'original est supprimé seulement si toute la copie a réussi.
pub fn move_into(
    source: &Path,
    destination: &Path,
    monitor: &mut dyn Monitor,
) -> io::Result<Moved> {
    let Some(name) = source.file_name() else {
        return Err(io::Error::other("cet élément ne peut pas être déplacé"));
    };
    move_as(source, &destination.join(name), monitor)
}

/// Comme [`move_into`], mais vers `target` (dossier et nom) : la restauration
/// rend son nom d'origine à un élément renommé dans la corbeille.
pub fn move_as(source: &Path, target: &Path, monitor: &mut dyn Monitor) -> io::Result<Moved> {
    if monitor.cancelled() {
        return Ok(Moved::Cancelled);
    }
    let (Some(destination), Some(new_name)) = (target.parent(), target.file_name()) else {
        return Err(io::Error::other("destination invalide"));
    };
    let Some(plan) = plan_move(source, destination, new_name)? else {
        return Ok(Moved::AlreadyThere);
    };
    match rename_no_replace(source, &plan.target) {
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
            copy_then_remove(source, &plan.target, plan.device, monitor)
        }
        other => other.map(|()| Moved::Done),
    }
}

/// Ce qu'un déplacement autorisé doit faire.
struct Plan {
    /// Emplacement final, qui n'existe pas encore.
    target: PathBuf,
    /// Système de fichiers de la source.
    device: u64,
}

/// Contrôles avant tout déplacement. `None` : l'élément est déjà à destination.
fn plan_move(source: &Path, destination: &Path, new_name: &OsStr) -> io::Result<Option<Plan>> {
    let metadata = fs::symlink_metadata(source)?;
    let (Some(name), Some(parent)) = (source.file_name(), source.parent()) else {
        return Err(io::Error::other("cet élément ne peut pas être déplacé"));
    };
    super::guard::ensure_removable(source)?;
    // Elle a pu disparaître pendant que la demande attendait son tour.
    if !fs::metadata(destination).is_ok_and(|m| m.is_dir()) {
        return Err(io::Error::other(
            "le dossier de destination n'existe pas ou plus",
        ));
    }

    // Chemins réels : un lien symbolique ne doit pas tromper les contrôles.
    let real_parent = fs::canonicalize(parent)?;
    let real_destination = fs::canonicalize(destination)?;
    if real_parent == real_destination && name == new_name {
        return Ok(None);
    }
    if metadata.is_dir() && real_destination.starts_with(real_parent.join(name)) {
        return Err(io::Error::other(
            "impossible de déplacer un dossier dans lui-même",
        ));
    }
    if metadata.dev() != fs::metadata(&real_parent)?.dev() {
        return Err(io::Error::other(
            "un point de montage ne peut pas être déplacé",
        ));
    }

    let target = real_destination.join(new_name);
    if fs::symlink_metadata(&target).is_ok() {
        return Err(conflict());
    }
    Ok(Some(Plan {
        target,
        device: metadata.dev(),
    }))
}

fn conflict() -> io::Error {
    io::Error::new(
        io::ErrorKind::AlreadyExists,
        "un élément du même nom existe déjà à destination",
    )
}

/// Renommage atomique qui échoue si la cible existe.
fn rename_no_replace(source: &Path, target: &Path) -> io::Result<()> {
    match renameat_with(CWD, source, CWD, target, RenameFlags::NOREPLACE) {
        Ok(()) => Ok(()),
        Err(Errno::EXIST) => Err(conflict()),
        // Certains systèmes de fichiers (FUSE, NFS anciens) ignorent NOREPLACE.
        Err(Errno::INVAL | Errno::NOSYS | Errno::OPNOTSUPP) => link_then_unlink(source, target),
        Err(error) => Err(error.into()),
    }
}

/// Repli sans NOREPLACE. Un lien physique échoue si la cible existe, sans
/// fenêtre entre le contrôle et l'action ; un `rename` simple écraserait.
/// Un dossier n'a pas de lien physique : il n'y a alors aucun moyen sûr.
fn link_then_unlink(source: &Path, target: &Path) -> io::Result<()> {
    if fs::symlink_metadata(source)?.is_dir() {
        return Err(io::Error::other(
            "ce système de fichiers ne permet pas de déplacer un dossier \
             sans risque d'écraser la destination",
        ));
    }
    match fs::hard_link(source, target) {
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Err(conflict()),
        other => other?,
    }
    fs::remove_file(source)
}

/// Copie dans un nom temporaire, met en place, puis supprime l'original.
///
/// L'annulation n'est possible que pendant la copie : une fois celle-ci en
/// place, la suppression de l'original va jusqu'au bout.
fn copy_then_remove(
    source: &Path,
    target: &Path,
    device: u64,
    monitor: &mut dyn Monitor,
) -> io::Result<Moved> {
    let staging = staging_path(target)?;
    let copied = copy_tree(source, &staging, device, monitor);
    if monitor.cancelled() {
        // La copie partielle est la seule chose à supprimer.
        return match remove_staging(&staging) {
            Ok(()) => Ok(Moved::Cancelled),
            Err(e) => Err(io::Error::other(format!(
                "annulé, mais la copie partielle {} n'a pas pu être supprimée : {e}",
                staging.display()
            ))),
        };
    }
    // Les entrées de dossier aussi doivent être sur le disque avant de
    // supprimer l'original : sinon une clé retirée trop tôt perd tout.
    let installed = copied
        .and_then(|()| rename_no_replace(&staging, target))
        .and_then(|()| sync_parent(target));
    if let Err(error) = installed {
        return Err(match remove_staging(&staging) {
            Ok(()) => error,
            Err(e) => io::Error::other(format!(
                "{error} ; la copie partielle {} n'a pas pu être supprimée : {e}",
                staging.display()
            )),
        });
    }

    super::removal::remove_original(source, device, monitor).map_err(|e| {
        io::Error::other(format!(
            "copie réussie, mais l'original n'a pas pu être entièrement supprimé : {e}"
        ))
    })?;
    Ok(Moved::Done)
}

fn staging_path(target: &Path) -> io::Result<PathBuf> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let parent = target
        .parent()
        .ok_or_else(|| io::Error::other("destination sans dossier"))?;
    Ok(parent.join(format!(
        ".wasabi-partiel-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )))
}

/// Copie récursive qui ne suit pas les liens et ne remplace rien.
fn copy_tree(
    source: &Path,
    target: &Path,
    device: u64,
    monitor: &mut dyn Monitor,
) -> io::Result<()> {
    if monitor.cancelled() {
        return Err(cancelled());
    }
    let metadata = fs::symlink_metadata(source)?;
    // La suppression qui suit ne doit pas vider un disque monté dans le dossier.
    if metadata.dev() != device {
        return Err(io::Error::other("le dossier contient un point de montage"));
    }
    let kind = metadata.file_type();

    if kind.is_symlink() {
        symlink(fs::read_link(source)?, target)
    } else if kind.is_dir() {
        fs::create_dir(target)?;
        for child in fs::read_dir(source)? {
            let child = child?;
            copy_tree(
                &child.path(),
                &target.join(child.file_name()),
                device,
                monitor,
            )?;
        }
        // Après le contenu : sinon la date changerait, et un dossier en lecture
        // seule ne pourrait pas être rempli.
        let directory = File::open(target)?;
        let _ = directory.set_times(times(&metadata));
        directory.sync_all()?;
        fs::set_permissions(target, permissions(&metadata))
    } else if kind.is_file() {
        monitor.working_on(source);
        copy_file(source, target, &metadata, monitor)
    } else {
        Err(special_file())
    }
}

fn copy_file(
    source: &Path,
    target: &Path,
    metadata: &Metadata,
    monitor: &mut dyn Monitor,
) -> io::Result<()> {
    // Sans suivre de lien ni attendre sur un tube : l'élément a pu être
    // remplacé depuis le contrôle de son type.
    let mut input = OpenOptions::new()
        .read(true)
        .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32)
        .open(source)?;
    if !input.metadata()?.is_file() {
        return Err(special_file());
    }
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(target)?;
    copy_content(&mut input, &mut output, monitor)?;
    let _ = output.set_permissions(permissions(metadata));
    let _ = output.set_times(times(metadata));
    // Les données doivent être sur le disque avant de supprimer l'original.
    output.sync_all()
}

fn special_file() -> io::Error {
    io::Error::other("les fichiers spéciaux ne peuvent pas changer de disque")
}

/// Rend durable la création ou le renommage de `path` dans son dossier.
fn sync_parent(path: &Path) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("destination sans dossier"))?;
    File::open(parent)?.sync_all()
}

/// Copie par blocs, interruptible entre deux blocs.
fn copy_content(input: &mut File, output: &mut File, monitor: &mut dyn Monitor) -> io::Result<()> {
    let mut buffer = vec![0; BLOCK];
    let mut unsynced = 0;
    loop {
        if monitor.cancelled() {
            return Err(cancelled());
        }
        let read = match input.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(read) => read,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        output.write_all(&buffer[..read])?;
        unsynced += read as u64;
        if unsynced >= SYNC_EVERY {
            output.sync_data()?;
            unsynced = 0;
        }
        monitor.copied(read as u64);
    }
}

fn permissions(metadata: &Metadata) -> Permissions {
    Permissions::from_mode(metadata.mode() & 0o7777)
}

fn times(metadata: &Metadata) -> FileTimes {
    let mut times = FileTimes::new();
    if let Ok(modified) = metadata.modified() {
        times = times.set_modified(modified);
    }
    if let Ok(accessed) = metadata.accessed() {
        times = times.set_accessed(accessed);
    }
    times
}

/// Supprime la copie partielle ; absente, il n'y a rien à faire.
fn remove_staging(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(metadata) => super::removal::remove_original(path, metadata.dev(), &mut Silent),
    }
}

/// Suivi muet, jamais annulé.
struct Silent;

impl Monitor for Silent {
    fn cancelled(&self) -> bool {
        false
    }
    fn working_on(&mut self, _path: &Path) {}
    fn copied(&mut self, _bytes: u64) {}
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn run(source: &Path, destination: &Path) -> io::Result<Moved> {
        let mut probe = Probe {
            cancel_after: u64::MAX,
            copied: 0,
        };
        move_into(source, destination, &mut probe)
    }

    fn fresh(base: &Path, name: &str) -> PathBuf {
        let dir = base.join(format!("wasabi-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn moves_without_ever_overwriting() {
        let base = fresh(&std::env::temp_dir(), "move");
        let (a, b) = (base.join("a"), base.join("b"));
        fs::create_dir_all(a.join("sub")).unwrap();
        fs::create_dir(&b).unwrap();
        fs::write(a.join("f"), "source").unwrap();
        fs::write(b.join("f"), "cible").unwrap();

        let error = run(&a.join("f"), &b).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(a.join("f")).unwrap(), "source");
        assert_eq!(fs::read_to_string(b.join("f")).unwrap(), "cible");

        // Un dossier du même nom, même vide, n'est pas remplacé non plus.
        fs::create_dir(b.join("sub")).unwrap();
        assert!(run(&a.join("sub"), &b).is_err());

        assert_eq!(run(&a.join("f"), &a).unwrap(), Moved::AlreadyThere);
        assert!(run(&a, &a).is_err());
        assert!(run(&a, &a.join("sub")).is_err());
        symlink(a.join("sub"), b.join("lien")).unwrap();
        assert!(run(&a, &b.join("lien")).is_err());

        fs::remove_file(b.join("f")).unwrap();
        assert_eq!(run(&a.join("f"), &b).unwrap(), Moved::Done);
        assert!(!a.join("f").exists());
        assert_eq!(fs::read_to_string(b.join("f")).unwrap(), "source");
        fs::remove_dir_all(base).unwrap();
    }

    /// Utilise `/dev/shm` pour disposer d'un second système de fichiers.
    #[test]
    fn moves_across_filesystems() {
        let shm = Path::new("/dev/shm");
        let temp = std::env::temp_dir();
        let device = |p: &Path| fs::metadata(p).map(|m| m.dev()).ok();
        if device(shm).is_none() || device(shm) == device(&temp) {
            eprintln!("test ignoré : pas de second système de fichiers");
            return;
        }
        let from = fresh(&temp, "xdev-from");
        let to = fresh(shm, "xdev-to");
        let tree = from.join("arbre");
        fs::create_dir_all(tree.join("lecture-seule")).unwrap();
        fs::write(tree.join("lecture-seule/dedans"), "x").unwrap();
        fs::set_permissions(tree.join("lecture-seule"), Permissions::from_mode(0o555)).unwrap();
        fs::write(tree.join("f"), "contenu").unwrap();
        symlink("f", tree.join("lien")).unwrap();
        let modified = fs::metadata(tree.join("f")).unwrap().modified().unwrap();

        // Un échec en cours de copie laisse tout comme avant.
        let socket = std::os::unix::net::UnixListener::bind(tree.join("socket")).unwrap();
        assert!(run(&tree, &to).is_err());
        assert!(tree.join("f").exists());
        assert_eq!(fs::read_dir(&to).unwrap().count(), 0);
        drop(socket);
        fs::remove_file(tree.join("socket")).unwrap();

        // Annulation en pleine copie : l'original reste, la destination est vide.
        fs::write(tree.join("gros"), vec![7; 3 * BLOCK]).unwrap();
        let mut probe = Probe {
            cancel_after: BLOCK as u64,
            copied: 0,
        };
        let size = bytes_to_copy(&tree, &to, &probe);
        assert_eq!(size, 3 * BLOCK as u64 + "contenu".len() as u64 + 1);
        let outcome = move_into(&tree, &to, &mut probe).unwrap();
        assert_eq!(outcome, Moved::Cancelled);
        assert_eq!(
            fs::metadata(tree.join("gros")).unwrap().len(),
            3 * BLOCK as u64
        );
        assert_eq!(fs::read_dir(&to).unwrap().count(), 0);

        assert_eq!(run(&tree, &to).unwrap(), Moved::Done);
        assert!(!tree.exists());
        let moved = to.join("arbre");
        assert_eq!(fs::read_to_string(moved.join("f")).unwrap(), "contenu");
        assert_eq!(fs::read_link(moved.join("lien")).unwrap(), Path::new("f"));
        let locked = moved.join("lecture-seule");
        assert_eq!(fs::read_to_string(locked.join("dedans")).unwrap(), "x");
        assert_eq!(fs::metadata(&locked).unwrap().mode() & 0o777, 0o555);
        fs::set_permissions(&locked, Permissions::from_mode(0o755)).unwrap();
        let kept = fs::metadata(moved.join("f")).unwrap().modified().unwrap();
        assert_eq!(kept, modified);

        fs::remove_dir_all(from).unwrap();
        fs::remove_dir_all(to).unwrap();
    }

    /// Repli des systèmes de fichiers sans `RENAME_NOREPLACE`.
    #[test]
    fn fallback_never_overwrites() {
        let base = fresh(&std::env::temp_dir(), "fallback");
        fs::write(base.join("a"), "a").unwrap();
        fs::write(base.join("b"), "b").unwrap();
        let error = link_then_unlink(&base.join("a"), &base.join("b")).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(base.join("b")).unwrap(), "b");

        link_then_unlink(&base.join("a"), &base.join("c")).unwrap();
        assert!(!base.join("a").exists());
        assert_eq!(fs::read_to_string(base.join("c")).unwrap(), "a");

        // Un dossier : aucun moyen sûr, on refuse.
        fs::create_dir(base.join("d")).unwrap();
        assert!(link_then_unlink(&base.join("d"), &base.join("e")).is_err());
        assert!(base.join("d").is_dir());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn only_cancellation_is_cancellation() {
        assert!(is_cancellation(&cancelled()));
        assert!(!is_cancellation(&io::Error::other("opération annulée")));
        assert!(!is_cancellation(&io::Error::from(
            io::ErrorKind::PermissionDenied
        )));
    }
}
