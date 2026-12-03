//! Icône « actions en cours » de la barre d'état et sa liste déroulante, à la
//! manière des téléchargements d'un navigateur.

use eframe::egui::{Id, Popup, PopupCloseBehavior, Rect, RectAlign, Sense, Ui, pos2, vec2};

use super::progress_bar;
use crate::model::action::Action;
use crate::model::task::{Phase, TaskInfo};
use crate::theme::icons::Icon;
use crate::theme::{Skin, chrome};
use crate::ui::widgets::Hint;
use crate::ui::{UiState, View, widgets};

pub const INDICATOR_WIDTH: f32 = 52.0;
const LIST_WIDTH: f32 = 320.0;

/// Dessine l'icône dans `rect` et, après un clic, la liste des tâches.
pub fn indicator(
    ui: &mut Ui,
    rect: Rect,
    view: &View<'_>,
    state: &mut UiState,
    actions: &mut Vec<Action>,
) {
    let response = ui.interact(rect, Id::unique("tasks_indicator"), Sense::CLICK);
    let open = widgets::menu_open(ui, &response);
    let skin = Skin::of(ui.ctx());
    // En « Chicago 95 », l'indicateur a toujours un relief.
    let hovered = skin.beveled || response.hovered();
    chrome::flat_button(ui, rect, hovered, open);

    let painter = ui.painter();
    let icon = Rect::from_min_size(rect.min + vec2(6.0, 2.0), vec2(16.0, 16.0));
    view.icons
        .paint(painter, icon, Icon::Tasks, Skin::PLAIN_TINT);
    painter.text(
        pos2(icon.right() + 8.0, rect.center().y),
        eframe::egui::Align2::LEFT_CENTER,
        view.tasks.len().to_string(),
        skin.font.clone(),
        skin.text,
    );
    // Avancement global en filet sous l'icône.
    let average: f32 = view
        .tasks
        .iter()
        .map(|t| t.progress.fraction())
        .sum::<f32>()
        / view.tasks.len().max(1) as f32;
    let line = Rect::from_min_size(
        pos2(rect.left() + 3.0, rect.bottom() - 3.0),
        vec2((rect.width() - 6.0) * average, 2.0),
    );
    painter.rect_filled(line, 0.0, skin.accent);

    let response = response.hint("Actions en cours");

    Popup::from_toggle_button_response(&response)
        .align(RectAlign::TOP_END)
        .gap(2.0)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .width(LIST_WIDTH)
        .show(|ui| {
            ui.set_width(LIST_WIDTH);
            ui.label("Actions en cours");
            chrome::separator(ui);
            chrome::scroll_area(ui, "tasks_scroll", [false, true], |area, ui| {
                area.max_height(300.0).show(ui, |ui| {
                    for task in view.tasks {
                        row(ui, task, state, actions);
                        chrome::separator(ui);
                    }
                })
            });
            chrome::popup_bevel(ui.ctx(), ui.layer_id());
        });
}

fn row(ui: &mut Ui, task: &TaskInfo, state: &mut UiState, actions: &mut Vec<Action>) {
    widgets::truncated_label(ui, &task.title);
    progress_bar(ui, task);
    widgets::truncated_label(ui, task.status());
    ui.horizontal(|ui| {
        if widgets::dialog_button(ui, "Détails").clicked() {
            state.task_windows.open(task.id);
        }
        let enabled = task.phase != Phase::Cancelling;
        if widgets::dialog_button_enabled(ui, enabled, "Annuler").clicked() {
            actions.push(Action::CancelTask(task.id));
        }
    });
}
