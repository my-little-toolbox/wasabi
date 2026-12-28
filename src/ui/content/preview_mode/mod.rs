//! Mode « aperçu » : le fichier sélectionné occupe toute la zone de droite
//! (zone d'information, liste et terminal). Les flèches gauche et droite
//! passent au fichier suivant ou précédent qui a un aperçu, en bouclant
//! (`app/preview.rs`) ; Échap ou Espace en sortent.
//!
//! - `backdrop` : la zone telle qu'elle était, floutée, derrière l'image
//! - `image`    : image ajustée, zoom à la molette
//! - `text`     : texte entier coloré
//! - `document` : document de Cracotte, par le rendu de Cracotte

mod backdrop;
mod document;
mod image;
mod text;

use std::path::PathBuf;

use eframe::egui::{Align2, Id, Rect, Response, Sense, Stroke, Ui, pos2, vec2};

use crate::fs::entry::FileEntry;
use crate::model::action::Action;
use crate::preview::PreviewKind;
use crate::theme::icons::Icon;
use crate::theme::{Skin, chrome};
use crate::ui::widgets::Hint;
use crate::ui::{UiState, View, widgets};

const HEADER_HEIGHT: f32 = 28.0;
const BUTTON: f32 = 24.0;

/// État du mode « aperçu » (`UiState::preview`).
pub struct PreviewMode {
    /// Fichier montré : le seul sélectionné.
    pub path: PathBuf,
    pub kind: PreviewKind,
    /// Rang du fichier parmi ceux qui ont un aperçu, et leur nombre.
    pub rank: (usize, usize),
    /// Nombre d'éléments affichés quand `rank` a été calculé.
    pub counted_among: usize,
    backdrop: backdrop::Backdrop,
    image: image::ImageView,
    text: text::TextView,
    document: document::DocumentView,
}

impl PreviewMode {
    pub fn new(path: PathBuf, kind: PreviewKind) -> Self {
        Self {
            path,
            kind,
            rank: (0, 0),
            counted_among: usize::MAX,
            backdrop: backdrop::Backdrop::default(),
            image: image::ImageView::default(),
            text: text::TextView::default(),
            document: document::DocumentView::default(),
        }
    }

    /// Passe à un autre fichier : zoom et défilement repartent de zéro, le
    /// fond reste.
    pub fn show_file(&mut self, path: PathBuf, kind: PreviewKind) {
        if path != self.path {
            self.image = image::ImageView::default();
            self.text = text::TextView {
                rewind: true,
                ..text::TextView::default()
            };
            self.document = document::DocumentView {
                rewind: true,
                ..document::DocumentView::default()
            };
        }
        self.path = path;
        self.kind = kind;
    }
}

/// Dessine le mode « aperçu » dans `rect` s'il est actif. `false` : la
/// zone s'affiche normalement (mode inactif, ou capture du fond en cours).
pub fn show(
    ui: &mut Ui,
    rect: Rect,
    view: &View<'_>,
    state: &mut UiState,
    actions: &mut Vec<Action>,
) -> bool {
    let Some(mode) = &mut state.preview else {
        return false;
    };
    if !mode.backdrop.ready(ui, rect) {
        return false;
    }
    // Sinon `app/preview.rs` quitte le mode à la fin de cette image.
    let Some(entry) = view
        .directory
        .single_selected()
        .filter(|e| e.path == mode.path)
    else {
        return false;
    };

    mode.backdrop.paint(ui, rect);

    let header = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + HEADER_HEIGHT));
    let body = Rect::from_min_max(pos2(rect.left(), header.bottom()), rect.max);
    match mode.kind {
        PreviewKind::Image => image::show(ui, body, view, entry, &mut mode.image),
        PreviewKind::Text => text::show(ui, body, view, entry, &mut mode.text),
        PreviewKind::Document => {
            document::show(ui, body, view, entry, &mut mode.document, actions);
        }
    }
    header_bar(ui, header, view, mode, entry, actions);
    true
}

/// Bandeau du haut : précédent, suivant, nom, rang, détails, fermer.
fn header_bar(
    ui: &mut Ui,
    rect: Rect,
    view: &View<'_>,
    mode: &PreviewMode,
    entry: &FileEntry,
    actions: &mut Vec<Action>,
) {
    let skin = Skin::of(ui.ctx());
    // Le fond d'egui pour les en-têtes est translucide : sur le panneau.
    ui.painter().rect_filled(rect, 0.0, skin.panel);
    chrome::header_row(ui, rect);
    let several = mode.rank.1 > 1;
    let button_rect = |left: f32| {
        Rect::from_center_size(
            pos2(left + BUTTON / 2.0, rect.center().y),
            vec2(BUTTON, BUTTON),
        )
    };

    let back = button_rect(rect.left() + 4.0);
    if icon_button(ui, view, back, Icon::Back, several)
        .hint("Fichier précédent (←)")
        .clicked()
    {
        actions.push(Action::PreviewStep(-1));
    }
    let forward = button_rect(back.right() + 2.0);
    if icon_button(ui, view, forward, Icon::Forward, several)
        .hint("Fichier suivant (→)")
        .clicked()
    {
        actions.push(Action::PreviewStep(1));
    }
    let close = button_rect(rect.right() - 4.0 - BUTTON);
    if close_button(ui, close)
        .hint("Fermer l'aperçu (Échap)")
        .clicked()
    {
        actions.push(Action::ClosePreview);
    }

    // À droite, les détails ; le nom prend la place qui reste.
    let (rank, count) = mode.rank;
    let mut details = if count > 0 {
        format!("{rank} / {count}")
    } else {
        String::new()
    };
    match mode.kind {
        PreviewKind::Image => {
            if let Some((scale, [width, height])) = mode.image.shown {
                let percent = (scale * 100.0).round();
                details += &format!("   {width} × {height}   {percent} %");
            }
        }
        PreviewKind::Document => details += "   Document Cracotte",
        PreviewKind::Text => {
            if mode.text.truncated {
                details += "   (début du fichier)";
            }
        }
    }
    let details_right = close.left() - 8.0;
    let galley = ui
        .painter()
        .layout_no_wrap(details, skin.font.clone(), skin.weak_text);
    let details_left = details_right - galley.size().x;
    ui.painter().galley(
        pos2(details_left, rect.center().y - galley.size().y / 2.0),
        galley,
        skin.weak_text,
    );
    let name_left = forward.right() + 8.0;
    let width = (details_left - 16.0 - name_left).max(0.0);
    widgets::elided_text(
        ui,
        pos2(name_left, rect.center().y),
        width,
        &entry.name,
        skin.text,
    );
}

fn icon_button(ui: &mut Ui, view: &View<'_>, rect: Rect, icon: Icon, enabled: bool) -> Response {
    let sense = if enabled { Sense::CLICK } else { Sense::HOVER };
    let response = ui.interact(rect, Id::unique(("preview_button", icon)), sense);
    let pressed = enabled && response.is_pointer_button_down_on();
    let offset = chrome::flat_button(ui, rect, enabled && response.hovered(), pressed);
    let skin = Skin::of(ui.ctx());
    let tint = if enabled {
        Skin::PLAIN_TINT
    } else {
        skin.disabled_tint()
    };
    let icon_rect = Rect::from_center_size(rect.center(), vec2(18.0, 18.0)).translate(offset);
    view.icons.paint(ui.painter(), icon_rect, icon, tint);
    response
}

fn close_button(ui: &mut Ui, rect: Rect) -> Response {
    let response = ui.interact(rect, Id::unique("preview_close"), Sense::CLICK);
    let pressed = response.is_pointer_button_down_on();
    let offset = chrome::flat_button(ui, rect, response.hovered(), pressed);
    let cross = Rect::from_center_size(rect.center(), vec2(9.0, 9.0)).translate(offset);
    let stroke = Stroke::new(1.5, Skin::of(ui.ctx()).text);
    let painter = ui.painter();
    painter.line_segment([cross.left_top(), cross.right_bottom()], stroke);
    painter.line_segment([cross.right_top(), cross.left_bottom()], stroke);
    response
}

/// Message centré dans la zone, sur un fond lisible par-dessus le voile.
fn notice(ui: &Ui, area: Rect, text: &str) {
    let skin = Skin::of(ui.ctx());
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), skin.font.clone(), skin.field_text);
    let size = galley.size() + vec2(32.0, 20.0);
    let rect = Rect::from_center_size(area.center(), size.min(area.size()));
    chrome::field(ui, rect);
    ui.painter().galley(
        Align2::CENTER_CENTER
            .anchor_size(rect.center(), galley.size())
            .min,
        galley,
        skin.field_text,
    );
}
