//! Couleurs du terminal intégré : celles d'une invite MS-DOS, quel que soit
//! le jeu de couleurs (la plupart des invites et des couleurs de `ls` sont
//! pensées pour un fond sombre). Palette VGA pour les 16 couleurs ANSI, puis
//! cube de 216 couleurs et 24 gris (palette xterm), couleurs exactes.

use alacritty_terminal::term::color::{COUNT, Colors as Overrides};
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};
use eframe::egui::Color32;

use super::color;

const BACKGROUND: u32 = 0x000000;
/// Texte et curseur ; fond de la sélection, dont le texte est noir.
const FOREGROUND: u32 = 0xc0c0c0;

/// Couleurs ANSI 0 à 15. Le bleu de la palette VGA est éclairci : les
/// invites écrivent souvent en noir sur bleu.
const ANSI: [u32; 16] = [
    0x000000, 0xaa0000, 0x00aa00, 0xaa5500, 0x4a7dff, 0xaa00aa, 0x00aaaa, 0xaaaaaa, 0x555555,
    0xff5555, 0x55ff55, 0xffff55, 0x8aa8ff, 0xff55ff, 0x55ffff, 0xffffff,
];

/// Fond et texte de la sélection.
pub fn selection() -> (Color32, Color32) {
    (color(FOREGROUND), color(BACKGROUND))
}

/// Palette d'un terminal, avec les couleurs que le programme a redéfinies.
pub struct TerminalPalette<'a> {
    overrides: &'a Overrides,
}

impl<'a> TerminalPalette<'a> {
    /// `overrides` : couleurs redéfinies par le programme (séquences OSC).
    pub fn new(overrides: &'a Overrides) -> Self {
        Self { overrides }
    }

    pub fn background(&self) -> Color32 {
        self.resolve(Color::Named(NamedColor::Background))
    }

    pub fn cursor(&self) -> Color32 {
        self.resolve(Color::Named(NamedColor::Cursor))
    }

    pub fn resolve(&self, ansi: Color) -> Color32 {
        match ansi {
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
            NamedColor::Foreground | NamedColor::BrightForeground | NamedColor::Cursor => {
                color(FOREGROUND)
            }
            NamedColor::Background => color(BACKGROUND),
            NamedColor::DimForeground => dim(color(FOREGROUND)),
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
            0..16 => color(ANSI[index]),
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

fn dim(full: Color32) -> Color32 {
    let [r, g, b, _] = full.to_array();
    let f = |v: u8| (f32::from(v) * 0.66) as u8;
    Color32::from_rgb(f(r), f(g), f(b))
}
