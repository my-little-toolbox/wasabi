//! Apparence : un thème part du style clair ou sombre d'egui. Un thème
//! tartan (feuille de style commune à Wasabi et Cracotte, voir [`catalog`])
//! donne couleurs, reliefs et marges ; ses boutons en relief font passer en
//! disposition compacte, façon « Chicago 95 ».
//!
//! Le dessin propre à l'application passe par [`Skin`] (couleurs et police) et
//! [`chrome`] (cadres, boutons) : aucun autre module ne choisit de couleur.

mod bevel;
pub mod catalog;
pub mod chrome;
pub mod folder;
pub mod icons;
mod scrollbar;
mod skin;
mod tabs;
pub mod terminal;

pub use skin::{DiffColors, Skin};

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Stroke, Style, SystemTheme, TextStyle, Theme,
};

use crate::model::theme_spec::Colors;
use catalog::ThemeDef;
use skin::{BevelColors, Parts, color};

pub fn apply(ctx: &egui::Context, def: &ThemeDef) {
    let theme = if def.dark { Theme::Dark } else { Theme::Light };
    // Ctrl +/- règle la taille des icônes, pas le zoom de toute l'interface.
    ctx.options_mut(|o| o.zoom_with_keyboard = false);

    // On repart du style d'egui, pour effacer un thème précédent.
    let mut style: Style = theme.default_style();
    // Un clic sur du texte doit atteindre l'élément, pas sélectionner le texte.
    style.interaction.selectable_labels = false;
    let parts = Arc::new(Parts::of(def.theme.as_deref()));
    let beveled = parts.beveled();
    if beveled {
        let bevel = BevelColors::of(&parts.button, Color32::TRANSPARENT);
        bevel_layout(&mut style, &parts, bevel);
    }
    paint(&mut style, &def.colors, beveled);

    Skin::new(&style, &def.colors, parts).install(ctx);
    // Le thème tartan sert aussi aux boîtes de dialogue (`tartan::modal`).
    tartan::set_app_name(ctx, "Wasabi");
    tartan::install(ctx, def.theme.clone());
    ctx.set_style_of(theme, style);
    ctx.set_theme(theme);

    // Barre de titre assortie, quand le bureau le permet.
    let decorations = match theme {
        Theme::Dark => SystemTheme::Dark,
        Theme::Light => SystemTheme::Light,
    };
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(decorations));
}

/// Disposition compacte, angles droits et arêtes des thèmes en relief ;
/// taille du texte (`window { font-size }`), marges des boutons et des menus
/// lues dans le thème.
fn bevel_layout(style: &mut Style, parts: &Parts, bevel: BevelColors) {
    style.animation_time = 0.0;
    style.spacing.item_spacing = egui::vec2(4.0, 3.0);
    if let Some(padding) = parts.button.padding {
        style.spacing.button_padding = padding.vec2();
    }
    style.spacing.scroll = egui::style::ScrollStyle::solid();
    // Barres de Windows 95 (`scrollbar`) : 16 points, collées au contenu.
    style.spacing.scroll.bar_width = 16.0;
    style.spacing.scroll.bar_inner_margin = 0.0;
    style.spacing.scroll.bar_outer_margin = 0.0;
    style.spacing.scroll.foreground_color = false;
    style.spacing.scroll.fade.strength = 0.0;

    if let Some(size) = parts.window.font_size {
        let font = FontId::new(size, FontFamily::Proportional);
        for text_style in [TextStyle::Body, TextStyle::Button] {
            style.text_styles.insert(text_style, font.clone());
        }
    }

    // Menus : le relief, puis la marge avant les entrées (`menu { padding }`).
    if let Some(padding) = parts.menu.padding {
        style.spacing.menu_margin = padding.margin();
    }

    let v = &mut style.visuals;
    // Tout est « à plat » : ni fenêtre ni menu ne porte d'ombre.
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.window_stroke = Stroke::new(1.0, bevel.dark_shadow);
    v.window_corner_radius = CornerRadius::ZERO;
    v.menu_corner_radius = CornerRadius::ZERO;
    for widget in widgets(v) {
        widget.corner_radius = CornerRadius::ZERO;
        widget.expansion = 0.0;
        widget.bg_stroke = Stroke::new(1.0, bevel.shadow);
    }
    v.widgets.inactive.bg_stroke = Stroke::NONE;
}

/// Couleurs du thème dans le style d'egui ; une couleur absente garde celle
/// d'egui.
fn paint(style: &mut Style, colors: &Colors, beveled: bool) {
    let v = &mut style.visuals;
    if let Some(panel) = colors.panel.map(color) {
        v.panel_fill = panel;
        v.window_fill = panel;
    }
    if let Some(field) = colors.field.map(color) {
        v.extreme_bg_color = field;
    }
    if let Some(text) = colors.text.map(color) {
        v.override_text_color = Some(text);
        for widget in widgets(v) {
            widget.fg_stroke.color = text;
        }
    }
    if let Some(weak) = colors.weak_text.map(color) {
        v.weak_text_color = Some(weak);
    }
    if let Some(selection) = colors.selection.map(color) {
        v.selection.bg_fill = selection;
    }
    if let Some(text) = colors.selection_text.map(color) {
        v.selection.stroke.color = text;
    }

    // En relief, tout a la couleur des boutons ; sinon, seuls les boutons.
    let button = colors.button.or(colors.panel.filter(|_| beveled));
    if let Some(button) = button.map(color) {
        let w = &mut v.widgets;
        let mut targets = vec![&mut w.inactive, &mut w.active, &mut w.open];
        if beveled {
            targets.push(&mut w.noninteractive);
            targets.push(&mut w.hovered);
        }
        for widget in targets {
            fill(widget, button);
        }
    }
    if let Some(hover) = colors.hover.map(color) {
        fill(&mut v.widgets.hovered, hover);
    }
}

fn fill(widget: &mut egui::style::WidgetVisuals, color: Color32) {
    widget.bg_fill = color;
    widget.weak_bg_fill = color;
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
