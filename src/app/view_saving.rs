//! Affichage propre à chaque dossier : `.wasabicfg` écrits en arrière-plan
//! (un dossier sur un montage réseau lent ne doit pas figer la fenêtre), et
//! `folders.conf` pour les dossiers où l'on ne peut pas écrire.
//!
//! Un seul fil écrit, dans l'ordre des demandes ; plusieurs demandes en
//! attente pour un même dossier (zoom à la molette) n'en font qu'une.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};

use eframe::egui::Context;

use crate::fs::folder_views;
use crate::model::folder_views::{FolderViews, SavedView};
use crate::model::settings::FolderView;
use crate::util::worker;

/// Résultat d'un enregistrement.
pub struct Saved {
    pub folder: PathBuf,
    pub view: SavedView,
    pub result: io::Result<()>,
}

impl Saved {
    /// Le dossier refuse l'écriture : son affichage ira dans `folders.conf`.
    pub fn read_only(&self) -> bool {
        self.result.as_ref().is_err_and(|e| {
            matches!(
                e.kind(),
                io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem
            )
        })
    }
}

pub struct ViewSaver {
    sender: Sender<(PathBuf, SavedView)>,
    receiver: Receiver<Saved>,
    /// Affichages demandés et pas encore écrits : ils l'emportent sur le
    /// fichier, qu'un retour rapide dans le dossier lirait encore ancien.
    pending: HashMap<PathBuf, SavedView>,
}

impl ViewSaver {
    pub fn new(ctx: &Context) -> Self {
        // Plusieurs demandes en attente pour un même dossier : la dernière.
        let (sender, receiver) = worker::deduplicated(
            ctx,
            |a: &(PathBuf, SavedView), b| a.0 == b.0,
            |(folder, view)| {
                let result = folder_views::write_folder(&folder, view);
                Saved {
                    folder,
                    view,
                    result,
                }
            },
        );
        Self {
            sender,
            receiver,
            pending: HashMap::new(),
        }
    }

    pub fn save(&mut self, folder: &Path, view: SavedView) {
        self.pending.insert(folder.to_path_buf(), view);
        let _ = self.sender.send((folder.to_path_buf(), view));
    }

    /// Affichage demandé pour ce dossier, pas encore écrit.
    pub fn pending(&self, folder: &Path) -> Option<SavedView> {
        self.pending.get(folder).copied()
    }

    /// Enregistrements terminés.
    pub fn poll(&mut self) -> Vec<Saved> {
        let done: Vec<Saved> = self.receiver.try_iter().collect();
        for saved in &done {
            // Une demande plus récente reste en attente.
            if self.pending.get(&saved.folder) == Some(&saved.view) {
                self.pending.remove(&saved.folder);
            }
        }
        done
    }
}

/// Ce que l'application sait de l'affichage des dossiers, sans lire le
/// disque dans le fil de l'interface.
pub struct FolderViewStore {
    saver: ViewSaver,
    /// Affichage des dossiers en lecture seule (`folders.conf`).
    read_only: FolderViews,
    /// Fichier `folders.conf` (absent sans dossier personnel).
    read_only_file: Option<PathBuf>,
    /// `read_only` modifié depuis le dernier enregistrement.
    read_only_changed: bool,
    /// Vue, taille et tri dont hérite le dossier courant de ses parents.
    pub inherited: FolderView,
}

/// Ce qu'ont donné les écritures terminées.
#[derive(Default)]
pub struct Collected {
    /// Un `.wasabicfg` non vide a été écrit.
    pub wrote_file: bool,
    pub errors: Vec<String>,
}

impl FolderViewStore {
    pub fn new(ctx: &Context) -> Self {
        let read_only_file = folder_views::central_path();
        let read_only = read_only_file
            .as_deref()
            .map(folder_views::load_central)
            .unwrap_or_default();
        Self {
            saver: ViewSaver::new(ctx),
            read_only,
            read_only_file,
            read_only_changed: false,
            inherited: FolderView::default(),
        }
    }

    /// L'affichage de `folder` a changé : il est enregistré dans son
    /// `.wasabicfg`, en arrière-plan. Vue, taille et tri n'y sont écrits que
    /// s'ils diffèrent de ceux hérités des parents.
    pub fn remember(&mut self, folder: &Path, view: FolderView) {
        let saved = SavedView::of(view, self.inherited);
        // Un `.wasabicfg` dans la corbeille passerait pour un élément jeté.
        if crate::fs::trash_bin::contains(folder) {
            self.read_only_changed |= self.read_only.set(folder, saved);
        } else {
            self.saver.save(folder, saved);
        }
    }

    /// Affichage connu sans lire le dossier : demandé mais pas encore écrit,
    /// ou dossier en lecture seule.
    pub fn known_view(&self, folder: &Path) -> Option<SavedView> {
        self.saver
            .pending(folder)
            .or_else(|| self.read_only.find(folder))
    }

    /// Affichages connus de `folder` et de ses parents, pour la lecture en
    /// arrière-plan. Quelques recherches dans des tables : rien ne lit le
    /// disque.
    pub fn known_views(&self, folder: &Path) -> Vec<(PathBuf, SavedView)> {
        folder
            .ancestors()
            .filter_map(|ancestor| {
                self.known_view(ancestor)
                    .map(|view| (ancestor.to_path_buf(), view))
            })
            .collect()
    }

    /// Résultats des écritures de `.wasabicfg`.
    pub fn collect(&mut self) -> Collected {
        let mut collected = Collected::default();
        for saved in self.saver.poll() {
            let folder = &saved.folder;
            if saved.result.is_ok() {
                // Le dossier est de nouveau accessible en écriture.
                self.read_only_changed |= self.read_only.set(folder, SavedView::default());
                collected.wrote_file |= saved.view != SavedView::default();
            } else if saved.read_only() {
                self.read_only_changed |= self.read_only.set(folder, saved.view);
            } else if let Err(error) = &saved.result {
                collected.errors.push(format!(
                    "Impossible d'enregistrer l'affichage de {} : {error}",
                    folder.display()
                ));
            }
        }
        collected
    }

    /// Enregistre `folders.conf` s'il a changé.
    pub fn save_read_only(&mut self) -> Result<(), String> {
        if !std::mem::take(&mut self.read_only_changed) {
            return Ok(());
        }
        let Some(path) = &self.read_only_file else {
            return Ok(());
        };
        folder_views::save_central(path, &self.read_only).map_err(|error| {
            format!(
                "Impossible d'enregistrer l'affichage des dossiers en lecture seule dans {} : {error}",
                path.display()
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::settings::{FolderView, ViewMode};
    use std::time::{Duration, Instant};

    #[test]
    fn writes_in_the_background_and_reports() {
        let dir = std::env::temp_dir().join(format!("wasabi-saver-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut saver = ViewSaver::new(&Context::default());
        let details = SavedView::of(
            FolderView {
                mode: ViewMode::Details,
                ..FolderView::default()
            },
            FolderView::default(),
        );
        saver.save(&dir, details);
        assert_eq!(saver.pending(&dir), Some(details));
        let missing = dir.join("absent");
        saver.save(&missing, details);

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut done = Vec::new();
        while done.len() < 2 && Instant::now() < deadline {
            done.extend(saver.poll());
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(done.len(), 2);
        assert!(done[0].result.is_ok());
        assert!(done[1].result.is_err() && !done[1].read_only());
        assert_eq!(saver.pending(&dir), None);
        assert_eq!(folder_views::read_folder(&dir), Some(details));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
