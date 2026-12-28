//! Couleurs et police de l'interface, déduites de la palette une fois pour
//! toutes quand elle est appliquée.

use eframe::egui::{Color32, Context, FontFamily, FontId, Id};

use super::bevel::BevelColors;
use super::metrics;
use crate::model::palette::{Palette, contrast};

#[derive(Clone)]
pub struct Skin {
    /// Palette sombre : listes au texte clair.
    pub dark: bool,
    pub font: FontId,
    /// Texte posé sur les panneaux, les boutons et les menus.
    pub text: Color32,
    /// Texte secondaire ou désactivé, petits symboles, au même endroit.
    pub weak_text: Color32,
    /// Fond des panneaux et des boutons.
    pub panel: Color32,
    /// Fond d'un bouton survolé.
    pub hover: Color32,
    /// Fond des listes et champs de saisie.
    pub field: Color32,
    /// Texte des listes et champs de saisie, puis texte secondaire.
    pub field_text: Color32,
    pub weak_field_text: Color32,
    /// Fond de la sélection, d'une entrée de menu survolée ; accents.
    pub selection: Color32,
    /// Texte posé sur la sélection.
    pub selection_text: Color32,
    pub tooltip: Color32,
    /// Texte et contour des infobulles.
    pub tooltip_text: Color32,
    pub bevel: BevelColors,
}

/// Couleur opaque `0xrrggbb`.
pub fn color(rgb: u32) -> Color32 {
    let [_, r, g, b] = rgb.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

/// `a` tirée vers `b` de la fraction `t` (0 à 1).
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    // Au plus proche, les moitiés vers le bas.
    let channel = |a: u8, b: u8| {
        let value = f32::from(a) + (f32::from(b) - f32::from(a)) * t;
        (value - 0.5).ceil() as u8
    };
    Color32::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}

/// `text` effacé vers `back`, des deux tiers au plus (gris de Windows 95) ;
/// moins si le fond, soutenu, le rendrait illisible.
fn weak(text: Color32, back: Color32) -> Color32 {
    const LEAST_CONTRAST: f32 = 2.1;
    let rgb = |c: Color32| u32::from_be_bytes([0, c.r(), c.g(), c.b()]);
    [2.0 / 3.0, 0.6, 0.5, 0.4]
        .into_iter()
        .map(|t| mix(text, back, t))
        .find(|c| contrast(rgb(*c), rgb(back)) >= LEAST_CONTRAST)
        .unwrap_or_else(|| mix(text, back, 0.3))
}

/// Arête éclairée : le fond 1,3 fois plus lumineux, plus un dixième, comme
/// la calcule Redmond97 SE.
fn highlight(face: Color32) -> Color32 {
    let channel = |v: u8| (f32::from(v) * 1.3 + 25.0).min(255.0) as u8;
    Color32::from_rgb(channel(face.r()), channel(face.g()), channel(face.b()))
}

fn skin_id() -> Id {
    Id::unique("wasabi-skin")
}

impl Skin {
    pub fn of(ctx: &Context) -> Self {
        ctx.data(|d| d.get_temp(skin_id()))
            .unwrap_or_else(|| Self::new(Palette::DEFAULT))
    }

    /// Couleurs de la palette, et celles qui s'en déduisent.
    pub(super) fn new(palette: &Palette) -> Self {
        let panel = color(palette.face);
        let text = color(palette.text);
        let field = color(palette.field);
        let field_text = color(palette.field_text);
        let highlight = highlight(panel);
        Self {
            dark: palette.is_dark(),
            font: FontId::new(metrics::TEXT_SIZE, FontFamily::Proportional),
            text,
            weak_text: weak(text, panel),
            panel,
            hover: mix(panel, highlight, 0.25),
            field,
            field_text,
            weak_field_text: mix(field_text, field, 0.5),
            selection: color(palette.selection),
            selection_text: color(palette.selection_text),
            tooltip: color(palette.tooltip),
            tooltip_text: color(palette.tooltip_text),
            bevel: BevelColors {
                highlight,
                light: mix(panel, highlight, 0.5),
                shadow: mix(panel, Color32::BLACK, 1.0 / 3.0),
                dark_shadow: color(palette.edge),
            },
        }
    }

    pub(super) fn install(self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(skin_id(), self));
    }

    /// Couleurs des états posés sur `background` : teintes soutenues sur un
    /// fond clair, pastel sur un fond sombre.
    pub fn status_colors(&self, background: Color32) -> StatusColors {
        let dark = background.intensity() < 0.5;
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
        Color32::WHITE.lerp_to_gamma(self.selection, 0.45)
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Couleurs système de Windows 95 : déduites, elles doivent tomber juste.
    #[test]
    fn chicago_95_has_the_colors_of_windows() {
        let skin = Skin::new(Palette::DEFAULT);
        assert!(!skin.dark);
        assert_eq!(skin.panel, color(0xc0c0c0));
        assert_eq!(skin.weak_text, color(0x808080));
        assert_eq!(skin.hover, color(0xd0d0d0));
        assert_eq!(skin.bevel.highlight, color(0xffffff));
        assert_eq!(skin.bevel.light, color(0xdfdfdf));
        assert_eq!(skin.bevel.shadow, color(0x808080));
        assert_eq!(skin.bevel.dark_shadow, color(0x0a0a0a));
    }

    /// Les reliefs restent visibles, même sur les fonds les plus sombres.
    #[test]
    fn edges_go_from_light_to_dark() {
        for palette in &crate::model::palette::ALL {
            let skin = Skin::new(palette);
            let c = skin.bevel;
            let steps = [c.highlight, c.light, skin.panel, c.shadow, c.dark_shadow];
            for pair in steps.windows(2) {
                let sum = |c: Color32| u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b());
                assert!(sum(pair[0]) > sum(pair[1]), "{} : {steps:?}", palette.label);
            }
        }
    }
}
