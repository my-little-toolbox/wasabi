//! Bordures en relief de Windows 95 : des cadres d'un point, arêtes du haut
//! et de gauche d'une couleur, du bas et de droite d'une autre (qui prennent
//! les coins). Double pour ce qui se presse ou contient, simple pour ce qui
//! est discret.

use eframe::egui::{Color32, Painter, Rect, pos2};

use super::Skin;

#[derive(Debug, Clone, Copy)]
pub enum Bevel {
    /// En saillie : bouton, en-tête de colonne, menu, page d'onglets.
    Raised,
    /// En creux : bouton enfoncé, champ de saisie, liste, case à cocher.
    Sunken,
    /// Saillie légère : bouton plat survolé.
    ThinRaised,
    /// Creux léger : bouton plat enfoncé, barre d'état, séparateur, aperçu,
    /// progression.
    ThinSunken,
}

/// Les quatre arêtes d'un relief, de la plus claire à la plus sombre.
#[derive(Clone, Copy)]
pub struct BevelColors {
    pub highlight: Color32,
    pub light: Color32,
    pub shadow: Color32,
    pub dark_shadow: Color32,
}

/// Relief aux couleurs de l'interface.
pub fn paint(painter: &Painter, rect: Rect, bevel: Bevel) {
    paint_with(painter, rect, bevel, Skin::of(painter.ctx()).bevel);
}

/// Relief aux couleurs `c`.
pub fn paint_with(painter: &Painter, rect: Rect, bevel: Bevel, c: BevelColors) {
    let frame = |inset: f32, top_left, bottom_right| {
        edges(painter, rect.shrink(inset), top_left, bottom_right);
    };
    match bevel {
        Bevel::Raised => {
            frame(0.0, c.highlight, c.dark_shadow);
            frame(1.0, c.light, c.shadow);
        }
        Bevel::Sunken => {
            frame(0.0, c.shadow, c.highlight);
            frame(1.0, c.dark_shadow, c.light);
        }
        Bevel::ThinRaised => frame(0.0, c.highlight, c.shadow),
        Bevel::ThinSunken => frame(0.0, c.shadow, c.highlight),
    }
}

fn edges(painter: &Painter, r: Rect, top_left: Color32, bottom_right: Color32) {
    let fill = |min_x: f32, min_y: f32, max_x: f32, max_y: f32, color| {
        let rect = Rect::from_min_max(pos2(min_x, min_y), pos2(max_x, max_y));
        painter.rect_filled(rect, 0.0, color);
    };
    fill(r.left(), r.top(), r.right(), r.top() + 1.0, top_left);
    fill(r.left(), r.top(), r.left() + 1.0, r.bottom(), top_left);
    fill(
        r.left(),
        r.bottom() - 1.0,
        r.right(),
        r.bottom(),
        bottom_right,
    );
    fill(
        r.right() - 1.0,
        r.top(),
        r.right(),
        r.bottom(),
        bottom_right,
    );
}
