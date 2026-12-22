//! Panneau de droite : zone d'informations, liste des fichiers et, en
//! dessous de la liste, le terminal s'il est affiché. En mode « aperçu »,
//! le fichier occupe tout le panneau ; le terminal aussi, en plein écran.

mod details_view;
mod document_preview;
mod gestures;
mod icon_view;
mod info_pane;
mod preview_mode;
mod text_preview;

pub use details_view::ColumnResize;
pub use gestures::Band;
pub use preview_mode::PreviewMode;

use eframe::egui::{
    Rect, ScrollArea, Ui, UiBuilder, containers::scroll_area::ScrollAreaOutput, pos2,
};

use super::{UiState, View, terminal, widgets};
use crate::model::action::Action;
use crate::model::settings::ViewMode;
use crate::theme::chrome;

const INFO_WIDTH: f32 = 200.0;
/// En dessous de cette largeur, la zone d'informations est masquée.
const MIN_WIDTH_FOR_INFO: f32 = 420.0;

pub fn show(ui: &mut Ui, view: &View<'_>, state: &mut UiState, actions: &mut Vec<Action>) {
    widgets::sunken_view(ui, ui.available_size(), |ui| {
        let full = ui.max_rect();
        if let Some(terminals) = view.terminal.as_ref().filter(|_| view.terminal_maximized) {
            let mut child = ui.new_child(UiBuilder::new().id_salt("terminal").max_rect(full));
            child.shrink_clip_rect(full);
            terminal::show(&mut child, full, terminals, true, state, actions);
            return;
        }
        if preview_mode::show(ui, full, view, state, actions) {
            return;
        }
        let mut files = full;

        if full.width() >= MIN_WIDTH_FOR_INFO {
            let split = full.left() + INFO_WIDTH;
            let info = Rect::from_min_max(full.min, pos2(split, full.bottom()));
            files.min.x = split;
            let mut child = ui.new_child(UiBuilder::new().id_salt("info").max_rect(info));
            child.shrink_clip_rect(info);
            info_pane::show(&mut child, view);
        }

        if let Some(terminals) = &view.terminal {
            let height = terminal::height(state, files.height());
            let panel = Rect::from_min_max(pos2(files.left(), files.bottom() - height), files.max);
            files.max.y = panel.top();
            let mut child = ui.new_child(UiBuilder::new().id_salt("terminal").max_rect(panel));
            child.shrink_clip_rect(panel);
            terminal::show(&mut child, panel, terminals, false, state, actions);
        }

        let mut child = ui.new_child(UiBuilder::new().id_salt("files").max_rect(files));
        child.shrink_clip_rect(files);
        match view.settings.view.mode {
            ViewMode::Icons => {
                wheel_zoom(&child, files, state, actions);
                icon_view::show(&mut child, view, state, actions);
            }
            ViewMode::Details => details_view::show(&mut child, view, state, actions),
        }
    });
    state.scroll_to_selection = false;
    state.reset_content_scroll = false;
}

/// Ctrl+molette (ou pincement) au-dessus des fichiers : taille des icônes.
fn wheel_zoom(ui: &Ui, area: Rect, state: &mut UiState, actions: &mut Vec<Action>) {
    /// Zoom (logarithmique) nécessaire pour changer d'un cran.
    const STEP: f32 = 0.2;
    if !ui.rect_contains_pointer(area) {
        state.zoom_accumulator = 0.0;
        return;
    }
    state.zoom_accumulator += ui.input(|i| i.zoom_delta()).ln();
    if state.zoom_accumulator.abs() >= STEP {
        actions.push(Action::ZoomIcons(state.zoom_accumulator.signum() as i32));
        state.zoom_accumulator = 0.0;
    }
}

/// Zone de défilement commune aux vues, remise en haut au changement de dossier.
fn vertical_scroll<R>(
    ui: &mut Ui,
    reset: bool,
    add: impl FnOnce(ScrollArea, &mut Ui) -> ScrollAreaOutput<R>,
) -> R {
    chrome::scroll_area(ui, "files_scroll", [false, true], |area, ui| {
        let area = area.auto_shrink(false);
        // Après le défilement demandé par une barre : le changement de dossier l'emporte.
        let area = if reset {
            area.vertical_scroll_offset(0.0)
        } else {
            area
        };
        add(area, ui)
    })
}
