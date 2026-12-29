//! Affichage modal (boîtes de dialogue) : une fenêtre du système à part, de
//! taille fixe (celle de son contenu, mesurée à chaque image), sans bouton
//! pour la réduire ni l'agrandir, centrée sur la fenêtre principale, qui
//! reste bloquée ; un clic sur celle-ci ramène la boîte au premier plan.
//!
//! Le contenu n'est dessiné qu'une fois par image : pas de `Grid`, ni rien
//! qui appelle `request_discard`, dans une boîte.
//!
//! Ne passent pas par ici les fenêtres qui ne sont pas des boîtes de
//! dialogue : « Préférences », « Propriétés », tâches, aide, bulle « Nouveau
//! favori », mode « aperçu ».

use eframe::egui::{
    CentralPanel, Color32, Context, Frame, Id, Key, Modal, Pos2, Ui, Vec2, ViewportBuilder,
    ViewportCommand, ViewportId, X11WindowType, vec2,
};

use crate::theme::{Skin, metrics};

/// Hauteur supposée avant la première mesure du contenu.
const FIRST_HEIGHT: f32 = 120.0;

/// Une boîte de Wasabi : son nom, unique.
#[derive(Debug, Clone, Copy)]
pub struct Kind(&'static str);

pub const ABOUT: Kind = Kind("about");
pub const ERROR: Kind = Kind("error");
pub const DELETE: Kind = Kind("delete");
pub const PASTE: Kind = Kind("paste");
pub const EMPTY_TRASH: Kind = Kind("empty-trash");
pub const DELETE_BRANCH: Kind = Kind("delete-branch");
pub const CLOSE_TERMINAL: Kind = Kind("close-terminal");
pub const GITIGNORE: Kind = Kind("gitignore");
pub const LAUNCHER: Kind = Kind("launcher");
pub const NEW_FOLDER: Kind = Kind("new-folder");
pub const RENAME: Kind = Kind("rename");

/// Ce qu'a donné une image de la boîte.
pub struct Shown<R> {
    pub inner: R,
    /// Échap, ou fermeture par le gestionnaire de fenêtres.
    pub close: bool,
    /// Entrée pressée dans la boîte.
    pub enter: bool,
}

/// Place de la boîte, retenue d'une image à l'autre.
#[derive(Clone, Copy)]
struct Placement {
    /// Centre de la fenêtre principale à l'ouverture.
    center: Option<Pos2>,
    /// Taille du contenu mesurée à l'image précédente, marges comprises.
    size: Vec2,
    /// Image (de la fenêtre principale) où la boîte a été affichée.
    frame: u64,
}

/// Boîte modale titrée par `title`, dont le contenu a `width` points de large.
pub fn show<R>(
    ctx: &Context,
    kind: Kind,
    title: &str,
    width: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> Shown<R> {
    let viewport = ViewportId::from_hash_of(("modal", kind.0));
    let memory = Id::unique(("modal-placement", kind.0));
    let frame_nr = ctx.cumulative_frame_nr_for(ViewportId::ROOT);
    let margin = metrics::DIALOG_MARGIN;
    // Une boîte fermée puis rouverte repart de zéro.
    let previous = ctx
        .data(|d| d.get_temp::<Placement>(memory))
        .filter(|p| frame_nr <= p.frame + 1);
    let opening = previous.is_none();
    let placement = previous.unwrap_or_else(|| Placement {
        center: ctx.input(|i| i.viewport().outer_rect).map(|r| r.center()),
        size: vec2(width, FIRST_HEIGHT) + margin.sum(),
        frame: frame_nr,
    });

    let mut builder = ViewportBuilder::default()
        .with_title(format!("{title} - Wasabi"))
        .with_inner_size(placement.size)
        .with_resizable(false)
        .with_minimize_button(false)
        .with_maximize_button(false)
        .with_window_type(X11WindowType::Dialog);
    if let Some(center) = placement.center {
        builder = builder.with_position(center - placement.size / 2.0);
    }

    let panel = Frame::new().fill(Skin::of(ctx).panel).inner_margin(margin);
    // egui veut une `FnMut`, mais n'appelle le contenu qu'une fois par image.
    let mut add = Some(add);
    let (shown, size) = ctx.show_viewport_immediate(viewport, builder, |ui, _| {
        if opening {
            ui.ctx().send_viewport_cmd(ViewportCommand::Focus);
        }
        // Ctrl+C et Ctrl+V dans les champs de saisie de la boîte.
        super::clipboard_keys::apply(ui.ctx());
        let (inner, size) = CentralPanel::default()
            .frame(panel)
            .show(ui, |ui| {
                // Mesuré dans un groupe : le panneau, lui, prend toute la
                // fenêtre.
                let shown = ui.vertical(|ui| {
                    ui.set_width(width);
                    let add = add.take().expect("contenu affiché une fois par image");
                    add(ui)
                });
                (shown.inner, shown.response.rect.size())
            })
            .inner;
        let shown = ui.input(|i| Shown {
            inner,
            close: i.key_pressed(Key::Escape) || i.viewport().close_requested(),
            enter: i.key_pressed(Key::Enter),
        });
        (shown, size)
    });

    let size = (size + margin.sum()).ceil();
    // La fenêtre prend sa taille à l'image suivante : la demander, même si
    // l'appli ne redessine que sur un événement.
    if size != placement.size {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| {
        d.insert_temp(
            memory,
            Placement {
                size,
                frame: frame_nr,
                ..placement
            },
        );
    });
    block_main_window(ctx, kind, viewport);
    shown
}

/// Rend la fenêtre principale inerte ; un clic dessus ramène la boîte au
/// premier plan.
fn block_main_window(ctx: &Context, kind: Kind, viewport: ViewportId) {
    let blocker = Modal::new(Id::unique(("modal-blocker", kind.0)))
        .backdrop_color(Color32::TRANSPARENT)
        .frame(Frame::NONE)
        .show(ctx, |_| {});
    if blocker.backdrop_response.clicked() {
        ctx.send_viewport_cmd_to(viewport, ViewportCommand::Focus);
    }
}
