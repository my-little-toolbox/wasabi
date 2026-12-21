//! Souris dans la liste des fichiers : clics, rectangle de sélection et début
//! de glisser-déposer. Commun aux vues « Icônes » et « Détails ».
//!
//! Les positions du rectangle sont relatives au début de la liste, pour rester
//! justes pendant le défilement, y compris pour les lignes non dessinées.

use std::collections::HashSet;
use std::path::PathBuf;

use eframe::egui::{
    Id, Modifiers, PointerButton, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui,
};

use crate::fs::entry::FileEntry;
use crate::model::action::Action;
use crate::theme::Skin;
use crate::ui::drag_drop::{self, Drag};
use crate::ui::shortcut::Shortcut;
use crate::ui::{UiState, View, commands};

/// Rectangle de sélection en cours.
pub struct Band {
    start: Pos2,
    /// Sélection à conserver quand Ctrl ou Maj était enfoncé au départ.
    base: HashSet<PathBuf>,
}

fn modifiers(ui: &Ui) -> Modifiers {
    ui.input(|i| i.modifiers)
}

/// Un bouton atteint avec Tab garde le focus, et egui le clavier avec lui :
/// un clic dans la liste rend les raccourcis à l'explorateur.
fn give_keyboard_back(ui: &Ui) {
    ui.memory_mut(|memory| {
        if let Some(id) = memory.focused() {
            memory.surrender_focus(id);
        }
    });
}

/// Zone vide de la liste. À appeler avant de placer les éléments.
pub fn background(
    ui: &mut Ui,
    view: &View<'_>,
    state: &mut UiState,
    origin: Pos2,
    actions: &mut Vec<Action>,
) {
    let id = Id::unique("files_background");
    // Pas `click_and_drag`, qui rend la zone focalisable : avec le focus,
    // egui garderait le clavier et les raccourcis ne marcheraient plus.
    let response = ui.interact(ui.clip_rect(), id, Sense::CLICK | Sense::DRAG);
    // Déposer sur le fond vise le dossier affiché. Les éléments, placés
    // ensuite, l'emportent s'ils sont des dossiers.
    drag_drop::offer(ui, state, ui.clip_rect(), &view.directory.path);
    let keys = modifiers(ui);
    if response.clicked() && !keys.command && !keys.shift {
        actions.push(Action::ClearSelection);
    }
    if response.drag_started_by(PointerButton::Primary) {
        start_band(ui, view, state, origin);
    }
    if response.clicked() || response.secondary_clicked() || response.drag_started() {
        state.tree_focus = None;
        give_keyboard_back(ui);
    }
    if response.secondary_clicked() {
        actions.push(Action::ClearSelection);
    }
    crate::ui::widgets::context_menu(&response, |ui| {
        let folder = &view.directory.path;
        ui.set_min_width(commands::MENU_WIDTH);
        commands::new_window(ui, actions, folder);
        ui.separator();
        commands::new_folder(ui, actions, folder);
        commands::clipboard(ui, view, actions, &[], folder);
        ui.separator();
        commands::copy_paths(ui, actions, vec![folder.clone()]);
        commands::item(
            ui,
            actions,
            true,
            "Tout sélectionner",
            Some(Shortcut::SelectAll),
            Action::SelectAll,
        );
        let refresh = Some(Shortcut::Refresh);
        commands::item(ui, actions, true, "Actualiser", refresh, Action::Refresh);
        if crate::fs::trash_bin::contains(folder) {
            ui.separator();
            commands::empty_trash(ui, actions);
        }
        ui.separator();
        commands::properties(ui, actions, &[], folder);
    });
}

fn start_band(ui: &Ui, view: &View<'_>, state: &mut UiState, origin: Pos2) {
    let Some(press) = ui.input(|i| i.pointer.press_origin()) else {
        return;
    };
    let keys = modifiers(ui);
    let base = if keys.command || keys.shift {
        view.directory.selected_paths()
    } else {
        HashSet::new()
    };
    state.band = Some(Band {
        start: (press - origin).to_pos2(),
        base,
    });
}

/// Élément placé à l'écran.
#[derive(Clone, Copy)]
pub struct Item<'a> {
    pub entry: &'a FileEntry,
    /// Zone cliquable.
    pub rect: Rect,
    /// Un glisser parti d'ici emporte l'élément. Sinon il trace un rectangle
    /// de sélection (colonnes secondaires de la vue « Détails »).
    pub grab: bool,
    /// Début de la liste à l'écran.
    pub origin: Pos2,
}

/// Place un élément : clics, glissers et dépôt sur un dossier. Rend sa
/// réponse et s'il s'affiche sélectionné (ou visé par un dépôt).
pub fn place(
    ui: &Ui,
    view: &View<'_>,
    state: &mut UiState,
    item: Item<'_>,
    actions: &mut Vec<Action>,
) -> (Response, bool) {
    let Item { entry, rect, .. } = item;
    let id = Id::unique(("item", &entry.path));
    let response = ui.interact(rect, id, Sense::CLICK | Sense::DRAG);
    clicks(ui, view, state, item, &response, actions);
    let targeted = entry.is_dir() && drag_drop::offer(ui, state, rect, &entry.path);
    (
        response,
        targeted || view.directory.is_selected(&entry.path),
    )
}

/// Remonte jusqu'à l'élément atteint au clavier, si demandé. `target(i)`
/// donne la zone à montrer pour le i-ème élément, relative au début de la liste.
pub fn scroll_to_focus(
    ui: &Ui,
    view: &View<'_>,
    state: &UiState,
    origin: Pos2,
    target: impl Fn(usize) -> Rect,
) {
    if state.scroll_to_selection
        && let Some(index) = view.directory.focus_index()
    {
        // L'élément visé peut être hors de la plage dessinée.
        ui.scroll_to_rect(target(index).translate(origin.to_vec2()), None);
    }
}

/// Clics et glissers sur un élément.
fn clicks(
    ui: &Ui,
    view: &View<'_>,
    state: &mut UiState,
    item: Item<'_>,
    response: &Response,
    actions: &mut Vec<Action>,
) {
    let Item {
        entry,
        grab,
        origin,
        ..
    } = item;
    let keys = modifiers(ui);
    let selected = view.directory.is_selected(&entry.path);

    if response.clicked() || response.secondary_clicked() || response.drag_started() {
        state.tree_focus = None;
        give_keyboard_back(ui);
    }
    // Clic droit hors de la sélection : elle se réduit à cet élément.
    if response.secondary_clicked() && !selected {
        actions.push(Action::SetSelection(vec![entry.path.clone()]));
    }
    crate::ui::widgets::context_menu(response, |ui| {
        let items: Vec<PathBuf> = if selected {
            view.directory.selected_paths()
        } else {
            vec![entry.path.clone()]
        };
        let current = &view.directory.path;
        // « Coller » sur un dossier colle dedans.
        let paste_in = if entry.is_dir() { &entry.path } else { current };
        // L'aperçu montre un seul fichier.
        let single = items.len() == 1;
        let target = commands::MenuTarget {
            open: (Action::Open(entry.path.clone()), Some(Shortcut::Open)),
            preview: (single && crate::preview::kind(entry).is_some()).then_some(&*entry.path),
            edit: !entry.is_dir(),
            items: &items,
            new_in: current,
            paste_in,
        };
        commands::context_menu(ui, view, actions, target);
    });

    // Au relâchement seulement : on peut ainsi glisser toute une sélection.
    if response.clicked() {
        actions.push(Action::Click {
            path: entry.path.clone(),
            toggle: keys.command,
            range: keys.shift,
        });
    }
    if response.double_clicked() && !keys.command && !keys.shift {
        actions.push(Action::Open(entry.path.clone()));
    }

    if response.drag_started_by(PointerButton::Primary) {
        if !grab && !selected {
            start_band(ui, view, state, origin);
            return;
        }
        let mut sources: Vec<PathBuf> = if selected || keys.command {
            view.directory.selected_paths()
        } else {
            Vec::new()
        };
        if !selected {
            sources.push(entry.path.clone());
            actions.push(Action::SetSelection(sources.clone()));
        }
        state.drag = Some(Drag::internal(sources));
    }
}

/// Met à jour et dessine le rectangle. À appeler après les éléments.
/// `item_rect(i)` donne la zone du i-ème élément, relative au début de la liste.
pub fn update_band(
    ui: &Ui,
    view: &View<'_>,
    state: &mut UiState,
    origin: Pos2,
    item_rect: impl Fn(usize) -> Rect,
    actions: &mut Vec<Action>,
) {
    if state.drag.is_some() {
        drag_drop::autoscroll(ui);
    }
    let Some(band) = &state.band else {
        return;
    };
    let (down, pointer) = ui.input(|i| (i.pointer.primary_down(), i.pointer.latest_pos()));
    let Some(pointer) = pointer.filter(|_| down) else {
        state.band = None;
        return;
    };

    let area = Rect::from_two_pos(band.start, (pointer - origin).to_pos2());
    // Comme sous Windows, Ctrl inverse ce qui était déjà sélectionné.
    let wanted: Vec<PathBuf> = view
        .directory
        .visible()
        .iter()
        .enumerate()
        .filter(|(i, e)| area.intersects(item_rect(*i)) != band.base.contains(&e.path))
        .map(|(_, e)| e.path.clone())
        .collect();
    let unchanged = wanted.len() == view.directory.selection_len()
        && wanted.iter().all(|p| view.directory.is_selected(p));
    if !unchanged {
        actions.push(Action::SetSelection(wanted));
    }

    let on_screen = area.translate(origin.to_vec2());
    let painter = ui.painter();
    let skin = Skin::of(ui.ctx());
    painter.rect_filled(on_screen, 0.0, skin.accent.gamma_multiply(0.12));
    if skin.beveled {
        let corners = [
            on_screen.left_top(),
            on_screen.right_top(),
            on_screen.right_bottom(),
            on_screen.left_bottom(),
            on_screen.left_top(),
        ];
        painter.extend(Shape::dashed_line(
            &corners,
            Stroke::new(1.0, skin.text),
            2.0,
            2.0,
        ));
    } else {
        painter.rect_stroke(
            on_screen,
            0.0,
            Stroke::new(1.0, skin.accent),
            StrokeKind::Inside,
        );
    }
    drag_drop::autoscroll(ui);
    ui.ctx().request_repaint();
}
