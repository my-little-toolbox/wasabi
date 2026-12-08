//! Copier, couper et coller des fichiers : dans Wasabi, et avec les autres
//! applications par le presse-papiers du système (`desktop/clipboard`).
//!
//! Coller passe par trois temps, sans jamais bloquer l'interface : obtenir
//! les fichiers (tout de suite s'ils viennent de Wasabi, sinon par une
//! demande à l'autre application), chercher en arrière-plan les noms déjà
//! pris dans la destination, puis lancer la tâche, après avoir demandé quoi
//! faire s'il y a des conflits.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use eframe::egui;

use super::ExplorerApp;
use super::tasks::Operation;
use crate::desktop::clipboard::SystemClipboard;
use crate::fs::paste;
use crate::model::clipboard::{ClipMode, FileClip, OnConflict};
use crate::ui::dialogs::ConfirmPaste;

pub(super) struct Clipboard {
    /// Absent hors X11 : le presse-papiers reste alors interne à Wasabi.
    system: Option<SystemClipboard>,
    /// Ce que Wasabi a copié ou coupé, tant qu'il détient le presse-papiers.
    ours: Option<FileClip>,
    /// « Coller » attend la réponse d'une autre application : destination.
    waiting: Option<PathBuf>,
    /// Recherche des noms déjà pris, avant de coller.
    scan: Option<Receiver<ConfirmPaste>>,
}

impl Clipboard {
    pub fn new(ctx: &egui::Context) -> Self {
        let ctx = ctx.clone();
        Self {
            system: SystemClipboard::connect(move || ctx.request_repaint()),
            ours: None,
            waiting: None,
            scan: None,
        }
    }

    /// Éléments coupés, grisés à l'affichage.
    pub fn cut_paths(&self) -> &[PathBuf] {
        match &self.ours {
            Some(clip) if clip.is_cut() => &clip.paths,
            _ => &[],
        }
    }

    /// Y a-t-il des fichiers à coller ?
    pub fn can_paste(&self) -> bool {
        self.ours.is_some() || self.system.as_ref().is_some_and(|s| s.files_elsewhere())
    }

    fn put(&mut self, clip: Option<FileClip>) {
        if let Some(system) = &self.system {
            match &clip {
                Some(clip) => system.offer(clip.clone()),
                None => system.clear(),
            }
        }
        self.ours = clip;
    }
}

impl ExplorerApp {
    /// « Copier » et « Couper ».
    pub(super) fn clip(&mut self, mode: ClipMode, paths: Vec<PathBuf>) {
        if !paths.is_empty() {
            self.clipboard.put(Some(FileClip { mode, paths }));
        }
    }

    pub(super) fn paste(&mut self, destination: PathBuf, ctx: &egui::Context) {
        if let Some(clip) = self.clipboard.ours.clone() {
            self.check_conflicts(clip, destination, ctx);
        } else if let Some(system) = &self.clipboard.system
            && system.files_elsewhere()
        {
            system.fetch();
            self.clipboard.waiting = Some(destination);
        }
    }

    /// Réponses de l'autre application et de la recherche des conflits.
    pub(super) fn poll_clipboard(&mut self, ctx: &egui::Context) {
        let clipboard = &mut self.clipboard;
        if clipboard.system.as_ref().is_some_and(|s| s.take_lost()) {
            clipboard.ours = None;
        }
        if clipboard.waiting.is_some()
            && let Some(fetched) = clipboard.system.as_ref().and_then(|s| s.take_fetched())
            && let Some(destination) = clipboard.waiting.take()
        {
            match fetched {
                Some(clip) => self.check_conflicts(clip, destination, ctx),
                None => self
                    .ui_state
                    .report("Le presse-papiers ne contient ni fichier ni dossier."),
            }
        } else if self.clipboard.waiting.is_some() {
            // Le délai d'attente doit pouvoir expirer sans événement.
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        let scanned = self.clipboard.scan.as_ref().map(|r| r.try_recv());
        match scanned {
            Some(Ok(request)) => {
                self.clipboard.scan = None;
                if request.conflicts.is_empty() {
                    self.paste_files(request.clip, request.destination, OnConflict::Refuse);
                } else {
                    egui::Popup::close_all(ctx);
                    self.ui_state.confirm_paste = Some(request);
                }
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => self.clipboard.scan = None,
            Some(Err(mpsc::TryRecvError::Empty)) | None => {}
        }
    }

    /// Cherche, hors du fil de l'interface, les noms déjà pris.
    fn check_conflicts(&mut self, clip: FileClip, destination: PathBuf, ctx: &egui::Context) {
        if self.refuse_in_trash(clip_changes(&clip, &destination)) {
            return;
        }
        // Recoller sur place ne fait rien : les éléments restent coupés.
        if clip.is_cut() && clip.paths.iter().all(|p| p.parent() == Some(&destination)) {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let conflicts = paste::conflicts(&clip.paths, &destination);
            let _ = sender.send(ConfirmPaste {
                clip,
                destination,
                conflicts,
            });
            ctx.request_repaint();
        });
        self.clipboard.scan = Some(receiver);
    }

    /// Lance la copie ou le déplacement. Des éléments coupés ne se collent
    /// qu'une fois : le presse-papiers est vidé.
    pub(super) fn paste_files(
        &mut self,
        clip: FileClip,
        destination: PathBuf,
        on_conflict: OnConflict,
    ) {
        if self.refuse_in_trash(clip_changes(&clip, &destination)) {
            return;
        }
        if clip.is_cut() {
            self.clipboard.put(None);
        }
        let operation = Operation::Paste {
            destination,
            mode: clip.mode,
            on_conflict,
        };
        self.tasks.start(operation, clip.paths);
    }

    /// Ces éléments disparaissent : ils ne sont plus à coller.
    pub(super) fn forget_clipped(&mut self, removed: &[PathBuf]) {
        let Some(clip) = &self.clipboard.ours else {
            return;
        };
        let gone = |path: &Path| removed.iter().any(|r| path.starts_with(r));
        if !clip.paths.iter().any(|p| gone(p)) {
            return;
        }
        let paths: Vec<PathBuf> = clip.paths.iter().filter(|p| !gone(p)).cloned().collect();
        let mode = clip.mode;
        let clip = (!paths.is_empty()).then_some(FileClip { mode, paths });
        self.clipboard.put(clip);
    }
}

/// Dossiers que coller modifie : la destination, et l'origine d'éléments
/// coupés.
fn clip_changes<'a>(clip: &'a FileClip, destination: &'a PathBuf) -> Vec<&'a PathBuf> {
    let mut changes = vec![destination];
    if clip.is_cut() {
        changes.extend(&clip.paths);
    }
    changes
}
