//! Couleurs du thème appliqué à XFCE par xfce-plus. Il les écrit dans
//! `~/.themes/xfce-plus/xfce-plus.theme`, au format des fichiers `.theme` de
//! Windows : section `[Control Panel\Colors]`, une ligne `Nom=r v b` par
//! couleur (décision 0006).

use std::path::{Path, PathBuf};

use super::conf;
use super::path::home_dir;
use crate::model::palette::Palette;

/// Section des couleurs, sans tenir compte de la casse.
const SECTION: &str = r"[Control Panel\Colors]";

/// Couleurs lues, dans l'ordre de [`Palette::xfce_plus`].
const NAMES: [&str; 9] = [
    "ButtonFace",
    "ButtonText",
    "ButtonDkShadow",
    "Window",
    "WindowText",
    "Hilight",
    "HilightText",
    "InfoWindow",
    "InfoText",
];

/// Fichier écrit par xfce-plus à chaque thème appliqué.
pub fn default_path() -> Option<PathBuf> {
    Some(home_dir()?.join(".themes/xfce-plus/xfce-plus.theme"))
}

/// Jeu de couleurs de `path`, `None` s'il est absent, illisible ou incomplet.
pub fn load(path: &Path) -> Option<Palette> {
    let bytes = conf::read_optional(path).ok()??;
    parse(&String::from_utf8_lossy(&bytes))
}

fn parse(text: &str) -> Option<Palette> {
    let mut colors = [None; NAMES.len()];
    let mut in_section = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_section = line.eq_ignore_ascii_case(SECTION);
        } else if in_section
            && let Some((name, value)) = line.split_once('=')
            && let Some(i) = NAMES
                .iter()
                .position(|n| n.eq_ignore_ascii_case(name.trim()))
        {
            colors[i] = rgb(value);
        }
    }
    let mut complete = [0; NAMES.len()];
    for (to, from) in complete.iter_mut().zip(colors) {
        *to = from?;
    }
    Some(Palette::xfce_plus(complete))
}

/// « r v b », de 0 à 255 chacun, en `0xrrggbb`.
fn rgb(value: &str) -> Option<u32> {
    let mut channels = value.split_whitespace().map(str::parse::<u8>);
    let mut next = || channels.next()?.ok();
    let color = u32::from_be_bytes([0, next()?, next()?, next()?]);
    channels.next().is_none().then_some(color)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Extrait d'un fichier de xfce-plus, fins de ligne de Windows comprises.
    const THEME: &str = "; Written by xfce-plus for the theme: Essai\r\n\
        [Control Panel\\Colors]\r\n\
        Background=0 0 0\r\n\
        Window=255 255 255\r\n\
        WindowText=0 0 0\r\n\
        Hilight=248 255 160\r\n\
        HilightText=0 0 0\r\n\
        ButtonFace=168 200 168\r\n\
        ButtonText=0 0 0\r\n\
        ButtonDkShadow=1 2 3\r\n\
        InfoWindow=255 239 210\r\n\
        InfoText=0 72 72\r\n";

    #[test]
    fn reads_the_colors_of_the_applied_theme() {
        let palette = parse(THEME).unwrap();
        assert_eq!(palette.id, "xfce-plus");
        assert_eq!(palette.face, 0xa8c8a8);
        assert_eq!(palette.text, 0x000000);
        assert_eq!(palette.edge, 0x010203);
        assert_eq!(palette.field, 0xffffff);
        assert_eq!(palette.field_text, 0x000000);
        assert_eq!(palette.selection, 0xf8ffa0);
        assert_eq!(palette.selection_text, 0x000000);
        assert_eq!(palette.tooltip, 0xffefd2);
        assert_eq!(palette.tooltip_text, 0x004848);
    }

    #[test]
    fn refuses_incomplete_or_invalid_colors() {
        assert_eq!(parse(""), None);
        assert_eq!(parse(&THEME.replace("InfoText", "Autre")), None);
        assert_eq!(parse(&THEME.replace("168 200 168", "168 200")), None);
        assert_eq!(parse(&THEME.replace("168 200 168", "168 200 256")), None);
        assert_eq!(parse(&THEME.replace("168 200 168", "1 2 3 4")), None);
        // Les couleurs d'une autre section ne comptent pas.
        assert_eq!(parse(&THEME.replace("[Control Panel", "[Autre")), None);
    }

    #[test]
    fn a_missing_file_gives_nothing() {
        let path = std::env::temp_dir().join(format!("wasabi-xfce-plus-{}", std::process::id()));
        assert_eq!(load(&path), None);
        std::fs::write(&path, THEME).unwrap();
        assert_eq!(load(&path), parse(THEME));
        std::fs::remove_file(path).unwrap();
    }
}
