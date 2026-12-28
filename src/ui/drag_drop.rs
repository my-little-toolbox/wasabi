//! Glisser-déposer d'éléments vers un dossier, ou vers le terminal (les
//! chemins y sont écrits).
//!
//! Les zones qui acceptent un dépôt appellent [`offer`] (ou
//! [`offer_terminal`]) pendant leur dessin ; [`finish`] conclut en fin
//! d'image.

use std::path::{Path, PathBuf};

use eframe::egui::{
    Align2, Context, CursorIcon, Id, Key, LayerId, Order, Rect, StrokeKind, Ui, vec2,
};

use super::UiState;
use crate::fs::entry::display_name;
use crate::fs::trash_bin;
use crate::model::action::Action;
use crate::model::terminal::TerminalCommand;
use crate::theme::Skin;

/// Éléments en cours de déplacement à la souris.
pub struct Drag {
    pub sources: Vec<PathBuf>,
    pub origin: Origin,
}

/// D'où vient un glisser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Internal,
    /// Fichiers d'une autre application : egui ne voit alors ni le bouton ni
    /// la fin du geste ; l'application dit quand ils sont déposés.
    External {
        dropped: bool,
    },
    /// Enregistrement direct d'une autre application (un archiveur) : rien
    /// n'existe encore, elle écrira elle-même dans le dossier choisi.
    DirectSave {
        dropped: bool,
    },
}

impl Drag {
    pub fn internal(sources: Vec<PathBuf>) -> Self {
        Self {
            sources,
            origin: Origin::Internal,
        }
    }

    /// Venu d'une autre application.
    pub fn is_external(&self) -> bool {
        self.origin != Origin::Internal
    }

    fn accepts(&self, destination: &Path) -> bool {
        match self.origin {
            Origin::DirectSave { .. } => !trash_bin::contains(destination),
            _ => can_drop(&self.sources, destination),
        }
    }
}

/// Contrôle rapide pour l'affichage ; le disque est revérifié au déplacement.
fn can_drop(sources: &[PathBuf], destination: &Path) -> bool {
    !sources.iter().any(|s| destination.starts_with(s))
        && sources.iter().any(|s| s.parent() != Some(destination))
}

/// À appeler pour chaque dossier affiché. Retourne `true` s'il faut le mettre
/// en surbrillance comme cible.
pub fn offer(ui: &Ui, state: &mut UiState, rect: Rect, destination: &Path) -> bool {
    let accepted = state.drag.as_ref().is_some_and(|d| d.accepts(destination))
        && ui.rect_contains_pointer(rect);
    if accepted {
        state.drop_target = Some(destination.to_path_buf());
    }
    accepted
}

/// À appeler pour le terminal. Retourne `true` s'il est survolé pendant un
/// glisser : un dépôt y écrira les chemins.
pub fn offer_terminal(ui: &Ui, state: &mut UiState, rect: Rect) -> bool {
    let accepted = state.drag.as_ref().is_some_and(|d| !d.sources.is_empty())
        && ui.rect_contains_pointer(rect);
    state.terminal_drop |= accepted;
    accepted
}

/// Fait défiler la zone courante quand le pointeur approche du haut ou du bas.
pub fn autoscroll(ui: &Ui) {
    const MARGIN: f32 = 24.0;
    const SPEED: f32 = 600.0; // points par seconde
    let area = ui.clip_rect();
    let Some(pointer) = ui.input(|i| i.pointer.latest_pos()) else {
        return;
    };
    if !area.x_range().contains(pointer.x) {
        return;
    }
    let direction = if pointer.y < area.top() + MARGIN {
        1.0
    } else if pointer.y > area.bottom() - MARGIN {
        -1.0
    } else {
        return;
    };
    let step = ui.input(|i| i.stable_dt).min(0.05) * SPEED;
    ui.scroll_with_delta(vec2(0.0, direction * step));
    ui.ctx().request_repaint();
}

/// Fin d'image : dépôt, annulation (Échap) ou dessin de l'étiquette flottante.
pub fn finish(ctx: &Context, state: &mut UiState, actions: &mut Vec<Action>) {
    let Some(drag) = &state.drag else {
        return;
    };
    let (released, down, cancelled, pointer) = ctx.input(|i| {
        (
            i.pointer.primary_released(),
            i.pointer.primary_down(),
            i.key_pressed(Key::Escape),
            i.pointer.latest_pos(),
        )
    });
    // Fin du geste, et faut-il déposer ? Venu d'ailleurs, Échap est traité
    // par l'application d'origine, et l'application met fin au survol.
    let (ended, deliver) = match drag.origin {
        Origin::Internal => (cancelled || released || !down, released && !cancelled),
        Origin::External { dropped } | Origin::DirectSave { dropped } => (dropped, dropped),
    };

    if ended {
        if deliver && matches!(drag.origin, Origin::DirectSave { .. }) {
            // Toujours une réponse : `None` refuse, la source n'attend pas.
            actions.push(Action::DirectSave(state.drop_target.take()));
        } else if deliver {
            let sources = drag.sources.clone();
            if state.terminal_drop {
                actions.push(Action::Terminal(TerminalCommand::InsertPaths(sources)));
            } else if let Some(destination) = state.drop_target.take() {
                actions.push(Action::Move {
                    sources,
                    destination,
                });
            }
        }
        state.drag = None;
        state.spring = None;
        return;
    }

    let what = match drag.sources.as_slice() {
        [] => "Déposer dans un dossier".to_owned(),
        [single] => display_name(single),
        many => format!("{} éléments", many.len()),
    };
    let (text, cursor) = match &state.drop_target {
        Some(target) if matches!(drag.origin, Origin::DirectSave { .. }) => {
            let name = display_name(target);
            (format!("Enregistrer dans {name}"), CursorIcon::Copy)
        }
        _ if state.terminal_drop => {
            let paths = if drag.sources.len() > 1 {
                "les chemins"
            } else {
                "le chemin"
            };
            (
                format!("Écrire {paths} de {what} dans le terminal"),
                CursorIcon::Copy,
            )
        }
        Some(target) => {
            let name = display_name(target);
            (format!("Déplacer {what} vers {name}"), CursorIcon::Grabbing)
        }
        None => (what, CursorIcon::NoDrop),
    };
    ctx.set_cursor_icon(cursor);
    ctx.request_repaint();

    if let Some(pointer) = pointer {
        let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("drag_label")));
        let skin = Skin::of(ctx);
        let style = ctx.global_style();
        let galley = painter.layout_no_wrap(text, skin.font, skin.field_text);
        let rect = Align2::LEFT_TOP.anchor_size(pointer + vec2(14.0, 14.0), galley.size());
        painter.rect(
            rect.expand(3.0),
            style.visuals.menu_corner_radius,
            skin.field,
            style.visuals.window_stroke,
            StrokeKind::Outside,
        );
        painter.galley(rect.min, galley, skin.field_text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_pointless_or_recursive_drops() {
        let sources = vec![PathBuf::from("/a/dir"), PathBuf::from("/a/file")];
        assert!(can_drop(&sources, Path::new("/b")));
        assert!(can_drop(&sources, Path::new("/")));
        assert!(!can_drop(&sources, Path::new("/a")));
        assert!(!can_drop(&sources, Path::new("/a/dir")));
        assert!(!can_drop(&sources, Path::new("/a/dir/sub")));
        assert!(can_drop(&sources, Path::new("/a/dir2")));
    }

    #[test]
    fn direct_save_goes_anywhere_but_the_trash() {
        let drag = Drag {
            sources: Vec::new(),
            origin: Origin::DirectSave { dropped: false },
        };
        assert!(drag.accepts(Path::new("/tmp")));
        if let Some(trash) = trash_bin::files_dir() {
            assert!(!drag.accepts(&trash));
            assert!(!drag.accepts(&trash.join("dossier")));
        }
    }
}
