//! Barre des favoris, sous la barre d'adresse : le contenu de la racine
//! « Barre des favoris », un chevron « » » pour ce qui ne tient pas, et
//! « Autres favoris » à droite, comme dans Firefox.

use eframe::egui::{Align, Layout, Rect, Response, Sense, Ui, pos2, vec2};

use super::{ICON, View, icon_for, menu};
use crate::model::action::Action;
use crate::model::bookmarks::{Folder, Item, Root};
use crate::theme::icons::Icon;
use crate::theme::{Skin, chrome};
use crate::ui::widgets;
use crate::ui::widgets::Hint;

const HEIGHT: f32 = 22.0;
/// Marge de part et d'autre d'un bouton.
const PADDING: f32 = 5.0;
/// Entre l'icône et le nom.
const GAP: f32 = 4.0;
/// Au-delà, le nom est coupé avec « … ».
const MAX_TEXT: f32 = 150.0;
const CHEVRON: f32 = 18.0;
const SPACING: f32 = 2.0;

/// La barre n'a lieu d'être que si elle a quelque chose à montrer.
pub fn is_empty(view: &View<'_>) -> bool {
    view.bookmarks.root(Root::Toolbar).children.is_empty()
        && view.bookmarks.root(Root::Other).children.is_empty()
}

pub fn show(ui: &mut Ui, view: &View<'_>, actions: &mut Vec<Action>) {
    let toolbar = view.bookmarks.root(Root::Toolbar);
    let other = view.bookmarks.root(Root::Other);
    ui.horizontal(|ui| {
        ui.set_min_height(HEIGHT);
        ui.spacing_mut().item_spacing.x = SPACING;

        let other_width = if other.children.is_empty() {
            0.0
        } else {
            width(ui, &other.name) + SPACING
        };
        let available = ui.available_width() - other_width;
        let widths: Vec<f32> = toolbar
            .children
            .iter()
            .map(|item| width(ui, name(item)) + SPACING)
            .collect();
        let shown = fitting(&widths, available);

        for (item, &width) in toolbar.children.iter().zip(&widths).take(shown) {
            let width = width - SPACING;
            match item {
                Item::Bookmark(bookmark) => {
                    let response = allocate(ui, width);
                    paint(
                        ui,
                        view,
                        &response,
                        icon_for(&bookmark.path),
                        &bookmark.name,
                    );
                    if response.hint(bookmark.path.display().to_string()).clicked() {
                        actions.push(Action::Navigate(bookmark.path.clone()));
                    }
                }
                Item::Folder(folder) => folder_button(ui, view, folder, width, actions),
            }
        }
        if shown < toolbar.children.len() {
            chevron(ui, view, toolbar, shown, actions);
        }
        if !other.children.is_empty() {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                folder_button(ui, view, other, other_width - SPACING, actions);
            });
        }
    });
}

fn name(item: &Item) -> &str {
    match item {
        Item::Bookmark(b) => &b.name,
        Item::Folder(f) => &f.name,
    }
}

/// Largeur du bouton d'un élément nommé `label`.
fn width(ui: &Ui, label: &str) -> f32 {
    let text = widgets::text_width(ui, label);
    PADDING + ICON + GAP + text.min(MAX_TEXT) + PADDING
}

/// Nombre d'éléments affichés dans `available` : tous s'ils tiennent, sinon
/// ceux qui tiennent à côté du chevron.
fn fitting(widths: &[f32], available: f32) -> usize {
    if widths.iter().sum::<f32>() <= available {
        return widths.len();
    }
    let mut used = CHEVRON;
    widths
        .iter()
        .take_while(|&&w| {
            used += w;
            used <= available
        })
        .count()
}

fn allocate(ui: &mut Ui, width: f32) -> Response {
    ui.allocate_exact_size(vec2(width, HEIGHT), Sense::CLICK).1
}

/// Enfoncé : menu ouvert ou bouton de la souris appuyé dessus.
fn pressed(ui: &Ui, response: &Response) -> bool {
    widgets::menu_open(ui, response) || response.is_pointer_button_down_on()
}

/// Fond, icône et nom d'un bouton de la barre.
fn paint(ui: &Ui, view: &View<'_>, response: &Response, icon: Icon, label: &str) {
    let rect = response.rect;
    let offset = chrome::flat_button(ui, rect, response.hovered(), pressed(ui, response));
    let skin = Skin::of(ui.ctx());
    let icon_rect = Rect::from_min_size(
        pos2(rect.left() + PADDING, rect.center().y - ICON / 2.0),
        vec2(ICON, ICON),
    )
    .translate(offset);
    view.icons
        .paint(ui.painter(), icon_rect, icon, Skin::PLAIN_TINT);
    let text_left = icon_rect.right() + GAP;
    widgets::elided_text(
        ui,
        pos2(text_left, rect.center().y + offset.y),
        rect.right() - PADDING - text_left + offset.x,
        label,
        skin.text,
    );
}

/// Dossier de favoris : un menu de son contenu.
fn folder_button(
    ui: &mut Ui,
    view: &View<'_>,
    folder: &Folder,
    width: f32,
    actions: &mut Vec<Action>,
) {
    let response = allocate(ui, width);
    paint(ui, view, &response, Icon::BookmarkFolder, &folder.name);
    widgets::popup_menu(&response, |ui| menu::contents(ui, view, folder, 0, actions));
}

/// « » » : les éléments qui ne tiennent pas dans la barre.
fn chevron(
    ui: &mut Ui,
    view: &View<'_>,
    toolbar: &Folder,
    shown: usize,
    actions: &mut Vec<Action>,
) {
    let response = allocate(ui, CHEVRON);
    chrome::flat_button(
        ui,
        response.rect,
        response.hovered(),
        pressed(ui, &response),
    );
    let skin = Skin::of(ui.ctx());
    widgets::centered_text(ui, response.rect, "»", skin.text);
    let response = response.hint("Autres éléments de la barre des favoris");
    widgets::popup_menu(&response, |ui| {
        menu::contents(ui, view, toolbar, shown, actions)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_room_for_the_chevron() {
        assert_eq!(fitting(&[50.0, 50.0], 100.0), 2);
        assert_eq!(fitting(&[50.0, 50.0, 50.0], 100.0), 1);
        assert_eq!(fitting(&[50.0, 50.0, 50.0], 10.0), 0);
        assert_eq!(fitting(&[], 0.0), 0);
    }
}
