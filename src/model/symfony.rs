//! Serveur web et proxy local de la CLI Symfony (boutons de la barre
//! d'outils dans un projet PHP).

/// Démon de la CLI Symfony.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Daemon {
    /// `symfony server:*`, propre au projet.
    Server,
    /// `symfony proxy:*`, commun à toute la session.
    Proxy,
}

impl Daemon {
    pub fn label(self) -> &'static str {
        match self {
            Daemon::Server => "Serveur",
            Daemon::Proxy => "Proxy",
        }
    }
}

/// Ce que montre le bouton d'un démon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DaemonState {
    /// Pas encore lu, ou illisible.
    Unknown,
    /// La CLI `symfony` est introuvable.
    Missing,
    Stopped,
    Running,
    /// Démarrage (`starting`) ou arrêt demandé, en attente du résultat.
    Busy {
        starting: bool,
    },
}
