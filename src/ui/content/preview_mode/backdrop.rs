//! Fond du mode « aperçu » : la zone de droite telle qu'elle était avant,
//! floutée. egui n'a pas de filtre de flou : on capture l'écran à l'image
//! qui précède l'aperçu (menus refermés), puis un fil réduit et floute la
//! capture.

use std::sync::{Arc, Mutex};

use eframe::egui::{Color32, ColorImage, Context, Pos2, Rect, TextureHandle, TextureOptions, Ui};

use crate::theme::Skin;
use crate::util::blur::Pixels;

/// Réduction avant le flou, puis rayon du flou (en pixels réduits).
const SHRINK: usize = 4;
const RADIUS: usize = 5;
/// Au-delà, l'aperçu s'affiche sans attendre la capture.
const PATIENCE: f64 = 0.3;

#[derive(Default)]
enum Stage {
    /// La capture sera demandée à la prochaine image.
    #[default]
    Start,
    Requested {
        since: f64,
    },
    /// La capture est arrivée, ou on a cessé de l'attendre.
    Done,
}

#[derive(Default)]
struct Slot {
    captured: bool,
    blurred: Option<ColorImage>,
}

#[derive(Default)]
pub struct Backdrop {
    stage: Stage,
    slot: Arc<Mutex<Slot>>,
    texture: Option<TextureHandle>,
}

impl Backdrop {
    /// `false` tant que la zone `rect` doit encore s'afficher normalement,
    /// le temps d'être capturée.
    pub fn ready(&mut self, ui: &Ui, rect: Rect) -> bool {
        let ctx = ui.ctx();
        let now = ui.input(|i| i.time);
        match self.stage {
            Stage::Start => {
                self.request(ctx, rect);
                self.stage = Stage::Requested { since: now };
                false
            }
            Stage::Requested { since } => {
                let captured = self.slot.lock().is_ok_and(|s| s.captured);
                if captured || now - since > PATIENCE {
                    self.stage = Stage::Done;
                    true
                } else {
                    ctx.request_repaint();
                    false
                }
            }
            Stage::Done => true,
        }
    }

    fn request(&self, ctx: &Context, rect: Rect) {
        let ppp = ctx.pixels_per_point();
        let corner = |p: Pos2| [(p.x * ppp).round() as usize, (p.y * ppp).round() as usize];
        let ([x, y], [right, bottom]) = (corner(rect.min), corner(rect.max));
        let crop = [x, y, right.saturating_sub(x), bottom.saturating_sub(y)];
        let slot = Arc::clone(&self.slot);
        let repaint = ctx.clone();
        ctx.request_screenshot(move |screen| {
            if let Ok(mut slot) = slot.lock() {
                slot.captured = true;
            }
            repaint.request_repaint();
            // La réduction parcourt toute la zone : pas dans le fil de l'interface.
            std::thread::spawn(move || {
                let blurred = blur(&screen, crop);
                if let Ok(mut slot) = slot.lock() {
                    slot.blurred = Some(blurred);
                }
                repaint.request_repaint();
            });
        });
    }

    /// Peint le fond flouté (le panneau tant qu'il n'est pas prêt) et son voile.
    pub fn paint(&mut self, ui: &Ui, rect: Rect) {
        let skin = Skin::of(ui.ctx());
        if let Some(image) = self.slot.lock().ok().and_then(|mut s| s.blurred.take()) {
            let texture = ui
                .ctx()
                .load_texture("preview-backdrop", image, TextureOptions::LINEAR);
            self.texture = Some(texture);
        }
        let painter = ui.painter();
        match &self.texture {
            Some(texture) => {
                let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                painter.image(texture.id(), rect, uv, Skin::PLAIN_TINT);
            }
            None => {
                painter.rect_filled(rect, 0.0, skin.panel);
            }
        }
        painter.rect_filled(rect, 0.0, skin.preview_veil());
    }
}

fn blur(screen: &ColorImage, crop: [usize; 4]) -> ColorImage {
    let full = Pixels {
        width: screen.width(),
        height: screen.height(),
        data: screen.pixels.iter().map(|c| c.to_array()).collect(),
    };
    let small = full.crop(crop).shrink(SHRINK).blur(RADIUS);
    if small.data.is_empty() {
        return ColorImage::new([1, 1], vec![Color32::TRANSPARENT]);
    }
    let pixels = small
        .data
        .iter()
        .map(|&[r, g, b, a]| Color32::from_rgba_premultiplied(r, g, b, a))
        .collect();
    ColorImage::new([small.width, small.height], pixels)
}
