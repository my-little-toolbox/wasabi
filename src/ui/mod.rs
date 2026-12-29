//! Interface. Chaque module dessine une zone de la fenêtre à partir de [`View`]
//! (lecture seule) et émet des [`Action`].

mod about;
mod address_bar;
pub mod bookmarks;
pub mod clipboard_keys;
pub mod commands;
mod content;
pub mod dialogs;
pub mod drag_drop;
mod git_status;
pub mod help;
pub mod launcher;
mod menu_bar;
mod modal;
mod preferences;
pub mod properties;
pub mod rename;
pub mod shortcut;
mod status_bar;
mod tasks;
mod terminal;
mod toolbar;
mod tree_panel;
mod widgets;

use std::path::{Path, PathBuf};
use std::time::Duration;

use eframe::egui::{CentralPanel, Frame, Panel, Ui};

use crate::apps::Applications;
use crate::completion::Completions;
use crate::fs::tree::TreeNode;
use crate::git::branches::Branch;
use crate::git::{GitService, Marker};
use crate::model::action::Action;
use crate::model::bookmarks::Bookmarks;
use crate::model::directory::Directory;
use crate::model::history::History;
use crate::model::palette::Palette;
use crate::model::settings::Settings;
use crate::model::task::TaskInfo;
use crate::preview::{Documents, Pictures, TextPreviews};
use crate::theme::{Skin, icons::Icons, metrics};
use crate::thumbnail::Thumbnails;

pub use terminal::{TerminalTab, Terminals};

/// Tout ce que l'interface a le droit de lire.
pub struct View<'a> {
    pub settings: &'a Settings,
    /// Couleurs du thème appliqué par xfce-plus, s'il y en a un.
    pub desktop_palette: Option<&'a Palette>,
    pub directory: &'a Directory,
    pub history: &'a History,
    pub tree: &'a TreeNode,
    pub icons: &'a Icons,
    pub bookmarks: &'a Bookmarks,
    /// Terminaux affichés (lancés et visibles).
    pub terminal: Option<Terminals<'a>>,
    /// Le terminal affiché prend toute la zone de droite.
    pub terminal_maximized: bool,
    pub thumbnails: &'a Thumbnails,
    pub previews: &'a TextPreviews,
    /// Mode « aperçu » : texte entier et image en pleine résolution.
    pub full_texts: &'a TextPreviews,
    /// Documents de Cracotte, analysés par sa bibliothèque.
    pub documents: &'a Documents,
    pub pictures: &'a Pictures,
    /// Captures du manuel (aide).
    pub help_images: &'a crate::help::images::HelpImages,
    /// Propositions de la barre d'adresse.
    pub completions: &'a Completions,
    /// Applications de « Ouvrir avec ».
    pub applications: &'a Applications,
    pub git: &'a GitService,
    /// Un changement ou une suppression de branche est en cours.
    pub branch_busy: bool,
    /// Propriétés lues pour la fenêtre « Propriétés ».
    pub properties: Option<&'a crate::model::properties::Sheet>,
    /// Serveur et proxy Symfony (projet PHP).
    pub symfony: &'a crate::symfony::SymfonyService,
    /// `yarn build` et `yarn watch` (projet Yarn).
    pub yarn: &'a crate::yarn::YarnService,
    /// Recherche et installation d'une version plus récente.
    pub updates: &'a crate::update::Updates,
    /// Entrée de l'AppImage dans le menu des applications.
    pub launcher: &'a crate::launcher::Launcher,
    /// Marques du dépôt du dossier affiché.
    pub marker: Option<&'a Marker>,
    /// Actions de fichiers en cours ou en attente.
    pub tasks: &'a [TaskInfo],
    /// Éléments coupés, affichés estompés.
    pub cut: &'a [PathBuf],
    /// Le presse-papiers contient des fichiers (« Coller » possible).
    pub can_paste: bool,
    /// Dossier en cours de lecture, et depuis combien de temps.
    pub loading: Option<(&'a Path, Duration)>,
}

pub use content::PreviewMode;

/// Une lecture plus brève ne s'annonce pas : elle clignoterait.
pub const LOADING_NOTICE: Duration = Duration::from_millis(300);

/// État purement visuel, conservé d'une image à l'autre.
#[derive(Default)]
pub struct UiState {
    /// Texte de la barre d'adresse.
    pub address: String,
    /// Autocomplétion de la barre d'adresse.
    pub address_completion: address_bar::Completion,
    /// Fenêtre d'ajout ou de modification d'un favori.
    pub bookmark_panel: Option<bookmarks::Panel>,
    /// Étoile de la barre d'adresse, où s'ouvre cette fenêtre.
    pub star_rect: Option<eframe::egui::Rect>,
    pub error: Option<String>,
    pub new_folder: Option<dialogs::NewFolder>,
    /// Boîte « Renommer » (un ou plusieurs éléments).
    pub rename: Option<rename::RenameDialog>,
    pub confirm_delete: Option<dialogs::ConfirmDelete>,
    /// Coller alors que des noms sont déjà pris : que faire ?
    pub confirm_paste: Option<dialogs::ConfirmPaste>,
    /// Confirmation du vidage de la corbeille : nombre d'éléments, s'il est
    /// connu (corbeille affichée).
    pub confirm_empty_trash: Option<Option<usize>>,
    /// Confirmation de la suppression d'une branche locale : dossier du
    /// dépôt, branche.
    pub confirm_delete_branch: Option<(PathBuf, Branch)>,
    /// Fermer un terminal où tourne ce programme.
    pub confirm_close_terminal: Option<(crate::model::terminal::TerminalId, String)>,
    /// Proposer d'ajouter `.wasabicfg` à ce `.gitignore` global.
    pub gitignore_prompt: Option<PathBuf>,
    /// Proposer d'ajouter Wasabi au menu des applications.
    pub launcher_prompt: Option<launcher::Prompt>,
    /// Dossier cliqué dans l'arborescence : cible des commandes tant qu'il
    /// est affiché et qu'on n'a pas cliqué dans la liste des fichiers.
    pub tree_focus: Option<PathBuf>,
    pub show_about: bool,
    /// Fenêtre « Préférences » ouverte (fenêtre du système à part, qui ne
    /// bloque pas la fenêtre principale).
    pub show_preferences: bool,
    /// La fenêtre « Préférences » doit passer au premier plan.
    pub focus_preferences: bool,
    /// Fenêtre « Aide de Wasabi » (fenêtre du système à part).
    pub help: help::HelpState,
    /// Fenêtre « Propriétés » d'un élément (fenêtre du système à part, qui
    /// ne bloque pas la fenêtre principale).
    pub properties: Option<properties::PropertiesWindow>,
    /// Onglet affiché dans « Préférences » (gardé à la fermeture).
    pub preferences_tab: usize,
    /// Commande de l'éditeur en cours de saisie dans « Préférences »,
    /// enregistrée quand le champ perd le clavier.
    pub editor_draft: Option<String>,
    /// Éléments cachés à toujours afficher, en cours de saisie (idem).
    pub always_shown_draft: Option<String>,
    pub scroll_to_selection: bool,
    pub scroll_tree_to_current: bool,
    /// La liste de droite doit revenir en haut.
    pub reset_content_scroll: bool,
    /// Nombre de colonnes de la vue icônes (pour les flèches du clavier).
    pub grid_columns: usize,
    /// Hauteur du terminal choisie à la souris (0 : par défaut).
    pub terminal_height: f32,
    /// Le terminal vient d'être affiché : il prend le clavier.
    pub focus_terminal: bool,
    /// Molette accumulée au-dessus du terminal, en lignes.
    pub terminal_wheel: f32,
    /// Souris transmise au programme du terminal qui la demande.
    pub terminal_mouse: terminal::mouse::Tracking,
    /// Zoom Ctrl+molette accumulé, en attente d'un cran complet.
    pub zoom_accumulator: f32,
    /// Éléments en cours de glisser-déposer.
    pub drag: Option<drag_drop::Drag>,
    /// Dossier survolé pendant un glisser (recalculé à chaque image).
    pub drop_target: Option<PathBuf>,
    /// Le terminal est survolé pendant un glisser (recalculé à chaque image) :
    /// un dépôt y écrit les chemins.
    pub terminal_drop: bool,
    /// Nœud replié survolé, et depuis quand : il s'ouvre après un délai.
    pub spring: Option<(PathBuf, f64)>,
    /// Rectangle de sélection en cours.
    pub band: Option<content::Band>,
    /// Colonne de la vue « Détails » en cours de redimensionnement.
    pub column_resize: Option<content::ColumnResize>,
    /// Fenêtres de progression (masquées, rouvertes).
    pub task_windows: tasks::Windows,
    /// Mode « aperçu », s'il est actif.
    pub preview: Option<content::PreviewMode>,
}

impl UiState {
    pub fn on_directory_changed(&mut self, path: &Path) {
        if self.tree_focus.as_deref() != Some(path) {
            self.tree_focus = None;
        }
        self.address = path.display().to_string();
        self.scroll_tree_to_current = true;
        self.scroll_to_selection = true;
        self.reset_content_scroll = true;
        self.drag = None;
        self.band = None;
        self.column_resize = None;
        self.preview = None;
    }

    /// La souris est-elle en train de glisser quelque chose ?
    pub fn mouse_gesture(&self) -> bool {
        self.drag.is_some() || self.band.is_some()
    }

    /// Affiche une erreur. Une autre déjà affichée (survenue dans la même
    /// image) n'est pas perdue : le message s'y ajoute.
    pub fn report(&mut self, message: impl Into<String>) {
        let message = message.into();
        match &mut self.error {
            Some(shown) if *shown != message => {
                shown.push('\n');
                shown.push_str(&message);
            }
            Some(_) => {}
            None => self.error = Some(message),
        }
    }

    pub fn has_dialog(&self) -> bool {
        self.error.is_some()
            || self.show_about
            || self.new_folder.is_some()
            || self.rename.is_some()
            || self.confirm_delete.is_some()
            || self.confirm_paste.is_some()
            || self.confirm_empty_trash.is_some()
            || self.confirm_delete_branch.is_some()
            || self.confirm_close_terminal.is_some()
            || self.gitignore_prompt.is_some()
            || self.launcher_prompt.is_some()
            || self.bookmark_panel.is_some()
    }
}

pub fn show(ui: &mut Ui, view: &View<'_>, state: &mut UiState, actions: &mut Vec<Action>) {
    // Fond uni, sans traits entre les barres.
    let skin = Skin::of(ui.ctx());
    let bar = Frame::new()
        .fill(skin.panel)
        .inner_margin(metrics::BAR_MARGIN);
    let body = Frame::new()
        .fill(skin.panel)
        .inner_margin(metrics::BODY_MARGIN);

    // L'ordre compte : les panneaux extérieurs sont déclarés en premier.
    Panel::top("menu_bar")
        .frame(bar)
        .show_separator_line(false)
        .show(ui, |ui| menu_bar::show(ui, view, state, actions));
    Panel::top("toolbar")
        .frame(bar)
        .show_separator_line(false)
        .show(ui, |ui| toolbar::show(ui, view, actions));
    Panel::top("address_bar")
        .frame(bar)
        .show_separator_line(false)
        .show(ui, |ui| address_bar::show(ui, view, state, actions));
    if !view.settings.hide_bookmarks_bar && !bookmarks::bar::is_empty(view) {
        Panel::top("bookmarks_bar")
            .frame(bar)
            .show_separator_line(false)
            .show(ui, |ui| bookmarks::bar::show(ui, view, actions));
    }
    Panel::bottom("status_bar")
        .frame(bar)
        .show_separator_line(false)
        .show(ui, |ui| status_bar::show(ui, view, state, actions));
    state.drop_target = None;
    state.terminal_drop = false;
    Panel::left("tree_panel")
        .resizable(true)
        .default_size(220.0)
        .size_range(120.0..=(ui.available_width() * 0.6).max(120.0))
        .frame(body)
        .show(ui, |ui| tree_panel::show(ui, view, state, actions));
    CentralPanel::default()
        .frame(body)
        .show(ui, |ui| content::show(ui, view, state, actions));

    drag_drop::finish(ui.ctx(), state, actions);
    tasks::windows(ui.ctx(), view, state, actions);
    preferences::window(ui.ctx(), view, state, actions);
    properties::window(ui.ctx(), view, state, actions);
    help::window(ui.ctx(), view, state, actions);
    bookmarks::panel::show(ui.ctx(), view, state, actions);
    dialogs::show(ui.ctx(), view, state, actions);
}
