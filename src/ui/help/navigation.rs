//! Onglets de gauche de l'aide : Sommaire (livres et rubriques), Index (titres
//! de toutes les pages) et Rechercher (texte intégral).

use eframe::egui::{Align2, Id, Rect, Response, Sense, TextEdit, Ui, pos2, vec2};

use super::{HelpState, Location};
use crate::help::markdown::Target;
use crate::help::{self, HOME, search};
use crate::theme::icons::{Icon, Icons};
use crate::theme::{Skin, chrome};
use crate::ui::{View, widgets};

const TABS: [&str; 3] = ["Sommaire", "Index", "Rechercher"];
const ROW: f32 = 20.0;
const INDENT: f32 = 18.0;
const ICON: f32 = 16.0;

pub fn show(ui: &mut Ui, view: &View<'_>, help: &mut HelpState, clicked: &mut Option<Target>) {
    let mut tab = help.tab;
    chrome::tabs(ui, "help_tabs", &TABS, &mut tab, |ui, tab| match tab {
        0 => contents(ui, view, help, clicked),
        1 => index(ui, help, clicked),
        _ => find(ui, help, clicked),
    });
    help.tab = tab;
}

/// Lien vers une page du manuel.
fn target(page: &str, anchor: Option<&str>) -> Target {
    Target::Page {
        page: page.to_owned(),
        anchor: anchor.map(str::to_owned),
    }
}

/// Liste dans un cadre creux, qui prend la place restante.
fn list(ui: &mut Ui, salt: &str, add: impl FnOnce(&mut Ui)) {
    let size = ui.available_size();
    widgets::sunken_view(ui, size, |ui| {
        chrome::scroll_area(ui, salt, [true, true], |area, ui| {
            area.auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                add(ui);
            })
        });
    });
}

/// Ligne d'une liste : icône éventuelle, texte, puis texte secondaire.
fn row(
    ui: &mut Ui,
    icon: Option<(&Icons, Icon)>,
    indent: f32,
    text: &str,
    detail: Option<&str>,
    selected: bool,
) -> Response {
    let skin = Skin::of(ui.ctx());
    let text_width = widgets::text_width(ui, text);
    let detail = detail.map(|d| format!("  — {d}"));
    let detail_width = detail
        .as_deref()
        .map_or(0.0, |d| widgets::text_width(ui, d));
    let left = 4.0 + indent + icon.map_or(0.0, |_| ICON + 4.0);
    let width = left + text_width + detail_width + 6.0;
    let (rect, response) =
        ui.allocate_exact_size(vec2(width.max(ui.available_width()), ROW), Sense::CLICK);
    if !ui.is_rect_visible(rect) {
        return response;
    }
    if let Some((icons, icon)) = icon {
        let icon_rect = Rect::from_min_size(
            pos2(rect.left() + 4.0 + indent, rect.center().y - ICON / 2.0),
            vec2(ICON, ICON),
        );
        icons.paint(ui.painter(), icon_rect, icon, Skin::PLAIN_TINT);
    }
    let highlight = widgets::label_highlight(rect.left() + left, rect, text_width);
    if response.hovered() && !selected {
        chrome::hover(ui, highlight);
    }
    let color = widgets::selection_colors(ui, highlight, selected);
    let y = rect.center().y;
    let painter = ui.painter();
    painter.text(
        pos2(rect.left() + left, y),
        Align2::LEFT_CENTER,
        text,
        skin.font.clone(),
        color,
    );
    if let Some(detail) = detail {
        painter.text(
            pos2(rect.left() + left + text_width, y),
            Align2::LEFT_CENTER,
            detail,
            skin.font,
            skin.weak_text,
        );
    }
    response
}

/// Sommaire : l'accueil, puis un livre par chapitre, qui s'ouvre sur ses
/// rubriques.
fn contents(ui: &mut Ui, view: &View<'_>, help: &mut HelpState, clicked: &mut Option<Target>) {
    let manual = help::manual();
    let here = help.location.clone();
    let is_here =
        |page: &str, anchor: Option<&str>| here.page == page && here.anchor.as_deref() == anchor;
    list(ui, "help_contents", |ui| {
        let home_title = manual.page(HOME).map_or("Manuel", |p| p.title.as_str());
        if row(
            ui,
            Some((view.icons, Icon::HelpPage)),
            0.0,
            home_title,
            None,
            is_here(HOME, None),
        )
        .clicked()
        {
            *clicked = Some(target(HOME, None));
        }
        for chapter in &manual.chapters {
            let open = help.expanded.contains(chapter.page);
            let icon = if open {
                Icon::HelpBookOpen
            } else {
                Icon::HelpBook
            };
            let response = row(
                ui,
                Some((view.icons, icon)),
                0.0,
                &chapter.title,
                None,
                is_here(chapter.page, None),
            );
            if response.clicked() {
                // Un clic sur le livre de la page affichée le referme.
                if open && here.page == chapter.page {
                    help.expanded.remove(chapter.page);
                } else {
                    help.expanded.insert(chapter.page.to_owned());
                    *clicked = Some(target(chapter.page, None));
                }
            }
            if !open {
                continue;
            }
            for (title, anchor) in &chapter.topics {
                if row(
                    ui,
                    Some((view.icons, Icon::HelpPage)),
                    INDENT,
                    title,
                    None,
                    is_here(chapter.page, Some(anchor)),
                )
                .clicked()
                {
                    *clicked = Some(target(chapter.page, Some(anchor)));
                }
            }
        }
    });
}

/// Champ de saisie de toute la largeur, sous son libellé.
fn query(ui: &mut Ui, id: &str, label: &str, text: &mut String) -> Response {
    ui.label(label);
    let response = ui.add(
        TextEdit::singleline(text)
            .id(Id::unique(id))
            .desired_width(ui.available_width()),
    );
    ui.add_space(6.0);
    response
}

/// Index : titres de toutes les pages, filtrés par la saisie.
fn index(ui: &mut Ui, help: &mut HelpState, clicked: &mut Option<Target>) {
    query(
        ui,
        "help_index_query",
        "Tapez le mot-clé à rechercher :",
        &mut help.index_query,
    );
    let entries = search::filter_index(&help::manual().index, &help.index_query);
    let here = &help.location;
    list(ui, "help_index", |ui| {
        for (i, entry) in entries.iter().enumerate() {
            // Même terme dans plusieurs chapitres : le chapitre le distingue.
            let twin = |j: Option<usize>| {
                j.and_then(|j| entries.get(j))
                    .is_some_and(|other| search::fold(&other.term) == search::fold(&entry.term))
            };
            let detail = (twin(i.checked_sub(1)) || twin(Some(i + 1)))
                .then(|| search::strip_number(&entry.context));
            let selected = here.page == entry.page && here.anchor == entry.anchor;
            if row(ui, None, 0.0, &entry.term, detail, selected).clicked() {
                *clicked = Some(target(entry.page, entry.anchor.as_deref()));
            }
        }
        if entries.is_empty() {
            ui.weak("Aucune entrée.");
        }
    });
}

/// Rechercher : rubriques qui contiennent tous les mots tapés.
fn find(ui: &mut Ui, help: &mut HelpState, clicked: &mut Option<Target>) {
    query(
        ui,
        "help_search_query",
        "Tapez le ou les mots à rechercher :",
        &mut help.search_query,
    );
    if help.searched != help.search_query {
        help.searched = help.search_query.clone();
        help.hits = help::manual().search(&help.search_query);
    }
    if !help.search_query.trim().is_empty() {
        let count = help.hits.len();
        ui.label(match count {
            0 => "Aucune rubrique trouvée.".to_owned(),
            1 => "1 rubrique trouvée :".to_owned(),
            n => format!("{n} rubriques trouvées :"),
        });
        ui.add_space(4.0);
    }
    let here = &help.location;
    list(ui, "help_hits", |ui| {
        for hit in &help.hits {
            let location = Location {
                page: hit.page.to_owned(),
                anchor: Some(hit.anchor.clone()),
            };
            let detail = (hit.title != hit.page_title).then_some(hit.page_title.as_str());
            if row(ui, None, 0.0, &hit.title, detail, *here == location).clicked() {
                *clicked = Some(target(hit.page, Some(&hit.anchor)));
            }
        }
    });
}
