//! Mise en forme des valeurs affichées.

use std::time::SystemTime;

use chrono::{DateTime, Local};

/// Taille lisible, à la française : `1,5 Ko`.
pub fn size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["Ko", "Mo", "Go", "To", "Po"];
    if bytes < 1024 {
        return format!("{bytes} octet{}", if bytes > 1 { "s" } else { "" });
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1023.95 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit]).replace('.', ",")
}

pub fn date(time: Option<SystemTime>) -> String {
    time.map(|t| {
        DateTime::<Local>::from(t)
            .format("%d/%m/%Y %H:%M")
            .to_string()
    })
    .unwrap_or_default()
}

/// Nombre entier en groupes de trois chiffres, à la française :
/// `1 234 567` (espaces insécables).
pub fn grouped(value: u64) -> String {
    let digits = value.to_string();
    let mut text = String::with_capacity(digits.len() * 2);
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            text.push('\u{A0}');
        }
        text.push(digit);
    }
    text
}

/// `0o754` devient `rwxr-xr--`.
pub fn permissions(mode: u32) -> String {
    "rwxrwxrwx"
        .chars()
        .enumerate()
        .map(|(i, c)| if mode & (0o400 >> i) != 0 { c } else { '-' })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_values() {
        assert_eq!(size(1), "1 octet");
        assert_eq!(size(1536), "1,5 Ko");
        assert_eq!(size(1024 * 1024 - 1), "1,0 Mo");
        assert_eq!(permissions(0o754), "rwxr-xr--");
        assert_eq!(grouped(7), "7");
        assert_eq!(grouped(1536), "1\u{A0}536");
        assert_eq!(grouped(1234567), "1\u{A0}234\u{A0}567");
    }
}
