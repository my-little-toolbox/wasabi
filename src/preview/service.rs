//! Façade pour l'interface. Seul le fichier sélectionné a un aperçu : un fil
//! le prépare, et abandonne les demandes dépassées. Deux services : le début
//! du fichier pour la zone d'information, le fichier entier pour le mode
//! « aperçu ».

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::time::SystemTime;

use eframe::egui::Context;

use super::highlight::{Highlighter, Snippet};
use super::read;
use crate::fs::entry::{FileEntry, FileKind};
use crate::git::committed::{self, Committed};
use crate::util::worker;

#[derive(Debug, Clone)]
pub enum TextPreview {
    Loading,
    Ready(Arc<Snippet>),
    /// Fichier texte sans contenu.
    Empty,
    /// Binaire, ou type sans aperçu texte.
    Unsupported,
    /// Lecture impossible (droits…).
    Failed,
}

/// Ce qui, en changeant, impose de refaire l'aperçu.
#[derive(Debug, Clone, PartialEq)]
struct Request {
    path: PathBuf,
    modified: Option<SystemTime>,
    size: u64,
    known_text: bool,
    dark: bool,
    /// Change quand l'état Git a pu changer sans que le fichier change
    /// (commit fait ailleurs).
    revision: u64,
}

impl Request {
    /// Même fichier, dans le même état : seul Git a pu changer.
    fn same_file(&self, other: &Request) -> bool {
        Request {
            revision: other.revision,
            ..self.clone()
        } == *other
    }
}

pub struct TextPreviews {
    requests: Sender<Request>,
    results: Receiver<(Request, TextPreview)>,
    current: RefCell<Option<(Request, TextPreview)>>,
    revision: u64,
}

impl TextPreviews {
    /// Début du fichier, pour la zone d'information.
    pub fn head(ctx: &Context) -> Self {
        Self::new(ctx, read::HEAD)
    }

    /// Fichier entier (dans une limite), pour le mode « aperçu ».
    pub fn full(ctx: &Context) -> Self {
        Self::new(ctx, read::FULL)
    }

    fn new(ctx: &Context, limits: read::Limits) -> Self {
        // Surligneur chargé à la première demande seulement.
        let mut highlighter = None;
        let (requests, results) = worker::latest(
            ctx,
            || TextPreview::Failed,
            move |request: &Request| {
                build(
                    highlighter.get_or_insert_with(Highlighter::new),
                    request,
                    limits,
                )
            },
        );
        Self {
            requests,
            results,
            current: RefCell::new(None),
            revision: 0,
        }
    }

    pub fn get(&self, entry: &FileEntry, dark: bool) -> TextPreview {
        // Les images, sons, vidéos et archives ne sont pas lus.
        let known_text = match entry.kind {
            FileKind::Text => true,
            FileKind::Executable | FileKind::Other => false,
            _ => return TextPreview::Unsupported,
        };
        let wanted = Request {
            path: entry.path.clone(),
            modified: entry.modified,
            size: entry.size,
            known_text,
            dark,
            revision: self.revision,
        };

        let mut current = self.current.borrow_mut();
        while let Ok((request, preview)) = self.results.try_recv() {
            if current.as_ref().is_some_and(|(r, _)| *r == request) {
                *current = Some((request, preview));
            }
        }
        match &*current {
            Some((request, preview)) if *request == wanted => preview.clone(),
            known => {
                // Git seul a changé : l'aperçu connu reste en attendant.
                let shown = match known {
                    Some((request, preview)) if request.same_file(&wanted) => preview.clone(),
                    _ => TextPreview::Loading,
                };
                let _ = self.requests.send(wanted.clone());
                *current = Some((wanted, shown.clone()));
                shown
            }
        }
    }

    /// Après une actualisation : le fichier sera relu.
    pub fn forget(&mut self) {
        *self.current.get_mut() = None;
    }

    /// L'état Git a pu changer (retour sur la fenêtre) : l'aperçu est refait,
    /// sans être effacé en attendant.
    pub fn revise(&mut self) {
        self.revision += 1;
    }
}

fn build(highlighter: &Highlighter, request: &Request, limits: read::Limits) -> TextPreview {
    if let Some(snippet) = changes(highlighter, request, limits) {
        return TextPreview::Ready(Arc::new(snippet));
    }
    match read::head(&request.path, request.known_text, limits) {
        Ok(Some(text)) if text.text.trim().is_empty() => TextPreview::Empty,
        Ok(Some(text)) => {
            let mut snippet = highlighter.snippet(&request.path, &text.text, request.dark);
            snippet.truncated = text.truncated;
            TextPreview::Ready(Arc::new(snippet))
        }
        Ok(None) => TextPreview::Unsupported,
        Err(_) => TextPreview::Failed,
    }
}

/// Le texte avec ses changements depuis le dernier commit ; `None` s'il n'a
/// pas changé, hors d'un dépôt, ou si l'une des versions est trop grosse ou
/// n'est pas du texte.
fn changes(highlighter: &Highlighter, request: &Request, limits: read::Limits) -> Option<Snippet> {
    let whole = read::whole(limits);
    if request.size >= whole.bytes {
        return None;
    }
    let committed = committed::read(&request.path, whole.bytes - 1)?;
    let new = read::head(&request.path, request.known_text, whole).ok()??;
    let old = match committed {
        Committed::Absent => String::new(),
        Committed::Content(bytes) => read::text(&bytes, request.known_text, whole)?.text,
    };
    if new.truncated || (old.is_empty() && new.text.trim().is_empty()) {
        return None;
    }
    Some(highlighter.changes(
        &request.path,
        &old,
        &new.text,
        request.dark,
        (limits.lines, limits.bytes),
    ))
}
