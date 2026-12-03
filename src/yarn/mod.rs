//! `yarn build` et `yarn watch` d'un projet Yarn, pour le bouton de la barre
//! d'outils. Chaque script tourne dans son groupe de processus, attendu par
//! un fil à part ; Wasabi le garde en main pour pouvoir l'arrêter, et arrête
//! les surveillances encore en cours en se fermant.
//!
//! Le mode (compiler ou surveiller) et le script en cours sont propres à
//! chaque projet : une surveillance continue quand on change de dossier.

mod job;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui::Context;

use crate::model::yarn::{Script, YarnRequest, YarnStatus};
use crate::util::shell_env;
use job::{Control, Ended};

struct Running {
    id: u64,
    script: Script,
    control: Arc<Control>,
}

#[derive(Default)]
struct Project {
    mode: Script,
    running: Option<Running>,
    /// Script arrêté qui n'a peut-être pas encore fini : le suivant l'attend.
    stopping: Option<Arc<Control>>,
}

struct Report {
    project: PathBuf,
    id: u64,
    script: Script,
    ended: Ended,
}

/// Script terminé de lui-même (pas arrêté depuis Wasabi).
pub struct Finished {
    pub project: PathBuf,
    /// Message à montrer s'il a échoué.
    pub failure: Option<String>,
}

pub struct YarnService {
    ctx: Context,
    sender: Sender<Report>,
    reports: Receiver<Report>,
    projects: HashMap<PathBuf, Project>,
    next_id: u64,
}

impl YarnService {
    pub fn new(ctx: &Context) -> Self {
        let (sender, reports) = mpsc::channel();
        Self {
            ctx: ctx.clone(),
            sender,
            reports,
            projects: HashMap::new(),
            next_id: 0,
        }
    }

    /// Ce que montre le bouton du projet.
    pub fn status(&self, project: &Path) -> YarnStatus {
        self.projects
            .get(project)
            .map(|p| YarnStatus {
                mode: p.mode,
                running: p.running.as_ref().map(|r| r.script),
            })
            .unwrap_or_default()
    }

    /// Lance ou arrête un script ; ignore une demande que le bouton n'aurait
    /// pas permise.
    pub fn run(&mut self, project: PathBuf, request: YarnRequest) {
        let status = self.status(&project);
        let entry = self.projects.entry(project.clone()).or_default();
        match request {
            YarnRequest::Stop => {
                if let Some(running) = entry.running.take_if(|r| r.script == Script::Watch) {
                    running.control.stop();
                    entry.stopping = Some(running.control);
                }
            }
            YarnRequest::Run(script) => {
                if status.choose(script).is_none() {
                    return;
                }
                entry.mode = script;
                let previous = match entry.running.take() {
                    Some(running) => {
                        running.control.stop();
                        Some(running.control)
                    }
                    None => entry.stopping.take(),
                };
                let id = self.next_id;
                self.next_id += 1;
                let control = Arc::new(Control::default());
                entry.running = Some(Running {
                    id,
                    script,
                    control: Arc::clone(&control),
                });
                self.spawn(project, id, script, control, previous);
            }
        }
    }

    fn spawn(
        &self,
        project: PathBuf,
        id: u64,
        script: Script,
        control: Arc<Control>,
        previous: Option<Arc<Control>>,
    ) {
        let sender = self.sender.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            if let Some(previous) = previous {
                previous.wait_finished();
            }
            // Le PATH du .zshrc (nvm…) : lu une fois, ici hors de l'interface.
            let mut command = command(script, &project);
            shell_env::apply(&mut command);
            let ended = job::run(command, &control);
            let _ = sender.send(Report {
                project,
                id,
                script,
                ended,
            });
            ctx.request_repaint();
        });
    }

    /// Scripts terminés depuis l'image précédente.
    pub fn poll(&mut self) -> Vec<Finished> {
        let mut finished = Vec::new();
        for report in self.reports.try_iter() {
            let Some(entry) = self.projects.get_mut(&report.project) else {
                continue;
            };
            if entry.running.take_if(|r| r.id == report.id).is_none() {
                continue; // arrêté ou remplacé : rien à dire
            }
            finished.push(Finished {
                failure: failure(report.script, &report.ended),
                project: report.project,
            });
        }
        finished
    }
}

impl Drop for YarnService {
    /// Wasabi se ferme : ses scripts aussi.
    fn drop(&mut self) {
        for running in self.projects.values().filter_map(|p| p.running.as_ref()) {
            running.control.stop();
        }
    }
}

/// `yarn <script>` dans le projet, sans couleurs.
fn command(script: Script, project: &Path) -> Command {
    let mut command = Command::new("yarn");
    command
        .arg(script.name())
        .current_dir(project)
        .env("NO_COLOR", "1")
        .env("FORCE_COLOR", "0");
    command
}

/// Message d'échec, ou `None` si le script a réussi ou a été arrêté.
fn failure(script: Script, ended: &Ended) -> Option<String> {
    let name = script.name();
    match ended {
        Ended::Stopped => None,
        Ended::NotStarted(error) if error.kind() == std::io::ErrorKind::NotFound => Some(format!(
            "Impossible de lancer « yarn {name} » : la commande « yarn » est introuvable."
        )),
        Ended::NotStarted(error) => {
            Some(format!("Impossible de lancer « yarn {name} » : {error}."))
        }
        Ended::Exited { status, .. } if status.success() => None,
        Ended::Exited { status, tail } => {
            let how = match status.code() {
                Some(code) => format!("code {code}"),
                None => "interrompu".to_owned(),
            };
            let what = match script {
                Script::Build => format!("« yarn {name} » a échoué ({how})"),
                Script::Watch => format!("« yarn {name} » s'est arrêté ({how})"),
            };
            Some(if tail.is_empty() {
                format!("{what}.")
            } else {
                format!("{what} :\n{tail}")
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;

    #[test]
    fn explains_a_failure() {
        let exited = |code: i32, tail: &str| Ended::Exited {
            status: std::process::ExitStatus::from_raw(code << 8),
            tail: tail.to_owned(),
        };
        assert_eq!(failure(Script::Build, &exited(0, "fini")), None);
        assert_eq!(failure(Script::Watch, &Ended::Stopped), None);
        assert_eq!(
            failure(
                Script::Build,
                &exited(1, "error Command \"build\" not found.")
            ),
            Some(
                "« yarn build » a échoué (code 1) :\nerror Command \"build\" not found.".to_owned()
            )
        );
        assert_eq!(
            failure(Script::Watch, &exited(2, "")),
            Some("« yarn watch » s'est arrêté (code 2).".to_owned())
        );
        let missing = Ended::NotStarted(std::io::ErrorKind::NotFound.into());
        assert!(
            failure(Script::Build, &missing)
                .unwrap()
                .contains("introuvable")
        );
    }

    #[test]
    fn the_command_runs_the_script_in_the_project() {
        let command = command(Script::Watch, Path::new("/srv/front"));
        assert_eq!(command.get_program(), "yarn");
        let args: Vec<_> = command.get_args().collect();
        assert_eq!(args, ["watch"]);
        assert_eq!(command.get_current_dir(), Some(Path::new("/srv/front")));
    }
}
