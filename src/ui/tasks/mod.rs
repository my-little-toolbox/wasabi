//! Suivi des actions en cours : fenêtres de progression et indicateur de la
//! barre d'état.

mod indicator;
mod window;

pub use indicator::{INDICATOR_WIDTH, indicator};
pub use window::{Windows, windows};

use eframe::egui::Ui;

use crate::model::task::{Phase, TaskInfo};
use crate::theme::chrome;

fn progress_bar(ui: &mut Ui, task: &TaskInfo) {
    let fraction = match task.phase {
        Phase::Waiting | Phase::Preparing => 0.0,
        Phase::Running | Phase::Cancelling => task.progress.fraction(),
    };
    chrome::progress_bar(ui, fraction);
}
