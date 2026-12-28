//! Boîte « Renommer » : un nom à saisir pour un élément ; pour plusieurs,
//! une règle (remplacer, ajouter, numéroter, casse) et l'aperçu des noms
//! obtenus. Rien n'est renommé tant qu'un nom pose problème.

use std::collections::HashSet;
use std::path::PathBuf;

use eframe::egui::{Align, Context, Layout, Sense, Ui, UiBuilder, vec2};

use super::modal;
use super::widgets::{self, Hint};
use crate::model::action::Action;
use crate::model::rename::{Case, Item, Mode, Plan, Rule};
use crate::theme::{Skin, chrome};

/// Largeur de la boîte pour plusieurs éléments.
const WIDTH: f32 = 480.0;
/// Hauteur de l'aperçu des noms, fixe : la boîte ne change pas de taille
/// d'un mode à l'autre.
const PREVIEW_HEIGHT: f32 = 180.0;

pub struct RenameDialog {
    /// Dans l'ordre de la liste des fichiers (celui de la numérotation).
    items: Vec<Item>,
    /// Chemins déjà pris dans le dossier, s'il est affiché (lus à
    /// l'ouverture) ; le disque refuse de toute façon d'écraser.
    taken: HashSet<PathBuf>,
    /// Nom saisi, pour un seul élément.
    name: String,
    /// Caractères à choisir dans le champ à la première image.
    select: Option<std::ops::Range<usize>>,
    /// Plusieurs éléments : le premier champ de la règle prend le clavier
    /// (à l'ouverture et à chaque changement de mode).
    focus_rule: bool,
    rule: Rule,
    /// Plan de la saisie ou de la règle courante, et ce qui l'a produit.
    plan: Plan,
    planned: Option<(String, Rule)>,
}

impl RenameDialog {
    pub fn new(items: Vec<Item>, taken: HashSet<PathBuf>) -> Self {
        let (name, select) = match items.as_slice() {
            [single] => (
                single.name.clone().unwrap_or_default(),
                Some(0..single.stem_chars()),
            ),
            _ => (String::new(), None),
        };
        Self {
            items,
            taken,
            name,
            select,
            focus_rule: true,
            rule: Rule::default(),
            plan: Plan::default(),
            planned: None,
        }
    }

    fn single(&self) -> bool {
        self.items.len() == 1
    }

    /// Recalcule le plan si la saisie a changé (pas à chaque image : il
    /// peut y avoir des milliers d'éléments).
    fn update_plan(&mut self) {
        let key = (self.name.clone(), self.rule.clone());
        if self.planned.as_ref() == Some(&key) {
            return;
        }
        let exists = |p: &std::path::Path| self.taken.contains(p);
        self.plan = if self.single() {
            Plan::new(&self.items, vec![Some(self.name.clone())], exists)
        } else {
            Plan::with_rule(&self.items, &self.rule, exists)
        };
        self.planned = Some(key);
    }
}

/// Retourne `true` quand la boîte doit se fermer.
pub fn show(ctx: &Context, dialog: &mut RenameDialog, actions: &mut Vec<Action>) -> bool {
    dialog.update_plan();
    let (title, width) = if dialog.single() {
        ("Renommer", 340.0)
    } else {
        ("Renommer plusieurs éléments", WIDTH)
    };
    let response = modal::show(ctx, modal::RENAME, title, width, |ui| {
        if dialog.single() {
            single(ui, dialog);
        } else {
            several(ui, dialog);
        }
        dialog.update_plan();
        summary(ui, &dialog.plan, dialog.single());
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let ready = dialog.plan.is_ready();
            let accepted = widgets::dialog_button_enabled(ui, ready, "Renommer").clicked();
            (accepted, widgets::dialog_button(ui, "Annuler").clicked())
        })
        .inner
    });
    let (accepted, cancelled) = response.inner;
    if cancelled || response.close {
        return true;
    }
    if accepted || response.enter {
        if dialog.plan.is_ready() {
            actions.push(Action::Rename(dialog.plan.renames()));
            return true;
        }
        // Entrée sans rien de changé : rien à faire.
        return dialog.plan.changed() == 0;
    }
    false
}

fn single(ui: &mut Ui, dialog: &mut RenameDialog) {
    ui.label("Nouveau nom :");
    widgets::text_field_selecting(ui, &mut dialog.name, f32::INFINITY, &mut dialog.select);
}

fn several(ui: &mut Ui, dialog: &mut RenameDialog) {
    ui.label(format!(
        "Renommer les {} éléments sélectionnés :",
        dialog.items.len()
    ));
    ui.add_space(4.0);
    let rule = &mut dialog.rule;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        for mode in Mode::ALL {
            if chrome::radio_value(ui, &mut rule.mode, mode, mode.label()).changed() {
                dialog.focus_rule = true;
            }
        }
    });
    ui.add_space(4.0);
    // Pas de `Grid` : elle redemande une passe à sa première image, ce
    // qu'une boîte en fenêtre à part (`ui::modal`) ne permet pas.
    rule_fields(ui, rule, &mut dialog.focus_rule);
    chrome::check_box(
        ui,
        &mut rule.extension,
        "Modifier aussi l'extension (.jpg, .txt…)",
    );
    ui.add_space(6.0);
    preview(ui, &dialog.plan);
}

/// Largeur des libellés devant les champs de la règle.
const LABEL_WIDTH: f32 = 110.0;

/// Une ligne : libellé de largeur fixe, puis le champ.
fn row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let size = vec2(LABEL_WIDTH, ui.spacing().interact_size.y);
        ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            ui.set_width(LABEL_WIDTH);
            ui.label(label);
        });
        add(ui)
    })
    .inner
}

fn rule_fields(ui: &mut Ui, rule: &mut Rule, focus: &mut bool) {
    let mut field = |ui: &mut Ui, label: &str, text: &mut String| {
        row(ui, label, |ui| widgets::text_field(ui, text, 260.0, focus));
    };
    match rule.mode {
        Mode::Replace => {
            field(ui, "Rechercher :", &mut rule.find);
            field(ui, "Remplacer par :", &mut rule.replace);
            row(ui, "", |ui| {
                chrome::check_box(ui, &mut rule.match_case, "Respecter la casse")
            });
        }
        Mode::Affix => {
            field(ui, "Avant le nom :", &mut rule.prefix);
            field(ui, "Après le nom :", &mut rule.suffix);
        }
        Mode::Number => {
            field(ui, "Nom :", &mut rule.base);
            row(ui, "Premier numéro :", |ui| {
                widgets::number_field(ui, &mut rule.start, 0..=999_999)
            });
            row(ui, "Chiffres :", |ui| {
                widgets::number_field(ui, &mut rule.digits, 1..=Rule::MAX_DIGITS)
            });
        }
        Mode::Case => {
            *focus = false;
            for (i, case) in Case::ALL.into_iter().enumerate() {
                let label = if i == 0 { "Mettre en :" } else { "" };
                row(ui, label, |ui| {
                    chrome::radio_value(ui, &mut rule.case, case, case.label())
                });
            }
        }
    }
}

/// Ancien nom → nouveau, sur des lignes de hauteur fixe (seules celles qui
/// se voient sont dessinées).
fn preview(ui: &mut Ui, plan: &Plan) {
    let skin = Skin::of(ui.ctx());
    let bad = skin.status_colors(skin.field).bad;
    let row_height = ui.text_style_height(&eframe::egui::TextStyle::Body) + 2.0;
    ui.label("Aperçu :");
    // Sur le fond d'une liste, comme la liste des fichiers.
    let size = vec2(ui.available_width(), PREVIEW_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    chrome::field(ui, rect);
    let inner = rect.shrink2(vec2(4.0, 3.0));
    let ui = &mut ui.new_child(UiBuilder::new().max_rect(inner));
    chrome::field_text(ui);
    // Place de la barre de défilement et de la flèche.
    let column = (inner.width() - 48.0) / 2.0;
    chrome::scroll_area(ui, "rename_preview", [false, true], |area, ui| {
        area.max_height(inner.height())
            .auto_shrink([false, false])
            .show_rows(ui, row_height, plan.items.len(), |ui, rows| {
                for planned in &plan.items[rows] {
                    ui.horizontal(|ui| {
                        ui.allocate_ui(vec2(column, row_height), |ui| {
                            ui.set_width(column);
                            widgets::truncated_label(ui, &planned.old);
                        });
                        ui.label("→");
                        ui.allocate_ui(vec2(column, row_height), |ui| {
                            ui.set_width(column);
                            match planned.problem {
                                Some(problem) => {
                                    ui.visuals_mut().override_text_color = Some(bad);
                                    widgets::truncated_label(ui, &planned.new)
                                        .interact(Sense::hover())
                                        .hint(problem.describe());
                                }
                                None if !planned.changes() => {
                                    ui.weak("inchangé");
                                }
                                None => {
                                    widgets::truncated_label(ui, &planned.new);
                                }
                            }
                        });
                    });
                }
            })
    });
}

/// Ce que donnera la validation, ou le premier problème.
fn summary(ui: &mut Ui, plan: &Plan, single: bool) {
    let skin = Skin::of(ui.ctx());
    let bad = skin.status_colors(skin.panel).bad;
    let first_problem = plan
        .items
        .iter()
        .find_map(|p| p.problem.map(|problem| (p, problem)));
    ui.add_space(4.0);
    match first_problem {
        Some((_, problem)) if single => {
            ui.colored_label(bad, capitalize(problem.describe()));
        }
        Some((planned, problem)) => {
            let count = plan.problems();
            let others = if count > 1 {
                format!(" ({} noms posent problème)", count)
            } else {
                String::new()
            };
            ui.colored_label(
                bad,
                format!("« {} » : {}{others}.", planned.new, problem.describe()),
            );
        }
        None if single => {
            // Un nom inchangé n'a rien à dire.
            ui.label("");
        }
        None => {
            let text = match plan.changed() {
                0 => "Aucun nom ne change.".to_owned(),
                1 => "Un élément changera de nom.".to_owned(),
                n => format!("{n} éléments changeront de nom."),
            };
            ui.label(text);
        }
    }
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}
