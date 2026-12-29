//! Type MIME d'un fichier, d'après la base freedesktop (shared-mime-info) :
//! d'abord le nom (`globs2`), puis le contenu (`magic`, par
//! `tree_magic_mini`), comme le fait GIO. Aussi : alias et types parents
//! (`aliases`, `subclasses`), qui élargissent le choix des applications.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Type d'un dossier, au sens freedesktop.
pub const DIRECTORY: &str = "inode/directory";
/// Fichier sans type reconnu.
pub const UNKNOWN: &str = "application/octet-stream";

#[derive(Debug, Clone)]
struct Glob {
    weight: u32,
    mime: String,
    /// Longueur du motif : à poids égal, le plus long l'emporte.
    length: usize,
    case_sensitive: bool,
}

#[derive(Default)]
pub struct MimeDb {
    /// Noms exacts (en minuscules, sauf motif sensible à la casse).
    literals: HashMap<String, Vec<Glob>>,
    /// Motifs `*.ext` : clé `ext` (en minuscules, sauf motif sensible à la casse).
    extensions: HashMap<String, Vec<Glob>>,
    /// Autres motifs, avec jokers.
    patterns: Vec<(String, Glob)>,
    aliases: HashMap<String, String>,
    parents: HashMap<String, Vec<String>>,
    /// Icône propre à un type (`icons`), et icône générale (`generic-icons`).
    icons: HashMap<String, String>,
    generic_icons: HashMap<String, String>,
}

impl MimeDb {
    /// Base de `$XDG_DATA_HOME/mime` puis de chaque `$XDG_DATA_DIRS/mime`.
    pub fn load() -> Self {
        let mut db = Self::default();
        for dir in search_dirs() {
            db.add_dir(&dir);
        }
        db
    }

    fn add_dir(&mut self, dir: &Path) {
        let read = |name: &str| fs::read_to_string(dir.join(name)).unwrap_or_default();
        self.add_globs(&read("globs2"));
        self.add_aliases(&read("aliases"));
        self.add_subclasses(&read("subclasses"));
        add_icons(&mut self.icons, &read("icons"));
        add_icons(&mut self.generic_icons, &read("generic-icons"));
    }

    /// Lignes `poids:type:motif[:options]`.
    fn add_globs(&mut self, text: &str) {
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let mut fields = line.splitn(4, ':');
            let (Some(weight), Some(mime), Some(pattern)) =
                (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            let Ok(weight) = weight.parse() else {
                continue;
            };
            if pattern.is_empty() || mime == "__NOGLOBS__" {
                continue;
            }
            let case_sensitive = fields
                .next()
                .is_some_and(|f| f.split(',').any(|o| o == "cs"));
            let glob = Glob {
                weight,
                mime: mime.to_owned(),
                length: pattern.chars().count(),
                case_sensitive,
            };
            let key = |text: &str| {
                if case_sensitive {
                    text.to_owned()
                } else {
                    text.to_lowercase()
                }
            };
            let wild = |text: &str| text.contains(['*', '?', '[']);
            if !wild(pattern) {
                self.literals.entry(key(pattern)).or_default().push(glob);
            } else if let Some(ext) = pattern.strip_prefix("*.").filter(|e| !wild(e)) {
                self.extensions.entry(key(ext)).or_default().push(glob);
            } else {
                self.patterns.push((key(pattern), glob));
            }
        }
    }

    fn add_aliases(&mut self, text: &str) {
        for (alias, mime) in pairs(text) {
            self.aliases.entry(alias).or_insert(mime);
        }
    }

    fn add_subclasses(&mut self, text: &str) {
        for (child, parent) in pairs(text) {
            let parents = self.parents.entry(child).or_default();
            if !parents.contains(&parent) {
                parents.push(parent);
            }
        }
    }

    /// Noms de l'icône d'un type, du plus précis au plus général, comme GIO :
    /// `application-pdf`, puis `x-office-document`.
    pub fn icon_names(&self, mime: &str) -> Vec<String> {
        let generic = self.generic_icons.get(mime).cloned().unwrap_or_else(|| {
            let media = mime.split('/').next().unwrap_or(mime);
            format!("{media}-x-generic")
        });
        self.icons
            .get(mime)
            .cloned()
            .into_iter()
            .chain([mime.replace('/', "-"), generic])
            .collect()
    }

    /// Nom canonique d'un type (un alias désigne un autre type).
    pub fn unalias(&self, mime: &str) -> String {
        let lower = mime.to_ascii_lowercase();
        self.aliases.get(&lower).cloned().unwrap_or(lower)
    }

    /// Type d'après le nom seul.
    pub fn by_name(&self, name: &str) -> Option<String> {
        let lower = name.to_lowercase();
        let fits =
            |glob: &&Glob, key: &str| !glob.case_sensitive || key == name || name.ends_with(key);
        let mut found: Vec<&Glob> = Vec::new();
        for key in [name, lower.as_str()] {
            if let Some(globs) = self.literals.get(key) {
                found.extend(globs.iter().filter(|g| fits(g, key)));
            }
            // Chaque suffixe après un point : « a.tar.gz » donne « tar.gz » et « gz ».
            for (i, _) in key.match_indices('.') {
                let ext = &key[i + 1..];
                if let Some(globs) = self.extensions.get(ext) {
                    found.extend(globs.iter().filter(|g| fits(g, ext)));
                }
            }
        }
        for (pattern, glob) in &self.patterns {
            let subject = if glob.case_sensitive { name } else { &lower };
            if wildcard_match(pattern, subject) {
                found.push(glob);
            }
        }
        found
            .into_iter()
            .max_by_key(|g| (g.weight, g.length, g.case_sensitive))
            .map(|g| self.unalias(&g.mime))
    }

    /// Type d'un élément du disque. Seul un fichier ordinaire est lu (un
    /// tube nommé bloquerait).
    pub fn type_of(&self, path: &Path) -> String {
        let Ok(meta) = fs::metadata(path) else {
            return UNKNOWN.to_owned();
        };
        if meta.is_dir() {
            return DIRECTORY.to_owned();
        }
        if !meta.is_file() {
            return special_type(&meta).to_owned();
        }
        let name = path.file_name().map(|n| n.to_string_lossy());
        if let Some(mime) = name.and_then(|n| self.by_name(&n)) {
            return mime;
        }
        if meta.len() == 0 {
            return "text/plain".to_owned();
        }
        tree_magic_mini::from_filepath(path)
            .map(|m| self.unalias(m))
            .unwrap_or_else(|| UNKNOWN.to_owned())
    }

    /// `mime`, puis ses parents du plus proche au plus lointain. Un type
    /// `text/*` descend de `text/plain`. `application/octet-stream`, parent
    /// de tout, n'est pas ajouté : il proposerait n'importe quoi.
    pub fn lineage(&self, mime: &str) -> Vec<String> {
        let mut chain = vec![self.unalias(mime)];
        let mut i = 0;
        while let Some(current) = chain.get(i).cloned() {
            let mut parents = self.parents.get(&current).cloned().unwrap_or_default();
            if current.starts_with("text/") && current != "text/plain" {
                parents.push("text/plain".to_owned());
            }
            for parent in parents {
                let parent = self.unalias(&parent);
                if parent != UNKNOWN && !chain.contains(&parent) {
                    chain.push(parent);
                }
            }
            i += 1;
        }
        chain
    }
}

/// Lignes `type:icône` ; le premier dossier lu l'emporte.
fn add_icons(icons: &mut HashMap<String, String>, text: &str) {
    for (mime, icon) in text.lines().filter_map(|l| l.split_once(':')) {
        icons
            .entry(mime.to_owned())
            .or_insert_with(|| icon.trim().to_owned());
    }
}

fn special_type(meta: &fs::Metadata) -> &'static str {
    use std::os::unix::fs::FileTypeExt;
    let kind = meta.file_type();
    if kind.is_fifo() {
        "inode/fifo"
    } else if kind.is_socket() {
        "inode/socket"
    } else if kind.is_block_device() {
        "inode/blockdevice"
    } else if kind.is_char_device() {
        "inode/chardevice"
    } else {
        UNKNOWN
    }
}

/// Lignes « a b » des fichiers `aliases` et `subclasses`.
fn pairs(text: &str) -> impl Iterator<Item = (String, String)> + '_ {
    text.lines().filter_map(|line| {
        let (a, b) = line.trim().split_once(' ')?;
        Some((a.to_ascii_lowercase(), b.trim().to_ascii_lowercase()))
    })
}

/// Motif de nom de fichier : `*`, `?` et classes `[abc]`, `[a-z]`, `[!a]`.
fn wildcard_match(pattern: &str, name: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let name: Vec<char> = name.chars().collect();
    matches_from(&pattern, &name)
}

fn matches_from(pattern: &[char], name: &[char]) -> bool {
    match pattern.first() {
        None => name.is_empty(),
        Some('*') => (0..=name.len()).any(|skip| matches_from(&pattern[1..], &name[skip..])),
        Some('?') => !name.is_empty() && matches_from(&pattern[1..], &name[1..]),
        Some('[') => {
            let Some(close) = pattern.iter().skip(2).position(|&c| c == ']') else {
                return name.first() == Some(&'[') && matches_from(&pattern[1..], &name[1..]);
            };
            let class = &pattern[1..close + 2];
            let rest = &pattern[close + 3..];
            match name.first() {
                Some(&c) if in_class(class, c) => matches_from(rest, &name[1..]),
                _ => false,
            }
        }
        Some(&c) => name.first() == Some(&c) && matches_from(&pattern[1..], &name[1..]),
    }
}

fn in_class(class: &[char], c: char) -> bool {
    let (negated, class) = match class.first() {
        Some('!' | '^') => (true, &class[1..]),
        _ => (false, class),
    };
    let mut found = false;
    let mut i = 0;
    while i < class.len() {
        if i + 2 < class.len() && class[i + 1] == '-' {
            found |= (class[i]..=class[i + 2]).contains(&c);
            i += 3;
        } else {
            found |= class[i] == c;
            i += 1;
        }
    }
    found != negated
}

/// Dossiers de la base, du plus prioritaire au moins prioritaire.
fn search_dirs() -> Vec<PathBuf> {
    crate::fs::path::xdg_data_home()
        .into_iter()
        .chain(crate::fs::path::xdg_data_dirs())
        .map(|dir| dir.join("mime"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> MimeDb {
        let mut db = MimeDb::default();
        db.add_globs(
            "# commentaire\n\
             50:video/mp4:*.mp4\n\
             50:application/gzip:*.gz\n\
             55:application/x-compressed-tar:*.tar.gz\n\
             50:text/x-makefile:makefile\n\
             10:text/x-readme:readme*\n\
             50:text/x-c++src:*.C:cs\n\
             50:text/x-csrc:*.c\n\
             50:text/x-troff-man:*.[1-9]\n\
             50:application/x-old:*.old\n",
        );
        db.add_aliases("application/x-old application/x-new\n");
        db.add_subclasses(
            "application/x-compressed-tar application/gzip\n\
             text/x-csrc text/plain\n\
             text/x-makefile text/plain\n",
        );
        db
    }

    #[test]
    fn finds_types_by_name() {
        let db = sample();
        assert_eq!(db.by_name("Film.MP4").as_deref(), Some("video/mp4"));
        assert_eq!(
            db.by_name("a.tar.gz").as_deref(),
            Some("application/x-compressed-tar")
        );
        assert_eq!(db.by_name("a.gz").as_deref(), Some("application/gzip"));
        assert_eq!(db.by_name("Makefile").as_deref(), Some("text/x-makefile"));
        assert_eq!(db.by_name("README.md").as_deref(), Some("text/x-readme"));
        assert_eq!(db.by_name("ls.1").as_deref(), Some("text/x-troff-man"));
        assert_eq!(db.by_name("sans-extension"), None);
    }

    #[test]
    fn respects_case_sensitive_globs() {
        let db = sample();
        assert_eq!(db.by_name("a.C").as_deref(), Some("text/x-c++src"));
        assert_eq!(db.by_name("a.c").as_deref(), Some("text/x-csrc"));
    }

    #[test]
    fn resolves_aliases() {
        let db = sample();
        assert_eq!(db.by_name("x.old").as_deref(), Some("application/x-new"));
        assert_eq!(db.unalias("Application/X-Old"), "application/x-new");
    }

    #[test]
    fn lineage_goes_from_specific_to_general() {
        let db = sample();
        assert_eq!(
            db.lineage("application/x-compressed-tar"),
            ["application/x-compressed-tar", "application/gzip"]
        );
        assert_eq!(db.lineage("text/x-csrc"), ["text/x-csrc", "text/plain"]);
        // Tout texte descend de text/plain, même sans ligne `subclasses`.
        assert_eq!(db.lineage("text/x-rust"), ["text/x-rust", "text/plain"]);
        assert_eq!(db.lineage(UNKNOWN), [UNKNOWN]);
    }

    #[test]
    fn names_icons_from_specific_to_general() {
        let mut db = sample();
        add_icons(
            &mut db.generic_icons,
            "application/pdf:x-office-document\napplication/pdf:autre\n",
        );
        add_icons(&mut db.icons, "text/x-csrc:source-c\n");
        assert_eq!(
            db.icon_names("application/pdf"),
            ["application-pdf", "x-office-document"]
        );
        assert_eq!(
            db.icon_names("text/x-csrc"),
            ["source-c", "text-x-csrc", "text-x-generic"]
        );
    }

    #[test]
    fn wildcards() {
        assert!(wildcard_match("*.[1-9]", "ls.1"));
        assert!(!wildcard_match("*.[1-9]", "ls.x"));
        assert!(wildcard_match("[!a]b?", "xbc"));
        assert!(!wildcard_match("[!a]b?", "abc"));
        assert!(wildcard_match("*", ""));
    }

    #[test]
    fn reads_the_disk() {
        let dir = std::env::temp_dir().join(format!("wasabi-mime-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let empty = dir.join("vide");
        fs::write(&empty, "").unwrap();
        let db = sample();
        assert_eq!(db.type_of(&dir), DIRECTORY);
        assert_eq!(db.type_of(&empty), "text/plain");
        assert_eq!(db.type_of(&dir.join("absent")), UNKNOWN);
        fs::remove_dir_all(&dir).unwrap();
    }
}
