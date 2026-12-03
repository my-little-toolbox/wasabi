//! Ligne `Exec` d'un fichier `.desktop` : découpage en arguments (guillemets
//! de la norme) et remplacement des codes `%f`, `%F`, `%u`, `%U`, `%i`,
//! `%c`, `%k`. Aucun shell n'intervient : un nom de fichier n'est jamais
//! interprété.

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

use super::desktop_entry::DesktopApp;
use crate::fs::uri::file_uri;

/// Découpe la ligne : espaces entre arguments, `"…"` avec `\"`, `` \` ``,
/// `\$` et `\\` à l'intérieur. `None` si un guillemet n'est pas fermé.
pub fn split(exec: &str) -> Option<Vec<String>> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut started = false;
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                started = true;
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => match chars.next()? {
                            e @ ('"' | '`' | '$' | '\\') => current.push(e),
                            other => {
                                current.push('\\');
                                current.push(other);
                            }
                        },
                        other => current.push(other),
                    }
                }
            }
            ' ' | '\t' => {
                if started {
                    args.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            _ => {
                current.push(c);
                started = true;
            }
        }
    }
    if started {
        args.push(current);
    }
    Some(args)
}

/// Façon de passer les fichiers.
#[derive(Debug, PartialEq, Eq)]
enum Files {
    /// `%F` ou `%U` : tous en une fois.
    All,
    /// `%f`, `%u`, ou aucun code (GIO ajoute alors `%f`) : un lancement par
    /// fichier.
    One,
}

/// Commandes à lancer pour ouvrir `files` avec `app` ; `None` si la ligne
/// `Exec` est mal formée.
pub fn commands(app: &DesktopApp, files: &[PathBuf]) -> Option<Vec<Vec<OsString>>> {
    let mut args = split(&app.exec)?;
    let has = |codes: &[&str]| args.iter().any(|a| codes.iter().any(|c| a.contains(c)));
    let mode = if has(&["%F", "%U"]) {
        Files::All
    } else {
        if !has(&["%f", "%u"]) {
            args.push("%f".to_owned());
        }
        Files::One
    };
    let commands = match mode {
        Files::All => vec![expand(&args, app, None, files)],
        Files::One if files.is_empty() => vec![expand(&args, app, None, &[])],
        Files::One => files
            .iter()
            .map(|file| expand(&args, app, Some(file), &[]))
            .collect(),
    };
    // Une ligne faite seulement de codes ne lance rien.
    commands.iter().all(|c| !c.is_empty()).then_some(commands)
}

/// Remplace les codes d'une commande : `file` pour `%f`/`%u`, `all` pour
/// `%F`/`%U`.
fn expand(
    args: &[String],
    app: &DesktopApp,
    file: Option<&PathBuf>,
    all: &[PathBuf],
) -> Vec<OsString> {
    let mut out = Vec::new();
    for arg in args {
        match arg.as_str() {
            "%F" => out.extend(all.iter().map(|p| p.clone().into_os_string())),
            "%U" => out.extend(all.iter().map(|p| OsString::from(file_uri(p)))),
            "%i" => {
                if let Some(icon) = &app.icon {
                    out.push("--icon".into());
                    out.push(icon.into());
                }
            }
            _ => {
                let (expanded, had_codes) = expand_codes(arg, app, file);
                // Un argument fait seulement de codes vides disparaît.
                if !(had_codes && expanded.is_empty()) {
                    out.push(expanded);
                }
            }
        }
    }
    out
}

/// Codes à l'intérieur d'un argument. Rend aussi s'il en contenait.
fn expand_codes(arg: &str, app: &DesktopApp, file: Option<&PathBuf>) -> (OsString, bool) {
    let mut out: Vec<u8> = Vec::new();
    let mut had_codes = false;
    let mut chars = arg.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            let mut buf = [0; 4];
            out.extend(c.encode_utf8(&mut buf).as_bytes());
            continue;
        }
        let Some(code) = chars.next() else {
            break;
        };
        had_codes |= code != '%';
        match code {
            '%' => out.push(b'%'),
            'f' => {
                if let Some(file) = file {
                    out.extend(file.clone().into_os_string().into_vec());
                }
            }
            'u' => {
                if let Some(file) = file {
                    out.extend(file_uri(file).bytes());
                }
            }
            'c' => out.extend(app.name.bytes()),
            'k' => out.extend(app.file.clone().into_os_string().into_vec()),
            // `%F`, `%U` et `%i` collés à du texte, et les codes dépréciés
            // (`%d`, `%D`, `%n`, `%N`, `%v`, `%m`) : retirés.
            _ => {}
        }
    }
    (OsString::from_vec(out), had_codes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn app(exec: &str) -> DesktopApp {
        DesktopApp {
            id: "a.desktop".to_owned(),
            name: "Mon appli".to_owned(),
            exec: exec.to_owned(),
            terminal: false,
            icon: Some("appli".to_owned()),
            working_dir: None,
            file: PathBuf::from("/usr/share/applications/a.desktop"),
            mime_types: Vec::new(),
        }
    }

    fn strings(commands: Vec<Vec<OsString>>) -> Vec<Vec<String>> {
        commands
            .into_iter()
            .map(|c| {
                c.into_iter()
                    .map(|a| a.to_string_lossy().into_owned())
                    .collect()
            })
            .collect()
    }

    fn run(exec: &str, files: &[&str]) -> Vec<Vec<String>> {
        let files: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
        strings(commands(&app(exec), &files).expect("ligne valide"))
    }

    #[test]
    fn splits_quoted_arguments() {
        assert_eq!(
            split(r#"sh -c "echo \"a b\" \$HOME"  x"#).unwrap(),
            ["sh", "-c", r#"echo "a b" $HOME"#, "x"]
        );
        assert_eq!(split(r#"a "" b"#).unwrap(), ["a", "", "b"]);
        assert_eq!(split(r#"a "b"#), None);
    }

    #[test]
    fn all_files_at_once() {
        assert_eq!(
            run("vlc --started-from-file %U", &["/v/a b.mp4", "/v/c.mp4"]),
            [vec![
                "vlc",
                "--started-from-file",
                "file:///v/a%20b.mp4",
                "file:///v/c.mp4"
            ]]
        );
        assert_eq!(run("gimp %F", &["/a", "/b"]), [vec!["gimp", "/a", "/b"]]);
    }

    #[test]
    fn one_launch_per_file() {
        assert_eq!(
            run("mousepad %f", &["/a", "/b"]),
            [vec!["mousepad", "/a"], vec!["mousepad", "/b"]]
        );
        assert_eq!(
            run("app --file=%u", &["/a"]),
            [vec!["app", "--file=file:///a"]]
        );
        // Sans code, le fichier est ajouté à la fin.
        assert_eq!(run("viewer", &["/a"]), [vec!["viewer", "/a"]]);
    }

    #[test]
    fn other_codes() {
        assert_eq!(
            run("app %i -T %c %k %% %d %f", &["/a"]),
            [vec![
                "app",
                "--icon",
                "appli",
                "-T",
                "Mon appli",
                "/usr/share/applications/a.desktop",
                "%",
                "/a"
            ]]
        );
    }

    #[test]
    fn file_names_stay_single_arguments() {
        let name = "/t/$(rm -rf ~); echo \"x\".txt";
        let commands = run("editor %f", &[name]);
        assert_eq!(commands, [vec!["editor".to_owned(), name.to_owned()]]);
        assert!(Path::new(name).is_absolute());
    }
}
