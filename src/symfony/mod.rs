//! Serveur web et proxy de la CLI Symfony, pour les boutons de la barre
//! d'outils d'un projet PHP. `symfony` tourne dans un fil d'arrière-plan ;
//! l'état des deux démons est relu régulièrement tant qu'un projet est
//! affiché (ils peuvent être lancés ou arrêtés ailleurs), et juste après
//! chaque démarrage ou arrêt demandé ici.

mod cli;
mod pid_file;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui::Context;

use crate::model::symfony::{Daemon, DaemonState};
use crate::util::worker;

/// Intervalle entre deux lectures de l'état.
const POLL_INTERVAL: Duration = Duration::from_secs(3);

enum Request {
    Status(PathBuf),
    Run {
        daemon: Daemon,
        start: bool,
        project: PathBuf,
    },
}

struct Report {
    project: PathBuf,
    /// Démarrage ou arrêt traité, et son résultat ; `None` : simple lecture.
    ran: Option<(Daemon, Result<(), String>)>,
    server: DaemonState,
    proxy: DaemonState,
}

pub struct SymfonyService {
    requests: Sender<Request>,
    reports: Receiver<Report>,
    /// Projet affiché.
    project: Option<PathBuf>,
    /// Dernier état lu, pour le projet affiché (serveur) ou la session (proxy).
    server: DaemonState,
    proxy: DaemonState,
    /// Démarrages (`true`) et arrêts en cours.
    busy: Vec<(Daemon, bool)>,
    /// Une lecture de l'état est en attente.
    polling: bool,
    polled_at: Option<Instant>,
}

impl SymfonyService {
    pub fn new(ctx: &Context) -> Self {
        let same =
            |a: &Request, b: &Request| matches!((a, b), (Request::Status(_), Request::Status(_)));
        let (requests, reports) = worker::deduplicated(ctx, same, work);
        Self {
            requests,
            reports,
            project: None,
            server: DaemonState::Unknown,
            proxy: DaemonState::Unknown,
            busy: Vec::new(),
            polling: false,
            polled_at: None,
        }
    }

    /// À chaque image : suit le projet affiché, recueille les réponses et
    /// relit l'état quand il le faut. Rend les échecs à signaler.
    pub fn poll(&mut self, project: Option<&Path>, ctx: &Context) -> Vec<String> {
        if self.project.as_deref() != project {
            self.project = project.map(Path::to_path_buf);
            self.server = DaemonState::Unknown;
            self.polled_at = None;
        }
        let mut failures = Vec::new();
        for report in self.reports.try_iter() {
            match report.ran {
                Some((daemon, result)) => {
                    self.busy.retain(|&(d, _)| d != daemon);
                    failures.extend(result.err());
                }
                None => self.polling = false,
            }
            self.proxy = report.proxy;
            if self.project.as_ref() == Some(&report.project) {
                self.server = report.server;
                self.polled_at = Some(Instant::now());
            }
        }
        let Some(project) = &self.project else {
            return failures;
        };
        let due = self
            .polled_at
            .is_none_or(|at| at.elapsed() >= POLL_INTERVAL);
        if due && !self.polling && self.busy.is_empty() {
            self.polling = self.requests.send(Request::Status(project.clone())).is_ok();
        }
        ctx.request_repaint_after(POLL_INTERVAL);
        failures
    }

    /// Démarre ou arrête un démon ; son bouton attend le résultat.
    pub fn run(&mut self, daemon: Daemon, start: bool, project: PathBuf) {
        if self.busy.iter().any(|&(d, _)| d == daemon) {
            return;
        }
        let request = Request::Run {
            daemon,
            start,
            project,
        };
        if self.requests.send(request).is_ok() {
            self.busy.push((daemon, start));
        }
    }

    /// Ce que montre le bouton du démon, pour le projet affiché.
    pub fn state(&self, daemon: Daemon) -> DaemonState {
        if let Some(&(_, starting)) = self.busy.iter().find(|&&(d, _)| d == daemon) {
            return DaemonState::Busy { starting };
        }
        match daemon {
            Daemon::Server => self.server,
            Daemon::Proxy => self.proxy,
        }
    }
}

/// Travail du fil : la commande demandée, puis l'état des deux démons.
fn work(request: Request) -> Report {
    let (project, ran) = match request {
        Request::Status(project) => (project, None),
        Request::Run {
            daemon,
            start,
            project,
        } => {
            let result = cli::run(daemon, start, &project);
            (project, Some((daemon, result)))
        }
    };
    let server = cli::status(Daemon::Server, &project);
    let proxy = if server == DaemonState::Missing {
        DaemonState::Missing
    } else {
        cli::status(Daemon::Proxy, &project)
    };
    Report {
        project,
        ran,
        server,
        proxy,
    }
}
