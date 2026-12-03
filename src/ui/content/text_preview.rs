//! Aperçu d'un fichier texte dans la zone d'information, de la même hauteur
//! au plus qu'une image. La mise en forme sert aussi au mode « aperçu ».

use eframe::egui::{
    Color32, FontId, Rect, Sense, TextFormat, Ui, pos2, text::LayoutJob, text::TextWrapping, vec2,
};

use crate::preview::Snippet;
use crate::theme::{Skin, chrome};

const FONT_SIZE: f32 = 10.0;
const LINE: f32 = 12.0;
const PADDING: f32 = 5.0;

/// Dessine l'aperçu dans un cadre d'au plus `max_height` points.
pub fn show(ui: &mut Ui, snippet: &Snippet, max_height: f32) {
    let skin = Skin::of(ui.ctx());
    let width = (ui.available_width() - 4.0).max(1.0);
    let inner_width = (width - 2.0 * PADDING).max(1.0);

    let mut job = layout_job(snippet, skin.text, FontId::monospace(FONT_SIZE), LINE);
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
    ui.painter()
        .with_clip_rect(inner.intersect(ui.clip_rect()))
        .galley(inner.min, galley, skin.text);
}

/// Texte coloré, sans coupure de ligne (à régler par l'appelant).
pub fn layout_job(snippet: &Snippet, text: Color32, font: FontId, line: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    for span in &snippet.spans {
        let color = span
            .color
            .map_or(text, |[r, g, b]| Color32::from_rgb(r, g, b));
        let mut format = TextFormat::simple(font.clone(), color);
        format.line_height = Some(line);
        job.append(&span.text, 0.0, format);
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
