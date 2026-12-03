//! Captures du manuel en textures : décodées par un fil à la première
//! demande, puis gardées (le manuel en compte quelques dizaines).

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender};

use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};

use crate::util::worker;

#[derive(Clone)]
pub enum Picture {
    Loading,
    Ready(TextureHandle),
    Missing,
}

type Decoded = (String, Option<ColorImage>);

pub struct HelpImages {
    requests: Sender<String>,
    results: Receiver<Decoded>,
    cache: RefCell<HashMap<String, Picture>>,
}

impl HelpImages {
    pub fn new(ctx: &Context) -> Self {
        let (requests, results) = worker::deduplicated(
            ctx,
            |a, b| a == b,
            |source: String| {
                let image = super::image(&source).and_then(decode);
                (source, image)
            },
        );
        Self {
            requests,
            results,
            cache: RefCell::new(HashMap::new()),
        }
    }

    /// La capture `source` (`images/x.png`), demandée au fil si besoin.
    pub fn get(&self, ctx: &Context, source: &str) -> Picture {
        let mut cache = self.cache.borrow_mut();
        while let Ok((name, image)) = self.results.try_recv() {
            let picture = match image {
                Some(image) => {
                    Picture::Ready(ctx.load_texture(format!("help-{name}"), image, OPTIONS))
                }
                None => Picture::Missing,
            };
            cache.insert(name, picture);
        }
        if let Some(picture) = cache.get(source) {
            return picture.clone();
        }
        if super::image(source).is_none() {
            return Picture::Missing;
        }
        let _ = self.requests.send(source.to_owned());
        cache.insert(source.to_owned(), Picture::Loading);
        Picture::Loading
    }
}

/// Réduites à l'écran : les mipmaps évitent le crénelage du texte capturé.
const OPTIONS: TextureOptions = TextureOptions {
    magnification: eframe::egui::TextureFilter::Linear,
    minification: eframe::egui::TextureFilter::Linear,
    wrap_mode: eframe::egui::TextureWrapMode::ClampToEdge,
    mipmap_mode: Some(eframe::egui::TextureFilter::Linear),
};

fn decode(bytes: &[u8]) -> Option<ColorImage> {
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .ok()?
        .to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, image.as_raw()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_capture_decodes() {
        for (name, bytes) in super::super::embedded::IMAGES {
            assert!(super::decode(bytes).is_some(), "{name}");
        }
    }
}
