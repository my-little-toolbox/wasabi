//! Un `yarn <script>` lancé par Wasabi dans son propre groupe de processus :
//! l'arrêter arrête aussi ce qu'il a lancé (node, webpack…). Fonctions
//! bloquantes, appelées par un fil à part.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal, kill_process_group};

/// Après la demande d'arrêt (SIGTERM), délai avant SIGKILL.
const KILL_DELAY: Duration = Duration::from_secs(3);
/// Au plus, attente de la fin du script précédent avant d'en lancer un autre.
const PREVIOUS_DEADLINE: Duration = Duration::from_secs(10);
/// Intervalle entre deux regards sur le processus.
const TICK: Duration = Duration::from_millis(50);
/// Dernières lignes de la sortie gardées pour signaler un échec.
const TAIL_LINES: usize = 15;
const LINE_CHARS: usize = 300;

/// Commandes d'un script en cours, partagées entre le fil qui l'attend et
/// l'interface.
#[derive(Default)]
pub struct Control {
    /// Groupe de processus tant que son chef n'a pas été recueilli. On ne
    /// signale que sous ce verrou : jamais un numéro déjà rendu au système.
    group: Mutex<Option<Pid>>,
    stopped: AtomicBool,
    finished: AtomicBool,
}

impl Control {
    /// Demande l'arrêt (SIGTERM au groupe, SIGKILL s'il traîne). Ne bloque
    /// pas.
    pub fn stop(&self) {
        let group = lock(&self.group);
        self.stopped.store(true, Ordering::SeqCst);
        if let Some(pid) = *group {
            let _ = kill_process_group(pid, Signal::TERM);
        }
    }

    pub fn is_finished(&self) -> bool {
        self.finished.load(Ordering::SeqCst)
    }

    /// Attend (borné) la fin d'un script arrêté avant d'en lancer un autre.
    pub fn wait_finished(&self) {
        let end = Instant::now() + PREVIOUS_DEADLINE;
        while !self.is_finished() && Instant::now() < end {
            std::thread::sleep(TICK);
        }
    }
}

/// Fin d'un script.
#[derive(Debug)]
pub enum Ended {
    /// Le programme n'a pas pu être lancé (absent…).
    NotStarted(std::io::Error),
    /// Arrêté à la demande.
    Stopped,
    /// Terminé de lui-même ; dernières lignes de sa sortie.
    Exited { status: ExitStatus, tail: String },
}

/// Lance `command` dans un nouveau groupe de processus, sortie lue à part,
/// et attend sa fin ou son arrêt par `control`.
pub fn run(mut command: Command, control: &Control) -> Ended {
    let ended = run_inner(&mut command, control);
    drop(command);
    control.finished.store(true, Ordering::SeqCst);
    ended
}

fn run_inner(command: &mut Command, control: &Control) -> Ended {
    let (reader, writer) = match std::io::pipe() {
        Ok(pipe) => pipe,
        Err(error) => return Ended::NotStarted(error),
    };
    let stderr = match writer.try_clone() {
        Ok(stderr) => stderr,
        Err(error) => return Ended::NotStarted(error),
    };
    command
        .stdin(Stdio::null())
        .stdout(writer)
        .stderr(stderr)
        .process_group(0);

    let mut child = {
        let mut group = lock(&control.group);
        if control.stopped.load(Ordering::SeqCst) {
            return Ended::Stopped;
        }
        let child = match command.spawn() {
            Ok(child) => child,
            Err(error) => return Ended::NotStarted(error),
        };
        *group = Pid::from_raw(child.id() as i32);
        child
    };
    // Les bouts d'écriture du tuyau restés dans `command` : sans les fermer,
    // la lecture n'aurait jamais de fin.
    command.stdout(Stdio::null()).stderr(Stdio::null());

    let tail = Arc::new(Mutex::new(VecDeque::new()));
    {
        let tail = Arc::clone(&tail);
        std::thread::spawn(move || read_tail(reader, &tail));
    }

    let mut stop_asked: Option<Instant> = None;
    let status = loop {
        {
            let mut group = lock(&control.group);
            match child.try_wait() {
                Ok(Some(status)) => {
                    *group = None;
                    break Some(status);
                }
                Ok(None) => {}
                Err(_) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    *group = None;
                    break None;
                }
            }
            if control.stopped.load(Ordering::SeqCst) {
                let asked = *stop_asked.get_or_insert_with(Instant::now);
                if asked.elapsed() >= KILL_DELAY
                    && let Some(pid) = *group
                {
                    let _ = kill_process_group(pid, Signal::KILL);
                }
            }
        }
        std::thread::sleep(TICK);
    };
    if control.stopped.load(Ordering::SeqCst) {
        return Ended::Stopped;
    }
    // Laisse arriver les dernières lignes.
    std::thread::sleep(TICK * 2);
    let tail = lock(&tail).iter().cloned().collect::<Vec<_>>().join("\n");
    match status {
        Some(status) => Ended::Exited { status, tail },
        None => Ended::Stopped,
    }
}

/// Garde les dernières lignes non vides de la sortie, sans séquences de
/// couleur ; une ligne réécrite par `\r` (barre de progression) ne garde que
/// sa dernière version.
fn read_tail(reader: std::io::PipeReader, tail: &Mutex<VecDeque<String>>) {
    let mut reader = BufReader::new(reader);
    let mut line = Vec::new();
    while matches!(reader.read_until(b'\n', &mut line), Ok(n) if n > 0) {
        let text = String::from_utf8_lossy(&line);
        let text = text.trim_end_matches(['\n', '\r']);
        let text = text.rsplit('\r').next().unwrap_or_default();
        let text = strip_escapes(text);
        let text = text.trim_end();
        if !text.is_empty() {
            let mut tail = lock(tail);
            if tail.len() == TAIL_LINES {
                tail.pop_front();
            }
            tail.push_back(text.chars().take(LINE_CHARS).collect());
        }
        line.clear();
    }
}

/// Retire les séquences `ESC [ … lettre` (couleurs, effacements).
fn strip_escapes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
        } else if chars.next() == Some('[') {
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        }
    }
    out
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        command
    }

    #[test]
    fn keeps_the_end_of_the_output() {
        let control = Control::default();
        let script = "for i in $(seq 1 30); do echo ligne $i; done; \
                      printf '\\033[31mrouge\\033[0m\\n' >&2; \
                      printf '10%%\\r50%%\\r100%%\\n'; exit 3";
        let Ended::Exited { status, tail } = run(sh(script), &control) else {
            panic!("le script devait se terminer");
        };
        assert_eq!(status.code(), Some(3));
        let lines: Vec<&str> = tail.lines().collect();
        assert_eq!(lines.len(), TAIL_LINES);
        assert_eq!(lines[TAIL_LINES - 3], "ligne 30");
        assert_eq!(lines[TAIL_LINES - 2], "rouge");
        assert_eq!(lines[TAIL_LINES - 1], "100%");
        assert!(control.is_finished());
    }

    #[test]
    fn stop_ends_the_whole_group() {
        let control = Arc::new(Control::default());
        let marker = std::env::temp_dir().join(format!("wasabi-yarn-job-{}", std::process::id()));
        let _ = std::fs::remove_file(&marker);
        // Un petit-enfant qui écrirait le témoin s'il survivait à l'arrêt.
        let script = format!("(sleep 1; touch '{}') & sleep 30", marker.display());
        let runner = {
            let control = Arc::clone(&control);
            std::thread::spawn(move || run(sh(&script), &control))
        };
        while lock(&control.group).is_none() {
            std::thread::sleep(TICK);
        }
        let started = Instant::now();
        control.stop();
        assert!(matches!(runner.join().unwrap(), Ended::Stopped));
        assert!(started.elapsed() < Duration::from_secs(2));
        std::thread::sleep(Duration::from_millis(1500));
        assert!(!marker.exists(), "le petit-enfant a survécu");
    }

    #[test]
    fn a_stop_before_the_start_launches_nothing() {
        let control = Control::default();
        control.stop();
        assert!(matches!(run(sh("exit 0"), &control), Ended::Stopped));
        assert!(control.is_finished());
    }

    #[test]
    fn reports_a_missing_program() {
        let control = Control::default();
        let command = Command::new("wasabi-programme-qui-n-existe-pas");
        assert!(matches!(run(command, &control), Ended::NotStarted(_)));
    }

    #[test]
    fn strips_colors() {
        assert_eq!(strip_escapes("\u{1b}[1;32mok\u{1b}[0m !"), "ok !");
    }
}
