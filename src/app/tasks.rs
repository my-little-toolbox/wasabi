//! Gestionnaire des actions longues : chacune a son fil, sa progression et son
//! annulation. Deux actions qui touchent aux mêmes dossiers ne s'exécutent
//! jamais en même temps.

use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use eframe::egui::Context;

use crate::fs::entry::display_name;
use crate::fs::operations::{Monitor, Moved};
use crate::fs::paste::{self, Pasted};
use crate::fs::{removal, rename, trash_bin};
use crate::model::clipboard::{ClipMode, OnConflict};
use crate::model::task::{Phase, Progress, TaskId, TaskInfo};

#[derive(Debug, Clone)]
pub enum Operation {
    /// Copie (`ClipMode::Copy`) ou déplacement (`ClipMode::Cut`) dans
    /// `destination` : coller, glisser-déposer.
    Paste {
        destination: PathBuf,
        mode: ClipMode,
        on_conflict: OnConflict,
    },
    Trash,
    Delete,
    /// Remet des éléments de la corbeille à leur emplacement d'origine.
    /// `origins` : ces emplacements s'ils sont connus, pour l'ordre des tâches
    /// seulement (la tâche relit les fiches).
    Restore {
        origins: Vec<PathBuf>,
    },
    /// Supprime définitivement tout le contenu de la corbeille (les éléments
    /// sont listés par la tâche elle-même, hors du fil de l'interface).
    EmptyTrash,
    /// Renomme chaque source, dans son dossier, du nom de même rang (dans
    /// l'ordre donné : celui qui libère un nom passe d'abord).
    Rename {
        names: Vec<String>,
    },
}

impl Operation {
    fn label(&self) -> &'static str {
        match self {
            Self::Paste {
                mode: ClipMode::Cut,
                ..
            } => "Déplacement",
            Self::Paste {
                mode: ClipMode::Copy,
                ..
            } => "Copie",
            Self::Trash => "Mise à la corbeille",
            Self::Delete => "Suppression",
            Self::EmptyTrash => "Vidage de la corbeille",
            Self::Restore { .. } => "Restauration",
            Self::Rename { .. } => "Renommage",
        }
    }
}

/// Résultat d'une tâche.
#[derive(Default)]
pub struct Report {
    /// Éléments déplacés : ancien et nouvel emplacement.
    pub moved: Vec<(PathBuf, PathBuf)>,
    /// Éléments collés (copiés ou déplacés) ou renommés, à leur nouvel
    /// emplacement : ils sont sélectionnés.
    pub placed: Vec<PathBuf>,
    /// Un message par élément qui n'a pas pu être déplacé.
    pub errors: Vec<String>,
}

/// Chemins réels concernés par une action.
struct Footprint {
    sources: Vec<PathBuf>,
    destination: Option<PathBuf>,
    /// Emplacements qui seront créés.
    targets: Vec<PathBuf>,
}

impl Footprint {
    fn new(sources: &[PathBuf], destination: Option<&Path>) -> Self {
        let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        // On résout le dossier parent : un lien déplacé reste un lien.
        let sources: Vec<PathBuf> = sources
            .iter()
            .map(|s| match (s.parent(), s.file_name()) {
                (Some(parent), Some(name)) => real(parent).join(name),
                _ => s.clone(),
            })
            .collect();
        let destination = destination.map(real);
        let targets = destination
            .iter()
            .flat_map(|d| {
                sources
                    .iter()
                    .filter_map(|s| s.file_name())
                    .map(|name| d.join(name))
            })
            .collect();
        Self {
            sources,
            destination,
            targets,
        }
    }

    /// Restauration, renommage : chaque élément va à son propre emplacement.
    fn with_targets(sources: &[PathBuf], targets: Vec<PathBuf>) -> Self {
        let mut footprint = Self::new(sources, None);
        footprint.targets = targets;
        footprint
    }

    /// Exécuter les deux en même temps serait dangereux : par exemple, un
    /// fichier déposé dans un dossier en cours de copie serait supprimé avec
    /// l'original.
    fn conflicts_with(&self, other: &Footprint) -> bool {
        let overlap = |a: &Path, b: &Path| a.starts_with(b) || b.starts_with(a);
        let touches = |a: &Footprint, b: &Footprint| {
            a.sources.iter().any(|source| {
                b.destination
                    .as_ref()
                    .is_some_and(|d| d.starts_with(source))
                    || b.sources.iter().any(|s| overlap(source, s))
                    || b.targets.iter().any(|t| overlap(source, t))
            })
        };
        touches(self, other) || touches(other, self)
    }
}

/// Partagé entre une tâche et l'interface.
#[derive(Default)]
struct Shared {
    cancel: AtomicBool,
    state: Mutex<(Phase, Progress)>,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, (Phase, Progress)> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// Change de phase, sans effacer « Annulation… ».
    fn enter(&self, phase: Phase) {
        let mut state = self.state();
        if state.0 != Phase::Cancelling {
            state.0 = phase;
        }
    }
}

struct Reporter<'a>(&'a Shared);

impl Monitor for Reporter<'_> {
    fn cancelled(&self) -> bool {
        self.0.is_cancelled()
    }

    fn working_on(&mut self, path: &Path) {
        self.0.state().1.current = display_name(path);
    }

    fn copied(&mut self, bytes: u64) {
        self.0.state().1.bytes_done += bytes;
    }
}

struct Task {
    id: TaskId,
    title: String,
    operation: Operation,
    sources: Vec<PathBuf>,
    footprint: Footprint,
    shared: Arc<Shared>,
    created: Instant,
    started: bool,
}

pub struct TaskManager {
    /// Dans l'ordre des demandes.
    tasks: Vec<Task>,
    next_id: TaskId,
    sender: Sender<(TaskId, Report)>,
    reports: Receiver<(TaskId, Report)>,
    ctx: Context,
}

impl TaskManager {
    pub fn new(ctx: &Context) -> Self {
        let (sender, reports) = mpsc::channel();
        Self {
            tasks: Vec::new(),
            next_id: 0,
            sender,
            reports,
            ctx: ctx.clone(),
        }
    }

    pub fn start(&mut self, operation: Operation, sources: Vec<PathBuf>) {
        if sources.is_empty() {
            return;
        }
        let what = match sources.as_slice() {
            [single] => display_name(single),
            many => format!("{} éléments", many.len()),
        };
        let trash = trash_bin::files_dir();
        let destination = match &operation {
            Operation::Paste { destination, .. } => Some(destination.as_path()),
            // Pas en même temps qu'un vidage : celui-ci emporterait un élément
            // dont la fiche `.trashinfo` est en cours d'écriture.
            Operation::Trash => trash.as_deref(),
            Operation::Delete
            | Operation::EmptyTrash
            | Operation::Restore { .. }
            | Operation::Rename { .. } => None,
        };
        let title = match (&operation, destination) {
            (Operation::EmptyTrash, _) => operation.label().to_owned(),
            (Operation::Paste { .. }, Some(d)) => {
                format!("{} de {what} vers {}", operation.label(), display_name(d))
            }
            _ => format!("{} de {what}", operation.label()),
        };
        let shared = Arc::new(Shared::default());
        shared.state().1.items_total = sources.len();
        self.next_id += 1;
        self.tasks.push(Task {
            id: self.next_id,
            title,
            footprint: match &operation {
                Operation::Restore { origins } => {
                    Footprint::with_targets(&sources, origins.clone())
                }
                Operation::Rename { names } => {
                    let targets = sources
                        .iter()
                        .zip(names)
                        .map(|(source, name)| source.with_file_name(name))
                        .collect();
                    Footprint::with_targets(&sources, targets)
                }
                Operation::Paste {
                    on_conflict: OnConflict::Replace,
                    ..
                } => {
                    // Les éléments remplacés vont à la corbeille : pas pendant
                    // un vidage.
                    let mut footprint = Footprint::new(&sources, destination);
                    footprint.targets.extend(trash.iter().cloned());
                    footprint
                }
                _ => Footprint::new(&sources, destination),
            },
            operation,
            sources,
            shared,
            created: Instant::now(),
            started: false,
        });
        self.start_ready();
    }

    pub fn cancel(&mut self, id: TaskId) {
        let Some(index) = self.tasks.iter().position(|t| t.id == id) else {
            return;
        };
        let task = &self.tasks[index];
        if task.started {
            task.shared.cancel.store(true, Ordering::Relaxed);
            task.shared.state().0 = Phase::Cancelling;
        } else {
            self.tasks.remove(index);
            self.start_ready();
        }
    }

    pub fn busy(&self) -> bool {
        !self.tasks.is_empty()
    }

    pub fn snapshot(&self) -> Vec<TaskInfo> {
        self.tasks
            .iter()
            .map(|task| {
                let (phase, progress) = task.shared.state().clone();
                TaskInfo {
                    id: task.id,
                    label: task.operation.label(),
                    title: task.title.clone(),
                    phase,
                    progress,
                    age: task.created.elapsed(),
                }
            })
            .collect()
    }

    /// Retire une tâche terminée et lance celles qui l'attendaient.
    pub fn poll(&mut self) -> Option<Report> {
        let (id, report) = self.reports.try_recv().ok()?;
        self.tasks.retain(|t| t.id != id);
        self.start_ready();
        Some(report)
    }

    /// Démarre chaque tâche qui ne gêne aucune tâche plus ancienne.
    fn start_ready(&mut self) {
        for index in 0..self.tasks.len() {
            let (older, rest) = self.tasks.split_at_mut(index);
            let task = &mut rest[0];
            if task.started
                || older
                    .iter()
                    .any(|o| o.footprint.conflicts_with(&task.footprint))
            {
                continue;
            }
            task.started = true;
            task.shared.enter(Phase::Preparing);

            let (id, shared) = (task.id, task.shared.clone());
            let (sources, operation) = (task.sources.clone(), task.operation.clone());
            let (sender, ctx) = (self.sender.clone(), self.ctx.clone());
            std::thread::spawn(move || {
                // Le rapport vit hors de `catch_unwind` : après un plantage, les
                // déplacements déjà faits restent connus (l'affichage les suit).
                let mut report = Report::default();
                let run = AssertUnwindSafe(|| run(&shared, &operation, &sources, &mut report));
                if std::panic::catch_unwind(run).is_err() {
                    report
                        .errors
                        .push("la tâche s'est interrompue de façon inattendue".to_owned());
                }
                let _ = sender.send((id, report));
                ctx.request_repaint();
            });
        }
    }
}

fn run(shared: &Shared, operation: &Operation, sources: &[PathBuf], report: &mut Report) {
    let mut reporter = Reporter(shared);
    let listed;
    let sources = match operation {
        Operation::EmptyTrash => {
            listed = match trash_bin::contents() {
                Ok(items) => items,
                Err(e) => {
                    report.errors.push(format!("corbeille illisible : {e}"));
                    return;
                }
            };
            shared.state().1.items_total = listed.len();
            &listed[..]
        }
        _ => sources,
    };
    // Volume à copier de chaque élément (zéro hors déplacement entre disques).
    let sizes: Vec<u64> = match operation {
        Operation::Paste {
            destination, mode, ..
        } => sources
            .iter()
            .map(|s| paste::bytes_to_copy(s, destination, *mode, &reporter))
            .collect(),
        Operation::Trash
        | Operation::Delete
        | Operation::EmptyTrash
        | Operation::Restore { .. }
        | Operation::Rename { .. } => vec![0; sources.len()],
    };
    shared.state().1.bytes_total = sizes.iter().sum();
    shared.enter(Phase::Running);

    for (index, (source, size)) in sources.iter().zip(sizes).enumerate() {
        if shared.is_cancelled() {
            break;
        }
        let before = {
            let mut state = shared.state();
            state.1.current = display_name(source);
            state.1.bytes_done
        };
        let outcome = match operation {
            Operation::Paste {
                destination,
                mode,
                on_conflict,
            } => paste::paste(source, destination, *mode, *on_conflict, &mut reporter).map(
                |pasted| match pasted {
                    Pasted::Done(target) => {
                        if *mode == ClipMode::Cut {
                            report.moved.push((source.clone(), target.clone()));
                        }
                        report.placed.push(target);
                        Moved::Done
                    }
                    Pasted::AlreadyThere | Pasted::Skipped => Moved::AlreadyThere,
                    Pasted::Cancelled => Moved::Cancelled,
                },
            ),
            Operation::Trash => removal::move_to_trash(source).map(|()| Moved::Done),
            Operation::Restore { .. } => {
                trash_bin::restore(source, &mut reporter).map(|(outcome, target)| {
                    if outcome == Moved::Done {
                        report.moved.push((source.clone(), target));
                    }
                    outcome
                })
            }
            Operation::Rename { names } => {
                let name = names.get(index).map_or("", String::as_str);
                rename::rename(source, name, &mut reporter).map(|(outcome, target)| {
                    if outcome == Moved::Done {
                        report.moved.push((source.clone(), target.clone()));
                        report.placed.push(target);
                    }
                    outcome
                })
            }
            Operation::Delete | Operation::EmptyTrash => {
                removal::delete_permanently(source, &mut reporter).and_then(|outcome| {
                    // Supprimé de la corbeille : sa fiche ne sert plus.
                    if outcome == Moved::Done {
                        trash_bin::forget(source)?;
                    }
                    Ok(outcome)
                })
            }
        };
        if let Ok(Moved::Cancelled) = outcome {
            // Ce qui est déjà fait le reste.
            break;
        }
        if let Err(e) = outcome {
            report
                .errors
                .push(format!("{} : {e}", display_name(source)));
        }
        // Réussi ou non, l'élément est traité : sa part est comptée une fois,
        // même si une copie abandonnée en avait déjà compté une partie.
        let mut state = shared.state();
        state.1.bytes_done = before + size;
        state.1.items_done += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_dangerous_overlaps() {
        let print = |sources: &[&str], destination: &str| {
            let sources: Vec<PathBuf> = sources.iter().map(PathBuf::from).collect();
            Footprint::new(&sources, Some(Path::new(destination)))
        };
        let running = print(&["/wasabi/a/dir"], "/wasabi/usb");
        let clash = |sources: &[&str], destination: &str| {
            let other = print(sources, destination);
            assert_eq!(
                running.conflicts_with(&other),
                other.conflicts_with(&running)
            );
            running.conflicts_with(&other)
        };
        // Déposer dans le dossier copié, le reprendre, ou toucher à son arrivée.
        assert!(clash(&["/wasabi/b/f"], "/wasabi/a/dir/sub"));
        assert!(clash(&["/wasabi/a/dir/f"], "/wasabi/b"));
        assert!(clash(&["/wasabi/a"], "/wasabi/b"));
        assert!(clash(&["/wasabi/usb/dir"], "/wasabi/b"));
        assert!(clash(&["/wasabi/usb"], "/wasabi/b"));
        // Indépendants, même vers la même destination.
        assert!(!clash(&["/wasabi/b/f"], "/wasabi/usb"));
        assert!(!clash(&["/wasabi/a/other"], "/wasabi/b"));
        // Supprimer ce qui est copié, ou la destination, doit attendre.
        for path in ["/wasabi/a", "/wasabi/a/dir/f", "/wasabi/usb"] {
            let delete = Footprint::new(&[PathBuf::from(path)], None);
            assert!(running.conflicts_with(&delete), "{path}");
        }
    }
}
