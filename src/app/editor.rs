//! Éditeur de texte de l'utilisateur : dans le terminal intégré en plein
//! écran (éditeur en ligne de commande), ou programme à part.

use std::path::PathBuf;

use eframe::egui;

use super::ExplorerApp;
use crate::fs::{opener, trash_bin};
use crate::terminal::sync::Job;

impl ExplorerApp {
    /// Lance l'éditeur depuis `folder`, sur `files` (aucun : l'éditeur seul).
    pub(super) fn open_in_editor(
        &mut self,
        folder: PathBuf,
        files: Vec<PathBuf>,
        ctx: &egui::Context,
    ) {
        // Rien ne se modifie dans la corbeille.
        if trash_bin::contains(&folder) || files.iter().any(|f| trash_bin::contains(f)) {
            self.ui_state
                .report("L'éditeur ne s'ouvre pas dans la corbeille.");
            return;
        }
        let editor = self.settings.editor.clone();
        if editor.in_terminal {
            self.run_job(
                Job::Editor {
                    folder,
                    command: editor.command,
                    files,
                },
                ctx,
            );
            self.set_terminal_maximized(true, ctx);
        } else if let Err(err) = opener::open_in_editor(&editor.command, &folder, &files) {
            self.ui_state.report(format!(
                "Impossible de lancer l'éditeur « {} » : {err}",
                editor.command
            ));
        }
    }
}
