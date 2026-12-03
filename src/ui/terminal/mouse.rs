//! Souris → octets attendus par un programme qui la demande (htop, mc, vim
//! avec `mouse=a`, tmux) : protocole xterm, codage SGR (1006), UTF-8 (1005)
//! ou d'origine (X10).
//!
//! Sans egui ni moteur de terminal : de simples données, testées ici.

/// Suivi d'une image à l'autre : bouton enfoncé sur le terminal (son
/// relâchement sera transmis même hors du panneau) et dernière case
/// transmise (un déplacement n'est envoyé qu'en changeant de case).
#[derive(Debug, Default)]
pub struct Tracking {
    pub held: Option<Button>,
    pub cell: Option<(usize, usize)>,
}

/// Bouton concerné par un événement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Middle,
    Right,
    WheelUp,
    WheelDown,
    /// Déplacement sans bouton enfoncé (mode « tout mouvement »).
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Press,
    Release,
    Motion,
}

/// Modificateurs transmis au programme.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mods {
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
}

/// Codage des coordonnées demandé par le programme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    /// `ESC [ < b ; x ; y M|m` : sans limite, relâchement distinct.
    Sgr,
    /// Comme l'origine, coordonnées en UTF-8 (jusqu'à 2015).
    Utf8,
    /// `ESC [ M b x y`, un octet chacun : 223 colonnes ou lignes au plus.
    Legacy,
}

/// Événement à transmettre ; `column` et `line` comptent depuis 0, en haut à
/// gauche de la partie visible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    pub button: Button,
    pub kind: Kind,
    pub column: usize,
    pub line: usize,
    pub mods: Mods,
}

/// Séquence à envoyer, ou `None` si elle n'existe pas dans ce codage
/// (case hors d'atteinte, relâchement de la molette).
pub fn encode(report: Report, encoding: Encoding) -> Option<Vec<u8>> {
    let wheel = matches!(report.button, Button::WheelUp | Button::WheelDown);
    if wheel && report.kind == Kind::Release {
        return None;
    }
    let base = match report.button {
        Button::Left => 0,
        Button::Middle => 1,
        Button::Right => 2,
        Button::None => 3,
        Button::WheelUp => 64,
        Button::WheelDown => 65,
    };
    // Hors SGR, un relâchement ne dit pas quel bouton : code 3.
    let base = if report.kind == Kind::Release && encoding != Encoding::Sgr {
        3
    } else {
        base
    };
    let mods = 4 * u32::from(report.mods.shift)
        + 8 * u32::from(report.mods.alt)
        + 16 * u32::from(report.mods.ctrl);
    let motion = if report.kind == Kind::Motion { 32 } else { 0 };
    let code = base + mods + motion;
    let x = report.column.checked_add(1)?;
    let y = report.line.checked_add(1)?;

    match encoding {
        Encoding::Sgr => {
            let end = if report.kind == Kind::Release {
                'm'
            } else {
                'M'
            };
            Some(format!("\x1b[<{code};{x};{y}{end}").into_bytes())
        }
        Encoding::Legacy => {
            let byte = |n: usize| u8::try_from(32 + n).ok();
            let mut bytes = b"\x1b[M".to_vec();
            bytes.extend([byte(code as usize)?, byte(x)?, byte(y)?]);
            Some(bytes)
        }
        Encoding::Utf8 => {
            let mut bytes = b"\x1b[M".to_vec();
            bytes.push(u8::try_from(32 + code).ok()?);
            for n in [x, y] {
                let c = char::from_u32(u32::try_from(32 + n).ok()?)?;
                if c as u32 > 2047 {
                    return None;
                }
                let mut buffer = [0; 4];
                bytes.extend(c.encode_utf8(&mut buffer).as_bytes());
            }
            Some(bytes)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(button: Button, kind: Kind, column: usize, line: usize) -> Report {
        Report {
            button,
            kind,
            column,
            line,
            mods: Mods::default(),
        }
    }

    fn sgr(r: Report) -> String {
        String::from_utf8(encode(r, Encoding::Sgr).unwrap()).unwrap()
    }

    #[test]
    fn sgr_press_and_release() {
        assert_eq!(sgr(report(Button::Left, Kind::Press, 0, 0)), "\x1b[<0;1;1M");
        assert_eq!(
            sgr(report(Button::Right, Kind::Release, 9, 4)),
            "\x1b[<2;10;5m"
        );
        assert_eq!(
            sgr(report(Button::Middle, Kind::Press, 500, 300)),
            "\x1b[<1;501;301M"
        );
    }

    #[test]
    fn sgr_motion_wheel_and_modifiers() {
        assert_eq!(
            sgr(report(Button::Left, Kind::Motion, 2, 3)),
            "\x1b[<32;3;4M"
        );
        assert_eq!(
            sgr(report(Button::None, Kind::Motion, 0, 0)),
            "\x1b[<35;1;1M"
        );
        assert_eq!(
            sgr(report(Button::WheelUp, Kind::Press, 0, 0)),
            "\x1b[<64;1;1M"
        );
        assert_eq!(
            sgr(report(Button::WheelDown, Kind::Press, 0, 0)),
            "\x1b[<65;1;1M"
        );
        let mut r = report(Button::Left, Kind::Press, 0, 0);
        r.mods = Mods {
            shift: true,
            alt: true,
            ctrl: true,
        };
        assert_eq!(sgr(r), "\x1b[<28;1;1M");
    }

    #[test]
    fn wheel_has_no_release() {
        let r = report(Button::WheelUp, Kind::Release, 0, 0);
        assert_eq!(encode(r, Encoding::Sgr), None);
        assert_eq!(encode(r, Encoding::Legacy), None);
    }

    #[test]
    fn legacy_bytes_and_limit() {
        assert_eq!(
            encode(report(Button::Left, Kind::Press, 0, 0), Encoding::Legacy),
            Some(b"\x1b[M !!".to_vec())
        );
        // Relâchement : code 3, quel que soit le bouton.
        assert_eq!(
            encode(report(Button::Right, Kind::Release, 1, 2), Encoding::Legacy),
            Some(b"\x1b[M#\"#".to_vec())
        );
        // 223 colonnes au plus : 32 + 223 = 255.
        assert!(encode(report(Button::Left, Kind::Press, 222, 0), Encoding::Legacy).is_some());
        assert_eq!(
            encode(report(Button::Left, Kind::Press, 223, 0), Encoding::Legacy),
            None
        );
    }

    #[test]
    fn utf8_coordinates() {
        assert_eq!(
            encode(report(Button::Left, Kind::Press, 0, 0), Encoding::Utf8),
            Some(b"\x1b[M !!".to_vec())
        );
        // Colonne 300 : 32 + 301 = 333 = U+014D, deux octets.
        assert_eq!(
            encode(report(Button::Left, Kind::Press, 300, 0), Encoding::Utf8),
            Some(vec![0x1b, b'[', b'M', 32, 0xc5, 0x8d, 33])
        );
        assert_eq!(
            encode(report(Button::Left, Kind::Press, 2100, 0), Encoding::Utf8),
            None
        );
    }
}
