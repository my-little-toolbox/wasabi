use eframe::egui::{
    Align, Align2, CompletionPopup, CompletionQuery, Event, Id, InputState, Key, LayerId, Layout,
    PopupKind, Rect, RectAlign, Sense, Suggestion, TextEdit, Ui, vec2,
};

use super::shortcut::Shortcut;
use super::{UiState, View};
use crate::fs::completion;
use crate::model::action::Action;
use crate::theme::icons::Icon;
use crate::theme::{Skin, chrome};
use crate::ui::widgets::Hint;

/// Hauteur du champ d'adresse (et de la ligne).
const FIELD_HEIGHT: f32 = 22.0;

pub fn show(ui: &mut Ui, view: &View<'_>, state: &mut UiState, actions: &mut Vec<Action>) {
    let beveled = Skin::of(ui.ctx()).beveled;
    // En relief, l'étiquette se centre sur toute la hauteur du champ dessiné
    // (egui la centrerait sur une ligne moins haute, donc trop haut). `ui`
    // est propre au panneau de la barre d'adresse.
    if beveled {
        ui.spacing_mut().interact_size.y = FIELD_HEIGHT;
    }
    ui.horizontal(|ui| {
        ui.label("Adresse");

        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), FIELD_HEIGHT), Sense::empty());
        // « Chicago 95 » : l'icône est dans le champ. Sinon, devant le champ
        // de saisie d'egui.
        if beveled {
            chrome::field(ui, rect);
        }

        let icon_rect = Rect::from_min_size(rect.min + vec2(4.0, 3.0), vec2(16.0, 16.0));
        let icon = if view.directory.path.parent().is_none() {
            Icon::Computer
        } else {
            Icon::FolderOpen
        };
        view.icons
            .paint(ui.painter(), icon_rect, icon, Skin::PLAIN_TINT);

        let star = star(ui, view, state, actions, rect);

        let mut field = if beveled {
            // Toute la hauteur du cadre : le texte se centre comme l'étiquette.
            rect.shrink2(vec2(2.0, 0.0))
        } else {
            rect.shrink(2.0)
        };
        field.min.x = icon_rect.right() + 4.0;
        field.max.x = star.left() - 4.0;
        let mut child = ui.new_child(
            eframe::egui::UiBuilder::new()
                .max_rect(field)
                .layout(Layout::left_to_right(Align::Center)),
        );
        // Tab ne quitte jamais le champ : il sert à compléter.
        let mut input = TextEdit::singleline(&mut state.address)
            .desired_width(field.width())
            .lock_focus(true);
        if beveled {
            // Sans cadre, egui n'a plus de marge et pose le texte en haut :
            // on le centre sur toute la hauteur.
            input = input
                .frame(eframe::egui::Frame::NONE)
                .min_size(vec2(0.0, field.height()))
                .align(Align2::LEFT_CENTER);
        }

        // Entrée prend la proposition en surbrillance (comme Tab) puis y va,
        // si on l'a choisie aux flèches ou si ce qui est tapé n'existe pas.
        // Sinon, Entrée va à ce qui est tapé.
        let completion = &mut state.address_completion;
        let (arrows, enter) = child.input(|i| {
            (
                pressed(i, Key::ArrowUp) || pressed(i, Key::ArrowDown),
                pressed(i, Key::Enter),
            )
        });
        if completion.open && arrows {
            completion.picked = true;
        }
        let take_pick = enter && completion.open && (completion.picked || !completion.typed_exists);
        if take_pick {
            child.input_mut(|i| {
                for event in &mut i.events {
                    if let Event::Key {
                        key, pressed: true, ..
                    } = event
                        && *key == Key::Enter
                    {
                        *key = Key::Tab;
                    }
                }
            });
        }

        let current = view.directory.path.display().to_string();
        let mut typed_exists = true;
        let id = child.make_persistent_id("address");
        let popup = CompletionPopup::new(id)
            .word_boundary(|c| c == '/')
            .accept_keys([Key::Tab])
            .align(RectAlign::BOTTOM_START)
            .max_height(400.0);
        let show = |ui: &mut Ui| {
            popup.show(ui, input, |query| {
                suggest(view, query, &current, &mut typed_exists)
            })
        };
        // La liste ne s'ouvre que si le champ a le clavier.
        let output = if child.memory(|m| m.has_focus(id)) {
            chrome::with_selection_text(&mut child, show)
        } else {
            show(&mut child)
        };
        if output.is_open {
            let layer = LayerId::new(PopupKind::Popup.order(), id.with("completion_popup"));
            chrome::popup_layer_bevel(child.ctx(), layer);
        }
        let response = output.text_edit.response.response;

        let completion = &mut state.address_completion;
        if response.changed() || !output.is_open {
            completion.picked = false;
        }
        completion.open = output.is_open;
        completion.typed_exists = typed_exists;

        if take_pick && output.accepted.is_some() {
            completion.picked = false;
            response.surrender_focus();
            actions.push(Action::GoToAddress(state.address.clone()));
        } else if response.lost_focus() {
            if child.input(|i| i.key_pressed(Key::Enter)) {
                actions.push(Action::GoToAddress(state.address.clone()));
            } else {
                // Saisie abandonnée : on réaffiche le chemin réel.
                state.address = current;
            }
        }
    });
}

/// Étoile au bout du champ : ajoute le dossier affiché aux favoris, ou
/// modifie son favori (étoile pleine). Retourne sa place.
fn star(
    ui: &mut Ui,
    view: &View<'_>,
    state: &mut UiState,
    actions: &mut Vec<Action>,
    field: Rect,
) -> Rect {
    let rect = Rect::from_center_size(
        eframe::egui::pos2(field.right() - 13.0, field.center().y),
        vec2(20.0, 20.0),
    );
    // Sans cadre, même en relief : il déborderait sur celui du champ.
    let response = ui
        .interact(rect, Id::unique("bookmark_star"), Sense::CLICK)
        .on_hover_cursor(eframe::egui::CursorIcon::PointingHand);
    let skin = Skin::of(ui.ctx());
    let bookmarked = view.bookmarks.is_bookmarked(&view.directory.path);
    let (icon, tint) = if bookmarked {
        (Icon::StarFilled, Skin::PLAIN_TINT)
    } else {
        (Icon::Star, skin.text)
    };
    let icon_rect = Rect::from_center_size(rect.center(), vec2(16.0, 16.0));
    view.icons.paint(ui.painter(), icon_rect, icon, tint);
    let what = if bookmarked {
        "Modifier ce favori"
    } else {
        "Ajouter ce dossier aux favoris"
    };
    let response = response.hint(format!("{what} ({})", Shortcut::Bookmark.label()));
    if response.clicked() {
        match &mut state.bookmark_panel {
            // Second clic : comme dans Firefox, la fenêtre se ferme et
            // enregistre.
            Some(panel) => panel.close = true,
            None => actions.push(Action::BookmarkCurrent),
        }
    }
    state.star_rect = Some(rect);
    rect
}

/// État de l'autocomplétion, d'une image à l'autre.
#[derive(Default)]
pub struct Completion {
    /// La liste des propositions est ouverte.
    open: bool,
    /// Une proposition a été choisie aux flèches.
    picked: bool,
    /// Le dernier segment tapé est le nom d'un élément réel (ou vide).
    typed_exists: bool,
}

/// Touche pressée sans modificateur.
fn pressed(input: &InputState, key: Key) -> bool {
    input.events.iter().any(|e| {
        matches!(e, Event::Key { key: k, pressed: true, modifiers, .. }
            if *k == key && modifiers.is_none())
    })
}

/// Éléments du dossier tapé qui commencent comme le dernier segment. Rien
/// tant que la barre montre le dossier affiché : la liste ne s'ouvre qu'en
/// modifiant l'adresse.
/// `typed_exists` : le dernier segment est-il le nom d'un élément réel ?
fn suggest(
    view: &View<'_>,
    query: &CompletionQuery<'_>,
    current: &str,
    typed_exists: &mut bool,
) -> Vec<Suggestion> {
    if query.text == current {
        return Vec::new();
    }
    let dir_part: String = query.text.chars().take(query.word_range.start.0).collect();
    let folder = completion::folder(&dir_part, &view.directory.path);
    let found = view
        .completions
        .get(folder, query.word, view.settings.show_hidden);
    *typed_exists = query.word.is_empty() || found.iter().any(|c| c.name == query.word);
    found
        .iter()
        // Déjà tapé en entier : rien à ajouter.
        .filter(|c| c.insert() != query.word)
        .map(|c| Suggestion::new(c.insert()))
        .collect()
}
