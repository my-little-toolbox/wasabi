//! Favoris : barre des favoris, menus de leurs dossiers, et fenêtre d'ajout
//! ouverte par l'étoile de la barre d'adresse (comme dans Firefox).

pub mod bar;
pub mod menu;
pub mod panel;

use std::path::Path;

use eframe::egui::{Button, Ui};

use super::View;
use crate::fs::{path::home_dir, trash_bin};
use crate::theme::icons::Icon;

pub use panel::Panel;

/// Côté des icônes de la barre et des menus.
const ICON: f32 = 16.0;

/// Au-delà, un nom est coupé dans les menus.
const MENU_CHARS: usize = 60;

/// Icône d'un favori, d'après le dossier visé.
pub fn icon_for(path: &Path) -> Icon {
    if path.parent().is_none() {
        Icon::Computer
    } else if home_dir().as_deref() == Some(path) {
        Icon::Home
    } else if trash_bin::is_root(path) {
        Icon::Trash
    } else {
        Icon::Folder
    }
}

/// Bouton de menu avec une icône.
fn menu_button<'a>(ui: &Ui, view: &View<'_>, icon: Icon, label: &str) -> Button<'a> {
    let label = shorten(label, MENU_CHARS);
    match view.icons.image(ui.ctx(), icon, ICON) {
        Some(image) => Button::image_and_text(image, label),
        None => Button::new(label),
    }
}

/// `text` coupé à `max` caractères, avec « … ».
fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_owned()
    } else {
        text.chars().take(max - 1).chain(['…']).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortens_long_names() {
        assert_eq!(shorten("abc", 3), "abc");
        assert_eq!(shorten("abcd", 3), "ab…");
        assert_eq!(shorten("éèàù", 3), "éè…");
    }
}
