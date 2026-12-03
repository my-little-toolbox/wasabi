//! Affichage retenu par chaque dossier, et héritage entre dossiers.
//!
//! La vue, la taille d'icônes et le tri sont **descendants** : un dossier qui
//! n'a pas les siens prend ceux du parent le plus proche qui en a, sinon les
//! valeurs par défaut. Les largeurs de colonnes, elles, restent propres à
//! chaque dossier.
//!
//! [`FolderViews`] : affichages retenus en mémoire, ceux des dossiers en
//! lecture seule (`folders.conf`) ou en cours d'enregistrement dans un
//! `.wasabicfg`. Seuls les dossiers dont l'affichage retenu n'est pas vide
//! y figurent.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::settings::{ColumnWidths, FolderView};

/// Ce qu'un dossier retient de son affichage (`.wasabicfg` ou `folders.conf`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SavedView {
    /// Vue, taille d'icônes et tri propres au dossier. Faux : ceux de `view`
    /// sont ignorés (laissés aux valeurs par défaut), le dossier hérite.
    pub own_layout: bool,
    pub view: FolderView,
}

impl SavedView {
    /// Ce qu'il faut retenir pour que le dossier s'affiche comme `view`,
    /// sachant qu'il hériterait de `inherited` : la vue, la taille et le tri
    /// ne sont retenus que s'ils diffèrent de ceux hérités.
    pub fn of(view: FolderView, inherited: FolderView) -> Self {
        if same_layout(view, inherited) {
            Self::widths(view.widths)
        } else {
            Self {
                own_layout: true,
                view,
            }
        }
    }

    /// Largeurs seules, vue héritée.
    pub fn widths(widths: ColumnWidths) -> Self {
        Self {
            own_layout: false,
            view: FolderView {
                widths,
                ..FolderView::default()
            },
        }
    }

    /// Affichage du dossier, s'il hérite de `inherited`.
    pub fn resolve(self, inherited: FolderView) -> FolderView {
        if self.own_layout {
            self.view
        } else {
            FolderView {
                widths: self.view.widths,
                ..inherited
            }
        }
    }
}

/// Même vue, même taille d'icônes, même tri (largeurs ignorées).
fn same_layout(a: FolderView, b: FolderView) -> bool {
    (a.mode, a.icon_size, a.sort) == (b.mode, b.icon_size, b.sort)
}

/// Vue, taille et tri dont hérite un dossier : ceux du premier de ses parents
/// (`ancestors`, du plus proche au plus lointain) qui a les siens. Largeurs
/// par défaut.
pub fn inherited(ancestors: impl IntoIterator<Item = Option<SavedView>>) -> FolderView {
    ancestors
        .into_iter()
        .flatten()
        .find(|saved| saved.own_layout)
        .map(|saved| FolderView {
            widths: ColumnWidths::default(),
            ..saved.view
        })
        .unwrap_or_default()
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FolderViews {
    views: HashMap<PathBuf, SavedView>,
}

impl FolderViews {
    /// Affichage retenu pour ce dossier.
    pub fn find(&self, path: &Path) -> Option<SavedView> {
        self.views.get(path).copied()
    }

    /// Retient l'affichage du dossier. Vrai si quelque chose a changé.
    pub fn set(&mut self, path: &Path, view: SavedView) -> bool {
        if view == SavedView::default() {
            self.views.remove(path).is_some()
        } else {
            self.views.insert(path.to_path_buf(), view) != Some(view)
        }
    }

    /// Dossiers retenus, triés par chemin (fichier stable d'un enregistrement
    /// à l'autre).
    pub fn sorted(&self) -> Vec<(&Path, SavedView)> {
        let mut list: Vec<_> = self
            .views
            .iter()
            .map(|(path, view)| (path.as_path(), *view))
            .collect();
        list.sort_by(|a, b| a.0.cmp(b.0));
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::settings::{DetailsColumn, IconSize, ViewMode};

    fn details() -> FolderView {
        FolderView {
            mode: ViewMode::Details,
            ..FolderView::default()
        }
    }

    #[test]
    fn keeps_only_what_is_not_empty() {
        let mut views = FolderViews::default();
        let path = Path::new("/a");
        assert_eq!(views.find(path), None);
        assert!(!views.set(path, SavedView::default()));
        assert_eq!(views.sorted().len(), 0);

        let saved = SavedView::of(details(), FolderView::default());
        assert!(views.set(path, saved));
        assert!(!views.set(path, saved));
        assert_eq!(views.find(path), Some(saved));
        assert_eq!(views.find(Path::new("/a/b")), None);

        let large = FolderView {
            icon_size: IconSize::Large,
            ..FolderView::default()
        };
        assert!(views.set(Path::new("/0"), SavedView::of(large, details())));
        assert_eq!(views.sorted()[0].0, Path::new("/0"));

        // Plus rien de propre : le dossier est oublié.
        assert!(views.set(path, SavedView::default()));
        assert_eq!(views.sorted().len(), 1);
    }

    #[test]
    fn layout_is_inherited_but_not_widths() {
        let mut wide = details();
        wide.widths.set(DetailsColumn::Name, 400);
        let parent = SavedView::of(wide, FolderView::default());
        assert!(parent.own_layout);

        // Le plus proche des parents qui a sa vue l'emporte.
        let inherited = inherited([None, Some(SavedView::widths(wide.widths)), Some(parent)]);
        assert_eq!(inherited, details());
        assert_eq!(super::inherited([None, None]), FolderView::default());

        // Même vue que celle héritée : seules les largeurs sont retenues.
        let mut child = inherited;
        child.widths.set(DetailsColumn::Size, 90);
        let saved = SavedView::of(child, inherited);
        assert!(!saved.own_layout);
        assert_eq!(saved.view.mode, ViewMode::Icons);
        assert_eq!(saved.resolve(inherited), child);

        // Retour aux valeurs par défaut sous un parent en « Détails » : c'est
        // une vue propre, à retenir.
        let saved = SavedView::of(FolderView::default(), inherited);
        assert!(saved.own_layout);
        assert_ne!(saved, SavedView::default());
        assert_eq!(saved.resolve(inherited), FolderView::default());
    }
}
