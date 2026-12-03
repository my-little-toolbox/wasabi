//! `.gitignore` global de l'utilisateur : Wasabi y fait ignorer ses fichiers
//! `.wasabicfg`, qui sinon apparaîtraient comme non suivis dans tous les
//! dépôts.
//!
//! Seule écriture du module Git, et seulement à la demande de l'utilisateur :
//! une ligne ajoutée à la fin du fichier, rien d'autre n'est touché.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::command::Git;

/// Résultat de la vérification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// Fichier d'exclusions global (`core.excludesFile`, sinon
    /// `$XDG_CONFIG_HOME/git/ignore`), qu'il existe ou non.
    pub file: PathBuf,
    /// Le nom y est-il déjà ignoré ?
    pub ignored: bool,
}

/// Vérifie que `name` est ignoré par le `.gitignore` global. `None` si `git`
/// n'est pas installé : la question ne se pose pas. Lance `git` : hors du fil
/// de l'interface.
pub fn check(name: &str) -> Option<Check> {
    // À la racine : la configuration d'aucun dépôt n'entre en jeu.
    let git = Git::in_directory(Path::new("/"))?;
    let configured = git
        .run(["config", "--global", "--path", "--get", "core.excludesFile"])
        .and_then(|out| String::from_utf8(out).ok())
        .map(|text| text.trim_end_matches('\n').to_owned())
        .filter(|text| !text.is_empty())
        .map(PathBuf::from);
    let file = configured.or_else(default_file)?;
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    Some(Check {
        ignored: ignores(&text, name),
        file,
    })
}

/// Emplacement lu par Git quand `core.excludesFile` n'est pas réglé.
fn default_file() -> Option<PathBuf> {
    Some(
        crate::fs::path::xdg_config_home()?
            .join("git")
            .join("ignore"),
    )
}

/// Ajoute `name` à la fin du fichier (créé au besoin, avec son dossier).
pub fn add(file: &Path, name: &str) -> io::Result<()> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let previous = crate::fs::conf::read_optional(file)?.unwrap_or_default();
    let mut line = String::new();
    if previous.last().is_some_and(|&b| b != b'\n') {
        line.push('\n');
    }
    line += &format!("# Affichage des dossiers dans Wasabi\n{name}\n");
    let mut out = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(file)?;
    out.write_all(line.as_bytes())?;
    out.sync_all()
}

/// Le fichier `name`, à n'importe quelle profondeur d'un dépôt, est-il ignoré
/// par ces motifs ? Sous-ensemble de la syntaxe de Git suffisant ici : `*`,
/// `?`, `**/` en tête, négation `!` ; la dernière règle qui s'applique
/// l'emporte. Un motif avec une barre (autre que `**/` en tête ou une barre
/// finale) vise un chemin précis : il est ignoré, comme les classes `[...]`.
pub fn ignores(text: &str, name: &str) -> bool {
    let mut ignored = false;
    for line in text.lines() {
        let line = line.trim_end();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (negated, pattern) = match line.strip_prefix('!') {
            Some(rest) => (true, rest),
            None => (false, line.strip_prefix('\\').unwrap_or(line)),
        };
        let pattern = pattern.strip_prefix("**/").unwrap_or(pattern);
        // « nom/ » ne vise que des dossiers.
        if pattern.ends_with('/') || pattern.contains('/') || pattern.contains('[') {
            continue;
        }
        if glob(pattern.as_bytes(), name.as_bytes()) {
            ignored = !negated;
        }
    }
    ignored
}

/// `*` et `?` (sans barre, puisque `text` est un nom).
fn glob(pattern: &[u8], text: &[u8]) -> bool {
    match pattern.split_first() {
        None => text.is_empty(),
        Some((b'*', rest)) => (0..=text.len()).any(|i| glob(rest, &text[i..])),
        Some((b'?', rest)) => !text.is_empty() && glob(rest, &text[1..]),
        Some((c, rest)) => text.first() == Some(c) && glob(rest, &text[1..]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = ".wasabicfg";

    #[test]
    fn recognises_patterns_that_ignore_the_name() {
        for text in [
            ".wasabicfg",
            "**/.wasabicfg",
            "*.log\n.wasabi*\n",
            ".*",
            "  \n# commentaire\n.wasabicf?",
            "!.wasabicfg\n.wasabicfg",
        ] {
            assert!(ignores(text, NAME), "{text:?}");
        }
        for text in [
            "",
            "# .wasabicfg",
            ".wasabicfg/",
            "/.wasabicfg",
            "sous/.wasabicfg",
            ".wasabicfg\n!.wasabicfg",
            "wasabicfg",
            ".wasabicfg.bak",
        ] {
            assert!(!ignores(text, NAME), "{text:?}");
        }
    }

    #[test]
    fn appends_without_touching_the_rest() {
        let dir = std::env::temp_dir().join(format!("wasabi-excludes-{}", std::process::id()));
        let file = dir.join("git/ignore");
        add(&file, NAME).unwrap();
        assert!(ignores(&std::fs::read_to_string(&file).unwrap(), NAME));

        std::fs::write(&file, "*.o").unwrap();
        add(&file, NAME).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(
            text,
            "*.o\n# Affichage des dossiers dans Wasabi\n.wasabicfg\n"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
