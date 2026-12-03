//! Vue « Détails » : colonnes triables.

use eframe::egui::{Align2, Color32, CursorIcon, Pos2, Rect, Sense, Ui, pos2, vec2};

use super::gestures::{self, Item};
use super::vertical_scroll;
use crate::fs::entry::FileEntry;
use crate::git::Lines;
use crate::model::action::Action;
use crate::model::settings::{ColumnWidths, DetailsColumn, SortColumn};
use crate::theme::icons::Icon;
use crate::theme::{Skin, chrome};
use crate::ui::git_status;
use crate::ui::widgets::Hint;
use crate::ui::{UiState, View, widgets};
use crate::util::format;

const ROW: f32 = 18.0;
const HEADER: f32 = 20.0;

/// Colonnes et leur titre. Pour en ajouter une, compléter aussi `value`.
const COLUMNS: [(DetailsColumn, &str); 5] = [
    (DetailsColumn::Name, "Nom"),
    (DetailsColumn::Size, "Taille"),
    (DetailsColumn::GitLines, "Lignes Git"),
    (DetailsColumn::Type, "Type"),
    (DetailsColumn::Modified, "Modifié le"),
];

/// Moitié de la largeur de la poignée posée sur le bord droit d'un en-tête.
const GRIP: f32 = 3.0;

/// Colonne affichée : identifiant, titre, largeur à l'écran.
#[derive(Clone, Copy)]
struct Column {
    id: DetailsColumn,
    title: &'static str,
    width: f32,
}

impl Column {
    /// Critère de tri ; la colonne de Git n'est pas triable.
    fn sort(self) -> Option<SortColumn> {
        match self.id {
            DetailsColumn::Name => Some(SortColumn::Name),
            DetailsColumn::Size => Some(SortColumn::Size),
            DetailsColumn::GitLines => None,
            DetailsColumn::Type => Some(SortColumn::Type),
            DetailsColumn::Modified => Some(SortColumn::Modified),
        }
    }
}

/// Redimensionnement en cours : la largeur suit la souris depuis l'endroit
/// où on a saisi le bord ; elle n'est enregistrée qu'au relâchement.
#[derive(Debug, Clone, Copy)]
pub struct ColumnResize {
    column: DetailsColumn,
    start_width: f32,
    start_x: f32,
}

impl ColumnResize {
    fn width(self, pointer_x: f32) -> f32 {
        (self.start_width + pointer_x - self.start_x)
            .clamp(f32::from(ColumnWidths::MIN), f32::from(ColumnWidths::MAX))
    }
}

/// Colonnes affichées : celle de Git seulement dans un dépôt.
fn columns(ui: &Ui, view: &View<'_>, state: &UiState) -> Vec<Column> {
    let repository = view.git.in_repository(&view.directory.path);
    let widths = view.settings.view.widths;
    let pointer = ui.input(|i| i.pointer.latest_pos());
    COLUMNS
        .into_iter()
        .filter(|c| c.0 != DetailsColumn::GitLines || repository)
        .map(|(id, title)| {
            let width = match (state.column_resize, pointer) {
                (Some(resize), Some(pointer)) if resize.column == id => resize.width(pointer.x),
                _ => f32::from(widths.get(id)),
            };
            Column { id, title, width }
        })
        .collect()
}

pub fn show(ui: &mut Ui, view: &View<'_>, state: &mut UiState, actions: &mut Vec<Action>) {
    state.grid_columns = 1;
    let columns = columns(ui, view, state);
    let total: f32 = columns.iter().map(|c| c.width).sum();

    chrome::scroll_area(ui, "details_horizontal", [true, false], |area, ui| {
        area.auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            // La barre verticale des lignes a sa place à droite des colonnes :
            // elle n'en cache aucune et, tout à droite, touche le bord de la
            // zone (le coin entre les deux barres reste vide).
            let bar = ui.spacing().scroll.allocated_width();
            let width = total.max(ui.available_width() - bar);
            ui.set_width(width + bar);
            header(ui, view, state, &columns, width + bar, actions);
            rows(ui, view, state, &columns, width, actions);
        })
    });
}

fn header(
    ui: &mut Ui,
    view: &View<'_>,
    state: &mut UiState,
    columns: &[Column],
    width: f32,
    actions: &mut Vec<Action>,
) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, HEADER), Sense::empty());
    chrome::header_row(ui, rect);
    let skin = Skin::of(ui.ctx());

    let sort = view.settings.view.sort;
    let mut x = rect.left();
    for &column in columns {
        let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(column.width, HEADER));
        let sorted = column.sort();
        let sense = if sorted.is_some() {
            Sense::CLICK
        } else {
            Sense::hover()
        };
        let mut response = ui.interact(cell, ui.scope_id().with(column.title), sense);
        if sorted.is_none() {
            response = response.hint(
                "Lignes ajoutées et retirées depuis le dernier commit, \
                 fichiers non suivis compris",
            );
        }
        chrome::header_cell(ui, cell, &response);

        widgets::elided_text(
            ui,
            cell.left_center() + vec2(6.0, 0.0),
            column.width - 24.0,
            column.title,
            skin.text,
        );
        if sorted == Some(sort.column) {
            sort_arrow(
                ui,
                view,
                cell.right_center() - vec2(10.0, 0.0),
                sort.ascending,
            );
        }
        if let Some(sorted) = sorted
            && response.clicked()
        {
            actions.push(Action::SortBy(sorted));
        }
        x += column.width;
    }

    // Poignées après les en-têtes : elles passent devant eux.
    let mut x = rect.left();
    for &column in columns {
        x += column.width;
        resize_grip(ui, state, column, x, rect, actions);
    }
}

/// Bord droit d'un en-tête : le glisser change la largeur de la colonne.
fn resize_grip(
    ui: &Ui,
    state: &mut UiState,
    column: Column,
    right: f32,
    header: Rect,
    actions: &mut Vec<Action>,
) {
    let grip = Rect::from_x_y_ranges(right - GRIP..=right + GRIP, header.y_range());
    let id = ui.scope_id().with(("resize", column.id));
    let response = ui
        .interact(grip, id, Sense::DRAG)
        .on_hover_cursor(CursorIcon::ResizeColumn);
    if response.drag_started()
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
    {
        state.column_resize = Some(ColumnResize {
            column: column.id,
            start_width: column.width,
            start_x: origin.x,
        });
    }
    let resizing = state.column_resize.filter(|r| r.column == column.id);
    if resizing.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeColumn);
    }
    if response.drag_stopped() {
        if resizing.is_some() {
            // La largeur affichée tient déjà compte de la souris.
            actions.push(Action::SetColumnWidth(
                column.id,
                column.width.round() as u16,
            ));
        }
        state.column_resize = None;
    }
}

/// Flèche indiquant le sens du tri.
fn sort_arrow(ui: &Ui, view: &View<'_>, center: Pos2, ascending: bool) {
    let icon = if ascending {
        Icon::SortAscending
    } else {
        Icon::SortDescending
    };
    let rect = Rect::from_center_size(center, vec2(12.0, 12.0));
    view.icons
        .paint(ui.painter(), rect, icon, Skin::of(ui.ctx()).weak_text);
}

fn rows(
    ui: &mut Ui,
    view: &View<'_>,
    state: &mut UiState,
    columns: &[Column],
    width: f32,
    actions: &mut Vec<Action>,
) {
    let entries = view.directory.visible();
    // Lu en arrière-plan : la colonne se remplit quand Git a répondu.
    let lines = columns
        .iter()
        .any(|c| c.id == DetailsColumn::GitLines)
        .then(|| view.git.line_counts(&view.directory.path))
        .flatten();

    vertical_scroll(ui, state.reset_content_scroll, |area, ui| {
        area.show_rows(ui, ROW, entries.len(), |ui, range| {
            let origin = ui.max_rect().min - vec2(0.0, range.start as f32 * ROW);
            let slot =
                |index: usize| Rect::from_min_size(pos2(0.0, index as f32 * ROW), vec2(width, ROW));
            gestures::background(ui, view, state, origin, actions);
            // Un point de large : le défilement horizontal reste où il est.
            let focus_target =
                |index: usize| Rect::from_min_size(pos2(0.0, index as f32 * ROW), vec2(1.0, ROW));
            gestures::scroll_to_focus(ui, view, state, origin, focus_target);

            for entry in &entries[range] {
                let (rect, _) = ui.allocate_exact_size(vec2(width, ROW), Sense::empty());
                // On saisit l'élément par son nom ; ailleurs, on trace un rectangle.
                let grab = ui
                    .input(|i| i.pointer.press_origin())
                    .is_some_and(|p| p.x < rect.left() + columns[0].width);
                let item = Item {
                    entry,
                    rect,
                    grab,
                    origin,
                };
                let (response, selected) = gestures::place(ui, view, state, item, actions);
                if response.hovered() && !selected && !state.mouse_gesture() {
                    chrome::hover(ui, rect);
                }
                let changed = lines
                    .as_deref()
                    .zip(entry.path.file_name())
                    .and_then(|(lines, name)| lines.child(name));
                let cells = Cells {
                    columns,
                    changed,
                    selected,
                };
                row(ui, view, entry, rect, &cells);
            }

            gestures::update_band(ui, view, state, origin, slot, actions);
        })
    });
}

/// Ce que la ligne affiche en plus de l'élément.
struct Cells<'a> {
    columns: &'a [Column],
    /// Lignes changées sous cet élément (Git).
    changed: Option<Lines>,
    selected: bool,
}

fn row(ui: &Ui, view: &View<'_>, entry: &FileEntry, rect: Rect, cells: &Cells<'_>) {
    let selected = cells.selected;
    let skin = Skin::of(ui.ctx());
    let painter = ui.painter();
    // Thèmes d'egui : toute la ligne est surlignée. « Chicago 95 » : le nom.
    if selected && !skin.beveled {
        chrome::selection(ui, painter, rect);
    }
    let text_color = if selected && !skin.beveled {
        skin.selection_text
    } else {
        skin.text
    };
    let icon_rect = Rect::from_min_size(rect.min + vec2(4.0, 1.0), vec2(16.0, 16.0));
    let tint = skin.item_tint(false, entry.hidden);
    widgets::entry_picture(ui, view, entry, icon_rect, tint);
    let mut name_start = icon_rect.right() + 4.0;
    if entry.is_dir()
        && let Some(changed) = view.git.badge(&entry.path)
    {
        git_status::row_badge(ui, view, icon_rect, changed);
        name_start += git_status::ROW_BADGE_SHIFT;
    }
    let marked = view.marker.and_then(|m| m.child(&entry.name));
    if let Some(mark) = marked {
        let center = pos2(name_start + 4.0, rect.center().y);
        git_status::mark(ui, center, mark);
        name_start += git_status::MARK_SPACE;
    }

    let mut x = rect.left();
    for &column in cells.columns {
        let column_width = column.width;
        let y = rect.center().y;
        let column = match column.sort() {
            Some(column) => column,
            None => {
                if let Some(lines) = cells.changed {
                    let cell = Rect::from_x_y_ranges(x..=x + column_width, rect.y_range());
                    // Sur la sélection d'egui, les couleurs seraient illisibles.
                    let plain = (selected && !skin.beveled).then_some(text_color);
                    line_counts(ui, cell, lines, plain);
                }
                x += column_width;
                continue;
            }
        };
        let text = value(entry, column);
        match column {
            SortColumn::Name => {
                let start = name_start;
                let available = x + column_width - start - 6.0;
                let mut color = text_color;
                if selected && skin.beveled {
                    let text_width = widgets::text_width(ui, &text).min(available);
                    let highlight = widgets::label_highlight(start, rect, text_width);
                    color = widgets::selection_colors(ui, highlight, true);
                }
                widgets::elided_text(ui, pos2(start, y), available, &text, color);
            }
            SortColumn::Size => {
                painter.text(
                    pos2(x + column_width - 8.0, y),
                    Align2::RIGHT_CENTER,
                    text,
                    skin.font.clone(),
                    text_color,
                );
            }
            _ => widgets::elided_text(ui, pos2(x + 6.0, y), column_width - 12.0, &text, text_color),
        }
        x += column_width;
    }
}

/// « +12 −3 », aligné à droite ; « binaire » si rien n'a pu être compté.
fn line_counts(ui: &Ui, cell: Rect, lines: Lines, plain: Option<Color32>) {
    let skin = Skin::of(ui.ctx());
    let colors = skin.status_colors();
    let mut parts = Vec::new();
    if lines.removed > 0 {
        parts.push((format!("−{}", lines.removed), colors.bad));
    }
    if lines.added > 0 || (lines.removed == 0 && !lines.partial) {
        parts.push((format!("+{}", lines.added), colors.good));
    }
    if parts.is_empty() {
        parts.push(("binaire".to_owned(), skin.weak_text));
    }
    // De droite à gauche.
    let mut right = cell.right() - 8.0;
    for (text, color) in parts {
        let drawn = ui.painter().text(
            pos2(right, cell.center().y),
            Align2::RIGHT_CENTER,
            text,
            skin.font.clone(),
            plain.unwrap_or(color),
        );
        right = drawn.left() - 6.0;
        if right < cell.left() {
            break;
        }
    }
}

fn value(entry: &FileEntry, column: SortColumn) -> String {
    match column {
        SortColumn::Name => entry.name.clone(),
        SortColumn::Size if entry.is_dir() => String::new(),
        SortColumn::Size => format::size(entry.size),
        SortColumn::Type => entry.type_label(),
        SortColumn::Modified => format::date(entry.modified),
    }
}
