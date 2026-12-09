use eframe::egui::{Rect, Sense, Ui, vec2};

use super::{UiState, View, git_status, tasks, widgets};
use crate::fs::entry::display_name;
use crate::model::action::Action;
use crate::theme::{Skin, chrome};
use crate::util::format;

pub fn show(ui: &mut Ui, view: &View<'_>, state: &mut UiState, actions: &mut Vec<Action>) {
    let directory = view.directory;
    let (mut rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::empty());
    // L'indicateur des actions en cours prend place à droite, s'il y en a.
    if !view.tasks.is_empty() {
        let cell = Rect::from_min_max(
            eframe::egui::pos2(rect.right() - tasks::INDICATOR_WIDTH, rect.top()),
            rect.max,
        );
        rect.max.x = cell.left() - 2.0;
        tasks::indicator(ui, cell, view, state, actions);
    }

    // L'état Git, quand il y en a un, vient en premier.
    if let Some(status) = view.git.repository(&directory.path) {
        let width = git_status::cell_width(ui, &status).min(rect.width() * 0.6);
        let cell = Rect::from_min_size(rect.min, vec2(width, rect.height()));
        rect.min.x = cell.right() + 2.0;
        git_status::cell(ui, cell, view, &status, actions);
    }

    let selected = directory.selection_len();
    let loading = view
        .loading
        .filter(|(_, elapsed)| *elapsed >= super::LOADING_NOTICE);
    let left = if let Some((path, _)) = loading {
        format!("Chargement de « {} »…", display_name(path))
    } else if let Some(entry) = directory.single_selected() {
        format!("{} : {}", entry.name, entry.type_label())
    } else if selected > 1 {
        format!("{selected} objets sélectionnés")
    } else {
        let count = directory.visible().len();
        let mut text = format!("{count} objet{}", plural(count));
        let hidden = directory.hidden_count();
        if hidden > 0 {
            text += &format!(" (plus {hidden} caché{})", plural(hidden));
        }
        text
    };

    // Taille des fichiers sélectionnés, sinon de tous les fichiers affichés.
    let bytes: u64 = if selected > 0 {
        directory.selected_entries().map(|e| e.size).sum()
    } else {
        directory.visible().iter().map(|e| e.size).sum()
    };
    let right = format::size(bytes);

    let split = rect.right() - (rect.width() * 0.3).min(180.0);
    let cells = [
        (
            Rect::from_min_max(rect.min, eframe::egui::pos2(split - 2.0, rect.bottom())),
            left,
        ),
        (
            Rect::from_min_max(eframe::egui::pos2(split, rect.top()), rect.max),
            right,
        ),
    ];
    let skin_text = Skin::of(ui.ctx()).text;
    for (cell, text) in cells {
        chrome::status_cell(ui, cell);
        widgets::elided_text(
            ui,
            cell.left_center() + vec2(5.0, 0.0),
            cell.width() - 10.0,
            &text,
            skin_text,
        );
    }
}

fn plural(n: usize) -> &'static str {
    if n > 1 { "s" } else { "" }
}
