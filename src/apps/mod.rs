//! Applications capables d'ouvrir un fichier, comme les propose Thunar
//! (« Ouvrir avec ») : type MIME du fichier, fichiers `.desktop` et
//! `mimeapps.list` du système et de l'utilisateur. Tout est lu par un fil
//! d'arrière-plan, avec les icônes des applications (thème d'icônes du
//! bureau) ; le catalogue est relu s'il date un peu (une application a pu
//! être installée).

pub mod associations;
pub mod desktop_entry;
pub mod exec;
pub mod icon_image;
pub mod icon_theme;
pub mod mime;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};

use associations::Catalog;
pub use associations::Handlers;
pub use desktop_entry::DesktopApp;
use icon_theme::IconThemes;
use mime::MimeDb;

use crate::util::worker;

/// Au-delà, le catalogue est relu.
const MAX_AGE: Duration = Duration::from_secs(10);

/// Demande au fil : ces éléments, et le côté des icônes en pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Request {
    paths: Vec<PathBuf>,
    side: u32,
}

/// Contenu de « Ouvrir avec » : applications et leurs icônes.
#[derive(Default)]
pub struct Menu {
    pub handlers: Handlers,
    /// Icône de chaque application (par identifiant), si elle en a une.
    icons: HashMap<String, Arc<ColorImage>>,
    side: u32,
}

/// Ce que le fil garde d'une demande à l'autre.
struct Cache {
    at: Instant,
    db: MimeDb,
    catalog: Catalog,
    themes: IconThemes,
    /// Images déjà décodées, par nom d'icône et côté.
    images: HashMap<(String, u32), Option<Arc<ColorImage>>>,
}

impl Cache {
    fn load() -> Self {
        let db = MimeDb::load();
        let catalog = Catalog::load(&db);
        Self {
            at: Instant::now(),
            db,
            catalog,
            themes: IconThemes::load(),
            images: HashMap::new(),
        }
    }

    fn menu(&mut self, request: &Request) -> Menu {
        let mut lineages: Vec<Vec<String>> = Vec::new();
        for path in &request.paths {
            let lineage = self.db.lineage(&self.db.type_of(path));
            if !lineages.contains(&lineage) {
                lineages.push(lineage);
            }
        }
        let handlers = self.catalog.handlers(&lineages);
        let mut icons = HashMap::new();
        for app in handlers.default.iter().chain(&handlers.others) {
            if let Some(image) = app
                .icon
                .as_deref()
                .and_then(|i| self.image(i, request.side))
            {
                icons.insert(app.id.clone(), image);
            }
        }
        Menu {
            handlers,
            icons,
            side: request.side,
        }
    }

    fn image(&mut self, icon: &str, side: u32) -> Option<Arc<ColorImage>> {
        let themes = &self.themes;
        self.images
            .entry((icon.to_owned(), side))
            .or_insert_with(|| {
                let file = themes.find(icon, side)?;
                icon_image::load(&file, side).map(Arc::new)
            })
            .clone()
    }
}

pub struct Applications {
    requests: Sender<Request>,
    results: Receiver<(Request, Arc<Menu>)>,
    state: RefCell<State>,
}

#[derive(Default)]
struct State {
    sent: Option<Request>,
    received: Option<(Request, Arc<Menu>)>,
    /// Textures des icônes, par application et côté.
    textures: HashMap<(String, u32), TextureHandle>,
}

impl Applications {
    pub fn new(ctx: &Context) -> Self {
        let mut cache: Option<Cache> = None;
        let (requests, results) = worker::latest(ctx, Arc::default, move |request: &Request| {
            let cache = match &mut cache {
                Some(cache) if cache.at.elapsed() <= MAX_AGE => cache,
                stale => stale.insert(Cache::load()),
            };
            Arc::new(cache.menu(request))
        });
        Self {
            requests,
            results,
            state: RefCell::default(),
        }
    }

    /// Applications pour ces éléments, icônes de `side` pixels ; `None`
    /// tant que le fil cherche.
    pub fn get(&self, paths: &[PathBuf], side: u32) -> Option<Arc<Menu>> {
        let wanted = Request {
            paths: paths.to_vec(),
            side,
        };
        let mut state = self.state.borrow_mut();
        while let Ok(result) = self.results.try_recv() {
            state.received = Some(result);
        }
        if state.sent.as_ref() != Some(&wanted) {
            let _ = self.requests.send(wanted.clone());
            state.sent = Some(wanted);
        }
        // Une réponse pour les mêmes éléments sert en attendant, même si
        // le côté des icônes a changé (zoom).
        state
            .received
            .as_ref()
            .filter(|(asked, _)| asked.paths == paths)
            .map(|(_, menu)| menu.clone())
    }

    /// Texture de l'icône de `app` dans `menu`, créée à la première demande.
    pub fn icon(&self, ctx: &Context, menu: &Menu, app: &DesktopApp) -> Option<TextureId> {
        let image = menu.icons.get(&app.id)?;
        let key = (app.id.clone(), menu.side);
        let mut state = self.state.borrow_mut();
        let texture = state.textures.entry(key).or_insert_with(|| {
            ctx.load_texture(
                format!("app-icon-{}-{}", app.id, menu.side),
                ColorImage::clone(image),
                TextureOptions::LINEAR,
            )
        });
        Some(texture.id())
    }

    /// Application d'identifiant `id` parmi celles proposées en dernier.
    pub fn find(&self, id: &str) -> Option<DesktopApp> {
        let state = self.state.borrow();
        let (_, menu) = state.received.as_ref()?;
        let handlers = &menu.handlers;
        handlers
            .default
            .iter()
            .chain(&handlers.others)
            .find(|app| app.id == id)
            .cloned()
    }
}
