//! Touches du clavier → octets attendus par un terminal xterm.

use eframe::egui::{Key, Modifiers};

/// Séquence d'une touche, ou `None` si elle ne produit rien (les caractères
/// imprimables arrivent à part, par `Event::Text`). `app_cursor` : mode
/// « curseur application » demandé par le programme (vim, less…).
pub fn key_bytes(key: Key, modifiers: Modifiers, app_cursor: bool) -> Option<Vec<u8>> {
    let modifier_code =
        1 + u8::from(modifiers.shift) + 2 * u8::from(modifiers.alt) + 4 * u8::from(modifiers.ctrl);
    let plain = modifier_code == 1;

    // Ctrl+lettre : code de contrôle (Ctrl+A = 1 … Ctrl+Z = 26).
    if modifiers.ctrl
        && !modifiers.shift
        && let Some(letter) = letter(key)
    {
        let control = letter.to_ascii_uppercase() as u8 - b'@';
        return Some(alt_prefixed(modifiers.alt, vec![control]));
    }

    // Flèches, Début, Fin : CSI (ou SS3 en mode application), avec le code
    // des modificateurs s'il y en a.
    let cursor = |final_byte: u8| {
        if plain {
            let intro = if app_cursor { b'O' } else { b'[' };
            vec![0x1b, intro, final_byte]
        } else {
            format!("\x1b[1;{modifier_code}{}", final_byte as char).into_bytes()
        }
    };
    // Touches « ~ » : Inser, Suppr, Pages, F5 à F12.
    let tilde = |number: u8| {
        if plain {
            format!("\x1b[{number}~").into_bytes()
        } else {
            format!("\x1b[{number};{modifier_code}~").into_bytes()
        }
    };
    let function = |final_byte: u8| {
        if plain {
            vec![0x1b, b'O', final_byte]
        } else {
            format!("\x1b[1;{modifier_code}{}", final_byte as char).into_bytes()
        }
    };

    let bytes = match key {
        Key::Enter => alt_prefixed(modifiers.alt, b"\r".to_vec()),
        Key::Backspace if modifiers.ctrl => vec![0x08],
        Key::Backspace => alt_prefixed(modifiers.alt, vec![0x7f]),
        Key::Tab if modifiers.shift => b"\x1b[Z".to_vec(),
        Key::Tab => b"\t".to_vec(),
        Key::Escape => vec![0x1b],
        Key::ArrowUp => cursor(b'A'),
        Key::ArrowDown => cursor(b'B'),
        Key::ArrowRight => cursor(b'C'),
        Key::ArrowLeft => cursor(b'D'),
        Key::Home => cursor(b'H'),
        Key::End => cursor(b'F'),
        Key::Insert => tilde(2),
        Key::Delete => tilde(3),
        Key::PageUp => tilde(5),
        Key::PageDown => tilde(6),
        Key::F1 => function(b'P'),
        Key::F2 => function(b'Q'),
        Key::F3 => function(b'R'),
        Key::F4 => function(b'S'),
        Key::F5 => tilde(15),
        Key::F6 => tilde(17),
        Key::F7 => tilde(18),
        Key::F8 => tilde(19),
        Key::F9 => tilde(20),
        Key::F10 => tilde(21),
        Key::F11 => tilde(23),
        Key::F12 => tilde(24),
        _ => return None,
    };
    Some(bytes)
}

fn alt_prefixed(alt: bool, mut bytes: Vec<u8>) -> Vec<u8> {
    if alt {
        bytes.insert(0, 0x1b);
    }
    bytes
}

fn letter(key: Key) -> Option<char> {
    let name = key.name();
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_alphabetic() => Some(c),
        _ => None,
    }
}

/// Texte collé : entouré de marqueurs si le programme le demande, pour
/// qu'un retour à la ligne collé ne lance pas de commande.
pub fn paste_bytes(text: &str, bracketed: bool) -> Vec<u8> {
    let text = text.replace("\r\n", "\r").replace('\n', "\r");
    if bracketed {
        // Un marqueur de fin dans le texte collé le terminerait trop tôt.
        let text = text.replace("\x1b[201~", "");
        format!("\x1b[200~{text}\x1b[201~").into_bytes()
    } else {
        text.into_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(key: Key, modifiers: Modifiers) -> Vec<u8> {
        key_bytes(key, modifiers, false).unwrap()
    }

    #[test]
    fn control_letters() {
        assert_eq!(bytes(Key::C, Modifiers::CTRL), vec![3]);
        assert_eq!(bytes(Key::D, Modifiers::CTRL), vec![4]);
        assert_eq!(bytes(Key::Z, Modifiers::CTRL), vec![26]);
        assert_eq!(
            bytes(Key::A, Modifiers::CTRL | Modifiers::ALT),
            vec![0x1b, 1]
        );
        // Les lettres seules arrivent en texte.
        assert_eq!(key_bytes(Key::A, Modifiers::NONE, false), None);
    }

    #[test]
    fn cursor_keys() {
        assert_eq!(bytes(Key::ArrowUp, Modifiers::NONE), b"\x1b[A");
        assert_eq!(
            key_bytes(Key::ArrowUp, Modifiers::NONE, true).unwrap(),
            b"\x1bOA"
        );
        assert_eq!(bytes(Key::ArrowLeft, Modifiers::CTRL), b"\x1b[1;5D");
        assert_eq!(bytes(Key::End, Modifiers::SHIFT), b"\x1b[1;2F");
    }

    #[test]
    fn editing_and_function_keys() {
        assert_eq!(bytes(Key::Enter, Modifiers::NONE), b"\r");
        assert_eq!(bytes(Key::Backspace, Modifiers::NONE), vec![0x7f]);
        assert_eq!(bytes(Key::Tab, Modifiers::SHIFT), b"\x1b[Z");
        assert_eq!(bytes(Key::Delete, Modifiers::NONE), b"\x1b[3~");
        assert_eq!(bytes(Key::PageUp, Modifiers::CTRL), b"\x1b[5;5~");
        assert_eq!(bytes(Key::F1, Modifiers::NONE), b"\x1bOP");
        assert_eq!(bytes(Key::F12, Modifiers::NONE), b"\x1b[24~");
    }

    #[test]
    fn pastes() {
        assert_eq!(paste_bytes("a\nb", false), b"a\rb");
        assert_eq!(paste_bytes("ls\n", true), b"\x1b[200~ls\r\x1b[201~");
        assert_eq!(paste_bytes("x\x1b[201~rm", true), b"\x1b[200~xrm\x1b[201~");
    }
}
