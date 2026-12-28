//! Terminaux intégrés : lancement au premier affichage, onglets, commandes
//! de l'interface, et dossier courant partagé avec l'explorateur (par le
//! terminal actif seulement).
//!
//! Une commande lancée par l'interface (cible du Makefile, `cargo run`,
//! éditeur) va dans le terminal actif, ou dans un nouveau terminal si
//! celui-ci est occupé (`run_job`).

use std::time::Instant;

use alacritty_terminal::grid::Scroll;
use eframe::egui;

use super::ExplorerApp;
use super::loading::Travel;
use crate::model::terminal::{GridSize, TerminalCommand, TerminalId};
use crate::terminal::Session;
use crate::terminal::sync::{DirectorySync, IDLE_DELAY, Job, Step, dropped_paths};
use crate::ui::{TerminalTab, Terminals};

/// Taille de départ, corrigée dès le premier affichage.
const START_SIZE: GridSize = GridSize {
    columns: 80,
    lines: 24,
    cell_width: 8,
    cell_height: 16,
};

/// Un terminal : son shell et le suivi de son dossier.
pub(super) struct Tab {
    pub id: TerminalId,
    pub session: Session,
    pub sync: DirectorySync,
}

impl Tab {
    /// Un programme tourne, une commande vient d'être lancée ou une ligne
    /// est entamée : une commande de l'interface irait ailleurs.
    fn is_busy(&self) -> bool {
        self.session.is_busy() || self.sync.is_occupied()
    }
}

/// Les terminaux lancés, affichés ou non. Jamais vide : le dernier fermé
/// retire le tout (`ExplorerApp::terminal` à `None`).
pub(super) struct TerminalState {
    tabs: Vec<Tab>,
    /// Place du terminal actif dans `tabs`.
    active: usize,
    next_id: u32,
    pub visible: bool,
    /// Prend toute la zone de droite (masquer le terminal l'annule).
    pub maximized: bool,
}

impl TerminalState {
    pub fn active(&self) -> &Tab {
        &self.tabs[self.active]
    }

    fn active_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }

    fn position(&self, id: TerminalId) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id == id)
    }

    /// Ce que l'interface lit : les onglets et le terminal actif.
    pub fn view(&self) -> Terminals<'_> {
        Terminals {
            tabs: self
                .tabs
                .iter()
                .map(|tab| TerminalTab {
                    id: tab.id,
                    session: &tab.session,
                })
                .collect(),
            active: self.active,
        }
    }
}

impl ExplorerApp {
    /// Affiche ou masque les terminaux. Masqués, ils continuent de tourner.
    pub(super) fn toggle_terminal(&mut self, ctx: &egui::Context) {
        if let Some(terminal) = &mut self.terminal {
            terminal.visible = !terminal.visible;
            terminal.maximized = false;
            self.ui_state.focus_terminal = terminal.visible;
            return;
        }
        self.new_terminal(ctx);
    }

    /// Lance un nouveau terminal dans le dossier affiché ; il devient actif
    /// et le panneau s'affiche. `false` si le shell n'a pas pu démarrer.
    pub(super) fn new_terminal(&mut self, ctx: &egui::Context) -> bool {
        let start = self.directory.path.clone();
        let session = match Session::start(&start, START_SIZE, ctx) {
            Ok(session) => session,
            Err(error) => {
                self.ui_state
                    .report(format!("Impossible de lancer le terminal : {error}"));
                return false;
            }
        };
        let terminal = self.terminal.get_or_insert_with(|| TerminalState {
            tabs: Vec::new(),
            active: 0,
            next_id: 0,
            visible: true,
            maximized: false,
        });
        let id = TerminalId(terminal.next_id);
        terminal.next_id += 1;
        terminal.tabs.push(Tab {
            id,
            session,
            sync: DirectorySync::new(start),
        });
        terminal.active = terminal.tabs.len() - 1;
        terminal.visible = true;
        self.terminal_switched();
        true
    }

    /// Le terminal `id` devient actif ; l'explorateur va dans son dossier.
    pub(super) fn select_terminal(&mut self, id: TerminalId) {
        let Some(terminal) = &mut self.terminal else {
            return;
        };
        if let Some(index) = terminal.position(id) {
            terminal.active = index;
            terminal.visible = true;
            terminal.active_mut().sync.follow(&self.directory.path);
            self.terminal_switched();
        }
    }

    /// Terminal suivant (`step` positif) ou précédent, en boucle.
    pub(super) fn cycle_terminal(&mut self, step: isize) {
        let Some(terminal) = &self.terminal else {
            return;
        };
        let count = terminal.tabs.len() as isize;
        let index = (terminal.active as isize + step).rem_euclid(count) as usize;
        let id = terminal.tabs[index].id;
        self.select_terminal(id);
    }

    /// Programme qui tourne dans un des terminaux, s'il y en a un.
    pub(super) fn busy_terminal(&self) -> Option<String> {
        let mut tabs = self.terminal.iter().flat_map(|terminal| &terminal.tabs);
        let session = &tabs.find(|tab| tab.session.is_busy())?.session;
        let program = session.foreground_program();
        Some(program.unwrap_or_else(|| "un programme".to_owned()))
    }

    /// Fermer le terminal `id` : une confirmation d'abord si un programme y
    /// tourne (il serait arrêté, et un éditeur perdrait son travail).
    pub(super) fn ask_close_terminal(&mut self, id: Option<TerminalId>) {
        let Some(terminal) = &self.terminal else {
            return;
        };
        let id = id.unwrap_or(terminal.active().id);
        let Some(index) = terminal.position(id) else {
            return;
        };
        let session = &terminal.tabs[index].session;
        if session.is_busy() {
            let program = session
                .foreground_program()
                .unwrap_or_else(|| "un programme".to_owned());
            self.ui_state.confirm_close_terminal = Some((id, program));
        } else {
            self.close_terminal(id);
        }
    }

    /// Ferme le terminal `id` : son shell s'arrête (SIGHUP), avec ce qui y
    /// tourne. Le voisin devient actif ; le dernier fermé masque le panneau.
    pub(super) fn close_terminal(&mut self, id: TerminalId) {
        let Some(terminal) = &mut self.terminal else {
            return;
        };
        let Some(index) = terminal.position(id) else {
            return;
        };
        terminal.tabs.remove(index);
        if terminal.tabs.is_empty() {
            self.terminal = None;
            return;
        }
        let was_active = index == terminal.active;
        if index < terminal.active || terminal.active == terminal.tabs.len() {
            terminal.active -= 1;
        }
        if was_active {
            terminal.active_mut().sync.follow(&self.directory.path);
            self.terminal_switched();
        }
    }

    /// Un autre terminal s'affiche : il prend le clavier, et la souris
    /// suivie dans l'ancien est oubliée.
    fn terminal_switched(&mut self) {
        self.ui_state.focus_terminal = true;
        self.ui_state.terminal_mouse = Default::default();
        self.ui_state.terminal_wheel = 0.0;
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

    /// Lance une commande (cible du Makefile, `cargo run`, éditeur) dans le
    /// terminal actif, ou dans un nouveau si celui-ci est occupé ; les
    /// terminaux s'affichent. Elle est tapée par `sync`, dès que le shell
    /// attend une commande sur une ligne vide.
    pub(super) fn run_job(&mut self, job: Job, ctx: &egui::Context) {
        let free = self
            .terminal
            .as_ref()
            .is_some_and(|t| !t.active().is_busy());
        if !free && !self.new_terminal(ctx) {
            return;
        }
        let Some(terminal) = &mut self.terminal else {
            return;
        };
        terminal.visible = true;
        let tab = terminal.active_mut();
        tab.session.scroll(Scroll::Bottom);
        tab.sync.run(job);
        self.ui_state.focus_terminal = true;
        ctx.request_repaint();
    }

    /// Commande de l'interface pour le terminal actif (le seul affiché).
    pub(super) fn terminal_command(&mut self, command: TerminalCommand) {
        let Some(terminal) = &mut self.terminal else {
            return;
        };
        let Tab { session, sync, .. } = terminal.active_mut();
        match command {
            TerminalCommand::Input(bytes) => {
                sync.note_input(&bytes);
                session.write(bytes);
            }
            TerminalCommand::InsertPaths(paths) => {
                let Some(text) = dropped_paths(&paths) else {
                    self.ui_state.report(
                        "Chemin non écrit dans le terminal : il contient un caractère de contrôle.",
                    );
                    return;
                };
                sync.note_input(&text);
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

    /// À chaque image, pour chaque terminal : événements du shell, commandes
    /// en attente ; dossier courant dans les deux sens pour le terminal
    /// actif. Un shell arrêté (`exit`) ferme son terminal.
    pub(super) fn update_terminal(&mut self, ctx: &egui::Context) {
        let Some(terminal) = &mut self.terminal else {
            return;
        };
        let stopped: Vec<TerminalId> = terminal
            .tabs
            .iter_mut()
            .filter_map(|tab| (!tab.session.poll()).then_some(tab.id))
            .collect();
        for id in stopped {
            self.close_terminal(id);
        }
        let Some(terminal) = &mut self.terminal else {
            return;
        };

        let now = Instant::now();
        let mut navigate = None;
        let mut refresh = false;
        for (index, tab) in terminal.tabs.iter_mut().enumerate() {
            let explorer = (index == terminal.active).then_some(self.directory.path.as_path());
            let shell = tab.session.shell_directory();
            let step =
                tab.sync
                    .update(explorer, shell.as_deref(), tab.session.shell_is_idle(), now);
            if tab.sync.is_waiting() {
                ctx.request_repaint_after(IDLE_DELAY);
            }
            match step {
                Some(Step::Type(bytes)) => tab.session.write(bytes),
                Some(Step::Navigate(path)) => navigate = Some(path),
                Some(Step::Refresh) => refresh = true,
                None => {}
            }
        }
        if let Some(path) = navigate {
            self.go(path, Travel::Visit, ctx);
        } else if refresh {
            self.refresh(ctx);
        }
    }
}
