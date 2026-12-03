//! Thème à l'écran et enregistrement des préférences (générales et par
//! dossier).

use eframe::egui;

use super::ExplorerApp;
use crate::fs::preferences;
use crate::model::settings::ThemeChoice;
use crate::theme;
use crate::theme::catalog::{self, Catalog};

impl ExplorerApp {
    /// Applique le thème voulu s'il diffère de celui à l'écran (choix de
    /// l'utilisateur, ou changement du thème du bureau en mode automatique).
    pub(super) fn sync_appearance(&mut self, ctx: &egui::Context) {
        let automatic = if self.color_scheme.is_dark() {
            catalog::DARK
        } else {
            catalog::LIGHT
        };
        // Un thème disparu de la configuration : comme « Automatique ».
        let wanted = match &self.settings.theme {
            ThemeChoice::Named(id) => self.themes.get(id),
            ThemeChoice::Auto => None,
        }
        .or_else(|| self.themes.get(automatic))
        .expect("thème livré");

        if self.applied_theme.as_deref() == Some(wanted.id.as_str()) {
            return;
        }
        theme::apply(ctx, wanted);
        self.icons.set_overrides(wanted.icons.clone());
        if !wanted.problems.is_empty() {
            self.ui_state.report(format!(
                "Certaines lignes du thème « {} » ont été ignorées :\n• {}",
                wanted.label,
                wanted.problems.join("\n• ")
            ));
        }
        self.applied_theme = Some(wanted.id.clone());
        ctx.request_repaint();
    }

    /// Relit les thèmes tartan, et réapplique le thème courant.
    pub(super) fn reload_themes(&mut self) {
        self.themes = Catalog::load();
        self.applied_theme = None;
        if !self.themes.problems.is_empty() {
            self.ui_state.report(self.themes.problems.join("\n"));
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
