//! Aperçus : texte coloré (zone d'information et mode « aperçu ») et image
//! en pleine résolution (mode « aperçu »).
//!
//! - `read`      : début du fichier, texte ou binaire ?
//! - `highlight` : coloration syntaxique
//! - `diff`      : changements depuis le dernier commit (Git)
//! - `service`   : façade texte utilisée par l'interface (calcul en arrière-plan)
//! - `picture`   : image entière décodée en arrière-plan
//! - `document`  : document de Cracotte, analysé par sa bibliothèque

mod diff;
mod document;
mod highlight;
mod picture;
mod read;
mod service;

pub use diff::LineChange;
pub use document::{DocumentPreview, Documents};
pub use highlight::Snippet;
pub use picture::{Picture, Pictures};
pub use service::{TextPreview, TextPreviews};

use crate::fs::entry::{FileEntry, FileKind};

/// Taille maximale lue pour l'aperçu d'un texte en mode « aperçu ».
pub const FULL_TEXT_BYTES: u64 = read::FULL.bytes;

/// Ce que le mode « aperçu » montre d'un fichier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewKind {
    Image,
    /// Document de Cracotte, mis en page par son rendu.
    Document,
    /// Texte, ou contenu à examiner (sans extension connue) : un binaire
    /// s'annonce alors comme tel.
    Text,
}

/// Extensions d'images que `image` ne décode pas.
const UNDECODED_IMAGES: &[&str] = &["svg"];

/// Fichiers courants sans type connu ici mais sûrement binaires : le mode
/// « aperçu » ne s'y arrête pas.
const BINARY_EXTENSIONS: &[&str] = &[
    "a", "bin", "class", "dat", "db", "dll", "doc", "docx", "exe", "img", "iso", "jar", "o", "odp",
    "ods", "odt", "otf", "pdf", "ppt", "pptx", "pyc", "so", "sqlite", "ttf", "woff", "woff2",
    "xls", "xlsx",
];

/// Le mode « aperçu » sait-il montrer ce fichier ? D'après son type
/// seulement : rien n'est lu.
pub fn kind(entry: &FileEntry) -> Option<PreviewKind> {
    let extension = entry
        .path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase());
    let listed = |list: &[&str]| extension.as_deref().is_some_and(|e| list.contains(&e));
    match entry.kind {
        FileKind::Image if !listed(UNDECODED_IMAGES) => Some(PreviewKind::Image),
        FileKind::Text if is_document(entry) => Some(PreviewKind::Document),
        FileKind::Text => Some(PreviewKind::Text),
        FileKind::Other if !listed(BINARY_EXTENSIONS) => Some(PreviewKind::Text),
        _ => None,
    }
}

/// Document de Cracotte que son rendu affiche (sinon, trop gros : du texte).
pub fn is_document(entry: &FileEntry) -> bool {
    entry.is_cracotte() && entry.size <= document::MAX_BYTES
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn entry(name: &str, kind: FileKind) -> FileEntry {
        FileEntry {
            path: PathBuf::from("/x").join(name),
            name: name.to_owned(),
            sort_key: name.to_lowercase(),
            kind,
            size: 1,
            modified: None,
            mode: 0o644,
            link_target: None,
            hidden: false,
        }
    }

    #[test]
    fn previews_images_and_text_only() {
        let kind_of = |name, file_kind| kind(&entry(name, file_kind));
        assert_eq!(kind_of("a.JPG", FileKind::Image), Some(PreviewKind::Image));
        assert_eq!(kind_of("a.svg", FileKind::Image), None);
        assert_eq!(kind_of("a.rs", FileKind::Text), Some(PreviewKind::Text));
        assert_eq!(
            kind_of("notes.crac", FileKind::Text),
            Some(PreviewKind::Document)
        );
        let mut huge = entry("gros.crac", FileKind::Text);
        huge.size = document::MAX_BYTES + 1;
        assert_eq!(kind(&huge), Some(PreviewKind::Text));
        assert_eq!(
            kind_of("Makefile", FileKind::Other),
            Some(PreviewKind::Text)
        );
        assert_eq!(kind_of("a.go", FileKind::Other), Some(PreviewKind::Text));
        assert_eq!(kind_of("a.PDF", FileKind::Other), None);
        assert_eq!(kind_of("a.mp4", FileKind::Video), None);
        assert_eq!(kind_of("a", FileKind::Executable), None);
        assert_eq!(kind_of("d", FileKind::Folder), None);
    }
}
