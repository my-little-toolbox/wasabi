//! Raccourcis clavier.

use std::cell::OnceCell;

use eframe::egui::{Context, Key, Modifiers, Popup};

use crate::model::action::Action;
use crate::model::directory::Directory;
use crate::model::settings::{Settings, ViewMode};
use crate::ui::shortcut::Shortcut;
use crate::ui::{UiState, commands};

/// Action d'une touche, construite seulement si la touche est pressée.
type Binding<'a> = Box<dyn Fn() -> Action + 'a>;

pub fn collect(
    ctx: &Context,
    ui_state: &UiState,
    settings: &Settings,
    directory: &Directory,
    actions: &mut Vec<Action>,
) {
    // Ne pas voler les touches à un champ de saisie ou à une boîte de dialogue.
    // Rien non plus pendant un glisser : le dossier ne doit pas changer.
    if ctx.egui_wants_keyboard_input() || ui_state.has_dialog() || ui_state.mouse_gesture() {
        return;
    }

    let columns = ui_state.grid_columns.max(1) as isize;
    let icons = settings.view.mode == ViewMode::Icons;
    let vertical_step = if icons { columns } else { 1 };

    // La cible n'est calculée que si une touche la demande : la sélection
    // peut compter des dizaines de milliers d'éléments, et ceci tourne à
    // chaque image.
    let targets = OnceCell::new();
    let targets = || targets.get_or_init(|| commands::targets(directory, ui_state));
    let delete = |permanent| -> Binding<'_> {
        Box::new(move || Action::AskDelete {
            paths: targets().items.clone(),
            permanent,
        })
    };
    let fixed = |action: Action| -> Binding<'_> { Box::new(move || action.clone()) };
    let command = |shortcut: Shortcut| -> Binding<'_> {
        match shortcut {
            Shortcut::Open => fixed(Action::OpenSelected),
            Shortcut::OpenInEditor => Box::new(|| commands::open_in_editor(directory)),
            Shortcut::Preview => fixed(Action::TogglePreview),
            Shortcut::Properties => Box::new(|| commands::properties_action(targets())),
            Shortcut::NewWindow => Box::new(|| Action::NewWindow(directory.path.clone())),
            Shortcut::NewFolder => Box::new(|| Action::AskNewFolder(targets().folder.clone())),
            Shortcut::Rename => Box::new(|| Action::AskRename(targets().items.clone())),
            Shortcut::CopyPaths => Box::new(|| Action::CopyPaths(targets().items.clone())),
            Shortcut::SelectAll => fixed(Action::SelectAll),
            Shortcut::Delete => delete(false),
            Shortcut::DeletePermanently => delete(true),
            Shortcut::Restore => Box::new(|| Action::Restore(targets().items.clone())),
            Shortcut::EmptyTrash => fixed(Action::AskEmptyTrash),
            Shortcut::Back => fixed(Action::Back),
            Shortcut::Forward => fixed(Action::Forward),
            Shortcut::Up => fixed(Action::Up),
            Shortcut::Home => fixed(Action::Home),
            Shortcut::Refresh => fixed(Action::Refresh),
            Shortcut::ToggleHidden => fixed(Action::ToggleHidden),
            Shortcut::ToggleTerminal => fixed(Action::ToggleTerminal),
            Shortcut::ToggleTerminalMaximized => fixed(Action::ToggleTerminalMaximized),
            Shortcut::NewTerminal => fixed(Action::NewTerminal),
            Shortcut::ToggleBookmarksBar => fixed(Action::ToggleBookmarksBar),
            Shortcut::Bookmark => fixed(Action::BookmarkCurrent),
            Shortcut::ZoomIn => fixed(Action::ZoomIcons(1)),
            Shortcut::ZoomOut => fixed(Action::ZoomIcons(-1)),
            Shortcut::Preferences => fixed(Action::ShowPreferences),
            Shortcut::Help => fixed(Action::ShowHelp(None)),
            Shortcut::Quit => fixed(Action::Quit),
            Shortcut::Cut => Box::new(|| Action::Cut(targets().items.clone())),
            Shortcut::Copy => Box::new(|| Action::Copy(targets().items.clone())),
            Shortcut::Paste => Box::new(|| Action::Paste(targets().folder.clone())),
        }
    };

    // Les commandes (avec modificateurs en premier), puis les déplacements.
    let mut bindings: Vec<(Modifiers, Key, Binding<'_>)> = Vec::new();
    for shortcut in Shortcut::ALL {
        for &(modifiers, key) in shortcut.keys() {
            bindings.push((modifiers, key, command(shortcut)));
        }
    }
    // Mode « aperçu » : Échap en sort, les flèches gauche et droite changent
    // de fichier. Les autres déplacements restent à l'aperçu (défilement).
    let previewing = ui_state.preview.is_some();
    // Un menu ouvert garde Échap pour se fermer.
    if !Popup::is_any_open(ctx) {
        let escape = if previewing {
            Action::ClosePreview
        } else {
            Action::ClearSelection
        };
        bindings.push((Modifiers::NONE, Key::Escape, fixed(escape)));
    }
    if previewing {
        bindings.extend([
            (
                Modifiers::NONE,
                Key::ArrowLeft,
                fixed(Action::PreviewStep(-1)),
            ),
            (
                Modifiers::NONE,
                Key::ArrowRight,
                fixed(Action::PreviewStep(1)),
            ),
        ]);
    }

    // Maj d'abord : sans cela la touche seule l'emporterait.
    let moves: &[(Modifiers, bool)] = if previewing {
        &[]
    } else {
        &[(Modifiers::SHIFT, true), (Modifiers::NONE, false)]
    };
    for &(modifiers, extend) in moves {
        let step = |delta| fixed(Action::MoveSelection { delta, extend });
        bindings.extend([
            (modifiers, Key::Home, fixed(Action::SelectFirst { extend })),
            (modifiers, Key::End, fixed(Action::SelectLast { extend })),
            (modifiers, Key::ArrowUp, step(-vertical_step)),
            (modifiers, Key::ArrowDown, step(vertical_step)),
        ]);
        if icons {
            bindings.extend([
                (modifiers, Key::ArrowLeft, step(-1)),
                (modifiers, Key::ArrowRight, step(1)),
            ]);
        }
    }

    ctx.input_mut(|input| {
        for (modifiers, key, action) in bindings {
            if input.consume_key(modifiers, key) {
                actions.push(action());
            }
        }
    });
}
