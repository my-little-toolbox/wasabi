//! Façade côté interface : textures en mémoire et demandes aux fils.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};

use eframe::egui::{ColorImage, Context, TextureFilter, TextureHandle, TextureOptions};

use super::ThumbnailSize;
use super::render::Rendered;
use super::store::{self, Store};
use super::worker::{self, Job, Key, Output, Reply, Shared, Version};
use crate::fs::entry::{FileEntry, FileKind};

/// Budget approximatif des textures conservées.
const MEMORY_BUDGET: usize = 192 * 1024 * 1024;

#[derive(Clone)]
pub enum Thumbnail {
    /// Ni une image ni un dossier.
    Unsupported,
    Loading,
    Ready {
        texture: TextureHandle,
        original_size: Option<[u32; 2]>,
    },
    /// Images à glisser dans l'icône d'un dossier (1 à 4).
    Folder(Vec<TextureHandle>),
    Failed,
}

struct Slot {
    version: Version,
    thumbnail: Thumbnail,
    last_used: u64,
    is_folder: bool,
}

#[derive(Default)]
struct Cache {
    slots: HashMap<Key, Slot>,
    /// Demandes de l'image en cours, dans l'ordre d'affichage.
    wanted: Vec<Job>,
    frame: u64,
    /// Augmente à chaque `forget_folders` : un examen de dossier lancé
    /// avant ne doit pas réafficher l'ancien contenu.
    folder_generation: u64,
}

pub struct Thumbnails {
    /// `RefCell` : l'interface lit l'état, mais lire une miniature la demande.
    cache: RefCell<Cache>,
    shared: Arc<Shared>,
    replies: Receiver<Reply>,
}

impl Thumbnails {
    pub fn new(ctx: &Context) -> Self {
        let shared = Arc::new(Shared::default());
        let (sender, replies) = mpsc::channel();
        // Sans dossier de cache, les miniatures restent en mémoire.
        let store = store::default_root().map(|dir| Arc::new(Store::new(dir)));
        worker::spawn(&shared, store, &sender, ctx);
        Self {
            cache: RefCell::default(),
            shared,
            replies,
        }
    }

    /// Miniature d'un élément ; la met en file d'attente si nécessaire.
    /// Pour un dossier, voir [`Self::folder`].
    pub fn get(&self, entry: &FileEntry, size: ThumbnailSize) -> Thumbnail {
        match entry.kind {
            FileKind::Folder => self.folder(&entry.path, size),
            FileKind::Image => {
                let version = Version {
                    len: entry.size,
                    modified: entry.modified,
                    generation: 0,
                };
                self.request(&entry.path, size, version, false)
            }
            _ => Thumbnail::Unsupported,
        }
    }

    pub fn folder(&self, path: &Path, size: ThumbnailSize) -> Thumbnail {
        // La date d'un dossier ne dit rien du contenu de ses images : ces
        // entrées sont plutôt oubliées par `forget_folders`.
        let version = Version {
            len: 0,
            modified: None,
            generation: self.cache.borrow().folder_generation,
        };
        self.request(path, size, version, true)
    }

    fn request(
        &self,
        path: &Path,
        size: ThumbnailSize,
        version: Version,
        is_folder: bool,
    ) -> Thumbnail {
        let key = Key {
            path: path.to_path_buf(),
            size,
        };

        let mut cache = self.cache.borrow_mut();
        let frame = cache.frame;
        let slot = cache.slots.entry(key.clone()).or_insert(Slot {
            version,
            thumbnail: Thumbnail::Loading,
            last_used: frame,
            is_folder,
        });
        // Fichier modifié : on recharge.
        if slot.version != version {
            slot.version = version;
            slot.thumbnail = Thumbnail::Loading;
        }
        slot.last_used = frame;
        let thumbnail = slot.thumbnail.clone();
        if matches!(thumbnail, Thumbnail::Loading) {
            cache.wanted.push(Job { key, version });
        }
        thumbnail
    }

    /// Au début de chaque image : récupère les résultats.
    pub fn begin_frame(&mut self, ctx: &Context) {
        let cache = self.cache.get_mut();
        cache.frame += 1;
        cache.wanted.clear();

        while let Ok((job, result)) = self.replies.try_recv() {
            self.shared.lock().in_flight.remove(&job.key);
            let Some(slot) = cache.slots.get_mut(&job.key) else {
                continue;
            };
            // Réponse périmée.
            if slot.version != job.version {
                continue;
            }
            slot.thumbnail = match result {
                Ok(Output::Image(rendered)) => Thumbnail::Ready {
                    texture: upload(ctx, &rendered),
                    original_size: rendered.original_size,
                },
                Ok(Output::Folder(images)) if !images.is_empty() => {
                    Thumbnail::Folder(images.iter().map(|r| upload(ctx, r)).collect())
                }
                // Dossier sans image, ou image illisible.
                Ok(Output::Folder(_)) | Err(_) => Thumbnail::Failed,
            };
        }
    }

    /// À la fin de chaque image : transmet les demandes et libère la mémoire.
    pub fn end_frame(&mut self) {
        let cache = self.cache.get_mut();
        {
            let mut queue = self.shared.lock();
            let mut seen = HashSet::new();
            queue.pending = cache
                .wanted
                .drain(..)
                .filter(|job| !queue.in_flight.contains(&job.key) && seen.insert(job.key.clone()))
                .collect();
        }
        self.shared.notify();
        evict(cache);
    }

    /// Les dossiers seront examinés à nouveau.
    pub fn forget_folders(&mut self) {
        let cache = self.cache.get_mut();
        cache.folder_generation += 1;
        cache.slots.retain(|_, slot| !slot.is_folder);
    }

    /// Après « Actualiser » : les échecs seront retentés.
    pub fn forget_failures(&mut self) {
        self.cache
            .get_mut()
            .slots
            .retain(|_, slot| !matches!(slot.thumbnail, Thumbnail::Failed));
    }
}

impl Drop for Thumbnails {
    fn drop(&mut self) {
        self.shared.lock().closed = true;
        self.shared.notify();
    }
}

fn upload(ctx: &Context, rendered: &Rendered) -> TextureHandle {
    let size = [
        rendered.image.width() as usize,
        rendered.image.height() as usize,
    ];
    let pixels = ColorImage::from_rgba_unmultiplied(size, rendered.image.as_raw());
    let options = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
    ctx.load_texture("thumbnail", pixels, options)
}

/// Libère les textures les plus anciennement affichées.
fn evict(cache: &mut Cache) {
    let bytes = |slot: &Slot| match &slot.thumbnail {
        Thumbnail::Ready { texture, .. } => texture.byte_size(),
        Thumbnail::Folder(textures) => textures.iter().map(TextureHandle::byte_size).sum(),
        _ => 0,
    };
    let mut total: usize = cache.slots.values().map(bytes).sum();
    if total <= MEMORY_BUDGET {
        return;
    }
    let mut old: Vec<(u64, Key, usize)> = cache
        .slots
        .iter()
        .filter(|(_, s)| s.last_used < cache.frame && bytes(s) > 0)
        .map(|(k, s)| (s.last_used, k.clone(), bytes(s)))
        .collect();
    old.sort_by_key(|o| o.0);
    for (_, key, size) in old {
        if total <= MEMORY_BUDGET {
            break;
        }
        cache.slots.remove(&key);
        total -= size;
    }
}
