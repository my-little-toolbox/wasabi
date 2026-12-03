//! Anciens thèmes de l'utilisateur (`$XDG_CONFIG_HOME/wasabi/themes/<id>/`,
//! un `theme.conf` chacun) : ils ne sont plus lus depuis que les thèmes
//! viennent de tartan (feuilles de style communes à Wasabi et Cracotte,
//! `~/.local/share/tartan/`). On les signale pour qu'ils soient convertis ;
//! on n'y touche jamais.

use std::path::{Path, PathBuf};

/// Nombre de dossiers examinés au plus.
const MAX_THEMES: usize = 200;

pub fn legacy_dir() -> Option<PathBuf> {
    Some(super::path::config_dir()?.join("themes"))
}

/// Noms des dossiers de `dir` qui contiennent un `theme.conf`, par ordre
/// alphabétique. Un dossier `dir` absent : aucun.
pub fn legacy_themes(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .take(MAX_THEMES)
        .filter(|entry| entry.path().join("theme.conf").is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    names.sort();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_old_theme_folders() {
        let dir = std::env::temp_dir().join(format!("wasabi-themes-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("ocean")).unwrap();
        std::fs::write(dir.join("ocean/theme.conf"), "base=dark\n").unwrap();
        // Pas de theme.conf : pas un thème.
        std::fs::create_dir_all(dir.join("brouillon")).unwrap();

        assert_eq!(legacy_themes(&dir), ["ocean"]);
        assert!(legacy_themes(&dir.join("absent")).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
