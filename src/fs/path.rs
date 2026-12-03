//! Manipulation des chemins saisis par l'utilisateur.

use std::path::{Component, Path, PathBuf};

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

/// Dossier de base freedesktop : `$var` s'il est absolu (une valeur vide ou
/// relative est ignorée, comme le veut la norme), sinon `~/<fallback>`.
pub fn xdg_dir(var: &str, fallback: &str) -> Option<PathBuf> {
    xdg_dir_from(
        std::env::var_os(var).map(PathBuf::from),
        home_dir(),
        fallback,
    )
}

fn xdg_dir_from(value: Option<PathBuf>, home: Option<PathBuf>, fallback: &str) -> Option<PathBuf> {
    value
        .filter(|p| p.is_absolute())
        .or_else(|| Some(home?.join(fallback)))
}

/// `$XDG_CONFIG_HOME`, par défaut `~/.config`.
pub fn xdg_config_home() -> Option<PathBuf> {
    xdg_dir("XDG_CONFIG_HOME", ".config")
}

/// `$XDG_DATA_HOME`, par défaut `~/.local/share`.
pub fn xdg_data_home() -> Option<PathBuf> {
    xdg_dir("XDG_DATA_HOME", ".local/share")
}

/// `$XDG_DATA_DIRS`, par défaut `/usr/local/share:/usr/share`.
pub fn xdg_data_dirs() -> Vec<PathBuf> {
    xdg_list("XDG_DATA_DIRS", "/usr/local/share:/usr/share")
}

/// `$XDG_CONFIG_DIRS`, par défaut `/etc/xdg`.
pub fn xdg_config_dirs() -> Vec<PathBuf> {
    xdg_list("XDG_CONFIG_DIRS", "/etc/xdg")
}

fn xdg_list(var: &str, fallback: &str) -> Vec<PathBuf> {
    let value = std::env::var(var).unwrap_or_default();
    split_dirs(&value, fallback)
}

/// Dossiers absolus de la liste, sans doublon ; la valeur par défaut si
/// la liste n'en contient aucun.
fn split_dirs(value: &str, fallback: &str) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    for dir in value.split(':').map(PathBuf::from) {
        if dir.is_absolute() && !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    if dirs.is_empty() && !fallback.is_empty() {
        return split_dirs(fallback, "");
    }
    dirs
}

/// Dossier de configuration de Wasabi : `$XDG_CONFIG_HOME/wasabi`, par
/// défaut `~/.config/wasabi`.
pub fn config_dir() -> Option<PathBuf> {
    Some(xdg_config_home()?.join("wasabi"))
}

/// Rend un chemin absolu : gère `~`, les chemins relatifs, `.` et `..`.
pub fn resolve(input: &Path, base: &Path) -> PathBuf {
    let expanded = match (input.strip_prefix("~"), home_dir()) {
        (Ok(rest), Some(home)) => home.join(rest),
        _ => input.to_path_buf(),
    };

    let mut result = PathBuf::new();
    for component in base.join(expanded).components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                result.pop();
            }
            other => result.push(other),
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xdg_dir_ignores_relative_values() {
        let home = Some(PathBuf::from("/home/moi"));
        let at = |value: &str| xdg_dir_from(Some(PathBuf::from(value)), home.clone(), ".cache");
        assert_eq!(at("/var/cache"), Some(PathBuf::from("/var/cache")));
        assert_eq!(at(""), Some(PathBuf::from("/home/moi/.cache")));
        assert_eq!(at("relatif"), Some(PathBuf::from("/home/moi/.cache")));
        assert_eq!(xdg_dir_from(None, None, ".cache"), None);
    }

    #[test]
    fn xdg_lists_drop_duplicates_and_relative_dirs() {
        assert_eq!(
            split_dirs("/a:rel::/b:/a", "/z"),
            [PathBuf::from("/a"), PathBuf::from("/b")]
        );
        assert_eq!(split_dirs("", "/x:/y"), [Path::new("/x"), Path::new("/y")]);
    }

    #[test]
    fn resolves_relative_paths() {
        let base = Path::new("/usr/share");
        assert_eq!(
            resolve(Path::new("../lib/./x/"), base),
            Path::new("/usr/lib/x")
        );
        assert_eq!(resolve(Path::new("/etc"), base), Path::new("/etc"));
        assert_eq!(resolve(Path::new("../../../.."), base), Path::new("/"));
    }
}
