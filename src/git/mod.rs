//! État Git du dossier affiché et du fichier sélectionné, via la commande
//! `git`. Lecture seule, sauf à la demande de l'utilisateur : changer de
//! branche ou en supprimer une (`branches.rs`), compléter le `.gitignore`
//! global (`excludes.rs`).

mod badges;
pub mod branches;
mod command;
pub mod committed;
pub mod excludes;
mod file;
mod lines;
mod marks;
mod porcelain;
mod repository;
mod service;
#[cfg(test)]
mod tests;

pub use lines::{LineCounts, Lines};
pub use marks::{Mark, Marks};
pub use service::{GitService, Marker};

use std::sync::Arc;

/// État d'un dépôt.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RepoStatus {
    /// Nom de la branche, ou début du commit si la tête est détachée.
    pub branch: String,
    pub detached: bool,
    /// La branche suit-elle une branche distante ?
    pub upstream: bool,
    /// Commits à pousser et à tirer (d'après le dernier `fetch`).
    pub ahead: u64,
    pub behind: u64,
    /// Fichiers modifiés, ajoutés, supprimés ou non suivis.
    pub changes: usize,
    pub conflicts: usize,
    /// Fichiers non commités ou non poussés.
    pub marks: Arc<Marks>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepoState {
    Conflict,
    ToCommit,
    ToPush,
    Behind,
    UpToDate,
}

impl RepoStatus {
    /// L'état le plus pressant.
    pub fn state(&self) -> RepoState {
        if self.conflicts > 0 {
            RepoState::Conflict
        } else if self.changes > 0 {
            RepoState::ToCommit
        } else if self.ahead > 0 {
            RepoState::ToPush
        } else if self.behind > 0 {
            RepoState::Behind
        } else {
            RepoState::UpToDate
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileState {
    Clean,
    Modified,
    Added,
    Deleted,
    Renamed,
    Untracked,
    Ignored,
    Conflict,
}

/// État d'un fichier, ou cumul du contenu d'un dossier.
#[derive(Debug, Clone, PartialEq)]
pub struct FileStatus {
    pub state: FileState,
    /// Des changements sont indexés (`git add`).
    pub staged: bool,
    /// Des changements ne le sont pas encore.
    pub unstaged: bool,
    /// Lignes ajoutées et retirées depuis le dernier commit.
    pub added: u64,
    pub removed: u64,
    /// Contenu binaire ou trop volumineux : le compte de lignes est partiel.
    pub partial: bool,
    /// Pour un dossier : nombre de fichiers touchés.
    pub files: usize,
}

impl FileStatus {
    fn only(state: FileState) -> Self {
        Self {
            state,
            staged: false,
            unstaged: false,
            added: 0,
            removed: 0,
            partial: false,
            files: 0,
        }
    }
}
