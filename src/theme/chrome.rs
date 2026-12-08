//! Habillage des zones dessinées par l'application, selon le thème : reliefs
//! pour « Chicago 95 », style d'egui sinon.

use eframe::egui::{
    Button, Context, CornerRadius, Frame, LayerId, Margin, Mesh, Painter, Rect, Response,
    ScrollArea, Sense, Shape, Stroke, StrokeKind, Style, Ui, Vec2, collapsing_header,
    containers::{menu, scroll_area::ScrollAreaOutput},
    style::StyleModifier,
    vec2,
};

use super::Skin;
use super::bevel::{self, Part};
use super::icons::{Icon, Icons};
use super::scrollbar;

/// Onglets d'une boîte de dialogue : voir [`super::tabs::show`].
pub use super::tabs::show as tabs;

/// Affiche des listes déroulantes (popups) dont la ligne choisie a le texte
/// de la sélection (`selection_text`). Un thème qui fixe la couleur du texte
/// l'impose sinon partout, même sur le fond de la sélection. Les popups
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

/// Zone de défilement `salt`, selon `axes` (horizontal, vertical) : barres
/// de Windows 95 (fond tramé, curseur, boutons fléchés) en relief, celles
/// d'egui sinon. `add` règle puis affiche la zone (`show`, `show_rows`…).
pub fn scroll_area<R>(
    ui: &mut Ui,
    salt: &str,
    axes: [bool; 2],
    add: impl FnOnce(ScrollArea, &mut Ui) -> ScrollAreaOutput<R>,
) -> R {
    let area = ScrollArea::new(axes);
    if Skin::of(ui.ctx()).beveled {
        scrollbar::show(ui, salt, axes.into(), area, add)
    } else {
        add(area.id_salt(salt), ui).inner
    }
}

/// Fond d'une liste ou d'un champ de saisie.
pub fn field(ui: &Ui, rect: Rect) {
    let skin = Skin::of(ui.ctx());
    let painter = ui.painter();
    if skin.beveled {
        painter.rect_filled(rect, 0.0, skin.field);
        bevel::paint(painter, rect, Part::Field);
    } else {
        let visuals = &ui.visuals().widgets.noninteractive;
        painter.rect(
            rect,
            visuals.corner_radius,
            skin.field,
            visuals.bg_stroke,
            StrokeKind::Inside,
        );
    }
}

/// Cadre discret (aperçu, cellule de la barre d'état en « Chicago 95 »).
pub fn thin_frame(ui: &Ui, rect: Rect) {
    if Skin::of(ui.ctx()).beveled {
        bevel::paint(ui.painter(), rect, Part::Frame);
    } else {
        let visuals = &ui.visuals().widgets.noninteractive;
        ui.painter().rect_stroke(
            rect,
            visuals.corner_radius,
            visuals.bg_stroke,
            StrokeKind::Inside,
        );
    }
}

/// Cellule de la barre d'état.
pub fn status_cell(ui: &Ui, rect: Rect) {
    // egui n'encadre pas ses barres d'état.
    if Skin::of(ui.ctx()).beveled {
        bevel::paint(ui.painter(), rect, Part::Frame);
    }
}

/// Fond d'un bouton plat (barre d'outils, indicateur), visible au survol ou
/// quand il est enfoncé. Rend le décalage à donner à son contenu : enfoncé,
/// un bouton en relief « s'enfonce » d'un point.
pub fn flat_button(ui: &Ui, rect: Rect, hovered: bool, pressed: bool) -> Vec2 {
    let beveled = Skin::of(ui.ctx()).beveled;
    let offset = if pressed && beveled {
        vec2(1.0, 1.0)
    } else {
        Vec2::ZERO
    };
    if !hovered && !pressed {
        return offset;
    }
    if beveled {
        let relief = if pressed {
            Part::ToolbarPressed
        } else {
            Part::ToolbarHover
        };
        bevel::paint(ui.painter(), rect, relief);
    } else {
        let widgets = &ui.visuals().widgets;
        let visuals = if pressed {
            &widgets.active
        } else {
            &widgets.hovered
        };
        ui.painter().rect(
            rect,
            visuals.corner_radius,
            visuals.weak_bg_fill,
            visuals.bg_stroke,
            StrokeKind::Inside,
        );
    }
    offset
}

/// Bouton de la barre d'outils : comme [`flat_button`], mais un thème en
/// relief peut lui donner un fond et un relief au repos aussi
/// (`toolbar-button`, `:hover`, `:active` ; en CDE, des boutons ordinaires).
pub fn toolbar_button(ui: &Ui, rect: Rect, hovered: bool, pressed: bool) -> Vec2 {
    let skin = Skin::of(ui.ctx());
    if !skin.beveled {
        return flat_button(ui, rect, hovered, pressed);
    }
    let parts = &skin.parts;
    let style = if pressed {
        &parts.toolbar_pressed
    } else if hovered {
        &parts.toolbar_hover
    } else {
        &parts.toolbar
    };
    if let Some(fill) = style.background {
        ui.painter().rect_filled(rect, 0.0, fill);
    }
    tartan::component_bevel(ui.painter(), rect, style);
    if pressed { vec2(1.0, 1.0) } else { Vec2::ZERO }
}

/// Ligne de séparation entre deux barres, propre à « Chicago 95 ».
pub fn bar_separator(ui: &mut Ui) {
    if Skin::of(ui.ctx()).beveled {
        separator(ui);
    }
}

pub fn separator(ui: &mut Ui) {
    if Skin::of(ui.ctx()).beveled {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 2.0), Sense::empty());
        bevel::paint(ui.painter(), rect, Part::Separator);
    } else {
        ui.separator();
    }
}

/// Fond d'une rangée d'en-têtes de colonnes.
pub fn header_row(ui: &Ui, rect: Rect) {
    let skin = Skin::of(ui.ctx());
    if skin.beveled {
        ui.painter().rect_filled(rect, 0.0, skin.panel);
        bevel::paint(ui.painter(), rect, Part::Button);
    } else {
        ui.painter()
            .rect_filled(rect, 0.0, ui.visuals().faint_bg_color);
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() - 0.5,
            ui.visuals().widgets.noninteractive.bg_stroke,
        );
    }
}

/// Un en-tête de colonne cliquable.
pub fn header_cell(ui: &Ui, rect: Rect, response: &Response) {
    if Skin::of(ui.ctx()).beveled {
        let relief = if response.is_pointer_button_down_on() {
            Part::ButtonPressed
        } else {
            Part::Button
        };
        bevel::paint(ui.painter(), rect, relief);
    } else {
        if response.hovered() {
            ui.painter()
                .rect_filled(rect, 0.0, ui.visuals().widgets.hovered.weak_bg_fill);
        }
        ui.painter().vline(
            rect.right() - 0.5,
            rect.y_range().shrink(3.0),
            ui.visuals().widgets.noninteractive.bg_stroke,
        );
    }
}

/// Fond d'un élément de liste survolé (les thèmes d'egui le signalent).
pub fn hover(ui: &Ui, rect: Rect) {
    if !Skin::of(ui.ctx()).beveled {
        let visuals = &ui.visuals().widgets.hovered;
        ui.painter()
            .rect_filled(rect, visuals.corner_radius, visuals.weak_bg_fill);
    }
}

/// Fond d'un élément sélectionné.
pub fn selection(ui: &Ui, painter: &Painter, rect: Rect) {
    let skin = Skin::of(ui.ctx());
    let radius = ui.visuals().widgets.hovered.corner_radius;
    painter.rect_filled(rect, radius, skin.selection);
}

/// Commande qui ouvre ou replie une branche de l'arborescence.
pub fn tree_toggle(ui: &mut Ui, icons: &Icons, rect: Rect, expanded: bool, response: &Response) {
    let skin = Skin::of(ui.ctx());
    if skin.beveled {
        let icon = if expanded {
            Icon::TreeCollapse
        } else {
            Icon::TreeExpand
        };
        icons.paint(ui.painter(), rect, icon, eframe::egui::Color32::WHITE);
    } else {
        // Le triangle d'egui, à la place des cases [+] et [-].
        let mut marker = response.clone();
        marker.rect = rect;
        collapsing_header::paint_default_icon(ui, if expanded { 1.0 } else { 0.0 }, &marker);
    }
}

/// Marge entre le texte d'un bouton de dialogue et sa bordure, sans thème
/// qui la donne (`dialog-button { padding }`).
const BUTTON_PADDING: Vec2 = Vec2::new(14.0, 5.0);
/// Largeur minimale d'un bouton de dialogue : « OK » n'est pas un timbre.
pub const BUTTON_MIN_WIDTH: f32 = 80.0;

/// Bouton de dialogue : du jeu autour du texte (`dialog-button { padding }`,
/// sinon `BUTTON_PADDING`) ; en relief, il est bombé, et creusé quand on
/// l'enfonce.
pub fn button(ui: &mut Ui, enabled: bool, button: Button<'_>) -> Response {
    let padding = Skin::of(ui.ctx())
        .parts
        .dialog_button
        .padding
        .map_or(BUTTON_PADDING, |p| p.vec2());
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().button_padding = padding;
            ui.add_enabled(enabled, button)
        })
        .inner;
    button_bevel(ui, &response);
    response
}

/// Relief d'un bouton déjà affiché (`response`), en thème en relief.
pub fn button_bevel(ui: &Ui, response: &Response) {
    if Skin::of(ui.ctx()).beveled {
        let relief = if response.is_pointer_button_down_on() {
            Part::ButtonPressed
        } else {
            Part::Button
        };
        bevel::paint(ui.painter(), response.rect, relief);
    }
}

/// Style des menus et des listes déroulantes : celui d'egui, plus le
/// surlignage du thème (`Skin::menu_selection`) sur l'élément survolé, ouvert
/// ou choisi au clavier.
pub fn menu_style(ctx: &Context) -> StyleModifier {
    let skin = Skin::of(ctx);
    let Some((fill, text)) = skin.menu_selection else {
        return menu::menu_style.into();
    };
    let beveled = skin.beveled;
    let menu_item_padding = menu_item_padding(&skin);
    let menu_item_y = skin.parts.menu_item.padding.map(|p| p.top.max(p.bottom));
    // Fond et texte des menus (`menu`), bleu canard et blanc en CDE.
    let menu_fill = skin.parts.menu.background;
    let menu_text = skin.parts.menu.color;
    StyleModifier::new(move |style: &mut Style| {
        menu::menu_style(style);
        if let Some(fill) = menu_fill {
            style.visuals.window_fill = fill;
        }
        if let Some(color) = menu_text {
            // Raccourcis de la couleur du libellé, comme sous Motif.
            style.visuals.weak_text_color = Some(color);
            let w = &mut style.visuals.widgets;
            w.inactive.fg_stroke.color = color;
            w.noninteractive.fg_stroke.color = color;
        }
        if beveled {
            // De l'air dans le surlignage, et à gauche la colonne des cases
            // (`menu_mark`), commune à toutes les entrées.
            style.spacing.button_padding.x = menu_item_padding;
            if let Some(y) = menu_item_y {
                style.spacing.button_padding.y = y;
            }
        }
        let v = &mut style.visuals;
        // La couleur imposée du texte resterait sinon sur le surlignage ;
        // `theme::paint` la donne déjà à tous les états des widgets.
        v.override_text_color = None;
        v.selection.bg_fill = fill;
        v.selection.stroke.color = text;
        let w = &mut v.widgets;
        for widget in [&mut w.hovered, &mut w.active, &mut w.open] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = Stroke::NONE;
            widget.fg_stroke.color = text;
        }
    })
}

/// Marge intérieure gauche et droite d'une entrée de menu en relief
/// (`menu-item { padding }`), d'au moins 20 points : la case à cocher y
/// tient.
fn menu_item_padding(skin: &Skin) -> f32 {
    const MIN: f32 = 20.0;
    skin.parts
        .menu_item
        .padding
        .map_or(MIN, |p| p.left.max(MIN))
}
/// Côté de la case à cocher d'une entrée de menu.
const MENU_CHECK_SIDE: f32 = 13.0;

/// Repère d'une entrée de menu à deux états.
#[derive(Debug, Clone, Copy)]
pub enum MenuMark {
    /// Case à cocher (cochée ou non).
    Check(bool),
    /// Choix parmi plusieurs : bouton radio (actif ou non).
    Radio(bool),
}

/// Entrée de menu à deux états. En relief, elle se surligne comme les autres
/// et porte sa case (ou son bouton radio) dans sa marge de gauche, le raccourci à
/// droite ; sinon, la case ou le bouton radio d'egui.
pub fn menu_toggle(ui: &mut Ui, mark: MenuMark, label: &str, shortcut: &str) -> Response {
    if !Skin::of(ui.ctx()).beveled {
        let label = if shortcut.is_empty() {
            label.to_owned()
        } else {
            format!("{label} ({shortcut})")
        };
        return match mark {
            MenuMark::Check(checked) => ui.checkbox(&mut { checked }, label),
            MenuMark::Radio(checked) => ui.radio(checked, label),
        };
    }
    let response = ui.add(Button::new(label).shortcut_text(shortcut));
    paint_menu_mark(ui, &response, mark);
    menu_item(ui, &response);
    response
}

/// Case ou bouton radio façon Windows 98 (blancs, creusés, coche ou point
/// noir), au milieu
/// de la marge de gauche de l'entrée `response`.
fn paint_menu_mark(ui: &Ui, response: &Response, mark: MenuMark) {
    let skin = Skin::of(ui.ctx());
    let painter = ui.painter();
    let ppp = ui.pixels_per_point();
    let snap = |v: f32| (v * ppp).round() / ppp;
    let column = response.rect.left() + menu_item_padding(&skin) / 2.0;
    let center = eframe::egui::pos2(snap(column), snap(response.rect.center().y));
    match mark {
        MenuMark::Check(checked) => {
            let half = (MENU_CHECK_SIDE / 2.0).floor();
            let rect = Rect::from_min_size(center - vec2(half, half), Vec2::splat(MENU_CHECK_SIDE));
            painter.rect_filled(rect, 0.0, skin.field);
            bevel::paint(painter, rect, Part::Field);
            if checked {
                let color = if response.enabled() {
                    skin.text
                } else {
                    skin.weak_text
                };
                // Coche de 7 colonnes de 3 pixels, comme celle de Windows.
                let inner = rect.shrink(2.0);
                for (i, drop) in [2.0, 3.0, 4.0, 3.0, 2.0, 1.0, 0.0].into_iter().enumerate() {
                    let min = inner.min + vec2(1.0 + i as f32, 1.0 + drop);
                    painter.rect_filled(Rect::from_min_size(min, vec2(1.0, 3.0)), 0.0, color);
                }
            }
        }
        MenuMark::Radio(checked) => {
            let origin = center - Vec2::splat((RADIO.len() / 2) as f32);
            let color = if response.enabled() {
                skin.text
            } else {
                skin.weak_text
            };
            // Un maillage : egui efface les rectangles d'un seul point,
            // qu'il prend pour des traits.
            let mut mesh = Mesh::default();
            for (row, line) in RADIO.iter().enumerate() {
                for (col, cell) in line.bytes().enumerate() {
                    // Arêtes dans l'ombre en haut à gauche, éclairées en bas
                    // à droite, partagées par la diagonale.
                    let lit = row + col >= RADIO.len() - 1;
                    let fill = match cell {
                        b'o' if lit => skin.bevel.highlight,
                        b'o' => skin.bevel.shadow,
                        b'i' if lit => skin.bevel.light,
                        b'i' => skin.bevel.dark_shadow,
                        b'f' => skin.field,
                        b'x' if checked => color,
                        b'x' => skin.field,
                        _ => continue,
                    };
                    let min = origin + vec2(col as f32, row as f32);
                    mesh.add_colored_rect(Rect::from_min_size(min, Vec2::splat(1.0)), fill);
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

/// Écart entre un menu et ses sous-menus : collés en relief, comme dans
/// Windows 98.
pub fn submenu_gap(ctx: &Context) -> f32 {
    if Skin::of(ctx).beveled { 0.0 } else { 2.0 }
}

/// Relief autour d'un menu, d'une liste déroulante ou d'un panneau flottant
/// (zone de `ui`), à la place du contour d'egui. À appeler une fois son
/// contenu dessiné ; la zone garde la place de l'image précédente.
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
    if !ui.is_visible() || !Skin::of(ui.ctx()).beveled {
        return;
    }
    let margin = Frame::menu(ui.style()).total_margin();
    let rect = eframe::egui::emath::GuiRounding::round_ui(ui.min_rect() + margin);
    bevel::paint(&ui.ctx().layer_painter(ui.layer_id()), rect, Part::Menu);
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
    if !Skin::of(ctx).beveled {
        return;
    }
    if let Some(rect) = ctx.memory(|m| m.area_rect(layer.id)) {
        bevel::paint(&ctx.layer_painter(layer), rect, Part::Menu);
    }
}

/// Cadre et couleur du texte d'une infobulle, quand le thème en impose
/// (`Skin::tooltip`) : celle de Windows 98, jaune pâle, contour d'un point,
/// angles droits et sans ombre. `None` : le cadre d'egui.
pub fn tooltip_frame(ctx: &Context) -> Option<(Frame, eframe::egui::Color32)> {
    let skin = Skin::of(ctx);
    let (fill, text) = skin.tooltip?;
    // Contour, marges et arrondi du composant `tooltip`.
    let style = &skin.parts.tooltip;
    let (width, stroke) = style.border.unwrap_or((1.0, text));
    let frame = Frame::new()
        .fill(fill)
        .stroke(Stroke::new(width, stroke))
        .corner_radius(CornerRadius::same(style.radius.unwrap_or(0.0) as u8))
        .inner_margin(
            style
                .padding
                .map_or(Margin::symmetric(4, 2), |p| p.margin()),
        );
    Some((frame, text))
}

/// Cases à cocher et boutons radio d'une boîte de dialogue : en relief, les
/// cases sans contour des menus seraient invisibles une fois décochées ; elles
/// prennent ici le fond des champs et un contour, pour le reste de `ui`.
pub fn dialog_controls(ui: &mut Ui) {
    let skin = Skin::of(ui.ctx());
    if skin.beveled {
        let inactive = &mut ui.visuals_mut().widgets.inactive;
        inactive.bg_fill = skin.field;
        inactive.bg_stroke = Stroke::new(1.0, skin.bevel.dark_shadow);
    }
}

/// Barre de progression : à blocs en « Chicago 95 », celle d'egui sinon.
pub fn progress_bar(ui: &mut Ui, fraction: f32) {
    const BLOCK: f32 = 8.0;
    let skin = Skin::of(ui.ctx());
    if !skin.beveled {
        ui.add(eframe::egui::ProgressBar::new(fraction).desired_height(10.0));
        return;
    }
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::empty());
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, skin.panel);
    bevel::paint(painter, rect, Part::Progress);

    let inner = rect.shrink(2.0);
    let blocks = (inner.width() / (BLOCK + 2.0)).floor() as usize;
    let lit = (fraction * blocks as f32).floor() as usize;
    for i in 0..lit {
        let min = inner.left_top() + vec2(i as f32 * (BLOCK + 2.0), 0.0);
        let block = Rect::from_min_size(min, vec2(BLOCK, inner.height()));
        painter.rect_filled(block, 0.0, skin.accent);
    }
}

/// Ciel nuageux en haut à gauche de la zone d'informations, à la manière de
/// l'affichage web de Windows 98. Le SVG porte ses propres couleurs ; chaque
/// thème peut le remplacer (`icons/info-backdrop.svg`).
pub fn info_backdrop(ui: &Ui, icons: &Icons, rect: Rect) {
    // Plus large que la zone (le surplus est rogné) : le ciel descend sous le titre.
    let side = rect.width() * 1.3;
    let square = Rect::from_min_size(rect.min, vec2(side, side));
    icons.paint(ui.painter(), square, Icon::InfoBackdrop, Skin::PLAIN_TINT);
}

/// Entrée de menu survolée : relief de `menu-item:hover` (Motif : l'entrée
/// choisie passe en relief). À appeler une fois l'entrée affichée.
pub fn menu_item(ui: &Ui, response: &Response) {
    if response.hovered() && response.enabled() {
        let parts = Skin::of(ui.ctx()).parts;
        tartan::component_bevel(ui.painter(), response.rect, &parts.menu_item_hover);
    }
}

/// Bouton d'un sous-menu (`open` : son menu est ouvert) : relief de
/// l'entrée choisie, et flèche du thème (`menu-arrow`) à la place de celle
/// d'egui s'il en décrit une.
pub fn submenu_button(ui: &Ui, response: &Response, open: bool) {
    let skin = Skin::of(ui.ctx());
    let parts = &skin.parts;
    let selected = open || (response.hovered() && response.enabled());
    if selected {
        tartan::component_bevel(ui.painter(), response.rect, &parts.menu_item_hover);
    }
    if parts.menu_arrow == tartan::ComponentStyle::default() {
        return;
    }
    let side = 11.0;
    let rect = response.rect;
    let arrow = Rect::from_center_size(
        eframe::egui::pos2(rect.right() - 6.0 - side / 2.0, rect.center().y),
        Vec2::splat(side),
    );
    let fill = match skin.menu_selection {
        Some((fill, _)) if selected => fill,
        _ => parts.menu.background.unwrap_or(skin.panel),
    };
    ui.painter().rect_filled(arrow.expand(2.0), 0.0, fill);
    tartan::arrow(
        ui.painter(),
        arrow,
        tartan::Direction::Right,
        &parts.menu_arrow,
        fill,
        skin.text,
    );
}

/// Menu de la barre ouvert : relief de `menu-bar-item:open`.
pub fn menu_bar_item(ui: &Ui, response: &Response, open: bool) {
    if open {
        let parts = Skin::of(ui.ctx()).parts;
        tartan::component_bevel(ui.painter(), response.rect, &parts.menu_bar_item_open);
    }
}
