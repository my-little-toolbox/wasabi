//! Bordures en relief, lues dans le thème tartan : chaque relief est celui
//! d'un composant (`button`, `field`…), couches et couleurs comprises.

use eframe::egui::{Painter, Rect};

use super::Skin;
use super::skin::Parts;

/// Composant dont on veut le relief.
#[derive(Debug, Clone, Copy)]
pub enum Part {
    /// Bouton au repos (`button`), en-tête de colonne.
    Button,
    /// Bouton enfoncé (`button:active`).
    ButtonPressed,
    /// Champ de saisie, case à cocher (`field`).
    Field,
    /// Bouton plat survolé, enfoncé (`toolbar-button:hover`, `:active`).
    ToolbarHover,
    ToolbarPressed,
    /// Cadre discret : barre d'état, aperçu (`status-bar`).
    Frame,
    /// Séparateur (`menu-separator`).
    Separator,
    /// Barre de progression (`progress`).
    Progress,
    /// Menu, liste déroulante, panneau flottant (`menu`).
    Menu,
    /// Page d'onglets (`tab`).
    Tab,
}

impl Part {
    fn style(self, parts: &Parts) -> &tartan::ComponentStyle {
        match self {
            Self::Button => &parts.button,
            Self::ButtonPressed => &parts.button_pressed,
            Self::Field => &parts.field,
            Self::ToolbarHover => &parts.toolbar_hover,
            Self::ToolbarPressed => &parts.toolbar_pressed,
            Self::Frame => &parts.status_bar,
            Self::Separator => &parts.separator,
            Self::Progress => &parts.progress,
            Self::Menu => &parts.menu,
            Self::Tab => &parts.tab,
        }
    }
}

pub fn paint(painter: &Painter, rect: Rect, part: Part) {
    let parts = Skin::of(painter.ctx()).parts;
    tartan::component_bevel(painter, rect, part.style(&parts));
}
