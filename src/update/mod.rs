//! Mise à jour de Wasabi depuis les versions publiées sur GitHub : recherche
//! d'une version plus récente, puis remplacement de l'AppImage. Affichée dans
//! « À propos » (`ui/about.rs`) ; rien n'est demandé à GitHub sans un clic ou
//! le réglage `check_updates`
//! (docs/decisions/0001-versions-et-publications.md).

mod install;
mod release;
pub mod version;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use eframe::egui::Context;

pub use install::running_appimage;
pub use release::{Answer, REPOSITORY};

/// Installation d'une version plus récente.
pub enum Install {
    /// Part reçue, de 0 à 1.
    Running(f32),
    Done,
    Failed(String),
}

pub struct Updates {
    ctx: Context,
    /// AppImage d'où vient le programme : la seule chose qui se remplace.
    appimage: Option<PathBuf>,
    checking: Option<Receiver<Answer>>,
    /// La recherche en cours n'a pas été demandée par un clic : seule une
    /// version plus récente se montre.
    quiet: bool,
    answer: Option<Answer>,
    events: Option<Receiver<install::Event>>,
    install: Option<Install>,
    /// Relancer Wasabi sur ce dossier quand la fenêtre sera fermée.
    restart_in: Option<PathBuf>,
}

impl Updates {
    /// `check` : chercher tout de suite une version plus récente.
    pub fn start(ctx: &Context, check: bool) -> Self {
        install::clean();
        let mut updates = Self {
            ctx: ctx.clone(),
            appimage: install::running_appimage(),
            checking: None,
            quiet: false,
            answer: None,
            events: None,
            install: None,
            restart_in: None,
        };
        if check {
            updates.check();
            updates.quiet = true;
        }
        updates
    }

    /// Interroge GitHub en arrière-plan.
    pub fn check(&mut self) {
        if self.busy() {
            return;
        }
        self.quiet = false;
        self.answer = None;
        self.install = None;
        let (sender, receiver) = std::sync::mpsc::channel();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let _ = sender.send(release::latest());
            ctx.request_repaint();
        });
        self.checking = Some(receiver);
    }

    /// Télécharge et installe la version trouvée.
    pub fn install(&mut self) {
        if self.busy() {
            return;
        }
        if let Some(Answer::Newer {
            package: Some(package),
            ..
        }) = &self.answer
            && let Some(appimage) = &self.appimage
        {
            let ctx = self.ctx.clone();
            let wake = move || ctx.request_repaint();
            self.events = Some(install::start(appimage.clone(), package.clone(), wake));
            self.install = Some(Install::Running(0.0));
        }
    }

    /// Annule le téléchargement : son fil s'arrête quand plus personne
    /// n'écoute.
    pub fn cancel(&mut self) {
        if self.events.take().is_some() {
            self.install = None;
        }
    }

    /// Une recherche ou une installation est en cours, ou il ne reste qu'à
    /// relancer.
    pub fn busy(&self) -> bool {
        self.checking.is_some() || matches!(self.install, Some(Install::Running(_) | Install::Done))
    }

    /// Recueille ce que les fils ont envoyé. Rend `true` quand « À propos »
    /// doit s'ouvrir pour le montrer.
    pub fn poll(&mut self) -> bool {
        let checked = self.poll_check();
        self.poll_install() || checked
    }

    fn poll_check(&mut self) -> bool {
        let Some(receiver) = &self.checking else {
            return false;
        };
        let answer = match receiver.try_recv() {
            Ok(answer) => answer,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                Answer::Failed("La recherche a été interrompue.".to_owned())
            }
        };
        self.checking = None;
        let newer = matches!(answer, Answer::Newer { .. });
        if newer || !self.quiet {
            self.answer = Some(answer);
        }
        newer && self.quiet
    }

    fn poll_install(&mut self) -> bool {
        let Some(receiver) = &self.events else {
            return false;
        };
        let result = loop {
            match receiver.try_recv() {
                Ok(install::Event::Progress(part)) => self.install = Some(Install::Running(part)),
                Ok(install::Event::Done(result)) => break result,
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => {
                    break Err("L'installation a été interrompue.".to_owned());
                }
            }
        };
        self.events = None;
        self.install = Some(match result {
            Ok(()) => Install::Done,
            Err(error) => Install::Failed(error),
        });
        true
    }

    pub fn checking(&self) -> bool {
        self.checking.is_some()
    }

    pub fn answer(&self) -> Option<&Answer> {
        self.answer.as_ref()
    }

    pub fn installation(&self) -> Option<&Install> {
        self.install.as_ref()
    }

    /// Ce programme vient-il d'une AppImage, que Wasabi sait remplacer ?
    pub fn replaceable(&self) -> bool {
        self.appimage.is_some()
    }

    /// Relancer sur `folder` à la fermeture ; `None` : y renoncer.
    pub fn restart_in(&mut self, folder: Option<&Path>) {
        self.restart_in = folder.map(Path::to_path_buf);
    }

    /// La fenêtre est fermée : lance la nouvelle version si c'était demandé.
    pub fn on_exit(&mut self) {
        if let (Some(folder), Some(program)) = (self.restart_in.take(), &self.appimage)
            && let Err(error) = install::restart(program, &folder)
        {
            eprintln!("Impossible de relancer {} : {error}", program.display());
        }
    }
}

#[cfg(test)]
impl Updates {
    /// État choisi, sans réseau : pour essayer « À propos ».
    pub fn sample(replaceable: bool, answer: Option<Answer>, install: Option<Install>) -> Self {
        let mut updates = Self::start(&Context::default(), false);
        updates.appimage = replaceable.then(|| PathBuf::from("/w.AppImage"));
        updates.answer = answer;
        updates.install = install;
        updates
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn newer() -> Answer {
        Answer::Newer {
            version: "9.0.0".into(),
            page: String::new(),
            package: None,
        }
    }

    fn answered(quiet: bool, answer: Answer) -> (bool, Option<Answer>) {
        let mut updates = Updates::sample(true, None, None);
        let (sender, receiver) = mpsc::channel();
        updates.checking = Some(receiver);
        updates.quiet = quiet;
        sender.send(answer).unwrap();
        (updates.poll(), updates.answer)
    }

    /// Au démarrage, une panne de réseau ou « à jour » ne dérangent pas.
    #[test]
    fn the_check_at_startup_only_tells_a_newer_version() {
        assert_eq!(answered(true, newer()), (true, Some(newer())));
        assert_eq!(answered(true, Answer::UpToDate), (false, None));
        assert_eq!(answered(true, Answer::Failed("x".into())), (false, None));
        let clicked = answered(false, Answer::UpToDate);
        assert_eq!(clicked, (false, Some(Answer::UpToDate)));
    }

    #[test]
    fn follows_an_installation_to_its_end() {
        let mut updates = Updates::sample(true, Some(newer()), None);
        let (sender, receiver) = mpsc::channel();
        updates.events = Some(receiver);
        sender.send(install::Event::Progress(0.5)).unwrap();
        assert!(!updates.poll());
        assert!(matches!(updates.installation(), Some(Install::Running(p)) if *p == 0.5));
        sender.send(install::Event::Done(Ok(()))).unwrap();
        assert!(updates.poll());
        assert!(matches!(updates.installation(), Some(Install::Done)));
        assert!(updates.busy());
    }
}
