//! Aide intégrée : le manuel de `manuel/` (Markdown et captures), inclus dans
//! le programme par `build.rs` et présenté comme une aide HTML de
//! Windows 98 (sommaire, index, recherche). Seul `images.rs` dépend d'egui.

mod embedded;
pub mod images;
pub mod markdown;
pub mod search;

use std::sync::LazyLock;

use markdown::{Block, Inline, Target};
use search::{Hit, IndexEntry, Section};

/// Page d'accueil : le sommaire du manuel.
pub const HOME: &str = "README.md";

/// Page du manuel analysée.
pub struct Page {
    pub name: &'static str,
    /// Premier titre de la page (« 2. La fenêtre principale »).
    pub title: String,
    pub blocks: Vec<Block>,
    sections: Vec<Section>,
}

/// Livre du sommaire : un chapitre et les parties de sa page.
pub struct Chapter {
    /// Titre donné par le sommaire, sans numéro.
    pub title: String,
    pub page: &'static str,
    /// Parties de premier niveau (`##`) : titre et ancre.
    pub topics: Vec<(String, String)>,
}

pub struct Manual {
    pages: Vec<Page>,
    pub chapters: Vec<Chapter>,
    pub index: Vec<IndexEntry>,
}

/// Le manuel, analysé à la première demande (quelques millisecondes, sans
/// lecture du disque).
pub fn manual() -> &'static Manual {
    static MANUAL: LazyLock<Manual> = LazyLock::new(|| Manual::new(embedded::PAGES));
    &MANUAL
}

/// Octets d'une capture du manuel (`images/x.png`).
pub fn image(source: &str) -> Option<&'static [u8]> {
    embedded::IMAGES
        .binary_search_by(|(name, _)| (*name).cmp(source))
        .ok()
        .map(|i| embedded::IMAGES[i].1)
}

/// Dimensions d'une capture en pixels, lues dans l'en-tête PNG sans la
/// décoder : la page garde sa mise en page pendant le décodage.
pub fn image_size(source: &str) -> Option<[u32; 2]> {
    let header = image(source)?.get(16..24)?;
    let width = u32::from_be_bytes(header[0..4].try_into().ok()?);
    let height = u32::from_be_bytes(header[4..8].try_into().ok()?);
    Some([width, height])
}

impl Manual {
    fn new(sources: &'static [(&'static str, &'static str)]) -> Self {
        let pages: Vec<Page> = sources
            .iter()
            .map(|&(name, source)| {
                let blocks = markdown::parse(name, source);
                let sections = search::sections(&blocks);
                let title = sections
                    .first()
                    .map_or_else(|| name.to_owned(), |s| s.title.clone());
                Page {
                    name,
                    title,
                    blocks,
                    sections,
                }
            })
            .collect();
        let chapters = chapters(&pages);
        let mut index: Vec<IndexEntry> = pages
            .iter()
            .filter(|page| page.name != HOME)
            .flat_map(|page| search::index_entries(page.name, &page.title, &page.sections))
            .collect();
        search::sort_index(&mut index);
        Self {
            pages,
            chapters,
            index,
        }
    }

    pub fn page(&self, name: &str) -> Option<&Page> {
        self.pages.iter().find(|page| page.name == name)
    }

    pub fn search(&self, query: &str) -> Vec<Hit> {
        search::search(
            self.pages
                .iter()
                .map(|p| (p.name, p.title.as_str(), p.sections.as_slice())),
            query,
        )
    }
}

/// Chapitres de la liste qui suit le titre « Sommaire » de l'accueil : le
/// premier lien de chaque élément.
fn chapters(pages: &[Page]) -> Vec<Chapter> {
    let Some(home) = pages.iter().find(|p| p.name == HOME) else {
        return Vec::new();
    };
    let list = home
        .blocks
        .iter()
        .skip_while(|b| !matches!(b, Block::Heading { anchor, .. } if anchor == "sommaire"))
        .find_map(|b| match b {
            Block::List { items, .. } => Some(items),
            _ => None,
        });
    let Some(items) = list else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let Some(Block::Paragraph(content)) = item.first() else {
                return None;
            };
            let (title, target) = first_link(content)?;
            let page = pages.iter().find(|p| p.name == target)?;
            let topics = page
                .sections
                .iter()
                .filter(|s| s.level == 2)
                .map(|s| (s.title.clone(), s.anchor.clone()))
                .collect();
            Some(Chapter {
                title,
                page: page.name,
                topics,
            })
        })
        .collect()
}

/// Texte et page du premier lien vers une page du manuel.
fn first_link(content: &[Inline]) -> Option<(String, String)> {
    content.iter().find_map(|inline| match inline {
        Inline::Text {
            text,
            link: Some(Target::Page { page, .. }),
            ..
        } => Some((text.clone(), page.clone())),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tout bloc de `blocks`, listes, citations et tableaux compris.
    fn inlines(blocks: &[Block], out: &mut Vec<Inline>) {
        for block in blocks {
            match block {
                Block::Heading { content, .. } | Block::Paragraph(content) => {
                    out.extend(content.iter().cloned())
                }
                Block::List { items, .. } => {
                    for item in items {
                        inlines(item, out);
                    }
                }
                Block::Quote(blocks) => inlines(blocks, out),
                Block::Table { head, rows } => {
                    for cell in head.iter().chain(rows.iter().flatten()) {
                        out.extend(cell.iter().cloned());
                    }
                }
                Block::Code(_) | Block::Rule => {}
            }
        }
    }

    #[test]
    fn every_chapter_is_in_the_table_of_contents() {
        let manual = manual();
        assert!(manual.chapters.len() >= 16);
        for page in &manual.pages {
            assert!(
                page.name == HOME || manual.chapters.iter().any(|c| c.page == page.name),
                "{} absent du sommaire",
                page.name
            );
        }
        assert_eq!(manual.chapters[0].title, "Installer et lancer");
        assert!(!manual.chapters[1].topics.is_empty());
    }

    /// Les liens du manuel mènent à une page et à un titre qui existent, ses
    /// images sont intégrées et toute image intégrée sert.
    #[test]
    fn links_and_images_resolve() {
        let manual = manual();
        let mut used = std::collections::HashSet::new();
        for page in &manual.pages {
            let mut all = Vec::new();
            inlines(&page.blocks, &mut all);
            for inline in all {
                match inline {
                    Inline::Image { source, .. } => {
                        assert!(image(&source).is_some(), "{} : {source}", page.name);
                        used.insert(source);
                    }
                    Inline::Text {
                        link:
                            Some(Target::Page {
                                page: target,
                                anchor,
                            }),
                        ..
                    } => {
                        let found = manual.page(&target);
                        assert!(found.is_some(), "{} → {target}", page.name);
                        if let (Some(found), Some(anchor)) = (found, anchor) {
                            assert!(
                                found.sections.iter().any(|s| s.anchor == anchor),
                                "{} → {target}#{anchor}",
                                page.name
                            );
                        }
                    }
                    _ => {}
                }
            }
        }
        for (name, _) in embedded::IMAGES {
            assert!(used.contains(*name), "{name} n'est citée nulle part");
        }
    }

    #[test]
    fn image_sizes_come_from_the_header() {
        for (name, bytes) in embedded::IMAGES {
            let decoded = ::image::load_from_memory(bytes).unwrap();
            assert_eq!(
                image_size(name),
                Some([decoded.width(), decoded.height()]),
                "{name}"
            );
        }
    }

    #[test]
    fn search_finds_the_terminal() {
        let hits = manual().search("terminal integre");
        assert!(hits.iter().any(|h| h.page == "08-terminal.md"));
    }
}
