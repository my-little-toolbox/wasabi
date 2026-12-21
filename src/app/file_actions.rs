//! Créer, renommer, supprimer, restaurer.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use eframe::egui;

use super::ExplorerApp;
use super::tasks::Operation;
use crate::fs::{create, trash_bin};
use crate::model::rename::Item;
use crate::ui::dialogs::{ConfirmDelete, NewFolder};
use crate::ui::rename::RenameDialog;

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

    /// Ouvre la boîte « Renommer ». Nature et ordre des éléments (celui de
    /// la numérotation) viennent du dossier affiché, en une passe ; les noms
    /// qu'il contient servent à signaler d'avance ceux qui sont pris.
    pub(super) fn ask_rename(&mut self, paths: Vec<PathBuf>, ctx: &egui::Context) {
        egui::Popup::close_all(ctx);
        let paths: Vec<PathBuf> = paths
            .into_iter()
            .filter(|p| p.file_name().is_some())
            .collect();
        if paths.is_empty() {
            return;
        }
        let listed: HashMap<&Path, (usize, bool)> = self
            .directory
            .entries()
            .iter()
            .enumerate()
            .map(|(i, e)| (e.path.as_path(), (i, e.is_dir())))
            .collect();
        let mut items: Vec<(usize, Item)> = paths
            .into_iter()
            .map(|path| {
                let (rank, is_dir) = listed.get(path.as_path()).copied().unwrap_or_else(|| {
                    // Le dossier affiché, choisi dans l'arborescence.
                    let is_dir = path.symlink_metadata().is_ok_and(|m| m.is_dir());
                    (usize::MAX, is_dir)
                });
                (rank, Item::new(path, is_dir))
            })
            .collect();
        items.sort_by_key(|(rank, _)| *rank);
        let here = self.directory.path.as_path();
        let taken: HashSet<PathBuf> = if items.iter().any(|(_, i)| i.path.parent() == Some(here)) {
            listed.keys().map(|p| p.to_path_buf()).collect()
        } else {
            HashSet::new()
        };
        let items = items.into_iter().map(|(_, item)| item).collect();
        self.ui_state.rename = Some(RenameDialog::new(items, taken));
    }

    /// Renomme en arrière-plan ; les éléments renommés sont ensuite
    /// sélectionnés, et le dossier affiché suivi s'il en fait partie.
    pub(super) fn rename(&mut self, renames: Vec<(PathBuf, String)>) {
        let (sources, names): (Vec<PathBuf>, Vec<String>) = renames.into_iter().unzip();
        self.forget_clipped(&sources);
        self.tasks.start(Operation::Rename { names }, sources);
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
        self.forget_clipped(&items);
        self.tasks.start(Operation::Restore { origins }, items);
    }

    pub(super) fn empty_trash(&mut self) {
        if let Some(files) = trash_bin::files_dir() {
            self.forget_clipped(std::slice::from_ref(&files));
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
        if paths.is_empty() {
            return;
        }
        // La corbeille se restaure : seule la suppression définitive demande
        // confirmation.
        if !permanent {
            self.delete(paths, false);
            return;
        }
        let single_folder = matches!(paths.as_slice(), [single]
            if single.symlink_metadata().is_ok_and(|m| m.is_dir()));
        self.ui_state.confirm_delete = Some(ConfirmDelete {
            paths,
            single_folder,
        });
    }

    pub(super) fn delete(&mut self, paths: Vec<PathBuf>, permanent: bool) {
        self.forget_clipped(&paths);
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
