//! Wasabi dans le menu des applications, quand il vient d'une AppImage :
//! lanceur, icône et métadonnées dans `~/.local/share`, explorateur par
//! défaut. Rien n'est écrit sans l'accord de l'utilisateur, sauf le nouveau
//! chemin de l'AppImage dans un lanceur que Wasabi a déjà créé
//! (docs/decisions/0005-menu-des-applications.md).

mod default_app;
mod entry;
mod files;
mod xfce;

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use eframe::egui::Context;

use files::Places;

/// Ce que lance l'entrée « Wasabi » du menu des applications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Absent,
    /// Cette AppImage, par un lanceur que Wasabi tient à jour.
    Ours,
    /// Une autre AppImage de Wasabi, qui existe toujours.
    OtherAppImage(String),
    /// Un lanceur que Wasabi n'a pas créé (`install.sh`, à la main), et ce
    /// qu'il lance.
    Foreign(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub entry: Entry,
    /// L'utilisateur a choisi Wasabi pour ouvrir les dossiers.
    pub opens_folders: bool,
}

/// Travail demandé au fil d'arrière-plan.
enum Job {
    /// Au démarrage : suit l'AppImage si elle a été déplacée.
    Start,
    Look,
    Register {
        open_folders: bool,
    },
    Remove,
    OpenFolders(bool),
}

struct Outcome {
    status: Result<Status, String>,
    failure: Option<String>,
    start: bool,
}

/// Ce que l'application doit montrer.
pub enum Event {
    /// Le démarrage est fini : le menu contient ceci.
    Started(Entry),
    Failed(String),
}

pub struct Launcher {
    ctx: Context,
    /// `None` : pas une AppImage, il n'y a rien à proposer.
    appimage: Option<PathBuf>,
    status: Option<Status>,
    running: Option<Receiver<Outcome>>,
}

impl Launcher {
    pub fn start(ctx: &Context) -> Self {
        let mut launcher = Self {
            ctx: ctx.clone(),
            appimage: crate::update::running_appimage(),
            status: None,
            running: None,
        };
        launcher.run(Job::Start);
        launcher
    }

    /// Relit l'état : une autre fenêtre a pu le changer.
    pub fn look(&mut self) {
        self.run(Job::Look);
    }

    /// Ajoute Wasabi au menu, ou remplace le lanceur en place.
    pub fn register(&mut self, open_folders: bool) {
        self.run(Job::Register { open_folders });
    }

    /// Retire du menu ce que Wasabi y a mis.
    pub fn remove(&mut self) {
        self.run(Job::Remove);
    }

    pub fn open_folders(&mut self, enabled: bool) {
        self.run(Job::OpenFolders(enabled));
    }

    fn run(&mut self, job: Job) {
        let Some(appimage) = self.appimage.clone().filter(|_| !self.busy()) else {
            return;
        };
        let (sender, receiver) = mpsc::channel();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            if let Some(places) = Places::of_user() {
                let _ = sender.send(work(&places, &appimage, &job));
            }
            drop(sender);
            ctx.request_repaint();
        });
        self.running = Some(receiver);
    }

    pub fn poll(&mut self) -> Vec<Event> {
        let Some(receiver) = &self.running else {
            return Vec::new();
        };
        let outcome = match receiver.try_recv() {
            Ok(outcome) => outcome,
            Err(TryRecvError::Empty) => return Vec::new(),
            Err(TryRecvError::Disconnected) => {
                self.running = None;
                return Vec::new();
            }
        };
        self.running = None;
        let mut events: Vec<Event> = outcome.failure.map(Event::Failed).into_iter().collect();
        match outcome.status {
            Ok(status) => {
                if outcome.start {
                    events.push(Event::Started(status.entry.clone()));
                }
                self.status = Some(status);
            }
            // Au démarrage, une lecture impossible ne dérange pas.
            Err(_) if outcome.start => {}
            Err(error) => events.push(Event::Failed(error)),
        }
        events
    }

    /// Ce programme vient-il d'une AppImage ?
    pub fn available(&self) -> bool {
        self.appimage.is_some()
    }

    pub fn appimage(&self) -> Option<&std::path::Path> {
        self.appimage.as_deref()
    }

    pub fn busy(&self) -> bool {
        self.running.is_some()
    }

    pub fn status(&self) -> Option<&Status> {
        self.status.as_ref()
    }
}

fn work(places: &Places, appimage: &std::path::Path, job: &Job) -> Outcome {
    // `true` : des fichiers ont changé.
    let (what, done) = match *job {
        Job::Start => (
            "mettre à jour le lanceur de Wasabi",
            places.follow(appimage),
        ),
        Job::Look => ("lire le menu des applications", Ok(false)),
        Job::Register { open_folders } => (
            "ajouter Wasabi au menu des applications",
            places
                .register(appimage)
                .and_then(|()| places.set_opens_folders(appimage, open_folders))
                .map(|()| true),
        ),
        Job::Remove => (
            "retirer Wasabi du menu des applications",
            places.remove(appimage).map(|()| true),
        ),
        Job::OpenFolders(enabled) => (
            "changer l'explorateur par défaut",
            places.set_opens_folders(appimage, enabled).map(|()| true),
        ),
    };
    if matches!(done, Ok(true)) {
        places.refresh_caches();
    }
    Outcome {
        status: places
            .status(appimage)
            .map_err(|error| format!("Impossible de lire le menu des applications : {error}")),
        failure: done
            .err()
            .map(|error| format!("Impossible de {what} : {error}")),
        start: matches!(job, Job::Start),
    }
}
