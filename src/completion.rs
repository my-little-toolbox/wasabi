//! Propositions de la barre d'adresse, préparées par un fil : un dossier peut
//! avoir des dizaines de milliers d'éléments, ou être sur un montage lent.
//!
//! Le fil garde le contenu du dernier dossier lu (relu s'il date un peu) et
//! ne traite que la dernière demande (frappe rapide).

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui::Context;

use crate::fs::completion::{Candidate, Listing};
use crate::model::always_shown::AlwaysShown;
use crate::model::settings::Settings;
use crate::util::worker;

/// Au-delà, le dossier est relu : il a pu changer.
const MAX_AGE: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Eq)]
struct Request {
    folder: PathBuf,
    word: String,
    show_hidden: bool,
    always_shown: AlwaysShown,
}

pub struct Completions {
    requests: Sender<Request>,
    results: Receiver<(Request, Vec<Candidate>)>,
    state: RefCell<State>,
}

#[derive(Default)]
struct State {
    /// Dernière demande envoyée.
    sent: Option<Request>,
    /// Dernière réponse reçue.
    received: Option<(Request, Vec<Candidate>)>,
}

impl Completions {
    pub fn new(ctx: &Context) -> Self {
        let mut cache: Option<(PathBuf, Instant, Listing)> = None;
        let (requests, results) = worker::latest(ctx, Vec::new, move |request: &Request| {
            let fresh = cache
                .as_ref()
                .is_some_and(|(dir, at, _)| *dir == request.folder && at.elapsed() < MAX_AGE);
            if !fresh {
                cache = Listing::read(&request.folder)
                    .ok()
                    .map(|l| (request.folder.clone(), Instant::now(), l));
            }
            cache
                .as_ref()
                .filter(|(dir, _, _)| *dir == request.folder)
                .map(|(_, _, listing)| {
                    listing.matching(&request.word, |name| {
                        request.show_hidden || request.always_shown.contains(name)
                    })
                })
                .unwrap_or_default()
        });
        Self {
            requests,
            results,
            state: RefCell::default(),
        }
    }

    /// Éléments de `folder` qui commencent par `word`. En attendant la
    /// réponse, les propositions précédentes du même dossier qui conviennent
    /// encore (au plus dix : rien de coûteux).
    pub fn get(&self, folder: PathBuf, word: &str, settings: &Settings) -> Vec<Candidate> {
        let wanted = Request {
            folder,
            word: word.to_owned(),
            show_hidden: settings.show_hidden,
            always_shown: settings.always_shown.clone(),
        };
        let mut state = self.state.borrow_mut();
        let State { sent, received } = &mut *state;
        while let Ok(result) = self.results.try_recv() {
            *received = Some(result);
        }
        if sent.as_ref() != Some(&wanted) {
            let _ = self.requests.send(wanted.clone());
            *sent = Some(wanted.clone());
        }
        match received {
            Some((request, found)) if *request == wanted => found.clone(),
            Some((request, found)) if request.folder == wanted.folder => {
                let lower = word.to_lowercase();
                found
                    .iter()
                    .filter(|c| c.name.to_lowercase().starts_with(&lower))
                    .cloned()
                    .collect()
            }
            _ => Vec::new(),
        }
    }
}
