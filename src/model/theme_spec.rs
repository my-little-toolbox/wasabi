//! Couleurs d'un thème, une fois lues : dans un thème tartan (composants
//! du CSS, voir `theme::catalog`) ou dans les thèmes intégrés (clair et
//! sombre, qui ne redéfinissent que le terminal).

/// Couleur sRGB non prémultipliée : rouge, vert, bleu, opacité.
pub type Rgba = [u8; 4];

macro_rules! colors {
    ($($key:ident => $doc:literal,)+) => {
        /// Couleurs données par un thème ; `None` : celle du style d'egui.
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
        pub struct Colors {
            $(#[doc = $doc] pub $key: Option<Rgba>,)+
        }

    };
}

colors! {
    panel => "Fond des panneaux et des barres.",
    field => "Fond des listes et des champs de saisie.",
    text => "Texte.",
    weak_text => "Texte secondaire ou désactivé.",
    selection => "Fond de la sélection.",
    selection_text => "Texte posé sur la sélection.",
    accent => "Barres de progression et contours d'accent.",
    button => "Fond des boutons.",
    hover => "Fond d'un bouton survolé.",
    menu_selection => "Menus et listes déroulantes : fond de l'élément survolé (par défaut, celui de la sélection).",
    menu_selection_text => "Menus et listes déroulantes : texte de l'élément survolé.",
    tooltip => "Infobulles : fond.",
    tooltip_text => "Infobulles : texte et contour.",
    terminal_background => "Terminal : fond.",
    terminal_foreground => "Terminal : texte.",
    terminal_cursor => "Terminal : curseur.",
    terminal_selection => "Terminal : fond de la sélection.",
    terminal_selection_text => "Terminal : texte sélectionné.",
    terminal_black => "Terminal : couleur ANSI 0.",
    terminal_red => "Terminal : couleur ANSI 1.",
    terminal_green => "Terminal : couleur ANSI 2.",
    terminal_yellow => "Terminal : couleur ANSI 3.",
    terminal_blue => "Terminal : couleur ANSI 4.",
    terminal_magenta => "Terminal : couleur ANSI 5.",
    terminal_cyan => "Terminal : couleur ANSI 6.",
    terminal_white => "Terminal : couleur ANSI 7.",
    terminal_bright_black => "Terminal : couleur ANSI 8 (vive).",
    terminal_bright_red => "Terminal : couleur ANSI 9.",
    terminal_bright_green => "Terminal : couleur ANSI 10.",
    terminal_bright_yellow => "Terminal : couleur ANSI 11.",
    terminal_bright_blue => "Terminal : couleur ANSI 12.",
    terminal_bright_magenta => "Terminal : couleur ANSI 13.",
    terminal_bright_cyan => "Terminal : couleur ANSI 14.",
    terminal_bright_white => "Terminal : couleur ANSI 15.",
}

/// `0xrrggbb` opaque.
pub const fn rgb(hex: u32) -> Option<Rgba> {
    Some([(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255])
}
