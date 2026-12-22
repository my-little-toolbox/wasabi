use eframe::egui::{MenuBar, Ui};

use super::commands::{self, item};
use super::shortcut::Shortcut;
use super::widgets::{menu_button, menu_config};
use super::{UiState, View};
use crate::model::action::Action;
use crate::model::settings::SortColumn;

pub fn show(ui: &mut Ui, view: &View<'_>, state: &UiState, actions: &mut Vec<Action>) {
    // Calculée seulement quand un menu est ouvert : elle copie la sélection.
    let targets = || commands::targets(view.directory, state);
    let has_selection = view.directory.selection_len() > 0;
    let has_parent = view.directory.path.parent().is_some();

    MenuBar::new().config(menu_config(ui.ctx())).ui(ui, |ui| {
        // Texte de la barre (`menu-bar { color }`), blanc sur le bleu de CDE.
        // Barre décrite par le thème (CDE) : texte de `menu-bar`, menu
        // ouvert ou survolé de la couleur de `menu-bar-item:open`.
        let parts = crate::theme::Skin::of(ui.ctx()).parts;
        if let Some(color) = parts.menu_bar.color {
            let fill = parts
                .menu_bar_item_open
                .background
                .or(parts.menu_bar.background);
            let v = ui.visuals_mut();
            v.override_text_color = Some(color);
            if let Some(fill) = fill {
                let w = &mut v.widgets;
                for widget in [&mut w.hovered, &mut w.active, &mut w.open] {
                    widget.bg_fill = fill;
                    widget.weak_bg_fill = fill;
                    widget.bg_stroke = eframe::egui::Stroke::NONE;
                }
            }
        }
        menu_button(ui, "Fichier", |ui| {
            commands::new_window(ui, actions, &view.directory.path);
            ui.separator();
            item(
                ui,
                actions,
                has_selection,
                "Ouvrir",
                Some(Shortcut::Open),
                Action::OpenSelected,
            );
            let previewing = state.preview.is_some();
            let can_preview = view
                .directory
                .single_selected()
                .is_some_and(|e| crate::preview::kind(e).is_some());
            let label = if previewing {
                "Quitter l'aperçu"
            } else {
                "Aperçu"
            };
            item(
                ui,
                actions,
                previewing || can_preview,
                label,
                Some(Shortcut::Preview),
                Action::TogglePreview,
            );
            if !crate::fs::trash_bin::contains(&view.directory.path) {
                item(
                    ui,
                    actions,
                    true,
                    commands::EDITOR_ITEM,
                    Some(Shortcut::OpenInEditor),
                    commands::open_in_editor(view.directory),
                );
            }
            ui.separator();
            let targets = targets();
            commands::new_folder(ui, actions, &targets.folder);
            commands::delete(ui, actions, &targets.items);
            commands::rename(ui, actions, &targets.items);
            if crate::fs::trash_bin::contains(&targets.folder) {
                commands::restore(ui, actions, &targets.items);
            }
            commands::empty_trash(ui, actions);
            ui.separator();
            commands::properties(ui, actions, &targets.items, &targets.folder);
            ui.separator();
            item(
                ui,
                actions,
                true,
                "Fermer",
                Some(Shortcut::Quit),
                Action::Quit,
            );
        });
        menu_button(ui, "Édition", |ui| {
            let targets = targets();
            commands::clipboard(ui, view, actions, &targets.items, &targets.folder);
            ui.separator();
            commands::copy_paths(ui, actions, targets.items);
            item(
                ui,
                actions,
                true,
                "Tout sélectionner",
                Some(Shortcut::SelectAll),
                Action::SelectAll,
            );
        });
        menu_button(ui, "Affichage", |ui| {
            commands::view_choices(ui, view, actions);
            ui.separator();
            menu_button(ui, "Trier par", |ui| {
                for (label, column) in [
                    ("Nom", SortColumn::Name),
                    ("Taille", SortColumn::Size),
                    ("Type", SortColumn::Type),
                    ("Date", SortColumn::Modified),
                ] {
                    let checked = view.settings.view.sort.column == column;
                    commands::radio(ui, actions, checked, label, Action::SortBy(column));
                }
            });
            commands::check(
                ui,
                actions,
                view.settings.show_hidden,
                "Fichiers cachés",
                Some(Shortcut::ToggleHidden),
                Action::ToggleHidden,
            );
            commands::check(
                ui,
                actions,
                view.terminal.is_some(),
                "Terminal",
                Some(Shortcut::ToggleTerminal),
                Action::ToggleTerminal,
            );
            commands::check(
                ui,
                actions,
                view.terminal_maximized,
                "Terminal en plein écran",
                Some(Shortcut::ToggleTerminalMaximized),
                Action::ToggleTerminalMaximized,
            );
            item(
                ui,
                actions,
                true,
                "Nouveau terminal",
                Some(Shortcut::NewTerminal),
                Action::NewTerminal,
            );
            ui.separator();
            item(
                ui,
                actions,
                true,
                "Actualiser",
                Some(Shortcut::Refresh),
                Action::Refresh,
            );
            ui.separator();
            item(
                ui,
                actions,
                true,
                "Préférences…",
                Some(Shortcut::Preferences),
                Action::ShowPreferences,
            );
        });
        menu_button(ui, "Aller à", |ui| {
            let back = view.history.peek_back().is_some();
            let forward = view.history.peek_forward().is_some();
            item(
                ui,
                actions,
                back,
                "Précédent",
                Some(Shortcut::Back),
                Action::Back,
            );
            let forward_key = Some(Shortcut::Forward);
            item(
                ui,
                actions,
                forward,
                "Suivant",
                forward_key,
                Action::Forward,
            );
            item(
                ui,
                actions,
                has_parent,
                "Dossier parent",
                Some(Shortcut::Up),
                Action::Up,
            );
            ui.separator();
            item(
                ui,
                actions,
                true,
                "Dossier personnel",
                Some(Shortcut::Home),
                Action::Home,
            );
            if let Some(files) = crate::fs::trash_bin::files_dir() {
                item(
                    ui,
                    actions,
                    true,
                    "Corbeille",
                    None,
                    Action::Navigate(files),
                );
            }
        });
        menu_button(ui, "Favoris", |ui| {
            super::bookmarks::menu::main_menu(ui, view, actions)
        });
        menu_button(ui, "?", |ui| {
            item(
                ui,
                actions,
                true,
                "Rubriques d'aide",
                Some(Shortcut::Help),
                Action::ShowHelp(None),
            );
            ui.separator();
            item(ui, actions, true, "À propos", None, Action::ShowAbout);
        });
    });
}
