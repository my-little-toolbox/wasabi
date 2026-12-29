//! Jeu de couleurs à l'écran et enregistrement des préférences (générales et par
//! dossier).

use eframe::egui;

use super::ExplorerApp;
use crate::fs::preferences;
use crate::model::palette::XFCE_PLUS;
use crate::theme;

impl ExplorerApp {
    /// Applique le jeu de couleurs choisi, s'il n'est pas déjà à l'écran.
    /// « xfce-plus » prend les couleurs du bureau, dès qu'elles sont connues.
    pub(super) fn sync_appearance(&mut self, ctx: &egui::Context) {
        let chosen = self.settings.palette;
        let desktop = self.desktop_colors.palette();
        let wanted = *desktop.filter(|_| *chosen == XFCE_PLUS).unwrap_or(chosen);
        if self.applied_palette != Some(wanted) {
            theme::apply(ctx, &wanted);
            self.applied_palette = Some(wanted);
            ctx.request_repaint();
        }
    }

    /// L'affichage du dossier courant a changé : voir
    /// [`FolderViewStore::remember`](super::view_saving::FolderViewStore::remember).
    pub(super) fn remember_view(&mut self) {
        self.folder_views
            .remember(&self.directory.path, self.settings.view);
    }

    /// Résultats des écritures de `.wasabicfg`.
    pub(super) fn collect_saved_views(&mut self) {
        let collected = self.folder_views.collect();
        if collected.wrote_file {
            self.wrote_folder_file();
        }
        for error in collected.errors {
            self.ui_state.report(error);
        }
    }

    /// Enregistre les préférences dès qu'elles changent : elles survivent même
    /// à un arrêt brutal.
    pub(super) fn save_preferences(&mut self) {
        self.save_folder_views();
        // L'affichage du dossier courant n'en fait pas partie.
        let persistent = self.settings.persistent();
        if persistent == self.saved_settings {
            return;
        }
        // Un échec n'est signalé qu'une fois par modification.
        self.saved_settings = persistent;
        if let Some(path) = &self.preferences_file
            && let Err(error) = preferences::save(path, &self.settings)
        {
            self.ui_state.report(format!(
                "Impossible d'enregistrer les préférences dans {} : {error}",
                path.display()
            ));
        }
    }

    fn save_folder_views(&mut self) {
        if let Err(error) = self.folder_views.save_read_only() {
            self.ui_state.report(error);
        }
    }
}
