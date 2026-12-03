//! Fabrication d'une miniature à partir de l'image d'origine.

use std::path::Path;

use image::{DynamicImage, ImageDecoder, ImageReader, Limits, RgbaImage};

/// Au-delà, on renonce plutôt que de saturer la mémoire.
const MAX_FILE_SIZE: u64 = 100 * 1024 * 1024;
const MAX_MEMORY: u64 = 512 * 1024 * 1024;

#[derive(Debug)]
pub struct Rendered {
    pub image: RgbaImage,
    /// Dimensions de l'original (après orientation), si elles sont connues.
    pub original_size: Option<[u32; 2]>,
}

/// Le contenu est-il dans un format que nous savons décoder ?
pub fn is_supported(path: &Path) -> bool {
    ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .ok()
        .and_then(|r| r.format())
        .is_some_and(|f| f.reading_enabled())
}

pub fn render(path: &Path, max_side: u32) -> Result<Rendered, String> {
    let metadata = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if metadata.len() > MAX_FILE_SIZE {
        return Err("fichier trop volumineux".to_owned());
    }

    // Le format est déduit du contenu, pas seulement de l'extension.
    let mut reader = ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .map_err(|e| e.to_string())?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_MEMORY);
    reader.limits(limits);

    let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    // Orientation EXIF : les photos de téléphone sont souvent pivotées.
    let orientation = decoder.orientation().ok();
    if decoder.total_bytes() > MAX_MEMORY {
        return Err("image trop grande".to_owned());
    }
    let mut image = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    if let Some(orientation) = orientation {
        image.apply_orientation(orientation);
    }

    let original_size = Some([image.width(), image.height()]);
    // On réduit les grandes images, sans jamais agrandir les petites.
    if image.width() > max_side || image.height() > max_side {
        image = image.thumbnail(max_side, max_side);
    }

    Ok(Rendered {
        image: image.into_rgba8(),
        original_size,
    })
}
