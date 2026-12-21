//! Fenêtre « Propriétés » : lecture des propriétés et leurs modifications
//! dans un fil d'arrière-plan, une demande après l'autre. Chaque
//! modification est suivie d'une relecture, qui met la fenêtre à jour.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};

use eframe::egui;

use super::ExplorerApp;
use crate::fs::entry::display_name;
use crate::fs::properties;
use crate::model::properties::{Change, Properties, Sheet};
use crate::ui::properties::PropertiesWindow;
use crate::util::worker;

struct Request {
    path: PathBuf,
    change: Option<Change>,
}

struct Reply {
    path: PathBuf,
    /// Résultat de la modification demandée, s'il y en avait une.
    applied: Option<Result<(), String>>,
    result: Result<Properties, String>,
}

pub(super) struct PropertiesService {
    requests: Sender<Request>,
    replies: Receiver<Reply>,
    /// Dernières propriétés lues, pour la fenêtre.
    sheet: Option<Sheet>,
    revision: u64,
    /// Modifications envoyées, pas encore terminées.
    pending: usize,
}

impl PropertiesService {
    pub(super) fn new(ctx: &egui::Context) -> Self {
        let (requests, replies) = worker::deduplicated(
            ctx,
            // Deux relectures du même élément n'en font qu'une.
            |a: &Request, b: &Request| a.change.is_none() && b.change.is_none() && a.path == b.path,
            |request: Request| {
                let applied = request.change.as_ref().map(|change| {
                    properties::apply(&request.path, change).map_err(|e| e.to_string())
                });
                let result = properties::read(&request.path).map_err(|e| e.to_string());
                Reply {
                    path: request.path,
                    applied,
                    result,
                }
            },
        );
        Self {
            requests,
            replies,
            sheet: None,
            revision: 0,
            pending: 0,
        }
    }

    pub(super) fn sheet(&self) -> Option<&Sheet> {
        self.sheet.as_ref()
    }
}

impl ExplorerApp {
    /// Ouvre la fenêtre sur `path` (la remplace si elle montrait un autre
    /// élément) et lit ses propriétés.
    pub(super) fn show_properties(&mut self, path: PathBuf) {
        let service = &mut self.properties;
        let shown = service.sheet.as_ref().map(|s| &s.path);
        if shown != Some(&path) {
            service.sheet = None;
        }
        let _ = service.requests.send(Request {
            path: path.clone(),
            change: None,
        });
        self.ui_state.properties = Some(PropertiesWindow::new(path));
    }

    pub(super) fn set_properties(&mut self, path: PathBuf, change: Change) {
        let service = &mut self.properties;
        let request = Request {
            path,
            change: Some(change),
        };
        if service.requests.send(request).is_ok() {
            service.pending += 1;
            if let Some(sheet) = &mut service.sheet {
                sheet.busy = true;
            }
        }
    }

    /// Réponses du fil : propriétés relues, échec d'une modification
    /// signalé, dossier relu après une modification réussie.
    pub(super) fn collect_properties(&mut self, ctx: &egui::Context) {
        let mut changed = false;
        while let Ok(reply) = self.properties.replies.try_recv() {
            let service = &mut self.properties;
            if reply.applied.is_some() {
                service.pending -= 1;
            }
            match reply.applied {
                Some(Ok(())) => changed = true,
                Some(Err(message)) => self.ui_state.report(format!(
                    "Impossible de modifier les propriétés de « {} » :\n{message}",
                    display_name(&reply.path)
                )),
                None => {}
            }
            // La fenêtre a pu passer à un autre élément entre-temps.
            let wanted = self.ui_state.properties.as_ref().map(|w| &w.path);
            if wanted == Some(&reply.path) {
                service.revision += 1;
                service.sheet = Some(Sheet {
                    path: reply.path,
                    result: reply.result,
                    revision: service.revision,
                    busy: false,
                });
            }
            if let Some(sheet) = &mut service.sheet {
                sheet.busy = service.pending > 0;
            }
        }
        if changed {
            self.refresh(ctx);
        }
    }
}
