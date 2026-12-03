//! Image entière pour le mode « aperçu » : décodée par un fil, réduite
//! seulement si elle dépasse la taille de texture permise par la carte
//! graphique. Une seule image est gardée en mémoire.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::time::SystemTime;

use eframe::egui::{ColorImage, Context, TextureFilter, TextureHandle, TextureOptions};

use crate::fs::entry::FileEntry;
use crate::thumbnail::decode_image;
use crate::util::worker;

#[derive(Clone)]
pub enum Picture {
    Loading,
    Ready {
        texture: TextureHandle,
        /// Dimensions de l'original, en pixels (la texture peut être réduite).
        size: [u32; 2],
    },
    Failed(String),
}

/// Ce qui, en changeant, impose de relire l'image.
#[derive(Debug, Clone, PartialEq)]
struct Request {
    path: PathBuf,
    modified: Option<SystemTime>,
    size: u64,
    max_side: u32,
}

type Decoded = Result<(ColorImage, [u32; 2]), String>;

pub struct Pictures {
    requests: Sender<Request>,
    results: Receiver<(Request, Decoded)>,
    current: RefCell<Option<(Request, Picture)>>,
}

impl Pictures {
    pub fn new(ctx: &Context) -> Self {
        let (requests, results) = worker::latest(
            ctx,
            || Err("décodage interrompu".to_owned()),
            |request: &Request| decode(request),
        );
        Self {
            requests,
            results,
            current: RefCell::new(None),
        }
    }

    /// L'image de `entry`, demandée au fil si besoin.
    pub fn get(&self, ctx: &Context, entry: &FileEntry) -> Picture {
        let wanted = Request {
            path: entry.path.clone(),
            modified: entry.modified,
            size: entry.size,
            max_side: ctx.input(|i| i.max_texture_side).max(1) as u32,
        };
        let mut current = self.current.borrow_mut();
        while let Ok((request, decoded)) = self.results.try_recv() {
            if current.as_ref().is_some_and(|(r, _)| *r == request) {
                let picture = match decoded {
                    Ok((image, size)) => Picture::Ready {
                        texture: ctx.load_texture("preview-picture", image, OPTIONS),
                        size,
                    },
                    Err(message) => Picture::Failed(message),
                };
                *current = Some((request, picture));
            }
        }
        match &*current {
            Some((request, picture)) if *request == wanted => picture.clone(),
            _ => {
                let _ = self.requests.send(wanted.clone());
                *current = Some((wanted, Picture::Loading));
                Picture::Loading
            }
        }
    }

    /// Quitte le mode « aperçu » ou actualise : libère la texture.
    pub fn forget(&mut self) {
        *self.current.get_mut() = None;
    }
}

/// Les mipmaps évitent le crénelage d'une grande photo réduite à l'écran.
const OPTIONS: TextureOptions = TextureOptions {
    magnification: TextureFilter::Linear,
    minification: TextureFilter::Linear,
    wrap_mode: eframe::egui::TextureWrapMode::ClampToEdge,
    mipmap_mode: Some(TextureFilter::Linear),
};

fn decode(request: &Request) -> Decoded {
    let rendered = decode_image(&request.path, request.max_side)?;
    let size = rendered
        .original_size
        .unwrap_or([rendered.image.width(), rendered.image.height()]);
    let pixels = [
        rendered.image.width() as usize,
        rendered.image.height() as usize,
    ];
    let image = ColorImage::from_rgba_unmultiplied(pixels, rendered.image.as_raw());
    Ok((image, size))
}
