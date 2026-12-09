//! Lancement de `git` dans un dossier dont on ne fait pas confiance au contenu.
//!
//! La configuration d'un dépôt peut désigner des programmes à lancer
//! (`core.fsmonitor`, filtres, diff externe, transport…). Parcourir un dossier
//! téléchargé ne doit rien exécuter : tout cela est neutralisé ici.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::Duration;

use crate::util::process;

/// Au-delà, `git` est arrêté : un dépôt piégé (inclusion d'un tube nommé…)
/// ou démesuré ne doit pas bloquer l'état Git pour toute la session.
const DEADLINE: Duration = Duration::from_secs(15);

/// Racine du dépôt qui contient `directory`, s'il y en a un. Aucun programme
/// n'est lancé : on cherche seulement un `.git` en remontant.
pub fn find_root(directory: &Path) -> Option<PathBuf> {
    let real = std::fs::canonicalize(directory).ok()?;
    // Le contenu de `.git` n'est pas un espace de travail.
    if real.components().any(|c| c.as_os_str() == ".git") {
        return None;
    }
    real.ancestors()
        .find(|a| a.join(".git").exists())
        .map(Path::to_path_buf)
}

pub struct Git {
    directory: PathBuf,
    overrides: Vec<String>,
}

impl Git {
    pub fn in_directory(directory: &Path) -> Option<Self> {
        let mut git = Self {
            directory: directory.to_path_buf(),
            overrides: [
                "core.fsmonitor=false",
                "core.hooksPath=/dev/null",
                "core.untrackedCache=false",
                "safe.bareRepository=explicit",
                "log.showSignature=false",
            ]
            .map(str::to_owned)
            .to_vec(),
        };
        git.disable_repository_filters()?;
        Some(git)
    }

    /// Neutralise les filtres définis par le dépôt lui-même. Ceux de
    /// l'utilisateur (git-lfs…) restent actifs. `None` si on ne peut pas s'en
    /// assurer : mieux vaut alors ne rien afficher.
    fn disable_repository_filters(&mut self) -> Option<()> {
        let mut command = self.command();
        command
            .args(["config", "--show-scope", "--name-only", "-z"])
            .args(["--get-regexp", "^filter\\."]);
        let (status, stdout) = output_within(command, DEADLINE)?;
        // 1 : aucune clé ne correspond.
        if !matches!(status.code(), Some(0 | 1)) {
            return None;
        }
        let mut fields = stdout.split(|&b| b == 0);
        while let (Some(scope), Some(key)) = (fields.next(), fields.next()) {
            if scope != b"local" && scope != b"worktree" {
                continue;
            }
            let key = std::str::from_utf8(key).ok()?;
            let (filter, _) = key.rsplit_once('.')?;
            // `-c` coupe au premier « = » : un tel nom échapperait au blocage.
            if filter.contains('=') {
                return None;
            }
            for setting in ["clean=", "smudge=", "process=", "required=false"] {
                self.overrides.push(format!("{filter}.{setting}"));
            }
        }
        Some(())
    }

    fn command(&self) -> Command {
        let mut command = Command::new("git");
        command.arg("-C").arg(&self.directory).args([
            "--no-pager",
            "--no-optional-locks",
            "--literal-pathspecs",
        ]);
        for setting in &self.overrides {
            command.arg("-c").arg(setting);
        }
        // Toutes les variables de Git : `GIT_DIR` changerait de dépôt,
        // `GIT_CONFIG` ferait lire un autre fichier au seul `git config` (le
        // repérage des filtres ci-dessus ne verrait plus ceux du dépôt), etc.
        for (variable, _) in std::env::vars_os() {
            if variable.as_bytes().starts_with(b"GIT_") {
                command.env_remove(variable);
            }
        }
        command
            // Aucun transport : un clone partiel n'ira rien chercher.
            .env("GIT_ALLOW_PROTOCOL", "")
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(Stdio::null());
        command
    }

    /// Sortie standard de la commande, si elle réussit.
    pub fn run<I, S>(&self, arguments: I) -> Option<Vec<u8>>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let mut command = self.command();
        command.args(arguments);
        let (status, stdout) = output_within(command, DEADLINE)?;
        status.success().then_some(stdout)
    }

    /// Comme `run`, pour une commande que l'utilisateur a demandée : en
    /// cas d'échec, le message de `git` à lui montrer.
    pub fn try_run<I, S>(&self, arguments: I) -> Result<Vec<u8>, String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let mut command = self.command();
        command.args(arguments);
        match process::capture_within(command, DEADLINE) {
            Err(error) => Err(format!("Git n'a pas pu être lancé : {error}")),
            Ok(None) => Err("Git n'a pas répondu à temps.".to_owned()),
            Ok(Some(captured)) if captured.status.success() => Ok(captured.stdout),
            Ok(Some(captured)) => {
                let message = String::from_utf8_lossy(&captured.stderr).trim().to_owned();
                Err(if message.is_empty() {
                    format!("Git a échoué ({}).", captured.status)
                } else {
                    message
                })
            }
        }
    }
}

/// Code de sortie et sortie standard ; `None` si `git` n'a pas pu être
/// lancé ou a dépassé `deadline`.
fn output_within(command: Command, deadline: Duration) -> Option<(ExitStatus, Vec<u8>)> {
    let captured = process::capture_within(command, deadline).ok()??;
    Some((captured.status, captured.stdout))
}
