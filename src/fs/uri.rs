//! URI `file://` des chemins, encodées comme le fait GLib : c'est la forme
//! attendue par les autres programmes (miniatures partagées, glisser-déposer).

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

pub fn file_uri(path: &Path) -> String {
    format!("file://{}", encode(path.as_os_str().as_bytes()))
}

/// Échappe tout sauf les caractères que GLib laisse tels quels dans un chemin.
pub fn encode(bytes: &[u8]) -> String {
    const UNESCAPED: &[u8] = b"!$&'()*+,-./:=@_~";
    bytes
        .iter()
        .map(|&b| {
            if b.is_ascii_alphanumeric() || UNESCAPED.contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// Inverse d'[`encode`]. `None` pour un `%` mal formé.
pub fn decode(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    Some(out)
}

/// Chemin d'une URI `file://` (hôte vide ou `localhost`). `None` pour une
/// autre URI : un fichier distant n'est pas un chemin.
pub fn file_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    if !rest.starts_with('/') {
        return None;
    }
    let bytes = decode(rest)?;
    Some(PathBuf::from(OsStr::from_bytes(&bytes)))
}

/// Chemin donné au lancement : des bureaux (XFCE) passent une URI `file://`
/// même à un programme qui attend un chemin.
pub fn path_argument(argument: std::ffi::OsString) -> PathBuf {
    argument
        .to_str()
        .and_then(file_path)
        .unwrap_or_else(|| argument.into())
}

/// `text/uri-list` (RFC 2483) : une URI par ligne, terminée par CR LF.
pub fn uri_list(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|p| format!("{}\r\n", file_uri(p)))
        .collect()
}

/// Chemins d'une liste d'URI, une par ligne ; commentaires (`#`) et URI qui
/// ne désignent pas un fichier local ignorés.
pub fn paths_of_uri_list(text: &str) -> Vec<PathBuf> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(file_path)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_like_glib() {
        assert_eq!(
            file_uri(Path::new("/a b/é;#?.png")),
            "file:///a%20b/%C3%A9%3B%23%3F.png"
        );
        assert_eq!(file_uri(Path::new("/x/(1)&'.png")), "file:///x/(1)&'.png");
    }

    #[test]
    fn decodes_what_it_encodes() {
        let raw: &[u8] = b"/a b/\xC3\xA9\n[x]%\xFF";
        assert_eq!(decode(&encode(raw)).as_deref(), Some(raw));
        assert_eq!(decode("%4"), None);
        assert_eq!(decode("%zz"), None);
    }

    #[test]
    fn lists_uris_like_the_specification() {
        let paths = [PathBuf::from("/a b/c"), PathBuf::from("/日本")];
        let list = uri_list(&paths);
        assert_eq!(list, "file:///a%20b/c\r\nfile:///%E6%97%A5%E6%9C%AC\r\n");
        assert_eq!(paths_of_uri_list(&list), paths);
    }

    #[test]
    fn reads_only_local_files() {
        let text = "# commentaire\nfile://localhost/x\nhttps://a/b\nfile://hote/y\nfile:///z%20z\n";
        assert_eq!(
            paths_of_uri_list(text),
            [PathBuf::from("/x"), PathBuf::from("/z z")]
        );
        assert_eq!(file_path("file:///%zz"), None);
    }

    #[test]
    fn an_argument_is_a_path_or_a_file_uri() {
        let path = |argument: &str| path_argument(argument.into());
        assert_eq!(path("file:///tmp/Mes%20docs"), Path::new("/tmp/Mes docs"));
        assert_eq!(path("/tmp/100%20"), Path::new("/tmp/100%20"));
        assert_eq!(path("Images"), Path::new("Images"));
    }
}
