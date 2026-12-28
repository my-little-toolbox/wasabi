//! Petits éléments réutilisés par plusieurs zones.

use std::ops::RangeInclusive;

use eframe::egui::{
    Align2, Button, Color32, Context, DragValue, Frame, IntoAtoms, Label, Popup,
    PopupCloseBehavior, Pos2, Rect, Response, Sense, Shape, Stroke, TextEdit, TextFormat,
    TextWrapMode, Tooltip, Ui, UiKind, UiStackInfo, Vec2, WidgetText,
    containers::menu::{MenuConfig, SubMenuButton},
    emath::Numeric,
    pos2,
    text::{CCursor, CCursorRange, LayoutJob, TextWrapping},
    text_edit::TextEditOutput,
    vec2,
};

use super::View;
use crate::fs::entry::FileEntry;
use crate::theme::icons::Icon;
use crate::theme::{Skin, chrome, folder, metrics};
use crate::thumbnail::{Thumbnail, ThumbnailSize};

/// Cadre de liste de taille `size`.
pub fn sunken_view(ui: &mut Ui, size: Vec2, add_contents: impl FnOnce(&mut Ui)) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::empty());
    chrome::field(ui, rect);

    let inner = rect.shrink(2.0);
    let mut child = ui.new_child(eframe::egui::UiBuilder::new().max_rect(inner));
    child.shrink_clip_rect(inner);
    chrome::field_text(&mut child);
    add_contents(&mut child);
}

/// Texte sur une ligne, tronqué avec « … ».
pub fn elided_text(ui: &Ui, left_center: Pos2, width: f32, text: &str, color: Color32) {
    let font = Skin::of(ui.ctx()).font;
    let mut job = LayoutJob::single_section(text.to_owned(), TextFormat::simple(font, color));
    job.wrap = TextWrapping::truncate_at_width(width.max(0.0));
    let galley = ui.painter().layout_job(job);
    let pos = left_center - vec2(0.0, galley.size().y / 2.0);
    ui.painter().galley(pos, galley, color);
}

/// Éditeur d'une ligne dans la couleur des champs, sans relief : pour la
/// barre d'adresse, qui dessine son cadre elle-même. Ailleurs, [`line_edit`].
pub fn bare_line_edit<'t>(ui: &Ui, text: &'t mut String) -> TextEdit<'t> {
    TextEdit::singleline(text).text_color(Skin::of(ui.ctx()).field_text)
}

/// Champ de saisie d'une ligne, en creux comme ceux de Windows 98 ;
/// `configure` règle l'éditeur (largeur, texte d'exemple…). Tout champ de
/// saisie passe par ici (test `every_field_is_sunken`).
pub fn line_edit<'t>(
    ui: &mut Ui,
    text: &'t mut String,
    configure: impl FnOnce(TextEdit<'t>) -> TextEdit<'t>,
) -> TextEditOutput {
    ui.scope(|ui| {
        chrome::field_text(ui);
        let frame = Frame::new()
            .fill(Skin::of(ui.ctx()).field)
            .inner_margin(metrics::FIELD_PADDING);
        let output = configure(bare_line_edit(ui, text).frame(frame)).show(ui);
        chrome::field_bevel(ui, output.response.rect);
        output
    })
    .inner
}

/// Champ numérique en creux : se saisit, ou se règle en glissant dessus.
pub fn number_field<N: Numeric>(ui: &mut Ui, value: &mut N, range: RangeInclusive<N>) -> Response {
    ui.scope(|ui| {
        chrome::field_text(ui);
        let field = Skin::of(ui.ctx()).field;
        let w = &mut ui.visuals_mut().widgets;
        // Au repos, egui le dessine comme un bouton.
        for widget in [&mut w.inactive, &mut w.hovered, &mut w.active] {
            widget.weak_bg_fill = field;
            widget.bg_stroke = Stroke::NONE;
        }
        let spacing = ui.spacing_mut();
        spacing.button_padding = metrics::FIELD_PADDING.left_top();
        spacing.interact_size = vec2(metrics::NUMBER_WIDTH, metrics::ADDRESS_HEIGHT);
        let response = ui.add(DragValue::new(value).range(range));
        chrome::field_bevel(ui, response.rect);
        response
    })
    .inner
}

/// Champ de saisie d'une ligne. Quand `select_all` est levé, il le baisse,
/// prend le clavier et sélectionne tout le texte (première image d'une saisie).
pub fn text_field(ui: &mut Ui, text: &mut String, width: f32, select_all: &mut bool) -> Response {
    let mut select = std::mem::take(select_all).then(|| 0..text.chars().count());
    text_field_selecting(ui, text, width, &mut select)
}

/// Champ de saisie d'une ligne. Si `select` est donné, il prend le clavier
/// et ces caractères sont choisis (une seule fois : `select` est vidé).
pub fn text_field_selecting(
    ui: &mut Ui,
    text: &mut String,
    width: f32,
    select: &mut Option<std::ops::Range<usize>>,
) -> Response {
    let mut output = line_edit(ui, text, |edit| edit.desired_width(width));
    if let Some(range) = select.take() {
        output.response.request_focus();
        let chosen = CCursorRange::two(CCursor::new(range.start), CCursor::new(range.end));
        output.state.cursor.set_char_range(Some(chosen));
        output.state.store(ui.ctx(), output.response.id);
    }
    output.response.response
}

/// Largeur d'un texte sur une ligne, dans la police de l'interface.
pub fn text_width(ui: &Ui, text: &str) -> f32 {
    let skin = Skin::of(ui.ctx());
    ui.painter()
        .layout_no_wrap(text.to_owned(), skin.font, skin.text)
        .size()
        .x
}

/// Fond d'un nom sélectionné ou survolé, large de `text_width`, commençant en
/// `text_left` dans la ligne `row`.
pub fn label_highlight(text_left: f32, row: Rect, text_width: f32) -> Rect {
    Rect::from_min_size(
        pos2(text_left - 2.0, row.top() + 1.0),
        vec2(text_width + 4.0, row.height() - 2.0),
    )
}

/// Couleur du texte et fond d'un élément sélectionnable d'une liste.
pub fn selection_colors(ui: &Ui, rect: Rect, selected: bool) -> Color32 {
    let skin = Skin::of(ui.ctx());
    if selected {
        chrome::selection(ui, ui.painter(), rect);
        skin.selection_text
    } else {
        skin.field_text
    }
}

/// À partir de cette taille, les dossiers montrent les images qu'ils contiennent.
const MIN_ILLUSTRATED_FOLDER: f32 = 32.0;

/// Image d'un élément dans le carré `rect` : miniature d'une image, dossier
/// (illustré par sa couverture ou ses images), sinon icône du type.
pub fn entry_picture(ui: &Ui, view: &View<'_>, entry: &FileEntry, rect: Rect, tint: Color32) {
    let painter = ui.painter();
    // Un élément coupé est estompé.
    let tint = if view.cut.contains(&entry.path) {
        Skin::of(ui.ctx()).cut_tint(tint)
    } else {
        tint
    };
    // En vue « Détails », le dossier reste une simple icône de 16 points.
    let thumbnail = if entry.is_dir() && rect.width() < MIN_ILLUSTRATED_FOLDER {
        Thumbnail::Unsupported
    } else {
        let size = ThumbnailSize::for_pixels(rect.width() * ui.pixels_per_point());
        view.thumbnails.get(entry, size)
    };

    match thumbnail {
        Thumbnail::Folder(images) => folder::paint(painter, view.icons, rect, &images, tint),
        Thumbnail::Ready { texture, .. } => {
            let target = fit(texture.size_vec2(), rect);
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            painter.image(texture.id(), target, uv, tint);
        }
        _ => view
            .icons
            .paint(painter, rect, Icon::for_entry(entry), tint),
    }
}

/// Centre une image dans `bounds` en gardant ses proportions, sans l'agrandir.
pub fn fit(natural: Vec2, bounds: Rect) -> Rect {
    let scale = (bounds.width() / natural.x)
        .min(bounds.height() / natural.y)
        .min(1.0);
    Rect::from_center_size(bounds.center(), natural * scale)
}

/// Texte centré dans un rectangle.
pub fn centered_text(ui: &Ui, rect: Rect, text: &str, color: Color32) {
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        Skin::of(ui.ctx()).font,
        color,
    );
}

/// Bouton de dialogue (voir `chrome::button`).
pub fn dialog_button<'a>(ui: &mut Ui, label: impl IntoAtoms<'a>) -> Response {
    dialog_button_enabled(ui, true, label)
}

pub fn dialog_button_enabled<'a>(
    ui: &mut Ui,
    enabled: bool,
    label: impl IntoAtoms<'a>,
) -> Response {
    let button = Button::new(label).min_size(vec2(metrics::DIALOG_BUTTON_MIN_WIDTH, 0.0));
    chrome::button(ui, enabled, button)
}

/// Réglage commun des menus : ils ne se ferment que sur un clic à
/// l'extérieur. Chaque entrée les ferme elle-même (`ui.close()`) ; un clic sur
/// leur barre de défilement ne doit pas les fermer.
/// Ils prennent aussi le style de `chrome::menu_style`, que leurs
/// sous-menus héritent.
pub fn menu_config(ctx: &Context) -> MenuConfig {
    MenuConfig::new()
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .style(chrome::menu_style(ctx))
        .submenu_gap(metrics::SUBMENU_GAP)
}

/// Menu ouvert hors de la barre des menus, réglé comme ceux de la barre.
fn menu_popup(popup: Popup<'_>, ctx: &Context, add: impl FnOnce(&mut Ui)) {
    let config = menu_config(ctx);
    popup
        .close_behavior(config.close_behavior)
        .style(config.style.clone())
        .info(UiStackInfo::new(UiKind::Menu).with_tag_value(MenuConfig::MENU_CONFIG_TAG, config))
        .show(|ui| menu_body(ui, add));
}

/// Menu de la barre des menus (ou sous-menu « Trier par ») : la barre est
/// créée avec [`menu_config`].
pub fn menu_button(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.menu_button(label, |ui| menu_body(ui, add));
}

/// Menu du clic droit sur `response`.
pub fn context_menu(response: &Response, add: impl FnOnce(&mut Ui)) {
    menu_popup(Popup::context_menu(response), &response.ctx, add);
}

/// Menu déroulant ouvert par le bouton `response`.
pub fn popup_menu(response: &Response, add: impl FnOnce(&mut Ui)) {
    menu_popup(Popup::menu(response), &response.ctx, add);
}

/// Sous-menu ouvert par `button` (qui porte déjà sa flèche).
pub fn submenu(ui: &mut Ui, button: Button<'_>, add: impl FnOnce(&mut Ui)) {
    SubMenuButton::from_button(button).ui(ui, |ui| menu_body(ui, add));
}

/// Contenu d'un menu (ou sous-menu) : s'il ne tient pas dans la fenêtre, il
/// défile, au lieu de déborder hors de l'écran. Tout menu passe par ici.
///
/// Le menu garde sa place (sous son bouton) et défile s'il a au moins la
/// moitié de la fenêtre sous lui ; sinon il peut prendre toute la hauteur,
/// et egui le remonte pour qu'il tienne.
pub fn menu_body<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let window = ui.ctx().content_rect();
    let margin = ui.spacing().menu_margin;
    let below = window.bottom() - ui.max_rect().top() - margin.bottom as f32 - MENU_GAP;
    let whole = window.height() - margin.sum().y - 2.0 * MENU_GAP;
    let max_height = if below >= whole / 2.0 { below } else { whole };
    // Sinon la zone se limiterait à la hauteur du menu à l'image précédente.
    ui.set_max_height(max_height.max(MENU_MIN_HEIGHT));
    let inner = chrome::scroll_area(ui, "menu_body", [false, true], |area, ui| {
        area.max_height(max_height.max(MENU_MIN_HEIGHT))
            .show(ui, |ui| {
                // La barre prend de la place : le menu s'élargit
                // plutôt que de couper ses libellés.
                ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
                add(ui)
            })
    });
    chrome::menu_bevel(ui);
    inner
}

/// Écart laissé entre un menu et le bord de la fenêtre.
const MENU_GAP: f32 = 8.0;
/// Hauteur minimale d'un menu qui défile (fenêtre minuscule).
const MENU_MIN_HEIGHT: f32 = 60.0;

/// Le menu ouvert par ce bouton est-il affiché ?
pub fn menu_open(ui: &Ui, response: &Response) -> bool {
    Popup::is_id_open(ui.ctx(), Popup::default_response_id(response))
}

/// Triangle plein et horizontal, de demi-largeur `half_width` : sa base est
/// Infobulle façon Windows 98 (`chrome::tooltip_frame`). Toute infobulle passe par ici, jamais par
/// `on_hover_text` d'egui (test `every_tooltip_has_our_frame`).
pub trait Hint: Sized {
    /// Texte affiché au survol.
    fn hint(self, text: impl Into<WidgetText>) -> Self;
}

impl Hint for Response {
    fn hint(self, text: impl Into<WidgetText>) -> Self {
        let text = text.into();
        let mut tooltip = Tooltip::for_enabled(&self);
        let (frame, color) = chrome::tooltip_frame(&self.ctx);
        tooltip.popup = tooltip.popup.frame(frame);
        tooltip.show(|ui| {
            // Le cadre s'ajuste au texte : egui le rétrécirait sinon
            // (https://github.com/emilk/egui/issues/5167).
            ui.set_max_width(ui.spacing().tooltip_width);
            ui.visuals_mut().override_text_color = Some(color);
            ui.add(Label::new(text));
        });
        self
    }
}

/// Texte sur une ligne, tronqué s'il ne tient pas ; le texte entier vient
/// alors en infobulle.
pub fn truncated_label(ui: &mut Ui, text: impl Into<String>) -> Response {
    let text = text.into();
    let elided = text_width(ui, &text) > ui.available_width();
    let response = ui.add(Label::new(&text).truncate().show_tooltip_when_elided(false));
    if elided {
        response.hint(text)
    } else {
        response
    }
}

/// `base` points sous `center` (au-dessus si négatif), sa pointe `tip` points.
pub fn triangle(ui: &Ui, center: Pos2, half_width: f32, base: f32, tip: f32, color: Color32) {
    let points = vec![
        pos2(center.x - half_width, center.y + base),
        pos2(center.x + half_width, center.y + base),
        pos2(center.x, center.y + tip),
    ];
    ui.painter()
        .add(Shape::convex_polygon(points, color, Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    /// Un menu ouvert sans `menu_button`, `context_menu`, `popup_menu` ou
    /// `submenu` d'ici ne défilerait pas : il déborderait de la fenêtre.
    #[test]
    fn every_menu_can_scroll() {
        let found = calls_outside_widgets(&[
            ".menu_button(",
            ".context_menu(",
            "Popup::menu(",
            "SubMenuButton::from_button(",
        ]);
        assert!(found.is_empty(), "menus sans défilement : {found:?}");
    }

    /// Une infobulle ouverte sans `Hint::hint` ou `truncated_label` garderait
    /// le cadre gris d'egui.
    #[test]
    fn every_tooltip_has_our_frame() {
        let found = calls_outside_widgets(&[
            ".on_hover_text(",
            ".on_hover_ui(",
            ".on_disabled_hover_text(",
            ".on_disabled_hover_ui(",
            "Tooltip::",
            ".truncate()",
        ]);
        assert!(found.is_empty(), "infobulles d'egui : {found:?}");
    }

    /// Un champ d'egui affiché sans `line_edit` ou `number_field` serait un
    /// rectangle plat. La barre d'adresse a son propre cadre.
    #[test]
    fn every_field_is_sunken() {
        let mut found = calls_outside_widgets(&["TextEdit::", "DragValue::", "bare_line_edit("]);
        found.retain(|f| !f.ends_with("ui/address_bar.rs : bare_line_edit("));
        assert!(found.is_empty(), "champs sans relief : {found:?}");
    }

    /// Les cases et boutons radio d'egui sont plats : ceux de `chrome` sont
    /// creusés.
    #[test]
    fn every_toggle_is_sunken() {
        let found = calls_outside_widgets(&[
            "ui.checkbox(",
            "ui.radio(",
            "ui.radio_value(",
            "Checkbox::",
            "RadioButton::",
        ]);
        assert!(found.is_empty(), "cases plates : {found:?}");
    }

    /// Fichiers de `src/` (sauf celui-ci) qui contiennent l'un des `calls`.
    fn calls_outside_widgets(calls: &[&str]) -> Vec<String> {
        fn visit(dir: &Path, calls: &[&str], found: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    visit(&path, calls, found);
                } else if path.extension().is_some_and(|e| e == "rs")
                    && !path.ends_with("ui/widgets.rs")
                {
                    let text = std::fs::read_to_string(&path).unwrap();
                    for call in calls {
                        if text.contains(call) {
                            found.push(format!("{} : {call}", path.display()));
                        }
                    }
                }
            }
        }
        let mut found = Vec::new();
        visit(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            calls,
            &mut found,
        );
        found
    }
}
