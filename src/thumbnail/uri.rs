//! URI des fichiers originaux et noms des miniatures.

use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use crate::fs::uri::encode;
pub use crate::fs::uri::file_uri;

/// URI relative utilisée par les dépôts partagés `.sh_thumbnails`.
pub fn relative_uri(path: &Path) -> Option<String> {
    let name = path.file_name()?;
    Some(format!("./{}", encode(name.as_bytes())))
}

/// Nom du fichier de miniature : MD5 de l'URI, en hexadécimal.
pub fn thumbnail_file_name(uri: &str) -> String {
    format!("{:x}.png", md5::compute(uri.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Exemple donné par la spécification freedesktop.
    #[test]
    fn matches_the_specification_example() {
        assert_eq!(
            thumbnail_file_name("file:///home/jens/photos/me.png"),
            "c6ee772d9e49320e97ec29a7eb5b1697.png"
        );
    }
}
