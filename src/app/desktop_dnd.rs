//! Glisser-déposer avec les autres applications (voir `desktop/dnd`).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, CursorIcon, Event, Key, RawInput, pos2};

use super::ExplorerApp;
use crate::desktop::dnd::{Arrival, Outcome};
use crate::ui::drag_drop::{Drag, Origin};

/// Intervalle de lecture du pointeur quand egui ne le voit pas bouger.
const POLL: Duration = Duration::from_millis(30);

/// Relectures du dossier après un enregistrement direct par une autre
/// application.
const AFTER_SAVE: [Duration; 5] = [
    Duration::from_millis(300),
    Duration::from_secs(1),
    Duration::from_secs(3),
    Duration::from_secs(8),
    Duration::from_secs(20),
];

/// Relectures du dossier après un dépôt chez une autre application.
const AFTER_DROP: [Duration; 3] = [
    Duration::ZERO,
    Duration::from_millis(500),
    Duration::from_secs(2),
];

impl ExplorerApp {
    /// Ce qu'une autre application fait glisser au-dessus de Wasabi : par
    /// notre proxy XDND, ou par winit s'il n'a pas pu être installé.
    fn arrival(&self, ctx: &egui::Context) -> Option<Arrival> {
        if let Some(dnd) = &self.dnd {
            return dnd.arrival();
        }
        ctx.input(|i| {
            let dropped: Vec<PathBuf> = i
                .raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect();
            let hovered = i.raw.hovered_files.iter().filter_map(|f| f.path.clone());
            let paths: Vec<PathBuf> = hovered.chain(dropped.iter().cloned()).collect();
            let dropped = !dropped.is_empty();
            (!paths.is_empty()).then_some(Arrival::Files { paths, dropped })
        })
    }

    /// Pendant un glisser venu d'ailleurs, le serveur X ne transmet pas les
    /// mouvements du pointeur : on les donne à egui, qui peut alors désigner
    /// le dossier survolé comme pour un glisser interne.
    pub(super) fn inject_external_pointer(&mut self, ctx: &egui::Context, raw: &mut RawInput) {
        let arriving = match &self.dnd {
            Some(dnd) => dnd.arrival().is_some(),
            None => !raw.hovered_files.is_empty() || !raw.dropped_files.is_empty(),
        };
        if !arriving {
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

    /// Avant l'interface : ce qui survole la fenêtre depuis une autre
    /// application devient un glisser comme les autres, et finit avec lui.
    pub(super) fn follow_external_drag(&mut self, ctx: &egui::Context) {
        let external = self.ui_state.drag.as_ref().is_some_and(Drag::is_external);
        let Some(arrival) = self.arrival(ctx) else {
            // Sortie de la fenêtre, ou déposé et déjà traité.
            if external {
                self.ui_state.drag = None;
            }
            return;
        };
        if self.ui_state.drag.is_some() && !external {
            return;
        }
        let (sources, origin) = match arrival {
            Arrival::Files { paths, dropped } => {
                // Les chemins déposés font foi (le survol peut en annoncer
                // moins).
                let paths = match &self.dnd {
                    Some(dnd) if dropped => dnd.take_dropped_files(),
                    _ => paths,
                };
                if paths.is_empty() {
                    return;
                }
                (paths, Origin::External { dropped })
            }
            Arrival::DirectSave { dropped } => (Vec::new(), Origin::DirectSave { dropped }),
        };
        self.ui_state.drag = Some(Drag { sources, origin });
        ctx.request_repaint_after(POLL);
    }

    /// Après l'interface : la source d'un enregistrement direct apprend si le
    /// pointeur désigne un dossier.
    pub(super) fn answer_external_drag(&mut self) {
        let Some(dnd) = &self.dnd else {
            return;
        };
        if let Some(Drag {
            origin: Origin::DirectSave { dropped: false },
            ..
        }) = &self.ui_state.drag
        {
            dnd.set_accepting(self.ui_state.drop_target.is_some());
        }
    }

    /// Enregistrement direct déposé : la source écrit dans `folder`.
    pub(super) fn direct_save(&mut self, folder: Option<PathBuf>) {
        if let Some(dnd) = &self.dnd {
            dnd.direct_save(folder);
        }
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
        if dnd.take_saved().is_some() {
            // Un archiveur n'extrait qu'après la fin du geste, et parfois
            // longtemps : on relit à plusieurs reprises.
            let now = Instant::now();
            self.refresh_at = AFTER_SAVE.iter().map(|delay| now + *delay).collect();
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
            .filter(|d| !d.is_external())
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
