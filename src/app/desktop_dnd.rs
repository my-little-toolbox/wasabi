//! Glisser-déposer avec les autres applications (voir `desktop/dnd`).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, CursorIcon, Event, Key, RawInput, pos2};

use super::ExplorerApp;
use crate::desktop::dnd::Outcome;
use crate::ui::drag_drop::Drag;

/// Intervalle de lecture du pointeur quand egui ne le voit pas bouger.
const POLL: Duration = Duration::from_millis(30);

/// Relectures du dossier après un dépôt chez une autre application.
const AFTER_DROP: [Duration; 3] = [
    Duration::ZERO,
    Duration::from_millis(500),
    Duration::from_secs(2),
];

impl ExplorerApp {
    /// Pendant un glisser venu d'ailleurs, le serveur X ne transmet pas les
    /// mouvements du pointeur : on les donne à egui, qui peut alors désigner
    /// le dossier survolé comme pour un glisser interne.
    pub(super) fn inject_external_pointer(&mut self, ctx: &egui::Context, raw: &mut RawInput) {
        if raw.hovered_files.is_empty() && raw.dropped_files.is_empty() {
            // Fin du survol : sans cela, egui croirait le pointeur resté là
            // (infobulle, surbrillance) jusqu'au prochain vrai mouvement.
            if std::mem::take(&mut self.pointer_injected) {
                raw.events.push(Event::PointerGone);
            }
            return;
        }
        let Some(pointer) = self.dnd.as_ref().and_then(|d| d.pointer()) else {
            return;
        };
        let scale = ctx.pixels_per_point();
        let position = pos2(pointer.x as f32 / scale, pointer.y as f32 / scale);
        raw.events.push(Event::PointerMoved(position));
        self.pointer_injected = true;
    }

    /// Des fichiers d'une autre application survolent la fenêtre : ils
    /// deviennent un glisser comme les autres.
    pub(super) fn begin_external_drag(&mut self, ctx: &egui::Context) {
        let hovered: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .hovered_files
                .iter()
                .filter_map(|f| f.path.clone())
                .chain(i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()))
                .collect()
        });
        if hovered.is_empty() {
            return;
        }
        if self.ui_state.drag.is_none() {
            self.ui_state.drag = Some(Drag {
                sources: hovered,
                external: true,
            });
        }
        ctx.request_repaint_after(POLL);
    }

    /// Un glisser interne qui sort de la fenêtre continue vers les autres
    /// applications. Le bouton est lu sur le serveur X : hors de la fenêtre,
    /// egui peut manquer le relâchement.
    pub(super) fn follow_drag_out(&mut self, ctx: &egui::Context) {
        let Some(dnd) = self.dnd.as_mut() else {
            return;
        };
        if let Some(Outcome::Finished { .. }) = dnd.take_outcome() {
            // L'autre application a peut-être déplacé les fichiers, et le fait
            // souvent après avoir dit « terminé » (Wasabi aussi, en tâche de
            // fond) : on relit tout de suite, puis un peu plus tard.
            let now = Instant::now();
            self.refresh_at = AFTER_DROP.iter().map(|delay| now + *delay).collect();
        }
        if let Some(&due) = self.refresh_at.first() {
            if Instant::now() >= due {
                self.refresh_at.remove(0);
                self.refresh(ctx);
            } else {
                ctx.request_repaint_after(due - Instant::now());
            }
        }
        let Some(dnd) = self.dnd.as_mut() else {
            return;
        };
        let internal = self
            .ui_state
            .drag
            .as_ref()
            .filter(|d| !d.external)
            .map(|d| d.sources.clone());
        if !dnd.is_dragging_out() && internal.is_none() {
            return;
        }
        let Some(pointer) = dnd.pointer() else {
            return;
        };

        if dnd.is_dragging_out() {
            if dnd.escape_pressed() || ctx.input(|i| i.key_pressed(Key::Escape)) {
                dnd.cancel();
                self.ui_state.drag = None;
                return;
            }
            if !pointer.button1 {
                dnd.release();
                self.ui_state.drag = None;
                return;
            }
        } else if pointer.inside || !pointer.button1 {
            return;
        }
        let sources = internal.unwrap_or_default();
        if dnd.drag_out(&sources, &pointer) {
            let cursor = if dnd.accepted() {
                CursorIcon::Grabbing
            } else {
                CursorIcon::NoDrop
            };
            ctx.set_cursor_icon(cursor);
            ctx.request_repaint_after(POLL);
        }
    }
}
