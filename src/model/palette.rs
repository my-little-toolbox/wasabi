//! Jeux de couleurs de l'interface. La forme est toujours la même (celle de
//! Windows 95/98 : `theme`) ; une palette ne donne que quelques couleurs,
//! dont `theme::skin` déduit les autres (arêtes des reliefs, texte
//! secondaire, survol).
//!
//! « Chicago 95 » est la palette d'origine de Wasabi. Les autres reprennent
//! les couleurs des préréglages de Redmond97 SE (Sliver X et al.,
//! <https://codeberg.org/Sliver_X/Redmond97-SE>, `builder/presets`), sous
//! leur nom d'origine. Une seule retouche : le texte des fenêtres
//! de « Dangerous Creatures », « Mystery » et « Underwater », noir à l'origine sur un
//! fond trop soutenu pour le lire, est blanc.
//!
//! « xfce-plus » ([`XFCE_PLUS`]) n'a pas de couleurs à lui : il suit celles du
//! thème appliqué au bureau par xfce-plus (`fs/xfce_plus.rs`).

/// Couleurs `0xrrggbb` d'un jeu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// Nom écrit dans `preferences.conf`.
    pub id: &'static str,
    pub label: &'static str,
    /// Fond des fenêtres, des barres et des boutons.
    pub face: u32,
    /// Texte posé sur ce fond.
    pub text: u32,
    /// Arête la plus sombre des reliefs.
    pub edge: u32,
    /// Fond des listes et des champs de saisie.
    pub field: u32,
    pub field_text: u32,
    /// Sélection, entrée de menu survolée, blocs de progression.
    pub selection: u32,
    pub selection_text: u32,
    pub tooltip: u32,
    /// Texte et contour des infobulles.
    pub tooltip_text: u32,
}

impl Palette {
    /// « Chicago 95 ».
    pub const DEFAULT: &'static Self = &ALL[0];

    pub fn from_id(id: &str) -> Option<&'static Self> {
        ALL.iter().chain([&XFCE_PLUS]).find(|p| p.id == id)
    }

    /// Jeu « xfce-plus » aux couleurs du bureau, dans l'ordre de [`palette`].
    /// Un texte trop peu lisible devient noir ou blanc, comme dans les autres
    /// jeux.
    pub fn xfce_plus(colors: [u32; 9]) -> Self {
        let mut p = palette(XFCE_PLUS.id, XFCE_PLUS.label, colors);
        p.text = readable(p.text, p.face, TEXT_CONTRAST);
        p.field_text = readable(p.field_text, p.field, TEXT_CONTRAST);
        p.tooltip_text = readable(p.tooltip_text, p.tooltip, TEXT_CONTRAST);
        p.selection_text = readable(p.selection_text, p.selection, SELECTION_CONTRAST);
        p
    }

    /// Listes sombres, au texte clair.
    pub const fn is_dark(&self) -> bool {
        luminance(self.field_text) > luminance(self.field)
    }
}

impl Default for &'static Palette {
    fn default() -> Self {
        Palette::DEFAULT
    }
}

/// Luminosité perçue, en millièmes de 255.
const fn luminance(rgb: u32) -> u32 {
    (rgb >> 16 & 255) * 299 + (rgb >> 8 & 255) * 587 + (rgb & 255) * 114
}

/// Contraste de deux couleurs, de 1 à 21 (WCAG 2 : 4,5 au moins pour lire un
/// texte sans effort).
pub fn contrast(a: u32, b: u32) -> f32 {
    let luminance = |rgb: u32| {
        let [_, r, g, b] = rgb.to_be_bytes().map(|v| {
            let v = f32::from(v) / 255.0;
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
    };
    let (a, b) = (luminance(a), luminance(b));
    a.max(b) / a.min(b)
}

/// Contraste exigé d'un texte, et de celui de la sélection, qui garde des
/// couleurs parfois plus douces.
const TEXT_CONTRAST: f32 = 4.5;
const SELECTION_CONTRAST: f32 = 3.0;

/// `text` s'il se lit sur `back`, sinon le noir ou le blanc, le plus lisible.
fn readable(text: u32, back: u32, least: f32) -> u32 {
    if contrast(text, back) >= least {
        text
    } else if contrast(0x000000, back) >= contrast(0xffffff, back) {
        0x000000
    } else {
        0xffffff
    }
}

/// Dans l'ordre : fond et son texte, arête, champs et leur texte, sélection
/// et son texte, infobulle et son texte.
const fn palette(id: &'static str, label: &'static str, colors: [u32; 9]) -> Palette {
    let [
        face,
        text,
        edge,
        field,
        field_text,
        selection,
        selection_text,
        tooltip,
        tooltip_text,
    ] = colors;
    Palette {
        id,
        label,
        face,
        text,
        edge,
        field,
        field_text,
        selection,
        selection_text,
        tooltip,
        tooltip_text,
    }
}

/// Suit le thème appliqué par xfce-plus. Ce sont les couleurs de
/// « Chicago 95 », tant que celles du bureau ne sont pas connues.
pub static XFCE_PLUS: Palette = Palette {
    id: "xfce-plus",
    label: "xfce-plus",
    ..ALL[0]
};

/// « Chicago 95 », puis Redmond97 SE par ordre alphabétique.
#[rustfmt::skip]
pub static ALL: [Palette; 43] = [
    palette("chicago-95", "Chicago 95", [0xc0c0c0, 0x000000, 0x0a0a0a, 0xffffff, 0x000000, 0x000080, 0xffffff, 0xffffe1, 0x000000]),
    palette("baseball", "Baseball", [0xd0a870, 0x000000, 0x060606, 0xffffff, 0x000000, 0xff0000, 0xffffff, 0xdedecd, 0x7b0000]),
    palette("brick", "Brick", [0xc2bfa5, 0x000000, 0x060606, 0xffffff, 0x000000, 0x8d8961, 0xffffff, 0xe1e0d2, 0x800000]),
    palette("classic", "Classic", [0xc3c3c3, 0x000000, 0x060606, 0xffffff, 0x000000, 0x000082, 0xffffff, 0xffffe1, 0x000000]),
    palette("dangerous-creatures", "Dangerous Creatures", [0x707070, 0xffffff, 0x060606, 0xb8b8b8, 0x000000, 0x008080, 0xffffff, 0xffffff, 0x7b007b]),
    palette("desert", "Desert", [0xd5ccbb, 0x000000, 0x060606, 0xffffff, 0x000000, 0x008080, 0xffffff, 0xffffff, 0x000000]),
    palette("dusk-blue", "Dusk Blue", [0x303131, 0xdddddd, 0x060606, 0x1e2426, 0xdddddd, 0x49667f, 0xdddddd, 0x1e2426, 0xdddddd]),
    palette("dusk-purple", "Dusk Purple", [0x303131, 0xdddddd, 0x060606, 0x1e2426, 0xdddddd, 0x4d3c5b, 0xdddddd, 0x1e2426, 0xdddddd]),
    palette("dusk-red", "Dusk Red", [0x303131, 0xdddddd, 0x060606, 0x1e2426, 0xdddddd, 0x6c2525, 0xdddddd, 0x1e2426, 0xdddddd]),
    palette("eggplant", "Eggplant", [0x90b0a8, 0x000000, 0x060606, 0xffffff, 0x000000, 0x588078, 0xffffff, 0xffffff, 0x800080]),
    palette("in-tenebris", "In Tenebris", [0x132030, 0xc1c1c1, 0x060606, 0x080f1b, 0xb1b1b1, 0x1f3564, 0xd1d1d1, 0x080f1b, 0xb1b1b1]),
    palette("inside-your-computer", "Inside your Computer", [0xa8c8a8, 0x000000, 0x060606, 0xffffff, 0x000000, 0xf8ffa0, 0x000000, 0xffedcf, 0x004441]),
    palette("jet-blue", "Jet Blue", [0x232422, 0xdddddd, 0x060606, 0x0e1416, 0xdddddd, 0x49667f, 0xdddddd, 0x0e1416, 0xdddddd]),
    palette("jet-purple", "Jet Purple", [0x232422, 0xdddddd, 0x060606, 0x0e1416, 0xdddddd, 0x4d3c5b, 0xdddddd, 0x0e1416, 0xdddddd]),
    palette("jet-red", "Jet Red", [0x232422, 0xdddddd, 0x060606, 0x0e1416, 0xdddddd, 0x6c2525, 0xdddddd, 0x0e1416, 0xdddddd]),
    palette("jungle", "Jungle", [0xb8a068, 0x000000, 0x060606, 0xffffff, 0x000000, 0x800000, 0xf09010, 0xffffff, 0x000000]),
    palette("leonardo-da-vinci", "Leonardo da Vinci", [0xbfa59f, 0x000000, 0x060606, 0xffffff, 0x000000, 0x800000, 0xffffff, 0xffffff, 0x000000]),
    palette("lilac", "Lilac", [0xaea8d9, 0x000000, 0x060606, 0xffffff, 0x000000, 0x5a4eb1, 0xffffff, 0xffffff, 0x000000]),
    palette("maple", "Maple", [0xe6d8ae, 0x000000, 0x060606, 0xffffff, 0x000000, 0xc6a646, 0x000000, 0xffffff, 0x000000]),
    palette("marine", "Marine", [0x88c0b8, 0x000000, 0x060606, 0xc8e0d8, 0x000000, 0x000080, 0xffffff, 0xc8e0d8, 0x000000]),
    palette("millennium", "Millennium", [0xd4d0c8, 0x000000, 0x060606, 0xffffff, 0x000000, 0x002468, 0xffffff, 0xffffde, 0x000000]),
    palette("more-windows", "More Windows", [0x9098a0, 0x000000, 0x060606, 0xffffff, 0x000000, 0xf0d030, 0x000000, 0xedd870, 0x000000]),
    palette("mystery", "Mystery", [0x687868, 0xffffff, 0x060606, 0xfffff0, 0x000000, 0xb87840, 0xffffff, 0xcbd7cb, 0x000000]),
    palette("nature", "Nature", [0xd8c0a0, 0x000000, 0x060606, 0xf0e8d8, 0x000000, 0xb09070, 0x000000, 0xffffff, 0x004441]),
    palette("numidium", "Numidium", [0x322e24, 0xeae1cc, 0x14161c, 0x15130f, 0xeae1cc, 0x09455a, 0xeae1cc, 0x15130f, 0xeae1cc]),
    palette("ouroboros", "Ouroboros", [0x242832, 0xbcc5da, 0x14161c, 0x0f1115, 0xbcc5da, 0x3d465b, 0xbcc5da, 0x0f1115, 0xbcc5da]),
    palette("plum", "Plum", [0xa89890, 0x000000, 0x060606, 0xd8d0c8, 0x000000, 0x008080, 0xd8d0c8, 0xd5ccc8, 0x300058]),
    palette("pumpkin", "Pumpkin", [0xecd59d, 0x000000, 0x060606, 0xffffff, 0x000000, 0x800080, 0xffffff, 0xffffff, 0x800080]),
    palette("rainy-day", "Rainy Day", [0x8399b1, 0x000000, 0x060606, 0xffffff, 0x000000, 0x4f657d, 0xffffff, 0xffffff, 0x000000]),
    palette("rose", "Rose", [0xcfafb7, 0x000000, 0x060606, 0xffffff, 0x000000, 0x9f6070, 0xffffff, 0xffffff, 0x000000]),
    palette("science", "Science", [0x8399b1, 0x000000, 0x060606, 0xffffff, 0x000000, 0x008080, 0xffffff, 0xc5cade, 0x000000]),
    palette("slate", "Slate", [0x9db9c8, 0x000000, 0x060606, 0xffffff, 0x000000, 0x558097, 0xffffff, 0xffffff, 0x000000]),
    palette("space", "Space", [0x809098, 0x000000, 0x060606, 0xffffff, 0x000000, 0x000000, 0x00ff00, 0xffffff, 0x000000]),
    palette("sports", "Sports", [0xb0e0a0, 0x000000, 0x060606, 0xffffff, 0x008000, 0xffff00, 0x000000, 0xffff00, 0x000000]),
    palette("spruce", "Spruce", [0xa2c8a9, 0x000000, 0x060606, 0xffffff, 0x000000, 0x599764, 0xffffff, 0xffffff, 0x000000]),
    palette("storm", "Storm", [0xc0c0c0, 0x000000, 0x060606, 0xffffff, 0x000000, 0x800080, 0xffffff, 0xffffff, 0x800080]),
    palette("teal", "Teal", [0xc0c0c0, 0x000000, 0x060606, 0xffffff, 0x000000, 0x008080, 0xffffff, 0xffffff, 0x000000]),
    palette("the-60s-usa", "The 60s USA", [0xd068d8, 0x000000, 0x060606, 0xffffff, 0x000000, 0x00ff00, 0x000000, 0xffff00, 0x000000]),
    palette("the-golden-era", "The Golden Era", [0xb8c8b8, 0x000000, 0x060606, 0xfff8e0, 0x000000, 0x8088a8, 0xfff8e0, 0xffffde, 0x000000]),
    palette("travel", "Travel", [0x908070, 0x000000, 0x060606, 0xd8d0c8, 0x000000, 0x486050, 0xe0e0d8, 0xffffff, 0x394473]),
    palette("underwater", "Underwater", [0x3868c8, 0xffffff, 0x060606, 0xffffff, 0x000000, 0xffc040, 0x000000, 0xffffff, 0x7b007b]),
    palette("wheat", "Wheat", [0xdedea0, 0x000000, 0x060606, 0xffffff, 0x000000, 0x808000, 0xffffff, 0xffffff, 0x000000]),
    palette("windows-95", "Windows 95", [0xb4c3dc, 0x000000, 0x060606, 0xffffff, 0x000000, 0x008080, 0xffffff, 0xffffe7, 0x000000]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_can_be_saved() {
        for (i, palette) in ALL.iter().enumerate() {
            assert_eq!(Palette::from_id(palette.id), Some(palette));
            assert!(!ALL[..i].iter().any(|p| p.label == palette.label));
            assert!(
                palette
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            );
        }
    }

    #[test]
    fn xfce_plus_can_be_saved_and_stays_readable() {
        assert_eq!(Palette::from_id("xfce-plus"), Some(&XFCE_PLUS));
        assert!(!ALL.iter().any(|p| p.id == XFCE_PLUS.id));

        // Noir sur gris soutenu, blanc sur jaune, le reste lisible.
        let p = Palette::xfce_plus([
            0x707070, 0x000000, 0x060606, 0xffffff, 0x000080, 0xffff00, 0xffffff, 0x000000,
            0x202020,
        ]);
        assert_eq!(
            (p.id, p.face, p.field_text),
            (XFCE_PLUS.id, 0x707070, 0x000080)
        );
        assert_eq!(
            (p.text, p.selection_text, p.tooltip_text),
            (0xffffff, 0x000000, 0xffffff)
        );
    }

    #[test]
    fn dark_palettes_are_told_apart() {
        assert_eq!(Palette::DEFAULT.label, "Chicago 95");
        assert!(!Palette::DEFAULT.is_dark());
        let dark: Vec<_> = ALL.iter().filter(|p| p.is_dark()).map(|p| p.id).collect();
        assert_eq!(dark.len(), 9, "{dark:?}");
    }

    /// Le texte se lit sur son fond. La sélection garde les couleurs
    /// d'origine, parfois plus douces.
    #[test]
    fn text_stands_out_everywhere() {
        for p in &ALL {
            for (text, back, least) in [
                (p.text, p.face, TEXT_CONTRAST),
                (p.field_text, p.field, TEXT_CONTRAST),
                (p.tooltip_text, p.tooltip, TEXT_CONTRAST),
                (p.selection_text, p.selection, SELECTION_CONTRAST),
            ] {
                let got = contrast(text, back);
                assert!(
                    got >= least,
                    "{} : {text:06x} sur {back:06x} ({got})",
                    p.label
                );
            }
        }
    }
}
