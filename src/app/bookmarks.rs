//! Favoris : lecture au démarrage, modifications, enregistrement immédiat
//! dans `bookmarks.conf`.

use std::path::{Path, PathBuf};

use super::ExplorerApp;
use crate::fs::bookmarks;
use crate::model::bookmarks::{Bookmarks, ItemId};
use crate::ui::bookmarks::Panel;

/// Favoris enregistrés, et leur fichier.
pub(super) struct BookmarkStore {
    pub bookmarks: Bookmarks,
    /// Absent sans dossier personnel, ou si le fichier n'a pas pu être lu :
    /// il ne doit pas être remplacé par une liste vide.
    file: Option<PathBuf>,
    /// Erreur de lecture, à afficher au démarrage.
    pub problem: Option<String>,
}

impl BookmarkStore {
    pub fn load() -> Self {
        let Some(file) = bookmarks::default_path() else {
            return Self {
                bookmarks: Bookmarks::default(),
                file: None,
                problem: None,
            };
        };
        match bookmarks::load(&file) {
            Ok(bookmarks) => Self {
                bookmarks,
                file: Some(file),
                problem: None,
            },
            Err(error) => Self {
                bookmarks: Bookmarks::default(),
                problem: Some(format!(
                    "Impossible de lire les favoris de {} : {error}\n\
                     Les modifications de cette session ne seront pas enregistrées.",
                    file.display()
                )),
                file: None,
            },
        }
    }
}

impl ExplorerApp {
    /// Étoile, Ctrl+D ou menu : fenêtre d'ajout du dossier affiché, ou de
    /// modification de son favori.
    pub(super) fn bookmark_current(&mut self) {
        let path = self.directory.path.clone();
        let name = super::folder_title(&path);
        self.ui_state.bookmark_panel = Some(Panel::new(path, &self.bookmarks.bookmarks, name));
    }

    pub(super) fn save_bookmark(
        &mut self,
        id: Option<ItemId>,
        path: PathBuf,
        name: String,
        folder: ItemId,
    ) {
        let bookmarks = &mut self.bookmarks.bookmarks;
        // Modifié entre-temps (un favori retiré) : on le recrée.
        let updated = id.is_some_and(|id| bookmarks.update(id, name.clone(), folder));
        if !updated {
            bookmarks.add(folder, name, path);
        }
        self.save_bookmarks();
    }

    pub(super) fn remove_bookmarks(&mut self, path: &Path) {
        if self.bookmarks.bookmarks.remove_path(path) > 0 {
            self.save_bookmarks();
        }
    }

    pub(super) fn create_bookmark_folder(&mut self, parent: ItemId, name: String) {
        let Some(id) = self.bookmarks.bookmarks.add_folder(parent, name) else {
            return;
        };
        if let Some(panel) = &mut self.ui_state.bookmark_panel {
            panel.folder_created(parent, id);
        }
        self.save_bookmarks();
    }

    /// Les favoris sont enregistrés à chaque modification : quelques
    /// kilo-octets, comme les préférences.
    fn save_bookmarks(&mut self) {
        let store = &self.bookmarks;
        if let Some(file) = &store.file
            && let Err(error) = bookmarks::save(file, &store.bookmarks)
        {
            self.ui_state.report(format!(
                "Impossible d'enregistrer les favoris dans {} : {error}",
                file.display()
            ));
        }
    }
}
