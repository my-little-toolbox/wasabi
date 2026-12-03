//! Affichage de l'état Git : cellule de la barre d'état et zone d'information.

use eframe::egui::{Color32, Id, Label, Pos2, Rect, RichText, Sense, Ui, vec2};

use super::{View, widgets};
use crate::git::{FileState, FileStatus, Mark, RepoState, RepoStatus};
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
    let colors = skin.status_colors();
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
    widgets::text_width(ui, &summary(status)) + DOT + 10.0
}

pub fn cell(ui: &mut Ui, rect: Rect, status: &RepoStatus) {
    let skin = Skin::of(ui.ctx());
    let colors = skin.status_colors();
    let color = match status.state() {
        RepoState::UpToDate => colors.good,
        RepoState::ToCommit => colors.pending,
        RepoState::ToPush | RepoState::Behind => colors.ahead,
        RepoState::Conflict => colors.bad,
    };
    chrome::status_cell(ui, rect);
    let dot = rect.left_center() + vec2(DOT / 2.0 + 1.0, 0.0);
    ui.painter().circle_filled(dot, 4.0, color);
    widgets::elided_text(
        ui,
        rect.left_center() + vec2(DOT + 3.0, 0.0),
        rect.width() - DOT - 6.0,
        &summary(status),
        color,
    );
    ui.interact(rect, Id::unique("git_status"), Sense::hover())
        .hint(explanation(status));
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
    format!("{state}\n{remote}\nF5 pour relire.")
}

fn count(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n > 1 { "s" } else { "" })
}

pub fn file_details(ui: &mut Ui, status: &FileStatus, is_dir: bool) {
    let colors = Skin::of(ui.ctx()).status_colors();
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
