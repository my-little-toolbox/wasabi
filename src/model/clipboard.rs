//! Fichiers mis dans le presse-papiers (Copier, Couper) et formats
//! d'échange avec les autres applications.
//!
//! - `x-special/gnome-copied-files` (Nautilus, Thunar, Nemo, Caja, PCManFM) :
//!   `copy` ou `cut`, puis une URI par ligne ;
//! - `text/uri-list` (Dolphin, et en second choix partout), avec
//!   `application/x-kde-cutselection` à `1` pour des éléments coupés ;
//! - texte : les chemins, un par ligne (pour un éditeur ou un terminal).

use std::path::PathBuf;

use crate::fs::uri;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipMode {
    /// Coller crée une copie ; l'original reste.
    Copy,
    /// Coller déplace.
    Cut,
}

/// Contenu du presse-papiers quand il désigne des fichiers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileClip {
    pub mode: ClipMode,
    pub paths: Vec<PathBuf>,
}

impl FileClip {
    pub fn is_cut(&self) -> bool {
        self.mode == ClipMode::Cut
    }

    /// `x-special/gnome-copied-files`.
    pub fn gnome(&self) -> String {
        let verb = match self.mode {
            ClipMode::Copy => "copy",
            ClipMode::Cut => "cut",
        };
        let mut text = verb.to_owned();
        for path in &self.paths {
            text.push('\n');
            text.push_str(&uri::file_uri(path));
        }
        text
    }

    /// `text/uri-list`.
    pub fn uri_list(&self) -> String {
        uri::uri_list(&self.paths)
    }

    /// `application/x-kde-cutselection`.
    pub fn kde_cut(&self) -> &'static str {
        if self.is_cut() { "1" } else { "0" }
    }

    /// Les chemins en texte, un par ligne.
    pub fn text(&self) -> String {
        let lines: Vec<String> = self.paths.iter().map(|p| p.display().to_string()).collect();
        lines.join("\n")
    }

    /// Lit `x-special/gnome-copied-files`. `None` sans fichier local.
    pub fn from_gnome(data: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(data).ok()?.trim_end_matches('\0');
        let mut lines = text.lines();
        let mode = match lines.next()?.trim() {
            "copy" => ClipMode::Copy,
            "cut" => ClipMode::Cut,
            _ => return None,
        };
        let paths: Vec<PathBuf> = lines
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .filter_map(uri::file_path)
            .collect();
        Self::new(mode, paths)
    }

    /// Lit `text/uri-list` ; `cut` vient de `application/x-kde-cutselection`.
    pub fn from_uri_list(data: &[u8], cut: bool) -> Option<Self> {
        let text = std::str::from_utf8(data).ok()?.trim_end_matches('\0');
        let mode = if cut { ClipMode::Cut } else { ClipMode::Copy };
        Self::new(mode, uri::paths_of_uri_list(text))
    }

    fn new(mode: ClipMode, paths: Vec<PathBuf>) -> Option<Self> {
        // Un chemin relatif ne désigne rien de sûr.
        let paths: Vec<PathBuf> = paths.into_iter().filter(|p| p.is_absolute()).collect();
        (!paths.is_empty()).then_some(Self { mode, paths })
    }
}

/// `application/x-kde-cutselection` : `1` pour des éléments coupés.
pub fn kde_cut_flag(data: &[u8]) -> bool {
    data.first() == Some(&b'1')
}

/// Que faire d'un élément collé quand le dossier de destination a déjà un
/// élément du même nom. Rien n'est jamais écrasé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OnConflict {
    /// Aucun conflit prévu : s'il en survient un, l'élément est refusé avec
    /// un message.
    #[default]
    Refuse,
    /// L'élément collé prend un nom libre : « nom (copie).ext ».
    KeepBoth,
    /// L'élément existant va à la corbeille, l'élément collé prend sa place.
    Replace,
    /// L'élément n'est pas collé.
    Skip,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(mode: ClipMode, paths: &[&str]) -> FileClip {
        FileClip {
            mode,
            paths: paths.iter().map(PathBuf::from).collect(),
        }
    }

    #[test]
    fn speaks_the_gnome_format() {
        let cut = clip(ClipMode::Cut, &["/a b/c", "/d"]);
        assert_eq!(cut.gnome(), "cut\nfile:///a%20b/c\nfile:///d");
        assert_eq!(FileClip::from_gnome(cut.gnome().as_bytes()), Some(cut));
        // Nautilus termine parfois par un saut de ligne, ou un NUL.
        let copy = FileClip::from_gnome(b"copy\nfile:///x\n\0").unwrap();
        assert_eq!(copy, clip(ClipMode::Copy, &["/x"]));
        assert_eq!(FileClip::from_gnome(b"copy\nhttps://a/b"), None);
        assert_eq!(FileClip::from_gnome(b"move\nfile:///x"), None);
    }

    #[test]
    fn speaks_the_kde_format() {
        let cut = clip(ClipMode::Cut, &["/é"]);
        assert_eq!(cut.kde_cut(), "1");
        let read = FileClip::from_uri_list(cut.uri_list().as_bytes(), kde_cut_flag(b"1"));
        assert_eq!(read, Some(cut));
        assert!(!kde_cut_flag(b"0"));
        assert!(!kde_cut_flag(b""));
    }

    #[test]
    fn text_lists_the_paths() {
        assert_eq!(clip(ClipMode::Copy, &["/a", "/b c"]).text(), "/a\n/b c");
    }
}
