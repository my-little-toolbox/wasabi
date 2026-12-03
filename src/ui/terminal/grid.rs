//! Dessin de la grille : fonds, texte par suites de caractères de même
//! couleur, soulignement, sélection et curseur.

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Color, CursorShape};
use eframe::egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use crate::terminal::session::Grid;
use crate::theme::Skin;
use crate::theme::terminal::TerminalPalette;

pub struct Layout {
    /// Coin de la première case.
    pub origin: Pos2,
    pub cell: Vec2,
    pub font: FontId,
}

impl Layout {
    fn cell_rect(&self, row: usize, column: usize, width: usize) -> Rect {
        Rect::from_min_size(
            self.origin + vec2(column as f32 * self.cell.x, row as f32 * self.cell.y),
            vec2(width as f32 * self.cell.x, self.cell.y),
        )
    }
}

/// Suite de caractères à dessiner d'un bloc.
struct Run {
    row: usize,
    column: usize,
    text: String,
    color: Color32,
}

pub fn paint(ui: &Ui, area: Rect, layout: &Layout, term: &Grid, focused: bool) {
    let skin = Skin::of(ui.ctx());
    let content = term.renderable_content();
    let palette = TerminalPalette::new(&skin, content.colors);
    let painter = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
    let background = palette.background();
    painter.rect_filled(area, 0.0, background);

    let offset = content.display_offset as i32;
    let cursor = content.cursor;
    let cursor_row = cursor.point.line.0 + offset;
    let show_cursor = cursor.shape != CursorShape::Hidden && cursor_row >= 0;
    let selection = content.selection;
    let rows = term.screen_lines();

    let mut runs: Vec<Run> = Vec::new();
    let mut cursor_cell = None;
    for indexed in content.display_iter {
        let cell = indexed.cell;
        if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
            continue;
        }
        let row = (indexed.point.line.0 + offset) as usize;
        if row >= rows {
            continue;
        }
        let column = indexed.point.column.0;
        let width = if cell.flags.contains(Flags::WIDE_CHAR) {
            2
        } else {
            1
        };

        let mut fg = cell.fg;
        if cell.flags.contains(Flags::BOLD)
            && let Color::Named(name) = fg
            && (name as usize) < 8
        {
            fg = Color::Named(name.to_bright());
        }
        let mut fg = palette.resolve(fg);
        let mut bg = palette.resolve(cell.bg);
        if cell.flags.contains(Flags::DIM) {
            fg = fg.gamma_multiply(0.66);
        }
        if cell.flags.contains(Flags::INVERSE) {
            std::mem::swap(&mut fg, &mut bg);
        }
        if selection.is_some_and(|s| s.contains(indexed.point)) {
            fg = palette.colors.selection_text;
            bg = palette.colors.selection;
        }
        if cell.flags.contains(Flags::HIDDEN) {
            fg = bg;
        }

        let rect = layout.cell_rect(row, column, width);
        if bg != background {
            painter.rect_filled(rect, 0.0, bg);
        }
        if cell.flags.intersects(Flags::ALL_UNDERLINES) {
            let y = rect.bottom() - 1.5;
            painter.hline(rect.x_range(), y, Stroke::new(1.0, fg));
        }
        if show_cursor && indexed.point == cursor.point {
            cursor_cell = Some((rect, cell.c, bg));
        }

        let c = cell.c;
        if c == ' ' || c == '\t' {
            continue;
        }
        let mut text = c.to_string();
        if let Some(extra) = cell.zerowidth() {
            text.extend(extra);
        }
        // Un caractère large est dessiné seul : la police de secours n'a pas
        // forcément une largeur de deux cases.
        let joinable = width == 1;
        match runs.last_mut() {
            Some(run)
                if joinable
                    && run.row == row
                    && run.color == fg
                    && run.column + run.text.chars().count() == column =>
            {
                run.text.push_str(&text);
            }
            _ => runs.push(Run {
                row,
                column,
                text,
                color: fg,
            }),
        }
    }

    for run in &runs {
        let pos = layout.cell_rect(run.row, run.column, 1).min;
        painter.text(
            pos,
            Align2::LEFT_TOP,
            &run.text,
            layout.font.clone(),
            run.color,
        );
    }

    if let Some((rect, c, bg)) = cursor_cell {
        let color = palette.cursor();
        let thin = |r: Rect| {
            painter.rect_filled(r, 0.0, color);
        };
        match cursor.shape {
            _ if !focused => {
                painter.rect_stroke(rect, 0.0, Stroke::new(1.0, color), StrokeKind::Inside);
            }
            CursorShape::Beam => thin(Rect::from_min_size(rect.min, vec2(2.0, rect.height()))),
            CursorShape::Underline => thin(Rect::from_min_max(
                pos2(rect.left(), rect.bottom() - 2.0),
                rect.max,
            )),
            CursorShape::HollowBlock => {
                painter.rect_stroke(rect, 0.0, Stroke::new(1.0, color), StrokeKind::Inside);
            }
            _ => {
                painter.rect_filled(rect, 0.0, color);
                if c != ' ' {
                    // Le caractère sous le curseur, couleur du fond.
                    painter.text(rect.min, Align2::LEFT_TOP, c, layout.font.clone(), bg);
                }
            }
        }
    }
}
