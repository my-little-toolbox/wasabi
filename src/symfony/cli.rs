//! Appels à la CLI `symfony` : état, démarrage et arrêt des démons. Toujours
//! depuis un fil d'arrière-plan.
//!
//! Le serveur démarre avec `--daemon` et le proxy en arrière-plan (son mode
//! par défaut) : la commande rend la main une fois le démon lancé, qui
//! survit à Wasabi. L'état se lit ensuite par `server:status` et
//! `proxy:status`.

use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use super::pid_file;
use crate::model::symfony::{Daemon, DaemonState};
use crate::util::process::{self, Captured};
use crate::util::shell_env;

/// Lire un état est rapide ; au-delà, on renonce jusqu'au prochain tour.
const STATUS_DEADLINE: Duration = Duration::from_secs(10);
/// Démarrer le serveur peut lancer PHP-FPM et des « workers ».
const RUN_DEADLINE: Duration = Duration::from_secs(90);

/// État d'un démon, lu par `symfony <démon>:status`.
pub fn status(daemon: Daemon, project: &Path) -> DaemonState {
    let verb = match daemon {
        Daemon::Server => "server:status",
        Daemon::Proxy => "proxy:status",
    };
    if daemon == Daemon::Proxy {
        pid_file::clear_stale_proxy();
    }
    match process::capture_within(command_with_env(verb, project), STATUS_DEADLINE) {
        Err(_) => DaemonState::Missing,
        Ok(None) => DaemonState::Unknown,
        Ok(Some(out)) => match parse_status(&String::from_utf8_lossy(&out.stdout), daemon) {
            Some(true) => DaemonState::Running,
            Some(false) => DaemonState::Stopped,
            None => DaemonState::Unknown,
        },
    }
}

/// Démarre ou arrête un démon ; `Err` : message à montrer.
pub fn run(daemon: Daemon, start: bool, project: &Path) -> Result<(), String> {
    let verb = match (daemon, start) {
        (Daemon::Server, true) => "server:start",
        (Daemon::Server, false) => "server:stop",
        (Daemon::Proxy, true) => "proxy:start",
        (Daemon::Proxy, false) => "proxy:stop",
    };
    // Un numéro repris par un autre processus : `proxy:stop` le tuerait.
    if daemon == Daemon::Proxy {
        pid_file::clear_stale_proxy();
    }
    let mut command = command_with_env(verb, project);
    if daemon == Daemon::Server && start {
        command.arg("--daemon");
    }
    let failure = match (daemon, start) {
        (Daemon::Server, true) => "Le serveur Symfony n'a pas pu démarrer",
        (Daemon::Server, false) => "Le serveur Symfony n'a pas pu s'arrêter",
        (Daemon::Proxy, true) => "Le proxy Symfony n'a pas pu démarrer",
        (Daemon::Proxy, false) => "Le proxy Symfony n'a pas pu s'arrêter",
    };
    match process::capture_within(command, RUN_DEADLINE) {
        Err(error) => Err(format!(
            "{failure} : la commande « symfony » est introuvable ({error})."
        )),
        // Sortie gardée par le démon, ou délai dépassé : l'état relu dira
        // ce qu'il en est.
        Ok(None) => Ok(()),
        Ok(Some(out)) if out.status.success() => Ok(()),
        Ok(Some(out)) => Err(match message(&out) {
            text if text.is_empty() => format!("{failure}."),
            text => format!("{failure} :\n{text}"),
        }),
    }
}

/// `command`, avec l'environnement du shell de l'utilisateur (`PATH` de son
/// `.zshrc`…).
fn command_with_env(verb: &str, project: &Path) -> Command {
    let mut command = command(verb, project);
    shell_env::apply(&mut command);
    command
}

/// `symfony <verbe>` pour le projet, sans couleurs ni clavier.
fn command(verb: &str, project: &Path) -> Command {
    let mut command = Command::new("symfony");
    command
        .arg(verb)
        .arg("--no-ansi")
        .current_dir(project)
        .stdin(Stdio::null());
    // Le proxy est commun à toute la session : pas de `--dir`.
    if verb.starts_with("server:") {
        let mut dir = OsString::from("--dir=");
        dir.push(project);
        command.arg(dir);
    }
    command
}

/// `Some(true)` si la sortie de `<démon>:status` annonce un démon à
/// l'écoute, `Some(false)` s'il est arrêté, `None` si on ne la comprend pas.
pub fn parse_status(text: &str, daemon: Daemon) -> Option<bool> {
    let header = match daemon {
        Daemon::Server => "Local Web Server",
        Daemon::Proxy => "Local Proxy Server",
    };
    let mut lines = text.lines().map(str::trim);
    lines.find(|line| *line == header)?;
    let state = lines.find(|line| !line.is_empty())?.to_ascii_lowercase();
    if state.starts_with("listening on") {
        Some(true)
    } else if state.contains("not running") {
        Some(false)
    } else {
        None
    }
}

/// Texte des encadrés de la CLI (`[ERROR] …`), lignes vides et marges ôtées.
fn message(out: &Captured) -> String {
    let stderr = String::from_utf8_lossy(&out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);
    stderr
        .lines()
        .chain(stdout.lines())
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_server_status() {
        let running = "Local Web Server\n    Listening on https://127.0.0.1:8000\n    \
                       The Web server is using PHP FPM 8.5.13\n\nLocal Domains\n\nWorkers\n";
        assert_eq!(parse_status(running, Daemon::Server), Some(true));
        let stopped = "Local Web Server\n    Not Running\n\nWorkers\n    No Workers\n";
        assert_eq!(parse_status(stopped, Daemon::Server), Some(false));
        assert_eq!(parse_status(stopped, Daemon::Proxy), None);
        assert_eq!(parse_status("", Daemon::Server), None);
        assert_eq!(
            parse_status("Local Web Server\n  ???\n", Daemon::Server),
            None
        );
    }

    #[test]
    fn reads_the_proxy_status() {
        let running = "Local Proxy Server\n    Listening on http://127.0.0.1:7080\n\n\
                       Configured Web Servers\n+---+\n| ~/a | Not running |\n";
        assert_eq!(parse_status(running, Daemon::Proxy), Some(true));
        let stopped = "Local Proxy Server\n    Not Running\n";
        assert_eq!(parse_status(stopped, Daemon::Proxy), Some(false));
    }

    #[test]
    fn only_the_server_is_tied_to_the_project() {
        let args = |verb| {
            let command = command(verb, Path::new("/srv/app"));
            command
                .get_args()
                .map(|a| a.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            args("server:status"),
            ["server:status", "--no-ansi", "--dir=/srv/app"]
        );
        assert_eq!(args("proxy:status"), ["proxy:status", "--no-ansi"]);
    }
}
