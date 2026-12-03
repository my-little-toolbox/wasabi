//! Index (titres de toutes les pages) et recherche en texte intégral, sans
//! tenir compte de la casse ni des accents. Le manuel tient en mémoire et
//! fait quelques centaines de Ko : une recherche le parcourt en entier.

use super::markdown::{Block, Inline, plain_text};

/// Partie d'une page, de son titre au titre suivant : unité de la recherche.
#[derive(Debug, Clone)]
pub struct Section {
    pub title: String,
    pub anchor: String,
    pub level: u8,
    /// Titre et texte, repliés par `fold`.
    text: String,
}

/// Entrée de l'index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexEntry {
    pub term: String,
    pub page: &'static str,
    pub anchor: Option<String>,
    /// Titre de la page, pour distinguer deux entrées du même nom.
    pub context: String,
    key: String,
}

/// Résultat d'une recherche.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub page: &'static str,
    pub anchor: String,
    pub title: String,
    pub page_title: String,
}

/// Minuscules sans accents : « Écrire » et « ecrire » se rejoignent.
pub fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            'à' | 'â' | 'ä' | 'á' => folded.push('a'),
            'é' | 'è' | 'ê' | 'ë' => folded.push('e'),
            'î' | 'ï' | 'í' => folded.push('i'),
            'ô' | 'ö' | 'ó' => folded.push('o'),
            'ù' | 'û' | 'ü' | 'ú' => folded.push('u'),
            'ÿ' => folded.push('y'),
            'ç' => folded.push('c'),
            'œ' => folded.push_str("oe"),
            'æ' => folded.push_str("ae"),
            '’' => folded.push('\''),
            c => folded.push(c),
        }
    }
    folded
}

/// Découpe une page en parties, une par titre.
pub fn sections(blocks: &[Block]) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    for block in blocks {
        if let Block::Heading {
            level,
            anchor,
            content,
        } = block
        {
            let title = plain_text(content);
            sections.push(Section {
                text: fold(&title),
                title,
                anchor: anchor.clone(),
                level: *level,
            });
        } else if let Some(section) = sections.last_mut() {
            section.text.push(' ');
            collect(block, &mut section.text);
        }
    }
    sections
}

/// Ajoute à `out` le texte replié de `block`.
fn collect(block: &Block, out: &mut String) {
    let mut add = |inlines: &[Inline]| {
        out.push_str(&fold(&plain_text(inlines)));
        out.push(' ');
    };
    match block {
        Block::Heading { content, .. } | Block::Paragraph(content) => add(content),
        Block::Table { head, rows } => {
            for cell in head.iter().chain(rows.iter().flatten()) {
                add(cell);
            }
        }
        Block::Code(code) => {
            out.push_str(&fold(code));
            out.push(' ');
        }
        Block::List { items, .. } => {
            for block in items.iter().flatten() {
                collect(block, out);
            }
        }
        Block::Quote(blocks) => {
            for block in blocks {
                collect(block, out);
            }
        }
        Block::Rule => {}
    }
}

/// Entrées de l'index d'une page : son titre (sans numéro de chapitre) et
/// ceux de ses parties.
pub fn index_entries(
    page: &'static str,
    page_title: &str,
    sections: &[Section],
) -> Vec<IndexEntry> {
    sections
        .iter()
        .map(|section| {
            let (term, anchor) = if section.level == 1 {
                (strip_number(&section.title).to_owned(), None)
            } else {
                (section.title.clone(), Some(section.anchor.clone()))
            };
            IndexEntry {
                key: fold(&term),
                term,
                page,
                anchor,
                context: page_title.to_owned(),
            }
        })
        .collect()
}

/// Trie l'index (sans tenir compte des accents) et retire les doublons.
pub fn sort_index(entries: &mut Vec<IndexEntry>) {
    entries.sort_by(|a, b| a.key.cmp(&b.key).then_with(|| a.context.cmp(&b.context)));
    entries.dedup_by(|a, b| a.key == b.key && a.page == b.page && a.anchor == b.anchor);
}

/// Entrées de l'index contenant `query` (toutes si elle est vide).
pub fn filter_index<'a>(entries: &'a [IndexEntry], query: &str) -> Vec<&'a IndexEntry> {
    let query = fold(query.trim());
    entries.iter().filter(|e| e.key.contains(&query)).collect()
}

/// « 2. La fenêtre principale » → « La fenêtre principale ».
pub fn strip_number(title: &str) -> &str {
    match title.split_once(". ") {
        Some((number, rest)) if number.chars().all(|c| c.is_ascii_digit()) => rest,
        _ => title,
    }
}

/// Parties qui contiennent tous les mots de `query`, les plus pertinentes
/// d'abord (mots dans le titre, puis nombre d'occurrences).
pub fn search<'a>(
    pages: impl Iterator<Item = (&'static str, &'a str, &'a [Section])>,
    query: &str,
) -> Vec<Hit> {
    let folded = fold(query);
    let words: Vec<&str> = folded.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(usize, Hit)> = Vec::new();
    for (page, page_title, sections) in pages {
        for section in sections {
            if !words.iter().all(|w| section.text.contains(w)) {
                continue;
            }
            let title = fold(&section.title);
            let score: usize = words
                .iter()
                .map(|w| section.text.matches(w).count() + 20 * usize::from(title.contains(w)))
                .sum();
            scored.push((
                score,
                Hit {
                    page,
                    anchor: section.anchor.clone(),
                    title: strip_number(&section.title).to_owned(),
                    page_title: strip_number(page_title).to_owned(),
                },
            ));
        }
    }
    // Tri stable : à score égal, l'ordre du manuel.
    scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    scored.into_iter().map(|(_, hit)| hit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::help::markdown::parse;

    #[test]
    fn folding_ignores_case_and_accents() {
        assert_eq!(fold("Écrire un THÈME, cœur"), "ecrire un theme, coeur");
    }

    #[test]
    fn titles_lose_their_number() {
        assert_eq!(strip_number("12. Thèmes"), "Thèmes");
        assert_eq!(strip_number("Ctrl. Maj"), "Ctrl. Maj");
    }

    #[test]
    fn search_needs_every_word_and_ranks_titles_first() {
        let blocks = parse(
            "p.md",
            "# 1. Page\n\nIntro.\n\n## Corbeille\n\nVider.\n\n## Autre\n\nLa corbeille se vide ici.\n",
        );
        let sections = sections(&blocks);
        let pages = || std::iter::once(("p.md", "1. Page", sections.as_slice()));
        let hits = search(pages(), "CORBEILLE");
        let titles: Vec<_> = hits.iter().map(|h| h.title.as_str()).collect();
        assert_eq!(titles, ["Corbeille", "Autre"]);
        assert_eq!(hits[0].anchor, "corbeille");
        assert_eq!(search(pages(), "corbeille ici").len(), 1);
        assert!(search(pages(), "  ").is_empty());
    }

    #[test]
    fn index_is_sorted_without_accents() {
        let blocks = parse("p.md", "# 3. Zèbre\n\n## Écran\n\n## Dossier\n");
        let sections = sections(&blocks);
        let mut index = index_entries("p.md", "3. Zèbre", &sections);
        sort_index(&mut index);
        let terms: Vec<_> = index.iter().map(|e| e.term.as_str()).collect();
        assert_eq!(terms, ["Dossier", "Écran", "Zèbre"]);
        assert_eq!(index[2].anchor, None);
        let found: Vec<_> = filter_index(&index, "ecr")
            .iter()
            .map(|e| &e.term)
            .collect();
        assert_eq!(found, ["Écran"]);
    }
}
