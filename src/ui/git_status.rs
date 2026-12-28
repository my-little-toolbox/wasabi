//! Affichage de l'état Git : cellule de la barre d'état et zone d'information.

use eframe::egui::{
    Atom, Button, Color32, CursorIcon, Id, IdSalt, Label, Pos2, Rect, RichText, Sense, Ui, Vec2,
    vec2,
};

use super::{View, widgets};
use crate::git::{FileState, FileStatus, Mark, RepoState, RepoStatus};
use crate::model::action::Action;
use crate::theme::icons::Icon;
use crate::theme::{Skin, chrome};
use crate::ui::widgets::Hint;

/// Place de la pastille de couleur, marges comprises.
const DOT: f32 = 16.0;

/// Largeur réservée à la pastille devant un nom.
pub const MARK_SPACE: f32 = 12.0;

/// Pastille d'un fichier : orange avant le `git add`, verte avant le push.
pub fn mark(ui: &Ui, center: Pos2, mark: Mark) {
    let skin = Skin::of(ui.ctx());
    let colors = skin.status_colors(skin.field);
    let color = match mark {
        Mark::Ready => colors.ready_dot,
        Mark::Pending => colors.pending_dot,
    };
    // Le liseré la détache d'un fond de sélection.
    ui.painter().circle(center, 4.0, color, (1.0, skin.field));
}

/// Badge d'une vue en liste : toute la hauteur de la ligne, à cheval sur le
/// bord droit de l'icône. Le nom se décale d'autant.
pub const ROW_BADGE_SHIFT: f32 = 7.0;

pub fn row_badge(ui: &Ui, view: &View<'_>, icon: Rect, changed: bool) {
    let rect = icon.translate(vec2(ROW_BADGE_SHIFT, 0.0));
    view.icons
        .paint(ui.painter(), rect, badge_icon(changed), Skin::PLAIN_TINT);
}

/// Badge en bas à droite d'une grande icône.
pub fn corner_badge(ui: &Ui, view: &View<'_>, icon: Rect, tint: Color32, changed: bool) {
    let side = (icon.width() * 0.36).clamp(15.0, 44.0).round();
    let overflow = vec2(side * 0.1, 0.0);
    let rect = Rect::from_min_size(icon.max - vec2(side, side) + overflow, vec2(side, side));
    view.icons
        .paint(ui.painter(), rect, badge_icon(changed), tint);
}

/// Fond orange quand le dépôt a des changements (fichiers modifiés ou commits
/// à pousser), gris sinon.
fn badge_icon(changed: bool) -> Icon {
    if changed {
        Icon::RepositoryUnpushed
    } else {
        Icon::Repository
    }
}

pub fn cell_width(ui: &Ui, status: &RepoStatus) -> f32 {
    widgets::text_width(ui, &summary(status)) + DOT + ARROW + 10.0
}

/// Place de la flèche ▴ qui annonce le menu des branches.
const ARROW: f32 = 12.0;

/// Côté de la poubelle au bout de chaque branche.
const TRASH: f32 = 16.0;

/// Cellule de l'état Git ; un clic ouvre le menu des branches.
pub fn cell(
    ui: &mut Ui,
    rect: Rect,
    view: &View<'_>,
    status: &RepoStatus,
    actions: &mut Vec<Action>,
) {
    let skin = Skin::of(ui.ctx());
    let colors = skin.status_colors(skin.panel);
    let color = match status.state() {
        RepoState::UpToDate => colors.good,
        RepoState::ToCommit => colors.pending,
        RepoState::ToPush | RepoState::Behind => colors.ahead,
        RepoState::Conflict => colors.bad,
    };
    chrome::thin_frame(ui, rect);
    let response = ui.interact(rect, Id::unique("git_status"), Sense::click());
    let open = widgets::menu_open(ui, &response);
    let offset = chrome::flat_button(ui, rect.shrink(1.0), response.hovered(), open);
    let dot = rect.left_center() + vec2(DOT / 2.0 + 1.0, 0.0) + offset;
    ui.painter().circle_filled(dot, 4.0, color);
    widgets::elided_text(
        ui,
        rect.left_center() + vec2(DOT + 3.0, 0.0) + offset,
        rect.width() - DOT - ARROW - 6.0,
        &summary(status),
        color,
    );
    let arrow = rect.right_center() + vec2(-ARROW / 2.0 - 1.0, 0.0) + offset;
    widgets::triangle(ui, arrow, 3.5, 2.0, -2.0, skin.text);
    let response = response
        .on_hover_cursor(CursorIcon::PointingHand)
        .hint(explanation(status));
    widgets::popup_menu(&response, |ui| branch_menu(ui, view, actions));
}

/// Branches locales : un clic passe sur l'une (`git switch`), la poubelle
/// la supprime (après confirmation). La branche courante est marquée
/// « courante », sans poubelle.
fn branch_menu(ui: &mut Ui, view: &View<'_>, actions: &mut Vec<Action>) {
    let directory = &view.directory.path;
    let Some(branches) = view.git.branches(directory) else {
        ui.add_enabled(false, Button::new("Lecture des branches…"));
        return;
    };
    if branches.is_empty() {
        ui.add_enabled(false, Button::new("Aucune branche"));
    }
    let skin = Skin::of(ui.ctx());
    for branch in branches.iter() {
        ui.add_enabled_ui(!view.branch_busy, |ui| {
            let slot = IdSalt::new("branch_trash");
            let name = branch.name.as_str();
            let button = if branch.current {
                Button::new(name).shortcut_text("courante")
            } else {
                Button::new(name).right_text(Atom::custom(slot, Vec2::splat(TRASH)))
            };
            let entry = button.atom_ui(ui);
            let trash = match entry.rect(slot) {
                Some(rect) if !branch.current => {
                    let id = ui.scope_id().with(("branch_trash", &branch.name));
                    let trash = ui.interact(rect.expand(2.0), id, Sense::click());
                    let pressed = trash.is_pointer_button_down_on();
                    let offset = chrome::flat_button(ui, trash.rect, trash.hovered(), pressed);
                    let tint = if ui.is_enabled() {
                        Skin::PLAIN_TINT
                    } else {
                        skin.disabled_tint()
                    };
                    view.icons
                        .paint(ui.painter(), rect.translate(offset), Icon::Trash, tint);
                    Some(trash.hint(format!("Supprimer la branche locale « {} »", branch.name)))
                }
                _ => None,
            };
            if trash.is_some_and(|t| t.clicked()) {
                actions.push(Action::AskDeleteBranch {
                    repository: directory.clone(),
                    branch: branch.clone(),
                });
                ui.close();
            } else if entry.clicked() {
                if !branch.current {
                    actions.push(Action::SwitchBranch {
                        repository: directory.clone(),
                        branch: branch.name.clone(),
                    });
                }
                ui.close();
            }
        });
    }
}

/// « main · 3 modifications · 1 à pousser »
fn summary(status: &RepoStatus) -> String {
    let mut parts = vec![if status.detached {
        format!("détaché ({})", status.branch)
    } else {
        status.branch.clone()
    }];
    if status.conflicts > 0 {
        parts.push(count(status.conflicts, "conflit"));
    }
    if status.changes > 0 {
        parts.push(count(status.changes, "modification"));
    }
    if status.ahead > 0 {
        parts.push(format!("{} à pousser", status.ahead));
    }
    if status.behind > 0 {
        parts.push(format!("{} à tirer", status.behind));
    }
    if parts.len() == 1 {
        parts.push("à jour".to_owned());
    }
    parts.join(" · ")
}

fn explanation(status: &RepoStatus) -> String {
    let state = match status.state() {
        RepoState::Conflict => "Conflits à résoudre",
        RepoState::ToCommit => "Modifications en attente de commit",
        RepoState::ToPush => "Commits en attente de push",
        RepoState::Behind => "La branche distante a de nouveaux commits",
        RepoState::UpToDate => "À jour",
    };
    let remote = if status.upstream {
        "Comparé à la branche distante telle qu'au dernier fetch."
    } else {
        "Aucune branche distante suivie."
    };
    format!("{state}\n{remote}\nCliquer pour changer de branche ; F5 pour relire.")
}

fn count(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n > 1 { "s" } else { "" })
}

pub fn file_details(ui: &mut Ui, status: &FileStatus, is_dir: bool) {
    let skin = Skin::of(ui.ctx());
    let colors = skin.status_colors(skin.field);
    let (label, color) = match status.state {
        FileState::Clean => ("À jour", Some(colors.good)),
        FileState::Modified => ("Modifié", Some(colors.pending)),
        FileState::Added => ("Ajouté", Some(colors.good)),
        FileState::Deleted => ("Supprimé", Some(colors.bad)),
        FileState::Renamed => ("Renommé", Some(colors.pending)),
        FileState::Untracked => ("Non suivi", Some(colors.ahead)),
        FileState::Ignored => ("Ignoré", None),
        FileState::Conflict => ("En conflit", Some(colors.bad)),
    };
    // Tout est indexé : vert, comme la pastille.
    let color = if status.staged && !status.unstaged && status.state != FileState::Conflict {
        Some(colors.good)
    } else {
        color
    };
    ui.add_space(6.0);
    let mut text = RichText::new(format!("Git : {label}")).strong();
    if let Some(color) = color {
        text = text.color(color);
    }
    ui.add(Label::new(text).wrap());

    if matches!(
        status.state,
        FileState::Clean | FileState::Ignored | FileState::Untracked
    ) && status.files == 0
    {
        return;
    }
    if is_dir {
        ui.label(format!("{} dedans", count(status.files, "fichier")));
    }
    if status.state != FileState::Untracked {
        let index = match (status.staged, status.unstaged) {
            (true, true) => "Indexé en partie",
            (true, false) => "Indexé, en attente de commit",
            _ => "Non indexé",
        };
        ui.add(Label::new(index).wrap());
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Lignes :");
        ui.label(RichText::new(format!("+{}", status.added)).color(colors.good));
        ui.label(RichText::new(format!("-{}", status.removed)).color(colors.bad));
    });
    if status.partial {
        ui.add(Label::new("Fichiers binaires ou volumineux non comptés").wrap());
    }
}
