//! Programmes externes lancés hors du fil de l'interface, bornés dans le
//! temps (`git`, `symfony`).

use std::io::Read;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

/// Résultat d'une commande terminée à temps.
pub struct Captured {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Comme `Command::output`, mais abandonne et tue le processus après
/// `deadline`. `Err` : le programme n'a pas pu être lancé (absent…) ;
/// `Ok(None)` : il a dépassé le délai.
pub fn capture_within(
    mut command: Command,
    deadline: Duration,
) -> std::io::Result<Option<Captured>> {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    // Lus à part : un tuyau plein bloquerait le programme avant sa fin.
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());
    let end = Instant::now() + deadline;
    let Some(status) = wait_until(&mut child, end) else {
        return Ok(None);
    };
    // Un démon lancé par la commande peut garder les tuyaux ouverts : on
    // n'attend la fin de la lecture qu'un court moment.
    let remaining = end.saturating_duration_since(Instant::now());
    let grace = remaining.clamp(Duration::from_millis(100), Duration::from_secs(1));
    let read = |receiver: Receiver<Vec<u8>>| receiver.recv_timeout(grace).ok();
    match (read(stdout), read(stderr)) {
        (Some(stdout), Some(stderr)) => Ok(Some(Captured {
            status,
            stdout,
            stderr,
        })),
        _ => Ok(None),
    }
}

fn drain(pipe: Option<impl Read + Send + 'static>) -> Receiver<Vec<u8>> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buffer = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut buffer);
        }
        let _ = sender.send(buffer);
    });
    receiver
}

/// Attend la fin du processus, ou le tue à `end`.
fn wait_until(child: &mut Child, end: Instant) -> Option<ExitStatus> {
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_a_command_that_hangs() {
        let started = Instant::now();
        let mut sleeper = Command::new("sleep");
        sleeper.arg("5");
        let result = capture_within(sleeper, Duration::from_millis(200)).unwrap();
        assert!(result.is_none());
        assert!(started.elapsed() < Duration::from_secs(2));

        let mut echo = Command::new("sh");
        echo.args(["-c", "echo ok; echo ko >&2"]);
        let out = capture_within(echo, Duration::from_secs(5))
            .unwrap()
            .unwrap();
        assert!(out.status.success());
        assert_eq!(out.stdout, b"ok\n");
        assert_eq!(out.stderr, b"ko\n");
    }

    #[test]
    fn does_not_wait_for_a_daemon_holding_the_pipe() {
        let started = Instant::now();
        let mut daemon = Command::new("sh");
        daemon.args(["-c", "sleep 5 & echo started"]);
        let out = capture_within(daemon, Duration::from_secs(10)).unwrap();
        // La sortie n'est pas finie (le démon la garde) : abandon rapide.
        assert!(out.is_none());
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn reports_a_missing_program() {
        let missing = Command::new("wasabi-programme-qui-n-existe-pas");
        assert!(capture_within(missing, Duration::from_secs(1)).is_err());
    }
}
