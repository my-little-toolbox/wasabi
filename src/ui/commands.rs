//! Les commandes sur les fichiers, communes au menu principal et aux menus
//! contextuels, et ce sur quoi elles agissent ; les choix d'affichage, communs
//! au menu « Affichage » et à la barre d'outils.

use std::path::{Path, PathBuf};

use eframe::egui::containers::menu::SubMenuButton;
use eframe::egui::load::SizedTexture;
use eframe::egui::{Atom, Button, Image, Response, Ui, Vec2};

use super::shortcut::Shortcut;
use super::{UiState, View};
use crate::apps::DesktopApp;
use crate::fs::trash_bin;
use crate::model::action::Action;
use crate::model::directory::Directory;
use crate::model::settings::{IconSize, ViewMode};
use crate::theme::chrome::{self, MenuMark};

/// Tailles d'icônes et « Détails », celui du dossier courant coché.
pub fn view_choices(ui: &mut Ui, view: &View<'_>, actions: &mut Vec<Action>) {
    let current = view.settings.view;
    for size in IconSize::ALL {
        let checked = current.mode == ViewMode::Icons && current.icon_size == size;
        radio(
            ui,
            actions,
            checked,
            size.label(),
            Action::SetIconSize(size),
        );
    }
    let details = current.mode == ViewMode::Details;
    radio(
        ui,
        actions,
        details,
        "Détails",
        Action::SetViewMode(ViewMode::Details),
    );
}

/// Cible des commandes du menu principal et du clavier.
pub struct Targets {
    /// Éléments à couper, copier ou supprimer.
    pub items: Vec<PathBuf>,
    /// Dossier où créer et coller.
    pub folder: PathBuf,
}

/// Après un clic dans l'arborescence, les commandes visent le dossier choisi ;
/// sinon, la sélection de la liste des fichiers.
pub fn targets(directory: &Directory, state: &UiState) -> Targets {
    let items = if state.tree_focus.as_ref() == Some(&directory.path) {
        removable(&directory.path)
    } else {
        directory.selected_paths()
    };
    Targets {
        items,
        folder: directory.path.clone(),
    }
}

/// « Propriétés » : de l'élément choisi, ou du dossier sans sélection.
pub fn properties_action(targets: &Targets) -> Action {
    properties_of(&targets.items, &targets.folder)
}

fn properties_of(items: &[PathBuf], folder: &Path) -> Action {
    if items.is_empty() {
        Action::ShowProperties(vec![folder.to_path_buf()])
    } else {
        Action::ShowProperties(items.to_vec())
    }
}

/// Entrée « Propriétés », pour un seul élément (`folder` s'il n'y en a pas).
pub fn properties(ui: &mut Ui, actions: &mut Vec<Action>, items: &[PathBuf], folder: &Path) {
    let action = properties_of(items, folder);
    let shortcut = Some(Shortcut::Properties);
    item(
        ui,
        actions,
        items.len() <= 1,
        "Propriétés",
        shortcut,
        action,
    );
}

/// La racine ne se coupe ni ne se supprime.
pub fn removable(folder: &Path) -> Vec<PathBuf> {
    folder
        .parent()
        .map(|_| folder.to_path_buf())
        .into_iter()
        .collect()
}

/// Entrée de menu, avec le texte de son raccourci.
pub fn item(
    ui: &mut Ui,
    actions: &mut Vec<Action>,
    enabled: bool,
    label: &str,
    shortcut: Option<Shortcut>,
    action: Action,
) {
    let button = Button::new(label).shortcut_text(shortcut.map_or("", Shortcut::label));
    let response = ui.add_enabled(enabled, button);
    chrome::menu_item(ui, &response);
    if response.clicked() {
        actions.push(action);
        ui.close();
    }
}

/// Case à cocher de menu (voir `chrome::menu_toggle`).
pub fn check(
    ui: &mut Ui,
    actions: &mut Vec<Action>,
    checked: bool,
    label: &str,
    shortcut: Option<Shortcut>,
    action: Action,
) -> Response {
    let shortcut = shortcut.map_or("", Shortcut::label);
    let response = chrome::menu_toggle(ui, MenuMark::Check(checked), label, shortcut);
    if response.clicked() {
        actions.push(action);
        ui.close();
    }
    response
}

/// Bouton radio de menu.
pub fn radio(ui: &mut Ui, actions: &mut Vec<Action>, checked: bool, label: &str, action: Action) {
    if chrome::menu_toggle(ui, MenuMark::Radio(checked), label, "").clicked() {
        actions.push(action);
        ui.close();
    }
}

/// Une autre fenêtre de Wasabi, ouverte sur `folder`.
pub fn new_window(ui: &mut Ui, actions: &mut Vec<Action>, folder: &Path) {
    item(
        ui,
        actions,
        true,
        "Nouvelle fenêtre",
        Some(Shortcut::NewWindow),
        Action::NewWindow(folder.to_path_buf()),
    );
}

pub fn new_folder(ui: &mut Ui, actions: &mut Vec<Action>, parent: &Path) {
    item(
        ui,
        actions,
        !trash_bin::contains(parent),
        "Nouveau dossier…",
        Some(Shortcut::NewFolder),
        Action::AskNewFolder(parent.to_path_buf()),
    );
}

/// Couper, Copier et Coller.
pub fn clipboard(
    ui: &mut Ui,
    view: &View<'_>,
    actions: &mut Vec<Action>,
    items: &[PathBuf],
    destination: &Path,
) {
    // Rien n'entre dans la corbeille ni n'en sort ainsi ; copier depuis la
    // corbeille la laisse intacte.
    let in_trash = items.iter().any(|p| trash_bin::contains(p));
    item(
        ui,
        actions,
        !items.is_empty() && !in_trash,
        "Couper",
        Some(Shortcut::Cut),
        Action::Cut(items.to_vec()),
    );
    item(
        ui,
        actions,
        !items.is_empty(),
        "Copier",
        Some(Shortcut::Copy),
        Action::Copy(items.to_vec()),
    );
    item(
        ui,
        actions,
        view.can_paste && !trash_bin::contains(destination),
        "Coller",
        Some(Shortcut::Paste),
        Action::Paste(destination.to_path_buf()),
    );
}

pub fn delete(ui: &mut Ui, actions: &mut Vec<Action>, items: &[PathBuf]) {
    // Dans la corbeille, Suppr comme Maj+Suppr suppriment définitivement.
    let in_trash = items.iter().any(|p| trash_bin::contains(p));
    for (label, shortcut, permanent) in [
        ("Supprimer (corbeille)", Shortcut::Delete, false),
        (
            "Supprimer définitivement",
            Shortcut::DeletePermanently,
            true,
        ),
    ] {
        if in_trash && !permanent {
            continue;
        }
        let action = Action::AskDelete {
            paths: items.to_vec(),
            permanent,
        };
        item(
            ui,
            actions,
            !items.is_empty(),
            label,
            Some(shortcut),
            action,
        );
    }
}

/// « Renommer… » : un nom à saisir, ou une règle pour plusieurs éléments.
/// Absent dans la corbeille, où l'on ne fait que restaurer et supprimer.
pub fn rename(ui: &mut Ui, actions: &mut Vec<Action>, items: &[PathBuf]) {
    if items.iter().any(|p| trash_bin::contains(p)) {
        return;
    }
    let label = if items.len() > 1 {
        "Renommer en masse…"
    } else {
        "Renommer…"
    };
    let action = Action::AskRename(items.to_vec());
    let shortcut = Some(Shortcut::Rename);
    item(ui, actions, !items.is_empty(), label, shortcut, action);
}

/// Remettre à leur place des éléments de la corbeille.
pub fn restore(ui: &mut Ui, actions: &mut Vec<Action>, items: &[PathBuf]) {
    let enabled = !items.is_empty() && items.iter().all(|p| trash_bin::is_item(p));
    let action = Action::Restore(items.to_vec());
    item(
        ui,
        actions,
        enabled,
        "Restaurer",
        Some(Shortcut::Restore),
        action,
    );
}

pub fn empty_trash(ui: &mut Ui, actions: &mut Vec<Action>) {
    let action = Action::AskEmptyTrash;
    item(
        ui,
        actions,
        true,
        "Vider la corbeille…",
        Some(Shortcut::EmptyTrash),
        action,
    );
}

/// L'éditeur sur les éléments sélectionnés dans la liste des fichiers (sur
/// aucun s'il n'y en a pas), depuis le dossier affiché : bouton « Éditeur »,
/// Ctrl+E et menu « Fichier ».
pub fn open_in_editor(directory: &Directory) -> Action {
    Action::OpenInEditor {
        folder: directory.path.clone(),
        files: directory.selected_paths(),
    }
}

/// Entrée « Ouvrir avec l'éditeur », absente dans la corbeille.
pub fn editor_item(ui: &mut Ui, actions: &mut Vec<Action>, folder: &Path, files: &[PathBuf]) {
    if trash_bin::contains(folder) {
        return;
    }
    let action = Action::OpenInEditor {
        folder: folder.to_path_buf(),
        files: files.to_vec(),
    };
    let shortcut = Some(Shortcut::OpenInEditor);
    item(ui, actions, true, EDITOR_ITEM, shortcut, action);
}

pub const EDITOR_ITEM: &str = "Ouvrir avec l'éditeur";

/// Sans élément, le dossier affiché.
pub fn copy_paths(ui: &mut Ui, actions: &mut Vec<Action>, items: Vec<PathBuf>) {
    let action = Action::CopyPaths(items);
    let shortcut = Some(Shortcut::CopyPaths);
    item(ui, actions, true, "Copier le chemin", shortcut, action);
}

/// Sous-menu « Ouvrir avec » : l'application par défaut, puis les autres
/// applications qui savent ouvrir ces éléments.
pub fn open_with(ui: &mut Ui, view: &View<'_>, actions: &mut Vec<Action>, items: &[PathBuf]) {
    if items.is_empty() {
        return;
    }
    let side = (APP_ICON * ui.ctx().pixels_per_point()).round() as u32;
    let menu = view.applications.get(items, side.max(1));
    let button = Button::new("Ouvrir avec").right_text(SubMenuButton::arrow_atom(None));
    super::widgets::submenu(ui, button, |ui| {
        ui.set_min_width(MENU_WIDTH);
        let Some(menu) = menu else {
            ui.add_enabled(false, Button::new("Recherche des applications…"));
            return;
        };
        let handlers = &menu.handlers;
        let mut launch = |ui: &mut Ui, app: &DesktopApp, label: String| {
            // Sans icône, une place vide garde les noms alignés.
            let icon = match view.applications.icon(ui.ctx(), &menu, app) {
                Some(texture) => Atom::from(Image::from_texture(SizedTexture::new(
                    texture,
                    Vec2::splat(APP_ICON),
                ))),
                None => Atom::paint(Vec2::splat(APP_ICON), |_, _| {}),
            };
            let response = ui.add(Button::new((icon, label)));
            chrome::menu_item(ui, &response);
            if response.clicked() {
                actions.push(Action::OpenWith {
                    app: app.id.clone(),
                    paths: items.to_vec(),
                });
                ui.close();
            }
        };
        if let Some(app) = &handlers.default {
            launch(ui, app, format!("{} (par défaut)", app.name));
            if !handlers.others.is_empty() {
                ui.separator();
            }
        }
        for app in &handlers.others {
            launch(ui, app, app.name.clone());
        }
        if handlers.default.is_none() {
            ui.add_enabled(false, Button::new("Aucune application"));
        }
    });
}

/// Côté des icônes d'applications dans « Ouvrir avec ».
const APP_ICON: f32 = 16.0;

/// Largeur des menus contextuels.
pub const MENU_WIDTH: f32 = 240.0;

/// Ce que vise un menu contextuel complet.
pub struct MenuTarget<'a> {
    /// Ouvrir, et le raccourci qui fait la même chose s'il y en a un.
    pub open: (Action, Option<Shortcut>),
    /// Fichier à montrer en mode « aperçu », s'il en a un.
    pub preview: Option<&'a Path>,
    /// « Ouvrir avec l'éditeur » sur `items` (clic droit sur un fichier).
    pub edit: bool,
    /// Éléments à couper, copier, supprimer ou dont copier le chemin.
    pub items: &'a [PathBuf],
    /// Dossier où créer.
    pub new_in: &'a Path,
    /// Dossier où coller.
    pub paste_in: &'a Path,
}

/// Menu contextuel complet d'un dossier ou d'une sélection.
pub fn context_menu(
    ui: &mut Ui,
    view: &View<'_>,
    actions: &mut Vec<Action>,
    target: MenuTarget<'_>,
) {
    let MenuTarget {
        open: (open, open_shortcut),
        preview,
        edit,
        items,
        new_in,
        paste_in,
    } = target;
    ui.set_min_width(MENU_WIDTH);
    item(ui, actions, true, "Ouvrir", open_shortcut, open);
    if let Some(path) = preview {
        let action = Action::Preview(path.to_path_buf());
        item(ui, actions, true, "Aperçu", Some(Shortcut::Preview), action);
    }
    if edit {
        editor_item(ui, actions, new_in, items);
    }
    open_with(ui, view, actions, items);
    if trash_bin::contains(new_in) {
        restore(ui, actions, items);
    }
    ui.separator();
    new_folder(ui, actions, new_in);
    ui.separator();
    clipboard(ui, view, actions, items, paste_in);
    ui.separator();
    // La racine ne se supprime pas, mais son chemin se copie.
    let paths = if items.is_empty() {
        vec![new_in.to_path_buf()]
    } else {
        items.to_vec()
    };
    copy_paths(ui, actions, paths);
    ui.separator();
    delete(ui, actions, items);
    rename(ui, actions, items);
    if trash_bin::contains(new_in) {
        empty_trash(ui, actions);
    }
    ui.separator();
    properties(ui, actions, items, new_in);
}
