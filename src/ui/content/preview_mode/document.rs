//! Document de Cracotte en mode « aperçu » : mis en page par le rendu de
//! Cracotte, dans une zone qui défile au clavier comme le texte. Les titres
//! se replient d'un clic, les liens s'ouvrent ; l'édition passe par
//! Cracotte.

use eframe::egui::{Rect, Ui, UiBuilder, Vec2};

use super::{notice, text};
use crate::fs::entry::FileEntry;
use crate::model::action::Action;
use crate::preview::DocumentPreview;
use crate::theme::chrome;
use crate::ui::View;
use crate::ui::content::document_preview;

/// Ce que le document affiché retient d'une image à l'autre.
#[derive(Default)]
pub struct DocumentView {
    /// Nouveau fichier : revenir en haut.
    pub rewind: bool,
    /// Titres repliés.
    pub folds: cracotte::render::ViewState,
}

pub fn show(
    ui: &mut Ui,
    area: Rect,
    view: &View<'_>,
    entry: &FileEntry,
    state: &mut DocumentView,
    actions: &mut Vec<Action>,
) {
    let doc = match view.documents.get(entry) {
        DocumentPreview::Ready(doc) => doc,
        DocumentPreview::Loading => return notice(ui, area, "Chargement…"),
        DocumentPreview::Failed => return notice(ui, area, "Lecture impossible"),
    };

    chrome::field(ui, area);
    let inner = area.shrink(2.0);
    let mut child = ui.new_child(UiBuilder::new().id_salt("preview_document").max_rect(inner));
    child.shrink_clip_rect(inner);
    chrome::field_text(&mut child);
    // Fond du document jusqu'en bas, même s'il est court.
    let background = document_preview::theme(&child).background;
    child.painter().rect_filled(inner, 0.0, background);
    let rewind = std::mem::take(&mut state.rewind);
    let folder = entry.path.parent().unwrap_or(&entry.path);
    let followed =
        chrome::scroll_area(&mut child, "preview_document", [false, true], |area, ui| {
            let mut area = area.auto_shrink(false);
            if rewind {
                area = area.scroll_offset(Vec2::ZERO);
            }
            area.show(ui, |ui| {
                text::scroll_keys(ui, inner.height());
                document_preview::show(ui, &doc, &mut state.folds, false, folder)
            })
        });
    actions.extend(followed);
}
