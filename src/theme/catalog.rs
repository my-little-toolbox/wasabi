//! Liste des thèmes : clair et sombre, intégrés (le style d'egui, sans
//! retouche), puis les thèmes tartan installés (`~/.local/share/tartan/`,
//! puis `$XDG_DATA_DIRS/tartan/`), feuilles de style communes à Wasabi et
//! Cracotte : `chicago/95`, `cde/classic`…
//!
//! Un thème tartan donne les couleurs de ses composants (`panel`, `field`,
//! `list-item:selected`, `wasabi-terminal`…), ses reliefs et ses marges
//! (voir [`super::skin::Parts`]), et le rendu des boîtes de dialogue.

use std::sync::Arc;

use eframe::egui::Color32;

use super::icons::{Icon, Overrides};
use crate::model::theme_spec::{Colors, Rgba, rgb};

/// Thème prêt à appliquer.
#[derive(Debug, Clone)]
pub struct ThemeDef {
    /// `light`, `dark`, ou `famille/variante` (thème tartan) ; c'est lui
    /// qu'enregistrent les préférences.
    pub id: String,
    /// Nom affiché.
    pub label: String,
    pub builtin: bool,
    /// Style de départ d'egui : sombre ou clair.
    pub dark: bool,
    pub colors: Colors,
    pub icons: Overrides,
    /// Feuille de style tartan ; `None` : clair ou sombre intégré.
    pub theme: Option<Arc<tartan::Theme>>,
    /// Ce qui a été ignoré en lisant le thème.
    pub problems: Vec<String>,
}

pub const LIGHT: &str = "light";
pub const DARK: &str = "dark";

/// Ciel de nuit de la zone d'informations, pour les thèmes sombres.
const NIGHT_SKY: &[u8] = include_bytes!("../../assets/themes/dark/icons/info-backdrop.svg");

#[derive(Debug, Default)]
pub struct Catalog {
    themes: Vec<ThemeDef>,
    /// Ce qui a été écarté : feuilles illisibles, anciens thèmes.
    pub problems: Vec<String>,
}

impl Catalog {
    /// Thèmes intégrés, puis les thèmes tartan des dossiers de données ; les
    /// anciens thèmes (`theme.conf`) sont signalés.
    pub fn load() -> Self {
        let mut catalog = Self::from_tartan(&tartan::Catalog::discover());
        if let Some(dir) = crate::fs::themes::legacy_dir() {
            let old = crate::fs::themes::legacy_themes(&dir);
            if !old.is_empty() {
                catalog.problems.push(format!(
                    "Les thèmes de {} ({}) ne sont plus lus : Wasabi prend \
                     maintenant les thèmes tartan, communs avec Cracotte \
                     (~/.local/share/tartan). Voir l'aide, chapitre « Thèmes », \
                     pour les convertir.",
                    dir.display(),
                    old.join(", ")
                ));
            }
        }
        catalog
    }

    /// Les problèmes de chaque thème sont signalés quand on l'applique.
    pub fn from_tartan(tartan: &tartan::Catalog) -> Self {
        let mut themes = vec![
            builtin(LIGHT, "Clair", false),
            builtin(DARK, "Sombre", true),
        ];
        themes.extend(tartan.themes().iter().map(|t| from_tartan(t.clone())));
        Self {
            themes,
            problems: Vec::new(),
        }
    }

    pub fn get(&self, id: &str) -> Option<&ThemeDef> {
        self.themes.iter().find(|t| t.id == id)
    }

    pub fn builtin(&self) -> impl Iterator<Item = &ThemeDef> {
        self.themes.iter().filter(|t| t.builtin)
    }

    /// Thèmes tartan, par ordre alphabétique de leur nom.
    pub fn shared(&self) -> impl Iterator<Item = &ThemeDef> {
        self.themes.iter().filter(|t| !t.builtin)
    }
}

/// Clair ou sombre d'egui ; seul le terminal est retouché.
fn builtin(id: &str, label: &str, dark: bool) -> ThemeDef {
    let colors = Colors {
        // Terminal sombre dans les deux : la plupart des invites et des
        // couleurs de ls sont pensées pour un fond sombre.
        terminal_background: rgb(if dark { 0x141414 } else { 0x1e2127 }),
        terminal_foreground: rgb(0xdcdfe4),
        terminal_cursor: rgb(0xf0f0f0),
        terminal_selection: rgb(0x3e4a5e),
        terminal_selection_text: rgb(0xffffff),
        terminal_black: rgb(0x3a3f4b),
        terminal_red: rgb(0xe06c75),
        terminal_green: rgb(0x98c379),
        terminal_yellow: rgb(0xe5c07b),
        terminal_blue: rgb(0x61afef),
        terminal_magenta: rgb(0xc678dd),
        terminal_cyan: rgb(0x56b6c2),
        terminal_white: rgb(0xc8ccd4),
        terminal_bright_black: rgb(0x5c6370),
        terminal_bright_red: rgb(0xff7a85),
        terminal_bright_green: rgb(0xb5e890),
        terminal_bright_yellow: rgb(0xffd68a),
        terminal_bright_blue: rgb(0x7cc4ff),
        terminal_bright_magenta: rgb(0xde94f0),
        terminal_bright_cyan: rgb(0x6fd3df),
        terminal_bright_white: rgb(0xffffff),
        ..Colors::default()
    };
    ThemeDef {
        id: id.to_owned(),
        label: label.to_owned(),
        builtin: true,
        dark,
        colors,
        icons: night_sky(dark),
        theme: None,
        problems: Vec::new(),
    }
}

fn night_sky(dark: bool) -> Overrides {
    let mut icons = Overrides::new();
    if dark {
        icons.insert(Icon::InfoBackdrop, Arc::from(NIGHT_SKY));
    }
    icons
}

/// Couleurs d'un thème tartan, d'après ses composants. Un thème au fond
/// sombre part du style sombre d'egui (et a le ciel de nuit).
fn from_tartan(theme: Arc<tartan::Theme>) -> ThemeDef {
    let t = &theme;
    let rgba = |c: Option<Color32>| c.map(|c| -> Rgba { c.to_srgba_unmultiplied() });
    let selected = t.state("list-item", "selected");
    let hovered = t.state("menu-item", "hover");
    let tooltip = t.style("tooltip");
    let terminal = t.style("wasabi-terminal");
    let terminal_selected = t.state("wasabi-terminal", "selected");
    let ansi = |n: usize| rgba(t.var_color(&format!("ansi-{n}")));
    let panel = t.style("panel").background;
    let colors = Colors {
        panel: rgba(panel),
        field: rgba(t.style("field").background),
        text: rgba(t.style("window").color),
        weak_text: rgba(t.state("window", "disabled").color),
        selection: rgba(selected.background),
        selection_text: rgba(selected.color),
        accent: rgba(t.style("progress").color),
        button: rgba(t.style("button").background),
        hover: rgba(t.state("button", "hover").background),
        menu_selection: rgba(hovered.background),
        menu_selection_text: rgba(hovered.color),
        tooltip: rgba(tooltip.background),
        tooltip_text: rgba(tooltip.color),
        terminal_background: rgba(terminal.background),
        terminal_foreground: rgba(terminal.color),
        terminal_cursor: rgba(t.var_color("terminal-cursor")),
        terminal_selection: rgba(terminal_selected.background),
        terminal_selection_text: rgba(terminal_selected.color),
        terminal_black: ansi(0),
        terminal_red: ansi(1),
        terminal_green: ansi(2),
        terminal_yellow: ansi(3),
        terminal_blue: ansi(4),
        terminal_magenta: ansi(5),
        terminal_cyan: ansi(6),
        terminal_white: ansi(7),
        terminal_bright_black: ansi(8),
        terminal_bright_red: ansi(9),
        terminal_bright_green: ansi(10),
        terminal_bright_yellow: ansi(11),
        terminal_bright_blue: ansi(12),
        terminal_bright_magenta: ansi(13),
        terminal_bright_cyan: ansi(14),
        terminal_bright_white: ansi(15),
    };
    let dark = panel.is_some_and(|c| c.intensity() < 0.5);
    ThemeDef {
        id: theme.id.clone(),
        label: theme.label(),
        builtin: false,
        dark,
        colors,
        icons: night_sky(dark),
        problems: theme.problems.clone(),
        theme: Some(theme),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shipped() -> Catalog {
        // Les thèmes du dépôt tartan voisin, s'il est là.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tartan/themes");
        Catalog::from_tartan(&tartan::Catalog::in_roots(&[root]))
    }

    #[test]
    fn builtin_themes_come_first() {
        let catalog = Catalog::from_tartan(&tartan::Catalog::default());
        let ids: Vec<_> = catalog.builtin().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["light", "dark"]);
        assert!(catalog.get(DARK).unwrap().dark);
        assert!(
            catalog
                .get(DARK)
                .unwrap()
                .icons
                .contains_key(&Icon::InfoBackdrop)
        );
        assert!(catalog.get(LIGHT).unwrap().theme.is_none());
    }

    /// Valeurs de l'ancien `assets/themes/chicago95/theme.conf`.
    #[test]
    fn chicago_95_keeps_its_colors() {
        let catalog = shipped();
        let Some(chicago) = catalog.get("chicago/95") else {
            eprintln!("../tartan absent : test sauté");
            return;
        };
        assert!(chicago.problems.is_empty(), "{:?}", chicago.problems);
        assert_eq!(chicago.label, "Chicago 95");
        assert!(!chicago.dark);
        let c = &chicago.colors;
        assert_eq!(c.panel, rgb(0xc0c0c0));
        assert_eq!(c.field, rgb(0xffffff));
        assert_eq!(c.text, rgb(0x000000));
        assert_eq!(c.weak_text, rgb(0x808080));
        assert_eq!(c.selection, rgb(0x000080));
        assert_eq!(c.selection_text, rgb(0xffffff));
        assert_eq!(c.accent, rgb(0x000080));
        assert_eq!(c.button, rgb(0xc0c0c0));
        assert_eq!(c.hover, rgb(0xd0d0d0));
        assert_eq!(c.menu_selection, rgb(0x000080));
        assert_eq!(c.menu_selection_text, rgb(0xffffff));
        assert_eq!(c.tooltip, rgb(0xffffe1));
        assert_eq!(c.tooltip_text, rgb(0x000000));
        assert_eq!(c.terminal_background, rgb(0x000000));
        assert_eq!(c.terminal_foreground, rgb(0xc0c0c0));
        assert_eq!(c.terminal_selection, rgb(0xc0c0c0));
        assert_eq!(c.terminal_selection_text, rgb(0x000000));
        assert_eq!(c.terminal_blue, rgb(0x4a7dff));
        assert_eq!(c.terminal_bright_white, rgb(0xffffff));
    }
}
