//! Boîte « À propos » : version, liens, recherche d'une version plus récente
//! et son installation (`crate::update`). L'option « Vérifier au démarrage »
//! est ici, à côté de ce qu'elle concerne, et non dans « Préférences ».

use eframe::egui::{Context, RichText, Ui};

use super::widgets::{self, Hint};
use super::{View, modal};
use crate::model::action::Action;
use crate::theme::{Skin, chrome, icons::Icon, metrics};
use crate::update::{Answer, Install, REPOSITORY, Updates, version};

/// Retourne `true` quand la boîte doit se fermer. Une installation continue
/// alors en arrière-plan ; la boîte revient à sa fin.
pub fn show(ctx: &Context, view: &View, actions: &mut Vec<Action>) -> bool {
    let shown = modal::show(ctx, modal::ABOUT, "À propos", 360.0, |ui| {
        contents(ui, view, actions);
        ui.add_space(8.0);
        let ok = ui
            .vertical_centered(|ui| widgets::dialog_button(ui, "OK").clicked())
            .inner;
        // Entrée vise le bouton qui a le clavier, s'il y en a un.
        let focused = ui.memory(|memory| memory.focused().is_some());
        ok || (!focused && ui.input(|i| i.key_pressed(eframe::egui::Key::Enter)))
    });
    shown.inner || shown.close
}

fn contents(ui: &mut Ui, view: &View, actions: &mut Vec<Action>) {
    let updates = view.updates;
    ui.horizontal(|ui| {
        if let Some(icon) = view.icons.image(ui.ctx(), Icon::App, metrics::ABOUT_ICON) {
            ui.add(icon);
            ui.add_space(8.0);
        }
        ui.vertical(|ui| {
            ui.label(RichText::new("Wasabi").strong());
            ui.label(format!("Version {}", version::text()));
            ui.add_space(4.0);
            ui.label("Écrit en Rust avec egui.");
            link(ui, "Code source et versions", REPOSITORY, actions);
        });
    });
    ui.add_space(6.0);
    chrome::separator(ui);
    ui.add_space(6.0);

    let button = widgets::dialog_button_enabled(ui, !updates.busy(), "Rechercher une mise à jour");
    if button
        .hint("Demande à GitHub la dernière version publiée")
        .clicked()
    {
        actions.push(Action::CheckUpdates);
    }
    let mut at_start = view.settings.check_updates;
    if chrome::check_box(ui, &mut at_start, "Rechercher au démarrage de Wasabi")
        .hint("Cette boîte s'ouvre seulement s'il y a une version plus récente")
        .changed()
    {
        actions.push(Action::SetCheckUpdates(at_start));
    }
    ui.add_space(4.0);

    if updates.checking() {
        ui.label("Recherche…");
    }
    let colors = Skin::of(ui.ctx()).status_colors(Skin::of(ui.ctx()).panel);
    match updates.answer() {
        None => {}
        Some(Answer::UpToDate) => {
            ui.colored_label(colors.good, "Wasabi est à jour.");
        }
        Some(Answer::NoRelease) => {
            ui.label("Aucune version n'est encore publiée.");
        }
        Some(Answer::Failed(error)) => {
            ui.colored_label(colors.bad, error);
        }
        Some(Answer::Newer {
            version,
            page,
            package,
        }) => {
            if !matches!(updates.installation(), Some(Install::Done)) {
                ui.label(RichText::new(format!("La version {version} est disponible.")).strong());
            }
            link(ui, "Voir ses nouveautés", page, actions);
            ui.add_space(4.0);
            let size = package.as_ref().map(|package| package.size);
            installation(ui, updates, version, size, actions);
        }
    }
}

/// Bouton, progression ou résultat de l'installation de `version`, dont le
/// paquet fait `size` octets s'il existe.
fn installation(
    ui: &mut Ui,
    updates: &Updates,
    version: &str,
    size: Option<u64>,
    actions: &mut Vec<Action>,
) {
    let colors = Skin::of(ui.ctx()).status_colors(Skin::of(ui.ctx()).panel);
    match updates.installation() {
        Some(Install::Running(part)) => {
            ui.label(format!("Téléchargement : {:.0} %", part * 100.0));
            chrome::progress_bar(ui, *part);
            ui.add_space(4.0);
            if widgets::dialog_button(ui, "Annuler").clicked() {
                actions.push(Action::CancelUpdate);
            }
            return;
        }
        Some(Install::Done) => {
            ui.colored_label(colors.good, format!("La version {version} est installée."));
            ui.add_space(4.0);
            if widgets::dialog_button(ui, "Relancer Wasabi")
                .hint("Sinon, elle servira au prochain démarrage")
                .clicked()
            {
                actions.push(Action::RestartUpdated);
            }
            return;
        }
        Some(Install::Failed(error)) => {
            ui.colored_label(colors.bad, error);
        }
        None => {}
    }
    match (updates.replaceable(), size) {
        (true, Some(size)) => {
            let hint = format!(
                "Télécharge cette version ({} Mo) et remplace l'AppImage",
                size.div_ceil(1_000_000)
            );
            if widgets::dialog_button(ui, "Mettre à jour")
                .hint(hint)
                .clicked()
            {
                actions.push(Action::InstallUpdate);
            }
        }
        (true, None) => {
            ui.label("Elle n'a pas de paquet pour cet ordinateur.");
        }
        (false, _) => {
            ui.label(
                "Ce Wasabi ne vient pas d'une AppImage : le mettre à jour comme il a été \
                 installé.",
            );
        }
    }
}

fn link(ui: &mut Ui, label: &str, url: &str, actions: &mut Vec<Action>) {
    // Le bleu des liens d'egui se lit mal sur le gris des fenêtres.
    let text = RichText::new(label)
        .color(Skin::of(ui.ctx()).text)
        .underline();
    if ui.link(text).hint(url).clicked() {
        actions.push(Action::OpenUrl(url.to_owned()));
    }
}
