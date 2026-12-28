//! Texte en mode « aperçu » : le fichier entier (dans une limite), coloré,
//! dans une zone qui défile. Le clavier fait défiler : flèches haut et bas,
//! pages, début et fin.

use eframe::egui::{
    FontId, Key, Modifiers, Rect, RichText, Sense, Ui, UiBuilder, Vec2, style, text::TextWrapping,
    vec2,
};

use super::notice;
use crate::fs::entry::FileEntry;
use crate::preview::{FULL_TEXT_BYTES, TextPreview};
use crate::theme::{Skin, chrome};
use crate::ui::View;
use crate::ui::content::text_preview;

const FONT_SIZE: f32 = 13.0;
const LINE: f32 = 17.0;
const PADDING: f32 = 8.0;
/// Lignes parcourues par une flèche.
const ARROW_LINES: f32 = 3.0;

/// Ce que le texte affiché retient d'une image à l'autre.
#[derive(Default)]
pub struct TextView {
    /// Nouveau fichier : revenir en haut.
    pub rewind: bool,
    /// Le fichier est plus long que ce qui est montré.
    pub truncated: bool,
}

pub fn show(ui: &mut Ui, area: Rect, view: &View<'_>, entry: &FileEntry, state: &mut TextView) {
    state.truncated = false;
    let snippet = match view.full_texts.get(entry, ui.visuals().dark_mode) {
        TextPreview::Ready(snippet) => snippet,
        TextPreview::Loading => return notice(ui, area, "Chargement…"),
        TextPreview::Empty => return notice(ui, area, "Fichier vide"),
        TextPreview::Unsupported => {
            return notice(ui, area, "Pas d'aperçu : ce fichier n'est pas du texte.");
        }
        TextPreview::Failed => return notice(ui, area, "Lecture impossible"),
    };
    state.truncated = snippet.truncated;

    chrome::field(ui, area);
    let inner = area.shrink(2.0);
    let mut child = ui.new_child(UiBuilder::new().id_salt("preview_text").max_rect(inner));
    child.shrink_clip_rect(inner);
    let skin = Skin::of(ui.ctx());
    let rewind = std::mem::take(&mut state.rewind);
    let axes = [!snippet.wrap, true];
    chrome::scroll_area(&mut child, "preview_text", axes, |area, ui| {
        let mut area = area.auto_shrink(false);
        if rewind {
            area = area.scroll_offset(Vec2::ZERO);
        }
        area.show(ui, |ui| {
            scroll_keys(ui, inner.height());
            let mut job =
                text_preview::layout_job(&snippet, &skin, FontId::monospace(FONT_SIZE), LINE);
            job.wrap = TextWrapping {
                max_width: if snippet.wrap {
                    (ui.available_width() - 2.0 * PADDING).max(1.0)
                } else {
                    f32::INFINITY
                },
                ..TextWrapping::default()
            };
            let galley = ui.painter().layout_job(job);
            let (rect, _) =
                ui.allocate_exact_size(galley.size() + Vec2::splat(2.0 * PADDING), Sense::empty());
            let origin = rect.min + Vec2::splat(PADDING);
            // Fonds des lignes changées sur toute la largeur visible, filet
            // toujours au bord gauche, même après un défilement horizontal.
            let visible = ui.clip_rect();
            text_preview::paint_changes(
                ui.painter(),
                &galley,
                origin,
                (
                    rect.left().max(visible.left()),
                    rect.right().max(visible.right()),
                ),
                &snippet.changes,
            );
            ui.painter().galley(origin, galley, skin.field_text);
            if snippet.truncated {
                ui.horizontal(|ui| {
                    ui.add_space(PADDING);
                    let kib = FULL_TEXT_BYTES / 1024;
                    ui.label(
                        RichText::new(format!(
                            "… la suite n'est pas affichée (aperçu limité à {kib} Ko)."
                        ))
                        .italics()
                        .color(skin.weak_field_text),
                    );
                });
                ui.add_space(PADDING);
            }
        })
    });
}

/// Touches de défilement, consommées ici : les flèches gauche et droite
/// changent de fichier (`app/shortcuts.rs`).
pub(super) fn scroll_keys(ui: &mut Ui, page: f32) {
    // Un champ de saisie ou une boîte de dialogue garde ses touches.
    if ui.ctx().egui_wants_keyboard_input() {
        return;
    }
    let page = (page - 2.0 * LINE).max(LINE);
    let far = 1.0e7;
    let mut delta = 0.0;
    ui.input_mut(|input| {
        for (key, step) in [
            (Key::ArrowUp, ARROW_LINES * LINE),
            (Key::ArrowDown, -ARROW_LINES * LINE),
            (Key::PageUp, page),
            (Key::PageDown, -page),
            (Key::Home, far),
            (Key::End, -far),
        ] {
            while input.consume_key(Modifiers::NONE, key) {
                delta += step;
            }
        }
    });
    if delta != 0.0 {
        ui.scroll_with_delta_animation(vec2(0.0, delta), style::ScrollAnimation::none());
    }
}
