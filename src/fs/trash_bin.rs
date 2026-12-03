//! Corbeille personnelle (norme freedesktop) : `$XDG_DATA_HOME/Trash`, par
//! défaut `~/.local/share/Trash`. Les éléments sont dans `files/`, leur
//! emplacement d'origine dans `info/<nom>.trashinfo`.
//!
//! Wasabi affiche `files/` comme un dossier. On ne peut qu'y supprimer
//! définitivement, restaurer, ou tout vider : y déposer, créer ou couper
//! laisserait des éléments sans `.trashinfo`, ou des `.trashinfo` sans
//! élément.

use std::collections::HashMap;
use std::ffi::OsString;
use std::io;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::operations::{self, Monitor, Moved};

/// Fiche `.trashinfo` d'un élément de la corbeille.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrashInfo {
    /// Emplacement d'origine, où la restauration le remet.
    pub original: PathBuf,
    /// Date de mise à la corbeille, « 30/11/2026 22:03 », si elle est lisible.
    pub deleted: Option<String>,
}

/// `…/Trash` ; `None` sans dossier personnel.
pub fn home_trash() -> Option<&'static Path> {
    static TRASH: OnceLock<Option<PathBuf>> = OnceLock::new();
    TRASH
        .get_or_init(|| Some(super::path::xdg_dir("XDG_DATA_HOME", ".local/share")?.join("Trash")))
        .as_deref()
}

/// Dossier affiché comme « Corbeille ».
pub fn files_dir() -> Option<PathBuf> {
    Some(home_trash()?.join("files"))
}

/// Le dossier de la corbeille lui-même ?
pub fn is_root(path: &Path) -> bool {
    home_trash().is_some_and(|trash| path == trash.join("files"))
}

/// Dans la corbeille (elle comprise) ? Ne lit pas le disque.
pub fn contains(path: &Path) -> bool {
    home_trash().is_some_and(|trash| path.starts_with(trash.join("files")))
}

/// Crée la corbeille si elle n'existe pas encore (dossiers privés, comme le
/// veut la norme). Disque : hors du fil de l'interface.
pub fn ensure_exists() -> io::Result<()> {
    let Some(trash) = home_trash() else {
        return Ok(());
    };
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true).mode(0o700);
    builder.create(trash.join("files"))?;
    builder.create(trash.join("info"))
}

/// Éléments de la corbeille, cachés compris. Disque.
pub fn contents() -> io::Result<Vec<PathBuf>> {
    let Some(files) = files_dir() else {
        return Ok(Vec::new());
    };
    match std::fs::read_dir(&files) {
        Ok(entries) => entries.map(|e| e.map(|e| e.path())).collect(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

/// `item`, un élément de la corbeille, vient d'être supprimé : sa fiche
/// `.trashinfo` aussi. Sans effet ailleurs que directement dans `files/`.
pub fn forget(item: &Path) -> io::Result<()> {
    match home_trash() {
        Some(trash) => forget_in(trash, item),
        None => Ok(()),
    }
}

fn forget_in(trash: &Path, item: &Path) -> io::Result<()> {
    let Some(info) = info_path(trash, item) else {
        return Ok(());
    };
    super::conf::remove_if_exists(&info)
}

/// Élément directement dans la corbeille (pas à l'intérieur d'un dossier
/// jeté) : lui seul a une fiche, et peut être restauré.
pub fn is_item(path: &Path) -> bool {
    home_trash().is_some_and(|trash| path.parent() == Some(trash.join("files").as_path()))
}

/// `info/<nom>.trashinfo` de `item`, s'il est directement dans `files/`.
fn info_path(trash: &Path, item: &Path) -> Option<PathBuf> {
    let name = item.file_name()?;
    if item.parent() != Some(trash.join("files").as_path()) {
        return None;
    }
    let mut info = name.to_os_string();
    info.push(".trashinfo");
    Some(trash.join("info").join(info))
}

/// Fiches de tous les éléments de la corbeille, par chemin d'élément. Disque :
/// hors du fil de l'interface. Une fiche illisible est ignorée.
pub fn read_all() -> HashMap<PathBuf, TrashInfo> {
    let Some(trash) = home_trash() else {
        return HashMap::new();
    };
    contents()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|item| Some((item.clone(), read_info_in(trash, &item).ok()?)))
        .collect()
}

fn read_info_in(trash: &Path, item: &Path) -> io::Result<TrashInfo> {
    let path =
        info_path(trash, item).ok_or_else(|| io::Error::other("pas un élément de la corbeille"))?;
    let text = std::fs::read_to_string(path)?;
    parse_info(&text).ok_or_else(|| io::Error::other("emplacement d'origine illisible"))
}

/// Norme freedesktop : `[Trash Info]`, `Path=` échappé comme une URI (absolu
/// dans la corbeille personnelle), `DeletionDate=AAAA-MM-JJTHH:MM:SS`.
fn parse_info(text: &str) -> Option<TrashInfo> {
    let mut lines = text.lines().map(str::trim);
    if lines.next()? != "[Trash Info]" {
        return None;
    }
    let (mut original, mut deleted) = (None, None);
    for line in lines {
        match line.split_once('=') {
            Some(("Path", value)) => {
                let path = PathBuf::from(OsString::from_vec(super::uri::decode(value)?));
                original = path.is_absolute().then_some(path);
            }
            Some(("DeletionDate", value)) => deleted = format_date(value),
            _ => {}
        }
    }
    Some(TrashInfo {
        original: original?,
        deleted,
    })
}

/// « 2026-11-30T22:03:11 » → « 30/11/2026 22:03 ».
fn format_date(value: &str) -> Option<String> {
    let (date, time) = value.split_once('T')?;
    let mut parts = date.split('-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    let minutes = time.get(..5)?;
    Some(format!("{day}/{month}/{year} {minutes}"))
}

/// Remet `item` à son emplacement d'origine (dossiers parents recréés au
/// besoin), sans jamais rien écraser, puis supprime sa fiche. Renvoie le
/// nouvel emplacement. Disque : hors du fil de l'interface.
pub fn restore(item: &Path, monitor: &mut dyn Monitor) -> io::Result<(Moved, PathBuf)> {
    let trash = home_trash().ok_or_else(|| io::Error::other("pas de corbeille"))?;
    restore_in(trash, item, monitor)
}

fn restore_in(
    trash: &Path,
    item: &Path,
    monitor: &mut dyn Monitor,
) -> io::Result<(Moved, PathBuf)> {
    let target = read_info_in(trash, item)?.original;
    if std::fs::symlink_metadata(&target).is_ok() {
        return Err(io::Error::other(format!(
            "{} existe déjà : rien n'a été remplacé",
            target.display()
        )));
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let moved = operations::move_as(item, &target, monitor)?;
    if moved == Moved::Done {
        forget_in(trash, item)?;
    }
    Ok((moved, target))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_is_inside() {
        // `home_trash` dépend de l'environnement : on raisonne à partir de lui.
        let Some(files) = files_dir() else {
            return;
        };
        assert!(is_root(&files));
        assert!(contains(&files));
        assert!(contains(&files.join("a/b")));
        assert!(!is_root(&files.join("a")));
        assert!(!contains(files.parent().unwrap()));
        assert!(!contains(Path::new("/tmp")));
        // Hors de `files/`, `forget` ne touche à rien.
        assert!(forget(Path::new("/nexiste/pas/x")).is_ok());
    }

    struct Quiet;

    impl Monitor for Quiet {
        fn cancelled(&self) -> bool {
            false
        }
        fn working_on(&mut self, _path: &Path) {}
        fn copied(&mut self, _bytes: u64) {}
    }

    #[test]
    fn reads_trash_info() {
        let info = parse_info(
            "[Trash Info]\nPath=/home/moi/a%20b/%C3%A9t%C3%A9.txt\nDeletionDate=2026-11-30T22:03:11\n",
        )
        .unwrap();
        assert_eq!(info.original, Path::new("/home/moi/a b/été.txt"));
        assert_eq!(info.deleted.as_deref(), Some("30/11/2026 22:03"));
        assert_eq!(parse_info("Path=/a\n"), None);
        assert_eq!(parse_info("[Trash Info]\nPath=relatif\n"), None);
        assert_eq!(parse_info("[Trash Info]\nPath=/a\n").unwrap().deleted, None);
    }

    #[test]
    fn restores_under_the_original_name_without_overwriting() {
        let base = std::env::temp_dir().join(format!("wasabi-restore-{}", std::process::id()));
        let trash = base.join("Trash");
        std::fs::create_dir_all(trash.join("files")).unwrap();
        std::fs::create_dir_all(trash.join("info")).unwrap();
        let item = trash.join("files/a.2.txt");
        std::fs::write(&item, "contenu").unwrap();
        // Le dossier d'origine n'existe plus : il est recréé.
        let original = base.join("disparu/sous/a.txt");
        let encoded = super::super::uri::encode(original.as_os_str().as_encoded_bytes());
        let info = trash.join("info/a.2.txt.trashinfo");
        std::fs::write(&info, format!("[Trash Info]\nPath={encoded}\n")).unwrap();

        // Un élément du même nom est revenu entre-temps : rien ne bouge.
        std::fs::create_dir_all(original.parent().unwrap()).unwrap();
        std::fs::write(&original, "autre").unwrap();
        assert!(restore_in(&trash, &item, &mut Quiet).is_err());
        assert!(item.exists() && info.exists());
        assert_eq!(std::fs::read_to_string(&original).unwrap(), "autre");

        std::fs::remove_dir_all(base.join("disparu")).unwrap();
        let (moved, target) = restore_in(&trash, &item, &mut Quiet).unwrap();
        assert_eq!((moved, target.as_path()), (Moved::Done, original.as_path()));
        assert_eq!(std::fs::read_to_string(&original).unwrap(), "contenu");
        assert!(!item.exists() && !info.exists());

        // Sans fiche, pas de restauration.
        std::fs::write(&item, "x").unwrap();
        assert!(restore_in(&trash, &item, &mut Quiet).is_err());
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn forgets_only_the_matching_info() {
        let trash = std::env::temp_dir().join(format!("wasabi-trash-{}", std::process::id()));
        let info = trash.join("info");
        std::fs::create_dir_all(&info).unwrap();
        std::fs::create_dir_all(trash.join("files/dossier")).unwrap();
        for name in ["a.txt.trashinfo", "dossier.trashinfo"] {
            std::fs::write(info.join(name), "[Trash Info]\n").unwrap();
        }
        forget_in(&trash, &trash.join("files/a.txt")).unwrap();
        assert!(!info.join("a.txt.trashinfo").exists());
        // Un élément à l'intérieur d'un dossier de la corbeille n'a pas de fiche.
        forget_in(&trash, &trash.join("files/dossier/a.txt")).unwrap();
        forget_in(&trash, &trash.join("autre/dossier")).unwrap();
        assert!(info.join("dossier.trashinfo").exists());
        // Déjà absente : pas une erreur.
        forget_in(&trash, &trash.join("files/a.txt")).unwrap();
        std::fs::remove_dir_all(trash).unwrap();
    }
}
