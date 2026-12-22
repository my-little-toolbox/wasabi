//! Affichage modal (boîtes de dialogue), par `tartan::modal` : le thème
//! choisit le rendu de chaque boîte (`mode`), cherché dans la boîte
//! (`wasabi-modal-delete`), sa famille (`modal-confirm`), puis `modal` :
//!
//! - `web` (défaut, et thèmes intégrés) : boîte d'egui dans la fenêtre ;
//! - `system` (Chicago 95) : fenêtre du système à part, de taille fixe
//!   (celle de son contenu), sans bouton pour la réduire ni l'agrandir,
//!   centrée sur la fenêtre principale, qui reste bloquée ; un clic sur
//!   celle-ci ramène la boîte au premier plan.
//!
//! Ne passent pas par ici les fenêtres qui ne sont pas des boîtes de
//! dialogue : « Préférences », « Propriétés », tâches, aide (toujours des fenêtres à part),
//! bulle « Nouveau favori », mode « aperçu ».

use eframe::egui::{Context, Ui};
use tartan::ModalMode;
use tartan::modal::Spec;

pub use tartan::modal::Shown;

/// Une boîte de Wasabi : son sélecteur dans le thème et sa famille.
#[derive(Debug, Clone, Copy)]
pub struct Kind {
    /// `wasabi-modal-delete`…
    pub selector: &'static str,
    /// `modal-message`, `modal-confirm` ou `modal-prompt`.
    pub family: &'static str,
}

pub const ABOUT: Kind = Kind {
    selector: "wasabi-modal-about",
    family: "modal-message",
};
pub const ERROR: Kind = Kind {
    selector: "wasabi-modal-error",
    family: "modal-message",
};
pub const DELETE: Kind = Kind {
    selector: "wasabi-modal-delete",
    family: "modal-confirm",
};
pub const PASTE: Kind = Kind {
    selector: "wasabi-modal-paste",
    family: "modal-confirm",
};
pub const EMPTY_TRASH: Kind = Kind {
    selector: "wasabi-modal-empty-trash",
    family: "modal-confirm",
};
pub const DELETE_BRANCH: Kind = Kind {
    selector: "wasabi-modal-delete-branch",
    family: "modal-confirm",
};
pub const CLOSE_TERMINAL: Kind = Kind {
    selector: "wasabi-modal-close-terminal",
    family: "modal-confirm",
};
pub const GITIGNORE: Kind = Kind {
    selector: "wasabi-modal-gitignore",
    family: "modal-confirm",
};
pub const NEW_FOLDER: Kind = Kind {
    selector: "wasabi-modal-new-folder",
    family: "modal-prompt",
};
pub const RENAME: Kind = Kind {
    selector: "wasabi-modal-rename",
    family: "modal-prompt",
};

fn spec<'a>(kind: Kind, title: &'a str, width: f32) -> Spec<'a> {
    Spec {
        selector: kind.selector,
        family: kind.family,
        title,
        width,
        default: ModalMode::Web,
    }
}

/// Rendu de la boîte `kind` dans le thème courant.
pub fn mode(ctx: &Context, kind: Kind) -> ModalMode {
    tartan::modal::mode(ctx, &spec(kind, "", 0.0))
}

/// Boîte modale titrée par `title`, dans la fenêtre ou à part selon le thème.
pub fn show<R>(
    ctx: &Context,
    kind: Kind,
    title: &str,
    width: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> Shown<R> {
    tartan::modal::show(ctx, spec(kind, title, width), |ui| {
        // Fenêtre à part : Ctrl+C et Ctrl+V dans ses champs de saisie.
        super::clipboard_keys::apply(ui.ctx());
        add(ui)
    })
}
