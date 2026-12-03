//! Fenêtre « Nouveau favori » / « Modifier ce favori », ouverte sous l'étoile
//! de la barre d'adresse, comme celle de Firefox : le nom, le dossier où le
//! ranger (liste des racines et des dossiers récents, ou arborescence
//! complète avec « Nouveau dossier »), puis Annuler (ou Supprimer) et
//! Enregistrer. Un clic en dehors enregistre ; Échap annule.

use std::collections::HashSet;
use std::path::PathBuf;

use eframe::egui::{
    Align, Align2, Area, Button, ComboBox, Context, Event, Frame, Grid, Id, Key, Layout, Order,
    Popup, Rect, Response, Sense, Ui, pos2, vec2,
};

use super::{ICON, View, shorten};
use crate::model::action::Action;
use crate::model::bookmarks::{Bookmarks, Folder, ItemId, Root};
use crate::theme::icons::Icon;
use crate::theme::{Skin, chrome};
use crate::ui::widgets::Hint;
use crate::ui::{UiState, widgets};

const WIDTH: f32 = 330.0;
const TREE_HEIGHT: f32 = 160.0;
const ROW: f32 = 18.0;
const INDENT: f32 = 16.0;
/// Au-delà, un nom de dossier est coupé dans la liste.
const FOLDER_CHARS: usize = 40;

/// État de la fenêtre, d'une image à l'autre.
pub struct Panel {
    path: PathBuf,
    /// Favori modifié ; absent pour un nouveau favori.
    existing: Option<ItemId>,
    /// Favoris qui pointent déjà vers ce dossier (bouton « Supprimer »).
    count: usize,
    name: String,
    /// Nom donné si le champ est vidé.
    default_name: String,
    folder: ItemId,
    /// Arborescence des dossiers affichée (« Choisir… »).
    choosing: bool,
    expanded: HashSet<ItemId>,
    /// Nom du dossier en cours de création, et s'il reste à donner le
    /// clavier à son champ.
    new_folder: Option<(String, bool)>,
    /// À la première image : champ actif, texte sélectionné.
    focus: bool,
    /// Second clic sur l'étoile : enregistrer et fermer.
    pub close: bool,
}

impl Panel {
    /// Fenêtre pour `path` : modifie le premier favori qui y mène, ou en
    /// prépare un nouveau dans le dernier dossier choisi.
    pub fn new(path: PathBuf, bookmarks: &Bookmarks, default_name: String) -> Self {
        let found = bookmarks.find(&path);
        let (existing, name, folder) = match found.first() {
            Some(first) => (Some(first.id), first.name.clone(), first.folder),
            None => (None, default_name.clone(), bookmarks.last_folder()),
        };
        Self {
            path,
            existing,
            count: found.len(),
            name,
            default_name,
            folder,
            choosing: false,
            expanded: HashSet::new(),
            new_folder: None,
            focus: true,
            close: false,
        }
    }

    /// Le dossier demandé par « Nouveau dossier » existe : il est choisi.
    pub fn folder_created(&mut self, parent: ItemId, id: ItemId) {
        self.expanded.insert(parent);
        self.folder = id;
    }

    fn reveal(&mut self, bookmarks: &Bookmarks) {
        self.expanded.extend(bookmarks.ancestors(self.folder));
    }
}

enum Outcome {
    Save,
    Cancel,
    Remove,
}

pub fn show(ctx: &Context, view: &View<'_>, state: &mut UiState, actions: &mut Vec<Action>) {
    let star = state.star_rect;
    let Some(panel) = &mut state.bookmark_panel else {
        return;
    };
    // Avant de dessiner : la liste des dossiers ouverte à l'image précédente
    // reçoit le clic, ce n'est pas un clic en dehors.
    let popup_open = Popup::is_any_open(ctx);
    let anchor = star.map_or_else(|| ctx.content_rect().right_top(), |r| r.right_bottom());
    let area = Area::new(Id::unique("bookmark_panel"))
        .order(Order::Foreground)
        .pivot(Align2::RIGHT_TOP)
        .fixed_pos(anchor + vec2(2.0, 4.0))
        .constrain(true)
        .show(ctx, |ui| {
            let inner = Frame::popup(ui.style())
                .show(ui, |ui| contents(ui, view, panel, actions))
                .inner;
            chrome::popup_bevel(ui.ctx(), ui.layer_id());
            inner
        });

    let mut outcome = area.inner;
    let rect = area.response.rect;
    let (escape, outside) = ctx.input(|i| {
        // D'après les événements : un clic bref (appui et relâchement dans
        // la même image) n'a plus de `press_origin`.
        let outside = i.events.iter().any(|e| {
            matches!(e, Event::PointerButton { pos, pressed: true, .. }
                if !rect.contains(*pos) && !star.is_some_and(|s| s.expand(2.0).contains(*pos)))
        });
        (i.key_pressed(Key::Escape), outside)
    });
    if outcome.is_none() && !popup_open {
        if escape {
            outcome = Some(Outcome::Cancel);
        } else if outside || panel.close {
            outcome = Some(Outcome::Save);
        }
    }
    let Some(outcome) = outcome else { return };
    match outcome {
        Outcome::Save => {
            let name = panel.name.trim();
            let name = if name.is_empty() {
                panel.default_name.clone()
            } else {
                name.to_owned()
            };
            actions.push(Action::SaveBookmark {
                id: panel.existing,
                path: panel.path.clone(),
                name,
                folder: panel.folder,
            });
        }
        Outcome::Remove => actions.push(Action::RemoveBookmarks(panel.path.clone())),
        Outcome::Cancel => {}
    }
    state.bookmark_panel = None;
}

fn contents(
    ui: &mut Ui,
    view: &View<'_>,
    panel: &mut Panel,
    actions: &mut Vec<Action>,
) -> Option<Outcome> {
    ui.set_width(WIDTH);
    let title = if panel.existing.is_some() {
        "Modifier ce favori"
    } else {
        "Nouveau favori"
    };
    ui.vertical_centered(|ui| ui.strong(title));
    ui.separator();

    let mut enter = false;
    Grid::new(Id::unique("bookmark_panel_grid"))
        .num_columns(2)
        .spacing(vec2(8.0, 6.0))
        .show(ui, |ui| {
            ui.label("Nom");
            enter |= name_field(ui, panel);
            ui.end_row();
            ui.label("Dossier");
            folder_choice(ui, view, panel);
            ui.end_row();
        });

    if panel.choosing {
        ui.add_space(4.0);
        tree(ui, view, panel);
        ui.add_space(4.0);
        new_folder(ui, panel, actions);
    }

    ui.separator();
    // Hauteur d'une ligne : `with_layout` prendrait toute celle de la
    // fenêtre, dont egui garde la taille d'une image à l'autre.
    let row = vec2(ui.available_width(), ui.spacing().interact_size.y);
    let (save, other) = ui
        .allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
            let save = widgets::dialog_button(ui, "Enregistrer").clicked();
            let other = if panel.existing.is_some() {
                let label = match panel.count {
                    0 | 1 => "Supprimer le favori".to_owned(),
                    n => format!("Supprimer {n} favoris"),
                };
                widgets::dialog_button(ui, label)
                    .clicked()
                    .then_some(Outcome::Remove)
            } else {
                widgets::dialog_button(ui, "Annuler")
                    .clicked()
                    .then_some(Outcome::Cancel)
            };
            (save, other)
        })
        .inner;
    other.or((save || enter).then_some(Outcome::Save))
}

/// Champ du nom, actif et sélectionné à l'ouverture. Retourne `true` si
/// Entrée y a été pressée.
fn name_field(ui: &mut Ui, panel: &mut Panel) -> bool {
    let response = widgets::text_field(ui, &mut panel.name, f32::INFINITY, &mut panel.focus);
    response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
}

/// Liste des dossiers (racines, récents, « Choisir… ») et bouton qui
/// affiche l'arborescence.
fn folder_choice(ui: &mut Ui, view: &View<'_>, panel: &mut Panel) {
    let bookmarks = view.bookmarks;
    ui.horizontal(|ui| {
        let toggle_width = 22.0;
        let width = ui.available_width() - toggle_width - ui.spacing().item_spacing.x;
        let selected = bookmarks
            .folder(panel.folder)
            .map_or_else(String::new, |f| shorten(&f.name, FOLDER_CHARS));
        let mut choose = false;
        let style = chrome::menu_style(ui.ctx());
        let combo = chrome::with_selection_text(ui, |ui| {
            ComboBox::from_id_salt("bookmark_folder")
                .width(width)
                .selected_text(selected)
                .popup_style(style)
                .show_ui(ui, |ui| {
                    for root in Root::ALL {
                        choice(ui, view, panel, bookmarks.root(root));
                    }
                    let mut recent = bookmarks.recent().peekable();
                    if recent.peek().is_some() {
                        ui.separator();
                    }
                    for folder in recent {
                        choice(ui, view, panel, folder);
                    }
                    ui.separator();
                    choose = ui.selectable_label(false, "Choisir…").clicked();
                    chrome::popup_bevel(ui.ctx(), ui.layer_id());
                })
        });
        chrome::button_bevel(ui, &combo.response);
        let button = Button::new("").min_size(vec2(toggle_width, ui.spacing().interact_size.y));
        // Collé à la liste déroulante et de sa hauteur : sans la marge des
        // boutons de dialogue.
        let response = ui.add(button);
        chrome::button_bevel(ui, &response);
        arrow(ui, &response, panel.choosing);
        let response = response.hint(if panel.choosing {
            "Masquer les dossiers"
        } else {
            "Afficher tous les dossiers"
        });
        if response.clicked() {
            panel.choosing = !panel.choosing;
        }
        if choose {
            panel.choosing = true;
        }
        if (choose || response.clicked()) && panel.choosing {
            panel.reveal(bookmarks);
        }
    });
}

/// Une ligne de la liste des dossiers.
fn choice(ui: &mut Ui, view: &View<'_>, panel: &mut Panel, folder: &Folder) {
    let label = shorten(&folder.name, FOLDER_CHARS);
    let selected = panel.folder == folder.id;
    let button = match view.icons.image(ui.ctx(), Icon::BookmarkFolder, ICON) {
        Some(image) => Button::selectable(selected, (image, label)),
        None => Button::selectable(selected, label),
    };
    if ui.add(button).clicked() {
        panel.folder = folder.id;
    }
}

/// Flèche du bouton qui affiche ou masque l'arborescence.
fn arrow(ui: &Ui, response: &Response, up: bool) {
    let (tip, base) = if up { (-2.5, 2.0) } else { (2.5, -2.0) };
    let color = Skin::of(ui.ctx()).text;
    widgets::triangle(ui, response.rect.center(), 4.0, base, tip, color);
}

/// Arborescence de tous les dossiers de favoris.
fn tree(ui: &mut Ui, view: &View<'_>, panel: &mut Panel) {
    let size = vec2(ui.available_width(), TREE_HEIGHT);
    widgets::sunken_view(ui, size, |ui| {
        chrome::scroll_area(ui, "bookmark_folders", [false, true], |area, ui| {
            area.auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for root in view.bookmarks.roots() {
                    row(ui, view, panel, root, 0);
                }
            })
        });
    });
}

fn row(ui: &mut Ui, view: &View<'_>, panel: &mut Panel, folder: &Folder, depth: usize) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::CLICK);
    let left = rect.left() + 2.0 + depth as f32 * INDENT;
    let expanded = panel.expanded.contains(&folder.id);

    let mut toggled = false;
    if folder.folders().next().is_some() {
        let toggle = Rect::from_center_size(pos2(left + 6.0, rect.center().y), vec2(11.0, 11.0));
        let response = ui.interact(
            toggle.expand(2.0),
            Id::unique(("bookmark_toggle", folder.id)),
            Sense::CLICK,
        );
        chrome::tree_toggle(ui, view.icons, toggle, expanded, &response);
        toggled = response.clicked();
    }

    let icon = Rect::from_min_size(pos2(left + 14.0, rect.center().y - 8.0), vec2(16.0, 16.0));
    view.icons
        .paint(ui.painter(), icon, Icon::BookmarkFolder, Skin::PLAIN_TINT);
    let label = shorten(&folder.name, FOLDER_CHARS);
    let text_width = widgets::text_width(ui, &label);
    let text_rect = Rect::from_min_max(
        pos2(icon.right() + 2.0, rect.top()),
        pos2(
            (icon.right() + text_width + 6.0).min(rect.right()),
            rect.bottom(),
        ),
    );
    let color = widgets::selection_colors(ui, text_rect, panel.folder == folder.id);
    widgets::elided_text(
        ui,
        pos2(text_rect.left() + 2.0, rect.center().y),
        text_rect.width() - 2.0,
        &label,
        color,
    );

    if toggled || response.double_clicked() {
        if expanded {
            panel.expanded.remove(&folder.id);
        } else {
            panel.expanded.insert(folder.id);
        }
    } else if response.clicked() {
        panel.folder = folder.id;
    }
    if panel.expanded.contains(&folder.id) {
        for sub in folder.folders() {
            row(ui, view, panel, sub, depth + 1);
        }
    }
}

/// « Nouveau dossier » : un champ pour son nom, créé dans le dossier choisi.
fn new_folder(ui: &mut Ui, panel: &mut Panel, actions: &mut Vec<Action>) {
    let Some((name, focus)) = &mut panel.new_folder else {
        if widgets::dialog_button(ui, "Nouveau dossier").clicked() {
            panel.new_folder = Some(("Nouveau dossier".to_owned(), true));
        }
        return;
    };
    let mut create = false;
    let mut cancel = false;
    ui.horizontal(|ui| {
        let buttons = 2.0 * 70.0;
        let width = ui.available_width() - buttons;
        let response = widgets::text_field(ui, name, width, focus);
        if response.lost_focus() {
            let (enter, escape) =
                ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
            create |= enter;
            cancel |= escape;
        }
        create |= widgets::dialog_button(ui, "Créer").clicked();
        cancel |= widgets::dialog_button(ui, "Annuler").clicked();
    });
    // Entrée et Échap servent à ce champ, pas à la fenêtre.
    if create || cancel {
        ui.input_mut(|i| {
            i.consume_key(eframe::egui::Modifiers::NONE, Key::Enter);
            i.consume_key(eframe::egui::Modifiers::NONE, Key::Escape);
        });
    }
    if create && !name.trim().is_empty() {
        actions.push(Action::CreateBookmarkFolder {
            parent: panel.folder,
            name: name.trim().to_owned(),
        });
    }
    if create || cancel {
        panel.new_folder = None;
    }
}
