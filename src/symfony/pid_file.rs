//! Fichier PID du proxy Symfony laissé par un arrêt brutal (redémarrage).
//!
//! La CLI garde le numéro du processus du proxy dans
//! `<config>/var/<empreinte>.pid` (JSON, `"dir": "__proxy__"`). Après un
//! redémarrage, ce numéro peut désigner un tout autre processus :
//! `proxy:status` le croirait à l'écoute et `proxy:stop` le tuerait (souvent
//! la session de l'utilisateur). Avant chaque appel au proxy, un fichier dont
//! le processus n'est pas un `symfony … proxy:start` est donc supprimé.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::fs::path::home_dir;

/// Marque du proxy dans le fichier, à la place du dossier d'un projet.
const PROXY_DIR: &str = "__proxy__";
/// Un fichier PID fait quelques centaines d'octets.
const MAX_SIZE: u64 = 64 * 1024;

/// Supprime les fichiers PID du proxy qui ne désignent pas son processus.
/// Rend ceux qui ont été supprimés.
pub fn clear_stale_proxy() -> Vec<PathBuf> {
    var_dirs()
        .iter()
        .flat_map(|var| clear_in(var, is_proxy_process))
        .collect()
}

/// Dossiers `var` possibles de la CLI : `~/.symfony5` (ancien emplacement,
/// prioritaire s'il existe) et `$XDG_CONFIG_HOME/symfony-cli`.
fn var_dirs() -> Vec<PathBuf> {
    let home = home_dir();
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| home.as_ref().map(|home| home.join(".config")));
    home.map(|home| home.join(".symfony5"))
        .into_iter()
        .chain(config.map(|config| config.join("symfony-cli")))
        .map(|dir| dir.join("var"))
        .collect()
}

/// Fichiers PID du proxy de `var` dont le processus n'est pas le proxy
/// (`is_proxy`), supprimés. Un fichier illisible ou incomplet (en cours
/// d'écriture) est laissé.
fn clear_in(var: &Path, is_proxy: impl Fn(u32) -> bool) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(var) else {
        return Vec::new();
    };
    let mut removed = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        // Fichier ordinaire seulement (pas de lien suivi).
        let regular = entry.file_type().is_ok_and(|kind| kind.is_file());
        if !regular || path.extension().is_none_or(|ext| ext != "pid") {
            continue;
        }
        let Some(text) = read_small(&path) else {
            continue;
        };
        if field(&text, "dir") != Some(PROXY_DIR) {
            continue;
        }
        let Some(pid) = field(&text, "pid").and_then(|pid| pid.parse::<u32>().ok()) else {
            continue;
        };
        if !is_proxy(pid) && std::fs::remove_file(&path).is_ok() {
            removed.push(path);
        }
    }
    removed
}

fn read_small(path: &Path) -> Option<String> {
    let mut text = String::new();
    File::open(path)
        .ok()?
        .take(MAX_SIZE)
        .read_to_string(&mut text)
        .ok()?;
    Some(text)
}

/// Valeur d'une clé d'un objet JSON à plat : chaîne (sans échappement) ou
/// nombre.
fn field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let start = text.find(&format!("\"{key}\""))? + key.len() + 2;
    let rest = text[start..].trim_start().strip_prefix(':')?.trim_start();
    if let Some(string) = rest.strip_prefix('"') {
        let end = string.find('"')?;
        return Some(&string[..end]);
    }
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    (end > 0).then(|| &rest[..end])
}

/// Le processus `pid` est un proxy de la CLI Symfony.
fn is_proxy_process(pid: u32) -> bool {
    pid > 1
        && std::fs::read(format!("/proc/{pid}/cmdline"))
            .is_ok_and(|cmdline| is_proxy_command(&cmdline))
}

/// Ligne de commande (`/proc/<pid>/cmdline`, arguments séparés par des
/// octets nuls) d'un `symfony [local:]proxy:start`.
fn is_proxy_command(cmdline: &[u8]) -> bool {
    let mut args = cmdline.split(|&b| b == 0).map(String::from_utf8_lossy);
    let Some(program) = args.next() else {
        return false;
    };
    let name = Path::new(program.as_ref())
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    name.starts_with("symfony") && args.any(|arg| arg.ends_with("proxy:start"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROXY: &str = "{\n    \"dir\": \"__proxy__\",\n    \"watch\": null,\n    \
                         \"pid\": 20068,\n    \"port\": 7080,\n    \"name\": \"\"\n}";
    const SERVER: &str = "{\n    \"dir\": \"/home/a/projet\",\n    \"pid\": 13069,\n    \
                          \"port\": 8000,\n    \"name\": \"Web Server\"\n}";

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("wasabi-pid-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reads_the_fields() {
        assert_eq!(field(PROXY, "dir"), Some("__proxy__"));
        assert_eq!(field(PROXY, "pid"), Some("20068"));
        assert_eq!(field(PROXY, "watch"), None);
        assert_eq!(field("{\"dir\": \"__pro", "dir"), None);
    }

    #[test]
    fn recognizes_the_proxy_process() {
        assert!(is_proxy_command(b"symfony\0proxy:start\0"));
        assert!(is_proxy_command(
            b"/usr/local/bin/symfony\0local:proxy:start\0--host=x\0"
        ));
        assert!(!is_proxy_command(b"symfony\0server:start\0-d\0"));
        assert!(!is_proxy_command(
            b"/usr/bin/gnome-session\0--session=ubuntu\0"
        ));
        assert!(!is_proxy_command(b"bash\0-c\0symfony proxy:start\0"));
        assert!(!is_proxy_command(b""));
    }

    #[test]
    fn removes_only_a_stale_proxy_file() {
        let var = temp_dir("stale");
        let proxy = var.join("a29b.pid");
        let server = var.join("7d9b.pid");
        let partial = var.join("cafe.pid");
        std::fs::write(&proxy, PROXY).unwrap();
        std::fs::write(&server, SERVER).unwrap();
        std::fs::write(&partial, "{\n    \"dir\": \"__proxy__\",\n    \"pi").unwrap();

        // Le proxy tourne bien : rien ne bouge.
        assert!(clear_in(&var, |pid| pid == 20068).is_empty());
        assert!(proxy.exists());

        // Un autre processus a repris le numéro : seul le fichier du proxy part.
        assert_eq!(clear_in(&var, |_| false), std::slice::from_ref(&proxy));
        assert!(!proxy.exists());
        assert!(server.exists());
        assert!(partial.exists());
        std::fs::remove_dir_all(var).unwrap();
    }

    #[test]
    fn our_own_process_is_not_a_proxy() {
        assert!(!is_proxy_process(std::process::id()));
        assert!(!is_proxy_process(1));
    }
}
