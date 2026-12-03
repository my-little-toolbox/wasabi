//! Lecture des dossiers en arrière-plan : un montage réseau lent ou un dossier
//! énorme ne fige plus la fenêtre. L'ancien dossier reste affiché pendant la
//! lecture.
//!
//! Chaque lecture a son propre fil : un `read_dir` bloqué sur un montage mort
//! ne s'interrompt pas, et ne doit pas retenir la navigation suivante. Seule la
//! dernière demande compte ; les réponses dépassées sont jetées.
//!
//! Le même fil lit l'affichage du dossier (`.wasabicfg`), et celui de ses
//! parents jusqu'au premier qui a sa propre vue (héritage), pour le trier tout
//! de suite comme il faut.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use eframe::egui::Context;

use crate::fs::{cargo, composer, folder_views, makefile, trash_bin, yarn};
use crate::model::directory::Directory;
use crate::model::folder_views::{self as views, SavedView};
use crate::model::settings::{FolderView, Settings};

/// Façon dont une navigation modifie l'historique.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Travel {
    Visit,
    Back,
    Forward,
}

/// Ce qu'il faudra faire du dossier une fois lu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// Navigation demandée par l'utilisateur.
    Go(Travel),
    /// Le dossier affiché a changé de place (déplacé par une tâche).
    Relocate,
    /// Relecture du dossier affiché ; s'il a disparu, son premier parent
    /// lisible.
    Refresh,
    /// Premier dossier, au lancement.
    Start,
}

/// Résultat d'une lecture.
pub struct Loaded {
    pub purpose: Purpose,
    /// Chemin demandé (le dossier obtenu peut être un parent, pour `Refresh`).
    pub requested: PathBuf,
    /// Réglages de tri et de filtre appliqués pendant la lecture.
    pub settings: Settings,
    /// Affichages enregistrés dans le dossier lu et ses parents.
    pub views: ViewChain,
    pub result: io::Result<Directory>,
}

struct Pending {
    id: u64,
    path: PathBuf,
    purpose: Purpose,
    since: Instant,
}

pub struct Loader {
    next_id: u64,
    pending: Option<Pending>,
    sender: Sender<(u64, Loaded)>,
    receiver: Receiver<(u64, Loaded)>,
    ctx: Context,
}

impl Loader {
    pub fn new(ctx: &Context) -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            next_id: 0,
            pending: None,
            sender,
            receiver,
            ctx: ctx.clone(),
        }
    }

    /// Lance la lecture de `path`. Une lecture encore en cours est abandonnée.
    /// `known` : affichages déjà connus du dossier et de ses parents (préférés
    /// à leur `.wasabicfg`).
    pub fn request(
        &mut self,
        path: PathBuf,
        purpose: Purpose,
        settings: Settings,
        known: Vec<(PathBuf, SavedView)>,
    ) {
        self.next_id += 1;
        let id = self.next_id;
        let (sender, ctx, requested) = (self.sender.clone(), self.ctx.clone(), path.clone());
        std::thread::spawn(move || {
            let mut settings = settings;
            // Jamais encore servie : la corbeille s'affiche quand même, vide.
            if trash_bin::is_root(&requested) {
                let _ = trash_bin::ensure_exists();
            }
            let known_view = |folder: &Path| {
                known
                    .iter()
                    .find(|(path, _)| path == folder)
                    .map(|(_, view)| *view)
            };
            let mut views = ViewChain::read(&requested, known_view);
            settings.view = views.resolve(known_view).1;
            let mut result = if purpose == Purpose::Refresh {
                first_readable(&requested, &settings)
            } else {
                Directory::load(requested.clone(), &settings)
            };
            // Corbeille : les fiches des éléments, pour leur emplacement d'origine.
            if let Ok(directory) = &mut result
                && trash_bin::is_root(&directory.path)
            {
                directory.trash_info = trash_bin::read_all();
            }
            // Pas dans la corbeille : on ne lance rien de ce qu'on y a jeté.
            if let Ok(directory) = &mut result
                && !trash_bin::contains(&directory.path)
            {
                directory.makefile = makefile::read(&directory.path);
                directory.php_project = composer::is_project_root(&directory.path);
                directory.rust_project = cargo::is_project_root(&directory.path);
                directory.yarn_project = yarn::is_project_root(&directory.path);
            }
            // Un parent à la place du dossier disparu : son affichage à lui.
            if let Ok(directory) = &mut result
                && directory.path != requested
            {
                views = ViewChain::read(&directory.path, known_view);
                settings.view = views.resolve(known_view).1;
                directory.apply(&settings);
            }
            let loaded = Loaded {
                purpose,
                requested,
                settings,
                views,
                result,
            };
            // L'application a pu se fermer entre-temps.
            if sender.send((id, loaded)).is_ok() {
                ctx.request_repaint();
            }
        });
        self.pending = Some(Pending {
            id,
            path,
            purpose,
            since: Instant::now(),
        });
    }

    /// Relance la lecture en cours avec des données fraîches, et les réglages
    /// de son dossier. Faux s'il n'y en a pas.
    pub fn restart(
        &mut self,
        settings: Settings,
        known: impl FnOnce(&Path) -> Vec<(PathBuf, SavedView)>,
    ) -> bool {
        let Some(pending) = self.pending.take() else {
            return false;
        };
        let known = known(&pending.path);
        self.request(pending.path, pending.purpose, settings, known);
        true
    }

    /// Abandonne la lecture en cours.
    pub fn cancel(&mut self) {
        self.pending = None;
    }

    /// But de la lecture en cours.
    pub fn pending_purpose(&self) -> Option<Purpose> {
        self.pending.as_ref().map(|p| p.purpose)
    }

    /// Dossier en cours de lecture, et depuis combien de temps.
    pub fn pending(&self) -> Option<(&Path, Duration)> {
        self.pending
            .as_ref()
            .map(|p| (p.path.as_path(), p.since.elapsed()))
    }

    /// Résultat de la lecture en cours, en l'attendant au plus `wait` : un
    /// dossier lu vite s'affiche ainsi dans la même image, sans clignoter.
    pub fn poll(&mut self, wait: Duration) -> Option<Loaded> {
        let deadline = Instant::now() + wait;
        loop {
            let wanted = self.pending.as_ref()?.id;
            let remaining = deadline.saturating_duration_since(Instant::now());
            let (id, loaded) = match self.receiver.recv_timeout(remaining) {
                Ok(message) => message,
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return None,
            };
            // Une réponse dépassée est jetée ; on continue d'attendre la bonne.
            if id == wanted {
                self.pending = None;
                return Some(loaded);
            }
        }
    }
}

/// Affichages retenus par un dossier puis ses parents, jusqu'au premier
/// parent qui a sa propre vue : de quoi savoir comment afficher le dossier,
/// et ce dont il hérite.
#[derive(Debug, Default)]
pub struct ViewChain(Vec<(PathBuf, Option<SavedView>)>);

impl ViewChain {
    /// Lit les `.wasabicfg` (disque : hors du fil de l'interface), sauf ceux
    /// que `known` connaît déjà. Dans la corbeille, on ne remonte pas au-delà.
    fn read(folder: &Path, known: impl Fn(&Path) -> Option<SavedView>) -> Self {
        let in_trash = trash_bin::contains(folder);
        let mut chain = Vec::new();
        for ancestor in folder.ancestors() {
            if in_trash && !trash_bin::contains(ancestor) {
                break;
            }
            let saved = known(ancestor).or_else(|| read_view(ancestor));
            let own = saved.is_some_and(|saved| saved.own_layout);
            chain.push((ancestor.to_path_buf(), saved));
            if own && ancestor != folder {
                break;
            }
        }
        Self(chain)
    }

    /// Vue héritée des parents, et affichage du dossier. `known` (écriture
    /// en attente, dossier en lecture seule) l'emporte sur ce qui a été lu.
    pub fn resolve(&self, known: impl Fn(&Path) -> Option<SavedView>) -> (FolderView, FolderView) {
        let mut saved = self.0.iter().map(|(path, saved)| known(path).or(*saved));
        let own = saved.next().flatten().unwrap_or_default();
        let inherited = views::inherited(saved);
        (inherited, own.resolve(inherited))
    }
}

/// `.wasabicfg` du dossier. Pas dans la corbeille : ce n'est pas un fichier
/// de Wasabi qui s'y trouverait, mais un élément jeté.
fn read_view(folder: &Path) -> Option<SavedView> {
    (!trash_bin::contains(folder))
        .then(|| folder_views::read_folder(folder))
        .flatten()
}

/// Le dossier, ou son premier parent lisible. En cas d'échec complet, l'erreur
/// du dossier lui-même.
fn first_readable(path: &Path, settings: &Settings) -> io::Result<Directory> {
    let mut first_error = None;
    for candidate in path.ancestors() {
        match Directory::load(candidate.to_path_buf(), settings) {
            Ok(directory) => return Ok(directory),
            Err(e) => {
                first_error.get_or_insert(e);
            }
        }
    }
    Err(first_error.unwrap_or_else(|| io::Error::other("aucun dossier lisible")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAIT: Duration = Duration::from_secs(5);

    #[test]
    fn keeps_only_the_latest_request() {
        let base = std::env::temp_dir().join(format!("wasabi-loading-{}", std::process::id()));
        let (a, b) = (base.join("a"), base.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(b.join("f"), "x").unwrap();
        let settings = Settings::default();
        let mut loader = Loader::new(&Context::default());
        // Le `.wasabicfg` du dossier décide du tri.
        std::fs::write(b.join(".wasabicfg"), "sort_ascending=false\n").unwrap();
        std::fs::write(b.join("g"), "x").unwrap();

        loader.request(
            a.clone(),
            Purpose::Go(Travel::Visit),
            settings.clone(),
            Vec::new(),
        );
        loader.request(
            b.clone(),
            Purpose::Go(Travel::Back),
            settings.clone(),
            Vec::new(),
        );
        assert_eq!(loader.pending().unwrap().0, b);
        let loaded = loader.poll(WAIT).unwrap();
        assert_eq!(loaded.purpose, Purpose::Go(Travel::Back));
        assert!(!loaded.settings.view.sort.ascending);
        assert!(loaded.views.resolve(|_| None).1 == loaded.settings.view);
        let names: Vec<_> = loaded
            .result
            .unwrap()
            .visible()
            .iter()
            .map(|e| e.name.clone())
            .collect();
        assert_eq!(names, ["g", "f"]);
        assert!(loader.pending().is_none());
        // La réponse pour « a », dépassée, ne ressort jamais.
        assert!(loader.poll(Duration::from_millis(200)).is_none());

        // Un dossier disparu : `Refresh` remonte au parent, les autres échouent.
        let gone = b.join("disparu");
        loader.request(gone.clone(), Purpose::Refresh, settings.clone(), Vec::new());
        assert_eq!(loader.poll(WAIT).unwrap().result.unwrap().path, b);
        loader.request(gone, Purpose::Relocate, settings.clone(), Vec::new());
        assert!(loader.poll(WAIT).unwrap().result.is_err());

        // Relancer garde le but ; annuler oublie.
        loader.request(a.clone(), Purpose::Start, settings.clone(), Vec::new());
        assert!(loader.restart(settings.clone(), |_| Vec::new()));
        assert_eq!(loader.poll(WAIT).unwrap().purpose, Purpose::Start);
        loader.request(a, Purpose::Start, settings.clone(), Vec::new());
        loader.cancel();
        assert!(loader.poll(Duration::from_millis(200)).is_none());
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn view_descends_from_the_nearest_folder_that_has_one() {
        use crate::model::settings::{DetailsColumn, ViewMode};
        let base = std::env::temp_dir().join(format!("wasabi-inherit-{}", std::process::id()));
        let deep = base.join("a/b/c");
        std::fs::create_dir_all(&deep).unwrap();
        // `base` en « Détails », `a` avec seulement une largeur : `c` hérite
        // de `base`, sans la largeur.
        std::fs::write(base.join(".wasabicfg"), "view=details\nwidth_name=300\n").unwrap();
        std::fs::write(base.join("a/.wasabicfg"), "width_size=99\n").unwrap();
        let mut loader = Loader::new(&Context::default());
        loader.request(
            deep.clone(),
            Purpose::Start,
            Settings::default(),
            Vec::new(),
        );
        let loaded = loader.poll(WAIT).unwrap();
        let view = loaded.settings.view;
        assert_eq!(view.mode, ViewMode::Details);
        assert_eq!(view.widths.get(DetailsColumn::Name), 200);
        assert_eq!(loaded.views.resolve(|_| None), (view, view));

        // `b` revient aux icônes (écriture en attente, connue) : `c` le suit.
        let icons = SavedView::of(FolderView::default(), view);
        let known = vec![(base.join("a/b"), icons)];
        loader.request(deep, Purpose::Start, Settings::default(), known);
        let loaded = loader.poll(WAIT).unwrap();
        assert_eq!(loaded.settings.view, FolderView::default());
        std::fs::remove_dir_all(base).unwrap();
    }
}
