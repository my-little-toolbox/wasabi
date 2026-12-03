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
}

pub struct TextPreviews {
    requests: Sender<Request>,
    results: Receiver<(Request, TextPreview)>,
    current: RefCell<Option<(Request, TextPreview)>>,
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
                *current = Some((wanted, TextPreview::Loading));
                TextPreview::Loading
            }
        }
    }

    /// Après une actualisation : le fichier sera relu.
    pub fn forget(&mut self) {
        *self.current.get_mut() = None;
    }
}

fn build(highlighter: &Highlighter, request: &Request, limits: read::Limits) -> TextPreview {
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
