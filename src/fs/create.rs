//! Création de dossiers.

use std::io;
use std::path::{Path, PathBuf};

const DEFAULT_NAME: &str = "Nouveau dossier";

/// « Nouveau dossier », puis « Nouveau dossier (2) »… selon ce qui est pris.
pub fn free_folder_name(parent: &Path) -> String {
    let taken = |name: &str| std::fs::symlink_metadata(parent.join(name)).is_ok();
    std::iter::once(DEFAULT_NAME.to_owned())
        .chain((2..1000).map(|n| format!("{DEFAULT_NAME} ({n})")))
        .find(|name| !taken(name))
        .unwrap_or_else(|| DEFAULT_NAME.to_owned())
}

/// Crée `parent/name`. N'écrase jamais rien.
pub fn create_folder(parent: &Path, name: &str) -> io::Result<PathBuf> {
    if name.trim().is_empty() || name == "." || name == ".." || name.contains(['/', '\0']) {
        return Err(io::Error::other(
            "nom invalide (il ne doit pas être vide ni contenir « / »)",
        ));
    }
    let path = parent.join(name);
    std::fs::create_dir(&path).map_err(|e| match e.kind() {
        io::ErrorKind::AlreadyExists => io::Error::other("ce nom est déjà pris"),
        _ => e,
    })?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_without_overwriting() {
        let dir = std::env::temp_dir().join(format!("wasabi-create-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(free_folder_name(&dir), "Nouveau dossier");
        create_folder(&dir, "Nouveau dossier").unwrap();
        assert_eq!(free_folder_name(&dir), "Nouveau dossier (2)");
        assert!(create_folder(&dir, "Nouveau dossier").is_err());
        for bad in ["", "  ", ".", "..", "a/b"] {
            assert!(create_folder(&dir, bad).is_err(), "{bad:?}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
