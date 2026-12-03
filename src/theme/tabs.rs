//! Onglets d'une boîte de dialogue (feuille de propriétés) : en relief, ceux
//! de Windows 98 (angles coupés d'un pixel, onglet choisi plus haut et plus
//! large, ouvert sur la page) ; sinon, aux couleurs et arrondis d'egui.

use eframe::egui::{
    Color32, CornerRadius, Galley, Id, Key, Modifiers, Painter, Rect, Sense, StrokeKind, Ui,
    UiBuilder, pos2, vec2,
};
use std::sync::Arc;

use super::Skin;
use super::bevel::{self, Part};

/// Marge horizontale du libellé dans son onglet.
const LABEL_PADDING_X: f32 = 6.0;
/// Marge verticale du libellé dans un onglet non choisi.
const LABEL_PADDING_Y: f32 = 3.0;
/// L'onglet choisi dépasse ses voisins de ce nombre de points, en haut et sur
/// les côtés.
const RAISE: f32 = 2.0;
/// Marge entre le bord de la page et son contenu.
const PAGE_MARGIN: f32 = 10.0;

/// Rangée d'onglets `labels` au-dessus d'une page qui occupe toute la place
/// restante de `ui`, et contenu de la page de l'onglet `selected`. Un clic,
/// Ctrl+Tab ou Ctrl+Pg. suiv. (Ctrl+Maj+Tab, Ctrl+Pg. préc. en arrière)
/// change `selected`.
pub fn show(
    ui: &mut Ui,
    salt: &str,
    labels: &[&str],
    selected: &mut usize,
    add_page: impl FnOnce(&mut Ui, usize),
) {
    if labels.is_empty() {
        return;
    }
    *selected = (*selected).min(labels.len() - 1);
    navigate_with_keyboard(ui, labels.len(), selected);

    let skin = Skin::of(ui.ctx());
    let galleys: Vec<Arc<Galley>> = labels
        .iter()
        .map(|label| {
            ui.painter()
                .layout_no_wrap((*label).to_owned(), skin.font.clone(), skin.text)
        })
        .collect();
    let text_height = galleys.iter().map(|g| g.size().y).fold(0.0, f32::max);
    let tab_height = (text_height + 2.0 * LABEL_PADDING_Y).round();

    let full = snap(ui.available_rect_before_wrap());
    let page = Rect::from_min_max(pos2(full.left(), full.top() + RAISE + tab_height), full.max);
    let mut left = full.left() + RAISE;
    let tabs: Vec<Rect> = galleys
        .iter()
        .map(|galley| {
            let width = (galley.size().x + 2.0 * LABEL_PADDING_X).round();
            let rect = Rect::from_min_size(pos2(left, full.top() + RAISE), vec2(width, tab_height));
            left += width;
            rect
        })
        .collect();

    let mut hovered = None;
    for (i, rect) in tabs.iter().enumerate() {
        let response = ui.interact(*rect, Id::unique((salt, "tab", i)), Sense::click());
        if response.clicked() {
            *selected = i;
        }
        if response.hovered() {
            hovered = Some(i);
        }
    }

    let painter = ui.painter();
    if skin.beveled {
        painter.rect_filled(page, 0.0, skin.panel);
        bevel::paint(painter, page, Part::Tab);
    } else {
        flat_page(ui, page);
    }
    for (i, (rect, galley)) in tabs.iter().zip(&galleys).enumerate() {
        if i == *selected {
            continue;
        }
        if skin.beveled {
            beveled_tab(painter, &skin, *rect, false);
        } else {
            flat_tab(ui, *rect, false, hovered == Some(i));
        }
        label(painter, *rect, galley, skin.text);
    }
    let rect = tabs[*selected].expand2(vec2(RAISE, 0.0));
    let rect = Rect::from_min_max(pos2(rect.left(), full.top()), rect.max);
    if skin.beveled {
        beveled_tab(painter, &skin, rect, true);
    } else {
        flat_tab(ui, rect, true, false);
    }
    label(painter, rect, &galleys[*selected], skin.text);

    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(page.shrink(PAGE_MARGIN))
            .id_salt((salt, *selected)),
    );
    add_page(&mut child, *selected);
    ui.advance_cursor_after_rect(full);
}

/// Ctrl+Tab, Ctrl+Pg. suiv. : onglet suivant ; avec Maj, ou Ctrl+Pg. préc. :
/// le précédent. En boucle, comme dans Windows.
fn navigate_with_keyboard(ui: &Ui, count: usize, selected: &mut usize) {
    let shift_ctrl = Modifiers::CTRL | Modifiers::SHIFT;
    let (next, previous) = ui.input_mut(|i| {
        let previous =
            i.consume_key(shift_ctrl, Key::Tab) || i.consume_key(Modifiers::CTRL, Key::PageUp);
        let next = i.consume_key(Modifiers::CTRL, Key::Tab)
            || i.consume_key(Modifiers::CTRL, Key::PageDown);
        (next, previous)
    });
    if next {
        *selected = (*selected + 1) % count;
    }
    if previous {
        *selected = (*selected + count - 1) % count;
    }
}

fn label(painter: &Painter, rect: Rect, galley: &Arc<Galley>, color: Color32) {
    let pos = rect.center() - galley.size() / 2.0;
    painter.galley(pos2(pos.x.round(), pos.y.round()), galley.clone(), color);
}

/// Onglet de Windows 98 : arêtes éclairées à gauche et en haut, sombres à
/// droite, angles coupés d'un pixel, aucun bord en bas. Choisi, il mord sur
/// le haut de la page pour s'ouvrir sur elle.
fn beveled_tab(painter: &Painter, skin: &Skin, rect: Rect, selected: bool) {
    let c = skin.bevel;
    let (l, t, r, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let fill = |min_x: f32, min_y: f32, max_x: f32, max_y: f32, color: Color32| {
        painter.rect_filled(
            Rect::from_min_max(pos2(min_x, min_y), pos2(max_x, max_y)),
            0.0,
            color,
        );
    };
    // Fond : sous l'onglet choisi, il efface les deux arêtes du haut de la page.
    let bottom = if selected { b + 2.0 } else { b };
    fill(l + 2.0, t + 2.0, r - 2.0, bottom, skin.panel);
    fill(l + 2.0, t + 1.0, r - 2.0, t + 2.0, skin.panel);
    // Gauche et haut, angle coupé.
    fill(l, t + 2.0, l + 1.0, b, c.highlight);
    fill(l + 1.0, t + 1.0, l + 2.0, t + 2.0, c.highlight);
    fill(l + 2.0, t, r - 2.0, t + 1.0, c.highlight);
    fill(l + 1.0, t + 2.0, l + 2.0, bottom, c.light);
    fill(l + 2.0, t + 1.0, r - 2.0, t + 2.0, c.light);
    // Droite, angle coupé.
    fill(r - 1.0, t + 2.0, r, b, c.dark_shadow);
    fill(r - 2.0, t + 1.0, r - 1.0, t + 2.0, c.dark_shadow);
    fill(r - 2.0, t + 2.0, r - 1.0, bottom, c.shadow);
}

/// Onglet aux couleurs d'egui : coins du haut arrondis, fond de la fenêtre
/// s'il est choisi (et sans trait en bas : il s'ouvre sur la page), plus
/// discret sinon.
fn flat_tab(ui: &Ui, rect: Rect, selected: bool, hovered: bool) {
    let visuals = ui.visuals();
    let widgets = &visuals.widgets;
    let radius = widgets.noninteractive.corner_radius.nw.max(2);
    let corners = CornerRadius {
        nw: radius,
        ne: radius,
        sw: 0,
        se: 0,
    };
    let fill = if selected {
        visuals.window_fill
    } else if hovered {
        widgets.hovered.weak_bg_fill
    } else {
        visuals.faint_bg_color
    };
    let stroke = widgets.noninteractive.bg_stroke;
    let painter = ui.painter();
    painter.rect(rect, corners, fill, stroke, StrokeKind::Inside);
    if selected {
        // Le trait du haut de la page s'interrompt sous l'onglet choisi.
        let gap = Rect::from_min_max(
            pos2(rect.left() + stroke.width, rect.bottom() - stroke.width),
            pos2(rect.right() - stroke.width, rect.bottom() + stroke.width),
        );
        painter.rect_filled(gap, 0.0, fill);
    }
}

fn flat_page(ui: &Ui, page: Rect) {
    let visuals = ui.visuals();
    let radius = visuals.widgets.noninteractive.corner_radius.nw;
    let corners = CornerRadius {
        nw: 0,
        ne: radius,
        sw: radius,
        se: radius,
    };
    ui.painter().rect(
        page,
        corners,
        visuals.window_fill,
        visuals.widgets.noninteractive.bg_stroke,
        StrokeKind::Inside,
    );
}

/// Arrondit au point entier : les arêtes d'un pixel restent nettes.
fn snap(rect: Rect) -> Rect {
    Rect::from_min_max(rect.min.round(), rect.max.round())
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{CentralPanel, Context, Event, RawInput};

    /// Affiche trois onglets après la touche `key` (avec `modifiers`) et rend
    /// l'onglet choisi.
    fn after_key(selected: usize, key: Key, modifiers: Modifiers) -> usize {
        let ctx = Context::default();
        let mut selected = selected;
        let input = RawInput {
            events: vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            CentralPanel::default().show(ui, |ui| {
                show(ui, "test", &["A", "B", "C"], &mut selected, |_, _| {});
            });
        });
        output.textures_delta.clear();
        selected
    }

    #[test]
    fn keyboard_cycles_through_tabs() {
        let ctrl = Modifiers::CTRL;
        let shift_ctrl = Modifiers::CTRL | Modifiers::SHIFT;
        assert_eq!(after_key(0, Key::Tab, ctrl), 1);
        assert_eq!(after_key(2, Key::Tab, ctrl), 0);
        assert_eq!(after_key(0, Key::Tab, shift_ctrl), 2);
        assert_eq!(after_key(1, Key::PageDown, ctrl), 2);
        assert_eq!(after_key(0, Key::PageUp, ctrl), 2);
        // Tab seul déplace le focus, pas l'onglet.
        assert_eq!(after_key(0, Key::Tab, Modifiers::NONE), 0);
    }
}
