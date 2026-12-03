//! Arborescence de gauche, avec pointillés et cases [+]/[-].
//!
//! Plusieurs racines, les unes sous les autres : le dossier personnel (ou
//! tout le système), puis les emplacements à part, comme la corbeille. Les
//! médias amovibles (CD, disquette, clé USB) viendront s'ajouter à
//! [`places`].

use eframe::egui::{Align, Align2, Id, Painter, PointerButton, Pos2, Rect, Sense, Ui, pos2, vec2};

use std::path::PathBuf;

use super::drag_drop::Drag;
use super::{UiState, View, commands, drag_drop, git_status, widgets};
use crate::fs::trash_bin;
use crate::fs::tree::TreeNode;
use crate::model::action::Action;
use crate::theme::icons::Icon;
use crate::theme::{Skin, chrome};

const ROW: f32 = 18.0;
const INDENT: f32 = 18.0;

pub fn show(ui: &mut Ui, view: &View<'_>, state: &mut UiState, actions: &mut Vec<Action>) {
    let scroll = state.scroll_tree_to_current;
    widgets::sunken_view(ui, ui.available_size(), |ui| {
        chrome::scroll_area(ui, "tree_scroll", [true, true], |area, ui| {
            area.auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if state.drag.is_some() {
                    drag_drop::autoscroll(ui);
                }
                let mut tree = TreeUi {
                    view,
                    state: &mut *state,
                    actions,
                    scroll,
                    guides: Vec::new(),
                };
                tree.node(ui, view.tree, true);
                for place in places() {
                    tree.place(ui, &place);
                }
            })
        });
    });
    state.scroll_tree_to_current = false;
    // Pointeur reparti : le délai d'ouverture recommencera à zéro.
    if state.spring.as_ref().map(|(path, _)| path) != state.drop_target.as_ref() {
        state.spring = None;
    }
}

/// Racine à part, au même niveau que celle de l'arborescence : un seul
/// élément, qu'on ouvre sans le déplier.
struct Place {
    path: PathBuf,
    label: &'static str,
    icon: Icon,
    kind: PlaceKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PlaceKind {
    Trash,
}

/// Les racines à part, dans l'ordre d'affichage.
fn places() -> Vec<Place> {
    trash_bin::files_dir()
        .map(|path| Place {
            path,
            label: "Corbeille",
            icon: Icon::Trash,
            kind: PlaceKind::Trash,
        })
        .into_iter()
        .collect()
}

struct TreeUi<'a, 'v> {
    view: &'a View<'v>,
    state: &'a mut UiState,
    actions: &'a mut Vec<Action>,
    scroll: bool,
    /// Pour chaque niveau parent : la ligne verticale continue-t-elle ?
    guides: Vec<bool>,
}

impl TreeUi<'_, '_> {
    fn node(&mut self, ui: &mut Ui, node: &TreeNode, is_last: bool) {
        self.row(ui, node, is_last);
        if !node.expanded {
            return;
        }
        let current = &self.view.directory.path;
        let show_hidden = self.view.settings.show_hidden;
        // Un dossier caché reste affiché s'il mène au dossier courant (sauf
        // la corbeille, qui a son entrée à part).
        let leads_here =
            |c: &TreeNode| current.starts_with(&c.path) && !trash_bin::contains(current);
        let children: Vec<&TreeNode> = node
            .children
            .iter()
            .flatten()
            .filter(|c| show_hidden || !c.hidden || leads_here(c))
            .collect();

        self.guides.push(!is_last);
        for (i, child) in children.iter().enumerate() {
            self.node(ui, child, i + 1 == children.len());
        }
        // Dossier lent (montage réseau) : on dit qu'on le lit.
        if children.is_empty() && node.loading {
            self.loading_row(ui);
        }
        self.guides.pop();
    }

    /// Ligne d'une racine à part (corbeille…). On y dépose pour la mettre à
    /// la corbeille ; elle ne se glisse pas.
    fn place(&mut self, ui: &mut Ui, place: &Place) {
        let text_width = widgets::text_width(ui, place.label);
        let rect = allocate_row(ui, 44.0 + text_width);
        let response = ui.interact(rect, Id::unique(("tree_place", &place.path)), Sense::CLICK);
        let current = &self.view.directory.path;
        let selected = match place.kind {
            PlaceKind::Trash => trash_bin::contains(current),
        };
        if selected && self.scroll {
            ui.scroll_to_rect(rect.expand2(vec2(0.0, 2.0 * ROW)), None::<Align>);
        }
        let targeted = drag_drop::offer(ui, self.state, rect, &place.path);

        if ui.is_rect_visible(rect) {
            let icon_rect =
                Rect::from_min_size(pos2(rect.left() + 20.0, rect.top() + 1.0), vec2(16.0, 16.0));
            self.view
                .icons
                .paint(ui.painter(), icon_rect, place.icon, Skin::PLAIN_TINT);
            let name = Label {
                left: icon_rect.right() + 4.0,
                text: place.label,
                width: text_width,
            };
            name.paint(ui, rect, response.hovered(), selected || targeted);
        }

        if response.clicked() {
            self.state.tree_focus = None;
            self.actions.push(Action::Navigate(place.path.clone()));
        }
        let actions = &mut *self.actions;
        widgets::context_menu(&response, |ui| {
            ui.set_min_width(commands::MENU_WIDTH);
            let open = Action::Navigate(place.path.clone());
            commands::item(ui, actions, true, "Ouvrir", None, open);
            match place.kind {
                PlaceKind::Trash => {
                    ui.separator();
                    commands::empty_trash(ui, actions);
                }
            }
        });
    }

    fn loading_row(&self, ui: &mut Ui) {
        let skin = Skin::of(ui.ctx());
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::empty());
        let left = rect.left() + self.guides.len() as f32 * INDENT + 22.0;
        ui.painter().text(
            pos2(left, rect.center().y),
            Align2::LEFT_CENTER,
            "Lecture…",
            skin.font.clone(),
            skin.weak_text,
        );
    }

    fn row(&mut self, ui: &mut Ui, node: &TreeNode, is_last: bool) {
        let depth = self.guides.len();
        let is_root = depth == 0;
        // Racine : tout le système, ou le dossier personnel.
        let whole_system = node.path.parent().is_none();
        let label = match (is_root, whole_system) {
            (true, true) => "Poste de travail",
            (true, false) => "Dossier personnel",
            (false, _) => node.name.as_str(),
        };
        let skin = Skin::of(ui.ctx());
        let text_width = widgets::text_width(ui, label);

        // Dépôt : badge sur le dossier. Dans le dépôt affiché : pastille.
        let repository = (!is_root)
            .then(|| self.view.git.badge(&node.path))
            .flatten();
        let marked = self.view.marker.and_then(|m| m.path(&node.path));
        let badge_space = if repository.is_some() {
            git_status::ROW_BADGE_SHIFT
        } else {
            0.0
        };
        let mark_space = marked.map_or(0.0, |_| git_status::MARK_SPACE);
        let width = depth as f32 * INDENT + 44.0 + text_width + badge_space + mark_space;
        let rect = allocate_row(ui, width);
        // Identifiant lié au chemin : le menu contextuel suit son dossier.
        let id = Id::unique(("tree_row", &node.path));
        let response = ui.interact(rect, id, Sense::CLICK | Sense::DRAG);
        let selected = self.view.directory.path == node.path;
        if selected && self.scroll {
            // Montre le dossier courant avec un peu de contexte autour.
            let target = Rect::from_min_max(
                pos2(rect.left() + depth as f32 * INDENT, rect.top() - 3.0 * ROW),
                pos2(
                    rect.left() + depth as f32 * INDENT + 80.0,
                    rect.bottom() + 8.0 * ROW,
                ),
            );
            ui.scroll_to_rect(target, None::<Align>);
        }

        let targeted = drag_drop::offer(ui, self.state, rect, &node.path);

        let expandable = node.is_expandable(self.view.settings.show_hidden)
            || (node.expanded && node.children.as_ref().is_some_and(|c| !c.is_empty()));
        // Centre de la colonne qui porte la case [+]/[-].
        let column = |level: usize| rect.left() + 9.0 + level as f32 * INDENT;
        let toggle = Rect::from_center_size(pos2(column(depth), rect.center().y), vec2(11.0, 11.0));

        if ui.is_rect_visible(rect) {
            let x = column(depth);
            let y = rect.center().y;
            // Les pointillés sont propres à « Chicago 95 ».
            if skin.beveled {
                let painter = ui.painter();
                for (level, continues) in self.guides.iter().enumerate().skip(1) {
                    if *continues {
                        let x = column(level);
                        dotted(painter, pos2(x, rect.top()), pos2(x, rect.bottom()), &skin);
                    }
                }
                if !is_root {
                    let bottom = if is_last { y } else { rect.bottom() };
                    dotted(painter, pos2(x, rect.top()), pos2(x, bottom), &skin);
                    dotted(painter, pos2(x, y), pos2(x + 11.0, y), &skin);
                }
            }

            let icon_rect = Rect::from_min_size(pos2(x + 11.0, rect.top() + 1.0), vec2(16.0, 16.0));
            let after_icon = icon_rect.right() + 4.0 + badge_space;
            let icon = if is_root && whole_system {
                Icon::Computer
            } else if is_root {
                Icon::Home
            } else if selected {
                Icon::FolderOpen
            } else {
                Icon::Folder
            };
            let tint = if self.view.cut.contains(&node.path) {
                skin.cut_tint(Skin::PLAIN_TINT)
            } else {
                Skin::PLAIN_TINT
            };
            self.view.icons.paint(ui.painter(), icon_rect, icon, tint);
            if let Some(changed) = repository {
                git_status::row_badge(ui, self.view, icon_rect, changed);
            }
            if let Some(mark) = marked {
                git_status::mark(ui, pos2(after_icon + 4.0, y), mark);
            }
            let name = Label {
                left: after_icon + mark_space,
                text: label,
                width: text_width,
            };
            name.paint(ui, rect, response.hovered(), selected || targeted);

            if expandable {
                chrome::tree_toggle(ui, self.view.icons, toggle, node.expanded, &response);
            }
        }

        // Survol prolongé pendant un glisser : le nœud s'ouvre.
        if targeted && expandable && !node.expanded {
            let now = ui.input(|i| i.time);
            match &self.state.spring {
                Some((path, since)) if *path == node.path => {
                    if now - since > 0.8 {
                        self.actions.push(Action::ExpandNode(node.path.clone()));
                        self.state.spring = None;
                    }
                }
                _ => self.state.spring = Some((node.path.clone(), now)),
            }
        }

        let on_toggle = expandable
            && response
                .interact_pointer_pos()
                .is_some_and(|p| toggle.expand(3.0).contains(p));
        if response.clicked() {
            if on_toggle {
                self.actions.push(Action::ToggleNode(node.path.clone()));
            } else {
                self.state.tree_focus = Some(node.path.clone());
                self.actions.push(Action::Navigate(node.path.clone()));
            }
        }
        if response.double_clicked() && expandable && !on_toggle {
            self.actions.push(Action::ToggleNode(node.path.clone()));
        }

        if response.drag_started_by(PointerButton::Primary) && !is_root {
            self.state.drag = Some(Drag::internal(vec![node.path.clone()]));
        }
        let (view, actions) = (self.view, &mut *self.actions);
        widgets::context_menu(&response, |ui| {
            let items = commands::removable(&node.path);
            // Entrée ouvre la sélection de la liste, pas ce nœud : pas de raccourci.
            let target = commands::MenuTarget {
                open: (Action::Navigate(node.path.clone()), None),
                preview: None,
                edit: false,
                items: &items,
                new_in: &node.path,
                paste_in: &node.path,
            };
            commands::context_menu(ui, view, actions, target);
        });
    }
}

/// Réserve une ligne, au moins aussi large que la zone.
fn allocate_row(ui: &mut Ui, width: f32) -> Rect {
    let size = vec2(width.max(ui.available_width()), ROW);
    ui.allocate_exact_size(size, Sense::empty()).0
}

/// Nom d'une ligne, après son icône.
struct Label<'a> {
    left: f32,
    text: &'a str,
    width: f32,
}

impl Label<'_> {
    /// Surligné quand la ligne est sélectionnée ou visée par un dépôt ; fond
    /// de survol sinon.
    fn paint(&self, ui: &Ui, row: Rect, hovered: bool, highlighted: bool) {
        let highlight = widgets::label_highlight(self.left, row, self.width);
        if hovered && !highlighted {
            chrome::hover(ui, highlight);
        }
        let color = widgets::selection_colors(ui, highlight, highlighted);
        ui.painter().text(
            pos2(self.left, row.center().y),
            Align2::LEFT_CENTER,
            self.text,
            Skin::of(ui.ctx()).font,
            color,
        );
    }
}

/// Ligne pointillée horizontale ou verticale.
fn dotted(painter: &Painter, from: Pos2, to: Pos2, skin: &Skin) {
    let length = (to - from).length();
    let direction = (to - from).normalized();
    let mut offset = 0.0;
    while offset < length {
        let dot = Rect::from_min_size(from + direction * offset, vec2(1.0, 1.0));
        painter.rect_filled(dot, 0.0, skin.weak_text);
        offset += 2.0;
    }
}
