//! Historique « Précédent / Suivant ».

use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct History {
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
}

impl History {
    /// Enregistre qu'on quitte `from` par une navigation normale.
    pub fn visit(&mut self, from: PathBuf) {
        self.back.push(from);
        self.forward.clear();
    }

    pub fn peek_back(&self) -> Option<&Path> {
        self.back.last().map(PathBuf::as_path)
    }

    pub fn peek_forward(&self) -> Option<&Path> {
        self.forward.last().map(PathBuf::as_path)
    }

    /// À appeler une fois le dossier précédent chargé avec succès.
    pub fn commit_back(&mut self, from: PathBuf) {
        if self.back.pop().is_some() {
            self.forward.push(from);
        }
    }

    pub fn commit_forward(&mut self, from: PathBuf) {
        if self.forward.pop().is_some() {
            self.back.push(from);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_then_forward() {
        let mut h = History::default();
        h.visit("/a".into());
        h.commit_back("/b".into());
        assert_eq!(h.peek_back(), None);
        assert_eq!(h.peek_forward(), Some(Path::new("/b")));
        h.commit_forward("/a".into());
        assert_eq!(h.peek_back(), Some(Path::new("/a")));
    }
}
