//! Fils d'arrière-plan.
//!
//! La file d'attente est remplacée à chaque image par la liste des miniatures
//! visibles : ce qui a défilé hors de l'écran n'est pas calculé inutilement.

use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use eframe::egui::Context;

use super::ThumbnailSize;
use super::contents;
use super::render::{self, Rendered};
use super::store::{Original, Store};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Key {
    pub path: PathBuf,
    pub size: ThumbnailSize,
}

/// Version du fichier connue de l'interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Version {
    pub len: u64,
    pub modified: Option<SystemTime>,
    /// Pour un dossier : sa date ne dit rien de ses images, on compte donc
    /// les « Actualiser ». Une réponse d'avant est périmée.
    pub generation: u64,
}

#[derive(Debug, Clone)]
pub struct Job {
    pub key: Key,
    pub version: Version,
}

/// Nombre d'images présentées dans un dossier.
const FOLDER_IMAGES: usize = 4;
/// Limite d'essais, pour un dossier rempli de fichiers illisibles.
const FOLDER_ATTEMPTS: usize = 12;

#[derive(Debug)]
pub enum Output {
    /// Miniature d'un fichier.
    Image(Rendered),
    /// Images d'un dossier : sa couverture seule, ou ses premières images.
    /// Vide si le dossier n'a rien à montrer.
    Folder(Vec<Rendered>),
}

pub type Reply = (Job, Result<Output, String>);

#[derive(Default)]
pub struct Queue {
    pub pending: VecDeque<Job>,
    /// Travaux pris en charge dont la réponse n'a pas encore été reçue.
    pub in_flight: HashSet<Key>,
    pub closed: bool,
}

#[derive(Default)]
pub struct Shared {
    queue: Mutex<Queue>,
    wake: Condvar,
}

impl Shared {
    pub fn lock(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn notify(&self) {
        self.wake.notify_all();
    }

    /// Bloque jusqu'au prochain travail ; `None` quand il faut s'arrêter.
    fn next_job(&self) -> Option<Job> {
        let mut queue = self.lock();
        loop {
            if queue.closed {
                return None;
            }
            if let Some(job) = queue.pending.pop_front() {
                queue.in_flight.insert(job.key.clone());
                return Some(job);
            }
            queue = self
                .wake
                .wait(queue)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

pub fn spawn(
    shared: &Arc<Shared>,
    store: Option<Arc<Store>>,
    replies: &Sender<Reply>,
    ctx: &Context,
) {
    let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
    for _ in 0..(cores / 2).clamp(1, 4) {
        let (shared, store) = (shared.clone(), store.clone());
        let (replies, ctx) = (replies.clone(), ctx.clone());
        std::thread::spawn(move || {
            while let Some(job) = shared.next_job() {
                // Un fichier piégé ne doit pas tuer le fil.
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    produce_for(store.as_deref(), &job.key.path, job.key.size)
                }))
                .unwrap_or_else(|_| Err("décodeur interrompu".to_owned()));
                if replies.send((job, result)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
    }
}

fn produce_for(store: Option<&Store>, path: &Path, size: ThumbnailSize) -> Result<Output, String> {
    if path.is_dir() {
        Ok(Output::Folder(produce_folder(store, path, size)))
    } else {
        produce(store, path, size).map(Output::Image)
    }
}

/// La couverture si elle existe et se lit ; sinon les premières miniatures.
/// Chaque image passe par le cache habituel, rien de plus n'est écrit.
fn produce_folder(store: Option<&Store>, dir: &Path, size: ThumbnailSize) -> Vec<Rendered> {
    if let Some(cover) = contents::cover(dir).and_then(|c| produce(store, &c, size).ok()) {
        return vec![cover];
    }
    // Chaque image n'occupe qu'une partie de l'icône : un format moindre suffit.
    let cell = ThumbnailSize::for_pixels(size.pixels() as f32 / 2.0);
    contents::images(dir)
        .iter()
        .take(FOLDER_ATTEMPTS)
        .filter_map(|image| produce(store, image, cell).ok())
        .take(FOLDER_IMAGES)
        .collect()
}

/// Charge la miniature du cache, ou la fabrique et l'enregistre.
fn produce(store: Option<&Store>, path: &Path, size: ThumbnailSize) -> Result<Rendered, String> {
    let original = Original::open(path).map_err(|e| e.to_string())?;
    let store = store.filter(|s| !s.contains(path));

    if let Some(store) = store {
        if let Some(cached) = store.load(&original, size) {
            return Ok(cached);
        }
        if store.has_failure(&original) {
            return Err("échec déjà enregistré".to_owned());
        }
    }
    // Format inconnu (SVG...) : ce n'est pas un échec à mémoriser, un autre
    // programme pourra produire la miniature.
    if !render::is_supported(path) {
        return Err("format non pris en charge".to_owned());
    }

    // Un fichier piégé qui fait paniquer le décodeur est un échec comme un
    // autre : mémorisé, il ne sera pas redécodé à chaque lancement.
    let result = std::panic::catch_unwind(|| render::render(path, size.pixels()))
        .unwrap_or_else(|_| Err("décodeur interrompu".to_owned()));

    // Si le fichier a changé pendant la lecture, on n'écrit rien.
    let unchanged = Original::open(path).is_ok_and(|now| now == original);
    if let Some(store) = store.filter(|_| unchanged) {
        // Un cache en lecture seule ou plein n'empêche pas l'affichage.
        let _ = match &result {
            Ok(rendered) => store.save(&original, size, rendered),
            Err(_) => store.save_failure(&original),
        };
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_then_reuses_the_cache() {
        let base = std::env::temp_dir().join(format!("wasabi-worker-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let photo = base.join("a.png");
        image::RgbaImage::new(800, 400).save(&photo).unwrap();
        let store = Store::new(base.join("cache"));

        let size = ThumbnailSize::Normal;
        let first = produce(Some(&store), &photo, size).unwrap();
        assert_eq!(first.image.dimensions(), (128, 64));
        let original = Original::open(&photo).unwrap();
        assert!(store.load(&original, size).is_some());

        let broken = base.join("b.png");
        std::fs::write(&broken, b"\x89PNG\r\n\x1a\ncasse").unwrap();
        assert!(produce(Some(&store), &broken, size).is_err());
        assert!(store.has_failure(&Original::open(&broken).unwrap()));

        let unknown = base.join("c.svg");
        std::fs::write(&unknown, "<svg/>").unwrap();
        assert!(produce(Some(&store), &unknown, size).is_err());
        assert!(!store.has_failure(&Original::open(&unknown).unwrap()));

        // Un dossier montre ses 4 premières images lisibles...
        let album = base.join("album");
        std::fs::create_dir(&album).unwrap();
        assert!(produce_folder(Some(&store), &album, size).is_empty());
        std::fs::write(album.join("0-casse.png"), "x").unwrap();
        for i in 1..=6 {
            let image = image::RgbaImage::new(100 + i, 100);
            image.save(album.join(format!("{i}.png"))).unwrap();
        }
        let widths: Vec<u32> = produce_folder(Some(&store), &album, size)
            .iter()
            .map(|r| r.image.width())
            .collect();
        assert_eq!(widths, [101, 102, 103, 104]);

        // ... sauf s'il a une couverture.
        image::RgbaImage::new(300, 300)
            .save(album.join(".folder.png"))
            .unwrap();
        let cover = produce_folder(Some(&store), &album, size);
        assert_eq!(cover.len(), 1);
        assert_eq!(cover[0].image.dimensions(), (128, 128));

        std::fs::remove_dir_all(base).unwrap();
    }
}
