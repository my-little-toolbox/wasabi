//! Créer, couper, coller et supprimer.

use std::path::PathBuf;

use eframe::egui;

use super::ExplorerApp;
use super::tasks::Operation;
use crate::fs::{create, trash_bin};
use crate::ui::dialogs::{ConfirmDelete, NewFolder};

impl ExplorerApp {
    pub(super) fn ask_new_folder(&mut self, parent: PathBuf, ctx: &egui::Context) {
        // Un menu contextuel resté ouvert passerait derrière la boîte.
        egui::Popup::close_all(ctx);
        self.ui_state.new_folder = Some(NewFolder::new(create::free_folder_name(&parent), parent));
    }

    pub(super) fn create_folder(&mut self, parent: PathBuf, name: &str, ctx: &egui::Context) {
        match create::create_folder(&parent, name) {
            Ok(path) => {
                self.refresh(ctx);
                if parent == self.directory.path {
                    // Montre le nouveau dossier, sélectionné.
                    self.directory.select_only(path);
                    self.ui_state.tree_focus = None;
                    self.ui_state.scroll_to_selection = true;
                } else if let Some(node) = self.tree.find_mut(&parent) {
                    let read = node.reopen();
                    self.read_tree(vec![read]);
                }
            }
            Err(e) => {
                self.ui_state
                    .report(format!("Impossible de créer « {name} » : {e}"));
            }
        }
    }

    pub(super) fn cut(&mut self, paths: Vec<PathBuf>, ctx: &egui::Context) {
        if paths.is_empty() {
            return;
        }
        // Les chemins vont aussi dans le presse-papiers du système : sans texte
        // dedans, egui ne signale pas Ctrl+V.
        copy_paths_text(ctx, &paths);
        self.cut = paths;
    }

    pub(super) fn paste(&mut self, destination: PathBuf) {
        // Recoller sur place ne fait rien : les éléments restent coupés.
        if self.cut.iter().all(|p| p.parent() == Some(&destination)) {
            return;
        }
        let sources = std::mem::take(&mut self.cut);
        self.tasks.start(Operation::Move { destination }, sources);
    }

    /// Dans la corbeille, on ne peut que supprimer définitivement : y
    /// déposer, y créer ou en sortir un élément laisserait des fiches
    /// `.trashinfo` fausses. Vrai (avec un message) si un chemin y est.
    pub(super) fn refuse_in_trash<'a>(
        &mut self,
        paths: impl IntoIterator<Item = &'a PathBuf>,
    ) -> bool {
        let refused = paths.into_iter().any(|p| trash_bin::contains(p));
        if refused {
            self.ui_state.report(
                "Dans la corbeille, on peut seulement restaurer (Ctrl+R), \
                 supprimer définitivement (Maj+Suppr) ou tout vider \
                 (Ctrl+Maj+Suppr)."
                    .to_owned(),
            );
        }
        refused
    }

    pub(super) fn ask_empty_trash(&mut self, ctx: &egui::Context) {
        egui::Popup::close_all(ctx);
        // Le nombre n'est connu que si la corbeille est affichée.
        let count = trash_bin::is_root(&self.directory.path)
            .then(|| self.directory.visible().len() + self.directory.hidden_count());
        if count == Some(0) {
            self.ui_state
                .report("La corbeille est déjà vide.".to_owned());
            return;
        }
        self.ui_state.confirm_empty_trash = Some(count);
    }

    /// Seuls les éléments directement dans la corbeille ont une fiche.
    pub(super) fn restore(&mut self, paths: Vec<PathBuf>) {
        let items: Vec<PathBuf> = paths
            .into_iter()
            .filter(|p| trash_bin::is_item(p))
            .collect();
        let origins = items
            .iter()
            .filter_map(|item| self.directory.trash_info.get(item))
            .map(|info| info.original.clone())
            .collect();
        self.cut
            .retain(|cut| !items.iter().any(|p| cut.starts_with(p)));
        self.tasks.start(Operation::Restore { origins }, items);
    }

    pub(super) fn empty_trash(&mut self) {
        if let Some(files) = trash_bin::files_dir() {
            self.cut.retain(|cut| !cut.starts_with(&files));
            self.tasks.start(Operation::EmptyTrash, vec![files]);
        }
    }

    pub(super) fn ask_delete(
        &mut self,
        paths: Vec<PathBuf>,
        mut permanent: bool,
        ctx: &egui::Context,
    ) {
        egui::Popup::close_all(ctx);
        // Rien ne va de la corbeille à la corbeille.
        permanent |= paths.iter().any(|p| trash_bin::contains(p));
        if !paths.is_empty() {
            let single_folder = matches!(paths.as_slice(), [single]
                if single.symlink_metadata().is_ok_and(|m| m.is_dir()));
            self.ui_state.confirm_delete = Some(ConfirmDelete {
                paths,
                permanent,
                single_folder,
            });
        }
    }

    pub(super) fn delete(&mut self, paths: Vec<PathBuf>, permanent: bool) {
        self.cut
            .retain(|cut| !paths.iter().any(|p| cut.starts_with(p)));
        let operation = if permanent {
            Operation::Delete
        } else {
            Operation::Trash
        };
        self.tasks.start(operation, paths);
    }

    /// Si le dossier affiché a été déplacé (ou un de ses parents), on le suit.
    pub(super) fn follow_moves(&mut self, moved: &[(PathBuf, PathBuf)], ctx: &egui::Context) {
        let current = self.directory.path.clone();
        let target = moved.iter().find_map(|(from, to)| {
            let rest = current.strip_prefix(from).ok()?;
            Some(if rest.as_os_str().is_empty() {
                to.clone()
            } else {
                to.join(rest)
            })
        });
        if let Some(target) = target {
            let focused = self.ui_state.tree_focus.as_ref() == Some(&current);
            self.relocate(target.clone(), ctx);
            if focused {
                self.ui_state.tree_focus = Some(target);
            }
        }
    }
}

/// Met ces chemins, un par ligne, dans le presse-papiers du système.
pub(super) fn copy_paths_text(ctx: &egui::Context, paths: &[PathBuf]) {
    let text: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
    ctx.copy_text(text.join("\n"));
}
