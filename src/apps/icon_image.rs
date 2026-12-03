//! Image d'une icône d'application (PNG ou SVG), réduite à un carré de
//! `side` pixels, proportions gardées. Appelé hors du fil de l'interface.

use std::path::Path;

use eframe::egui::ColorImage;
use image::imageops::{self, FilterType};
use image::{ImageReader, Limits, RgbaImage};
use resvg::{tiny_skia, usvg};

/// Au-delà, le fichier n'est pas une icône raisonnable.
const MAX_BYTES: u64 = 4 << 20;

pub fn load(path: &Path, side: u32) -> Option<ColorImage> {
    if side == 0 || std::fs::metadata(path).ok()?.len() > MAX_BYTES {
        return None;
    }
    let is_svg = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    if is_svg {
        svg(&std::fs::read(path).ok()?, side)
    } else {
        raster(path, side)
    }
}

fn svg(data: &[u8], side: u32) -> Option<ColorImage> {
    let tree = usvg::Tree::from_data(data, &usvg::Options::default()).ok()?;
    let size = tree.size();
    let scale = side as f32 / size.width().max(size.height());
    let (dx, dy) = (
        (side as f32 - size.width() * scale) / 2.0,
        (side as f32 - size.height() * scale) / 2.0,
    );
    let mut pixmap = tiny_skia::Pixmap::new(side, side)?;
    let transform = tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    let side = side as usize;
    Some(ColorImage::from_rgba_premultiplied(
        [side, side],
        pixmap.data(),
    ))
}

fn raster(path: &Path, side: u32) -> Option<ColorImage> {
    let mut reader = ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    reader.limits(limits);
    let image = reader.decode().ok()?.to_rgba8();
    Some(fit(&image, side))
}

/// Réduit (ou agrandit) l'image dans un carré transparent de `side` pixels.
fn fit(image: &RgbaImage, side: u32) -> ColorImage {
    let (w, h) = image.dimensions();
    let scale = side as f32 / w.max(h).max(1) as f32;
    let (nw, nh) = (
        ((w as f32 * scale).round() as u32).clamp(1, side),
        ((h as f32 * scale).round() as u32).clamp(1, side),
    );
    let resized = if (nw, nh) == (w, h) {
        image.clone()
    } else {
        imageops::resize(image, nw, nh, FilterType::CatmullRom)
    };
    let mut canvas = RgbaImage::new(side, side);
    imageops::overlay(
        &mut canvas,
        &resized,
        i64::from((side - nw) / 2),
        i64::from((side - nh) / 2),
    );
    let side = side as usize;
    ColorImage::from_rgba_unmultiplied([side, side], canvas.as_raw())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_in_a_square() {
        let wide = RgbaImage::from_pixel(32, 16, image::Rgba([255, 0, 0, 255]));
        let image = fit(&wide, 16);
        assert_eq!(image.size, [16, 16]);
        // Bandes transparentes en haut et en bas, rouge au milieu.
        assert_eq!(image.pixels[0].a(), 0);
        assert_eq!(image.pixels[8 * 16 + 8].r(), 255);
    }

    #[test]
    fn renders_svg() {
        let data = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="blue"/></svg>"#;
        let image = svg(data, 24).expect("SVG lisible");
        assert_eq!(image.size, [24, 24]);
        assert_eq!(image.pixels[12 * 24 + 12].b(), 255);
    }
}
