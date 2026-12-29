//! Icônes vectorielles de l'application (`assets/icons/*.svg`).
//!
//! Les SVG sont intégrés à l'exécutable puis convertis en image à la taille
//! exacte d'affichage, en pixels de l'écran : ils restent nets à toutes les
//! tailles. Chaque couple (icône, taille) n'est calculé qu'une fois. Les ciels
//! de la zone d'informations, aux flous longs à calculer, le sont par un fil.
//!
//! Au choix de l'utilisateur, celles qui ont un nom dans la norme freedesktop
//! viennent plutôt du thème d'icônes du bureau (`desktop_icons.rs`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};

use eframe::egui::{
    Color32, ColorImage, Context, IconData, Image, Painter, Rect, TextureHandle, TextureId,
    TextureOptions, emath::GuiRounding, load::SizedTexture, pos2, vec2,
};
use resvg::{tiny_skia, usvg};

use super::desktop_icons::{DesktopIcons, Subject};
use crate::fs::entry::{FileEntry, FileKind};
use crate::model::settings::IconSource;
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
    /// Icônes de la barre d'outils prises au bureau toutes ensemble, ou pas du
    /// tout.
    pub(super) const TOOLBAR: [Self; 8] = [
        Self::Back,
        Self::Forward,
        Self::Up,
        Self::Refresh,
        Self::Terminal,
        Self::Editor,
        Self::Play,
        Self::Stop,
    ];

    /// Noms dans la norme freedesktop « Icon Naming », du plus précis au plus
    /// général. Vide : l'icône est toujours celle de Wasabi.
    pub(super) fn desktop_names(self) -> &'static [&'static str] {
        match self {
            Self::Folder => &["folder", "inode-directory"],
            Self::FolderOpen => &["folder-open", "folder"],
            Self::Computer => &["computer"],
            Self::Home => &["user-home"],
            Self::Trash => &["user-trash"],
            Self::BookmarkFolder => &["user-bookmarks"],
            Self::File => &["unknown", "application-x-generic", "text-x-generic"],
            Self::Text => &["text-x-generic"],
            Self::Image => &["image-x-generic"],
            Self::Audio => &["audio-x-generic"],
            Self::Video => &["video-x-generic"],
            Self::Archive => &["package-x-generic"],
            Self::Executable => &["application-x-executable"],
            Self::Back => &["go-previous"],
            Self::Forward => &["go-next"],
            Self::Up => &["go-up"],
            Self::Refresh => &["view-refresh"],
            Self::Terminal => &["utilities-terminal"],
            Self::Editor => &["accessories-text-editor"],
            Self::Play => &["media-playback-start"],
            Self::Stop => &["media-playback-stop"],
            _ => &[],
        }
    }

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
    /// Icônes du bureau, si l'utilisateur les a choisies.
    desktop: RefCell<Option<DesktopIcons>>,
}

impl Icons {
    /// `window_icon`, calculée une seule fois.
    pub fn window_icon(&self) -> Arc<IconData> {
        self.window.get_or_init(|| Arc::new(window_icon())).clone()
    }

    /// Prend les icônes à `source`, et reçoit celles que le bureau a données
    /// depuis l'image précédente. À appeler à chaque image.
    pub fn poll(&self, ctx: &Context, source: IconSource) {
        let mut desktop = self.desktop.borrow_mut();
        match source {
            IconSource::Desktop => desktop
                .get_or_insert_with(|| DesktopIcons::start(ctx))
                .poll(),
            IconSource::Wasabi => *desktop = None,
        }
    }

    /// Dessine l'icône dans le carré `rect`. `tint` multiplie ses couleurs.
    pub fn paint(&self, painter: &Painter, rect: Rect, icon: Icon, tint: Color32) {
        self.paint_subject(painter, rect, icon, Subject::Icon, tint);
    }

    /// Icône d'un élément : celle de son type dans le thème du bureau, sinon
    /// celle de sa famille.
    pub fn paint_entry(&self, painter: &Painter, rect: Rect, entry: &FileEntry, tint: Color32) {
        let family = Icon::for_entry(entry);
        let subject = |family| match entry.kind {
            FileKind::Folder | FileKind::Special | FileKind::BrokenLink => Subject::Icon(family),
            _ if family == Icon::Cracotte => Subject::Icon(family),
            _ => Subject::File {
                name: entry.name.clone(),
                family,
            },
        };
        self.paint_subject(painter, rect, family, subject, tint);
    }

    /// `icon` est l'icône de Wasabi, à défaut de celle du bureau pour
    /// `subject`.
    fn paint_subject(
        &self,
        painter: &Painter,
        rect: Rect,
        icon: Icon,
        subject: impl FnOnce(Icon) -> Subject,
        tint: Color32,
    ) {
        let scale = painter.pixels_per_point();
        let side = (rect.width().min(rect.height()) * scale).round() as u32;
        if side == 0 {
            return;
        }
        let side = side.min(MAX_PIXELS);
        let texture = self
            .desktop_texture(icon, subject, side)
            .or_else(|| self.texture(painter.ctx(), icon, side));
        let Some(texture) = texture else {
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
        let side = side.clamp(1, MAX_PIXELS);
        let texture = self
            .desktop_texture(icon, Subject::Icon, side)
            .or_else(|| self.texture(ctx, icon, side))?;
        Some(Image::from_texture(SizedTexture::new(
            texture,
            vec2(points, points),
        )))
    }

    fn desktop_texture(
        &self,
        icon: Icon,
        subject: impl FnOnce(Icon) -> Subject,
        side: u32,
    ) -> Option<TextureId> {
        let mut desktop = self.desktop.borrow_mut();
        let desktop = desktop.as_mut()?;
        if icon.desktop_names().is_empty() {
            return None;
        }
        desktop.texture(subject(icon), side)
    }

    fn texture(&self, ctx: &Context, icon: Icon, side: u32) -> Option<TextureId> {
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
