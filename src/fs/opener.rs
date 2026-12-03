//! Ouverture d'un fichier avec l'application par défaut du bureau, ou avec
//! une application choisie (« Ouvrir avec »).

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::apps::associations::find_program;
use crate::apps::{DesktopApp, exec};

pub fn open_with_default_app(path: &Path) -> io::Result<()> {
    spawn(&["xdg-open".into(), path.into()], None)
}

/// Ouvre une adresse web dans le navigateur du bureau. Seuls `http`,
/// `https` et `mailto` sont acceptés : `xdg-open` ouvrirait aussi un fichier.
pub fn open_url(url: &str) -> io::Result<()> {
    if !["http://", "https://", "mailto:"]
        .iter()
        .any(|scheme| url.starts_with(scheme))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "adresse non web",
        ));
    }
    spawn(&["xdg-open".into(), url.into()], None)
}

/// Lance `app` sur `files` (une ou plusieurs commandes selon sa ligne
/// `Exec`), dans un terminal si elle en demande un.
pub fn open_with(app: &DesktopApp, files: &[PathBuf]) -> io::Result<()> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "ligne Exec invalide");
    let commands = exec::commands(app, files).ok_or_else(invalid)?;
    let prefix = if app.terminal {
        terminal().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "aucun émulateur de terminal trouvé",
            )
        })?
    } else {
        Vec::new()
    };
    for command in commands {
        let full: Vec<OsString> = prefix.iter().cloned().chain(command).collect();
        spawn(&full, app.working_dir.as_deref())?;
    }
    Ok(())
}

/// Lance l'éditeur graphique de l'utilisateur (`command`, réglage des
/// préférences, découpé comme une ligne `Exec`, sans shell) sur `files`,
/// depuis `folder`.
pub fn open_in_editor(command: &str, folder: &Path, files: &[PathBuf]) -> io::Result<()> {
    let words = exec::split(command)
        .filter(|words| !words.is_empty())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "commande invalide"))?;
    let full: Vec<OsString> = words
        .into_iter()
        .map(OsString::from)
        .chain(files.iter().map(OsString::from))
        .collect();
    spawn(&full, Some(folder))
}

/// Nombre de programmes lancés pour ouvrir `count` fichiers avec `app`.
pub fn launch_count(app: &DesktopApp, count: usize) -> usize {
    let files: Vec<PathBuf> = (0..count).map(|i| PathBuf::from(format!("/{i}"))).collect();
    exec::commands(app, &files).map_or(0, |c| c.len())
}

/// Début de commande qui lance un programme dans un terminal.
fn terminal() -> Option<Vec<OsString>> {
    const KNOWN: &[&[&str]] = &[
        &["xdg-terminal-exec"],
        &["x-terminal-emulator", "-e"],
        &["xfce4-terminal", "-x"],
        &["gnome-terminal", "--"],
        &["konsole", "-e"],
        &["xterm", "-e"],
    ];
    KNOWN.iter().find_map(|command| {
        let program = find_program(command[0])?;
        let rest = command[1..].iter().map(OsString::from);
        Some(
            std::iter::once(program.into_os_string())
                .chain(rest)
                .collect(),
        )
    })
}

fn spawn(command: &[OsString], dir: Option<&Path>) -> io::Result<()> {
    let (program, args) = command
        .split_first()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "commande vide"))?;
    let mut builder = Command::new(program);
    builder
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(dir) = dir.filter(|d| d.is_dir()) {
        builder.current_dir(dir);
    }
    let mut child = builder.spawn()?;
    // Récupère le processus pour éviter les zombies, sans bloquer l'interface.
    std::thread::spawn(move || child.wait());
    Ok(())
}
