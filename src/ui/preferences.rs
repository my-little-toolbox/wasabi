//! Fenêtre « Préférences » : les réglages de `preferences.conf`, regroupés
//! ici pour alléger les menus, une page par onglet (Thème, Affichage, Éditeur, Git,
//! Intégrations). Fenêtre du système à part (comme celles des
//! tâches), qui ne bloque pas la fenêtre principale. Chaque changement
//! s'applique et s'enregistre aussitôt ; la fenêtre n'a qu'un bouton
//! « Fermer ».
//!
//! L'affichage propre à chaque dossier (vue, taille d'icônes, tri) reste dans
//! le menu « Affichage » et la barre d'outils : il ne fait pas partie des
//! préférences.

use eframe::egui::{
    Align, CentralPanel, Context, Frame, Key, Layout, Margin, Panel, TextEdit, Ui, ViewportBuilder,
    ViewportCommand, ViewportId, vec2,
};

use super::shortcut::Shortcut;
use super::{UiState, View, widgets};
use crate::model::action::Action;
use crate::model::editor::Editor;
use crate::model::integration::Integration;
use crate::model::settings::ThemeChoice;
use crate::theme::{Skin, chrome};
use crate::ui::widgets::Hint;

/// Affiche la fenêtre si elle est ouverte ; la ferme sur « Fermer », Échap
/// ou le bouton de fermeture du gestionnaire de fenêtres.
pub fn window(ctx: &Context, view: &View<'_>, state: &mut UiState, actions: &mut Vec<Action>) {
    if !state.show_preferences {
        return;
    }
    let builder = ViewportBuilder::default()
        .with_title("Préférences - Wasabi")
        .with_inner_size(vec2(400.0, 380.0))
        .with_resizable(false)
        .with_minimize_button(false)
        .with_maximize_button(false)
        .with_icon(view.icons.window_icon());
    let focus = std::mem::take(&mut state.focus_preferences);
    let id = ViewportId::from_hash_of("preferences");
    let close = ctx.show_viewport_immediate(id, builder, |ui, _class| {
        super::clipboard_keys::apply(ui.ctx());
        if focus {
            ui.ctx().send_viewport_cmd(ViewportCommand::Focus);
        }
        let skin = Skin::of(ui.ctx());
        let panel = skin.panel;
        // En relief, comme une feuille de propriétés de Windows 98 : page à
        // 7 points du bord, boutons en bas à droite, hors de la page.
        let margin = if skin.beveled { 7 } else { 12 };
        let close = Panel::bottom("preferences_buttons")
            .frame(Frame::new().fill(panel).inner_margin(Margin {
                left: margin,
                right: margin,
                top: 0,
                bottom: margin,
            }))
            .show_separator_line(false)
            .show(ui, |ui| {
                let button = |ui: &mut Ui| widgets::dialog_button(ui, "Fermer").clicked();
                if skin.beveled {
                    ui.with_layout(Layout::right_to_left(Align::Min), button)
                        .inner
                } else {
                    ui.vertical_centered(button).inner
                }
            })
            .inner;
        CentralPanel::default()
            .frame(Frame::new().fill(panel).inner_margin(Margin::same(margin)))
            .show(ui, |ui| contents(ui, view, state, actions));
        // F1 : la page des préférences dans l'aide.
        if ui.input(|i| i.key_pressed(Key::F1)) {
            actions.push(Action::ShowHelp(Some("11-preferences.md".to_owned())));
        }
        close || ui.input(|i| i.key_pressed(Key::Escape) || i.viewport().close_requested())
    });
    if close {
        state.show_preferences = false;
        commit_editor(state, actions);
    }
}

/// Libellés des onglets, dans l'ordre des pages de `page`.
const TABS: [&str; 5] = ["Thème", "Affichage", "Éditeur", "Git", "Intégrations"];

fn contents(ui: &mut Ui, view: &View<'_>, state: &mut UiState, actions: &mut Vec<Action>) {
    let mut chosen = state.preferences_tab;
    chrome::tabs(ui, "preferences_tabs", &TABS, &mut chosen, |ui, tab| {
        chrome::scroll_area(ui, "preferences_scroll", [false, true], |area, ui| {
            area.auto_shrink(false).show(ui, |ui| {
                chrome::dialog_controls(ui);
                match tab {
                    0 => theme(ui, view, actions),
                    1 => display(ui, view, actions),
                    2 => editor(ui, view, state, actions),
                    3 => git(ui, view, actions),
                    _ => integrations(ui, view, actions),
                }
            })
        });
    });
    // Le champ de l'éditeur perd le clavier en changeant d'onglet.
    if chosen != state.preferences_tab {
        commit_editor(state, actions);
        state.preferences_tab = chosen;
    }
}

/// Automatique, thèmes intégrés, thèmes tartan, puis rechargement.
fn theme(ui: &mut Ui, view: &View<'_>, actions: &mut Vec<Action>) {
    let current = &view.settings.theme;
    let mut choice = |ui: &mut Ui, theme: ThemeChoice, label: &str| {
        if ui.radio(*current == theme, label).clicked() {
            actions.push(Action::SetTheme(theme));
        }
    };
    choice(ui, ThemeChoice::Auto, "Automatique (comme le bureau)");
    for theme in view.themes.builtin() {
        choice(ui, ThemeChoice::Named(theme.id.clone()), &theme.label);
    }
    let mut shared = view.themes.shared().peekable();
    if shared.peek().is_some() {
        ui.separator();
    }
    for theme in shared {
        choice(ui, ThemeChoice::Named(theme.id.clone()), &theme.label);
    }
    ui.add_space(4.0);
    let reload = widgets::dialog_button(ui, "Recharger les thèmes");
    let folders: Vec<String> = tartan::catalog::data_dirs()
        .iter()
        .map(|dir| dir.display().to_string())
        .collect();
    let reload = reload.hint(format!(
        "Thèmes tartan, communs avec Cracotte : {}",
        folders.join(", ")
    ));
    if reload.clicked() {
        actions.push(Action::ReloadThemes);
    }
}

fn display(ui: &mut Ui, view: &View<'_>, actions: &mut Vec<Action>) {
    let settings = view.settings;
    let hidden = format!("Fichiers cachés ({})", Shortcut::ToggleHidden.label());
    check(
        ui,
        actions,
        settings.show_hidden,
        &hidden,
        Action::ToggleHidden,
    );
    check(
        ui,
        actions,
        settings.full_tree,
        "Arborescence complète",
        Action::ToggleFullTree,
    )
    .hint("Décoché : l'arborescence part du dossier personnel");
    let bar = format!(
        "Barre des favoris ({})",
        Shortcut::ToggleBookmarksBar.label()
    );
    let response = check(
        ui,
        actions,
        !settings.hide_bookmarks_bar,
        &bar,
        Action::ToggleBookmarksBar,
    );
    if super::bookmarks::bar::is_empty(view) {
        response.hint("Elle apparaîtra avec le premier favori qu'elle contient");
    }
}

/// Commande de l'éditeur de texte et façon de le lancer. La commande se
/// saisit dans `state.editor_draft` et s'enregistre quand le champ perd le
/// clavier (Entrée, Tab, clic ailleurs, fermeture de la fenêtre).
fn editor(ui: &mut Ui, view: &View<'_>, state: &mut UiState, actions: &mut Vec<Action>) {
    let editor = &view.settings.editor;
    ui.label("Commande de l'éditeur de texte :");
    let draft = state
        .editor_draft
        .get_or_insert_with(|| editor.command.clone());
    let response = ui.add(
        TextEdit::singleline(draft)
            .hint_text(Editor::DEFAULT_COMMAND)
            .desired_width(f32::INFINITY),
    );
    let response = response.hint(
        "Les fichiers choisis sont ajoutés à la fin : nano, vim -p, code --wait… \
         Vide : nano",
    );
    if response.lost_focus() {
        commit_editor(state, actions);
    }
    ui.add_space(4.0);
    check(
        ui,
        actions,
        editor.in_terminal,
        "Lancer dans le terminal (éditeur en ligne de commande)",
        Action::SetEditorInTerminal(!editor.in_terminal),
    )
    .hint("Coché : l'éditeur s'ouvre dans le terminal intégré, en plein écran");
    ui.add_space(8.0);
    ui.label(format!(
        "Bouton « Éditeur », {} et « {} » au clic droit sur un fichier.",
        Shortcut::OpenInEditor.label(),
        super::commands::EDITOR_ITEM,
    ));
}

/// Enregistre la commande saisie, s'il y en a une.
fn commit_editor(state: &mut UiState, actions: &mut Vec<Action>) {
    if let Some(draft) = state.editor_draft.take() {
        actions.push(Action::SetEditorCommand(draft));
    }
}

fn git(ui: &mut Ui, view: &View<'_>, actions: &mut Vec<Action>) {
    let offer = !view.settings.gitignore_declined;
    check(
        ui,
        actions,
        offer,
        "Proposer d'ajouter .wasabicfg au .gitignore global",
        Action::SetGitignoreDeclined(offer),
    )
    .hint("La question vient au premier .wasabicfg écrit dans la session");
}

/// Une case par intégration d'outil (`Integration::ALL`).
fn integrations(ui: &mut Ui, view: &View<'_>, actions: &mut Vec<Action>) {
    ui.label("Boutons ajoutés à la barre d'outils selon le dossier affiché :");
    ui.add_space(4.0);
    for integration in Integration::ALL {
        let enabled = view.settings.integrations.enabled(integration);
        let label = if integration.experimental() {
            format!("{} (expérimental)", integration.label())
        } else {
            integration.label().to_owned()
        };
        let hint = if integration.experimental() {
            format!(
                "{}. Expérimental : désactivé par défaut",
                integration.description()
            )
        } else {
            integration.description().to_owned()
        };
        check(
            ui,
            actions,
            enabled,
            &label,
            Action::SetIntegration(integration, !enabled),
        )
        .hint(hint);
    }
}

/// Case qui émet `action` quand on la coche ou la décoche.
fn check(
    ui: &mut Ui,
    actions: &mut Vec<Action>,
    checked: bool,
    label: &str,
    action: Action,
) -> eframe::egui::Response {
    let mut checked = checked;
    let response = ui.checkbox(&mut checked, label);
    if response.clicked() {
        actions.push(action);
    }
    response
}
