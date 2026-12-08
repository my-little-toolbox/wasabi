//! Lit le début d'un fichier et décide s'il s'agit de texte.

use std::fs::OpenOptions;
use std::io::{self, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

/// Quantité de texte lue pour un aperçu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub bytes: u64,
    pub lines: usize,
    /// Au-delà, la ligne est coupée (fichiers minifiés).
    pub columns: usize,
}

/// La zone d'information ne montre que le début : inutile de lire davantage.
pub const HEAD: Limits = Limits {
    bytes: 32 * 1024,
    lines: 40,
    columns: 200,
};

/// Mode « aperçu » : le fichier entier, dans la limite de ce que la
/// coloration et l'affichage traitent sans faire attendre.
pub const FULL: Limits = Limits {
    bytes: 256 * 1024,
    lines: 20_000,
    columns: 1_000,
};

/// Changements depuis le dernier commit : les deux versions sont comparées
/// en entier, puis seul le début est montré (selon `HEAD` ou `FULL`).
pub const DIFF_BYTES: u64 = 1024 * 1024;

/// Pour comparer les versions : tout le texte, lignes coupées comme `limits`.
pub fn whole(limits: Limits) -> Limits {
    Limits {
        bytes: DIFF_BYTES,
        lines: usize::MAX,
        columns: limits.columns,
    }
}

/// Texte prêt à afficher.
#[derive(Debug, PartialEq)]
pub struct Text {
    pub text: String,
    /// Le fichier continue au-delà des limites.
    pub truncated: bool,
}

/// Début d'un fichier texte, prêt à afficher (tabulations remplacées, sans
/// caractères de contrôle), ou `None` si le contenu est binaire.
///
/// `known_text` : l'extension annonce du texte, un autre encodage que UTF-8
/// est alors toléré.
pub fn head(path: &Path, known_text: bool, limits: Limits) -> io::Result<Option<Text>> {
    // Non bloquant : un tube nommé apparu entre-temps ne fige pas la lecture.
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32)
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    file.take(limits.bytes).read_to_end(&mut bytes)?;
    Ok(text(&bytes, known_text, limits))
}

/// Comme `head`, pour un contenu déjà lu (version commitée).
pub fn text(bytes: &[u8], known_text: bool, limits: Limits) -> Option<Text> {
    let cut = bytes.len() as u64 >= limits.bytes;
    let bytes = &bytes[..bytes.len().min(limits.bytes as usize)];
    decode(bytes, cut, known_text).map(|text| {
        let (text, more_lines) = tidy(&text, limits);
        Text {
            text,
            truncated: cut || more_lines,
        }
    })
}

fn decode(bytes: &[u8], truncated: bool, known_text: bool) -> Option<String> {
    // UTF-16 avec marque d'ordre des octets.
    let utf16 = |data: &[u8], from: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = data.as_chunks::<2>().0.iter().map(|&p| from(p)).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => return Some(utf16(rest, u16::from_le_bytes)),
        [0xFE, 0xFF, rest @ ..] => return Some(utf16(rest, u16::from_be_bytes)),
        _ => {}
    }

    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    // Un PDF commence comme du texte mais ne se lit pas.
    if bytes.contains(&0) || bytes.starts_with(b"%PDF") {
        return None;
    }
    let controls = bytes
        .iter()
        .filter(|&&b| b < 32 && !matches!(b, b'\t' | b'\n' | b'\r' | 0x0C | 0x1B))
        .count();
    if controls * 100 > bytes.len() {
        return None;
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => Some(text.to_owned()),
        // Dernier caractère coupé par la limite de lecture.
        Err(e) if truncated && e.error_len().is_none() => {
            Some(String::from_utf8_lossy(&bytes[..e.valid_up_to()]).into_owned())
        }
        Err(_) if known_text => Some(String::from_utf8_lossy(bytes).into_owned()),
        Err(_) => None,
    }
}

/// Rend aussi `true` si des lignes ont été laissées de côté.
fn tidy(text: &str, limits: Limits) -> (String, bool) {
    let mut out = String::new();
    let mut lines = text.lines();
    for line in lines.by_ref().take(limits.lines) {
        let mut column = 0;
        for c in line.chars() {
            if column >= limits.columns {
                break;
            }
            if c == '\t' {
                let spaces = 4 - column % 4;
                out.extend(std::iter::repeat_n(' ', spaces));
                column += spaces;
            } else if !c.is_control() {
                out.push(c);
                column += 1;
            }
        }
        out.push('\n');
    }
    (out, lines.next().is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separates_text_from_binary() {
        assert_eq!(decode(b"abc\n", false, false).unwrap(), "abc\n");
        assert_eq!(decode(b"\xEF\xBB\xBFabc", false, false).unwrap(), "abc");
        assert_eq!(decode(b"\xFF\xFEa\0b\0", false, false).unwrap(), "ab");
        assert!(decode(b"ELF\0\0", false, true).is_none());
        assert!(decode(b"%PDF-1.7\n", false, false).is_none());
        // Latin-1 : accepté seulement si l'extension annonce du texte.
        assert!(decode(b"caf\xE9", false, false).is_none());
        assert!(decode(b"caf\xE9", false, true).is_some());
        // Caractère coupé en fin de lecture.
        assert_eq!(decode(b"ab\xC3", true, false).unwrap(), "ab");
    }

    #[test]
    fn expands_tabs_and_limits_size() {
        assert_eq!(
            tidy("a\tb\r\n\u{1b}c", HEAD),
            ("a   b\nc\n".to_owned(), false)
        );
        let long = "x".repeat(1000);
        assert_eq!(tidy(&long, HEAD).0.len(), HEAD.columns + 1);
        let (text, more) = tidy(&"l\n".repeat(100), HEAD);
        assert_eq!(text.lines().count(), HEAD.lines);
        assert!(more);
        assert!(!tidy(&"l\n".repeat(100), FULL).1);
    }
}
