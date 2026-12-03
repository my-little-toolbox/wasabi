//! Terminal intégré : lancement au premier affichage, commandes de
//! l'interface, et dossier courant partagé avec l'explorateur.

use std::time::Instant;

use alacritty_terminal::grid::Scroll;
use eframe::egui;

use super::ExplorerApp;
use super::loading::Travel;
use crate::model::terminal::{GridSize, TerminalCommand};
use crate::terminal::Session;
use crate::terminal::sync::{DirectorySync, IDLE_DELAY, Job, Step, dropped_paths};

/// Taille de départ, corrigée dès le premier affichage.
const START_SIZE: GridSize = GridSize {
    columns: 80,
    lines: 24,
    cell_width: 8,
    cell_height: 16,
};

/// Le terminal lancé, affiché ou non.
pub(super) struct TerminalState {
    pub session: Session,
    pub sync: DirectorySync,
    pub visible: bool,
    /// Prend toute la zone de droite (masquer le terminal l'annule).
    pub maximized: bool,
}

impl ExplorerApp {
    /// Affiche ou masque le terminal. Masqué, il continue de tourner.
    pub(super) fn toggle_terminal(&mut self, ctx: &egui::Context) {
        if let Some(terminal) = &mut self.terminal {
            terminal.visible = !terminal.visible;
            terminal.maximized = false;
            self.ui_state.focus_terminal = terminal.visible;
            return;
        }
        let start = self.directory.path.clone();
        match Session::start(&start, START_SIZE, ctx) {
            Ok(session) => {
                self.terminal = Some(TerminalState {
                    session,
                    sync: DirectorySync::new(start),
                    visible: true,
                    maximized: false,
                });
                self.ui_state.focus_terminal = true;
            }
            Err(error) => {
                self.ui_state
                    .report(format!("Impossible de lancer le terminal : {error}"));
            }
        }
    }

    /// Le terminal est affiché et prend toute la zone de droite.
    pub(super) fn terminal_maximized(&self) -> bool {
        self.terminal
            .as_ref()
            .is_some_and(|t| t.visible && t.maximized)
    }

    /// Agrandit le terminal à toute la zone de droite, ou le remet sous la
    /// liste des fichiers. Il s'affiche (et démarre) s'il le faut.
    pub(super) fn toggle_terminal_maximized(&mut self, ctx: &egui::Context) {
        self.set_terminal_maximized(!self.terminal_maximized(), ctx);
    }

    /// Terminal affiché, en plein écran ou non. Sert aussi à l'éditeur en
    /// ligne de commande, lancé directement en plein écran.
    pub(super) fn set_terminal_maximized(&mut self, maximized: bool, ctx: &egui::Context) {
        if !self.terminal.as_ref().is_some_and(|t| t.visible) {
            self.toggle_terminal(ctx);
        }
        let Some(terminal) = &mut self.terminal else {
            return;
        };
        terminal.maximized = maximized;
        if maximized {
            // Le terminal recouvre l'aperçu : on en sort.
            self.close_preview();
        }
        self.ui_state.focus_terminal = true;
    }

    /// Lance une commande (cible du Makefile, `cargo run`) dans le terminal,
    /// qui s'affiche (et démarre s'il le faut). Elle est tapée par `sync`,
    /// dès que le shell attend une commande sur une ligne vide.
    pub(super) fn run_job(&mut self, job: Job, ctx: &egui::Context) {
        if !self.terminal.as_ref().is_some_and(|t| t.visible) {
            self.toggle_terminal(ctx);
        }
        let Some(terminal) = &mut self.terminal else {
            return;
        };
        terminal.session.scroll(Scroll::Bottom);
        terminal.sync.run(job);
        self.ui_state.focus_terminal = true;
        ctx.request_repaint();
    }

    pub(super) fn terminal_command(&mut self, command: TerminalCommand) {
        let Some(terminal) = &mut self.terminal else {
            return;
        };
        let session = &mut terminal.session;
        match command {
            TerminalCommand::Input(bytes) => {
                terminal.sync.note_input(&bytes);
                session.write(bytes);
            }
            TerminalCommand::InsertPaths(paths) => {
                let Some(text) = dropped_paths(&paths) else {
                    self.ui_state.report(
                        "Chemin non écrit dans le terminal : il contient un caractère de contrôle.",
                    );
                    return;
                };
                terminal.sync.note_input(&text);
                session.scroll(Scroll::Bottom);
                session.write(text);
                // Il ne reste qu'à valider : le terminal prend le clavier.
                self.ui_state.focus_terminal = true;
            }
            TerminalCommand::Resize(size) => session.resize(size),
            TerminalCommand::Scroll(lines) => session.scroll(Scroll::Delta(lines)),
            TerminalCommand::ScrollToBottom => session.scroll(Scroll::Bottom),
            TerminalCommand::SelectFrom { point, words } => session.select_from(point, words),
            TerminalCommand::SelectTo(point) => session.select_to(point),
            TerminalCommand::ClearSelection => session.clear_selection(),
        }
    }

    /// À chaque image : événements du shell, et dossier courant dans les deux
    /// sens. Un shell arrêté (`exit`) ferme le terminal.
    pub(super) fn update_terminal(&mut self, ctx: &egui::Context) {
        let Some(terminal) = &mut self.terminal else {
            return;
        };
        if !terminal.session.poll() {
            self.terminal = None;
            return;
        }
        let shell = terminal.session.shell_directory();
        let step = terminal.sync.update(
            &self.directory.path,
            shell.as_deref(),
            terminal.session.shell_is_idle(),
            Instant::now(),
        );
        if terminal.sync.is_waiting() {
            ctx.request_repaint_after(IDLE_DELAY);
        }
        match step {
            Some(Step::Type(bytes)) => terminal.session.write(bytes),
            Some(Step::Navigate(path)) => self.go(path, Travel::Visit, ctx),
            Some(Step::Refresh) => self.refresh(ctx),
            None => {}
        }
    }
}
