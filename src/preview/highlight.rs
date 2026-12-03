//! Coloration syntaxique (`syntect`, avec les syntaxes étendues de `bat`).

use std::path::Path;

use syntect::easy::HighlightLines;
use syntect::parsing::{SyntaxReference, SyntaxSet};
use two_face::theme::{EmbeddedLazyThemeSet, EmbeddedThemeName};

/// Morceau de ligne d'une seule couleur ; `None` = couleur normale du texte.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub color: Option<[u8; 3]>,
    pub text: String,
}

/// Début d'un fichier, prêt à dessiner.
#[derive(Debug)]
pub struct Snippet {
    /// Les fins de ligne sont incluses dans les morceaux.
    pub spans: Vec<Span>,
    /// Texte courant : les lignes longues passent à la ligne. Le code, lui,
    /// est coupé au bord pour garder son indentation.
    pub wrap: bool,
    /// Le fichier continue au-delà de ce qui a été lu.
    pub truncated: bool,
}

/// Définitions chargées une fois (le chargement prend un instant).
pub struct Highlighter {
    syntaxes: SyntaxSet,
    themes: EmbeddedLazyThemeSet,
}

impl Highlighter {
    pub fn new() -> Self {
        Self {
            syntaxes: two_face::syntax::extra_newlines(),
            themes: two_face::theme::extra(),
        }
    }

    pub fn snippet(&self, path: &Path, text: &str, dark: bool) -> Snippet {
        let syntax = self.syntax_for(path, text);
        let plain = syntax.is_none_or(|s| s.name == "Plain Text");
        let wrap = plain || syntax.is_some_and(|s| s.name.starts_with("Markdown"));
        let spans = syntax
            .filter(|_| !plain)
            .and_then(|syntax| self.colorize(syntax, text, dark))
            .unwrap_or_else(|| {
                vec![Span {
                    color: None,
                    text: text.to_owned(),
                }]
            });
        Snippet {
            spans,
            wrap,
            truncated: false,
        }
    }

    /// D'après le nom complet (Makefile…), l'extension, puis la première ligne
    /// (`#!/usr/bin/env python3`…).
    fn syntax_for(&self, path: &Path, text: &str) -> Option<&SyntaxReference> {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        self.syntaxes
            .find_syntax_by_extension(name)
            .or_else(|| self.syntaxes.find_syntax_by_extension(extension))
            .or_else(|| {
                let lower = extension.to_ascii_lowercase();
                self.syntaxes.find_syntax_by_extension(&lower)
            })
            .or_else(|| {
                self.syntaxes
                    .find_syntax_by_first_line(text.lines().next().unwrap_or(""))
            })
    }

    fn colorize(&self, syntax: &SyntaxReference, text: &str, dark: bool) -> Option<Vec<Span>> {
        let theme = self.themes.get(if dark {
            EmbeddedThemeName::OneHalfDark
        } else {
            EmbeddedThemeName::InspiredGithub
        });
        let mut lines = HighlightLines::new(syntax, theme);
        let mut spans: Vec<Span> = Vec::new();
        for line in text.split_inclusive('\n') {
            for (style, part) in lines.highlight_line(line, &self.syntaxes).ok()? {
                let c = style.foreground;
                let color = Some([c.r, c.g, c.b]);
                match spans.last_mut() {
                    Some(last) if last.color == color => last.text += part,
                    _ => spans.push(Span {
                        color,
                        text: part.to_owned(),
                    }),
                }
            }
        }
        Some(spans)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_code_but_not_plain_text() {
        let highlighter = Highlighter::new();
        let colors = |name: &str, text: &str| {
            let snippet = highlighter.snippet(Path::new(name), text, false);
            let joined: String = snippet.spans.iter().map(|s| s.text.as_str()).collect();
            assert_eq!(joined, text, "{name} : texte modifié");
            let mut colors: Vec<_> = snippet.spans.iter().filter_map(|s| s.color).collect();
            colors.sort_unstable();
            colors.dedup();
            (colors.len(), snippet.wrap)
        };
        for (name, text) in [
            ("a.rs", "fn main() { let x = \"y\"; } // z\n"),
            ("Cargo.toml", "[a]\nb = \"c\" # d\n"),
            ("a.ts", "const a: number = 1; // b\n"),
            ("Makefile", "all: x\n\techo \"a\" # b\n"),
            ("script", "#!/usr/bin/env python3\nprint('a')  # b\n"),
        ] {
            let (count, wrap) = colors(name, text);
            assert!(count > 1 && !wrap, "{name} non coloré");
        }
        assert_eq!(colors("a.txt", "Bonjour fn let\n"), (0, true));
        assert_eq!(colors("sans-extension", "Bonjour\n"), (0, true));
        assert!(colors("a.md", "# Titre\ntexte\n").1);
    }
}
