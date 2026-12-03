//! Intégrations d'outils de développement : boutons de la barre d'outils
//! propres à un type de projet. Chacune s'active ou se désactive dans
//! l'onglet « Intégrations » des préférences ; toutes le sont par défaut,
//! sauf les expérimentales.
//!
//! Nouvelle intégration : une variante, son `id` (clé de
//! `preferences.conf`) et son libellé ; la case et l'enregistrement suivent.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Integration {
    /// Serveur et proxy de la CLI Symfony à la racine d'un projet PHP.
    Symfony,
    /// `cargo run` dans le terminal à la racine d'un projet Rust.
    Cargo,
    /// `yarn build` et `yarn watch` à la racine d'un projet Yarn.
    Yarn,
}

impl Integration {
    pub const ALL: [Self; 3] = [Self::Symfony, Self::Cargo, Self::Yarn];

    /// Nom dans `preferences.conf` (`integration.<id>=true|false`).
    pub fn id(self) -> &'static str {
        match self {
            Self::Symfony => "symfony",
            Self::Cargo => "cargo",
            Self::Yarn => "yarn",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Symfony => "PHP / Symfony",
            Self::Cargo => "Rust / Cargo",
            Self::Yarn => "JavaScript / Yarn",
        }
    }

    /// Ce que l'intégration ajoute, en infobulle de sa case.
    pub fn description(self) -> &'static str {
        match self {
            Self::Symfony => {
                "Boutons « Serveur » et « Proxy » (CLI symfony) à la racine \
                 d'un projet PHP (composer.json)"
            }
            Self::Cargo => {
                "Bouton « Lancer » (cargo run dans le terminal) à la racine \
                 d'un projet Rust (Cargo.toml)"
            }
            Self::Yarn => {
                "Bouton « Compiler » (yarn build, ou yarn watch au choix) à la \
                 racine d'un projet Yarn (yarn.lock)"
            }
        }
    }

    /// Encore à l'essai : désactivée par défaut, signalée comme telle dans
    /// les préférences.
    pub fn experimental(self) -> bool {
        matches!(self, Self::Yarn)
    }

    pub fn enabled_by_default(self) -> bool {
        !self.experimental()
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|i| i.id() == id)
    }
}

/// Intégrations dont l'état diffère de leur défaut
/// (`Integration::enabled_by_default`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Integrations {
    changed: Vec<Integration>,
}

impl Integrations {
    pub fn enabled(&self, integration: Integration) -> bool {
        integration.enabled_by_default() != self.changed.contains(&integration)
    }

    pub fn set(&mut self, integration: Integration, enabled: bool) {
        self.changed.retain(|&i| i != integration);
        if enabled != integration.enabled_by_default() {
            self.changed.push(integration);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enabled_by_default() {
        let mut integrations = Integrations::default();
        assert!(integrations.enabled(Integration::Symfony));
        integrations.set(Integration::Symfony, false);
        integrations.set(Integration::Symfony, false);
        assert!(!integrations.enabled(Integration::Symfony));
        integrations.set(Integration::Symfony, true);
        assert_eq!(integrations, Integrations::default());
    }

    #[test]
    fn experimental_ones_are_disabled_by_default() {
        let mut integrations = Integrations::default();
        assert!(Integration::Yarn.experimental());
        assert!(!integrations.enabled(Integration::Yarn));
        assert!(integrations.enabled(Integration::Cargo));
        integrations.set(Integration::Yarn, true);
        assert!(integrations.enabled(Integration::Yarn));
        integrations.set(Integration::Yarn, false);
        assert_eq!(integrations, Integrations::default());
    }

    #[test]
    fn ids_are_unique_and_found_again() {
        for integration in Integration::ALL {
            assert_eq!(Integration::from_id(integration.id()), Some(integration));
        }
        assert_eq!(Integration::from_id("inconnue"), None);
    }
}
