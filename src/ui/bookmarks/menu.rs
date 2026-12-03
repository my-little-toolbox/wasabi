//! Contenu d'un dossier de favoris dans un menu : sous-menus pour les
//! dossiers, un clic sur un favori ouvre son dossier.

use eframe::egui::{Button, Ui, containers::menu::SubMenuButton};

use super::{View, icon_for, menu_button};
use crate::model::action::Action;
use crate::model::bookmarks::{Folder, Item, Root};
use crate::theme::icons::Icon;
use crate::ui::commands;
use crate::ui::shortcut::Shortcut;
use crate::ui::widgets::Hint;

/// Éléments de `folder`, à partir du `skip`-ième (ceux qui débordent de la
/// barre des favoris).
pub fn contents(
    ui: &mut Ui,
    view: &View<'_>,
    folder: &Folder,
    skip: usize,
    actions: &mut Vec<Action>,
) {
    if folder.children.len() <= skip {
        ui.add_enabled(false, Button::new("(Vide)"));
        return;
    }
    for item in &folder.children[skip..] {
        match item {
            Item::Folder(sub) => submenu(ui, view, sub, actions),
            Item::Bookmark(bookmark) => {
                let button = menu_button(ui, view, icon_for(&bookmark.path), &bookmark.name);
                let response = ui.add(button);
                crate::theme::chrome::menu_item(ui, &response);
                if response.hint(bookmark.path.display().to_string()).clicked() {
                    actions.push(Action::Navigate(bookmark.path.clone()));
                    ui.close();
                }
            }
        }
    }
}

/// Sous-menu d'un dossier de favoris.
pub fn submenu(ui: &mut Ui, view: &View<'_>, folder: &Folder, actions: &mut Vec<Action>) {
    let button = menu_button(ui, view, Icon::BookmarkFolder, &folder.name)
        .right_text(SubMenuButton::arrow_atom(None));
    crate::ui::widgets::submenu(ui, button, |ui| contents(ui, view, folder, 0, actions));
}

/// Menu « Favoris » de la barre des menus, comme celui de Firefox.
pub fn main_menu(ui: &mut Ui, view: &View<'_>, actions: &mut Vec<Action>) {
    let bookmarked = view.bookmarks.is_bookmarked(&view.directory.path);
    let label = if bookmarked {
        "Modifier ce favori…"
    } else {
        "Ajouter aux favoris…"
    };
    let shortcut = Some(Shortcut::Bookmark);
    commands::item(ui, actions, true, label, shortcut, Action::BookmarkCurrent);
    bar_toggle(ui, view, "Afficher la barre des favoris", actions);
    ui.separator();
    submenu(ui, view, view.bookmarks.root(Root::Toolbar), actions);
    ui.separator();
    let menu = view.bookmarks.root(Root::Menu);
    if !menu.children.is_empty() {
        contents(ui, view, menu, 0, actions);
        ui.separator();
    }
    submenu(ui, view, view.bookmarks.root(Root::Other), actions);
}

/// Case « Barre des favoris », dans le menu « Favoris » (et la même dans les
/// préférences).
/// Le choix est retenu dans les préférences (`hide_bookmarks_bar`) ; une barre
/// sans favori reste de toute façon cachée.
pub fn bar_toggle(ui: &mut Ui, view: &View<'_>, label: &str, actions: &mut Vec<Action>) {
    let response = commands::check(
        ui,
        actions,
        !view.settings.hide_bookmarks_bar,
        label,
        Some(Shortcut::ToggleBookmarksBar),
        Action::ToggleBookmarksBar,
    );
    if super::bar::is_empty(view) {
        response.hint("Elle apparaîtra avec le premier favori qu'elle contient");
    }
}
