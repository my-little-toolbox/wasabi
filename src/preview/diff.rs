//! Changements d'un texte depuis le dernier commit, ligne par ligne comme
//! sur les forges (GitHub, GitLab) : lignes ajoutées, lignes retirées
//! intercalées à leur place, et mots changés dans une ligne remplacée.

use std::ops::Range;
use std::time::Duration;

use similar::{Algorithm, ChangeTag, DiffTag, TextDiff, TextDiffConfig};

/// Au-delà, le calcul s'arrête sur un résultat moins fin (mais juste).
const TIMEOUT: Duration = Duration::from_millis(500);
/// Deux lignes appariées dont moins de la moitié est commune n'ont pas de
/// mots surlignés : elles sont simplement différentes.
const MIN_RATIO: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineChange {
    Same,
    Added,
    Removed,
}

/// Une ligne à afficher.
#[derive(Debug, PartialEq, Eq)]
pub struct DiffLine {
    pub change: LineChange,
    /// Numéro (depuis 0) dans l'ancien texte pour une ligne retirée, dans le
    /// nouveau sinon.
    pub line: usize,
    /// Parties changées (octets de la ligne, fin de ligne exclue) d'une
    /// ligne remplacée par une ligne semblable ; vide sinon.
    pub changed: Vec<Range<usize>>,
}

impl DiffLine {
    fn new(change: LineChange, line: usize) -> Self {
        Self {
            change,
            line,
            changed: Vec::new(),
        }
    }
}

/// Myers, comme `git diff` par défaut, borné dans le temps.
fn config() -> TextDiffConfig {
    let mut config = TextDiff::configure();
    config.algorithm(Algorithm::Myers).timeout(TIMEOUT);
    config
}

/// Toutes les lignes du nouveau texte, avec les lignes retirées de l'ancien
/// à leur place (avant les lignes ajoutées qui les remplacent).
pub fn lines(old: &str, new: &str) -> Vec<DiffLine> {
    let diff = config().diff_lines(old, new);
    let old_lines: Vec<&str> = old.lines().collect();
    let new_lines: Vec<&str> = new.lines().collect();

    let mut result = Vec::new();
    // Bloc de lignes retirées et ajoutées entre deux lignes communes.
    let mut removed = 0..0;
    let mut added = 0..0;
    for op in diff.ops() {
        let (tag, old_range, new_range) = op.as_tag_tuple();
        if tag == DiffTag::Equal {
            replace(&old_lines, &new_lines, &removed, &added, &mut result);
            result.extend(
                new_range
                    .clone()
                    .map(|n| DiffLine::new(LineChange::Same, n)),
            );
            removed = old_range.end..old_range.end;
            added = new_range.end..new_range.end;
        } else {
            removed.end = old_range.end;
            added.end = new_range.end;
        }
    }
    replace(&old_lines, &new_lines, &removed, &added, &mut result);
    result
}

/// Lignes retirées puis ajoutées. Comme sur GitHub, la n-ième retirée est
/// appariée à la n-ième ajoutée : si elles se ressemblent, leurs mots
/// changés sont surlignés.
fn replace(
    old: &[&str],
    new: &[&str],
    removed: &Range<usize>,
    added: &Range<usize>,
    out: &mut Vec<DiffLine>,
) {
    let first = out.len();
    out.extend(
        removed
            .clone()
            .map(|o| DiffLine::new(LineChange::Removed, o)),
    );
    out.extend(added.clone().map(|n| DiffLine::new(LineChange::Added, n)));
    for (pair, (o, n)) in removed.clone().zip(added.clone()).enumerate() {
        let (Some(before), Some(after)) = (old.get(o), new.get(n)) else {
            continue;
        };
        if let Some((gone, came)) = words(before, after) {
            out[first + pair].changed = gone;
            out[first + removed.len() + pair].changed = came;
        }
    }
}

/// Parties changées d'une ligne, en octets.
type Parts = Vec<Range<usize>>;

/// Parties retirées de `before` et ajoutées dans `after`, mot à mot ;
/// `None` si les deux lignes ont trop peu en commun.
fn words(before: &str, after: &str) -> Option<(Parts, Parts)> {
    let diff = config().diff_unicode_words(before, after);
    if diff.ratio() < MIN_RATIO {
        return None;
    }
    let (mut gone, mut came) = (Vec::new(), Vec::new());
    let (mut in_before, mut in_after) = (0, 0);
    for change in diff.iter_all_changes() {
        let len = change.value().len();
        match change.tag() {
            ChangeTag::Equal => {
                in_before += len;
                in_after += len;
            }
            ChangeTag::Delete => {
                extend(&mut gone, in_before..in_before + len, before);
                in_before += len;
            }
            ChangeTag::Insert => {
                extend(&mut came, in_after..in_after + len, after);
                in_after += len;
            }
        }
    }
    Some((gone, came))
}

/// Ajoute `range`, réuni au précédent s'il n'en est séparé que par des
/// blancs : « a b » plutôt que « a » et « b ».
fn extend(ranges: &mut Vec<Range<usize>>, range: Range<usize>, line: &str) {
    if let Some(last) = ranges.last_mut()
        && line
            .get(last.end..range.start)
            .is_some_and(|gap| gap.trim().is_empty())
    {
        last.end = range.end;
        return;
    }
    ranges.push(range);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nature, numéro, parties changées en couples (début, fin).
    type Summary = (LineChange, usize, Vec<(usize, usize)>);

    fn summary(old: &str, new: &str) -> Vec<Summary> {
        lines(old, new)
            .into_iter()
            .map(|l| {
                let changed = l.changed.iter().map(|r| (r.start, r.end)).collect();
                (l.change, l.line, changed)
            })
            .collect()
    }

    #[test]
    fn interleaves_removed_lines_and_marks_changed_words() {
        use LineChange::*;
        let old = "un\nlet x = 1;\ntrois\nquatre\n";
        let new = "un\nlet x = 2;\ntrois\ncinq\nsix\n";
        assert_eq!(
            summary(old, new),
            [
                (Same, 0, vec![]),
                (Removed, 1, vec![(8, 9)]),
                (Added, 1, vec![(8, 9)]),
                (Same, 2, vec![]),
                (Removed, 3, vec![]),
                (Added, 3, vec![]),
                (Added, 4, vec![]),
            ]
        );
    }

    #[test]
    fn pairs_a_changed_line_followed_by_additions() {
        use LineChange::*;
        let old = "fn main() {\n    println!(\"a\");\n}\n";
        let new = "fn main() {\n    println!(\"a b\");\n}\n\nmod tests {\n}\n";
        let changes: Vec<_> = summary(old, new).into_iter().map(|l| l.0).collect();
        // Comme `git diff` : l'accolade commune est la dernière.
        assert_eq!(changes, [Same, Removed, Added, Added, Added, Added, Same]);
        assert!(!summary(old, new)[2].2.is_empty(), "mots changés surlignés");
    }

    #[test]
    fn new_text_is_all_added() {
        let all = summary("", "a\nb");
        assert_eq!(all.len(), 2);
        assert!(
            all.iter()
                .all(|(c, _, w)| *c == LineChange::Added && w.is_empty())
        );
        assert!(
            summary("a\n", "a\n")
                .iter()
                .all(|l| l.0 == LineChange::Same)
        );
    }
}
