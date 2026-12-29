//! Fenêtre « Préférences » : les réglages de `preferences.conf`, regroupés
//! ici pour alléger les menus, une page par onglet (Couleurs, Affichage, Éditeur, Git,
//! Intégrations, Système). Fenêtre du système à part (comme celles des
//! tâches), qui ne bloque pas la fenêtre principale. Chaque changement
//! s'applique et s'enregistre aussitôt ; la fenêtre n'a qu'un bouton
//! « Fermer ».
//!
//! L'affichage propre à chaque dossier (vue, taille d'icônes, tri) reste dans
//! le menu « Affichage » et la barre d'outils : il ne fait pas partie des
//! préférences.

use eframe::egui::{
    Align, CentralPanel, Context, Frame, Key, Layout, Margin, Panel, Response, Sense, Ui, Vec2,
    ViewportBuilder, ViewportCommand, ViewportId, vec2,
};

use super::shortcut::Shortcut;
use super::{UiState, View, widgets};
use crate::model::action::Action;
use crate::model::editor::Editor;
use crate::model::integration::Integration;
use crate::model::palette::{self, Palette, XFCE_PLUS};
use crate::model::settings::IconSource;
use crate::theme::{Skin, chrome, chrome::ToggleMark, metrics};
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
        // Comme une feuille de propriétés de Windows 98 : boutons en bas à
        // droite, hors de la page.
        let margin = metrics::SHEET_MARGIN;
        let close = Panel::bottom("preferences_buttons")
            .frame(Frame::new().fill(panel).inner_margin(Margin {
                left: margin,
                right: margin,
                top: 0,
                bottom: margin,
            }))
            .show_separator_line(false)
            .show(ui, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    widgets::dialog_button(ui, "Fermer").clicked()
                })
                .inner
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
        commit_drafts(state, actions);
    }
}

/// Libellés des onglets, dans l'ordre des pages de `page`.
const TABS: [&str; 6] = [
    "Couleurs",
    "Affichage",
    "Éditeur",
    "Git",
    "Intégrations",
    "Système",
];

fn contents(ui: &mut Ui, view: &View<'_>, state: &mut UiState, actions: &mut Vec<Action>) {
    let mut chosen = state.preferences_tab;
    chrome::tabs(ui, "preferences_tabs", &TABS, &mut chosen, |ui, tab| {
        chrome::scroll_area(ui, "preferences_scroll", [false, true], |area, ui| {
            area.auto_shrink(false).show(ui, |ui| match tab {
                0 => colors(ui, view, actions),
                1 => display(ui, view, state, actions),
                2 => editor(ui, view, state, actions),
                3 => git(ui, view, actions),
                4 => integrations(ui, view, actions),
                _ => super::launcher::page(ui, view, actions),
            })
        });
    });
    // Un champ en cours de saisie perd le clavier en changeant d'onglet.
    if chosen != state.preferences_tab {
        commit_drafts(state, actions);
        state.preferences_tab = chosen;
    }
}

/// Jeux de couleurs : celui du bureau (seulement si xfce-plus en a appliqué
/// un), les clairs puis les sombres, avec un échantillon chacun. Un
/// clic l'applique aussitôt.
fn colors(ui: &mut Ui, view: &View<'_>, actions: &mut Vec<Action>) {
    if let Some(sample) = view.desktop_palette {
        ui.label("Du bureau :");
        palette_choice(ui, view, actions, &XFCE_PLUS, sample)
            .hint("Suit le thème appliqué par xfce-plus");
        ui.add_space(6.0);
    }
    for (title, dark) in [("Clairs :", false), ("Sombres :", true)] {
        ui.label(title);
        let palettes: Vec<_> = palette::ALL
            .iter()
            .filter(|p| p.is_dark() == dark)
            .collect();
        // Se lit de haut en bas, puis colonne de droite.
        let half = palettes.len().div_ceil(2);
        ui.columns(2, |columns| {
            for (ui, palettes) in columns.iter_mut().zip(palettes.chunks(half)) {
                for &palette in palettes {
                    palette_choice(ui, view, actions, palette, palette);
                }
            }
        });
        ui.add_space(6.0);
    }
}

/// Bouton radio qui choisit `palette`, après un échantillon des couleurs de
/// `sample`.
fn palette_choice(
    ui: &mut Ui,
    view: &View<'_>,
    actions: &mut Vec<Action>,
    palette: &'static Palette,
    sample: &Palette,
) -> Response {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(SAMPLE, Sense::empty());
        chrome::palette_sample(ui.painter(), rect, sample);
        let current = view.settings.palette == palette;
        let response = chrome::dialog_toggle(ui, ToggleMark::Radio(current), palette.label);
        if response.clicked() {
            actions.push(Action::SetPalette(palette));
        }
        response
    })
    .inner
}

/// Taille de l'échantillon d'un jeu de couleurs.
const SAMPLE: Vec2 = Vec2::new(26.0, 16.0);

/// Ce qui s'affiche dans la fenêtre principale. La liste des éléments cachés
/// à toujours afficher se saisit comme la commande de l'éditeur.
fn display(ui: &mut Ui, view: &View<'_>, state: &mut UiState, actions: &mut Vec<Action>) {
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
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label("Icônes :");
        for (source, label, hint) in [
            (
                IconSource::Desktop,
                "du bureau",
                "Thème d'icônes du bureau, complété par les icônes de Wasabi",
            ),
            (IconSource::Wasabi, "de Wasabi", "Toujours les mêmes"),
        ] {
            let mark = ToggleMark::Radio(settings.icons == source);
            if chrome::dialog_toggle(ui, mark, label).hint(hint).clicked() {
                actions.push(Action::SetIconSource(source));
            }
        }
    });
    ui.add_space(8.0);
    ui.label("Toujours afficher ces fichiers et dossiers cachés :");
    let draft = state
        .always_shown_draft
        .get_or_insert_with(|| settings.always_shown.to_string());
    let response = widgets::line_edit(ui, draft, |edit| {
        edit.hint_text(".c64, .zshrc").desired_width(f32::INFINITY)
    })
    .response
    .response;
    let response = response.hint("Noms exacts, séparés par des virgules, dans tous les dossiers");
    if response.lost_focus() {
        commit_drafts(state, actions);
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
    let response = widgets::line_edit(ui, draft, |edit| {
        edit.hint_text(Editor::DEFAULT_COMMAND)
            .desired_width(f32::INFINITY)
    })
    .response
    .response;
    let response = response.hint(
        "Les fichiers choisis sont ajoutés à la fin : nano, vim -p, code --wait… \
         Vide : nano",
    );
    if response.lost_focus() {
        commit_drafts(state, actions);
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

/// Enregistre ce qui est saisi dans les champs, s'il y a lieu.
fn commit_drafts(state: &mut UiState, actions: &mut Vec<Action>) {
    if let Some(draft) = state.editor_draft.take() {
        actions.push(Action::SetEditorCommand(draft));
    }
    if let Some(draft) = state.always_shown_draft.take() {
        actions.push(Action::SetAlwaysShown(draft));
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
) -> Response {
    let mut checked = checked;
    let response = chrome::check_box(ui, &mut checked, label);
    if response.clicked() {
        actions.push(action);
    }
    response
}
