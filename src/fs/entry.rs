use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Famille d'un élément : détermine son icône et son libellé de type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Folder,
    Text,
    Image,
    Audio,
    Video,
    Archive,
    Executable,
    /// Tube, socket, périphérique...
    Special,
    BrokenLink,
    Other,
}

/// Un fichier ou dossier tel qu'affiché dans le panneau de droite.
#[derive(Debug, Clone)]
pub struct FileEntry {
    pub path: PathBuf,
    /// Nom prêt à afficher (UTF-8 approché, sans caractères de contrôle).
    pub name: String,
    /// Nom en minuscules, pour le tri.
    pub sort_key: String,
    pub kind: FileKind,
    pub size: u64,
    pub modified: Option<SystemTime>,
    /// Permissions Unix (bits `rwxrwxrwx`).
    pub mode: u32,
    pub link_target: Option<PathBuf>,
    pub hidden: bool,
}

impl FileEntry {
    /// Construit une entrée. Retourne `None` si l'élément a disparu entre-temps.
    pub fn from_path(path: PathBuf) -> Option<Self> {
        let own = std::fs::symlink_metadata(&path).ok()?;
        let is_link = own.file_type().is_symlink();
        let link_target = is_link.then(|| std::fs::read_link(&path).ok()).flatten();
        // Pour un lien, on décrit la cible (si elle existe).
        let target = if is_link {
            std::fs::metadata(&path).ok()
        } else {
            Some(own.clone())
        };

        let name = display_name(&path);
        let hidden = is_hidden(&path);
        let meta = target.as_ref().unwrap_or(&own);
        let mode = meta.permissions().mode() & 0o777;
        let kind = match &target {
            None => FileKind::BrokenLink,
            Some(m) if m.is_dir() => FileKind::Folder,
            Some(m) if !m.is_file() => FileKind::Special,
            Some(_) => kind_from_name(&name, mode),
        };

        Some(Self {
            sort_key: name.to_lowercase(),
            size: if kind == FileKind::Folder {
                0
            } else {
                meta.len()
            },
            modified: meta.modified().ok(),
            path,
            name,
            kind,
            mode,
            link_target,
            hidden,
        })
    }

    pub fn is_dir(&self) -> bool {
        self.kind == FileKind::Folder
    }

    /// Document de Cracotte (`.crac`) : du texte, avec sa propre icône et
    /// son propre libellé.
    pub fn is_cracotte(&self) -> bool {
        self.kind == FileKind::Text
            && self
                .path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(CRACOTTE_EXTENSION))
    }

    /// Extension en majuscules, s'il y en a une.
    pub fn extension(&self) -> Option<String> {
        self.path
            .extension()
            .map(|e| e.to_string_lossy().to_uppercase())
    }

    pub fn type_label(&self) -> String {
        let ext = self.extension();
        let with_ext = |label: &str| match &ext {
            Some(e) => format!("{label} {e}"),
            None => label.to_owned(),
        };
        match self.kind {
            FileKind::Folder => "Dossier de fichiers".to_owned(),
            FileKind::Text if self.is_cracotte() => "Document Cracotte".to_owned(),
            FileKind::Text => with_ext("Document texte"),
            FileKind::Image => with_ext("Image"),
            FileKind::Audio => with_ext("Fichier audio"),
            FileKind::Video => with_ext("Vidéo"),
            FileKind::Archive => with_ext("Archive"),
            FileKind::Executable => "Application".to_owned(),
            FileKind::Special => "Fichier spécial".to_owned(),
            FileKind::BrokenLink => "Lien brisé".to_owned(),
            FileKind::Other => match &ext {
                Some(e) => format!("Fichier {e}"),
                None => "Fichier".to_owned(),
            },
        }
    }
}

/// Extension des documents de Cracotte (texte, voir `is_cracotte`), celle
/// de sa bibliothèque.
const CRACOTTE_EXTENSION: &str = cracotte::EXTENSION;

/// Nom affichable d'un chemin.
pub fn display_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

pub fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|n| n.as_encoded_bytes().starts_with(b"."))
}

fn kind_from_name(name: &str, mode: u32) -> FileKind {
    let ext = Path::new(name)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    match ext.as_str() {
        "txt" | "md" | "rs" | "toml" | "json" | "yaml" | "yml" | "xml" | "html" | "css" | "js"
        | "ts" | "c" | "h" | "cpp" | "py" | "sh" | "log" | "conf" | "ini" | "csv" | "crac" => {
            FileKind::Text
        }
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "svg" | "webp" | "ico" | "tif" | "tiff" => {
            FileKind::Image
        }
        "mp3" | "wav" | "ogg" | "flac" | "m4a" | "mid" => FileKind::Audio,
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "mpg" => FileKind::Video,
        "zip" | "tar" | "gz" | "bz2" | "xz" | "zst" | "7z" | "rar" | "deb" | "rpm" => {
            FileKind::Archive
        }
        _ if mode & 0o111 != 0 => FileKind::Executable,
        _ => FileKind::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_kinds() {
        assert_eq!(kind_from_name("a.TXT", 0o644), FileKind::Text);
        assert_eq!(kind_from_name("a.tar.gz", 0o644), FileKind::Archive);
        assert_eq!(kind_from_name("prog", 0o755), FileKind::Executable);
        assert_eq!(kind_from_name("prog", 0o644), FileKind::Other);
    }

    #[test]
    fn cracotte_documents_are_text_with_their_own_label() {
        assert_eq!(kind_from_name("notes.crac", 0o644), FileKind::Text);
        let dir = std::env::temp_dir().join(format!("wasabi-crac-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Notes.CRAC");
        std::fs::write(&path, "* Titre\n").unwrap();
        let entry = FileEntry::from_path(path).unwrap();
        assert!(entry.is_cracotte());
        assert_eq!(entry.type_label(), "Document Cracotte");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn detects_hidden_files() {
        assert!(is_hidden(Path::new("/home/a/.bashrc")));
        assert!(!is_hidden(Path::new("/home/.a/visible")));
    }
}
