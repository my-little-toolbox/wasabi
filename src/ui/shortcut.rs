//! Raccourcis clavier des commandes : la touche et son texte dans les menus
//! viennent d'ici, pour que l'un ne puisse pas changer sans l'autre. La
//! construction de l'action est dans `app/shortcuts.rs`.
//!
//! Les déplacements de la sélection (flèches, Début, Fin, Échap) n'ont pas
//! d'entrée de menu : ils restent dans `app/shortcuts.rs`.

use eframe::egui::{Key, Modifiers};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    Open,
    NewWindow,
    OpenInEditor,
    Preview,
    Properties,
    NewFolder,
    Rename,
    Cut,
    Copy,
    Paste,
    CopyPaths,
    SelectAll,
    Delete,
    DeletePermanently,
    Restore,
    EmptyTrash,
    Back,
    Forward,
    Up,
    Home,
    Refresh,
    ToggleHidden,
    ToggleTerminal,
    ToggleTerminalMaximized,
    NewTerminal,
    ToggleBookmarksBar,
    Bookmark,
    ZoomIn,
    ZoomOut,
    Preferences,
    Help,
    Quit,
}

const CTRL: Modifiers = Modifiers::COMMAND;
const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);

impl Shortcut {
    /// Ordre de priorité : avec modificateurs d'abord, sans quoi la touche
    /// seule l'emporterait (Suppr avant Maj+Suppr).
    pub const ALL: [Self; 32] = [
        Self::NewTerminal,
        Self::NewFolder,
        Self::NewWindow,
        Self::ToggleTerminalMaximized,
        Self::CopyPaths,
        Self::EmptyTrash,
        Self::ToggleBookmarksBar,
        Self::Bookmark,
        Self::Restore,
        Self::DeletePermanently,
        Self::Delete,
        Self::Back,
        Self::Forward,
        Self::Up,
        Self::Home,
        Self::ToggleHidden,
        Self::ToggleTerminal,
        Self::Quit,
        Self::Preferences,
        Self::Help,
        Self::ZoomIn,
        Self::ZoomOut,
        Self::SelectAll,
        Self::Refresh,
        Self::Properties,
        Self::Rename,
        Self::Open,
        Self::OpenInEditor,
        Self::Preview,
        Self::Cut,
        Self::Copy,
        Self::Paste,
    ];

    /// Touches liées. Ctrl+X, Ctrl+C et Ctrl+V arrivent comme des touches
    /// ordinaires : `ui::clipboard_keys` ne les rend au presse-papiers d'egui
    /// que dans un champ de saisie ou le terminal.
    pub fn keys(self) -> &'static [(Modifiers, Key)] {
        match self {
            Self::Open => &[(Modifiers::NONE, Key::Enter)],
            Self::OpenInEditor => &[(CTRL, Key::E)],
            Self::Preview => &[(Modifiers::NONE, Key::Space)],
            Self::Properties => &[(Modifiers::ALT, Key::Enter)],
            Self::NewFolder => &[(CTRL_SHIFT, Key::N)],
            Self::Rename => &[(Modifiers::NONE, Key::F2)],
            Self::NewWindow => &[(CTRL, Key::N)],
            Self::Cut => &[(CTRL, Key::X), (Modifiers::NONE, Key::Cut)],
            Self::Copy => &[(CTRL, Key::C), (Modifiers::NONE, Key::Copy)],
            Self::Paste => &[(CTRL, Key::V), (Modifiers::NONE, Key::Paste)],
            Self::CopyPaths => &[(CTRL_SHIFT, Key::C)],
            Self::SelectAll => &[(CTRL, Key::A)],
            Self::Delete => &[(Modifiers::NONE, Key::Delete)],
            Self::DeletePermanently => &[(Modifiers::SHIFT, Key::Delete)],
            Self::Restore => &[(CTRL, Key::R)],
            Self::EmptyTrash => &[(CTRL_SHIFT, Key::Delete)],
            Self::Back => &[(Modifiers::ALT, Key::ArrowLeft)],
            Self::Forward => &[(Modifiers::ALT, Key::ArrowRight)],
            Self::Up => &[
                (Modifiers::ALT, Key::ArrowUp),
                (Modifiers::NONE, Key::Backspace),
            ],
            Self::Home => &[(Modifiers::ALT, Key::Home)],
            Self::Refresh => &[(Modifiers::NONE, Key::F5)],
            Self::ToggleHidden => &[(CTRL, Key::H)],
            Self::ToggleTerminal => &[(CTRL, Key::T)],
            Self::ToggleTerminalMaximized => &[(CTRL_SHIFT, Key::T)],
            Self::NewTerminal => &[(CTRL_SHIFT, Key::Enter)],
            Self::ToggleBookmarksBar => &[(CTRL_SHIFT, Key::B)],
            Self::Bookmark => &[(CTRL, Key::D)],
            Self::ZoomIn => &[(CTRL, Key::Plus), (CTRL, Key::Equals)],
            Self::ZoomOut => &[(CTRL, Key::Minus)],
            Self::Preferences => &[(CTRL, Key::Comma)],
            Self::Help => &[(Modifiers::NONE, Key::F1)],
            Self::Quit => &[(CTRL, Key::Q)],
        }
    }

    /// Texte affiché dans les menus et les bulles d'aide.
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Entrée",
            Self::OpenInEditor => "Ctrl+E",
            Self::Preview => "Espace",
            Self::Properties => "Alt+Entrée",
            Self::NewFolder => "Ctrl+Maj+N",
            Self::Rename => "F2",
            Self::NewWindow => "Ctrl+N",
            Self::Cut => "Ctrl+X",
            Self::Copy => "Ctrl+C",
            Self::Paste => "Ctrl+V",
            Self::CopyPaths => "Ctrl+Maj+C",
            Self::SelectAll => "Ctrl+A",
            Self::Delete => "Suppr",
            Self::DeletePermanently => "Maj+Suppr",
            Self::Restore => "Ctrl+R",
            Self::EmptyTrash => "Ctrl+Maj+Suppr",
            Self::Back => "Alt+←",
            Self::Forward => "Alt+→",
            Self::Up => "Alt+↑",
            Self::Home => "Alt+Début",
            Self::Refresh => "F5",
            Self::ToggleHidden => "Ctrl+H",
            Self::ToggleTerminal => "Ctrl+T",
            Self::ToggleTerminalMaximized => "Ctrl+Maj+T",
            Self::NewTerminal => "Ctrl+Maj+Entrée",
            Self::ToggleBookmarksBar => "Ctrl+Maj+B",
            Self::Bookmark => "Ctrl+D",
            Self::ZoomIn => "Ctrl++",
            Self::ZoomOut => "Ctrl+-",
            Self::Preferences => "Ctrl+,",
            Self::Help => "F1",
            Self::Quit => "Ctrl+Q",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_key_is_bound_twice() {
        let mut seen = Vec::new();
        for shortcut in Shortcut::ALL {
            for &binding in shortcut.keys() {
                assert!(!seen.contains(&binding), "{shortcut:?} : touche déjà prise");
                seen.push(binding);
            }
        }
    }

    #[test]
    fn modifiers_come_before_the_bare_key() {
        // `consume_key` accepte une touche avec plus de modificateurs que
        // demandé : la variante avec modificateurs doit être testée avant.
        let order = |s: Shortcut| Shortcut::ALL.iter().position(|&x| x == s).unwrap();
        assert!(order(Shortcut::EmptyTrash) < order(Shortcut::DeletePermanently));
        assert!(order(Shortcut::DeletePermanently) < order(Shortcut::Delete));
        assert!(order(Shortcut::ToggleTerminalMaximized) < order(Shortcut::ToggleTerminal));
        assert!(order(Shortcut::CopyPaths) < order(Shortcut::Copy));
        assert!(order(Shortcut::NewFolder) < order(Shortcut::NewWindow));
        assert!(order(Shortcut::Properties) < order(Shortcut::Open));
        assert!(order(Shortcut::NewTerminal) < order(Shortcut::Open));
    }

    #[test]
    fn every_label_names_its_first_key() {
        for shortcut in Shortcut::ALL {
            let Some(&(modifiers, _)) = shortcut.keys().first() else {
                continue;
            };
            let label = shortcut.label();
            assert_eq!(modifiers.command, label.starts_with("Ctrl+"), "{label}");
            assert_eq!(modifiers.shift, label.contains("Maj+"), "{label}");
            assert_eq!(modifiers.alt, label.starts_with("Alt+"), "{label}");
        }
    }
}
