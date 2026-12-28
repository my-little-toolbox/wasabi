//! Fichiers et dossiers cachés affichés même quand les autres sont masqués
//! (onglet « Affichage » des préférences) : `.c64, .zshrc`.

use std::ffi::OsStr;
use std::fmt;

/// Noms exacts (casse comprise), dans l'ordre de la saisie.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AlwaysShown(Vec<String>);

impl AlwaysShown {
    /// Noms séparés par des virgules. Les espaces autour, un `/` final, les
    /// vides et les doublons sont ignorés, comme un nom qui contient un
    /// caractère de contrôle (il casserait `preferences.conf`).
    pub fn parse(text: &str) -> Self {
        let mut names: Vec<String> = Vec::new();
        for name in text.split(',') {
            let name = name.trim().trim_end_matches('/');
            let valid = !name.is_empty() && !name.chars().any(char::is_control);
            if valid && !names.iter().any(|n| n == name) {
                names.push(name.to_owned());
            }
        }
        Self(names)
    }

    pub fn contains(&self, name: &OsStr) -> bool {
        self.0.iter().any(|n| name == n.as_str())
    }
}

/// Texte du champ et de `preferences.conf`, relu par `parse`.
impl fmt::Display for AlwaysShown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_comma_separated_list() {
        let shown = AlwaysShown::parse(" .c64/, .zshrc,, .c64 ,.a\nb, .mon dossier");
        assert_eq!(shown.to_string(), ".c64, .zshrc, .mon dossier");
        assert_eq!(AlwaysShown::parse(&shown.to_string()), shown);
        assert_eq!(AlwaysShown::parse(" , "), AlwaysShown::default());
    }

    #[test]
    fn matches_whole_names_only() {
        let shown = AlwaysShown::parse(".c64, .zshrc");
        assert!(shown.contains(OsStr::new(".zshrc")));
        for other in [".zshrc.bak", ".zsh", ".ZSHRC", "c64"] {
            assert!(!shown.contains(OsStr::new(other)), "{other}");
        }
    }
}
