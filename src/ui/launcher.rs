//! Wasabi dans le menu des applications (`crate::launcher`) : la question
//! posée au premier lancement de l'AppImage, et l'onglet « Système » des
//! préférences.

use std::path::Path;

use eframe::egui::{Context, Ui};

use super::widgets::{self, Hint};
use super::{View, modal};
use crate::launcher::{Entry, Status};
use crate::model::action::Action;
use crate::theme::chrome;

const OPEN_FOLDERS: &str = "Ouvrir les dossiers avec Wasabi";

/// Question « Ajouter Wasabi au menu des applications ? ».
pub struct Prompt {
    /// Ce que lance déjà le menu.
    entry: Entry,
    open_folders: bool,
}

impl Prompt {
    pub fn new(status: &Status) -> Self {
        Self {
            entry: status.entry.clone(),
            open_folders: status.opens_folders,
        }
    }
}

/// Retourne `true` quand la boîte doit se fermer. Échap ne vaut pas un
/// refus : la question reviendra au prochain lancement.
pub fn prompt(
    ctx: &Context,
    view: &View<'_>,
    prompt: &mut Prompt,
    actions: &mut Vec<Action>,
) -> bool {
    let appimage = view.launcher.appimage().unwrap_or(Path::new(""));
    let current = match &prompt.entry {
        Entry::Absent | Entry::Ours => None,
        Entry::OtherAppImage(program) | Entry::Foreign(program) => Some(program),
    };
    let title = "Menu des applications";
    let response = modal::show(ctx, modal::LAUNCHER, title, 380.0, |ui| {
        match current {
            None => {
                ui.label("Ajouter Wasabi au menu des applications ?");
                ui.add_space(4.0);
                ui.label(
                    "Son lanceur et son icône sont ajoutés à votre compte seulement. Si \
                     l'AppImage est déplacée, la lancer une fois suffit à les corriger.",
                );
            }
            Some(program) => {
                ui.label("Le menu des applications a déjà un lanceur pour Wasabi.");
                ui.add_space(4.0);
                if Path::new(program) == appimage {
                    ui.label(
                        "Il lance bien cette AppImage, mais Wasabi ne l'a pas créé : il ne le \
                         corrigera pas si elle est déplacée.",
                    );
                } else {
                    ui.label(format!("Il lance {program}"));
                }
                ui.add_space(4.0);
                ui.label(
                    "Le remplacer par celui de cette AppImage ? Ce que vous y auriez changé \
                     sera perdu.",
                );
            }
        }
        ui.add_space(4.0);
        widgets::truncated_label(ui, format!("AppImage : {}", appimage.display()));
        ui.add_space(4.0);
        chrome::check_box(ui, &mut prompt.open_folders, OPEN_FOLDERS)
            .hint("Wasabi devient l'explorateur par défaut de votre bureau");
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let accept = match current {
                None => "Ajouter",
                Some(_) => "Remplacer",
            };
            let accepted = widgets::dialog_button(ui, accept).clicked();
            let refused = widgets::dialog_button(ui, "Non merci")
                .hint("Reste possible dans Préférences › Système")
                .clicked();
            (accepted, refused)
        })
        .inner
    });
    let (accepted, refused) = response.inner;
    if refused {
        actions.push(Action::DeclineLauncher);
        return true;
    }
    // Entrée ne suffit pas pour remplacer un lanceur.
    if accepted || (response.enter && current.is_none()) {
        actions.push(Action::RegisterLauncher {
            open_folders: prompt.open_folders,
        });
        return true;
    }
    response.close
}

/// Onglet « Système » des préférences.
pub fn page(ui: &mut Ui, view: &View<'_>, actions: &mut Vec<Action>) {
    let launcher = view.launcher;
    if !launcher.available() {
        ui.label(
            "Ce Wasabi ne vient pas d'une AppImage : packaging/linux/install.sh l'ajoute au \
             menu des applications.",
        );
        return;
    }
    let Some(status) = launcher.status() else {
        ui.label("Lecture du menu des applications…");
        return;
    };
    let ours = status.entry == Entry::Ours;
    ui.add_enabled_ui(!launcher.busy(), |ui| {
        let mut registered = ours;
        if chrome::check_box(ui, &mut registered, "Wasabi dans le menu des applications")
            .hint("Lanceur et icône de cette AppImage, pour votre compte seulement")
            .changed()
        {
            actions.push(match (&status.entry, registered) {
                (_, false) => Action::RemoveLauncher,
                (Entry::Absent, true) => Action::RegisterLauncher {
                    open_folders: status.opens_folders,
                },
                // Un lanceur en place ne se remplace pas sans le dire.
                (_, true) => Action::AskRegisterLauncher,
            });
        }
        // Sans lanceur, le bureau n'aurait rien à ouvrir.
        ui.add_enabled_ui(ours, |ui| {
            let mut opens = status.opens_folders;
            if chrome::check_box(ui, &mut opens, OPEN_FOLDERS)
                .hint("Décoché : le bureau choisit l'explorateur")
                .changed()
            {
                actions.push(Action::SetOpensFolders(opens));
            }
        });
    });
    ui.add_space(8.0);
    if let Entry::OtherAppImage(program) | Entry::Foreign(program) = &status.entry {
        ui.label(format!("Le menu a un autre lanceur, pour {program}"));
        ui.add_space(4.0);
    }
    if let Some(appimage) = launcher.appimage() {
        ui.label(format!("AppImage : {}", appimage.display()));
    }
}
