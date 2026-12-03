//! Couleurs du terminal intégré : texte et fond du thème, 16 couleurs ANSI,
//! cube de 216 couleurs et 24 gris (palette xterm), couleurs exactes.

use alacritty_terminal::term::color::{COUNT, Colors as Overrides};
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};
use eframe::egui::Color32;

use super::Skin;
use super::skin::color_or;
use crate::model::theme_spec::Colors;

/// Couleurs ANSI 0 à 15 (normales puis vives) quand le thème n'en donne pas.
const ANSI: [[u8; 3]; 16] = [
    [0x24, 0x1f, 0x31],
    [0xc0, 0x1c, 0x28],
    [0x2e, 0xc2, 0x7e],
    [0xf5, 0xc2, 0x11],
    [0x1e, 0x78, 0xe4],
    [0x98, 0x41, 0xbb],
    [0x0a, 0xb9, 0xdc],
    [0xc0, 0xbf, 0xbc],
    [0x5e, 0x5c, 0x64],
    [0xed, 0x33, 0x3b],
    [0x57, 0xe3, 0x89],
    [0xf8, 0xe4, 0x5c],
    [0x51, 0xa1, 0xff],
    [0xc0, 0x61, 0xcb],
    [0x4f, 0xd2, 0xfd],
    [0xf6, 0xf5, 0xf4],
];

/// Couleurs du terminal données par le thème (clés `terminal_*`).
#[derive(Clone, Copy)]
pub struct TerminalColors {
    pub foreground: Color32,
    pub background: Color32,
    pub cursor: Color32,
    pub selection: Color32,
    pub selection_text: Color32,
    pub ansi: [Color32; 16],
}

impl TerminalColors {
    /// Sans clé `terminal_*` : texte et fond des listes du thème.
    pub fn of(
        colors: &Colors,
        text: Color32,
        field: Color32,
        selection: (Color32, Color32),
    ) -> Self {
        let foreground = color_or(colors.terminal_foreground, text);
        let ansi_keys = [
            colors.terminal_black,
            colors.terminal_red,
            colors.terminal_green,
            colors.terminal_yellow,
            colors.terminal_blue,
            colors.terminal_magenta,
            colors.terminal_cyan,
            colors.terminal_white,
            colors.terminal_bright_black,
            colors.terminal_bright_red,
            colors.terminal_bright_green,
            colors.terminal_bright_yellow,
            colors.terminal_bright_blue,
            colors.terminal_bright_magenta,
            colors.terminal_bright_cyan,
            colors.terminal_bright_white,
        ];
        Self {
            foreground,
            background: color_or(colors.terminal_background, field),
            cursor: color_or(colors.terminal_cursor, foreground),
            selection: color_or(colors.terminal_selection, selection.0),
            selection_text: color_or(colors.terminal_selection_text, selection.1),
            ansi: std::array::from_fn(|i| {
                let [r, g, b] = ANSI[i];
                color_or(ansi_keys[i], Color32::from_rgb(r, g, b))
            }),
        }
    }
}

/// Palette d'un terminal : celle du thème, et les couleurs que le programme
/// a redéfinies.
pub struct TerminalPalette<'a> {
    pub colors: TerminalColors,
    overrides: &'a Overrides,
}

impl<'a> TerminalPalette<'a> {
    /// `overrides` : couleurs redéfinies par le programme (séquences OSC).
    pub fn new(skin: &Skin, overrides: &'a Overrides) -> Self {
        Self {
            colors: skin.terminal,
            overrides,
        }
    }

    pub fn background(&self) -> Color32 {
        self.resolve(Color::Named(NamedColor::Background))
    }

    pub fn cursor(&self) -> Color32 {
        self.resolve(Color::Named(NamedColor::Cursor))
    }

    pub fn resolve(&self, color: Color) -> Color32 {
        match color {
            Color::Spec(rgb) => rgb32(rgb),
            Color::Indexed(index) => self.indexed(usize::from(index)),
            Color::Named(name) => self.named(name),
        }
    }

    fn named(&self, name: NamedColor) -> Color32 {
        if let Some(rgb) = self.overrides[name] {
            return rgb32(rgb);
        }
        let index = name as usize;
        match name {
            NamedColor::Foreground | NamedColor::BrightForeground => self.colors.foreground,
            NamedColor::Cursor => self.colors.cursor,
            NamedColor::Background => self.colors.background,
            NamedColor::DimForeground => dim(self.colors.foreground),
            _ if index < 16 => self.indexed(index),
            // Couleurs atténuées : DimBlack (259) … DimWhite (266).
            _ => dim(self.indexed(index.saturating_sub(259) % 8)),
        }
    }

    fn indexed(&self, index: usize) -> Color32 {
        if let Some(rgb) = (index < COUNT).then(|| self.overrides[index]).flatten() {
            return rgb32(rgb);
        }
        match index {
            0..16 => self.colors.ansi[index],
            16..232 => {
                let level = |v: usize| if v == 0 { 0 } else { (55 + v * 40) as u8 };
                let i = index - 16;
                Color32::from_rgb(level(i / 36), level(i / 6 % 6), level(i % 6))
            }
            _ => Color32::from_gray((8 + (index.min(255) - 232) * 10) as u8),
        }
    }
}

fn rgb32(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.r, rgb.g, rgb.b)
}

fn dim(color: Color32) -> Color32 {
    let [r, g, b, _] = color.to_array();
    let f = |v: u8| (f32::from(v) * 0.66) as u8;
    Color32::from_rgb(f(r), f(g), f(b))
}
