//! Préférences d'affichage.

use std::ffi::OsStr;

use super::always_shown::AlwaysShown;
use super::editor::Editor;
use super::integration::Integrations;
use super::palette::Palette;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewMode {
    #[default]
    Icons,
    Details,
}

/// Tailles d'icônes de la vue « Icônes », en points à l'écran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IconSize {
    Small,
    #[default]
    Medium,
    Large,
    ExtraLarge,
}

impl IconSize {
    pub const ALL: [Self; 4] = [Self::Small, Self::Medium, Self::Large, Self::ExtraLarge];

    pub fn points(self) -> f32 {
        match self {
            Self::Small => 32.0,
            Self::Medium => 64.0,
            Self::Large => 128.0,
            Self::ExtraLarge => 256.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Small => "Petites icônes",
            Self::Medium => "Icônes moyennes",
            Self::Large => "Grandes icônes",
            Self::ExtraLarge => "Très grandes icônes",
        }
    }

    /// Taille suivante (`step > 0`) ou précédente, sans dépasser les bornes.
    pub fn step(self, step: i32) -> Self {
        let index = Self::ALL.iter().position(|&s| s == self).unwrap_or(0);
        let last = Self::ALL.len() as i32 - 1;
        Self::ALL[(index as i32 + step).clamp(0, last) as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortColumn {
    #[default]
    Name,
    Size,
    Type,
    Modified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sort {
    pub column: SortColumn,
    pub ascending: bool,
}

impl Default for Sort {
    fn default() -> Self {
        Self {
            column: SortColumn::Name,
            ascending: true,
        }
    }
}

impl Sort {
    /// Clic sur un en-tête : inverse le sens, ou change de colonne.
    pub fn toggle(&mut self, column: SortColumn) {
        if self.column == column {
            self.ascending = !self.ascending;
        } else {
            *self = Self {
                column,
                ascending: true,
            };
        }
    }
}

/// Colonnes de la vue « Détails », de gauche à droite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DetailsColumn {
    Name,
    Size,
    /// Lignes ajoutées et retirées (Git), affichée seulement dans un dépôt.
    GitLines,
    Type,
    Modified,
}

impl DetailsColumn {
    pub const ALL: [Self; 5] = [
        Self::Name,
        Self::Size,
        Self::GitLines,
        Self::Type,
        Self::Modified,
    ];

    fn index(self) -> usize {
        self as usize
    }
}

/// Largeurs des colonnes de la vue « Détails », en points entiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColumnWidths([u16; 5]);

impl ColumnWidths {
    /// Largeur minimale : de quoi saisir la colonne et deviner son titre.
    pub const MIN: u16 = 30;
    pub const MAX: u16 = 2000;
    const DEFAULT: [u16; 5] = [200, 70, 90, 130, 130];

    pub fn get(self, column: DetailsColumn) -> u16 {
        self.0[column.index()]
    }

    /// Fixe la largeur, ramenée entre `MIN` et `MAX`.
    pub fn set(&mut self, column: DetailsColumn, width: u16) {
        self.0[column.index()] = width.clamp(Self::MIN, Self::MAX);
    }

    pub fn default_width(column: DetailsColumn) -> u16 {
        Self::DEFAULT[column.index()]
    }
}

impl Default for ColumnWidths {
    fn default() -> Self {
        Self(Self::DEFAULT)
    }
}

/// Affichage propre à un dossier : chaque dossier se souvient du sien.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FolderView {
    pub mode: ViewMode,
    pub icon_size: IconSize,
    pub sort: Sort,
    /// Largeurs des colonnes de la vue « Détails ».
    pub widths: ColumnWidths,
}

/// D'où viennent les icônes qui ont un nom dans la norme freedesktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IconSource {
    /// Thème d'icônes du bureau, complété par celles de Wasabi.
    #[default]
    Desktop,
    Wasabi,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Settings {
    /// Jeu de couleurs de l'interface.
    pub palette: &'static Palette,
    /// Icônes du bureau (par défaut) ou de Wasabi.
    pub icons: IconSource,
    /// Affichage du dossier courant : enregistré par dossier
    /// (`fs/folder_views.rs`), pas dans les préférences.
    pub view: FolderView,
    pub show_hidden: bool,
    /// Éléments cachés affichés même sans `show_hidden`.
    pub always_shown: AlwaysShown,
    /// Arborescence complète (racine `/`) plutôt que le dossier personnel
    /// seul (par défaut).
    pub full_tree: bool,
    /// « Ne plus demander » : ne plus proposer d'ajouter `.wasabicfg` au
    /// `.gitignore` global.
    pub gitignore_declined: bool,
    /// Barre des favoris masquée (affichée par défaut).
    pub hide_bookmarks_bar: bool,
    /// Intégrations d'outils (onglet « Intégrations »), actives par défaut.
    pub integrations: Integrations,
    /// Éditeur de texte (onglet « Éditeur »), `nano` dans le terminal par
    /// défaut.
    pub editor: Editor,
    /// Chercher une version plus récente au démarrage (boîte « À propos »).
    /// Non par défaut : Wasabi n'appelle pas GitHub de lui-même.
    pub check_updates: bool,
    /// Ne plus proposer d'ajouter l'AppImage au menu des applications.
    pub launcher_declined: bool,
}

impl Settings {
    /// Un élément caché de ce nom est-il affiché ?
    pub fn shows_hidden(&self, name: &OsStr) -> bool {
        self.show_hidden || self.always_shown.contains(name)
    }

    /// Partie enregistrée dans `preferences.conf`.
    pub fn persistent(&self) -> Self {
        Self {
            view: FolderView::default(),
            ..self.clone()
        }
    }
}
