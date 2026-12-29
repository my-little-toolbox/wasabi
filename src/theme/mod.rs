//! Apparence de Wasabi : un seul style, celui de Windows 95/98, en plusieurs
//! jeux de couleurs ([`crate::model::palette`]).
//!
//! - [`metrics`] : tailles, marges et espacements ;
//! - `bevel` : les reliefs ;
//! - [`Skin`] : les couleurs, déduites de la palette ;
//! - [`chrome`] : les composants dessinés (cadres, boutons, menus…).
//!
//! [`apply`] règle aussi le style d'egui, pour ses propres widgets. Aucun
//! autre module ne choisit de couleur.

mod bevel;
pub mod chrome;
mod desktop_icons;
pub mod folder;
pub mod icons;
pub mod metrics;
mod scrollbar;
mod skin;
mod tabs;
pub mod terminal;

pub use skin::{DiffColors, Skin, color};

use eframe::egui::{
    self, CornerRadius, FontFamily, FontId, Stroke, Style, SystemTheme, TextStyle, Theme,
};

use crate::model::palette::Palette;

pub fn apply(ctx: &egui::Context, palette: &Palette) {
    let theme = if palette.is_dark() {
        Theme::Dark
    } else {
        Theme::Light
    };
    // Ctrl +/- règle la taille des icônes, pas le zoom de toute l'interface.
    ctx.options_mut(|o| o.zoom_with_keyboard = false);

    let skin = Skin::new(palette);
    // On repart du style d'egui, pour effacer la palette précédente.
    let mut style: Style = theme.default_style();
    layout(&mut style);
    paint(&mut style, &skin);
    skin.install(ctx);
    ctx.set_style_of(theme, style);
    ctx.set_theme(theme);

    // Barre de titre assortie, quand le bureau le permet.
    let decorations = match theme {
        Theme::Dark => SystemTheme::Dark,
        Theme::Light => SystemTheme::Light,
    };
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(decorations));
}

/// Disposition compacte, angles droits, ni ombre ni animation.
fn layout(style: &mut Style) {
    // Un clic sur du texte doit atteindre l'élément, pas sélectionner le texte.
    style.interaction.selectable_labels = false;
    style.animation_time = 0.0;
    let font = FontId::new(metrics::TEXT_SIZE, FontFamily::Proportional);
    for text_style in [TextStyle::Body, TextStyle::Button] {
        style.text_styles.insert(text_style, font.clone());
    }

    let spacing = &mut style.spacing;
    spacing.item_spacing = metrics::ITEM_SPACING;
    spacing.button_padding = metrics::BUTTON_PADDING;
    spacing.menu_margin = metrics::MENU_MARGIN;
    // Place des barres dessinées par `scrollbar`, collées au contenu.
    spacing.scroll = egui::style::ScrollStyle::solid();
    spacing.scroll.bar_width = metrics::SCROLLBAR_WIDTH;
    spacing.scroll.bar_inner_margin = 0.0;
    spacing.scroll.bar_outer_margin = 0.0;
    spacing.scroll.foreground_color = false;
    spacing.scroll.fade.strength = 0.0;

    let v = &mut style.visuals;
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.window_corner_radius = CornerRadius::ZERO;
    v.menu_corner_radius = CornerRadius::ZERO;
    for widget in widgets(v) {
        widget.corner_radius = CornerRadius::ZERO;
        widget.expansion = 0.0;
    }
}

/// Couleurs des widgets d'egui.
fn paint(style: &mut Style, skin: &Skin) {
    let v = &mut style.visuals;
    v.panel_fill = skin.panel;
    v.window_fill = skin.panel;
    v.extreme_bg_color = skin.field;
    v.override_text_color = Some(skin.text);
    v.weak_text_color = Some(skin.weak_text);
    v.selection.bg_fill = skin.selection;
    v.selection.stroke.color = skin.selection_text;
    v.window_stroke = Stroke::new(1.0, skin.bevel.dark_shadow);
    for widget in widgets(v) {
        widget.fg_stroke.color = skin.text;
        widget.bg_stroke = Stroke::new(1.0, skin.bevel.shadow);
        widget.bg_fill = skin.panel;
        widget.weak_bg_fill = skin.panel;
    }
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.hovered.bg_fill = skin.hover;
    v.widgets.hovered.weak_bg_fill = skin.hover;
}

fn widgets(v: &mut egui::Visuals) -> [&mut egui::style::WidgetVisuals; 5] {
    let w = &mut v.widgets;
    [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ]
}
