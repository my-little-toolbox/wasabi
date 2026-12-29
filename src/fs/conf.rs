//! Petits fichiers de Wasabi (préférences, favoris, `.wasabicfg`…) :
//! lecture d'un fichier peut-être absent, écriture atomique.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Contenu de `path`, `None` s'il n'existe pas. Toute autre erreur est
/// rendue : un fichier illisible ne doit pas être remplacé par un vide.
pub fn read_optional(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Supprime `path` ; déjà absent, ce n'est pas une erreur.
pub fn remove_if_exists(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Fichier de `~/.config/wasabi`, ou du menu des applications : son dossier est créé au besoin.
pub fn write_config(path: &Path, text: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    write_atomic(path, text)
}

/// Écrit `text` dans `path` sans jamais laisser un fichier à moitié écrit,
/// même après une coupure (le contenu est sur le disque avant le renommage).
/// Le dossier doit exister : il n'est jamais créé.
pub fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    write_atomic_with(path, 0o666, |file| {
        file.write_all(text.as_bytes())?;
        file.sync_all()
    })
}

/// Fait écrire `write` dans un fichier temporaire du même dossier, créé avec
/// les droits `mode` (moins l'umask), puis le renomme en `path`.
///
/// Le temporaire est toujours un fichier neuf (`create_new`, soit
/// `O_CREAT | O_EXCL`) : un lien symbolique placé à l'avance sous son nom
/// dans un dossier où d'autres écrivent n'est jamais suivi.
pub fn write_atomic_with(
    path: &Path,
    mode: u32,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    let (temporary, mut file) = create_temporary(path, mode)?;
    write(&mut file)
        .and_then(|()| {
            drop(file);
            std::fs::rename(&temporary, path)
        })
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&temporary);
        })
}

/// Distingue les temporaires d'un même processus.
static COUNTER: AtomicU64 = AtomicU64::new(0);

fn create_temporary(path: &Path, mode: u32) -> io::Result<(PathBuf, File)> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::other("chemin sans dossier"))?;
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::other("chemin sans nom"))?;
    let mut attempts = 0;
    loop {
        let mut temporary_name = std::ffi::OsString::from(".");
        temporary_name.push(name);
        temporary_name.push(format!(
            ".tmp-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let temporary = dir.join(temporary_name);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&temporary)
        {
            Ok(file) => return Ok((temporary, file)),
            // Reste d'un essai interrompu, ou nom pris par un autre : on
            // en prend un autre, sans jamais toucher à l'existant.
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && attempts < 16 => {
                attempts += 1;
            }
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("wasabi-conf-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn writes_and_replaces_without_leftovers() {
        let dir = temp_dir("replace");
        let path = dir.join("réglages.conf");
        write_atomic(&path, "a=1\n").unwrap();
        write_atomic(&path, "a=2\n").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "a=2\n");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn never_follows_a_planted_symlink() {
        let dir = temp_dir("symlink");
        let victim = dir.join("victime");
        std::fs::write(&victim, "intact").unwrap();
        let path = dir.join(".wasabicfg");
        // Les prochains noms de temporaire pointent tous vers la victime.
        let start = COUNTER.load(Ordering::Relaxed);
        for n in start..start + 64 {
            let planted = dir.join(format!(".wasabicfg.tmp-{}-{n}", std::process::id()));
            std::os::unix::fs::symlink(&victim, planted).unwrap();
        }
        let _ = write_atomic(&path, "view=details\n");
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "intact");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failed_write_leaves_nothing() {
        let dir = temp_dir("failure");
        let path = dir.join("fichier");
        let result = write_atomic_with(&path, 0o600, |_| Err(io::Error::other("échec")));
        assert!(result.is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn optional_reads_and_removals() {
        let dir = temp_dir("optional");
        let path = dir.join("absent");
        assert!(read_optional(&path).unwrap().is_none());
        remove_if_exists(&path).unwrap();
        std::fs::write(&path, "x").unwrap();
        assert_eq!(read_optional(&path).unwrap().as_deref(), Some(&b"x"[..]));
        remove_if_exists(&path).unwrap();
        assert!(!path.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
