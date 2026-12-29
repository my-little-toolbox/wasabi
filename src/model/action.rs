//! Tout ce que l'interface peut demander à l'application.
//!
//! Les widgets ne modifient jamais l'état : ils émettent des actions.
//! Pour ajouter une fonctionnalité, on ajoute une variante ici puis son
//! traitement dans `app/actions.rs`.

use std::path::PathBuf;

use super::bookmarks::ItemId;
use super::clipboard::{FileClip, OnConflict};
use super::integration::Integration;
use super::palette::Palette;
use super::properties::Change;
use super::settings::{DetailsColumn, IconSize, IconSource, SortColumn, ViewMode};
use super::symfony::Daemon;
use super::task::TaskId;
use super::terminal::{TerminalCommand, TerminalId};
use super::yarn::YarnRequest;
use crate::git::branches::Branch;

#[derive(Debug, Clone)]
pub enum Action {
    // Navigation
    Navigate(PathBuf),
    /// Texte saisi dans la barre d'adresse.
    GoToAddress(String),
    Back,
    Forward,
    Up,
    Home,
    Refresh,

    // Arborescence
    ToggleNode(PathBuf),

    /// Ouvre un nœud (survol prolongé pendant un glisser).
    ExpandNode(PathBuf),

    // Sélection et ouverture
    /// Clic sur un élément ; `toggle` = Ctrl, `range` = Maj.
    Click {
        path: PathBuf,
        toggle: bool,
        range: bool,
    },
    SetSelection(Vec<PathBuf>),
    SelectAll,
    ClearSelection,
    /// Déplace la sélection de n éléments (clavier).
    MoveSelection {
        delta: isize,
        extend: bool,
    },
    SelectFirst {
        extend: bool,
    },
    SelectLast {
        extend: bool,
    },
    // Fichiers
    Move {
        sources: Vec<PathBuf>,
        destination: PathBuf,
    },
    /// Enregistrement direct déposé par une autre application (un
    /// archiveur) : dossier où elle doit écrire, ou `None` pour refuser.
    DirectSave(Option<PathBuf>),
    /// Demande le nom du dossier à créer dans `parent`.
    AskNewFolder(PathBuf),
    CreateFolder {
        parent: PathBuf,
        name: String,
    },
    /// Ouvre la boîte « Renommer » pour ces éléments (un nom à saisir, ou
    /// une règle pour plusieurs).
    AskRename(Vec<PathBuf>),
    /// Renomme chaque élément, dans son dossier, dans cet ordre (chemin
    /// actuel, nouveau nom), en arrière-plan.
    Rename(Vec<(PathBuf, String)>),
    /// Met des éléments dans le presse-papiers, à copier au prochain
    /// « Coller » (ici ou dans une autre application).
    Copy(Vec<PathBuf>),
    /// Met des éléments dans le presse-papiers, à déplacer au prochain
    /// « Coller ».
    Cut(Vec<PathBuf>),
    /// Colle dans ce dossier les fichiers du presse-papiers.
    Paste(PathBuf),
    /// Colle ces fichiers, avec la réponse choisie pour les noms déjà pris.
    PasteFiles {
        clip: FileClip,
        destination: PathBuf,
        on_conflict: OnConflict,
    },
    /// Retire des éléments : à la corbeille tout de suite, définitivement
    /// après confirmation.
    AskDelete {
        paths: Vec<PathBuf>,
        permanent: bool,
    },
    Delete {
        paths: Vec<PathBuf>,
        permanent: bool,
    },
    /// Remet ces éléments de la corbeille à leur emplacement d'origine.
    Restore(Vec<PathBuf>),
    /// Demande confirmation avant de vider la corbeille.
    AskEmptyTrash,
    EmptyTrash,
    Open(PathBuf),
    OpenSelected,
    /// Ouvre ces éléments avec l'application d'identifiant `app` (fichier
    /// `.desktop`), parmi celles proposées par « Ouvrir avec ».
    OpenWith {
        app: String,
        paths: Vec<PathBuf>,
    },
    /// Lance l'éditeur de texte de l'utilisateur depuis `folder`, sur
    /// `files` (aucun : l'éditeur seul). Dans le terminal, en plein écran,
    /// si c'est un éditeur en ligne de commande.
    OpenInEditor {
        folder: PathBuf,
        files: Vec<PathBuf>,
    },
    /// Montre cet élément en mode « aperçu » (menu contextuel).
    Preview(PathBuf),
    /// Entre en mode « aperçu » sur l'élément sélectionné, ou en sort.
    TogglePreview,
    ClosePreview,
    /// Mode « aperçu » : élément suivant (1) ou précédent (-1) qui a un
    /// aperçu, en bouclant.
    PreviewStep(isize),
    /// Ouvre la fenêtre « Propriétés » de cet élément. Plusieurs éléments :
    /// refusé, la fenêtre n'en montre qu'un.
    ShowProperties(Vec<PathBuf>),
    /// Change les droits, le propriétaire ou le groupe de cet élément, en
    /// arrière-plan (fenêtre « Propriétés »).
    SetProperties {
        path: PathBuf,
        change: Change,
    },
    /// Copie ces chemins en texte (le dossier affiché si la liste est vide).
    CopyPaths(Vec<PathBuf>),

    // Affichage
    SetViewMode(ViewMode),
    /// Choisit une taille d'icônes (et passe en vue « Icônes »).
    SetIconSize(IconSize),
    /// Taille supérieure (+1) ou inférieure (-1).
    ZoomIcons(i32),
    SortBy(SortColumn),
    /// Largeur d'une colonne de la vue « Détails », choisie à la souris.
    SetColumnWidth(DetailsColumn, u16),
    ToggleHidden,
    /// Éléments cachés à toujours afficher, séparés par des virgules.
    SetAlwaysShown(String),
    /// Arborescence complète, ou à partir du dossier personnel.
    ToggleFullTree,
    /// Jeu de couleurs de l'interface.
    SetPalette(&'static Palette),
    /// Icônes du bureau ou de Wasabi.
    SetIconSource(IconSource),
    /// Ajoute `.wasabicfg` à ce `.gitignore` global.
    AddToGitignore(PathBuf),
    /// `true` : ne plus proposer d'ajouter `.wasabicfg` au `.gitignore`
    /// global (« Ne plus demander ») ; `false` : le proposer de nouveau.
    SetGitignoreDeclined(bool),
    /// Commande de l'éditeur de texte (vide : `nano`).
    SetEditorCommand(String),
    /// L'éditeur se lance dans le terminal intégré (ligne de commande).
    SetEditorInTerminal(bool),
    /// Active ou désactive une intégration (onglet « Intégrations »).
    SetIntegration(Integration, bool),

    // Favoris
    /// Ouvre la fenêtre d'ajout (ou de modification) d'un favori pour le
    /// dossier affiché.
    BookmarkCurrent,
    /// Enregistre un favori : nouveau (`id` absent) ou existant.
    SaveBookmark {
        id: Option<ItemId>,
        path: PathBuf,
        name: String,
        folder: ItemId,
    },
    /// Retire tous les favoris qui pointent vers ce dossier.
    RemoveBookmarks(PathBuf),
    CreateBookmarkFolder {
        parent: ItemId,
        name: String,
    },
    ToggleBookmarksBar,

    CancelTask(TaskId),

    // Terminal
    /// Affiche ou masque le terminal ; le premier affichage le lance.
    ToggleTerminal,
    /// Le terminal prend toute la zone de droite, ou y reprend sa place sous
    /// la liste des fichiers. Il s'affiche (et démarre) au besoin.
    ToggleTerminalMaximized,
    /// Lance un terminal de plus, dans le dossier affiché ; il devient actif.
    NewTerminal,
    /// Le terminal `id` devient actif (son onglet est choisi) ; l'explorateur
    /// va dans son dossier.
    SelectTerminal(TerminalId),
    /// Terminal suivant (positif) ou précédent, en boucle.
    CycleTerminal(isize),
    /// Fermer un terminal (`None` : l'actif), après confirmation si un
    /// programme y tourne.
    AskCloseTerminal(Option<TerminalId>),
    /// Ferme le terminal `id` : son shell s'arrête, avec ce qui y tourne.
    CloseTerminal(TerminalId),
    /// Pour le terminal actif.
    Terminal(TerminalCommand),
    /// Lance `make <target>` dans le terminal actif, ou un nouveau s'il est
    /// occupé (affiché, lancé au besoin),
    /// pour le Makefile de `folder`.
    RunMake {
        folder: PathBuf,
        target: String,
    },
    /// Lance `cargo run` dans le terminal actif, ou un nouveau s'il est
    /// occupé (affiché, lancé au besoin), pour
    /// le projet Rust de `folder`.
    CargoRun {
        folder: PathBuf,
    },

    // Symfony
    /// Démarre (`start`) ou arrête un démon de la CLI Symfony pour le projet
    /// PHP `project`, en arrière-plan.
    Symfony {
        daemon: Daemon,
        start: bool,
        project: PathBuf,
    },

    // Git
    /// Passe le dépôt qui contient `repository` sur la branche locale
    /// `branch` (`git switch`), en arrière-plan.
    SwitchBranch {
        repository: PathBuf,
        branch: String,
    },
    /// Demande confirmation avant de supprimer une branche locale.
    AskDeleteBranch {
        repository: PathBuf,
        branch: Branch,
    },
    /// Supprime la branche locale `branch`, même non fusionnée, en
    /// arrière-plan.
    DeleteBranch {
        repository: PathBuf,
        branch: String,
    },

    // Yarn
    /// Compile, surveille ou arrête la surveillance du front du projet Yarn
    /// `project`, en arrière-plan.
    Yarn {
        project: PathBuf,
        request: YarnRequest,
    },

    // Application
    ShowAbout,
    /// Cherche sur GitHub une version plus récente (« À propos »).
    CheckUpdates,
    /// Télécharge la version trouvée et remplace l'AppImage.
    InstallUpdate,
    CancelUpdate,
    /// Ferme Wasabi et lance la version installée, sur le même dossier.
    RestartUpdated,
    SetCheckUpdates(bool),
    /// Demande s'il faut ajouter Wasabi au menu des applications, ou y
    /// remplacer le lanceur en place.
    AskRegisterLauncher,
    /// Ajoute l'AppImage au menu des applications ; `open_folders` : elle
    /// devient aussi l'explorateur par défaut.
    RegisterLauncher {
        open_folders: bool,
    },
    /// Retire du menu ce que Wasabi y a mis, sans le proposer de nouveau.
    RemoveLauncher,
    /// Ne plus proposer d'ajouter Wasabi au menu au démarrage.
    DeclineLauncher,
    /// Wasabi est, ou n'est plus, l'explorateur choisi pour les dossiers.
    SetOpensFolders(bool),
    /// Ouvre l'aide, à cette page du manuel si elle est donnée.
    ShowHelp(Option<String>),
    /// Ouvre une adresse web (lien du manuel) dans le navigateur.
    OpenUrl(String),
    ShowPreferences,
    /// Lance une autre instance de Wasabi, ouverte sur ce dossier.
    NewWindow(PathBuf),
    Quit,
}

impl Action {
    /// Agit sur la liste des fichiers : les commandes du menu principal et
    /// du clavier la visent de nouveau (et non plus l'arborescence).
    pub fn acts_on_file_list(&self) -> bool {
        matches!(
            self,
            Self::Click { .. }
                | Self::SetSelection(_)
                | Self::SelectAll
                | Self::ClearSelection
                | Self::MoveSelection { .. }
                | Self::SelectFirst { .. }
                | Self::SelectLast { .. }
                | Self::Preview(_)
                | Self::PreviewStep(_)
        )
    }

    /// Chemins où l'action ajouterait ou retirerait des éléments. Dans la
    /// corbeille, seuls la restauration, la suppression définitive et le
    /// vidage sont permis : une action dont un de ces chemins y est est
    /// refusée. Toute nouvelle action qui ajoute ou retire un élément doit
    /// figurer ici.
    pub fn changes_in(&self) -> Vec<&PathBuf> {
        match self {
            Self::Move {
                sources,
                destination,
            } => sources.iter().chain([destination]).collect(),
            Self::AskNewFolder(parent) | Self::CreateFolder { parent, .. } => vec![parent],
            Self::DirectSave(folder) => folder.iter().collect(),
            Self::Cut(paths) | Self::AskRename(paths) => paths.iter().collect(),
            Self::Rename(renames) => renames.iter().map(|(path, _)| path).collect(),
            Self::Paste(destination) => vec![destination],
            Self::PasteFiles {
                clip, destination, ..
            } => {
                // Copier depuis la corbeille la laisse intacte.
                let sources = clip.paths.iter().filter(|_| clip.is_cut());
                sources.chain([destination]).collect()
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::clipboard::ClipMode;

    #[test]
    fn file_changes_name_their_paths() {
        let (a, b) = (PathBuf::from("/a"), PathBuf::from("/b"));
        let moved = Action::Move {
            sources: vec![a.clone()],
            destination: b.clone(),
        };
        assert_eq!(moved.changes_in(), [&a, &b]);
        assert_eq!(Action::Paste(b.clone()).changes_in(), [&b]);
        let paste = |mode| Action::PasteFiles {
            clip: FileClip {
                mode,
                paths: vec![a.clone()],
            },
            destination: b.clone(),
            on_conflict: OnConflict::Refuse,
        };
        assert_eq!(paste(ClipMode::Cut).changes_in(), [&a, &b]);
        assert_eq!(paste(ClipMode::Copy).changes_in(), [&b]);
        assert!(Action::Copy(vec![a.clone()]).changes_in().is_empty());
        assert_eq!(Action::AskNewFolder(a.clone()).changes_in(), [&a]);
        assert_eq!(Action::AskRename(vec![a.clone()]).changes_in(), [&a]);
        let rename = Action::Rename(vec![(a.clone(), "c".to_owned())]);
        assert_eq!(rename.changes_in(), [&a]);
        // Restaurer et supprimer ont leurs propres règles.
        assert!(Action::Restore(vec![a.clone()]).changes_in().is_empty());
        let delete = Action::AskDelete {
            paths: vec![a],
            permanent: true,
        };
        assert!(delete.changes_in().is_empty());
    }
}
