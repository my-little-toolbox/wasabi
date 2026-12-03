//! Description d'une action longue, telle que l'interface l'affiche.

use std::time::Duration;

use crate::util::format;

pub type TaskId = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    /// Attend la fin d'une tâche qui touche aux mêmes dossiers.
    #[default]
    Waiting,
    /// Mesure du volume à copier.
    Preparing,
    Running,
    Cancelling,
}

#[derive(Debug, Clone, Default)]
pub struct Progress {
    pub items_done: usize,
    pub items_total: usize,
    /// Octets à recopier (nul si tout reste sur le même disque).
    pub bytes_done: u64,
    pub bytes_total: u64,
    /// Fichier en cours de traitement.
    pub current: String,
}

impl Progress {
    /// Avancement entre 0 et 1.
    pub fn fraction(&self) -> f32 {
        /// Poids d'un élément, pour compter aussi les renommages instantanés.
        const ITEM_WEIGHT: u64 = 4096;
        let total = self.bytes_total + self.items_total as u64 * ITEM_WEIGHT;
        let done = self.bytes_done + self.items_done as u64 * ITEM_WEIGHT;
        if total == 0 {
            0.0
        } else {
            (done as f64 / total as f64).min(1.0) as f32
        }
    }
}

/// Photographie d'une tâche à un instant donné.
#[derive(Debug, Clone)]
pub struct TaskInfo {
    pub id: TaskId,
    /// Nature de l'action, pour le titre de la fenêtre.
    pub label: &'static str,
    pub title: String,
    pub phase: Phase,
    pub progress: Progress,
    /// Temps écoulé depuis la demande.
    pub age: Duration,
}

impl TaskInfo {
    /// Résumé chiffré de l'avancement.
    pub fn status(&self) -> String {
        let p = &self.progress;
        match self.phase {
            Phase::Waiting => "En attente d'une autre action…".to_owned(),
            Phase::Preparing => "Préparation…".to_owned(),
            Phase::Cancelling => "Annulation…".to_owned(),
            Phase::Running => {
                // Arrondi vers le bas : « 100 % » seulement quand c'est fini.
                let percent = (p.fraction() * 100.0) as u32;
                let mut text = format!("{percent} % — {} sur {}", p.items_done, p.items_total);
                if p.bytes_total > 0 {
                    text += &format!(
                        " — {} sur {}",
                        format::size(p.bytes_done.min(p.bytes_total)),
                        format::size(p.bytes_total)
                    );
                }
                text
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fraction_stays_in_range() {
        let mut p = Progress::default();
        assert_eq!(p.fraction(), 0.0);
        p.items_total = 2;
        p.items_done = 1;
        assert_eq!(p.fraction(), 0.5);
        p.bytes_done = u64::MAX / 2;
        assert_eq!(p.fraction(), 1.0);
    }
}
