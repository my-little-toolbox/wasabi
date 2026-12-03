//! Éditeur de texte de l'utilisateur (onglet « Éditeur » des préférences),
//! lancé par le bouton « Éditeur », Ctrl+E et « Ouvrir avec l'éditeur ».

/// Commande de l'éditeur et façon de le lancer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Editor {
    /// Commande, arguments compris (`nano`, `vim -p`, `code --wait`) ; les
    /// fichiers sont ajoutés à la suite.
    pub command: String,
    /// Éditeur en ligne de commande : lancé dans le terminal intégré, en
    /// plein écran. Sinon, programme à part, sans terminal.
    pub in_terminal: bool,
}

impl Editor {
    pub const DEFAULT_COMMAND: &str = "nano";

    /// Commande enregistrable : non vide, sans caractère de contrôle (elle
    /// est tapée telle quelle dans le shell du terminal).
    pub fn is_valid_command(command: &str) -> bool {
        !command.trim().is_empty() && !command.chars().any(char::is_control)
    }

    /// Commande saisie, ramenée à la valeur par défaut si elle est vide ou
    /// invalide.
    pub fn normalized(command: &str) -> String {
        let command = command.trim();
        if Self::is_valid_command(command) {
            command.to_owned()
        } else {
            Self::DEFAULT_COMMAND.to_owned()
        }
    }

    /// Premier mot de la commande, pour les libellés et les bulles d'aide.
    pub fn program(&self) -> &str {
        self.command.split_whitespace().next().unwrap_or_default()
    }
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            command: Self::DEFAULT_COMMAND.to_owned(),
            in_terminal: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_the_command() {
        assert_eq!(Editor::normalized("  vim -p "), "vim -p");
        assert_eq!(Editor::normalized("   "), "nano");
        assert_eq!(Editor::normalized("vim\nrm -rf ~"), "nano");
        assert!(!Editor::is_valid_command("nano\u{1b}[A"));
    }

    #[test]
    fn names_the_program() {
        let editor = Editor {
            command: "code --wait".to_owned(),
            in_terminal: false,
        };
        assert_eq!(editor.program(), "code");
    }
}
