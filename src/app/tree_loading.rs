//! Lecture des dossiers de l'arborescence en arrière-plan.
//!
//! Pour chaque dossier : d'abord la liste de ses sous-dossiers (affichée tout
//! de suite), puis, pour chacun, s'il a lui-même des sous-dossiers (la case
//! [+]). Ce second temps lit autant de dossiers qu'il y a d'enfants : il ne
//! doit pas retarder le premier.
//!
//! Un fil par dossier : une lecture bloquée sur un montage mort ne retient pas
//! les autres. Seule la dernière demande pour un dossier compte.

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui::Context;

use crate::fs::tree::{self, Subdirs, TreeNode};

/// Les sondages sont envoyés par lots, à cet intervalle : les cases [+]
/// apparaissent au fur et à mesure, sans un message (et un passage sur tous
/// les enfants) par sous-dossier.
const PROBES_EVERY: Duration = Duration::from_millis(100);

enum Reply {
    Listing(io::Result<Vec<PathBuf>>),
    Probes(Vec<(PathBuf, Subdirs)>),
    /// Plus rien à venir pour cette demande.
    Done,
}

pub struct TreeLoader {
    next_id: u64,
    /// Dernière demande de chaque dossier en cours de lecture.
    latest: HashMap<PathBuf, u64>,
    sender: Sender<(PathBuf, u64, Reply)>,
    receiver: Receiver<(PathBuf, u64, Reply)>,
    ctx: Context,
}

impl TreeLoader {
    pub fn new(ctx: &Context) -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            next_id: 0,
            latest: HashMap::new(),
            sender,
            receiver,
            ctx: ctx.clone(),
        }
    }

    pub fn request(&mut self, dirs: impl IntoIterator<Item = PathBuf>) {
        for dir in dirs {
            self.next_id += 1;
            let id = self.next_id;
            self.latest.insert(dir.clone(), id);
            let (sender, ctx) = (self.sender.clone(), self.ctx.clone());
            std::thread::spawn(move || read(dir, id, &sender, &ctx));
        }
    }

    /// Applique à `root` ce qui est arrivé. Attend au plus `wait` que toutes
    /// les lectures en cours finissent : une lecture rapide s'affiche ainsi
    /// sans passer par l'état « lecture ».
    pub fn apply(&mut self, root: &mut TreeNode, wait: Duration) {
        let deadline = Instant::now() + wait;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let message = if self.latest.is_empty() || remaining.is_zero() {
                self.receiver.try_recv().ok()
            } else {
                self.receiver.recv_timeout(remaining).ok()
            };
            let Some((dir, id, reply)) = message else {
                return;
            };
            // Réponse à une demande dépassée.
            if self.latest.get(&dir) != Some(&id) {
                continue;
            }
            match reply {
                Reply::Listing(listing) => root.apply_listing(&dir, listing),
                Reply::Probes(probes) => root.apply_probes(&dir, probes),
                Reply::Done => {
                    self.latest.remove(&dir);
                }
            }
        }
    }
}

fn read(dir: PathBuf, id: u64, sender: &Sender<(PathBuf, u64, Reply)>, ctx: &Context) {
    let send = |reply| {
        let sent = sender.send((dir.clone(), id, reply)).is_ok();
        ctx.request_repaint();
        sent
    };
    let listing = tree::list(&dir);
    let children = listing.as_ref().map(Vec::clone).unwrap_or_default();
    if !send(Reply::Listing(listing)) {
        return;
    }
    let mut probes = Vec::new();
    let mut last_sent = Instant::now();
    for child in &children {
        probes.push((child.clone(), tree::probe(child)));
        if last_sent.elapsed() >= PROBES_EVERY {
            if !send(Reply::Probes(std::mem::take(&mut probes))) {
                return;
            }
            last_sent = Instant::now();
        }
    }
    if !probes.is_empty() && !send(Reply::Probes(probes)) {
        return;
    }
    send(Reply::Done);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_in_the_background() {
        let base = std::env::temp_dir().join(format!("wasabi-treeload-{}", std::process::id()));
        std::fs::create_dir_all(base.join("a/b")).unwrap();
        std::fs::create_dir_all(base.join("vide")).unwrap();
        let mut root = TreeNode::new(base.clone());
        let mut loader = TreeLoader::new(&Context::default());

        loader.request(root.expand());
        // Une seconde demande du même dossier rend la première caduque.
        loader.request(Some(root.reopen()));
        loader.apply(&mut root, Duration::from_secs(5));
        assert!(loader.latest.is_empty());
        assert!(!root.loading);
        let names: Vec<&str> = root
            .children
            .iter()
            .flatten()
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(names, ["a", "vide"]);
        assert!(root.find(&base.join("a")).unwrap().is_expandable(|_| false));
        assert!(
            !root
                .find(&base.join("vide"))
                .unwrap()
                .is_expandable(|_| true)
        );
        std::fs::remove_dir_all(base).unwrap();
    }
}
