//! Markdown d'une page du manuel → blocs à afficher, sans egui. Seul ce que
//! le manuel utilise est rendu : titres, paragraphes, listes, tableaux,
//! code, citations, images et liens (syntaxe de GitHub pour les tableaux).

use std::collections::HashMap;

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// Destination d'un lien.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// Page du manuel (nom de fichier), et titre visé dans la page.
    Page {
        page: String,
        anchor: Option<String>,
    },
    /// Adresse web, ouverte par le navigateur.
    Web(String),
    /// Fichier du dépôt hors du manuel (`../README.md`) : sans objet dans
    /// l'aide intégrée, affiché comme du texte.
    Outside(String),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Style {
    pub strong: bool,
    pub emphasis: bool,
    pub code: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inline {
    Text {
        text: String,
        style: Style,
        link: Option<Target>,
    },
    /// Image du manuel (`images/x.png`).
    Image { source: String, alt: String },
    /// Retour à la ligne forcé.
    Break,
}

/// Ligne d'un tableau : une suite d'éléments par cellule.
pub type Row = Vec<Vec<Inline>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Heading {
        level: u8,
        /// Ancre à la manière de GitHub (`#barre-dadresse`).
        anchor: String,
        content: Vec<Inline>,
    },
    Paragraph(Vec<Inline>),
    List {
        /// Numéro du premier élément d'une liste numérotée.
        start: Option<u64>,
        items: Vec<Vec<Block>>,
    },
    Code(String),
    Quote(Vec<Block>),
    Table {
        head: Row,
        rows: Vec<Row>,
    },
    Rule,
}

/// Analyse la page `page` (nom de fichier, pour résoudre ses liens).
pub fn parse(page: &str, source: &str) -> Vec<Block> {
    let mut builder = Builder {
        page,
        stack: vec![Container::Blocks(Vec::new())],
        inlines: Vec::new(),
        style: Style::default(),
        links: Vec::new(),
        image: None,
        code: None,
        anchors: Anchors::default(),
    };
    for event in Parser::new_ext(source, Options::ENABLE_TABLES) {
        builder.event(event);
    }
    builder.flush();
    match builder.stack.pop() {
        Some(Container::Blocks(blocks)) => blocks,
        _ => Vec::new(),
    }
}

/// Texte brut d'une suite d'éléments (titre, index, recherche).
pub fn plain_text(inlines: &[Inline]) -> String {
    let mut text = String::new();
    for inline in inlines {
        match inline {
            Inline::Text { text: t, .. } => text.push_str(t),
            Inline::Image { alt, .. } => text.push_str(alt),
            Inline::Break => text.push(' '),
        }
    }
    text
}

/// Ancre d'un titre, comme GitHub : minuscules, ponctuation supprimée
/// (accents gardés), espaces remplacées par `-`.
pub fn slug(title: &str) -> String {
    title
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' '))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

/// Destination du lien `url` écrit dans la page `page`.
pub fn resolve(page: &str, url: &str) -> Target {
    if ["http://", "https://", "mailto:"]
        .iter()
        .any(|scheme| url.starts_with(scheme))
    {
        return Target::Web(url.to_owned());
    }
    let (path, anchor) = match url.split_once('#') {
        Some((path, anchor)) => (path, Some(anchor.to_owned())),
        None => (url, None),
    };
    if path.contains('/') {
        Target::Outside(url.to_owned())
    } else {
        Target::Page {
            page: if path.is_empty() { page } else { path }.to_owned(),
            anchor,
        }
    }
}

/// Ancres déjà données dans la page : un titre répété reçoit `-1`, `-2`…
#[derive(Default)]
struct Anchors(HashMap<String, usize>);

impl Anchors {
    fn next(&mut self, title: &str) -> String {
        let base = slug(title);
        let count = self.0.entry(base.clone()).or_insert(0);
        let anchor = if *count == 0 {
            base
        } else {
            format!("{base}-{count}")
        };
        *count += 1;
        anchor
    }
}

enum Container {
    /// Page, citation ou élément de liste.
    Blocks(Vec<Block>),
    Quote(Vec<Block>),
    List {
        start: Option<u64>,
        items: Vec<Vec<Block>>,
    },
    Table {
        head: Row,
        rows: Vec<Row>,
        row: Row,
    },
}

struct Builder<'a> {
    page: &'a str,
    stack: Vec<Container>,
    /// Texte du paragraphe, du titre ou de la cellule en cours.
    inlines: Vec<Inline>,
    style: Style,
    /// Liens ouverts (un lien ne s'imbrique pas, mais une image peut y être).
    links: Vec<Target>,
    /// Image en cours : source et texte de remplacement.
    image: Option<(String, String)>,
    code: Option<String>,
    anchors: Anchors,
}

impl Builder<'_> {
    fn event(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => self.text(&text, self.style),
            Event::Code(text) => self.text(
                &text,
                Style {
                    code: true,
                    ..self.style
                },
            ),
            Event::SoftBreak => self.text(" ", self.style),
            Event::HardBreak => self.inlines.push(Inline::Break),
            Event::Rule => {
                self.flush();
                self.blocks().push(Block::Rule);
            }
            _ => {}
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Paragraph | Tag::Heading { .. } => self.flush(),
            Tag::BlockQuote(_) => {
                self.flush();
                self.stack.push(Container::Quote(Vec::new()));
            }
            Tag::CodeBlock(_) => {
                self.flush();
                self.code = Some(String::new());
            }
            Tag::List(start) => {
                self.flush();
                self.stack.push(Container::List {
                    start,
                    items: Vec::new(),
                });
            }
            Tag::Item => self.stack.push(Container::Blocks(Vec::new())),
            Tag::Table(_) => {
                self.flush();
                self.stack.push(Container::Table {
                    head: Vec::new(),
                    rows: Vec::new(),
                    row: Vec::new(),
                });
            }
            Tag::Emphasis => self.style.emphasis = true,
            Tag::Strong => self.style.strong = true,
            Tag::Link { dest_url, .. } => self.links.push(resolve(self.page, &dest_url)),
            Tag::Image { dest_url, .. } => {
                self.image = Some((dest_url.into_string(), String::new()))
            }
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => {
                let content = std::mem::take(&mut self.inlines);
                if !content.is_empty() {
                    self.blocks().push(Block::Paragraph(content));
                }
            }
            TagEnd::Heading(level) => {
                let content = std::mem::take(&mut self.inlines);
                let anchor = self.anchors.next(&plain_text(&content));
                let level = match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    HeadingLevel::H4 => 4,
                    HeadingLevel::H5 => 5,
                    HeadingLevel::H6 => 6,
                };
                self.blocks().push(Block::Heading {
                    level,
                    anchor,
                    content,
                });
            }
            TagEnd::BlockQuote(_) => {
                self.flush();
                if let Some(Container::Quote(blocks)) = self.stack.pop() {
                    self.blocks().push(Block::Quote(blocks));
                }
            }
            TagEnd::CodeBlock => {
                if let Some(code) = self.code.take() {
                    let code = code.trim_end_matches('\n').to_owned();
                    self.blocks().push(Block::Code(code));
                }
            }
            TagEnd::Item => {
                self.flush();
                if let Some(Container::Blocks(item)) = self.stack.pop()
                    && let Some(Container::List { items, .. }) = self.stack.last_mut()
                {
                    items.push(item);
                }
            }
            TagEnd::List(_) => {
                if let Some(Container::List { start, items }) = self.stack.pop() {
                    self.blocks().push(Block::List { start, items });
                }
            }
            TagEnd::TableCell => {
                let cell = std::mem::take(&mut self.inlines);
                if let Some(Container::Table { row, .. }) = self.stack.last_mut() {
                    row.push(cell);
                }
            }
            TagEnd::TableHead => {
                if let Some(Container::Table { head, row, .. }) = self.stack.last_mut() {
                    *head = std::mem::take(row);
                }
            }
            TagEnd::TableRow => {
                if let Some(Container::Table { rows, row, .. }) = self.stack.last_mut() {
                    rows.push(std::mem::take(row));
                }
            }
            TagEnd::Table => {
                if let Some(Container::Table { head, rows, .. }) = self.stack.pop() {
                    self.blocks().push(Block::Table { head, rows });
                }
            }
            TagEnd::Emphasis => self.style.emphasis = false,
            TagEnd::Strong => self.style.strong = false,
            TagEnd::Link => {
                self.links.pop();
            }
            TagEnd::Image => {
                if let Some((source, alt)) = self.image.take() {
                    self.inlines.push(Inline::Image { source, alt });
                }
            }
            _ => {}
        }
    }

    fn text(&mut self, text: &str, style: Style) {
        if let Some(code) = &mut self.code {
            code.push_str(text);
            return;
        }
        if let Some((_, alt)) = &mut self.image {
            alt.push_str(text);
            return;
        }
        let link = self.links.last().cloned();
        // Un texte coupé par l'analyseur (apostrophe, entité) se recolle.
        if let Some(Inline::Text {
            text: previous,
            style: s,
            link: l,
        }) = self.inlines.last_mut()
            && *s == style
            && *l == link
        {
            previous.push_str(text);
            return;
        }
        self.inlines.push(Inline::Text {
            text: text.to_owned(),
            style,
            link,
        });
    }

    /// Texte resté hors d'un paragraphe (élément d'une liste serrée) : en
    /// fait un paragraphe avant le bloc suivant.
    fn flush(&mut self) {
        if !self.inlines.is_empty() && self.code.is_none() {
            let content = std::mem::take(&mut self.inlines);
            self.blocks().push(Block::Paragraph(content));
        }
    }

    /// Suite de blocs du conteneur en cours.
    fn blocks(&mut self) -> &mut Vec<Block> {
        if !matches!(
            self.stack.last(),
            Some(Container::Blocks(_) | Container::Quote(_))
        ) {
            // Bloc inattendu (dans un tableau) : rangé dans un élément.
            self.stack.push(Container::Blocks(Vec::new()));
        }
        match self.stack.last_mut() {
            Some(Container::Blocks(blocks) | Container::Quote(blocks)) => blocks,
            _ => unreachable!("conteneur de blocs ajouté juste avant"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Inline {
        Inline::Text {
            text: text.to_owned(),
            style: Style::default(),
            link: None,
        }
    }

    #[test]
    fn slugs_follow_github() {
        assert_eq!(slug("Barre d'adresse"), "barre-dadresse");
        assert_eq!(slug("Écrire un thème"), "écrire-un-thème");
        assert_eq!(slug("Couper / coller"), "couper--coller");
        assert_eq!(slug("`full_tree` et Ctrl+H"), "full_tree-et-ctrlh");
    }

    #[test]
    fn repeated_headings_get_a_number() {
        let blocks = parse("a.md", "## Exemple\n\n## Exemple\n");
        let anchors: Vec<_> = blocks
            .iter()
            .map(|b| match b {
                Block::Heading { anchor, .. } => anchor.as_str(),
                _ => "",
            })
            .collect();
        assert_eq!(anchors, ["exemple", "exemple-1"]);
    }

    #[test]
    fn links_are_resolved() {
        assert_eq!(
            resolve("02.md", "05-gerer.md#menu-contextuel"),
            Target::Page {
                page: "05-gerer.md".into(),
                anchor: Some("menu-contextuel".into())
            }
        );
        assert_eq!(
            resolve("02.md", "#barre"),
            Target::Page {
                page: "02.md".into(),
                anchor: Some("barre".into())
            }
        );
        assert_eq!(
            resolve("02.md", "https://rustup.rs"),
            Target::Web("https://rustup.rs".into())
        );
        assert_eq!(
            resolve("02.md", "../README.md#limites"),
            Target::Outside("../README.md#limites".into())
        );
    }

    #[test]
    fn tight_lists_tables_and_styles() {
        let source =
            "- un **gras**\n- deux\n\n| A | B |\n|---|---|\n| `x` | ![Alt](images/i.png) |\n";
        let blocks = parse("p.md", source);
        let Block::List { start: None, items } = &blocks[0] else {
            panic!("liste attendue : {blocks:?}");
        };
        assert_eq!(items.len(), 2);
        assert_eq!(
            items[0],
            [Block::Paragraph(vec![
                text("un "),
                Inline::Text {
                    text: "gras".into(),
                    style: Style {
                        strong: true,
                        ..Style::default()
                    },
                    link: None
                }
            ])]
        );
        let Block::Table { head, rows } = &blocks[1] else {
            panic!("tableau attendu : {blocks:?}");
        };
        assert_eq!(head, &[vec![text("A")], vec![text("B")]]);
        assert_eq!(
            rows[0][1],
            [Inline::Image {
                source: "images/i.png".into(),
                alt: "Alt".into()
            }]
        );
    }

    #[test]
    fn code_blocks_and_quotes() {
        let blocks = parse("p.md", "> note\n\n```bash\ncargo run\n```\n");
        assert_eq!(
            blocks,
            [
                Block::Quote(vec![Block::Paragraph(vec![text("note")])]),
                Block::Code("cargo run".into())
            ]
        );
    }

    #[test]
    fn link_text_keeps_its_target() {
        let blocks = parse("p.md", "Voir [la suite](02.md).");
        let Block::Paragraph(content) = &blocks[0] else {
            panic!();
        };
        assert!(matches!(
            &content[1],
            Inline::Text { text, link: Some(Target::Page { page, anchor: None }), .. }
                if text == "la suite" && page == "02.md"
        ));
    }
}
