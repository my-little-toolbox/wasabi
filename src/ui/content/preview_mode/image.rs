//! Image en mode « aperçu » : ajustée à la zone sans être agrandie, centrée.
//! La molette zoome autour du pointeur ; agrandie au-delà de la zone, l'image
//! défile (barres, ou en la saisissant). Double-clic : taille réelle ou
//! ajustée.

use eframe::egui::{
    CursorIcon, Id, Pos2, Rect, Response, Sense, TextureHandle, Ui, UiBuilder, Vec2, pos2, vec2,
};

use super::notice;
use crate::fs::entry::FileEntry;
use crate::preview::Picture;
use crate::theme::{Skin, chrome};
use crate::thumbnail::{Thumbnail, ThumbnailSize};
use crate::ui::View;

/// Défilement de molette (en points) qui double la taille.
const WHEEL_DOUBLING: f32 = 250.0;
/// Agrandissement maximal, par rapport aux pixels de l'image.
const MAX_ZOOM: f32 = 16.0;

/// Ce que l'image affichée retient d'une image à l'autre.
#[derive(Default)]
pub struct ImageView {
    /// Échelle choisie ; `None` : ajustée à la zone (suit sa taille).
    zoom: Option<f32>,
    /// Échelle et dimensions (en pixels) affichées, pour l'en-tête.
    pub shown: Option<(f32, [u32; 2])>,
    /// Où l'image était dessinée à l'image précédente.
    last_rect: Option<Rect>,
    /// Défilement à imposer à la prochaine image, et défilement actuel.
    pending_offset: Option<Vec2>,
    offset: Vec2,
}

pub fn show(ui: &mut Ui, area: Rect, view: &View<'_>, entry: &FileEntry, state: &mut ImageView) {
    state.shown = None;
    let ctx = ui.ctx().clone();
    let (texture, pixels) = match view.pictures.get(&ctx, entry) {
        Picture::Ready { texture, size } => (texture, size),
        // En attendant l'image entière, sa miniature agrandie.
        Picture::Loading => match view.thumbnails.get(entry, ThumbnailSize::Large) {
            Thumbnail::Ready {
                texture,
                original_size,
            } => {
                let size = texture.size().map(|side| side as u32);
                (texture, original_size.unwrap_or(size))
            }
            _ => {
                notice(ui, area, "Chargement…");
                return;
            }
        },
        Picture::Failed(message) => {
            notice(
                ui,
                area,
                &format!("Impossible d'afficher l'image : {message}"),
            );
            return;
        }
    };
    if pixels.contains(&0) || area.width() < 1.0 || area.height() < 1.0 {
        return;
    }

    // Taille réelle : un pixel de l'image par pixel de l'écran.
    let natural = vec2(pixels[0] as f32, pixels[1] as f32) / ui.pixels_per_point();
    let fit = (area.width() / natural.x)
        .min(area.height() / natural.y)
        .min(1.0);
    wheel_zoom(ui, area, natural, fit, state);
    let scale = state.zoom.unwrap_or(fit);
    state.shown = Some((scale, pixels));
    let size = natural * scale;

    let response = if size.x <= area.width() + 0.5 && size.y <= area.height() + 0.5 {
        let rect = Rect::from_center_size(area.center(), size);
        paint(ui, &texture, rect);
        state.last_rect = Some(rect);
        state.offset = Vec2::ZERO;
        state.pending_offset = None;
        ui.interact(area, Id::unique("preview_image_fit"), Sense::CLICK)
    } else {
        scrolled(ui, area, &texture, size, state)
    };

    if response.double_clicked()
        && let Some(pointer) = response.interact_pointer_pos()
    {
        if state.zoom.is_some() {
            state.zoom = None;
        } else if fit < 1.0 {
            zoom_at(state, natural, fit, 1.0, pointer, area);
        }
    }
}

/// Image plus grande que la zone : elle défile.
fn scrolled(
    ui: &mut Ui,
    area: Rect,
    texture: &TextureHandle,
    size: Vec2,
    state: &mut ImageView,
) -> Response {
    let pending = state.pending_offset.take();
    let mut offset = state.offset;
    let mut child = ui.new_child(UiBuilder::new().id_salt("preview_image").max_rect(area));
    child.shrink_clip_rect(area);
    let (rect, response) =
        chrome::scroll_area(&mut child, "preview_image", [true, true], |area, ui| {
            let mut area = area.auto_shrink(false);
            if let Some(wanted) = pending {
                area = area.scroll_offset(wanted);
            }
            let output = area.show_viewport(ui, |ui, viewport| {
                // Plus petite que la zone sur un axe : centrée sur celui-ci.
                let content = size.max(viewport.size());
                // Pas `click_and_drag` : la zone garderait le clavier.
                let (rect, response) = ui.allocate_exact_size(content, Sense::CLICK | Sense::DRAG);
                let image = Rect::from_center_size(rect.center(), size);
                paint(ui, texture, image);
                (image, response)
            });
            offset = output.state.clamped_offset();
            output
        });
    state.offset = offset;
    state.last_rect = Some(rect);

    // Saisir l'image la fait défiler.
    if response.dragged() {
        state.pending_offset = Some(offset - response.drag_delta());
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }
    response
}

fn paint(ui: &Ui, texture: &TextureHandle, rect: Rect) {
    let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    ui.painter().image(texture.id(), rect, uv, Skin::PLAIN_TINT);
}

/// La molette au-dessus de l'image zoome au lieu de faire défiler.
fn wheel_zoom(ui: &Ui, area: Rect, natural: Vec2, fit: f32, state: &mut ImageView) {
    if !ui.rect_contains_pointer(area) {
        return;
    }
    let Some(pointer) = ui.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let (scroll, pinch) = ui.input_mut(|i| {
        let scroll = i.smooth_scroll_delta;
        i.smooth_scroll_delta = Vec2::ZERO;
        (scroll, i.zoom_delta())
    });
    let factor = (scroll.y / WHEEL_DOUBLING).exp2() * pinch;
    if factor != 1.0 {
        let scale = state.zoom.unwrap_or(fit) * factor;
        zoom_at(state, natural, fit, scale, pointer, area);
    }
}

/// Passe à l'échelle `wanted`, le point de l'image sous `pointer` restant
/// sous le pointeur.
fn zoom_at(state: &mut ImageView, natural: Vec2, fit: f32, wanted: f32, pointer: Pos2, area: Rect) {
    let old = state.zoom.unwrap_or(fit);
    let scale = wanted.clamp(fit, MAX_ZOOM.max(fit));
    // Revenue à la taille ajustée : elle suit de nouveau la zone.
    state.zoom = (scale > fit * 1.001).then_some(scale);

    let last = state
        .last_rect
        .unwrap_or_else(|| Rect::from_center_size(area.center(), natural * old));
    let size = natural * scale;
    let anchor = ((pointer - last.min) / last.size()).clamp(Vec2::ZERO, Vec2::splat(1.0));
    let image_min = pointer - anchor * size;
    let axis = |image_min: f32, area_min: f32, area_len: f32, len: f32| {
        if len > area_len {
            (area_min - image_min).clamp(0.0, len - area_len)
        } else {
            0.0
        }
    };
    state.pending_offset = Some(vec2(
        axis(image_min.x, area.min.x, area.width(), size.x),
        axis(image_min.y, area.min.y, area.height(), size.y),
    ));
}
