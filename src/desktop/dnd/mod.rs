//! Glisser-déposer avec les autres applications (X11 seulement).
//!
//! - **Vers Wasabi** : winit reçoit les fichiers, mais sans la position du
//!   dépôt ; [`Dnd::pointer`] la lit sur le serveur X.
//! - **Depuis Wasabi** : winit ne sait pas lancer un glisser vers le système.
//!   [`Dnd`] joue le rôle de source XDND quand un glisser interne sort de la
//!   fenêtre (voir [`xdnd`]).
//!
//! Aucune dépendance à egui : l'application passe la position et reçoit des
//! états.

mod xdnd;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use raw_window_handle::RawWindowHandle;

pub use xdnd::Pointer;
use xdnd::{Under, X11};

use crate::fs::uri::file_uri;

/// Au-delà, une cible qui n'a jamais dit « terminé » est oubliée.
const FINISH_TIMEOUT: Duration = Duration::from_secs(30);

/// Glisser vers une autre application, en cours.
struct Outgoing {
    /// Cible actuelle et sa version du protocole.
    target: Option<(u32, u32)>,
    /// Dernière position envoyée (écran) et action demandée.
    sent: Option<(i16, i16, bool)>,
}

/// Fin d'un glisser vers l'extérieur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Déposé ; la cible a déplacé (`true`) ou copié.
    Finished { moved: bool },
    /// Abandonné, ou sans réponse de la cible.
    Abandoned,
}

pub struct Dnd {
    x11: Arc<X11>,
    outgoing: Option<Outgoing>,
    /// Déposé, en attente du « terminé » de la cible.
    dropped: Option<Instant>,
}

impl Dnd {
    /// `None` hors X11 (Wayland natif) ou sans serveur joignable.
    pub fn connect(window: RawWindowHandle, wake: impl Fn() + Send + 'static) -> Option<Self> {
        let window = match window {
            RawWindowHandle::Xlib(handle) => u32::try_from(handle.window).ok()?,
            RawWindowHandle::Xcb(handle) => handle.window.get(),
            _ => return None,
        };
        let x11 = X11::connect(window)?;
        let served = x11.clone();
        std::thread::spawn(move || served.serve(&wake));
        Some(Self {
            x11,
            outgoing: None,
            dropped: None,
        })
    }

    pub fn pointer(&self) -> Option<Pointer> {
        self.x11.pointer()
    }

    /// Un glisser vers l'extérieur est en cours (pas encore déposé).
    pub fn is_dragging_out(&self) -> bool {
        self.outgoing.is_some()
    }

    /// La cible actuelle accepte-t-elle le dépôt ?
    pub fn accepted(&self) -> bool {
        let target = self.outgoing.as_ref().and_then(|o| o.target);
        let status = self.x11.replies().status;
        matches!((target, status), (Some((t, _)), Some((s, true, _))) if t == s)
    }

    /// Pointeur hors de la fenêtre, bouton enfoncé : suit la cible sous le
    /// pointeur. Le premier appel prend la sélection XDND avec `paths`.
    /// Renvoie faux si le pointeur est revenu au-dessus de Wasabi.
    pub fn drag_out(&mut self, paths: &[PathBuf], pointer: &Pointer) -> bool {
        let under = self.x11.under(pointer.root_x, pointer.root_y);
        if under == Under::Ours {
            self.cancel();
            return false;
        }
        let outgoing = self.outgoing.get_or_insert_with(|| {
            self.x11.offer(uri_list(paths));
            self.x11.grab_keyboard(true);
            Outgoing {
                target: None,
                sent: None,
            }
        });
        let target = match under {
            Under::Target(window, version) => Some((window, version)),
            Under::Ours | Under::Nothing => None,
        };
        if outgoing.target != target {
            if let Some((old, _)) = outgoing.target {
                self.x11.leave(old);
            }
            if let Some((new, version)) = target {
                self.x11.enter(new, version);
            }
            outgoing.target = target;
            outgoing.sent = None;
        }
        let position = (pointer.root_x, pointer.root_y, pointer.shift);
        if let Some((window, _)) = target
            && outgoing.sent != Some(position)
        {
            self.x11
                .position(window, pointer.root_x, pointer.root_y, pointer.shift);
            outgoing.sent = Some(position);
        }
        true
    }

    /// Échap a été pressé pendant le glisser vers l'extérieur.
    pub fn escape_pressed(&self) -> bool {
        self.outgoing.is_some() && self.x11.replies().escape
    }

    /// Bouton relâché : dépose sur la cible si elle accepte.
    pub fn release(&mut self) {
        let accepted = self.accepted();
        let Some(outgoing) = self.outgoing.take() else {
            return;
        };
        self.x11.grab_keyboard(false);
        match outgoing.target {
            Some((window, _)) if accepted => {
                self.x11.drop_on(window);
                self.dropped = Some(Instant::now());
            }
            Some((window, _)) => self.x11.leave(window),
            None => {}
        }
    }

    /// Abandon (Échap, retour au-dessus de Wasabi).
    pub fn cancel(&mut self) {
        let Some(outgoing) = self.outgoing.take() else {
            return;
        };
        self.x11.grab_keyboard(false);
        if let Some((window, _)) = outgoing.target {
            self.x11.leave(window);
        }
    }

    /// Fin d'un dépôt vers l'extérieur, une seule fois.
    pub fn take_outcome(&mut self) -> Option<Outcome> {
        let since = self.dropped?;
        if let Some(moved) = self.x11.replies().finished.take() {
            self.dropped = None;
            return Some(Outcome::Finished { moved });
        }
        (since.elapsed() > FINISH_TIMEOUT).then(|| {
            self.dropped = None;
            Outcome::Abandoned
        })
    }
}

/// `text/uri-list` : une URI par ligne, terminée par CR LF.
fn uri_list(paths: &[PathBuf]) -> Vec<u8> {
    paths
        .iter()
        .map(|p| format!("{}\r\n", file_uri(p)))
        .collect::<String>()
        .into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_uris_like_the_specification() {
        let paths = [PathBuf::from("/a b/c"), PathBuf::from("/日本")];
        assert_eq!(
            uri_list(&paths),
            b"file:///a%20b/c\r\nfile:///%E6%97%A5%E6%9C%AC\r\n"
        );
    }
}
