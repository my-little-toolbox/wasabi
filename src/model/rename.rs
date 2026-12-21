//! Renommer un ou plusieurs éléments : contrôle d'un nom, règles du
//! renommage en masse, noms obtenus et ordre des renommages. Ni egui ni
//! disque : ce qui existe déjà est donné par l'appelant, et le disque
//! refuse de toute façon d'écraser (`fs/rename.rs`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::fs::paste::extension_start;

/// Longueur maximale d'un nom sous Linux, en octets.
const NAME_MAX: usize = 255;

/// Raison pour laquelle `name` ne peut pas être un nom de fichier.
pub fn check_name(name: &str) -> Result<(), &'static str> {
    if name.trim().is_empty() {
        Err("le nom est vide")
    } else if name == "." || name == ".." {
        Err("« . » et « .. » sont réservés")
    } else if name.contains('/') {
        Err("le nom ne peut pas contenir « / »")
    } else if name.contains('\0') {
        Err("le nom contient un caractère interdit")
    } else if name.len() > NAME_MAX {
        Err("le nom est trop long (255 octets au plus)")
    } else {
        Ok(())
    }
}

/// Un élément à renommer.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub path: PathBuf,
    /// Nom actuel ; `None` s'il n'est pas de l'UTF-8 : il ne se renomme pas
    /// ici, sa version affichée n'étant qu'approchée.
    pub name: Option<String>,
    pub is_dir: bool,
}

impl Item {
    /// Lit le nom dans le chemin.
    pub fn new(path: PathBuf, is_dir: bool) -> Self {
        let name = path.file_name().and_then(|n| n.to_str()).map(str::to_owned);
        Self { path, name, is_dir }
    }

    /// Longueur du nom sans son extension, en caractères (un dossier n'en a
    /// pas) : la partie choisie d'emblée dans le champ du nom.
    pub fn stem_chars(&self) -> usize {
        let Some(name) = &self.name else {
            return 0;
        };
        let end = if self.is_dir {
            name.len()
        } else {
            extension_start(name.as_bytes())
        };
        name[..end].chars().count()
    }
}

/// Ce que fait le renommage en masse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// Remplace un texte par un autre.
    #[default]
    Replace,
    /// Ajoute un texte avant et après le nom.
    Affix,
    /// Un nom commun suivi d'un numéro, dans l'ordre de la liste.
    Number,
    /// Change la casse.
    Case,
}

impl Mode {
    pub const ALL: [Self; 4] = [Self::Replace, Self::Affix, Self::Number, Self::Case];

    pub fn label(self) -> &'static str {
        match self {
            Self::Replace => "Remplacer",
            Self::Affix => "Ajouter",
            Self::Number => "Numéroter",
            Self::Case => "Casse",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Case {
    #[default]
    Lower,
    Upper,
    /// Une majuscule au début de chaque mot.
    Title,
}

impl Case {
    pub const ALL: [Self; 3] = [Self::Lower, Self::Upper, Self::Title];

    pub fn label(self) -> &'static str {
        match self {
            Self::Lower => "minuscules",
            Self::Upper => "MAJUSCULES",
            Self::Title => "Majuscule À Chaque Mot",
        }
    }
}

/// Règle du renommage en masse. Tous les champs sont gardés : changer de
/// mode et y revenir retrouve ce qui était saisi.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub mode: Mode,
    pub find: String,
    pub replace: String,
    pub match_case: bool,
    pub prefix: String,
    pub suffix: String,
    /// Nom commun des éléments numérotés.
    pub base: String,
    pub start: u32,
    /// Nombre minimal de chiffres (zéros devant).
    pub digits: u8,
    pub case: Case,
    /// La règle s'applique aussi à l'extension (`.jpg`) des fichiers.
    pub extension: bool,
}

impl Default for Rule {
    fn default() -> Self {
        Self {
            mode: Mode::default(),
            find: String::new(),
            replace: String::new(),
            match_case: false,
            prefix: String::new(),
            suffix: String::new(),
            base: String::new(),
            start: 1,
            digits: 2,
            case: Case::default(),
            extension: false,
        }
    }
}

impl Rule {
    pub const MAX_DIGITS: u8 = 9;

    /// Nouveau nom du `index`-ième élément (dans l'ordre de la liste).
    /// `None` : son nom actuel n'est pas lisible.
    pub fn apply(&self, item: &Item, index: usize) -> Option<String> {
        let name = item.name.as_deref()?;
        let split = if self.extension || item.is_dir {
            name.len()
        } else {
            extension_start(name.as_bytes())
        };
        let (stem, extension) = name.split_at(split);
        let stem = match self.mode {
            Mode::Replace => replace_all(stem, &self.find, &self.replace, self.match_case),
            Mode::Affix => format!("{}{stem}{}", self.prefix, self.suffix),
            Mode::Number => {
                let number = u64::from(self.start) + index as u64;
                let width = usize::from(self.digits.min(Self::MAX_DIGITS));
                format!("{}{number:0width$}", self.base)
            }
            Mode::Case => change_case(stem, self.case),
        };
        Some(stem + extension)
    }
}

/// Remplace chaque occurrence de `find` (rien si `find` est vide).
fn replace_all(text: &str, find: &str, with: &str, match_case: bool) -> String {
    if find.is_empty() {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(end) = match_at(rest, find, match_case) {
            out.push_str(with);
            rest = &rest[end..];
        } else {
            let mut chars = rest.chars();
            out.extend(chars.next());
            rest = chars.as_str();
        }
    }
    out
}

/// Si `text` commence par `find`, longueur (en octets de `text`) de la
/// partie qui correspond.
fn match_at(text: &str, find: &str, match_case: bool) -> Option<usize> {
    let same = |a: char, b: char| a == b || (!match_case && a.to_lowercase().eq(b.to_lowercase()));
    let mut text_chars = text.char_indices();
    for wanted in find.chars() {
        let (_, found) = text_chars.next()?;
        if !same(found, wanted) {
            return None;
        }
    }
    Some(text_chars.next().map_or(text.len(), |(i, _)| i))
}

fn change_case(text: &str, case: Case) -> String {
    match case {
        Case::Lower => text.to_lowercase(),
        Case::Upper => text.to_uppercase(),
        Case::Title => {
            let mut out = String::with_capacity(text.len());
            let mut word_start = true;
            for c in text.chars() {
                if word_start {
                    out.extend(c.to_uppercase());
                } else {
                    out.extend(c.to_lowercase());
                }
                word_start = !c.is_alphanumeric() && c != '\'' && c != '’';
            }
            out
        }
    }
}

/// Pourquoi un élément ne peut pas prendre son nouveau nom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// Nom actuel qui n'est pas de l'UTF-8.
    Unreadable,
    Invalid(&'static str),
    /// Un autre élément de la liste prendrait le même nom.
    Duplicate,
    /// Un élément qui reste en place porte déjà ce nom.
    Taken,
    /// Les éléments échangeraient leurs noms en boucle.
    Cycle,
}

impl Problem {
    pub fn describe(self) -> &'static str {
        match self {
            Self::Unreadable => "nom actuel illisible (pas en UTF-8)",
            Self::Invalid(reason) => reason,
            Self::Duplicate => "deux éléments auraient ce nom",
            Self::Taken => "ce nom est déjà pris",
            Self::Cycle => "échange de noms en boucle",
        }
    }
}

/// Un élément et ce qu'il deviendrait.
#[derive(Debug, Clone, PartialEq)]
pub struct Planned {
    pub path: PathBuf,
    /// Nom actuel, tel qu'affiché.
    pub old: String,
    /// Nouveau nom (l'actuel s'il est illisible).
    pub new: String,
    pub problem: Option<Problem>,
}

impl Planned {
    pub fn changes(&self) -> bool {
        self.old != self.new
    }
}

/// Noms obtenus et ordre des renommages.
#[derive(Debug, Clone, Default)]
pub struct Plan {
    /// Dans l'ordre des éléments donnés.
    pub items: Vec<Planned>,
    /// Indices des éléments à renommer, dans l'ordre où le faire : dans une
    /// chaîne (`2 → 3`, `1 → 2`), celui qui libère un nom passe d'abord.
    order: Vec<usize>,
}

impl Plan {
    /// `new_names[i]` : nouveau nom de `items[i]` (`None` : illisible).
    /// `exists` : ce chemin est-il déjà pris (contenu du dossier connu) ?
    pub fn new(
        items: &[Item],
        new_names: Vec<Option<String>>,
        exists: impl Fn(&Path) -> bool,
    ) -> Self {
        let mut planned: Vec<Planned> = items
            .iter()
            .zip(new_names)
            .map(|(item, new)| {
                let old = item.name.clone().unwrap_or_else(|| {
                    item.path
                        .file_name()
                        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
                });
                let problem = match (&item.name, &new) {
                    (None, _) | (_, None) => Some(Problem::Unreadable),
                    (Some(old), Some(new)) if old != new => {
                        check_name(new).err().map(Problem::Invalid)
                    }
                    _ => None,
                };
                Planned {
                    path: item.path.clone(),
                    new: new.unwrap_or_else(|| old.clone()),
                    old,
                    problem,
                }
            })
            .collect();
        let target = |p: &Planned| p.path.with_file_name(&p.new);

        // Éléments qui changent de nom, par chemin actuel : leur nom se libère.
        let moving: HashMap<PathBuf, usize> = planned
            .iter()
            .enumerate()
            .filter(|(_, p)| p.changes() && p.problem.is_none())
            .map(|(i, p)| (p.path.clone(), i))
            .collect();
        let mut claims: HashMap<PathBuf, usize> = HashMap::new();
        for p in planned
            .iter()
            .filter(|p| p.changes() && p.problem.is_none())
        {
            *claims.entry(target(p)).or_default() += 1;
        }
        // Le nom suivant de la chaîne : l'élément qui occupe la cible.
        let mut next: Vec<Option<usize>> = vec![None; planned.len()];
        for (i, p) in planned.iter_mut().enumerate() {
            if !p.changes() || p.problem.is_some() {
                continue;
            }
            let to = p.path.with_file_name(&p.new);
            if claims[&to] > 1 {
                p.problem = Some(Problem::Duplicate);
            } else if let Some(&j) = moving.get(&to) {
                next[i] = Some(j);
            } else if exists(&to) {
                p.problem = Some(Problem::Taken);
            }
        }

        // Parcours des chaînes : le bout d'abord. Une boucle ne se défait pas
        // sans nom temporaire : refusée, comme ce qui attend un élément qui
        // ne bouge pas.
        const NEW: u8 = 0;
        const OPEN: u8 = 1;
        const DONE: u8 = 2;
        let mut state = vec![NEW; planned.len()];
        let mut order = Vec::new();
        for first in 0..planned.len() {
            if state[first] != NEW || !planned[first].changes() || planned[first].problem.is_some()
            {
                continue;
            }
            let mut chain = Vec::new();
            let mut k = first;
            loop {
                state[k] = OPEN;
                chain.push(k);
                match next[k] {
                    Some(j) if state[j] == NEW && planned[j].problem.is_none() => k = j,
                    Some(j) if state[j] == OPEN => {
                        let start = chain.iter().position(|&c| c == j).unwrap_or(0);
                        for &c in &chain[start..] {
                            planned[c].problem = Some(Problem::Cycle);
                        }
                        break;
                    }
                    _ => break,
                }
            }
            for &k in chain.iter().rev() {
                state[k] = DONE;
                if planned[k].problem.is_none()
                    && next[k].is_some_and(|j| planned[j].problem.is_some())
                {
                    planned[k].problem = Some(Problem::Taken);
                }
                if planned[k].problem.is_none() {
                    order.push(k);
                }
            }
        }
        Self {
            items: planned,
            order,
        }
    }

    /// Plan d'un renommage en masse.
    pub fn with_rule(items: &[Item], rule: &Rule, exists: impl Fn(&Path) -> bool) -> Self {
        let names = items
            .iter()
            .enumerate()
            .map(|(i, item)| rule.apply(item, i))
            .collect();
        Self::new(items, names, exists)
    }

    pub fn problems(&self) -> usize {
        self.items.iter().filter(|p| p.problem.is_some()).count()
    }

    /// Éléments qui changeraient de nom.
    pub fn changed(&self) -> usize {
        self.items.iter().filter(|p| p.changes()).count()
    }

    /// Possible : au moins un changement et aucun problème.
    pub fn is_ready(&self) -> bool {
        self.problems() == 0 && !self.order.is_empty()
    }

    /// Renommages à faire, dans l'ordre : chemin actuel, nouveau nom.
    pub fn renames(&self) -> Vec<(PathBuf, String)> {
        self.order
            .iter()
            .map(|&i| (self.items[i].path.clone(), self.items[i].new.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn file(name: &str) -> Item {
        Item::new(PathBuf::from("/d").join(name), false)
    }

    fn names(plan: &Plan) -> Vec<&str> {
        plan.items.iter().map(|p| p.new.as_str()).collect()
    }

    #[test]
    fn checks_names() {
        assert!(check_name("photo.jpg").is_ok());
        assert!(check_name(".cache").is_ok());
        for bad in ["", "  ", ".", "..", "a/b", "a\0b", &"x".repeat(256)] {
            assert!(check_name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn rules_keep_the_extension() {
        let item = file("Vacances été.tar.gz");
        let rule = |mode| Rule {
            mode,
            find: "ÉTÉ".into(),
            replace: "hiver".into(),
            prefix: "2026 - ".into(),
            suffix: " (copie)".into(),
            base: "Photo ".into(),
            case: Case::Upper,
            ..Rule::default()
        };
        let apply = |rule: Rule| rule.apply(&item, 4).unwrap();
        assert_eq!(apply(rule(Mode::Replace)), "Vacances hiver.tar.gz");
        assert_eq!(
            apply(rule(Mode::Affix)),
            "2026 - Vacances été (copie).tar.gz"
        );
        assert_eq!(apply(rule(Mode::Number)), "Photo 05.tar.gz");
        assert_eq!(apply(rule(Mode::Case)), "VACANCES ÉTÉ.tar.gz");
        let exact = Rule {
            match_case: true,
            ..rule(Mode::Replace)
        };
        assert_eq!(apply(exact), "Vacances été.tar.gz");
        let whole = Rule {
            extension: true,
            ..rule(Mode::Case)
        };
        assert_eq!(apply(whole), "VACANCES ÉTÉ.TAR.GZ");
        let title = Rule {
            case: Case::Title,
            ..rule(Mode::Case)
        };
        assert_eq!(
            title.apply(&file("l'été_à paris.txt"), 0).unwrap(),
            "L'été_À Paris.txt"
        );
        // Un dossier n'a pas d'extension ; un fichier caché non plus.
        let folder = Item::new(PathBuf::from("/d/a.b"), true);
        assert_eq!(
            rule(Mode::Affix).apply(&folder, 0).unwrap(),
            "2026 - a.b (copie)"
        );
        assert_eq!(
            rule(Mode::Affix).apply(&file(".bashrc"), 0).unwrap(),
            "2026 - .bashrc (copie)"
        );
    }

    #[test]
    fn replaces_every_occurrence() {
        assert_eq!(replace_all("aXaxa", "x", "-", false), "a-a-a");
        assert_eq!(replace_all("aXaxa", "x", "-", true), "aXa-a");
        assert_eq!(replace_all("abc", "", "-", false), "abc");
        assert_eq!(replace_all("ééé", "éé", "e", false), "eé");
    }

    #[test]
    fn stem_is_selected_first() {
        assert_eq!(file("été.tar.gz").stem_chars(), 3);
        assert_eq!(file(".bashrc").stem_chars(), 7);
        assert_eq!(Item::new(PathBuf::from("/d/a.b"), true).stem_chars(), 3);
    }

    #[test]
    fn refuses_what_would_overwrite() {
        let items = [file("a.txt"), file("b.txt"), file("c.txt")];
        let on_disk: HashSet<PathBuf> = ["a.txt", "b.txt", "c.txt", "autre.txt"]
            .iter()
            .map(|n| PathBuf::from("/d").join(n))
            .collect();
        let exists = |p: &Path| on_disk.contains(p);
        let plan = |names: [&str; 3]| {
            let names = names.iter().map(|n| Some(n.to_string())).collect();
            Plan::new(&items, names, exists)
        };
        let problems = |plan: &Plan| plan.items.iter().map(|p| p.problem).collect::<Vec<_>>();

        // Un nom pris par un élément qui reste.
        let taken = plan(["autre.txt", "b.txt", "c.txt"]);
        assert_eq!(problems(&taken), [Some(Problem::Taken), None, None]);
        assert!(!taken.is_ready());
        // Deux fois le même nom.
        let twice = plan(["x.txt", "x.txt", "c.txt"]);
        assert_eq!(problems(&twice)[..2], [Some(Problem::Duplicate); 2]);
        // Échange en boucle.
        let swap = plan(["b.txt", "a.txt", "c.txt"]);
        assert_eq!(problems(&swap)[..2], [Some(Problem::Cycle); 2]);
        // Nom invalide ; rien qui change.
        assert!(matches!(
            plan(["a/b", "b.txt", "c.txt"]).items[0].problem,
            Some(Problem::Invalid(_))
        ));
        assert!(!plan(["a.txt", "b.txt", "c.txt"]).is_ready());
        // Attendre un élément qui ne peut pas bouger, c'est être bloqué.
        let blocked = plan(["b.txt", "autre.txt", "c.txt"]);
        assert_eq!(problems(&blocked)[..2], [Some(Problem::Taken); 2]);
    }

    #[test]
    fn chains_free_names_first() {
        // Numéroter 1, 2, 3 en 2, 3, 4 : le dernier doit partir d'abord.
        let items = [file("1"), file("2"), file("3")];
        let rule = Rule {
            mode: Mode::Number,
            start: 2,
            digits: 1,
            ..Rule::default()
        };
        let exists = |p: &Path| ["1", "2", "3"].iter().any(|n| p == Path::new("/d").join(n));
        let plan = Plan::with_rule(&items, &rule, exists);
        assert_eq!(names(&plan), ["2", "3", "4"]);
        assert!(plan.is_ready());
        assert_eq!(
            plan.renames(),
            [
                (PathBuf::from("/d/3"), "4".to_owned()),
                (PathBuf::from("/d/2"), "3".to_owned()),
                (PathBuf::from("/d/1"), "2".to_owned()),
            ]
        );
    }

    #[test]
    fn unchanged_items_are_skipped() {
        let items = [file("a.txt"), file("B.txt")];
        let rule = Rule {
            mode: Mode::Case,
            ..Rule::default()
        };
        let exists = |p: &Path| p == Path::new("/d/a.txt") || p == Path::new("/d/B.txt");
        let plan = Plan::with_rule(&items, &rule, exists);
        assert_eq!(plan.changed(), 1);
        assert_eq!(
            plan.renames(),
            [(PathBuf::from("/d/B.txt"), "b.txt".to_owned())]
        );
    }
}
