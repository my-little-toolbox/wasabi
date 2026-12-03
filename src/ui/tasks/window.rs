//! Une fenêtre de progression par tâche. La fermer ne fait que la masquer.

use std::collections::HashSet;
use std::time::Duration;

use eframe::egui::{
    Align, CentralPanel, Context, Frame, Layout, Margin, Ui, ViewportBuilder, ViewportId, vec2,
};

use super::progress_bar;
use crate::model::action::Action;
use crate::model::task::{Phase, TaskId, TaskInfo};
use crate::theme::Skin;
use crate::ui::{UiState, View, widgets};

/// Les actions plus brèves ne font pas apparaître de fenêtre.
const DELAY: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct Windows {
    hidden: HashSet<TaskId>,
    /// Rouvertes depuis l'indicateur : affichées sans délai.
    requested: HashSet<TaskId>,
    /// Fenêtre à mettre au premier plan.
    focus: Option<TaskId>,
}

impl Windows {
    pub fn open(&mut self, id: TaskId) {
        self.hidden.remove(&id);
        self.requested.insert(id);
        self.focus = Some(id);
    }

    fn hide(&mut self, id: TaskId) {
        self.requested.remove(&id);
        self.hidden.insert(id);
    }

    /// Oublie les tâches terminées.
    fn forget_finished(&mut self, tasks: &[TaskInfo]) {
        let alive = |id: &TaskId| tasks.iter().any(|t| t.id == *id);
        self.hidden.retain(alive);
        self.requested.retain(alive);
        if self.focus.is_some_and(|id| !alive(&id)) {
            self.focus = None;
        }
    }

    fn visible(&self, task: &TaskInfo) -> bool {
        !self.hidden.contains(&task.id) && (self.requested.contains(&task.id) || task.age >= DELAY)
    }
}

pub fn windows(ctx: &Context, view: &View<'_>, state: &mut UiState, actions: &mut Vec<Action>) {
    state.task_windows.forget_finished(view.tasks);
    for task in view.tasks {
        if !state.task_windows.visible(task) {
            continue;
        }
        let id = ViewportId::from_hash_of(("task", task.id));
        let percent = (task.progress.fraction() * 100.0) as u32;
        let builder = ViewportBuilder::default()
            .with_title(format!("{percent} % - {}", task.label))
            .with_inner_size(vec2(420.0, 150.0))
            .with_resizable(false)
            .with_maximize_button(false)
            .with_icon(view.icons.window_icon());
        let focus = state.task_windows.focus == Some(task.id);

        let hide = ctx.show_viewport_immediate(id, builder, |ui, _class| {
            if focus {
                ui.ctx()
                    .send_viewport_cmd(eframe::egui::ViewportCommand::Focus);
            }
            let frame = Frame::new()
                .fill(Skin::of(ui.ctx()).panel)
                .inner_margin(Margin::same(12));
            let hide = CentralPanel::default()
                .frame(frame)
                .show(ui, |ui| contents(ui, task, actions))
                .inner;
            hide || ui.input(|i| i.viewport().close_requested())
        });

        if focus {
            state.task_windows.focus = None;
        }
        if hide {
            state.task_windows.hide(task.id);
        }
    }
}

/// Retourne `true` si l'utilisateur demande à masquer la fenêtre.
fn contents(ui: &mut Ui, task: &TaskInfo, actions: &mut Vec<Action>) -> bool {
    widgets::truncated_label(ui, &task.title);
    widgets::truncated_label(ui, &task.progress.current);
    ui.add_space(6.0);
    progress_bar(ui, task);
    ui.add_space(4.0);
    widgets::truncated_label(ui, task.status());
    ui.add_space(8.0);

    let mut hide = false;
    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
        let enabled = task.phase != Phase::Cancelling;
        if widgets::dialog_button_enabled(ui, enabled, "Annuler").clicked() {
            actions.push(Action::CancelTask(task.id));
        }
        hide = widgets::dialog_button(ui, "Masquer").clicked();
    });
    hide
}
