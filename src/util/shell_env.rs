//! Environnement du shell de l'utilisateur, pour les outils lancés hors du
//! terminal (`yarn`, `symfony`). Lancé depuis le menu des applications,
//! Wasabi n'a que l'environnement de la session : les ajouts au `PATH` faits
//! dans `~/.zshrc` ou `~/.bashrc` (nvm, `~/.symfony5/bin`…) y manquent.
//!
//! Le shell (`$SHELL`) est lancé une fois, en connexion et interactif comme
//! dans un terminal, et affiche son environnement ; le résultat sert jusqu'à
//! la fermeture de Wasabi. Bloquant : seulement depuis un fil d'arrière-plan.

use std::ffi::OsString;
use std::os::unix::ffi::OsStrExt;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::Duration;

use super::process;

/// Un `.zshrc` chargé (oh-my-zsh, nvm) peut prendre quelques secondes.
const DEADLINE: Duration = Duration::from_secs(15);
/// Précède l'environnement : ce que les fichiers du shell affichent avant
/// est ignoré.
const MARKER: &[u8] = b"__WASABI_ENV__\n";
/// Propres au shell qui a lu l'environnement, pas à transmettre.
const SKIPPED: [&str; 4] = ["PWD", "OLDPWD", "SHLVL", "_"];

type Vars = Vec<(OsString, OsString)>;

static ENV: OnceLock<Option<Vars>> = OnceLock::new();

/// Donne à `command` l'environnement du shell de l'utilisateur (par-dessus
/// celui de Wasabi). Sans shell lisible, `command` garde celui de Wasabi.
pub fn apply(command: &mut Command) {
    if let Some(vars) = ENV.get_or_init(read) {
        command.envs(vars.iter().map(|(k, v)| (k, v)));
    }
}

fn read() -> Option<Vars> {
    let shell = std::env::var_os("SHELL")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/bin/sh".into());
    let mut command = Command::new(shell);
    command
        .args([
            "-l",
            "-i",
            "-c",
            "printf '\\n__WASABI_ENV__\\n'; exec env -0",
        ])
        .stdin(Stdio::null());
    if let Some(home) = crate::fs::path::home_dir() {
        command.current_dir(home);
    }
    let out = process::capture_within(command, DEADLINE).ok()??;
    parse(&out.stdout)
}

/// Variables écrites par `env -0` après le marqueur.
fn parse(output: &[u8]) -> Option<Vars> {
    let start = output.windows(MARKER.len()).rposition(|w| w == MARKER)? + MARKER.len();
    let vars: Vars = output[start..]
        .split(|&b| b == 0)
        .filter_map(|entry| {
            let equal = entry.iter().position(|&b| b == b'=')?;
            let (name, value) = (&entry[..equal], &entry[equal + 1..]);
            let name = std::ffi::OsStr::from_bytes(name);
            if name.is_empty() || SKIPPED.iter().any(|s| name == *s) {
                return None;
            }
            Some((
                name.to_owned(),
                std::ffi::OsStr::from_bytes(value).to_owned(),
            ))
        })
        .collect();
    vars.iter().any(|(k, _)| k == "PATH").then_some(vars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_follows_the_marker() {
        let output = b"Bienvenue !\n__WASABI_ENV__\nPATH=/n/bin:/usr/bin\0\
                       NVM_DIR=/n\0A=b=c\0PWD=/home/a\0SHLVL=2\0";
        let vars = parse(output).unwrap();
        let get = |name: &str| {
            vars.iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.to_str().unwrap())
        };
        assert_eq!(get("PATH"), Some("/n/bin:/usr/bin"));
        assert_eq!(get("NVM_DIR"), Some("/n"));
        assert_eq!(get("A"), Some("b=c"));
        assert_eq!(get("PWD"), None);
        assert_eq!(get("SHLVL"), None);
    }

    #[test]
    fn needs_the_marker_and_a_path() {
        assert!(parse(b"PATH=/usr/bin\0").is_none());
        assert!(parse(b"\n__WASABI_ENV__\nHOME=/home/a\0").is_none());
    }
}
