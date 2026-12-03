//! Page du manuel : blocs Markdown dessinés avec egui, aux couleurs du
//! thème, sur le fond des listes. Les captures tiennent dans la largeur de
//! la page ; un clic les montre en taille réelle, un autre les réduit.

use std::collections::HashSet;

use eframe::egui::{
    Align, CursorIcon, Frame, Grid, Margin, Rect, Response, RichText, Sense, Stroke, Ui, pos2, vec2,
};

use super::HelpState;
use crate::help;
use crate::help::images::Picture;
use crate::help::markdown::{Block, Inline, Row, Target};
use crate::theme::{Skin, chrome};
use crate::ui::widgets::Hint;
use crate::ui::{View, widgets};

/// Marge entre le cadre et le texte.
const MARGIN: i8 = 16;
/// Largeur de lecture : au-delà, les lignes deviennent pénibles à suivre.
const MAX_WIDTH: f32 = 1000.0;
/// Espace entre deux blocs.
const GAP: f32 = 8.0;
/// Espace entre deux colonnes d'un tableau.
const COLUMN_GAP: f32 = 12.0;
/// Largeur sous laquelle une colonne de tableau n'est pas réduite.
const MIN_COLUMN: f32 = 60.0;
/// Place réservée au numéro ou à la puce d'une liste.
const MARKER: f32 = 22.0;

pub fn show(ui: &mut Ui, view: &View<'_>, help: &mut HelpState, clicked: &mut Option<Target>) {
    let Some(page) = help::manual().page(&help.location.page) else {
        return;
    };
    let scroll = help.scroll.take();
    // Barre de défilement verticale comprise.
    let width = (ui.available_width() - 2.0 * f32::from(MARGIN) - 22.0).clamp(200.0, MAX_WIDTH);
    let size = ui.available_size();
    widgets::sunken_view(ui, size, |ui| {
        chrome::scroll_area(ui, "help_page", [true, true], |area, ui| {
            // Nouvelle page sans titre visé : retour en haut.
            let area = if scroll == Some(None) {
                area.scroll_offset(vec2(0.0, 0.0))
            } else {
                area
            };
            area.auto_shrink(false).show(ui, |ui| {
                Frame::new()
                    .inner_margin(Margin::same(MARGIN))
                    .show(ui, |ui| {
                        ui.set_width(width);
                        // Un thème qui fixe la couleur du texte (Chicago 95)
                        // effacerait celle des liens : les états des widgets
                        // portent déjà la couleur du texte.
                        ui.visuals_mut().override_text_color = None;
                        let mut renderer = Renderer {
                            view,
                            enlarged: &mut help.enlarged,
                            anchor: scroll.flatten(),
                            clicked,
                            tables: 0,
                        };
                        renderer.blocks(ui, &page.blocks);
                    });
            })
        });
    });
}

/// Police d'un texte suivi.
#[derive(Clone, Copy)]
enum Font {
    Body,
    /// En-tête de tableau.
    Strong,
    /// Titre, de taille multipliée.
    Heading(f32),
}

struct Renderer<'a> {
    view: &'a View<'a>,
    enlarged: &'a mut HashSet<String>,
    /// Titre à montrer, jusqu'à ce qu'il soit dessiné.
    anchor: Option<String>,
    clicked: &'a mut Option<Target>,
    /// Tableaux déjà dessinés : identifiant de chacun.
    tables: usize,
}

impl Renderer<'_> {
    fn blocks(&mut self, ui: &mut Ui, blocks: &[Block]) {
        for (i, block) in blocks.iter().enumerate() {
            if i > 0 {
                ui.add_space(GAP);
            }
            self.block(ui, block);
        }
    }

    fn block(&mut self, ui: &mut Ui, block: &Block) {
        match block {
            Block::Heading {
                level,
                anchor,
                content,
            } => {
                let scale = match level {
                    1 => 1.6,
                    2 => 1.3,
                    3 => 1.12,
                    _ => 1.0,
                };
                if *level > 1 {
                    ui.add_space(GAP);
                }
                let response = self.text(ui, content, Font::Heading(scale));
                if *level <= 2 {
                    ui.separator();
                }
                if self.anchor.as_deref() == Some(anchor.as_str()) {
                    response.scroll_to_me(Some(Align::TOP));
                    self.anchor = None;
                }
            }
            Block::Paragraph(content) => match content.as_slice() {
                [Inline::Image { source, alt }] => {
                    let width = ui.available_width();
                    self.image(ui, source, alt, width);
                }
                _ => {
                    self.text(ui, content, Font::Body);
                }
            },
            Block::List { start, items } => {
                for (i, item) in items.iter().enumerate() {
                    let marker = match start {
                        Some(first) => format!("{}.", first + i as u64),
                        None => "•".to_owned(),
                    };
                    ui.horizontal_top(|ui| {
                        let (rect, _) = ui.allocate_exact_size(
                            vec2(MARKER, ui.text_style_height(&eframe::egui::TextStyle::Body)),
                            Sense::hover(),
                        );
                        let skin = Skin::of(ui.ctx());
                        // Aligné sur la première ligne de l'élément.
                        ui.painter().text(
                            rect.right_top() - vec2(6.0, 0.0),
                            eframe::egui::Align2::RIGHT_TOP,
                            marker,
                            skin.font,
                            skin.text,
                        );
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            self.blocks(ui, item);
                        });
                    });
                }
            }
            Block::Code(code) => {
                Frame::new()
                    .fill(ui.visuals().code_bg_color)
                    .corner_radius(ui.visuals().widgets.noninteractive.corner_radius)
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(code).monospace());
                    });
            }
            Block::Quote(blocks) => {
                let response = Frame::new()
                    .inner_margin(Margin {
                        left: 14,
                        ..Margin::ZERO
                    })
                    .show(ui, |ui| self.blocks(ui, blocks))
                    .response;
                let rect = response.rect;
                let stroke = Stroke::new(3.0, Skin::of(ui.ctx()).accent);
                ui.painter()
                    .vline(rect.left() + 2.0, rect.y_range(), stroke);
            }
            Block::Table { head, rows } => self.table(ui, head, rows),
            Block::Rule => {
                ui.separator();
            }
        }
    }

    /// Texte suivi, coupé à la largeur disponible ; les liens se cliquent.
    fn text(&mut self, ui: &mut Ui, content: &[Inline], font: Font) -> Response {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for inline in content {
                match inline {
                    Inline::Text { text, style, link } => {
                        let mut rich = RichText::new(text);
                        match font {
                            Font::Body => {}
                            Font::Strong => rich = rich.strong(),
                            Font::Heading(scale) => {
                                let size = Skin::of(ui.ctx()).font.size * scale;
                                rich = rich.size(size).strong();
                            }
                        }
                        if style.strong {
                            rich = rich.strong();
                        }
                        if style.emphasis {
                            rich = rich.italics();
                        }
                        if style.code {
                            rich = rich.code();
                        }
                        match link {
                            Some(target @ (Target::Page { .. } | Target::Web(_))) => {
                                let mut response = ui.link(rich);
                                if let Target::Web(url) = target {
                                    response = response.hint(url);
                                }
                                if response.clicked() {
                                    *self.clicked = Some(target.clone());
                                }
                            }
                            _ => {
                                ui.label(rich);
                            }
                        }
                    }
                    Inline::Image { source, alt } => {
                        let width = ui.available_width();
                        self.image(ui, source, alt, width);
                    }
                    Inline::Break => ui.end_row(),
                }
            }
        })
        .response
    }

    /// Capture du manuel, réduite à `max_width` sauf si elle a été agrandie.
    fn image(&mut self, ui: &mut Ui, source: &str, alt: &str, max_width: f32) {
        let Some([width, height]) = help::image_size(source) else {
            ui.weak(format!("[{alt}]"));
            return;
        };
        // Un pixel de la capture par pixel de l'écran.
        let natural = vec2(width as f32, height as f32) / ui.ctx().pixels_per_point();
        let enlarged = self.enlarged.contains(source);
        let reducible = natural.x > max_width;
        let scale = if enlarged || !reducible {
            1.0
        } else {
            max_width / natural.x
        };
        let sense = if reducible || enlarged {
            Sense::CLICK
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(natural * scale, sense);
        if ui.is_rect_visible(rect) {
            match self.view.help_images.get(ui.ctx(), source) {
                Picture::Ready(texture) => {
                    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    ui.painter().image(texture.id(), rect, uv, Skin::PLAIN_TINT);
                }
                Picture::Loading => {}
                Picture::Missing => {
                    ui.painter().text(
                        rect.center(),
                        eframe::egui::Align2::CENTER_CENTER,
                        alt,
                        Skin::of(ui.ctx()).font,
                        Skin::of(ui.ctx()).weak_text,
                    );
                }
            }
            chrome::thin_frame(ui, rect.expand(1.0));
        }
        if !(reducible || enlarged) {
            return;
        }
        let (hint, cursor) = if enlarged {
            ("cliquer pour réduire", CursorIcon::ZoomOut)
        } else {
            ("cliquer pour voir en taille réelle", CursorIcon::ZoomIn)
        };
        let response = response
            .on_hover_cursor(cursor)
            .hint(format!("{alt} ({hint})"));
        if response.clicked() && !self.enlarged.remove(source) {
            self.enlarged.insert(source.to_owned());
        }
    }

    /// Tableau dont les colonnes se partagent la largeur de la page.
    fn table(&mut self, ui: &mut Ui, head: &Row, rows: &[Row]) {
        let columns = rows.iter().map(Vec::len).fold(head.len(), usize::max);
        if columns == 0 {
            return;
        }
        // Estimation large : une colonne étroite ne doit pas couper ses mots.
        let char_width = Skin::of(ui.ctx()).font.size * 0.62;
        let natural: Vec<f32> = (0..columns)
            .map(|c| {
                std::iter::once(head)
                    .chain(rows)
                    .filter_map(|row| row.get(c))
                    .map(|cell| cell_width(cell, char_width) + 4.0)
                    .fold(0.0, f32::max)
            })
            .collect();
        let available = ui.available_width() - COLUMN_GAP * (columns - 1) as f32;
        let widths = fit_columns(&natural, available);
        self.tables += 1;
        Grid::new(("help_table", self.tables))
            // En-tête sur le fond des boutons, une ligne sur deux teintée.
            .with_row_color(|row, style| {
                let visuals = &style.visuals;
                match row {
                    0 => Some(visuals.widgets.inactive.weak_bg_fill),
                    row if row % 2 == 0 => Some(visuals.faint_bg_color),
                    _ => None,
                }
            })
            .spacing(vec2(COLUMN_GAP, 4.0))
            .min_col_width(0.0)
            .show(ui, |ui| {
                for (c, width) in widths.iter().enumerate() {
                    let cell = head.get(c).map_or(&[][..], Vec::as_slice);
                    self.cell(ui, cell, *width, Font::Strong);
                }
                ui.end_row();
                for row in rows {
                    for (c, width) in widths.iter().enumerate() {
                        let cell = row.get(c).map_or(&[][..], Vec::as_slice);
                        self.cell(ui, cell, *width, Font::Body);
                    }
                    ui.end_row();
                }
            });
    }

    fn cell(&mut self, ui: &mut Ui, content: &[Inline], width: f32, font: Font) {
        ui.vertical(|ui| {
            ui.set_width(width);
            self.text(ui, content, font);
        });
    }
}

/// Largeur d'une cellule sur une ligne, estimée (texte et captures).
fn cell_width(content: &[Inline], char_width: f32) -> f32 {
    content
        .iter()
        .map(|inline| match inline {
            Inline::Text { text, .. } => text.chars().count() as f32 * char_width,
            Inline::Image { source, .. } => {
                help::image_size(source).map_or(0.0, |[width, _]| width as f32)
            }
            Inline::Break => 0.0,
        })
        .sum()
}

/// Largeurs des colonnes : leur largeur naturelle si tout tient, sinon les
/// colonnes étroites la gardent et les autres se partagent le reste.
fn fit_columns(natural: &[f32], available: f32) -> Vec<f32> {
    if natural.iter().sum::<f32>() <= available {
        return natural.to_vec();
    }
    let mut widths = natural.to_vec();
    let mut fixed = vec![false; natural.len()];
    loop {
        let free = fixed.iter().filter(|f| !**f).count();
        if free == 0 {
            break;
        }
        let taken: f32 = (0..widths.len())
            .filter(|&i| fixed[i])
            .map(|i| widths[i])
            .sum();
        let share = ((available - taken) / free as f32).max(MIN_COLUMN);
        let mut changed = false;
        for i in 0..widths.len() {
            if !fixed[i] && natural[i] <= share {
                fixed[i] = true;
                changed = true;
            }
        }
        if !changed {
            for i in 0..widths.len() {
                if !fixed[i] {
                    widths[i] = share;
                }
            }
            break;
        }
    }
    widths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_columns_keep_their_width() {
        assert_eq!(fit_columns(&[50.0, 100.0], 400.0), [50.0, 100.0]);
        assert_eq!(fit_columns(&[80.0, 900.0], 400.0), [80.0, 320.0]);
        assert_eq!(fit_columns(&[600.0, 600.0], 400.0), [200.0, 200.0]);
        // Jamais plus étroite que le minimum, quitte à déborder.
        assert_eq!(fit_columns(&[500.0, 500.0, 500.0], 90.0), [60.0; 3]);
    }

    #[test]
    fn cell_widths_count_text_and_images() {
        let text = Inline::Text {
            text: "abcd".into(),
            style: Default::default(),
            link: None,
        };
        assert_eq!(cell_width(&[text], 2.0), 8.0);
    }
}
