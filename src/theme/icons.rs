//! Icônes vectorielles de l'application (`assets/icons/*.svg`).
//!
//! Les SVG sont intégrés à l'exécutable puis convertis en image à la taille
//! exacte d'affichage, en pixels de l'écran : ils restent nets à toutes les
//! tailles. Chaque couple (icône, taille) n'est calculé qu'une fois. Les ciels
//! de la zone d'informations, aux flous longs à calculer, le sont par un fil.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};

use eframe::egui::{
    Color32, ColorImage, Context, IconData, Image, Painter, Rect, TextureHandle, TextureOptions,
    emath::GuiRounding, load::SizedTexture, pos2, vec2,
};
use resvg::{tiny_skia, usvg};

use crate::fs::entry::{FileEntry, FileKind};
use crate::util::worker;

/// Au-delà, une icône est agrandie au lieu d'être redessinée.
const MAX_PIXELS: u32 = 1024;

macro_rules! icons {
    ($($name:ident => $file:literal,)+) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Icon {
            $($name,)+
        }

        impl Icon {
            #[cfg(test)]
            const ALL: &[Icon] = &[$(Self::$name,)+];

            fn svg(self) -> &'static [u8] {
                match self {
                    $(Self::$name => include_bytes!(
                        concat!("../../assets/icons/", $file, ".svg")
                    ),)+
                }
            }
        }
    };
}

icons! {
    Folder => "folder",
    FolderOpen => "folder-open",
    FolderBack => "folder-back",
    FolderFrontOne => "folder-front-one",
    FolderFrontMany => "folder-front-many",
    Computer => "computer",
    Home => "home",
    Trash => "trash",
    Repository => "git-repository",
    RepositoryUnpushed => "git-repository-unpushed",
    File => "file",
    Text => "file-text",
    Cracotte => "file-cracotte",
    Image => "image",
    Audio => "audio",
    Video => "video",
    Archive => "archive",
    Executable => "executable",
    Broken => "file-broken",
    Back => "back",
    Forward => "forward",
    Up => "up",
    Refresh => "refresh",
    Views => "views",
    Tasks => "tasks",
    TreeExpand => "tree-expand",
    TreeCollapse => "tree-collapse",
    SortAscending => "sort-ascending",
    SortDescending => "sort-descending",
    App => "app",
    InfoBackdrop => "info-backdrop",
    InfoBackdropNight => "info-backdrop-night",
    Terminal => "terminal",
    Makefile => "makefile",
    Editor => "editor",
    Play => "play",
    PhpElephant => "php-elephant",
    RustCrab => "rust-crab",
    YarnCat => "yarn-cat",
    Stop => "stop",
    Hammer => "hammer",
    Infinity => "infinity",
    Star => "star",
    StarFilled => "star-filled",
    BookmarkFolder => "bookmark-folder",
    HelpBook => "help-book",
    HelpBookOpen => "help-book-open",
    HelpPage => "help-page",
    HelpPane => "help-pane",
}

impl Icon {
    /// Trop longue à dessiner pour le fil de l'interface (flous).
    fn is_slow(self) -> bool {
        matches!(self, Self::InfoBackdrop | Self::InfoBackdropNight)
    }

    /// Icône d'un élément : celle de sa famille, sauf pour un document
    /// Cracotte (`.crac`), qui a la sienne.
    pub fn for_entry(entry: &FileEntry) -> Self {
        if entry.is_cracotte() {
            Self::Cracotte
        } else {
            Self::for_kind(entry.kind)
        }
    }

    pub fn for_kind(kind: FileKind) -> Self {
        match kind {
            FileKind::Folder => Self::Folder,
            FileKind::Text => Self::Text,
            FileKind::Image => Self::Image,
            FileKind::Audio => Self::Audio,
            FileKind::Video => Self::Video,
            FileKind::Archive => Self::Archive,
            FileKind::Executable => Self::Executable,
            FileKind::BrokenLink => Self::Broken,
            FileKind::Special | FileKind::Other => Self::File,
        }
    }
}

/// Convertit un SVG en image carrée de `side` pixels.
fn rasterize(icon: Icon, side: u32) -> Option<tiny_skia::Pixmap> {
    let tree = usvg::Tree::from_data(icon.svg(), &usvg::Options::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(side, side)?;
    let size = tree.size();
    let transform =
        tiny_skia::Transform::from_scale(side as f32 / size.width(), side as f32 / size.height());
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Some(pixmap)
}

/// Icône des fenêtres et de la barre des tâches.
pub fn window_icon() -> IconData {
    const SIDE: u32 = 128;
    let Some(pixmap) = rasterize(Icon::App, SIDE) else {
        return IconData::default();
    };
    // Le système attend des couleurs non prémultipliées.
    let rgba = pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    IconData {
        rgba,
        width: SIDE,
        height: SIDE,
    }
}

/// Icône et côté en pixels.
type Key = (Icon, u32);

/// Fil qui dessine les icônes lentes.
struct Painting {
    requests: Sender<Key>,
    done: Receiver<(Key, Option<TextureHandle>)>,
    /// La dernière demandée, tant qu'elle n'est pas arrivée.
    pending: Option<Key>,
}

/// Cache des textures d'icônes, remplies à la demande.
#[derive(Default)]
pub struct Icons {
    window: std::cell::OnceCell<Arc<IconData>>,
    textures: RefCell<HashMap<Key, TextureHandle>>,
    painting: RefCell<Option<Painting>>,
}

impl Icons {
    /// `window_icon`, calculée une seule fois.
    pub fn window_icon(&self) -> Arc<IconData> {
        self.window.get_or_init(|| Arc::new(window_icon())).clone()
    }

    /// Dessine l'icône dans le carré `rect`. `tint` multiplie ses couleurs.
    pub fn paint(&self, painter: &Painter, rect: Rect, icon: Icon, tint: Color32) {
        let scale = painter.pixels_per_point();
        let side = (rect.width().min(rect.height()) * scale).round() as u32;
        if side == 0 {
            return;
        }
        let Some(texture) = self.texture(painter.ctx(), icon, side.min(MAX_PIXELS)) else {
            return;
        };
        // Aligné sur la grille de l'écran : un pixel d'image par pixel affiché.
        let target = Rect::from_center_size(rect.center(), rect.size()).round_to_pixels(scale);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(texture, target, uv, tint);
    }

    /// Icône à placer dans un widget d'egui (bouton, menu), en carré de
    /// `points` de côté.
    pub fn image(&self, ctx: &Context, icon: Icon, points: f32) -> Option<Image<'static>> {
        let side = (points * ctx.pixels_per_point()).round() as u32;
        let texture = self.texture(ctx, icon, side.clamp(1, MAX_PIXELS))?;
        Some(Image::from_texture(SizedTexture::new(
            texture,
            vec2(points, points),
        )))
    }

    fn texture(&self, ctx: &Context, icon: Icon, side: u32) -> Option<eframe::egui::TextureId> {
        if let Some(texture) = self.textures.borrow().get(&(icon, side)) {
            return Some(texture.id());
        }
        let texture = if icon.is_slow() {
            self.painted((icon, side), ctx)?
        } else {
            load(ctx, (icon, side))?
        };
        let id = texture.id();
        self.textures.borrow_mut().insert((icon, side), texture);
        Some(id)
    }

    /// Icône lente : demandée au fil, rendue une fois prête (il redemande
    /// alors un affichage).
    fn painted(&self, key: Key, ctx: &Context) -> Option<TextureHandle> {
        let mut painting = self.painting.borrow_mut();
        let painting = painting.get_or_insert_with(|| {
            let (requests, done) = worker::latest(ctx, || None, {
                let ctx = ctx.clone();
                move |&key: &Key| load(&ctx, key)
            });
            Painting {
                requests,
                done,
                pending: None,
            }
        });
        let mut ready = None;
        for (done, texture) in painting.done.try_iter() {
            if done == key {
                ready = texture;
            } else if let Some(texture) = texture {
                self.textures.borrow_mut().insert(done, texture);
            }
        }
        if ready.is_none() && painting.pending != Some(key) {
            painting.pending = Some(key);
            let _ = painting.requests.send(key);
        }
        ready
    }
}

/// Dessine l'icône et l'envoie à la carte graphique.
fn load(ctx: &Context, (icon, side): Key) -> Option<TextureHandle> {
    let pixmap = rasterize(icon, side)?;
    let image = ColorImage::from_rgba_premultiplied([side as usize, side as usize], pixmap.data());
    Some(ctx.load_texture(
        format!("icon-{icon:?}-{side}"),
        image,
        TextureOptions::LINEAR,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_renders() {
        for &icon in Icon::ALL {
            for side in [12, 16, 256] {
                let pixmap = rasterize(icon, side).unwrap_or_else(|| panic!("{icon:?}"));
                assert!(
                    pixmap.pixels().iter().any(|p| p.alpha() > 0),
                    "{icon:?} est vide en {side} px"
                );
            }
        }
    }

    #[test]
    fn slow_icons_do_not_block() {
        let (icons, ctx) = (Icons::default(), Context::default());
        let sky = || icons.texture(&ctx, Icon::InfoBackdropNight, 32);
        assert!(sky().is_none(), "dessinée par le fil de l'interface");
        assert!(icons.texture(&ctx, Icon::Folder, 32).is_some());
        let ready = (0..500).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(10));
            sky().is_some()
        });
        assert!(ready);
    }

    /// Planche de contrôle : `PLANCHE=/tmp/p.png cargo test planche -- --ignored`.
    #[test]
    #[ignore]
    fn planche() {
        let path = std::env::var("PLANCHE").expect("variable PLANCHE");
        let sizes = [16u32, 24, 32, 96];
        let width = 5 * 200;
        let rows = Icon::ALL.len().div_ceil(5) as u32;
        let mut sheet = tiny_skia::Pixmap::new(width, rows * 104).unwrap();
        sheet.fill(tiny_skia::Color::from_rgba8(255, 255, 255, 255));
        for (i, &icon) in Icon::ALL.iter().enumerate() {
            let mut x = (i % 5) as i32 * 200 + 4;
            let y = (i / 5) as i32 * 104 + 4;
            for side in sizes {
                sheet.draw_pixmap(
                    x,
                    y,
                    rasterize(icon, side).unwrap().as_ref(),
                    &tiny_skia::PixmapPaint::default(),
                    tiny_skia::Transform::identity(),
                    None,
                );
                x += side as i32 + 6;
            }
        }
        sheet.save_png(path).unwrap();
    }
}
