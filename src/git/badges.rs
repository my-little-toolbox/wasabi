//! Badges des dossiers qui sont des dépôts : un fil dit, pour chacun, s'il a
//! des changements (fichiers modifiés ou commits à pousser).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};

use eframe::egui::Context;

use super::repository;
use crate::util::worker;

#[derive(Debug, Clone, Copy)]
struct Known {
    repository: bool,
    changed: bool,
    /// Génération de la dernière demande de lecture.
    asked: u64,
}

pub struct Badges {
    folders: HashMap<PathBuf, Known>,
    requests: Sender<PathBuf>,
    results: Receiver<(PathBuf, bool)>,
}

impl Badges {
    pub fn new(ctx: &Context) -> Self {
        // Chaque retour sur la fenêtre redemande tous les badges visibles :
        // ce qui attend est regroupé pour ne lire chaque dépôt qu'une fois.
        let (requests, results) = worker::deduplicated(ctx, PathBuf::eq, |folder: PathBuf| {
            let changed = repository::has_changes(&folder);
            (folder, changed)
        });
        Self {
            folders: HashMap::new(),
            requests,
            results,
        }
    }

    /// `None` si `folder` n'est pas un dépôt, sinon « a-t-il des changements ? ».
    /// Après un changement de génération, l'ancienne réponse reste affichée
    /// jusqu'à la nouvelle.
    pub fn get(&mut self, folder: &Path, generation: u64) -> Option<bool> {
        while let Ok((path, changed)) = self.results.try_recv() {
            if let Some(known) = self.folders.get_mut(&path) {
                known.changed = changed;
            }
        }
        if let Some(known) = self.folders.get(folder)
            && known.asked == generation
        {
            return known.repository.then_some(known.changed);
        }
        let repository = folder.join(".git").exists();
        let changed = self.folders.get(folder).is_some_and(|k| k.changed);
        if repository {
            let _ = self.requests.send(folder.to_path_buf());
        }
        let known = Known {
            repository,
            changed,
            asked: generation,
        };
        self.folders.insert(folder.to_path_buf(), known);
        repository.then_some(changed)
    }
}
