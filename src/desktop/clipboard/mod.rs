//! Presse-papiers du système pour les fichiers (X11 seulement) : ce que
//! Wasabi copie ou coupe est proposé aux autres applications, et ce qu'elles
//! ont copié se colle dans Wasabi. Voir [`x11`].
//!
//! Aucune dépendance à egui : l'application demande, puis relève les
//! réponses à chaque image.

mod x11;

use std::sync::Arc;
use std::time::Duration;

use crate::model::clipboard::FileClip;

/// Au-delà, une application qui ne répond pas est abandonnée.
const FETCH_TIMEOUT: Duration = Duration::from_secs(3);

pub struct SystemClipboard {
    x11: Arc<x11::X11>,
}

impl SystemClipboard {
    /// `None` sans serveur X joignable. `wake` réveille l'interface quand
    /// quelque chose change.
    pub fn connect(wake: impl Fn() + Send + 'static) -> Option<Self> {
        let x11 = Arc::new(x11::X11::connect()?);
        let served = x11.clone();
        std::thread::spawn(move || served.serve(&wake));
        Some(Self { x11 })
    }

    /// Wasabi prend le presse-papiers avec ces fichiers.
    pub fn offer(&self, clip: FileClip) {
        self.x11.offer(clip);
    }

    /// Vide le presse-papiers, à qui qu'il soit.
    pub fn clear(&self) {
        self.x11.clear();
    }

    /// Vrai une fois après que Wasabi a perdu le presse-papiers.
    pub fn take_lost(&self) -> bool {
        std::mem::take(&mut self.x11.state().lost)
    }

    /// Une autre application y propose-t-elle des fichiers ? Sans moyen de
    /// le savoir (pas d'extension XFixes), on suppose que oui.
    pub fn files_elsewhere(&self) -> bool {
        !self.x11.watching || self.x11.state().files_elsewhere
    }

    /// Demande ce qu'une autre application a mis dans le presse-papiers.
    pub fn fetch(&self) {
        self.x11.fetch();
    }

    /// Fin de la lecture demandée par [`fetch`](Self::fetch) : les fichiers,
    /// ou `None` s'il n'y en a pas (ou sans réponse à temps).
    pub fn take_fetched(&self) -> Option<Option<FileClip>> {
        let mut state = self.x11.state();
        if let Some(fetched) = state.fetched.take() {
            return Some(fetched);
        }
        if state
            .fetch
            .as_ref()
            .is_some_and(|f| f.started.elapsed() > FETCH_TIMEOUT)
        {
            state.fetch = None;
            return Some(None);
        }
        None
    }
}
