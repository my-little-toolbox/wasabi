//! Habillage des zones dessinées par l'application, à la manière de Windows
//! 95/98 : cadres, boutons, menus, barres. Les mesures viennent de
//! [`metrics`], les couleurs de [`Skin`], les reliefs de [`bevel`].

use eframe::egui::{
    Button, Color32, Context, Frame, LayerId, Mesh, Painter, Pos2, Rect, Response, Role,
    ScrollArea, Sense, Shape, Stroke, Style, Ui, Vec2, WidgetInfo,
    containers::{menu, scroll_area::ScrollAreaOutput},
    emath::GuiRounding,
    pos2,
    style::StyleModifier,
    vec2,
};

use super::bevel::{self, Bevel};
use super::icons::{Icon, Icons};
use super::{Skin, metrics, scrollbar};
use crate::model::palette::Palette;

/// Onglets d'une boîte de dialogue : voir [`super::tabs::show`].
pub use super::tabs::show as tabs;

/// Affiche des listes déroulantes (popups) dont la ligne choisie a le texte
/// de la sélection (`selection_text`). La couleur imposée du texte
/// (`theme::paint`) resterait sinon partout, même sur le fond de la sélection. Les popups
/// prennent le style global : il est modifié le temps de `add`, puis rendu.
/// Le texte ordinaire ne change pas : `theme::paint` donne déjà cette couleur
/// à tous les états des widgets.
pub fn with_selection_text<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let ctx = ui.ctx().clone();
    let saved = ctx.global_style();
    if saved.visuals.override_text_color.is_none() {
        return add(ui);
    }
    ctx.global_style_mut(|style| style.visuals.override_text_color = None);
    let result = add(ui);
    ctx.set_global_style(saved);
    result
}

/// Zone de défilement `salt`, selon `axes` (horizontal, vertical), avec les
/// barres de [`scrollbar`]. `add` règle puis affiche la zone (`show`,
/// `show_rows`…).
pub fn scroll_area<R>(
    ui: &mut Ui,
    salt: &str,
    axes: [bool; 2],
    add: impl FnOnce(ScrollArea, &mut Ui) -> ScrollAreaOutput<R>,
) -> R {
    scrollbar::show(ui, salt, axes.into(), ScrollArea::new(axes), add)
}

/// Fond et cadre en creux d'une liste ou d'un champ de saisie.
pub fn field(ui: &Ui, rect: Rect) {
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, Skin::of(ui.ctx()).field);
    bevel::paint(painter, rect, Bevel::Sunken);
}

/// Creux d'un champ de saisie déjà affiché dans `rect`, par-dessus le
/// contour d'egui (qui change au survol et avec le clavier).
pub fn field_bevel(ui: &Ui, rect: Rect) {
    bevel::paint(ui.painter(), rect, Bevel::Sunken);
}

/// Couleurs du texte posé sur un champ ou une liste, pour le reste de `ui`.
pub fn field_text(ui: &mut Ui) {
    let skin = Skin::of(ui.ctx());
    let v = ui.visuals_mut();
    v.override_text_color = Some(skin.field_text);
    v.weak_text_color = Some(skin.weak_field_text);
    let w = &mut v.widgets;
    // `active` donne aussi la couleur du texte en gras (`strong`).
    for widget in [&mut w.noninteractive, &mut w.inactive, &mut w.active] {
        widget.fg_stroke.color = skin.field_text;
    }
}

/// Cadre discret : aperçu, cellule de la barre d'état.
pub fn thin_frame(ui: &Ui, rect: Rect) {
    bevel::paint(ui.painter(), rect, Bevel::ThinSunken);
}

/// Relief d'un bouton plat (barre d'outils, indicateur), visible au survol
/// ou quand il est enfoncé. Rend le décalage à donner à son contenu :
/// enfoncé, il « s'enfonce » d'un point.
pub fn flat_button(ui: &Ui, rect: Rect, hovered: bool, pressed: bool) -> Vec2 {
    if pressed {
        bevel::paint(ui.painter(), rect, Bevel::ThinSunken);
        return vec2(1.0, 1.0);
    }
    if hovered {
        bevel::paint(ui.painter(), rect, Bevel::ThinRaised);
    }
    Vec2::ZERO
}

/// Ligne de séparation horizontale, gravée.
pub fn separator(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 2.0), Sense::empty());
    bevel::paint(ui.painter(), rect, Bevel::ThinSunken);
}

/// Fond d'une rangée d'en-têtes de colonnes.
pub fn header_row(ui: &Ui, rect: Rect) {
    ui.painter()
        .rect_filled(rect, 0.0, Skin::of(ui.ctx()).panel);
    bevel::paint(ui.painter(), rect, Bevel::Raised);
}

/// Fond d'un élément sélectionné.
pub fn selection(ui: &Ui, painter: &Painter, rect: Rect) {
    painter.rect_filled(rect, 0.0, Skin::of(ui.ctx()).selection);
}

/// Case [+] ou [-] qui ouvre ou replie une branche de l'arborescence.
pub fn tree_toggle(ui: &Ui, icons: &Icons, rect: Rect, expanded: bool) {
    let icon = if expanded {
        Icon::TreeCollapse
    } else {
        Icon::TreeExpand
    };
    icons.paint(ui.painter(), rect, icon, Skin::PLAIN_TINT);
}

/// Bouton de boîte de dialogue.
pub fn button(ui: &mut Ui, enabled: bool, button: Button<'_>) -> Response {
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().button_padding = metrics::DIALOG_BUTTON_PADDING;
            ui.add_enabled(enabled, button)
        })
        .inner;
    button_bevel(ui, &response);
    response
}

/// Relief d'un bouton déjà affiché (`response`), creusé quand on l'enfonce.
pub fn button_bevel(ui: &Ui, response: &Response) {
    let relief = if response.is_pointer_button_down_on() {
        Bevel::Sunken
    } else {
        Bevel::Raised
    };
    bevel::paint(ui.painter(), response.rect, relief);
}

/// Style des menus et des listes déroulantes : l'élément survolé, ouvert ou
/// choisi au clavier prend les couleurs de la sélection.
pub fn menu_style(ctx: &Context) -> StyleModifier {
    let skin = Skin::of(ctx);
    StyleModifier::new(move |style: &mut Style| {
        menu::menu_style(style);
        // De l'air dans le surlignage, et à gauche la colonne des cases
        // (`paint_menu_mark`), commune à toutes les entrées.
        style.spacing.button_padding = metrics::MENU_ITEM_PADDING;
        let v = &mut style.visuals;
        // La couleur imposée du texte resterait sinon sur le surlignage ;
        // `theme::paint` la donne déjà à tous les états des widgets.
        v.override_text_color = None;
        let w = &mut v.widgets;
        for widget in [&mut w.hovered, &mut w.active, &mut w.open] {
            widget.bg_fill = skin.selection;
            widget.weak_bg_fill = skin.selection;
            widget.bg_stroke = Stroke::NONE;
            widget.fg_stroke.color = skin.selection_text;
        }
    })
}

/// Repère d'une entrée de menu ou d'un choix de boîte de dialogue à deux
/// états.
#[derive(Debug, Clone, Copy)]
pub enum ToggleMark {
    /// Case à cocher (cochée ou non).
    Check(bool),
    /// Choix parmi plusieurs : bouton radio (actif ou non).
    Radio(bool),
}

/// Entrée de menu à deux états : surlignée comme les autres, sa case (ou son
/// bouton radio) dans sa marge de gauche, le raccourci à droite.
pub fn menu_toggle(ui: &mut Ui, mark: ToggleMark, label: &str, shortcut: &str) -> Response {
    let response = ui.add(Button::new(label).shortcut_text(shortcut));
    paint_menu_mark(ui, &response, mark);
    response
}

/// Case ou bouton radio au milieu de la marge de gauche de l'entrée de menu
/// `response`.
fn paint_menu_mark(ui: &Ui, response: &Response, mark: ToggleMark) {
    let column = response.rect.left() + metrics::MENU_ITEM_PADDING.x / 2.0;
    let center = pos2(column, response.rect.center().y);
    let fill = Skin::of(ui.ctx()).field;
    paint_mark(ui, center, mark, fill, response.enabled());
}

/// Case ou bouton radio façon Windows 98 (creusés, coche ou point sombre),
/// de fond `fill`, autour de `center`.
fn paint_mark(ui: &Ui, center: Pos2, mark: ToggleMark, fill: Color32, enabled: bool) {
    let skin = Skin::of(ui.ctx());
    let painter = ui.painter();
    let ppp = ui.pixels_per_point();
    let snap = |v: f32| (v * ppp).round() / ppp;
    let center = pos2(snap(center.x), snap(center.y));
    let color = if enabled {
        skin.field_text
    } else {
        skin.weak_field_text
    };
    match mark {
        ToggleMark::Check(checked) => {
            let half = (metrics::TOGGLE_MARK / 2.0).floor();
            let rect =
                Rect::from_min_size(center - vec2(half, half), Vec2::splat(metrics::TOGGLE_MARK));
            painter.rect_filled(rect, 0.0, fill);
            bevel::paint(painter, rect, Bevel::Sunken);
            if checked {
                // Coche de 7 colonnes de 3 pixels, comme celle de Windows.
                let inner = rect.shrink(2.0);
                for (i, drop) in [2.0, 3.0, 4.0, 3.0, 2.0, 1.0, 0.0].into_iter().enumerate() {
                    let min = inner.min + vec2(1.0 + i as f32, 1.0 + drop);
                    painter.rect_filled(Rect::from_min_size(min, vec2(1.0, 3.0)), 0.0, color);
                }
            }
        }
        ToggleMark::Radio(checked) => {
            let origin = center - Vec2::splat((RADIO.len() / 2) as f32);
            // Un maillage : egui efface les rectangles d'un seul point,
            // qu'il prend pour des traits.
            let mut mesh = Mesh::default();
            for (row, line) in RADIO.iter().enumerate() {
                for (col, cell) in line.bytes().enumerate() {
                    // Arêtes dans l'ombre en haut à gauche, éclairées en bas
                    // à droite, partagées par la diagonale.
                    let lit = row + col >= RADIO.len() - 1;
                    let cell_fill = match cell {
                        b'o' if lit => skin.bevel.highlight,
                        b'o' => skin.bevel.shadow,
                        b'i' if lit => skin.bevel.light,
                        b'i' => skin.bevel.dark_shadow,
                        b'f' => fill,
                        b'x' if checked => color,
                        b'x' => fill,
                        _ => continue,
                    };
                    let min = origin + vec2(col as f32, row as f32);
                    mesh.add_colored_rect(Rect::from_min_size(min, Vec2::splat(1.0)), cell_fill);
                }
            }
            painter.add(Shape::mesh(mesh));
        }
    }
}

/// Bouton radio de Windows 98, au pixel : `o` arête extérieure, `i` arête
/// intérieure, `f` fond, `x` point du choix actif.
const RADIO: [&str; 12] = [
    "....oooo....",
    "..ooiiiioo..",
    ".oiiffffiio.",
    ".oiffffffio.",
    "oifffxxfffio",
    "oiffxxxxffio",
    "oiffxxxxffio",
    "oifffxxfffio",
    ".oiffffffio.",
    ".oiiffffiio.",
    "..ooiiiioo..",
    "....oooo....",
];

/// Relief autour d'une liste déroulante ou d'un panneau flottant (zone de
/// `ui`), à la place du contour d'egui. À appeler une fois son contenu
/// dessiné ; la zone garde la place de l'image précédente.
///
/// Rien pendant la passe de mesure d'egui (première image d'un menu, encore
/// invisible et pas à sa place) : le relief apparaîtrait seul, une fraction
/// de seconde, avant le menu.
pub fn popup_bevel(ui: &Ui) {
    if ui.is_visible() {
        paint_popup_bevel(ui.ctx(), ui.layer_id());
    }
}

/// Relief d'un menu (ou sous-menu) dont `ui` est le contenu, dans le cadre
/// `Frame::menu` d'egui. Son rectangle est celui de l'image en cours, et non
/// celui de l'image précédente comme pour [`popup_bevel`] : un sous-menu qui
/// s'ouvre vers la gauche (près du bord droit) n'est à sa place qu'à la
/// deuxième image ; son relief était dessiné une image à l'ancienne
/// position, par-dessus le menu parent.
pub fn menu_bevel(ui: &Ui) {
    if ui.is_visible() {
        let margin = Frame::menu(ui.style()).total_margin();
        let rect = (ui.min_rect() + margin).round_ui();
        bevel::paint(&ui.ctx().layer_painter(ui.layer_id()), rect, Bevel::Raised);
    }
}

/// [`popup_bevel`] d'une zone `layer` ouverte par egui hors de notre `Ui`
/// (liste de l'autocomplétion). Une fenêtre surgissante d'egui fait sa passe
/// de mesure à l'image où elle s'ouvre : rien tant qu'elle n'était pas
/// visible à l'image précédente.
pub fn popup_layer_bevel(ctx: &Context, layer: LayerId) {
    if ctx.memory(|m| m.areas().visible_last_frame(&layer)) {
        paint_popup_bevel(ctx, layer);
    }
}

fn paint_popup_bevel(ctx: &Context, layer: LayerId) {
    if let Some(rect) = ctx.memory(|m| m.area_rect(layer.id)) {
        bevel::paint(&ctx.layer_painter(layer), rect, Bevel::Raised);
    }
}

/// Cadre et couleur du texte d'une infobulle : fond uni, contour d'un point.
pub fn tooltip_frame(ctx: &Context) -> (Frame, Color32) {
    let skin = Skin::of(ctx);
    let frame = Frame::new()
        .fill(skin.tooltip)
        .stroke(Stroke::new(1.0, skin.tooltip_text))
        .inner_margin(metrics::TOOLTIP_PADDING);
    (frame, skin.tooltip_text)
}

/// Case à cocher ou bouton radio d'une boîte de dialogue, suivi de `label`.
/// Son fond devient celui de la fenêtre quand on le presse ou qu'il est
/// désactivé ; un contour pointillé montre qu'il a le clavier.
pub fn dialog_toggle(ui: &mut Ui, mark: ToggleMark, label: &str) -> Response {
    let skin = Skin::of(ui.ctx());
    let color = ui.visuals().text_color();
    let text_left = metrics::TOGGLE_MARK + metrics::TOGGLE_GAP;
    let wrap = (ui.available_width() - text_left).max(0.0);
    let galley = ui
        .painter()
        .layout(label.to_owned(), skin.font.clone(), color, wrap);
    let size = if label.is_empty() {
        Vec2::splat(metrics::TOGGLE_MARK)
    } else {
        galley.size() + vec2(text_left + 2.0, 0.0)
    };
    let size = size.max(vec2(0.0, ui.spacing().interact_size.y));
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let (role, on) = match mark {
        ToggleMark::Check(on) => (Role::CheckBox, on),
        ToggleMark::Radio(on) => (Role::RadioButton, on),
    };
    response.widget_info(|| WidgetInfo::selected(role, response.enabled(), on, label));

    let center = pos2(rect.left() + metrics::TOGGLE_MARK / 2.0, rect.center().y);
    let pressed = response.is_pointer_button_down_on();
    let fill = if pressed || !response.enabled() {
        skin.panel
    } else {
        skin.field
    };
    paint_mark(ui, center, mark, fill, response.enabled());
    let text = pos2(
        rect.left() + text_left,
        rect.center().y - galley.size().y / 2.0,
    );
    let focus = if label.is_empty() {
        rect
    } else {
        Rect::from_min_size(text, galley.size()).expand2(vec2(2.0, 0.0))
    };
    ui.painter().galley(text, galley, color);
    if response.has_focus() {
        let stroke = Stroke::new(1.0, skin.weak_text);
        let r = focus.shrink(0.5);
        let corners = [
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
            r.left_top(),
        ];
        ui.painter()
            .extend(Shape::dashed_line(&corners, stroke, 1.0, 1.0));
    }
    response
}

/// Case à cocher de boîte de dialogue, qui change `checked`.
pub fn check_box(ui: &mut Ui, checked: &mut bool, label: &str) -> Response {
    let mut response = dialog_toggle(ui, ToggleMark::Check(*checked), label);
    if response.clicked() {
        *checked = !*checked;
        response.mark_changed();
    }
    response
}

/// Bouton radio de boîte de dialogue, qui donne `choice` à `value`.
pub fn radio_value<T: PartialEq>(ui: &mut Ui, value: &mut T, choice: T, label: &str) -> Response {
    let mut response = dialog_toggle(ui, ToggleMark::Radio(*value == choice), label);
    if response.clicked() && *value != choice {
        *value = choice;
        response.mark_changed();
    }
    response
}

/// Barre de progression à blocs.
pub fn progress_bar(ui: &mut Ui, fraction: f32) {
    const STEP: f32 = metrics::PROGRESS_BLOCK + metrics::PROGRESS_GAP;
    let skin = Skin::of(ui.ctx());
    let size = vec2(ui.available_width(), metrics::PROGRESS_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, Sense::empty());
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, skin.panel);
    bevel::paint(painter, rect, Bevel::ThinSunken);

    let inner = rect.shrink(2.0);
    let blocks = (inner.width() / STEP).floor();
    let lit = (fraction * blocks).floor() as usize;
    for i in 0..lit {
        let min = inner.left_top() + vec2(i as f32 * STEP, 0.0);
        let block = Rect::from_min_size(min, vec2(metrics::PROGRESS_BLOCK, inner.height()));
        painter.rect_filled(block, 0.0, skin.selection);
    }
}

/// Ciel nuageux en haut à gauche de la zone d'informations, à la manière de
/// l'affichage web de Windows 98 ; de nuit avec une palette sombre.
pub fn info_backdrop(ui: &Ui, icons: &Icons, rect: Rect) {
    let icon = if Skin::of(ui.ctx()).dark {
        Icon::InfoBackdropNight
    } else {
        Icon::InfoBackdrop
    };
    // Plus large que la zone (le surplus est rogné) : le ciel descend sous le titre.
    let side = rect.width() * 1.3;
    let square = Rect::from_min_size(rect.min, vec2(side, side));
    icons.paint(ui.painter(), square, icon, Skin::PLAIN_TINT);
}

/// Échantillon d'un jeu de couleurs : une fenêtre miniature dans `rect`, sa
/// sélection en bandeau sur le fond des listes.
pub fn palette_sample(painter: &Painter, rect: Rect, palette: &Palette) {
    let skin = Skin::new(palette);
    painter.rect_filled(rect, 0.0, skin.panel);
    bevel::paint_with(painter, rect, Bevel::Raised, skin.bevel);
    let list = rect.shrink(3.0);
    painter.rect_filled(list, 0.0, skin.field);
    let band = list.with_max_y(list.top() + (list.height() / 2.0).floor());
    painter.rect_filled(band, 0.0, skin.selection);
}
