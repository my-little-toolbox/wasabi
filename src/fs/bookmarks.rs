//! Favoris enregistrés dans `$XDG_CONFIG_HOME/wasabi/bookmarks.conf`.
//!
//! Un élément par ligne, décalé d'une tabulation par niveau ; les champs sont
//! séparés par des tabulations (⇥ ci-dessous) :
//!
//! ```text
//! # Favoris de Wasabi
//! toolbar
//! ⇥folder⇥12⇥Projets
//! ⇥⇥bookmark⇥13⇥Wasabi⇥/home/moi/dev/wasabi
//! menu
//! other
//! recent⇥12
//! last⇥12
//! ```
//!
//! Dans les noms et les chemins, `\`, tabulation, retour à la ligne et octets
//! qui ne sont pas de l'UTF-8 sont échappés (`\\`, `\t`, `\n`, `\r`, `\xHH`).
//! La lecture est tolérante : une ligne invalide est ignorée.

use std::collections::HashSet;
use std::ffi::OsString;
use std::io;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use crate::model::bookmarks::{Bookmark, Bookmarks, Folder, Item, ItemId, Root};

pub fn default_path() -> Option<PathBuf> {
    Some(super::path::config_dir()?.join("bookmarks.conf"))
}

/// Favoris du fichier ; aucun s'il n'existe pas encore. Une autre erreur est
/// rendue : le fichier ne doit pas être écrasé par une liste vide.
pub fn load(path: &Path) -> io::Result<Bookmarks> {
    Ok(super::conf::read_optional(path)?
        .map(|bytes| parse(&String::from_utf8_lossy(&bytes)))
        .unwrap_or_default())
}

/// Écriture atomique (`conf::write_config`).
pub fn save(path: &Path, bookmarks: &Bookmarks) -> io::Result<()> {
    super::conf::write_config(path, &serialize(bookmarks))
}

fn root_name(root: Root) -> &'static str {
    match root {
        Root::Toolbar => "toolbar",
        Root::Menu => "menu",
        Root::Other => "other",
    }
}

pub fn serialize(bookmarks: &Bookmarks) -> String {
    fn folder(out: &mut String, data: &Folder, depth: usize) {
        for item in &data.children {
            out.extend(std::iter::repeat_n('\t', depth));
            match item {
                Item::Bookmark(b) => {
                    let name = escape(b.name.as_bytes());
                    let path = escape(b.path.as_os_str().as_bytes());
                    out.push_str(&format!("bookmark\t{}\t{name}\t{path}\n", b.id));
                }
                Item::Folder(f) => {
                    out.push_str(&format!(
                        "folder\t{}\t{}\n",
                        f.id,
                        escape(f.name.as_bytes())
                    ));
                    folder(out, f, depth + 1);
                }
            }
        }
    }

    let mut out = String::from("# Favoris de Wasabi\n");
    for (root, data) in Root::ALL.into_iter().zip(bookmarks.roots()) {
        out.push_str(root_name(root));
        out.push('\n');
        folder(&mut out, data, 1);
    }
    let recent: Vec<String> = bookmarks.recent().map(|f| f.id.to_string()).collect();
    out.push_str(&format!(
        "recent\t{}\nlast\t{}\n",
        recent.join("\t"),
        bookmarks.last_folder()
    ));
    out
}

/// Identifiant d'un élément dont le numéro est invalide ou déjà pris : il
/// en reçoit un nouveau une fois tout le fichier lu.
const UNNUMBERED: ItemId = 0;

pub fn parse(text: &str) -> Bookmarks {
    let mut roots = Root::ALL.map(|r| Folder::new(r.id(), String::new()));
    let mut recent = Vec::new();
    let mut last = Root::Toolbar.id();
    let mut current: Option<usize> = None;
    // Dossiers ouverts : indices dans `children`, du plus haut au plus profond.
    let mut open: Vec<usize> = Vec::new();
    let mut used: HashSet<ItemId> = Root::ALL.iter().map(|r| r.id()).collect();

    for line in text.lines() {
        let depth = line.chars().take_while(|&c| c == '\t').count();
        let mut fields = line[depth..].split('\t');
        let kind = fields.next().unwrap_or_default();
        if depth == 0 {
            open.clear();
            match kind {
                "recent" => recent = fields.filter_map(|f| f.parse().ok()).collect(),
                "last" => last = fields.next().and_then(|f| f.parse().ok()).unwrap_or(last),
                _ => current = Root::ALL.iter().position(|&r| root_name(r) == kind),
            }
            continue;
        }
        let Some(root) = current else { continue };
        // Un décalage trop grand se range dans le dernier dossier ouvert.
        open.truncate(depth - 1);
        let mut parent = &mut roots[root];
        for &index in &open {
            match &mut parent.children[index] {
                Item::Folder(folder) => parent = folder,
                Item::Bookmark(_) => unreachable!("seuls les dossiers sont ouverts"),
            }
        }
        let id = match fields.next().map(str::parse) {
            Some(Ok(id)) if used.insert(id) => id,
            Some(_) => UNNUMBERED,
            None => continue,
        };
        let Some(name) = fields.next() else { continue };
        let name = String::from_utf8_lossy(&unescape(name)).into_owned();
        match kind {
            "bookmark" => {
                let Some(path) = fields.next() else { continue };
                let path = PathBuf::from(OsString::from_vec(unescape(path)));
                if path.is_absolute() {
                    parent
                        .children
                        .push(Item::Bookmark(Bookmark { id, name, path }));
                }
            }
            "folder" => {
                parent.children.push(Item::Folder(Folder::new(id, name)));
                open.push(parent.children.len() - 1);
            }
            _ => {}
        }
    }

    fn number(folder: &mut Folder, next: &mut ItemId) {
        for item in &mut folder.children {
            let id = match item {
                Item::Bookmark(b) => &mut b.id,
                Item::Folder(f) => {
                    number(f, next);
                    &mut f.id
                }
            };
            if *id == UNNUMBERED {
                *next += 1;
                *id = *next;
            }
        }
    }
    let mut next = used.iter().copied().max().unwrap_or(0);
    for root in &mut roots {
        number(root, &mut next);
    }
    Bookmarks::from_parts(roots, recent, last)
}

fn escape(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for chunk in bytes.utf8_chunks() {
        for c in chunk.valid().chars() {
            match c {
                '\\' => out.push_str("\\\\"),
                '\t' => out.push_str("\\t"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                c => out.push(c),
            }
        }
        for byte in chunk.invalid() {
            out.push_str(&format!("\\x{byte:02x}"));
        }
    }
    out
}

fn unescape(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            let mut buffer = [0; 4];
            out.extend_from_slice(c.encode_utf8(&mut buffer).as_bytes());
            continue;
        }
        match chars.next() {
            Some('t') => out.push(b'\t'),
            Some('n') => out.push(b'\n'),
            Some('r') => out.push(b'\r'),
            Some('x') => {
                let hex: String = chars.by_ref().take(2).collect();
                if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                    out.push(byte);
                }
            }
            Some(other) => {
                let mut buffer = [0; 4];
                out.extend_from_slice(other.encode_utf8(&mut buffer).as_bytes());
            }
            None => out.push(b'\\'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Bookmarks {
        let mut b = Bookmarks::default();
        let projects = b.add_folder(Root::Toolbar.id(), "Projets".into()).unwrap();
        let deep = b.add_folder(projects, "Rust\tet C".into()).unwrap();
        b.add(deep, "Wasabi".into(), "/home/moi/dev/wasabi".into());
        b.add(Root::Toolbar.id(), "Racine".into(), "/".into());
        let odd = PathBuf::from(OsString::from_vec(b"/tmp/a\\b\nc\xff".to_vec()));
        b.add(Root::Other.id(), "Étrange\n".into(), odd);
        b.add(projects, "Temp".into(), "/tmp".into());
        b
    }

    #[test]
    fn reads_back_what_it_writes() {
        let b = sample();
        let text = serialize(&b);
        assert_eq!(parse(&text), b);
        // Toujours une ligne par élément.
        assert_eq!(text.lines().count(), 1 + 3 + 6 + 2);
    }

    #[test]
    fn saves_and_loads() {
        let dir = std::env::temp_dir().join(format!("wasabi-bookmarks-{}", std::process::id()));
        let path = dir.join("bookmarks.conf");
        assert_eq!(load(&path).unwrap(), Bookmarks::default());
        save(&path, &sample()).unwrap();
        assert_eq!(load(&path).unwrap(), sample());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn tolerates_invalid_lines() {
        let text = "\tbookmark\t9\tavant toute racine\t/x\n\
                    toolbar\n\
                    \tfolder\t5\tA\n\
                    \t\t\t\tbookmark\t6\ttrop loin\t/b\n\
                    \tbookmark\t7\trelatif\tpas/absolu\n\
                    \tfolder\t5\tB (même numéro)\n\
                    \tbookmark\tx\tsans numéro\t/d\n\
                    \tn'importe quoi\n\
                    inconnu\n\
                    \tbookmark\t8\tperdu\t/c\n\
                    last\tabc\n";
        let b = parse(text);
        let toolbar = b.root(Root::Toolbar);
        assert_eq!(toolbar.children.len(), 3);
        let Item::Folder(a) = &toolbar.children[0] else {
            panic!("dossier attendu")
        };
        assert_eq!((a.id, a.children.len()), (5, 1));
        let Item::Folder(b2) = &toolbar.children[1] else {
            panic!("dossier attendu")
        };
        assert_ne!(b2.id, 5);
        // Numéros neufs, après le plus grand lu.
        assert!(b2.id > 7 && toolbar.children[2].id() > 7);
        assert_ne!(b2.id, toolbar.children[2].id());
        assert!(b.is_bookmarked(Path::new("/d")));
        assert!(b.is_bookmarked(Path::new("/b")));
        assert!(!b.is_bookmarked(Path::new("/c")));
        assert!(!b.is_bookmarked(Path::new("/x")));
        assert_eq!(b.last_folder(), Root::Toolbar.id());
    }

    #[test]
    fn keeps_recent_folders() {
        let mut b = sample();
        let projects = b.root(Root::Toolbar).folders().next().unwrap().id;
        b.add(projects, "x".into(), "/x".into());
        let again = parse(&serialize(&b));
        assert_eq!(again.last_folder(), projects);
        assert_eq!(again.recent_ids(), b.recent_ids());
    }
}
