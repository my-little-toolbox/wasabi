//! Couleurs, police et composants du thème tartan à utiliser pour ce que
//! l'application dessine elle-même. Calculés une fois, quand un thème est
//! appliqué.

use std::sync::Arc;

use eframe::egui::{Color32, Context, Id, Style, TextStyle};
use tartan::ComponentStyle;

use crate::model::theme_spec::{Colors, Rgba};

#[derive(Clone)]
pub struct Skin {
    /// Thème en relief (ses boutons en ont un) : arêtes, pointillés et
    /// angles droits.
    pub beveled: bool,
    pub font: eframe::egui::FontId,
    pub text: Color32,
    /// Texte secondaire ou désactivé, petits symboles.
    pub weak_text: Color32,
    /// Fond des panneaux.
    pub panel: Color32,
    /// Fond des listes et champs de saisie.
    pub field: Color32,
    pub selection: Color32,
    /// Texte posé sur la sélection.
    pub selection_text: Color32,
    /// Couleur des barres et contours d'accent.
    pub accent: Color32,
    /// Fond et texte de l'élément survolé d'un menu ou d'une liste
    /// déroulante ; `None` : le style d'egui.
    pub menu_selection: Option<(Color32, Color32)>,
    /// Fond et texte (et contour) des infobulles ; `None` : le style d'egui.
    pub tooltip: Option<(Color32, Color32)>,
    /// Arêtes des reliefs, tirées de celui des boutons (dessins faits à la
    /// main : onglets, cases des menus, barres de défilement).
    pub bevel: BevelColors,
    /// Composants du thème tartan ; vides sans thème tartan.
    pub parts: Arc<Parts>,
    pub terminal: super::terminal::TerminalColors,
}

/// Composants du thème tartan que l'application dessine elle-même.
#[derive(Default)]
pub struct Parts {
    pub window: ComponentStyle,
    pub button: ComponentStyle,
    pub button_pressed: ComponentStyle,
    pub dialog_button: ComponentStyle,
    pub toolbar: ComponentStyle,
    pub toolbar_hover: ComponentStyle,
    pub toolbar_pressed: ComponentStyle,
    pub field: ComponentStyle,
    pub status_bar: ComponentStyle,
    pub separator: ComponentStyle,
    pub progress: ComponentStyle,
    pub menu_bar: ComponentStyle,
    pub menu_bar_item_open: ComponentStyle,
    pub menu: ComponentStyle,
    pub menu_item: ComponentStyle,
    pub menu_item_hover: ComponentStyle,
    pub menu_arrow: ComponentStyle,
    pub tab: ComponentStyle,
    pub tooltip: ComponentStyle,
    pub scrollbar: ComponentStyle,
    pub scrollbar_held: ComponentStyle,
    pub scrollbar_thumb: ComponentStyle,
    pub scrollbar_arrow: ComponentStyle,
    pub scrollbar_arrow_pressed: ComponentStyle,
}

impl Parts {
    pub fn of(theme: Option<&tartan::Theme>) -> Self {
        let Some(t) = theme else {
            return Self::default();
        };
        Self {
            window: t.style("window"),
            button: t.style("button"),
            button_pressed: t.state("button", "active"),
            dialog_button: t.style("dialog-button").or(&t.style("button")),
            toolbar: t.style("toolbar-button"),
            toolbar_hover: t.state("toolbar-button", "hover"),
            toolbar_pressed: t.state("toolbar-button", "active"),
            field: t.style("field"),
            status_bar: t.style("status-bar"),
            separator: t.style("menu-separator"),
            progress: t.style("progress"),
            menu_bar: t.style("menu-bar"),
            menu_bar_item_open: t.state("menu-bar-item", "open"),
            menu: t.style("menu"),
            menu_item: t.style("menu-item"),
            menu_item_hover: t.state("menu-item", "hover"),
            menu_arrow: t.style("menu-arrow"),
            tab: t.style("tab"),
            tooltip: t.style("tooltip"),
            scrollbar: t.style("scrollbar"),
            scrollbar_held: t.state("scrollbar", "active"),
            scrollbar_thumb: t.style("scrollbar-thumb"),
            scrollbar_arrow: t.style("scrollbar-arrow"),
            scrollbar_arrow_pressed: t.state("scrollbar-arrow", "active"),
        }
    }

    /// Un thème en relief : ses boutons en ont un.
    pub fn beveled(&self) -> bool {
        !self.button.bevels().is_empty()
    }
}

/// Les quatre arêtes d'un relief.
#[derive(Clone, Copy)]
pub struct BevelColors {
    pub highlight: Color32,
    pub light: Color32,
    pub shadow: Color32,
    pub dark_shadow: Color32,
}

impl BevelColors {
    /// D'après le relief d'un bouton : couche extérieure (éclairée,
    /// ombrée), puis intérieure s'il en a une. Sans relief : `or` partout.
    pub fn of(button: &ComponentStyle, or: Color32) -> Self {
        let layers = button.bevels();
        let outer = layers.first();
        let inner = layers.get(1).or(outer);
        Self {
            highlight: outer.map_or(or, |b| b.top_left),
            dark_shadow: outer.map_or(or, |b| b.bottom_right),
            light: inner.map_or(or, |b| b.top_left),
            shadow: inner.map_or(or, |b| b.bottom_right),
        }
    }
}

pub fn color(rgba: Rgba) -> Color32 {
    let [r, g, b, a] = rgba;
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

pub fn color_or(rgba: Option<Rgba>, fallback: Color32) -> Color32 {
    rgba.map_or(fallback, color)
}

fn skin_id() -> Id {
    Id::unique("wasabi-skin")
}

impl Skin {
    pub fn of(ctx: &Context) -> Self {
        ctx.data(|d| d.get_temp(skin_id()))
            .unwrap_or_else(|| Self::new(&ctx.global_style(), &Colors::default(), Arc::default()))
    }

    /// `style` a déjà reçu les couleurs du thème (`super::apply`).
    pub(super) fn new(style: &Style, colors: &Colors, parts: Arc<Parts>) -> Self {
        let v = &style.visuals;
        let beveled = parts.beveled();
        Self {
            beveled,
            font: TextStyle::Body.resolve(style),
            text: v.text_color(),
            weak_text: v.weak_text_color(),
            panel: v.panel_fill,
            field: v.extreme_bg_color,
            selection: v.selection.bg_fill,
            selection_text: v.selection.stroke.color,
            accent: color_or(colors.accent, v.selection.stroke.color),
            menu_selection: menu_selection(style, colors, beveled),
            tooltip: tooltip(colors),
            bevel: BevelColors::of(&parts.button, v.widgets.noninteractive.bg_stroke.color),
            parts,
            terminal: super::terminal::TerminalColors::of(
                colors,
                v.text_color(),
                v.extreme_bg_color,
                (v.selection.bg_fill, v.selection.stroke.color),
            ),
        }
    }

    pub(super) fn install(self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(skin_id(), self));
    }

    pub fn status_colors(&self) -> StatusColors {
        // Teintes soutenues sur fond clair, pastel sur fond sombre.
        let dark = self.panel.intensity() < 0.5;
        let pick = |on_light: [u8; 3], on_dark: [u8; 3]| {
            let [r, g, b] = if dark { on_dark } else { on_light };
            Color32::from_rgb(r, g, b)
        };
        StatusColors {
            good: pick([0, 100, 20], [110, 210, 120]),
            pending: pick([140, 70, 0], [245, 175, 70]),
            ahead: pick([0, 70, 170], [110, 175, 255]),
            bad: pick([165, 0, 20], [255, 120, 120]),
            // Pastilles cerclées : vives, lisibles sur tous les fonds.
            ready_dot: Color32::from_rgb(46, 170, 70),
            pending_dot: Color32::from_rgb(240, 140, 20),
        }
    }

    /// Fonds des changements montrés dans l'aperçu texte, comme sur les
    /// forges : teintes du vert et du rouge fondues dans le fond des listes,
    /// plus franches sur un fond sombre.
    pub fn diff_colors(&self) -> DiffColors {
        let dark = self.field.intensity() < 0.5;
        let green = Color32::from_rgb(46, 160, 67);
        let red = Color32::from_rgb(248, 81, 73);
        let (line, word) = if dark { (0.2, 0.45) } else { (0.12, 0.35) };
        let tint = |color| self.field.lerp_to_gamma(color, line);
        let strong = |color| self.field.lerp_to_gamma(color, word);
        DiffColors {
            added: tint(green),
            added_words: strong(green),
            added_edge: green,
            removed: tint(red),
            removed_words: strong(red),
            removed_edge: red,
        }
    }

    /// Multiplicateur d'une icône dans son état normal.
    pub const PLAIN_TINT: Color32 = Color32::WHITE;

    /// Voile posé sur le fond flouté du mode « aperçu » : il l'assombrit,
    /// comme les visionneuses d'images des sites web.
    pub fn preview_veil(&self) -> Color32 {
        Color32::from_black_alpha(150)
    }

    /// Multiplicateur d'une icône de fichier caché.
    pub fn hidden_tint(&self) -> Color32 {
        Color32::from_white_alpha(140)
    }

    /// Multiplicateur d'une icône de bouton désactivé.
    pub fn disabled_tint(&self) -> Color32 {
        Color32::from_white_alpha(80)
    }

    /// Estompe `tint` pour un élément coupé.
    pub fn cut_tint(&self, tint: Color32) -> Color32 {
        tint.gamma_multiply(0.45)
    }

    /// Multiplicateur d'une icône d'élément de la liste des fichiers.
    pub fn item_tint(&self, selected: bool, hidden: bool) -> Color32 {
        if selected {
            self.selected_tint()
        } else if hidden {
            self.hidden_tint()
        } else {
            Self::PLAIN_TINT
        }
    }

    /// Multiplicateur de couleur d'une image sélectionnée.
    pub fn selected_tint(&self) -> Color32 {
        if self.beveled {
            // Image teintée par la sélection, comme une icône sélectionnée.
            Color32::WHITE.lerp_to_gamma(self.selection, 0.45)
        } else {
            Color32::WHITE
        }
    }
}

/// Un thème en relief surligne toujours ses menus (par défaut, aux couleurs de
/// la sélection) ; un thème plat seulement s'il le demande.
fn menu_selection(style: &Style, colors: &Colors, beveled: bool) -> Option<(Color32, Color32)> {
    let asked = colors.menu_selection.is_some() || colors.menu_selection_text.is_some();
    (beveled || asked).then(|| {
        let selection = &style.visuals.selection;
        (
            color_or(colors.menu_selection, selection.bg_fill),
            color_or(colors.menu_selection_text, selection.stroke.color),
        )
    })
}

/// Infobulles du thème (`tooltip`), sinon celles d'egui.
fn tooltip(colors: &Colors) -> Option<(Color32, Color32)> {
    let (fill, text) = (colors.tooltip?, colors.tooltip_text?);
    Some((color(fill), color(text)))
}

/// Couleurs des états (gestion de versions).
pub struct StatusColors {
    /// À jour, lignes ajoutées.
    pub good: Color32,
    /// À valider.
    pub pending: Color32,
    /// À synchroniser.
    pub ahead: Color32,
    /// Conflit, lignes retirées.
    pub bad: Color32,
    /// Pastille « indexé ou commité, pas encore poussé ».
    pub ready_dot: Color32,
    /// Pastille « pas encore indexé ».
    pub pending_dot: Color32,
}

/// Changements depuis le dernier commit (aperçu texte).
#[derive(Clone, Copy)]
pub struct DiffColors {
    /// Fond d'une ligne ajoutée.
    pub added: Color32,
    /// Fond du texte changé dans une ligne ajoutée.
    pub added_words: Color32,
    /// Filet au bord gauche d'une ligne ajoutée.
    pub added_edge: Color32,
    pub removed: Color32,
    pub removed_words: Color32,
    pub removed_edge: Color32,
}
