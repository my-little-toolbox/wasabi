//! Texte du lanceur `wasabi.desktop` d'une AppImage : celui d'`install.sh`,
//! avec le chemin de l'AppImage et une marque qui dit que Wasabi le gère.

use std::io;
use std::path::{Path, PathBuf};

use crate::apps::{desktop_entry, exec};

const TEMPLATE: &str = include_str!("../../packaging/linux/wasabi.desktop");
/// Lanceur créé par Wasabi, qui peut donc le corriger et le retirer.
const MARK: &str = "X-Wasabi-AppImage=true";

/// Lanceur de `appimage`.
pub fn text(appimage: &Path) -> io::Result<String> {
    let mut text = String::new();
    for line in TEMPLATE.lines().filter(|line| !line.starts_with('#')) {
        text += line;
        text.push('\n');
    }
    text += MARK;
    text.push('\n');
    with_program(&text, None, appimage)
}

/// Le même lanceur, pour une AppImage déplacée : les autres lignes, et les
/// options ajoutées à `Exec`, sont gardées.
pub fn moved(text: &str, appimage: &Path) -> io::Result<String> {
    with_program(text, program(text).as_deref(), appimage)
}

fn with_program(text: &str, former: Option<&str>, appimage: &Path) -> io::Result<String> {
    let path = appimage
        .to_str()
        .filter(|path| !path.chars().any(char::is_control))
        .ok_or_else(|| {
            io::Error::other(format!(
                "le chemin {} ne peut pas s'écrire dans un lanceur",
                appimage.display()
            ))
        })?;
    let new = quoted(path);
    let mut out = String::new();
    for line in text.lines() {
        if line.starts_with("TryExec=") {
            out += &format!("TryExec={}", path.replace('\\', "\\\\"));
        } else if let Some(command) = line.strip_prefix("Exec=") {
            let kept = former.and_then(|former| {
                let options = command.strip_prefix(&quoted(former))?;
                Some(format!("Exec={new}{options}"))
            });
            out += &kept.unwrap_or_else(|| format!("Exec={new} %f"));
        } else {
            out += line;
        }
        out.push('\n');
    }
    Ok(out)
}

/// Argument entre guillemets d'une ligne `Exec` : échappé comme argument,
/// puis comme chaîne.
fn quoted(path: &str) -> String {
    let mut argument = String::from("\"");
    for c in path.chars() {
        match c {
            '"' | '`' | '$' | '\\' => argument.extend(['\\', c]),
            '%' => argument.push_str("%%"),
            _ => argument.push(c),
        }
    }
    argument.push('"');
    argument.replace('\\', "\\\\")
}

pub fn is_ours(text: &str) -> bool {
    text.lines().any(|line| line.trim() == MARK)
}

/// Programme que lance ce lanceur (premier mot d'`Exec`).
pub fn program(text: &str) -> Option<String> {
    let command = text.lines().find_map(|line| line.strip_prefix("Exec="))?;
    let arguments = exec::split(&desktop_entry::unescape(command))?;
    Some(arguments.first()?.replace("%%", "%"))
}

/// Le programme est un fichier qui n'existe plus. Un nom cherché dans
/// `$PATH`, ou un dossier illisible, ne permettent pas de le dire.
pub fn is_gone(program: &str) -> bool {
    let path = PathBuf::from(program);
    path.is_absolute() && matches!(path.try_exists(), Ok(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launches_the_appimage_whatever_its_path() {
        for path in [
            "/home/u/wasabi.AppImage",
            "/home/u/Mes applis/100% \"$HOME\" `x` \\ é.AppImage",
        ] {
            let text = text(Path::new(path)).unwrap();
            assert_eq!(program(&text).as_deref(), Some(path), "{text}");
            assert!(is_ours(&text));
            let context = desktop_entry::Context {
                locales: Vec::new(),
                desktops: Vec::new(),
            };
            let id = "wasabi.desktop";
            let parsed = desktop_entry::parse(id, Path::new(id), &text, &context, |p| p == path);
            let desktop_entry::Entry::App(app) = parsed else {
                panic!("lanceur inutilisable : {text}");
            };
            let commands = exec::commands(&app, &["/tmp".into()]).unwrap();
            assert_eq!(commands, [[path, "/tmp"]]);
            assert_eq!(app.mime_types, ["inode/directory"]);
        }
        assert!(text(Path::new("/tmp/a\nExec=b")).is_err());
    }

    #[test]
    fn a_move_keeps_the_changes_of_the_user() {
        let text = text(Path::new("/a/w.AppImage"))
            .unwrap()
            .replace("Name=Wasabi", "Name=Fichiers")
            .replace("\" %f", "\" --option %f");
        let moved = moved(&text, Path::new("/b/w.AppImage")).unwrap();
        assert_eq!(moved, text.replace("/a/", "/b/"));
        assert!(moved.contains("Exec=\"/b/w.AppImage\" --option %f\n"));
    }

    #[test]
    fn the_launcher_of_the_script_is_not_ours() {
        assert!(!is_ours(TEMPLATE));
        assert_eq!(program(TEMPLATE).as_deref(), Some("wasabi"));
        assert!(!is_gone("wasabi"));
        assert!(is_gone("/nulle/part/wasabi"));
    }
}
