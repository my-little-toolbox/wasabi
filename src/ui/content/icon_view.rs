//! Vue « Grandes icônes ». Seules les lignes visibles sont dessinées.

use eframe::egui::{Align, Pos2, Rect, Sense, TextFormat, Ui, Vec2, pos2, text::LayoutJob, vec2};

use super::gestures::{self, Item};
use super::vertical_scroll;
use crate::fs::entry::FileEntry;
use crate::model::action::Action;
use crate::theme::{Skin, chrome};
use crate::ui::git_status;
use crate::ui::widgets::Hint;
use crate::ui::{UiState, View, widgets};

/// Dimensions d'une case pour une taille d'icône donnée.
fn cell_size(icon: f32) -> Vec2 {
    vec2((icon + 20.0).max(96.0), icon + 44.0)
}

/// Zone réellement cliquable d'une case : l'espace autour reste « vide » et
/// permet de commencer un rectangle de sélection.
fn hit_area(cell: Rect) -> Rect {
    cell.shrink2(vec2(8.0, 3.0))
}

pub fn show(ui: &mut Ui, view: &View<'_>, state: &mut UiState, actions: &mut Vec<Action>) {
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    let entries = view.directory.visible();
    let icon = view.settings.view.icon_size.points();
    let size = cell_size(icon);
    let usable = ui.available_width() - ui.spacing().scroll.bar_width - 4.0;
    let columns = ((usable / size.x).floor() as usize).max(1);
    state.grid_columns = columns;
    let rows = entries.len().div_ceil(columns);

    vertical_scroll(ui, state.reset_content_scroll, |area, ui| {
        area.show_rows(ui, size.y, rows, |ui, range| {
            // Coin supérieur gauche de la liste entière, même hors de l'écran.
            let origin = ui.max_rect().min - vec2(0.0, range.start as f32 * size.y);
            let slot = |index: usize| {
                let column = (index % columns) as f32;
                let row = (index / columns) as f32;
                Rect::from_min_size(Pos2::new(column * size.x, row * size.y), size)
            };
            gestures::background(ui, view, state, origin, actions);
            gestures::scroll_to_focus(ui, view, state, origin, slot);

            for row in range {
                let start = row * columns;
                let end = (start + columns).min(entries.len());
                ui.horizontal(|ui| {
                    for entry in &entries[start..end] {
                        cell(ui, view, state, entry, origin, actions);
                    }
                });
            }

            let item_rect = |index| hit_area(slot(index));
            gestures::update_band(ui, view, state, origin, item_rect, actions);
        })
    });
}

fn cell(
    ui: &mut Ui,
    view: &View<'_>,
    state: &mut UiState,
    entry: &FileEntry,
    origin: Pos2,
    actions: &mut Vec<Action>,
) {
    let icon = view.settings.view.icon_size.points();
    let (rect, _) = ui.allocate_exact_size(cell_size(icon), Sense::empty());
    let hit = hit_area(rect);
    let item = Item {
        entry,
        rect: hit,
        grab: true,
        origin,
    };
    let (response, selected) = gestures::place(ui, view, state, item, actions);
    if !ui.is_rect_visible(rect) {
        return;
    }

    let skin = Skin::of(ui.ctx());
    let icon_rect = Rect::from_min_size(
        pos2(rect.center().x - icon / 2.0, rect.top() + 6.0),
        vec2(icon, icon),
    );
    // Thèmes d'egui : toute la case réagit au survol et à la sélection.
    if !skin.beveled {
        if selected {
            chrome::selection(ui, ui.painter(), hit);
        } else if response.hovered() && !state.mouse_gesture() {
            chrome::hover(ui, hit);
        }
    }
    let tint = skin.item_tint(selected, entry.hidden);
    widgets::entry_picture(ui, view, entry, icon_rect, tint);
    if entry.is_dir()
        && let Some(changed) = view.git.badge(&entry.path)
    {
        git_status::corner_badge(ui, view, icon_rect, tint, changed);
    }
    let marked = view.marker.and_then(|m| m.child(&entry.name));
    let mark_space = marked.map_or(0.0, |_| git_status::MARK_SPACE);

    // Nom centré sur deux lignes au maximum.
    let color = if selected {
        skin.selection_text
    } else {
        skin.text
    };
    let painter = ui.painter();
    // La première ligne garde une place pour la pastille.
    let mut job = LayoutJob::default();
    job.append(
        &entry.name,
        mark_space,
        TextFormat::simple(skin.font.clone(), color),
    );
    job.wrap.max_width = rect.width() - 8.0;
    job.wrap.max_rows = 2;
    job.wrap.break_anywhere = true;
    job.halign = Align::Center;
    let galley = painter.layout_job(job);

    let anchor = pos2(rect.center().x, icon_rect.bottom() + 3.0);
    if selected && skin.beveled {
        let background = galley
            .rect
            .translate(anchor.to_vec2())
            .expand2(vec2(2.0, 0.0));
        painter.rect_filled(background, 0.0, skin.selection);
    }
    let first = galley.rows.first().and_then(|row| {
        let glyph = row.glyphs.first()?;
        let x = row.pos.x + glyph.pos.x - git_status::MARK_SPACE / 2.0 - 1.0;
        Some(anchor + vec2(x, row.pos.y + row.size.y / 2.0))
    });
    painter.galley(anchor, galley, color);
    if let (Some(mark), Some(center)) = (marked, first) {
        git_status::mark(ui, center, mark);
    }

    if !state.mouse_gesture() && !eframe::egui::Popup::is_any_open(ui.ctx()) {
        response.hint(&entry.name);
    }
}
