//! Boîtes de dialogue (affichage par `modal`).

use std::path::{Path, PathBuf};

use eframe::egui::{Align2, Context, Id, Key, Ui, Window, vec2};

use super::modal::{self, Shown};
use super::{UiState, widgets};
use crate::fs::entry::display_name;
use crate::git::branches::Branch;
use crate::model::action::Action;
use crate::model::clipboard::{FileClip, OnConflict};
use crate::model::terminal::TerminalId;
use tartan::ModalMode;

/// Saisie du nom d'un nouveau dossier.
pub struct NewFolder {
    parent: PathBuf,
    name: String,
    /// À la première image : champ actif, nom sélectionné.
    focus: bool,
}

impl NewFolder {
    pub fn new(name: String, parent: PathBuf) -> Self {
        Self {
            parent,
            name,
            focus: true,
        }
    }
}

/// Confirmation d'une suppression définitive (la mise à la corbeille n'en
/// demande pas).
pub struct ConfirmDelete {
    pub paths: Vec<PathBuf>,
    /// Un seul élément, qui est un dossier (lu une fois, à l'ouverture).
    pub single_folder: bool,
}

/// Coller alors que la destination a déjà des éléments du même nom.
pub struct ConfirmPaste {
    pub clip: FileClip,
    pub destination: PathBuf,
    /// Éléments en place dont le nom est pris (vide : rien à demander).
    pub conflicts: Vec<PathBuf>,
}

pub fn show(ctx: &Context, state: &mut UiState, actions: &mut Vec<Action>) {
    if let Some(message) = state.error.clone() {
        if message_box(ctx, modal::ERROR, "Erreur", &message) {
            state.error = None;
        }
    } else if let Some(request) = &mut state.new_folder {
        if new_folder(ctx, request, actions) {
            state.new_folder = None;
        }
    } else if let Some(dialog) = &mut state.rename {
        if super::rename::show(ctx, dialog, actions) {
            state.rename = None;
        }
    } else if let Some(request) = &state.confirm_delete {
        if confirm_delete(ctx, request, actions) {
            state.confirm_delete = None;
        }
    } else if let Some(request) = &state.confirm_paste {
        if confirm_paste(ctx, request, actions) {
            state.confirm_paste = None;
        }
    } else if let Some(count) = state.confirm_empty_trash {
        if confirm_empty_trash(ctx, count, actions) {
            state.confirm_empty_trash = None;
        }
    } else if let Some((repository, branch)) = &state.confirm_delete_branch {
        if confirm_delete_branch(ctx, repository, branch, actions) {
            state.confirm_delete_branch = None;
        }
    } else if let Some((id, program)) = &state.confirm_close_terminal {
        if confirm_close_terminal(ctx, *id, program, actions) {
            state.confirm_close_terminal = None;
        }
    } else if let Some(file) = &state.gitignore_prompt {
        if gitignore(ctx, file, actions) {
            state.gitignore_prompt = None;
        }
    } else if state.show_about {
        let message = format!(
            "Wasabi\nVersion {}\n\nÉcrit en Rust avec egui.",
            env!("CARGO_PKG_VERSION")
        );
        if message_box(ctx, modal::ABOUT, "À propos", &message) {
            state.show_about = false;
        }
    }
}

/// Retourne `true` quand la boîte doit se fermer. Dans la fenêtre (`web`),
/// une fenêtre d'egui fermable plutôt qu'une boîte modale.
fn message_box(ctx: &Context, kind: modal::Kind, title: &str, message: &str) -> bool {
    let contents = |ui: &mut Ui| {
        ui.label(message);
        ui.add_space(8.0);
        ui.vertical_centered(|ui| widgets::dialog_button(ui, "OK").clicked())
            .inner
    };
    if modal::mode(ctx, kind) == ModalMode::System {
        let shown = modal::show(ctx, kind, title, 360.0, contents);
        return shown.inner || shown.close || shown.enter;
    }
    let mut open = true;
    let mut ok = false;
    Window::new(title)
        .id(Id::unique("dialog"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.set_max_width(360.0);
            ok = contents(ui);
        });
    let keyboard = ctx.input(|i| i.key_pressed(Key::Escape));
    ok || keyboard || !open
}

/// Boutons « valider » et « Annuler ». Retourne (validé, annulé).
fn buttons(ui: &mut Ui, accept: &str) -> (bool, bool) {
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let accepted = widgets::dialog_button(ui, accept).clicked();
        (accepted, widgets::dialog_button(ui, "Annuler").clicked())
    })
    .inner
}

/// Fin d'une boîte à boutons « valider » et « Annuler » : `accept` si elle
/// est validée, par son bouton ou par Entrée quand `enter_accepts`. Retourne
/// `true` quand la boîte doit se fermer.
fn conclude(response: &Shown<(bool, bool)>, enter_accepts: bool, accept: impl FnOnce()) -> bool {
    let (accepted, cancelled) = response.inner;
    // « Annuler » passe avant : Entrée peut viser ce bouton.
    if cancelled {
        return true;
    }
    if accepted || (enter_accepts && response.enter) {
        accept();
        return true;
    }
    response.close
}

fn new_folder(ctx: &Context, request: &mut NewFolder, actions: &mut Vec<Action>) -> bool {
    let response = modal::show(ctx, modal::NEW_FOLDER, "Nouveau dossier", 320.0, |ui| {
        ui.label(format!("Dans {}", request.parent.display()));
        widgets::text_field(ui, &mut request.name, f32::INFINITY, &mut request.focus);
        buttons(ui, "Créer")
    });
    conclude(&response, true, || {
        actions.push(Action::CreateFolder {
            parent: request.parent.clone(),
            name: request.name.clone(),
        });
    })
}

fn confirm_delete(ctx: &Context, request: &ConfirmDelete, actions: &mut Vec<Action>) -> bool {
    const SHOWN: usize = 6;
    let what = match request.paths.as_slice() {
        [single] if request.single_folder => {
            format!("le dossier « {} » et son contenu", display_name(single))
        }
        [single] => format!("« {} »", display_name(single)),
        many => format!("ces {} éléments", many.len()),
    };
    let title = "Supprimer définitivement";
    let response = modal::show(ctx, modal::DELETE, title, 340.0, |ui| {
        ui.label(format!(
            "Supprimer définitivement {what} ? Cette action est irréversible."
        ));
        ui.add_space(4.0);
        // Le nom d'abord ; l'emplacement peut être long et passe à la ligne.
        if request.paths.len() > 1 {
            for path in request.paths.iter().take(SHOWN) {
                widgets::truncated_label(ui, format!("• {}", display_name(path)));
            }
            if request.paths.len() > SHOWN {
                ui.label(format!("… et {} autres", request.paths.len() - SHOWN));
            }
        }
        if let Some(parent) = request.paths.first().and_then(|p| p.parent()) {
            ui.label(format!("Emplacement : {}", parent.display()));
        }
        buttons(ui, "Supprimer")
    });
    // Entrée ne suffit pas pour ce qui est irréversible.
    conclude(&response, false, || {
        actions.push(Action::Delete {
            paths: request.paths.clone(),
            permanent: true,
        });
    })
}

/// Supprimer une branche locale. Si ses commits ne sont nulle part
/// ailleurs, l'avertissement le dit et Entrée ne suffit pas.
fn confirm_delete_branch(
    ctx: &Context,
    repository: &Path,
    branch: &Branch,
    actions: &mut Vec<Action>,
) -> bool {
    let title = "Supprimer la branche";
    let response = modal::show(ctx, modal::DELETE_BRANCH, title, 360.0, |ui| {
        ui.label(format!("Supprimer la branche locale « {} » ?", branch.name));
        ui.add_space(4.0);
        ui.label(if branch.unmerged {
            "Certains de ses commits ne sont ni dans la branche courante, ni \
             sur sa branche distante : ils seront perdus."
        } else {
            "Ses commits restent dans la branche courante ou sur sa branche \
             distante."
        });
        buttons(ui, "Supprimer")
    });
    conclude(&response, !branch.unmerged, || {
        actions.push(Action::DeleteBranch {
            repository: repository.to_path_buf(),
            branch: branch.name.clone(),
        });
    })
}

/// Fermer un terminal où tourne encore `program` : il sera arrêté. Entrée
/// ne suffit pas, un éditeur y perdrait son travail.
fn confirm_close_terminal(
    ctx: &Context,
    id: TerminalId,
    program: &str,
    actions: &mut Vec<Action>,
) -> bool {
    let title = "Fermer le terminal";
    let response = modal::show(ctx, modal::CLOSE_TERMINAL, title, 360.0, |ui| {
        ui.label(format!("« {program} » tourne encore dans ce terminal."));
        ui.add_space(4.0);
        ui.label("Le fermer arrête ce programme : ce qui n'est pas enregistré sera perdu.");
        buttons(ui, "Fermer")
    });
    conclude(&response, false, || {
        actions.push(Action::CloseTerminal(id));
    })
}

/// Proposer d'ajouter `.wasabicfg` au `.gitignore` global. « Plus tard » :
/// la question revient à la prochaine session.
fn gitignore(ctx: &Context, file: &Path, actions: &mut Vec<Action>) -> bool {
    let response = modal::show(ctx, modal::GITIGNORE, "Git et .wasabicfg", 380.0, |ui| {
        ui.label(
            "Wasabi enregistre l'affichage de chaque dossier dans un fichier caché \
             .wasabicfg. Votre .gitignore global ne l'ignore pas : ce fichier \
             apparaîtra comme non suivi dans vos dépôts Git.",
        );
        ui.add_space(4.0);
        ui.label(format!("Ajouter « .wasabicfg » à {} ?", file.display()));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let mut button = |label| widgets::dialog_button(ui, label).clicked();
            (
                button("Ajouter"),
                button("Plus tard"),
                button("Ne plus demander"),
            )
        })
        .inner
    });
    let (add, later, never) = response.inner;
    if add || response.enter {
        actions.push(Action::AddToGitignore(file.to_path_buf()));
        return true;
    }
    if never {
        actions.push(Action::SetGitignoreDeclined(true));
        return true;
    }
    later || response.close
}

/// Noms déjà pris : remplacer (l'élément en place va à la corbeille),
/// garder les deux (l'élément collé est renommé) ou ignorer. Entrée garde
/// les deux : rien ne bouge de ce qui est en place.
fn confirm_paste(ctx: &Context, request: &ConfirmPaste, actions: &mut Vec<Action>) -> bool {
    const SHOWN: usize = 6;
    let folder = display_name(&request.destination);
    let response = modal::show(ctx, modal::PASTE, "Éléments du même nom", 380.0, |ui| {
        match request.conflicts.as_slice() {
            [single] => ui.label(format!(
                "Le dossier « {folder} » contient déjà un élément nommé « {} ».",
                display_name(single)
            )),
            many => ui.label(format!(
                "Le dossier « {folder} » contient déjà {} éléments de ces noms :",
                many.len()
            )),
        };
        if request.conflicts.len() > 1 {
            for path in request.conflicts.iter().take(SHOWN) {
                widgets::truncated_label(ui, format!("• {}", display_name(path)));
            }
            if request.conflicts.len() > SHOWN {
                ui.label(format!("… et {} autres", request.conflicts.len() - SHOWN));
            }
        }
        ui.add_space(4.0);
        ui.label(if request.conflicts.len() == 1 {
            "Remplacer met l'élément en place à la corbeille. Garder les deux \
             renomme l'élément collé : « nom (copie) ». Ignorer ne colle que \
             les autres."
        } else {
            "Remplacer met les éléments en place à la corbeille. Garder les deux \
             renomme les éléments collés : « nom (copie) ». Ignorer ne colle que \
             les autres."
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let choices = [
                ("Remplacer", OnConflict::Replace),
                ("Garder les deux", OnConflict::KeepBoth),
                ("Ignorer", OnConflict::Skip),
            ];
            let mut answer = None;
            for (label, choice) in choices {
                if widgets::dialog_button(ui, label).clicked() {
                    answer = Some(choice);
                }
            }
            (answer, widgets::dialog_button(ui, "Annuler").clicked())
        })
        .inner
    });
    let (answer, cancelled) = response.inner;
    if cancelled {
        return true;
    }
    let answer = answer.or(response.enter.then_some(OnConflict::KeepBoth));
    if let Some(on_conflict) = answer {
        actions.push(Action::PasteFiles {
            clip: request.clip.clone(),
            destination: request.destination.clone(),
            on_conflict,
        });
        return true;
    }
    response.close
}

/// Vider la corbeille : irréversible, Entrée ne suffit pas.
fn confirm_empty_trash(ctx: &Context, count: Option<usize>, actions: &mut Vec<Action>) -> bool {
    let response = modal::show(ctx, modal::EMPTY_TRASH, "Vider la corbeille", 340.0, |ui| {
        let what = match count {
            Some(1) => "Le seul élément de la corbeille sera supprimé".to_owned(),
            Some(n) => format!("Les {n} éléments de la corbeille seront supprimés"),
            None => "Tout le contenu de la corbeille sera supprimé".to_owned(),
        };
        ui.label(format!(
            "{what} définitivement. Cette action est irréversible."
        ));
        buttons(ui, "Vider")
    });
    // Irréversible : Entrée ne suffit pas.
    conclude(&response, false, || actions.push(Action::EmptyTrash))
}
