//! Garde-fous communs aux opérations qui retirent un élément de sa place
//! (déplacer, mettre à la corbeille, supprimer).

use std::ffi::OsString;
use std::io;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use super::path::home_dir;

/// Refuse la racine, le dossier personnel (ou un dossier qui le contient) et
/// tout élément qui est, ou contient, un point de montage.
pub fn ensure_removable(path: &Path) -> io::Result<()> {
    // On résout le parent seulement : un lien est traité comme un lien.
    let real = match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => std::fs::canonicalize(parent)?.join(name),
        _ => return Err(io::Error::other("la racine ne peut pas être retirée")),
    };
    let home = home_dir().map(|h| std::fs::canonicalize(&h).unwrap_or(h));
    if home.is_some_and(|home| home.starts_with(&real)) {
        return Err(io::Error::other(
            "le dossier personnel et ses parents sont protégés",
        ));
    }
    if mount_points(&read_mountinfo()?).any(|m| m.starts_with(&real)) {
        return Err(io::Error::other("est ou contient un point de montage"));
    }
    Ok(())
}

/// Sans cette liste, aucun contrôle des points de montage n'est possible :
/// on refuse plutôt que d'agir à l'aveugle.
fn read_mountinfo() -> io::Result<Vec<u8>> {
    std::fs::read("/proc/self/mountinfo").map_err(|e| {
        io::Error::other(format!(
            "liste des points de montage illisible (/proc/self/mountinfo : {e})"
        ))
    })
}

/// Point de montage qui contient `real` (chemin canonique).
pub fn mount_point_of(real: &Path) -> io::Result<PathBuf> {
    Ok(mount_points(&read_mountinfo()?)
        .filter(|m| real.starts_with(m))
        .max_by_key(|m| m.as_os_str().len())
        .unwrap_or_else(|| PathBuf::from("/")))
}

/// Cinquième champ de chaque ligne ; les espaces y sont notés `\040`.
fn mount_points(mountinfo: &[u8]) -> impl Iterator<Item = PathBuf> {
    mountinfo
        .split(|&b| b == b'\n')
        .filter_map(|line| line.split(|&b| b == b' ').nth(4))
        .map(|field| PathBuf::from(OsString::from_vec(unescape(field))))
}

fn unescape(field: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(field.len());
    let mut i = 0;
    while i < field.len() {
        let octal = (field[i] == b'\\')
            .then(|| field.get(i + 1..i + 4))
            .flatten()
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, 8).ok());
        match octal {
            Some(byte) => {
                out.push(byte);
                i += 4;
            }
            None => {
                out.push(field[i]);
                i += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protects_root_home_and_mounts() {
        assert!(ensure_removable(Path::new("/")).is_err());
        assert!(ensure_removable(Path::new("/proc")).is_err());
        if let Some(home) = home_dir() {
            assert!(ensure_removable(&home).is_err());
        }
        let line = b"1 2 0:1 / /mnt/ma\\040cle rw - vfat x rw\n";
        let found: Vec<PathBuf> = mount_points(line).collect();
        assert_eq!(found, [PathBuf::from("/mnt/ma cle")]);
        assert_eq!(
            mount_point_of(Path::new("/proc/self")).unwrap(),
            Path::new("/proc")
        );
    }
}
