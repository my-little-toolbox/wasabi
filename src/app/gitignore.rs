//! Proposer d'ajouter `.wasabicfg` au `.gitignore` global.
//!
//! La vérification (qui lance `git`) se fait en arrière-plan au démarrage ;
//! la question n'est posée qu'au premier `.wasabicfg` écrit pendant la
//! session, et une seule fois par session.

use std::sync::mpsc::{self, Receiver};

use eframe::egui::Context;

use super::ExplorerApp;
use crate::fs::folder_views::FILE_NAME;
use crate::git::excludes::{self, Check};

pub(super) struct GitignoreOffer {
    receiver: Option<Receiver<Option<Check>>>,
    check: Option<Check>,
    /// Un `.wasabicfg` a été écrit pendant la session.
    wrote: bool,
    asked: bool,
}

impl GitignoreOffer {
    pub(super) fn start(ctx: &Context) -> Self {
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            if sender.send(excludes::check(FILE_NAME)).is_ok() {
                ctx.request_repaint();
            }
        });
        Self {
            receiver: Some(receiver),
            check: None,
            wrote: false,
            asked: false,
        }
    }
}

impl ExplorerApp {
    /// Un `.wasabicfg` vient d'être écrit.
    pub(super) fn wrote_folder_file(&mut self) {
        self.gitignore.wrote = true;
        self.offer_gitignore();
    }

    /// Pose la question si tout est réuni (appelé à chaque image).
    pub(super) fn offer_gitignore(&mut self) {
        let offer = &mut self.gitignore;
        if let Some(receiver) = &offer.receiver
            && let Ok(check) = receiver.try_recv()
        {
            offer.check = check;
            offer.receiver = None;
        }
        if offer.asked || !offer.wrote || self.settings.gitignore_declined {
            return;
        }
        if let Some(check) = offer.check.as_ref().filter(|c| !c.ignored) {
            offer.asked = true;
            self.ui_state.gitignore_prompt = Some(check.file.clone());
        }
    }

    pub(super) fn add_to_gitignore(&mut self, file: &std::path::Path) {
        match excludes::add(file, FILE_NAME) {
            Ok(()) => {
                // Les badges des dépôts ne doivent plus compter les `.wasabicfg`.
                self.git.invalidate();
            }
            Err(error) => {
                self.ui_state.report(format!(
                    "Impossible d'ajouter {FILE_NAME} à {} : {error}",
                    file.display()
                ));
            }
        }
    }
}
