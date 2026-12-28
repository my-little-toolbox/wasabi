//! Aperçu d'un fichier texte dans la zone d'information, de la même hauteur
//! au plus qu'une image. La mise en forme sert aussi au mode « aperçu ».
//!
//! Un fichier changé depuis le dernier commit montre ses changements comme
//! les forges : lignes ajoutées sur fond vert, lignes retirées sur fond
//! rouge, texte changé dans une ligne surligné plus fort.

use eframe::egui::{
    Color32, FontId, Painter, Pos2, Rect, Sense, TextFormat, Ui, pos2, text::LayoutJob,
    text::TextWrapping, vec2,
};
use eframe::epaint::Galley;

use crate::preview::{LineChange, Snippet};
use crate::theme::{DiffColors, Skin, chrome};

const FONT_SIZE: f32 = 10.0;
const LINE: f32 = 12.0;
const PADDING: f32 = 5.0;
/// Largeur du filet qui marque une ligne changée au bord gauche.
const EDGE: f32 = 2.0;

/// Dessine l'aperçu dans un cadre d'au plus `max_height` points.
pub fn show(ui: &mut Ui, snippet: &Snippet, max_height: f32) {
    let skin = Skin::of(ui.ctx());
    let width = (ui.available_width() - 4.0).max(1.0);
    let inner_width = (width - 2.0 * PADDING).max(1.0);

    let mut job = layout_job(snippet, &skin, FontId::monospace(FONT_SIZE), LINE);
    job.wrap = TextWrapping {
        max_width: if snippet.wrap {
            inner_width
        } else {
            f32::INFINITY
        },
        // Des lignes entières seulement.
        max_rows: ((max_height - 2.0 * PADDING) / LINE).floor() as usize,
        overflow_character: None,
        ..TextWrapping::default()
    };
    let galley = ui.painter().layout_job(job);

    let height = (galley.size().y + 2.0 * PADDING).min(max_height);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::empty());
    chrome::field(ui, rect);
    let inner = Rect::from_min_max(
        rect.min + vec2(PADDING, PADDING),
        pos2(rect.right() - 2.0, rect.bottom() - 2.0),
    );
    let field = rect.shrink(2.0);
    let painter = ui.painter().with_clip_rect(field.intersect(ui.clip_rect()));
    paint_changes(
        &painter,
        &galley,
        inner.min,
        (field.left(), field.right()),
        &snippet.changes,
    );
    ui.painter()
        .with_clip_rect(inner.intersect(ui.clip_rect()))
        .galley(inner.min, galley, skin.field_text);
}

/// Texte coloré, sans coupure de ligne (à régler par l'appelant). Le texte
/// changé d'une ligne a son propre fond.
pub fn layout_job(snippet: &Snippet, skin: &Skin, font: FontId, line: f32) -> LayoutJob {
    let diff = skin.diff_colors();
    let mut job = LayoutJob::default();
    let mut index = 0;
    for span in &snippet.spans {
        let color = span
            .color
            .map_or(skin.field_text, |[r, g, b]| Color32::from_rgb(r, g, b));
        let mut format = TextFormat::simple(font.clone(), color);
        format.line_height = Some(line);
        if span.changed {
            format.background = match snippet.changes.get(index) {
                Some(LineChange::Added) => diff.added_words,
                Some(LineChange::Removed) => diff.removed_words,
                _ => Color32::TRANSPARENT,
            };
        }
        job.append(&span.text, 0.0, format);
        index += span.text.matches('\n').count();
    }
    // La dernière fin de ligne ajouterait une ligne vide.
    if job.text.ends_with('\n') {
        job.text.pop();
        if let Some(last) = job.sections.last_mut() {
            last.byte_range.end = job.text.len().into();
        }
    }
    job
}

/// Fond des lignes ajoutées ou retirées de `galley` (posé en `origin`), de
/// `left` à `right`, et filet au bord gauche. À dessiner avant le texte.
pub fn paint_changes(
    painter: &Painter,
    galley: &Galley,
    origin: Pos2,
    (left, right): (f32, f32),
    changes: &[LineChange],
) {
    if changes.is_empty() {
        return;
    }
    let colors: DiffColors = Skin::of(painter.ctx()).diff_colors();
    let mut index = 0;
    let rows = &galley.rows;
    for (number, row) in rows.iter().enumerate() {
        let (fill, edge) = match changes.get(index) {
            Some(LineChange::Added) => (colors.added, colors.added_edge),
            Some(LineChange::Removed) => (colors.removed, colors.removed_edge),
            _ => (Color32::TRANSPARENT, Color32::TRANSPARENT),
        };
        if row.ends_with_newline {
            index += 1;
        }
        if fill == Color32::TRANSPARENT {
            continue;
        }
        let top = origin.y + row.pos.y;
        // Jusqu'à la rangée suivante : pas de jour entre deux lignes.
        let bottom = rows
            .get(number + 1)
            .map_or(top + row.row.size.y, |next| origin.y + next.pos.y);
        let band = Rect::from_x_y_ranges(left..=right, top..=bottom);
        painter.rect_filled(band, 0.0, fill);
        let mark = Rect::from_x_y_ranges(left..=left + EDGE, top..=bottom);
        painter.rect_filled(mark, 0.0, edge);
    }
}
