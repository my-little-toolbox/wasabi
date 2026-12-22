//! Un shell dans un pseudo-terminal. La lecture de sa sortie et
//! l'interprétation des séquences (`alacritty_terminal`) se font dans un fil
//! à part ; l'interface verrouille la grille le temps de la dessiner.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use alacritty_terminal::event::{Event, EventListener, Notify, OnResize, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, Msg, Notifier};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Direction, Line, Point};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::tty;
use eframe::egui;

use crate::model::terminal::{CellPoint, GridSize};

/// Reçoit les événements du fil de lecture : réveille l'interface.
#[derive(Clone)]
pub struct Listener {
    events: Sender<Event>,
    ctx: egui::Context,
}

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        let _ = self.events.send(event);
        self.ctx.request_repaint();
    }
}

pub type Grid = Term<Listener>;

pub struct Session {
    term: Arc<FairMutex<Grid>>,
    notifier: Notifier,
    events: Receiver<Event>,
    shell_pid: u32,
    /// Copie du côté maître du pseudo-terminal : sert à savoir quel
    /// programme est au premier plan.
    master: File,
    size: GridSize,
    title: Option<String>,
    exited: bool,
    /// Le shell a affiché quelque chose (son invite), ou a eu le temps de le
    /// faire : avant, ce qu'on taperait s'afficherait deux fois.
    ready: bool,
    started: Instant,
}

/// Au-delà, un shell sans invite visible (`PS1` vide) est tenu pour prêt.
const READY_TIMEOUT: Duration = Duration::from_secs(3);

struct TermSize(GridSize);

impl Dimensions for TermSize {
    fn total_lines(&self) -> usize {
        self.screen_lines()
    }

    fn screen_lines(&self) -> usize {
        usize::from(self.0.lines)
    }

    fn columns(&self) -> usize {
        usize::from(self.0.columns)
    }
}

fn window_size(size: GridSize) -> WindowSize {
    WindowSize {
        num_lines: size.lines,
        num_cols: size.columns,
        cell_width: size.cell_width,
        cell_height: size.cell_height,
    }
}

impl Session {
    /// Lance le shell de l'utilisateur (`$SHELL`) dans `directory`.
    pub fn start(directory: &Path, size: GridSize, ctx: &egui::Context) -> std::io::Result<Self> {
        Self::start_shell(directory, size, ctx, None)
    }

    fn start_shell(
        directory: &Path,
        size: GridSize,
        ctx: &egui::Context,
        shell: Option<tty::Shell>,
    ) -> std::io::Result<Self> {
        let options = tty::Options {
            shell,
            working_directory: Some(directory.to_path_buf()),
            env: [
                ("TERM", "xterm-256color"),
                ("COLORTERM", "truecolor"),
                ("TERM_PROGRAM", "wasabi"),
            ]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect(),
            ..tty::Options::default()
        };
        let pty = tty::new(&options, window_size(size), 0)?;
        let shell_pid = pty.child().id();
        let master = pty.file().try_clone()?;

        let (sender, events) = mpsc::channel();
        let listener = Listener {
            events: sender,
            ctx: ctx.clone(),
        };
        let term = Arc::new(FairMutex::new(Term::new(
            Config::default(),
            &TermSize(size),
            listener.clone(),
        )));
        let event_loop = EventLoop::new(term.clone(), listener, pty, false, false)?;
        let notifier = Notifier(event_loop.channel());
        event_loop.spawn();

        Ok(Self {
            term,
            notifier,
            events,
            shell_pid,
            master,
            size,
            title: None,
            exited: false,
            ready: false,
            started: Instant::now(),
        })
    }

    /// La grille, verrouillée le temps de la lire ou de la modifier.
    pub fn lock(&self) -> impl std::ops::DerefMut<Target = Grid> + '_ {
        self.term.lock()
    }

    pub fn write(&self, bytes: Vec<u8>) {
        self.notifier.notify(bytes);
    }

    pub fn size(&self) -> GridSize {
        self.size
    }

    pub fn resize(&mut self, size: GridSize) {
        if size == self.size || size.columns == 0 || size.lines == 0 {
            return;
        }
        self.size = size;
        self.term.lock().resize(TermSize(size));
        self.notifier.on_resize(window_size(size));
    }

    pub fn scroll(&self, scroll: Scroll) {
        self.term.lock().scroll_display(scroll);
    }

    pub fn select_from(&self, point: CellPoint, words: bool) {
        let kind = if words {
            SelectionType::Semantic
        } else {
            SelectionType::Simple
        };
        let (point, side) = grid_point(point);
        self.term.lock().selection = Some(Selection::new(kind, point, side));
    }

    pub fn select_to(&self, point: CellPoint) {
        let (point, side) = grid_point(point);
        if let Some(selection) = &mut self.term.lock().selection {
            selection.update(point, side);
        }
    }

    pub fn clear_selection(&self) {
        self.term.lock().selection = None;
    }

    /// Titre donné par le shell ou le programme en cours.
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// Traite les événements reçus. `false` quand le shell s'est arrêté.
    pub fn poll(&mut self) -> bool {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::PtyWrite(text) => self.write(text.into_bytes()),
                Event::Title(title) => self.title = Some(title),
                Event::ResetTitle => self.title = None,
                Event::ChildExit(_) | Event::Exit => self.exited = true,
                _ => {}
            }
        }
        if !self.ready {
            let origin = Point::new(Line(0), Column(0));
            self.ready = self.term.lock().grid().cursor.point != origin
                || self.started.elapsed() > READY_TIMEOUT;
        }
        !self.exited
    }

    /// Dossier courant du shell.
    pub fn shell_directory(&self) -> Option<PathBuf> {
        std::fs::read_link(format!("/proc/{}/cwd", self.shell_pid)).ok()
    }

    /// Le shell attend une commande : il a démarré et aucun autre programme
    /// n'est au premier plan.
    pub fn shell_is_idle(&self) -> bool {
        self.ready && self.foreground() == Some(self.shell_pid)
    }

    /// Un programme autre que le shell est au premier plan (`make`, `nano`…).
    /// Un shell qui démarre n'est pas occupé : il le sera bientôt pour rien.
    pub fn is_busy(&self) -> bool {
        self.ready
            && self
                .foreground()
                .is_some_and(|group| group != self.shell_pid)
    }

    /// Nom du programme au premier plan, s'il n'est pas le shell.
    pub fn foreground_program(&self) -> Option<String> {
        let group = self.foreground().filter(|&group| group != self.shell_pid)?;
        let name = std::fs::read_to_string(format!("/proc/{group}/comm")).ok()?;
        Some(name.trim_end().to_owned()).filter(|name| !name.is_empty())
    }

    /// Groupe de processus au premier plan du pseudo-terminal.
    fn foreground(&self) -> Option<u32> {
        rustix::termios::tcgetpgrp(&self.master)
            .ok()
            .map(|group| group.as_raw_nonzero().get() as u32)
    }
}

impl Drop for Session {
    /// Arrête le fil de lecture, qui termine le shell (SIGHUP).
    fn drop(&mut self) {
        let _ = self.notifier.0.send(Msg::Shutdown);
    }
}

fn grid_point(point: CellPoint) -> (Point, Direction) {
    let side = if point.right_half {
        Direction::Right
    } else {
        Direction::Left
    };
    (Point::new(Line(point.line), Column(point.column)), side)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: GridSize = GridSize {
        columns: 80,
        lines: 24,
        cell_width: 8,
        cell_height: 16,
    };

    fn wait_for(what: &str, mut condition: impl FnMut() -> bool) {
        let start = Instant::now();
        while !condition() {
            assert!(start.elapsed() < Duration::from_secs(5), "{what}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn knows_when_the_shell_is_busy_and_where_it_is() {
        let dir = std::env::temp_dir();
        let bash = tty::Shell::new(
            "/bin/bash".to_owned(),
            vec![
                "--norc".to_owned(),
                "--noprofile".to_owned(),
                "-i".to_owned(),
            ],
        );
        let mut session =
            Session::start_shell(&dir, SIZE, &egui::Context::default(), Some(bash)).unwrap();
        // Comme l'application à chaque image : `poll` voit l'invite arriver.
        wait_for("au repos au départ", || {
            session.poll() && session.shell_is_idle()
        });
        assert_eq!(session.shell_directory().as_deref(), Some(dir.as_path()));

        assert!(!session.is_busy());
        assert_eq!(session.foreground_program(), None);

        session.write(b"sleep 1\r".to_vec());
        wait_for("occupé pendant sleep", || !session.shell_is_idle());
        assert!(session.is_busy());
        assert_eq!(session.foreground_program().as_deref(), Some("sleep"));
        wait_for("de nouveau au repos", || session.shell_is_idle());
        assert!(!session.is_busy());

        session.write(b"cd /\r".to_vec());
        wait_for("dans /", || {
            session.shell_directory().as_deref() == Some(Path::new("/"))
        });

        session.write(b"exit\r".to_vec());
        wait_for("arrêté", || !session.poll());
    }
}
