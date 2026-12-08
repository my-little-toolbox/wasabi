//! Documents de Cracotte (`.crac`) : lus et analysés en arrière-plan par la
//! bibliothèque de Cracotte (`cracotte::parse`), affichés par son rendu en
//! lecture seule (`ui/content/document_preview.rs`). Wasabi ne fait que
//! montrer : l'édition passe par Cracotte.

use std::cell::RefCell;
use std::fs::OpenOptions;
use std::io::{self, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::time::SystemTime;

use eframe::egui::Context;

use crate::fs::entry::FileEntry;
use crate::util::worker;

/// Au-delà, le document s'affiche comme du texte (début du fichier) : un
/// document coupé ne s'analyserait pas correctement.
pub const MAX_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone)]
pub enum DocumentPreview {
    Loading,
    Ready(Arc<cracotte::Document>),
    /// Lecture impossible (droits…).
    Failed,
}

/// Ce qui, en changeant, impose de relire le document.
#[derive(Debug, Clone, PartialEq)]
struct Request {
    path: PathBuf,
    modified: Option<SystemTime>,
    size: u64,
}

/// Un seul service pour la zone d'information et le mode « aperçu » : ils
/// montrent le même fichier, le seul sélectionné.
pub struct Documents {
    requests: Sender<Request>,
    results: Receiver<(Request, DocumentPreview)>,
    current: RefCell<Option<(Request, DocumentPreview)>>,
}

impl Documents {
    pub fn new(ctx: &Context) -> Self {
        let (requests, results) = worker::latest(
            ctx,
            || DocumentPreview::Failed,
            |request: &Request| match read(&request.path) {
                Ok(text) => DocumentPreview::Ready(Arc::new(cracotte::parse(&text))),
                Err(_) => DocumentPreview::Failed,
            },
        );
        Self {
            requests,
            results,
            current: RefCell::new(None),
        }
    }

    pub fn get(&self, entry: &FileEntry) -> DocumentPreview {
        let wanted = Request {
            path: entry.path.clone(),
            modified: entry.modified,
            size: entry.size,
        };
        let mut current = self.current.borrow_mut();
        while let Ok((request, preview)) = self.results.try_recv() {
            if current.as_ref().is_some_and(|(r, _)| *r == request) {
                *current = Some((request, preview));
            }
        }
        match &*current {
            Some((request, preview)) if *request == wanted => preview.clone(),
            _ => {
                let _ = self.requests.send(wanted.clone());
                *current = Some((wanted, DocumentPreview::Loading));
                DocumentPreview::Loading
            }
        }
    }

    /// Après une actualisation : le document sera relu.
    pub fn forget(&mut self) {
        *self.current.get_mut() = None;
    }
}

/// Le fichier entier, dans la limite de `MAX_BYTES`.
fn read(path: &Path) -> io::Result<String> {
    // Non bloquant : un tube nommé apparu entre-temps ne fige pas la lecture.
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32)
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("pas un fichier"));
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_document_with_the_cracotte_library() {
        let dir = std::env::temp_dir().join(format!("wasabi-crac-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("notes.crac");
        std::fs::write(&path, "@title Notes\n\n* Titre\n- [x] fait\n").unwrap();
        let doc = cracotte::parse(&read(&path).unwrap());
        assert_eq!(doc.title, "Notes");
        assert!(doc.blocks.len() >= 2);
        assert!(read(&dir).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
