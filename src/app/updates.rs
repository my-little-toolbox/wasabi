//! Mise à jour de Wasabi (`crate::update`) : ce qu'elle affiche, et la
//! relance sur la nouvelle version.

use eframe::egui;

use super::ExplorerApp;

impl ExplorerApp {
    pub(super) fn collect_updates(&mut self) {
        if self.updates.poll() {
            self.ui_state.show_about = true;
        }
    }

    /// Ferme Wasabi, et le relance sur le dossier affiché. Refusé tant que la
    /// fermeture ferait perdre quelque chose.
    pub(super) fn restart_updated(&mut self, ctx: &egui::Context) {
        if self.tasks.busy() {
            self.ui_state.report(
                "Des actions sont en cours. Attendez leur fin ou annulez-les \
                 avant de relancer Wasabi.",
            );
        } else if let Some(program) = self.busy_terminal() {
            self.ui_state.report(format!(
                "« {program} » tourne encore dans un terminal. Quittez-le avant de \
                 relancer Wasabi."
            ));
        } else {
            self.updates.restart_in(Some(&self.directory.path));
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}
