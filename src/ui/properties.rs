//! Fenêtre « Propriétés » d'un élément, comme dans les autres explorateurs :
//! onglet « Général » (type, emplacement, taille, dates) et onglet « Droits »
//! (propriétaire, groupe, lecture, écriture, exécution). Fenêtre du système
//! à part, comme « Préférences », qui ne bloque pas la fenêtre principale ;
//! boutons OK, Annuler et Appliquer, comme une feuille de propriétés de
//! Windows 98.
//!
//! Les valeurs choisies restent ici (`Draft`) jusqu'à OK ou Appliquer, qui
//! émettent `Action::SetProperties` ; les propriétés viennent de
//! `View::properties`, lues et écrites par un fil d'arrière-plan.

use std::path::PathBuf;

use eframe::egui::{
    Align, CentralPanel, ComboBox, Context, Frame, Grid, Key, Layout, Margin, Panel, Sense, Ui,
    ViewportBuilder, ViewportCommand, ViewportId, vec2,
};

use super::{UiState, View, widgets};
use crate::fs::entry::display_name;
use crate::model::action::Action;
use crate::model::properties::{Access, Account, Change, Mode, Properties, Sheet, Who};
use crate::theme::{Skin, chrome, metrics};
use crate::util::format;

/// État de la fenêtre ouverte.
pub struct PropertiesWindow {
    /// Élément montré.
    pub path: PathBuf,
    tab: usize,
    /// La fenêtre doit passer au premier plan.
    focus: bool,
    draft: Option<Draft>,
}

impl PropertiesWindow {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            tab: 0,
            focus: true,
            draft: None,
        }
    }
}

/// Valeurs choisies, pas encore appliquées, et la lecture dont elles
/// partent : une relecture (après Appliquer) les remet à jour.
struct Draft {
    revision: u64,
    mode: Mode,
    owner: u32,
    group: u32,
}

impl Draft {
    fn of(sheet: &Sheet, properties: &Properties) -> Self {
        Self {
            revision: sheet.revision,
            mode: properties.mode,
            owner: properties.owner.id,
            group: properties.group.id,
        }
    }

    fn change(&self, properties: &Properties) -> Option<Change> {
        Change::between(properties, self.mode, self.owner, self.group)
    }
}

/// Ce que les boutons demandent.
#[derive(Default)]
struct Buttons {
    ok: bool,
    cancel: bool,
    apply: bool,
}

/// Largeur de la colonne des libellés : les grilles d'une page s'alignent.
const LABEL_WIDTH: f32 = 96.0;

/// Libellés des onglets, dans l'ordre des pages.
const TABS: [&str; 2] = ["Général", "Droits"];

/// Affiche la fenêtre si elle est ouverte ; la ferme sur OK, Annuler, Échap
/// ou le bouton de fermeture du gestionnaire de fenêtres.
pub fn window(ctx: &Context, view: &View<'_>, state: &mut UiState, actions: &mut Vec<Action>) {
    let Some(window) = &mut state.properties else {
        return;
    };
    // Les propriétés lues sont-elles celles de l'élément montré ?
    let sheet = view.properties.filter(|s| s.path == window.path);
    let loaded = sheet.and_then(|s| s.result.as_ref().ok().map(|p| (s, p)));
    if let Some((sheet, properties)) = loaded
        && window
            .draft
            .as_ref()
            .is_none_or(|d| d.revision != sheet.revision)
    {
        window.draft = Some(Draft::of(sheet, properties));
    }

    let title = format!("Propriétés de {}", display_name(&window.path));
    let builder = ViewportBuilder::default()
        .with_title(title)
        .with_inner_size(vec2(380.0, 430.0))
        .with_resizable(false)
        .with_minimize_button(false)
        .with_maximize_button(false)
        .with_icon(view.icons.window_icon());
    let focus = std::mem::take(&mut window.focus);
    let id = ViewportId::from_hash_of("properties");
    let (buttons, closed) = ctx.show_viewport_immediate(id, builder, |ui, _class| {
        if focus {
            ui.ctx().send_viewport_cmd(ViewportCommand::Focus);
        }
        let skin = Skin::of(ui.ctx());
        let margin = metrics::SHEET_MARGIN;
        let changed = match (loaded, &window.draft) {
            (Some((sheet, properties)), Some(draft)) => {
                !sheet.busy && draft.change(properties).is_some()
            }
            _ => false,
        };
        let buttons = Panel::bottom("properties_buttons")
            .frame(Frame::new().fill(skin.panel).inner_margin(Margin {
                left: margin,
                right: margin,
                top: 0,
                bottom: margin,
            }))
            .show_separator_line(false)
            .show(ui, |ui| {
                // Comme Windows 98 : en bas à droite, Appliquer en dernier.
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    let apply = widgets::dialog_button_enabled(ui, changed, "Appliquer").clicked();
                    let cancel = widgets::dialog_button(ui, "Annuler").clicked();
                    let ok = widgets::dialog_button(ui, "OK").clicked();
                    Buttons { ok, cancel, apply }
                })
                .inner
            })
            .inner;
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(skin.panel)
                    .inner_margin(Margin::same(margin)),
            )
            .show(ui, |ui| {
                chrome::tabs(
                    ui,
                    "properties_tabs",
                    &TABS,
                    &mut window.tab,
                    |ui, tab| match (sheet.map(|s| &s.result), &mut window.draft) {
                        (Some(Ok(properties)), Some(draft)) => match tab {
                            0 => general(ui, view, properties),
                            _ => rights(ui, properties, draft),
                        },
                        (Some(Err(message)), _) => {
                            ui.label(format!("Lecture impossible : {message}"));
                        }
                        _ => {
                            ui.label("Lecture…");
                        }
                    },
                );
            });
        if ui.input(|i| i.key_pressed(Key::F1)) {
            actions.push(Action::ShowHelp(Some(
                "05-gerer-fichiers.md#propriétés".to_owned(),
            )));
        }
        let closed = ui.input(|i| i.key_pressed(Key::Escape) || i.viewport().close_requested());
        (buttons, closed)
    });

    if buttons.ok || buttons.apply {
        let change = loaded.zip(window.draft.as_ref());
        if let Some(change) = change.and_then(|((_, p), draft)| draft.change(p)) {
            actions.push(Action::SetProperties {
                path: window.path.clone(),
                change,
            });
        }
    }
    if buttons.ok || buttons.cancel || closed {
        state.properties = None;
    }
}

/// Icône et nom, puis type, emplacement, taille et dates.
fn general(ui: &mut Ui, view: &View<'_>, properties: &Properties) {
    let entry = &properties.entry;
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
        let tint = Skin::of(ui.ctx()).item_tint(false, entry.hidden);
        widgets::entry_picture(ui, view, entry, rect, tint);
        ui.add_space(8.0);
        widgets::truncated_label(ui, &entry.name);
    });
    ui.add_space(4.0);
    chrome::separator(ui);
    ui.add_space(4.0);
    fields(ui, "properties_general", |ui| {
        let kind = if properties.is_link {
            format!("Lien vers : {}", entry.type_label())
        } else {
            entry.type_label()
        };
        field(ui, "Type :", kind);
        if let Some(parent) = entry.path.parent() {
            field(ui, "Emplacement :", parent.display().to_string());
        }
        if let Some(target) = &entry.link_target {
            field(ui, "Cible :", target.display().to_string());
        }
        if properties.is_folder {
            let contents = match properties.children {
                Some(0) => "vide".to_owned(),
                Some(1) => "1 élément".to_owned(),
                Some(n) => format!("{} éléments", format::grouped(n as u64)),
                None => "illisible".to_owned(),
            };
            field(ui, "Contenu :", contents);
        } else {
            let bytes = properties.size;
            let size = if bytes < 1024 {
                format::size(bytes)
            } else {
                format!(
                    "{} ({} octets)",
                    format::size(bytes),
                    format::grouped(bytes)
                )
            };
            field(ui, "Taille :", size);
        }
    });
    ui.add_space(4.0);
    chrome::separator(ui);
    ui.add_space(4.0);
    fields(ui, "properties_dates", |ui| {
        for (label, time) in [
            ("Créé le :", properties.created),
            ("Modifié le :", properties.modified),
            ("Ouvert le :", properties.accessed),
        ] {
            if time.is_some() {
                field(ui, label, format::date(time));
            }
        }
    });
}

/// Propriétaire, groupe, puis une case par droit et par catégorie.
fn rights(ui: &mut Ui, properties: &Properties, draft: &mut Draft) {
    fields(ui, "properties_owner", |ui| {
        ui.label("Propriétaire :");
        account_choice(
            ui,
            "properties_owner_choice",
            properties.can_change_owner,
            &properties.owners,
            &mut draft.owner,
        );
        ui.end_row();
        ui.label("Groupe :");
        account_choice(
            ui,
            "properties_group_choice",
            properties.can_change_group,
            &properties.groups,
            &mut draft.group,
        );
        ui.end_row();
    });
    ui.add_space(6.0);
    chrome::separator(ui);
    ui.add_space(6.0);

    let folder = properties.is_folder;
    let enabled = properties.can_change_mode;
    Grid::new("properties_rights")
        .num_columns(4)
        .spacing(vec2(14.0, 6.0))
        .show(ui, |ui| {
            ui.label("");
            for access in Access::ALL {
                ui.label(access.label(folder));
            }
            ui.end_row();
            for who in Who::ALL {
                ui.label(who.label());
                for access in Access::ALL {
                    let mut allowed = draft.mode.allows(who, access);
                    let response = ui.add_enabled(enabled, |ui: &mut Ui| {
                        chrome::check_box(ui, &mut allowed, "")
                    });
                    if response.changed() {
                        draft.mode.set(who, access, allowed);
                    }
                }
                ui.end_row();
            }
        });
    ui.add_space(6.0);
    ui.label(format!(
        "Droits : {} ({})",
        draft.mode.symbolic(),
        draft.mode.octal()
    ));
    ui.add_space(6.0);
    if let Some(note) = note(properties) {
        ui.add(eframe::egui::Label::new(note).wrap());
    }
}

/// Pourquoi rien ne peut changer, ou ce que veut dire « Accès ».
fn note(properties: &Properties) -> Option<&'static str> {
    if properties.in_trash {
        Some("Dans la corbeille, les propriétés ne se modifient pas.")
    } else if properties.is_link {
        Some(
            "Un lien symbolique n'a pas de droits propres : ceux de sa cible \
             s'appliquent. Ouvrez les propriétés de la cible pour les changer.",
        )
    } else if !properties.can_change_mode {
        Some("Seul le propriétaire de l'élément (ou root) peut changer ses droits et son groupe.")
    } else if properties.is_folder {
        Some(
            "Accès : entrer dans le dossier et atteindre son contenu. Lecture : \
             lister son contenu. Écriture : y créer, renommer ou supprimer.",
        )
    } else {
        None
    }
}

/// Liste déroulante des comptes possibles, ou le nom seul si le compte ne
/// peut pas changer.
fn account_choice(ui: &mut Ui, salt: &str, enabled: bool, choices: &[Account], chosen: &mut u32) {
    let name = |id: u32| {
        choices
            .iter()
            .find(|a| a.id == id)
            .map_or_else(|| id.to_string(), |a| a.name.clone())
    };
    if !enabled || choices.len() < 2 {
        ui.label(name(*chosen));
        return;
    }
    let style = chrome::menu_style(ui.ctx());
    let combo = chrome::with_selection_text(ui, |ui| {
        ComboBox::from_id_salt(salt)
            .width(180.0)
            .selected_text(name(*chosen))
            .popup_style(style)
            .show_ui(ui, |ui| {
                for account in choices {
                    ui.selectable_value(chosen, account.id, &account.name);
                }
                chrome::popup_bevel(ui);
            })
    });
    chrome::button_bevel(ui, &combo.response);
}

/// Grille à deux colonnes : libellé, valeur.
fn fields(ui: &mut Ui, salt: &str, add: impl FnOnce(&mut Ui)) {
    Grid::new(salt)
        .num_columns(2)
        .min_col_width(LABEL_WIDTH)
        .spacing(vec2(12.0, 6.0))
        .show(ui, add);
}

fn field(ui: &mut Ui, label: &str, value: String) {
    ui.label(label);
    widgets::truncated_label(ui, value);
    ui.end_row();
}
