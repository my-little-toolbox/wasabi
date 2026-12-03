//! URI `file://` des chemins, encodées comme le fait GLib : c'est la forme
//! attendue par les autres programmes (miniatures partagées, glisser-déposer).

use std::os::unix::ffi::OsStrExt;
use std::path::Path;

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
}
