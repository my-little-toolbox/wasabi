//! Changer de branche ou en supprimer une (menu de la branche, dans la barre
//! d'état) : `git` tourne dans un fil d'arrière-plan, une commande après
//! l'autre ; le dossier est relu à la fin.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};

use eframe::egui;

use super::ExplorerApp;
use super::loading::Travel;
use crate::git::branches;
use crate::util::worker;

enum Command {
    Switch,
    Delete,
}

struct Request {
    command: Command,
    repository: PathBuf,
    branch: String,
}

struct Done {
    request: Request,
    result: Result<(), String>,
}

pub(super) struct BranchCommands {
    requests: Sender<Request>,
    done: Receiver<Done>,
    /// Commandes envoyées, pas encore terminées.
    pending: usize,
}

impl BranchCommands {
    pub(super) fn new(ctx: &egui::Context) -> Self {
        let (requests, done) = worker::deduplicated(
            ctx,
            |_, _| false,
            |request: Request| {
                let result = match request.command {
                    Command::Switch => branches::switch(&request.repository, &request.branch),
                    Command::Delete => branches::delete(&request.repository, &request.branch),
                };
                Done { request, result }
            },
        );
        Self {
            requests,
            done,
            pending: 0,
        }
    }

    /// Une commande est en cours : le menu des branches attend.
    pub(super) fn busy(&self) -> bool {
        self.pending > 0
    }

    fn send(&mut self, command: Command, repository: PathBuf, branch: String) {
        let request = Request {
            command,
            repository,
            branch,
        };
        if self.requests.send(request).is_ok() {
            self.pending += 1;
        }
    }
}

impl ExplorerApp {
    pub(super) fn switch_branch(&mut self, repository: PathBuf, branch: String) {
        self.branches.send(Command::Switch, repository, branch);
    }

    pub(super) fn delete_branch(&mut self, repository: PathBuf, branch: String) {
        self.branches.send(Command::Delete, repository, branch);
    }

    /// Fin d'une commande : échec signalé, état Git et dossier relus. Le
    /// dossier affiché peut ne pas exister sur la nouvelle branche : on
    /// remonte alors au plus proche parent qui existe.
    pub(super) fn collect_branch_commands(&mut self, ctx: &egui::Context) {
        let mut switched = false;
        while let Ok(done) = self.branches.done.try_recv() {
            self.branches.pending -= 1;
            let Request {
                command, branch, ..
            } = done.request;
            match (command, done.result) {
                (Command::Switch, Ok(())) => switched = true,
                (Command::Switch, Err(message)) => self.ui_state.report(format!(
                    "Impossible de passer sur la branche « {branch} » :\n{message}"
                )),
                (Command::Delete, Ok(())) => self.git.invalidate(),
                (Command::Delete, Err(message)) => self.ui_state.report(format!(
                    "Impossible de supprimer la branche « {branch} » :\n{message}"
                )),
            }
        }
        if !switched {
            return;
        }
        let path = &self.directory.path;
        if path.is_dir() {
            self.refresh(ctx);
        } else if let Some(parent) = path.ancestors().find(|a| a.is_dir()) {
            self.git.invalidate();
            self.go(parent.to_path_buf(), Travel::Visit, ctx);
        }
    }
}
