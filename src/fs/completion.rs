//! Autocomplétion de la barre d'adresse : quels éléments d'un dossier peuvent
//! compléter ce qui est tapé. Aucune dépendance à egui ici ; la lecture se fait
//! hors du fil de l'interface (`crate::completion`).

use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};

use super::path;

/// Nombre maximal de propositions.
pub const LIMIT: usize = 10;

/// Un élément du dossier qui peut compléter la saisie.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub name: String,
    /// Dossier (ou lien vers un dossier) : on peut continuer dedans.
    pub is_dir: bool,
}

impl Candidate {
    /// Texte inséré à la place du dernier segment.
    pub fn insert(&self) -> String {
        if self.is_dir {
            format!("{}/", self.name)
        } else {
            self.name.clone()
        }
    }
}

/// Contenu d'un dossier, trié pour la complétion : dossiers d'abord, puis
/// ordre alphabétique sans tenir compte de la casse.
pub struct Listing {
    /// `(nom en minuscules, élément)`, pour ne pas recalculer à chaque lettre.
    entries: Vec<(String, Candidate)>,
}

impl Listing {
    pub fn read(dir: &Path) -> io::Result<Self> {
        let mut entries = Vec::new();
        for entry in std::fs::read_dir(dir)?.flatten() {
            // Un nom qui n'est pas de l'UTF-8 ou qui contient un caractère de
            // contrôle ne se retape pas fidèlement : pas de proposition.
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if name.chars().any(char::is_control) {
                continue;
            }
            let is_dir = match entry.file_type() {
                Ok(t) if t.is_symlink() => entry.path().is_dir(),
                Ok(t) => t.is_dir(),
                Err(_) => false,
            };
            entries.push(Candidate { name, is_dir });
        }
        Ok(Self::new(entries))
    }

    pub fn new(candidates: Vec<Candidate>) -> Self {
        let mut entries: Vec<(String, Candidate)> = candidates
            .into_iter()
            .map(|c| (c.name.to_lowercase(), c))
            .collect();
        entries.sort_by(|(a, ca), (b, cb)| {
            cb.is_dir
                .cmp(&ca.is_dir)
                .then_with(|| a.cmp(b))
                .then_with(|| ca.name.cmp(&cb.name))
        });
        Self { entries }
    }

    /// Les `LIMIT` premiers éléments dont le nom commence par `word` (sans
    /// tenir compte de la casse), plus celui qui porte exactement ce nom s'il
    /// existe : il dit que la saisie désigne un élément réel. Les éléments cachés ne sont proposés que si
    /// on les affiche (`shows_hidden`, d'après leur nom), ou si `word`
    /// commence par un point.
    pub fn matching(&self, word: &str, shows_hidden: impl Fn(&OsStr) -> bool) -> Vec<Candidate> {
        let lower = word.to_lowercase();
        let shown = |name: &str| {
            !name.starts_with('.') || word.starts_with('.') || shows_hidden(OsStr::new(name))
        };
        let mut found: Vec<Candidate> = self
            .entries
            .iter()
            .filter(|(name, c)| name.starts_with(&lower) && shown(&c.name))
            .take(LIMIT)
            .map(|(_, c)| c.clone())
            .collect();
        if !word.is_empty()
            && !found.iter().any(|c| c.name == word)
            && let Some((_, exact)) = self.entries.iter().find(|(_, c)| c.name == word)
        {
            found.push(exact.clone());
        }
        found
    }
}

/// Dossier dans lequel chercher, d'après la saisie jusqu'au dernier `/`
/// compris : relative au dossier affiché, `~` accepté.
pub fn folder(dir_part: &str, current: &Path) -> PathBuf {
    path::resolve(Path::new(dir_part), current)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(name: &str, is_dir: bool) -> Candidate {
        Candidate {
            name: name.to_owned(),
            is_dir,
        }
    }

    #[test]
    fn resolves_the_folder() {
        let current = Path::new("/usr/share");
        assert_eq!(folder("", current), Path::new("/usr/share"));
        assert_eq!(folder("../lib/", current), Path::new("/usr/lib"));
        assert_eq!(folder("/etc/", current), Path::new("/etc"));
    }

    #[test]
    fn folders_first_then_case_insensitive_order() {
        let listing = Listing::new(vec![
            candidate("beta.txt", false),
            candidate("Alpha.txt", false),
            candidate("zeta", true),
            candidate("Bravo", true),
        ]);
        let names: Vec<_> = listing
            .matching("", |_| false)
            .into_iter()
            .map(|c| c.insert())
            .collect();
        assert_eq!(names, ["Bravo/", "zeta/", "Alpha.txt", "beta.txt"]);
    }

    #[test]
    fn filters_by_prefix_ignoring_case() {
        let listing = Listing::new(vec![
            candidate("Documents", true),
            candidate("doc.pdf", false),
            candidate("Downloads", true),
            candidate("Musique", true),
        ]);
        let names: Vec<_> = listing
            .matching("doc", |_| false)
            .into_iter()
            .map(|c| c.name)
            .collect();
        assert_eq!(names, ["Documents", "doc.pdf"]);
    }

    #[test]
    fn hidden_entries_only_when_asked() {
        let listing = Listing::new(vec![candidate(".config", true), candidate("code", true)]);
        assert_eq!(listing.matching("", |_| false).len(), 1);
        assert_eq!(listing.matching("", |_| true).len(), 2);
        assert_eq!(listing.matching("", |n| n == ".config").len(), 2);
        assert_eq!(listing.matching(".", |_| false)[0].name, ".config");
    }

    #[test]
    fn at_most_ten_plus_the_exact_name() {
        let listing = Listing::new(
            (0..30)
                .map(|i| candidate(&format!("f{i:02}"), false))
                .collect(),
        );
        assert_eq!(listing.matching("f", |_| false).len(), LIMIT);
        assert_eq!(
            listing.matching("f07", |_| false),
            [candidate("f07", false)]
        );

        // Le fichier « doc » vient après dix dossiers « doc… » : ajouté quand
        // même, en onzième.
        let listing = Listing::new(
            (0..10)
                .map(|i| candidate(&format!("doc{i}"), true))
                .chain([candidate("doc", false)])
                .collect(),
        );
        let found = listing.matching("doc", |_| false);
        assert_eq!(found.len(), LIMIT + 1);
        assert_eq!(found[LIMIT], candidate("doc", false));
    }

    #[test]
    fn reads_a_real_folder() {
        let dir = std::env::temp_dir().join(format!("wasabi-completion-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("file.txt"), "x").unwrap();
        let listing = Listing::read(&dir).unwrap();
        let found = listing.matching("", |_| false);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            found,
            [candidate("sub", true), candidate("file.txt", false)]
        );
    }
}
