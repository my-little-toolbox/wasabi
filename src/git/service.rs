//! Façade pour l'interface : `git` tourne dans des fils d'arrière-plan, et
//! seule la dernière demande de chaque sorte compte.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::time::SystemTime;

use eframe::egui::Context;

use super::badges::Badges;
use super::command::find_root;
use crate::util::worker;

use super::branches::{self, Branch};
use super::{FileStatus, LineCounts, Mark, Marks, RepoStatus, file, lines, repository};

/// Racine, dossier affiché, génération.
type RepoKey = (PathBuf, PathBuf, u64);
/// Fichier, date de modification, génération.
type FileKey = (PathBuf, Option<SystemTime>, u64);
/// Dossier affiché, génération.
type LinesKey = (PathBuf, u64);
/// Racine, génération.
type BranchesKey = (PathBuf, u64);

/// Les marques d'un dépôt, vues depuis le dossier affiché.
pub struct Marker {
    root: PathBuf,
    /// Dossier affiché, relatif à la racine (liens résolus).
    prefix: PathBuf,
    marks: Arc<Marks>,
}

impl Marker {
    /// Élément du dossier affiché.
    pub fn child(&self, name: &str) -> Option<Mark> {
        self.marks.get(&self.prefix.join(name))
    }

    /// N'importe quel chemin ; `None` hors du dépôt, et pour sa racine.
    pub fn path(&self, path: &Path) -> Option<Mark> {
        self.marks.get(path.strip_prefix(&self.root).ok()?)
    }
}

/// Résolu une fois par dossier : l'interface le consulte à chaque image.
struct Location {
    directory: PathBuf,
    /// Racine du dépôt, et dossier relatif à celle-ci (liens résolus).
    repository: Option<(PathBuf, PathBuf)>,
}

impl Location {
    fn of(directory: &Path) -> Self {
        let repository = find_root(directory).and_then(|root| {
            let real = std::fs::canonicalize(directory).ok()?;
            let prefix = real.strip_prefix(&root).ok()?.to_path_buf();
            Some((root, prefix))
        });
        Self {
            directory: directory.to_path_buf(),
            repository,
        }
    }
}

pub struct GitService {
    badges: RefCell<Badges>,
    /// Change à chaque actualisation : tout est alors relu.
    generation: u64,
    /// Dépôt du dossier affiché.
    location: RefCell<Option<Location>>,
    repository: RefCell<Slot<RepoKey, RepoStatus>>,
    file: RefCell<Slot<FileKey, FileStatus>>,
    /// Lignes changées des éléments du dossier affiché (vue « Détails »).
    lines: RefCell<Slot<LinesKey, Arc<LineCounts>>>,
    /// Branches locales, lues seulement quand leur menu est ouvert.
    branches: RefCell<Slot<BranchesKey, Arc<Vec<Branch>>>>,
}

impl GitService {
    pub fn new(ctx: &Context) -> Self {
        Self {
            generation: 0,
            badges: RefCell::new(Badges::new(ctx)),
            location: RefCell::new(None),
            repository: RefCell::new(Slot::new(ctx, |(root, _, _)| repository::read(root))),
            file: RefCell::new(Slot::new(ctx, |(path, _, _)| file::read(path))),
            lines: RefCell::new(Slot::new(ctx, |(directory, _)| {
                lines::read(directory).map(Arc::new)
            })),
            branches: RefCell::new(Slot::new(ctx, |(root, _)| {
                branches::list(root).map(Arc::new)
            })),
        }
    }

    /// État du dépôt qui contient `directory` ; `None` hors d'un dépôt, ou tant
    /// que la première lecture n'est pas finie.
    pub fn repository(&self, directory: &Path) -> Option<RepoStatus> {
        let (root, _) = self.location(directory)?;
        let key = (root, directory.to_path_buf(), self.generation);
        // En attendant, l'état connu du même dépôt reste affiché.
        self.repository
            .borrow_mut()
            .get(key, |old, new| old.0 == new.0)
    }

    pub fn marker(&self, directory: &Path) -> Option<Marker> {
        let marks = self.repository(directory)?.marks;
        let (root, prefix) = self.location(directory)?;
        Some(Marker {
            root,
            prefix,
            marks,
        })
    }

    /// Le dossier est-il dans un dépôt ? Ne lance pas `git`.
    pub fn in_repository(&self, directory: &Path) -> bool {
        self.location(directory).is_some()
    }

    /// Lignes ajoutées et retirées sous chaque élément de `directory`, lues
    /// dans un fil à part : seulement quand on les demande, sans retarder
    /// l'affichage de la liste. `None` hors d'un dépôt ou en attendant.
    pub fn line_counts(&self, directory: &Path) -> Option<Arc<LineCounts>> {
        self.location(directory)?;
        let key = (directory.to_path_buf(), self.generation);
        self.lines.borrow_mut().get(key, |old, new| old.0 == new.0)
    }

    /// Branches locales du dépôt qui contient `directory`, lues dans un fil
    /// à part : à demander seulement quand on les montre. `None` hors d'un
    /// dépôt ou en attendant (la liste connue du même dépôt reste rendue).
    pub fn branches(&self, directory: &Path) -> Option<Arc<Vec<Branch>>> {
        let (root, _) = self.location(directory)?;
        let key = (root, self.generation);
        self.branches
            .borrow_mut()
            .get(key, |old, new| old.0 == new.0)
    }

    fn location(&self, directory: &Path) -> Option<(PathBuf, PathBuf)> {
        let mut known = self.location.borrow_mut();
        if known.as_ref().is_none_or(|l| l.directory != directory) {
            *known = Some(Location::of(directory));
        }
        known.as_ref()?.repository.clone()
    }

    /// Pour un dossier qui est lui-même un dépôt (pas un sous-dossier) : a-t-il
    /// des changements (fichiers modifiés ou commits à pousser) ? `None` pour
    /// les autres.
    pub fn badge(&self, folder: &Path) -> Option<bool> {
        self.badges.borrow_mut().get(folder, self.generation)
    }

    pub fn file(&self, path: &Path, modified: Option<SystemTime>) -> Option<FileStatus> {
        let key = (path.to_path_buf(), modified, self.generation);
        self.file.borrow_mut().get(key, |old, new| old.0 == new.0)
    }

    /// Après une actualisation, une opération ou un retour sur la fenêtre.
    pub fn invalidate(&mut self) {
        self.generation += 1;
        *self.location.get_mut() = None;
    }
}

/// Dernière demande d'une sorte, et dernier résultat reçu.
struct Slot<K, V> {
    requests: Sender<K>,
    results: Receiver<(K, Option<V>)>,
    wanted: Option<K>,
    known: Option<(K, Option<V>)>,
}

impl<K, V> Slot<K, V>
where
    K: Clone + PartialEq + Send + 'static,
    V: Clone + Send + 'static,
{
    fn new(ctx: &Context, read: fn(&K) -> Option<V>) -> Self {
        let (requests, results) = worker::latest(ctx, || None, read);
        Self {
            requests,
            results,
            wanted: None,
            known: None,
        }
    }

    /// `similar` dit si un ancien résultat vaut encore, faute de mieux.
    fn get(&mut self, key: K, similar: impl Fn(&K, &K) -> bool) -> Option<V> {
        while let Ok(result) = self.results.try_recv() {
            self.known = Some(result);
        }
        if self.wanted.as_ref() != Some(&key) {
            let _ = self.requests.send(key.clone());
            self.wanted = Some(key.clone());
        }
        match &self.known {
            Some((old, value)) if similar(old, &key) => value.clone(),
            _ => None,
        }
    }
}
