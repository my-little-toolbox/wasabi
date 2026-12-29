//! Wasabi dans le menu des applications (`crate::launcher`) : quand le
//! proposer.

use eframe::egui::Context;

use super::ExplorerApp;
use crate::launcher::{Entry, Event};
use crate::ui::launcher::Prompt;

/// Images après lesquelles la fenêtre principale est à l'écran.
const SHOWN_AFTER: u64 = 3;

impl ExplorerApp {
    pub(super) fn collect_launcher(&mut self, ctx: &Context) {
        // La fenêtre principale n'apparaît qu'après sa première image : une
        // boîte ouverte avant elle se retrouverait derrière.
        if self.launcher.busy() && ctx.cumulative_frame_nr() < SHOWN_AFTER {
            ctx.request_repaint();
            return;
        }
        for event in self.launcher.poll() {
            match event {
                Event::Failed(message) => self.ui_state.report(message),
                // Une autre AppImage déjà dans le menu : on essaie celle-ci.
                Event::Started(Entry::Absent | Entry::Foreign(_))
                    if !self.settings.launcher_declined =>
                {
                    self.ask_register_launcher();
                }
                Event::Started(_) => {}
            }
        }
    }

    pub(super) fn ask_register_launcher(&mut self) {
        if let Some(status) = self.launcher.status() {
            self.ui_state.launcher_prompt = Some(Prompt::new(status));
        }
    }
}
