//! Coloration syntaxique (`syntect`, avec les syntaxes étendues de `bat`),
//! et changements depuis le dernier commit.

use std::ops::Range;
use std::path::Path;

use syntect::easy::HighlightLines;
use syntect::parsing::{SyntaxReference, SyntaxSet};
use two_face::theme::{EmbeddedLazyThemeSet, EmbeddedThemeName};

use super::diff::{self, DiffLine, LineChange};

/// Morceau de ligne d'une seule couleur ; `None` = couleur normale du texte.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub color: Option<[u8; 3]>,
    pub text: String,
    /// Partie changée d'une ligne remplacée (surlignée).
    pub changed: bool,
}

impl Span {
    fn plain(color: Option<[u8; 3]>, text: &str) -> Self {
        Self {
            color,
            text: text.to_owned(),
            changed: false,
        }
    }
}

/// Lignes d'un texte, chacune en morceaux colorés, sans fin de ligne.
type Lines = Vec<Vec<Span>>;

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
    /// Nature de chaque ligne quand le texte montre ses changements depuis
    /// le dernier commit ; vide sinon.
    pub changes: Vec<LineChange>,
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
        let (syntax, wrap) = self.style(path, text);
        let spans = syntax
            .and_then(|syntax| self.colorize(syntax, text, usize::MAX, dark))
            .map(|lines| {
                let mut spans: Vec<Span> = Vec::new();
                let ends = text.split_inclusive('\n').map(|l| l.ends_with('\n'));
                for (line, newline) in lines.into_iter().zip(ends) {
                    for span in line {
                        push(&mut spans, span);
                    }
                    if newline {
                        push(&mut spans, Span::plain(None, "\n"));
                    }
                }
                spans
            })
            .unwrap_or_else(|| vec![Span::plain(None, text)]);
        Snippet {
            spans,
            wrap,
            truncated: false,
            changes: Vec::new(),
        }
    }

    /// Le nouveau texte, avec ses lignes ajoutées et les lignes retirées de
    /// l'ancien, au plus `max_lines` lignes et environ `max_bytes` octets.
    pub fn changes(
        &self,
        path: &Path,
        old: &str,
        new: &str,
        dark: bool,
        (max_lines, max_bytes): (usize, u64),
    ) -> Snippet {
        let mut lines = diff::lines(old, new);
        let old_lines: Vec<&str> = old.lines().collect();
        let new_lines: Vec<&str> = new.lines().collect();
        let source = |line: &DiffLine| match line.change {
            LineChange::Removed => old_lines.get(line.line),
            _ => new_lines.get(line.line),
        };
        let mut bytes = 0;
        let shown = lines
            .iter()
            .take(max_lines)
            .take_while(|line| {
                bytes += source(line).map_or(0, |l| l.len() as u64 + 1);
                bytes <= max_bytes
            })
            .count();
        let truncated = shown < lines.len();
        lines.truncate(shown.max(1).min(lines.len()));

        // Chaque version est colorée en entier jusqu'à sa dernière ligne
        // montrée : la coloration d'une ligne dépend de celles d'avant.
        let (syntax, wrap) = self.style(path, new);
        let last = |change: fn(&LineChange) -> bool| {
            lines
                .iter()
                .filter(|l| change(&l.change))
                .map(|l| l.line + 1)
                .max()
                .unwrap_or(0)
        };
        let old_spans = self.lines(syntax, old, last(|c| *c == LineChange::Removed), dark);
        let new_spans = self.lines(syntax, new, last(|c| *c != LineChange::Removed), dark);

        let mut spans = Vec::new();
        let mut changes = Vec::new();
        for line in &lines {
            let source = match line.change {
                LineChange::Removed => &old_spans,
                _ => &new_spans,
            };
            if let Some(parts) = source.get(line.line) {
                mark(parts, &line.changed, &mut spans);
            }
            push(&mut spans, Span::plain(None, "\n"));
            changes.push(line.change);
        }
        Snippet {
            spans,
            wrap,
            truncated,
            changes,
        }
    }

    /// Syntaxe à colorer (aucune pour du texte courant), et passage à la
    /// ligne.
    fn style(&self, path: &Path, text: &str) -> (Option<&SyntaxReference>, bool) {
        let syntax = self.syntax_for(path, text);
        let plain = syntax.is_none_or(|s| s.name == "Plain Text");
        let wrap = plain || syntax.is_some_and(|s| s.name.starts_with("Markdown"));
        (syntax.filter(|_| !plain), wrap)
    }

    /// Les `count` premières lignes, colorées si possible.
    fn lines(
        &self,
        syntax: Option<&SyntaxReference>,
        text: &str,
        count: usize,
        dark: bool,
    ) -> Lines {
        syntax
            .and_then(|syntax| self.colorize(syntax, text, count, dark))
            .unwrap_or_else(|| {
                text.lines()
                    .take(count)
                    .map(|line| vec![Span::plain(None, line)])
                    .collect()
            })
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

    /// Les `count` premières lignes, sans leur fin de ligne.
    fn colorize(
        &self,
        syntax: &SyntaxReference,
        text: &str,
        count: usize,
        dark: bool,
    ) -> Option<Lines> {
        let theme = self.themes.get(if dark {
            EmbeddedThemeName::OneHalfDark
        } else {
            EmbeddedThemeName::InspiredGithub
        });
        let mut highlighter = HighlightLines::new(syntax, theme);
        let mut lines = Vec::new();
        for line in text.split_inclusive('\n').take(count) {
            let mut spans: Vec<Span> = Vec::new();
            for (style, part) in highlighter.highlight_line(line, &self.syntaxes).ok()? {
                let part = part.trim_end_matches(['\n', '\r']);
                if !part.is_empty() {
                    let c = style.foreground;
                    push(&mut spans, Span::plain(Some([c.r, c.g, c.b]), part));
                }
            }
            lines.push(spans);
        }
        Some(lines)
    }
}

/// Ajoute `span`, fusionné avec le précédent s'il a le même aspect.
fn push(spans: &mut Vec<Span>, span: Span) {
    match spans.last_mut() {
        Some(last) if last.color == span.color && last.changed == span.changed => {
            last.text += &span.text;
        }
        _ => spans.push(span),
    }
}

/// Copie les morceaux d'une ligne dans `out`, coupés là où commencent et
/// finissent les parties changées (`changed`, en octets de la ligne).
fn mark(parts: &[Span], changed: &[Range<usize>], out: &mut Vec<Span>) {
    let mut start = 0;
    for part in parts {
        let end = start + part.text.len();
        let mut cuts = vec![start, end];
        for range in changed {
            cuts.extend(
                [range.start, range.end]
                    .into_iter()
                    .filter(|&c| c > start && c < end),
            );
        }
        cuts.sort_unstable();
        cuts.dedup();
        for pair in cuts.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let Some(text) = part.text.get(from - start..to - start) else {
                continue;
            };
            push(
                out,
                Span {
                    color: part.color,
                    text: text.to_owned(),
                    changed: changed.iter().any(|r| r.start <= from && to <= r.end),
                },
            );
        }
        start = end;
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

    #[test]
    fn shows_removed_lines_and_changed_words() {
        let highlighter = Highlighter::new();
        let old = "fn a() {}\nlet x = 1;\nfin\n";
        let new = "fn a() {}\nlet x = 22;\nfin\najout\n";
        let snippet = highlighter.changes(Path::new("a.rs"), old, new, false, (100, 1000));
        let joined: String = snippet.spans.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(joined, "fn a() {}\nlet x = 1;\nlet x = 22;\nfin\najout\n");
        use LineChange::*;
        assert_eq!(snippet.changes, [Same, Removed, Added, Same, Added]);
        let changed: Vec<&str> = snippet
            .spans
            .iter()
            .filter(|s| s.changed)
            .map(|s| s.text.as_str())
            .collect();
        assert_eq!(changed, ["1", "22"]);
        assert!(!snippet.truncated);

        let short = highlighter.changes(Path::new("a.txt"), old, new, false, (2, 1000));
        assert_eq!(short.changes, [Same, Removed]);
        assert!(short.truncated);
    }
}
