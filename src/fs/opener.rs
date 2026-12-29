//! Ouverture d'un fichier avec l'application par défaut du bureau, ou avec
//! une application choisie (« Ouvrir avec »).

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::apps::associations::find_program;
use crate::apps::{DesktopApp, exec};

/// Un programme à lancer plutôt qu'à ouvrir : marqué comme exécutable
/// (`mode`, bits Unix) **et** binaire ELF ou script commençant par `#!`.
/// Le seul bit d'exécution ne suffit pas : sur une clé FAT ou NTFS, tous
/// les fichiers l'ont, photos comprises. Lit les quatre premiers octets.
pub fn is_program(path: &Path, mode: u32) -> bool {
    use std::io::Read;
    if mode & 0o111 == 0 {
        return false;
    }
    let mut head = [0u8; 4];
    let read = std::fs::File::open(path).and_then(|mut file| file.read(&mut head));
    let head = &head[..read.unwrap_or(0)];
    head.starts_with(b"\x7fELF") || head.starts_with(b"#!")
}

/// Lance le programme `path` à part, depuis son dossier, sans shell ni
/// terminal : il ne garde rien de Wasabi (entrée et sorties vides).
pub fn run_program(path: &Path) -> io::Result<()> {
    spawn(&[path.into()], path.parent())
}

/// Lance une autre instance de Wasabi (le même exécutable), ouverte sur
/// `folder` : une fenêtre de plus, indépendante de celle-ci.
pub fn open_new_window(folder: &Path) -> io::Result<()> {
    let program = own_program(&std::env::current_exe()?);
    spawn(&[program.into(), folder.into()], Some(folder))
}

/// Le fichier de Wasabi, lancé depuis `exe` : l'AppImage s'il en vient.
pub fn own_program(exe: &Path) -> PathBuf {
    appimage_file(
        exe,
        std::env::var_os("APPDIR").as_deref(),
        std::env::var_os("APPIMAGE").as_deref(),
    )
}

/// Le programme à relancer : dans une AppImage, le fichier `.AppImage`
/// (`$APPIMAGE`) plutôt que `exe`, pris dans son montage temporaire
/// (`$APPDIR`), qui disparaît à la fermeture de la première fenêtre.
/// Seulement si `exe` est bien dans `$APPDIR` : ces variables passent aussi
/// aux programmes lancés depuis le terminal intégré.
fn appimage_file(
    exe: &Path,
    appdir: Option<&std::ffi::OsStr>,
    appimage: Option<&std::ffi::OsStr>,
) -> PathBuf {
    match (appdir, appimage) {
        (Some(dir), Some(file)) if !dir.is_empty() && exe.starts_with(dir) => file.into(),
        _ => exe.to_path_buf(),
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_window_reopens_the_appimage_file() {
        let exe = Path::new("/tmp/.mount_wasabiX/usr/bin/wasabi");
        let dir = Some(std::ffi::OsStr::new("/tmp/.mount_wasabiX"));
        let file = Some(std::ffi::OsStr::new("/home/u/wasabi.AppImage"));
        assert_eq!(
            appimage_file(exe, dir, file),
            Path::new("/home/u/wasabi.AppImage")
        );
        // Variables héritées par un Wasabi lancé depuis le terminal intégré.
        let other = Path::new("/home/u/dev/wasabi/target/debug/wasabi");
        assert_eq!(appimage_file(other, dir, file), other);
        assert_eq!(appimage_file(exe, None, None), exe);
    }

    #[test]
    fn programs_are_executable_elf_files_or_scripts() {
        let dir = std::env::temp_dir().join(format!("wasabi-program-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = |name: &str, content: &[u8]| {
            let path = dir.join(name);
            std::fs::write(&path, content).unwrap();
            path
        };
        let script = file("script", b"#!/bin/sh\necho\n");
        let binary = file("binaire", b"\x7fELF\x02\x01");
        let photo = file("photo.jpg", b"\xff\xd8\xff\xe0");
        let empty = file("vide", b"");
        assert!(is_program(&script, 0o755));
        assert!(is_program(&binary, 0o700));
        assert!(!is_program(&script, 0o644));
        // Clé FAT : tout est exécutable, rien n'est lancé pour autant.
        assert!(!is_program(&photo, 0o777));
        assert!(!is_program(&empty, 0o777));
        assert!(!is_program(&dir.join("absent"), 0o755));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
