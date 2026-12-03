//! Favoris, rangés comme dans Firefox : trois dossiers racines (barre des
//! favoris, menu des favoris, autres favoris), des dossiers et sous-dossiers,
//! et des favoris qui pointent vers des dossiers du disque.
//!
//! Chaque élément a un identifiant, stable tant que l'application tourne (et
//! enregistré pour les dossiers : `fs/bookmarks.rs`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub type ItemId = u64;

/// Dossiers les plus récemment choisis, proposés en premier.
const RECENT: usize = 5;

/// Les trois dossiers racines, toujours présents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Root {
    /// Affiché sous la barre d'adresse.
    Toolbar,
    /// Contenu du menu « Favoris ».
    Menu,
    /// Au bout de la barre des favoris.
    Other,
}

impl Root {
    pub const ALL: [Self; 3] = [Self::Toolbar, Self::Menu, Self::Other];

    pub fn id(self) -> ItemId {
        match self {
            Self::Toolbar => 1,
            Self::Menu => 2,
            Self::Other => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Toolbar => "Barre des favoris",
            Self::Menu => "Menu des favoris",
            Self::Other => "Autres favoris",
        }
    }

    pub fn from_id(id: ItemId) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.id() == id)
    }
}

/// Premier identifiant libre pour les éléments créés.
const FIRST_FREE: ItemId = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bookmark {
    pub id: ItemId,
    pub name: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub id: ItemId,
    pub name: String,
    pub children: Vec<Item>,
}

impl Folder {
    pub fn new(id: ItemId, name: String) -> Self {
        Self {
            id,
            name,
            children: Vec::new(),
        }
    }

    /// Sous-dossiers directs.
    pub fn folders(&self) -> impl Iterator<Item = &Folder> {
        self.children.iter().filter_map(|item| match item {
            Item::Folder(folder) => Some(folder),
            Item::Bookmark(_) => None,
        })
    }

    fn find(&self, id: ItemId) -> Option<&Folder> {
        if self.id == id {
            return Some(self);
        }
        self.folders().find_map(|f| f.find(id))
    }

    fn find_mut(&mut self, id: ItemId) -> Option<&mut Folder> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter_mut().find_map(|item| match item {
            Item::Folder(folder) => folder.find_mut(id),
            Item::Bookmark(_) => None,
        })
    }

    /// `ancestor` contient-il `self` (ou est-ce lui) ?
    fn is_inside(&self, ancestor: &Folder) -> bool {
        ancestor.find(self.id).is_some()
    }

    /// Retire l'élément `id` de ce dossier ou de ses descendants.
    fn take(&mut self, id: ItemId) -> Option<Item> {
        if let Some(index) = self.children.iter().position(|i| i.id() == id) {
            return Some(self.children.remove(index));
        }
        self.children.iter_mut().find_map(|item| match item {
            Item::Folder(folder) => folder.take(id),
            Item::Bookmark(_) => None,
        })
    }

    fn for_each_bookmark<'a>(&'a self, f: &mut impl FnMut(&'a Bookmark, ItemId)) {
        for item in &self.children {
            match item {
                Item::Bookmark(bookmark) => f(bookmark, self.id),
                Item::Folder(folder) => folder.for_each_bookmark(f),
            }
        }
    }

    fn retain_bookmarks(&mut self, keep: &impl Fn(&Bookmark) -> bool) {
        self.children.retain_mut(|item| match item {
            Item::Bookmark(bookmark) => keep(bookmark),
            Item::Folder(folder) => {
                folder.retain_bookmarks(keep);
                true
            }
        });
    }

    fn max_id(&self) -> ItemId {
        self.children
            .iter()
            .map(|item| match item {
                Item::Bookmark(b) => b.id,
                Item::Folder(f) => f.max_id(),
            })
            .fold(self.id, ItemId::max)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Bookmark(Bookmark),
    Folder(Folder),
}

impl Item {
    pub fn id(&self) -> ItemId {
        match self {
            Self::Bookmark(b) => b.id,
            Self::Folder(f) => f.id,
        }
    }
}

/// Un favori trouvé, avec le dossier qui le contient.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub id: ItemId,
    pub name: String,
    pub folder: ItemId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bookmarks {
    roots: [Folder; 3],
    next_id: ItemId,
    /// Dossiers choisis récemment, le plus récent d'abord (sans les racines).
    recent: Vec<ItemId>,
    /// Dernier dossier choisi : celui d'un nouveau favori.
    last_folder: ItemId,
    /// Nombre de favoris par dossier du disque (étoile de la barre
    /// d'adresse, à chaque image).
    counts: HashMap<PathBuf, usize>,
}

impl Default for Bookmarks {
    fn default() -> Self {
        Self::from_parts(
            Root::ALL.map(|r| Folder::new(r.id(), r.label().to_owned())),
            Vec::new(),
            Root::Toolbar.id(),
        )
    }
}

impl Bookmarks {
    /// Assemble des favoris relus. Les identifiants doivent être uniques
    /// (`fs/bookmarks.rs` s'en charge) ; les racines prennent les leurs.
    pub fn from_parts(mut roots: [Folder; 3], recent: Vec<ItemId>, last_folder: ItemId) -> Self {
        for (folder, root) in roots.iter_mut().zip(Root::ALL) {
            folder.id = root.id();
            folder.name = root.label().to_owned();
        }
        let next_id = roots
            .iter()
            .map(Folder::max_id)
            .fold(FIRST_FREE - 1, ItemId::max)
            + 1;
        let mut bookmarks = Self {
            roots,
            next_id,
            recent: Vec::new(),
            last_folder: Root::Toolbar.id(),
            counts: HashMap::new(),
        };
        for id in recent.into_iter().rev() {
            bookmarks.use_folder(id);
        }
        bookmarks.use_folder(last_folder);
        bookmarks.recount();
        bookmarks
    }

    pub fn root(&self, root: Root) -> &Folder {
        &self.roots[Root::ALL.iter().position(|&r| r == root).unwrap_or(0)]
    }

    pub fn roots(&self) -> &[Folder; 3] {
        &self.roots
    }

    pub fn folder(&self, id: ItemId) -> Option<&Folder> {
        self.roots.iter().find_map(|r| r.find(id))
    }

    fn folder_mut(&mut self, id: ItemId) -> Option<&mut Folder> {
        self.roots.iter_mut().find_map(|r| r.find_mut(id))
    }

    /// Dossiers choisis récemment, toujours existants, sans les racines.
    pub fn recent(&self) -> impl Iterator<Item = &Folder> {
        self.recent.iter().filter_map(|&id| self.folder(id))
    }

    #[cfg(test)]
    pub fn recent_ids(&self) -> &[ItemId] {
        &self.recent
    }

    /// Dossier proposé pour un nouveau favori.
    pub fn last_folder(&self) -> ItemId {
        if self.folder(self.last_folder).is_some() {
            self.last_folder
        } else {
            Root::Toolbar.id()
        }
    }

    pub fn is_bookmarked(&self, path: &Path) -> bool {
        self.counts.contains_key(path)
    }

    /// Favoris qui pointent vers `path`, dans l'ordre d'affichage.
    pub fn find(&self, path: &Path) -> Vec<Found> {
        let mut found = Vec::new();
        if self.is_bookmarked(path) {
            for root in &self.roots {
                root.for_each_bookmark(&mut |bookmark, folder| {
                    if bookmark.path == path {
                        found.push(Found {
                            id: bookmark.id,
                            name: bookmark.name.clone(),
                            folder,
                        });
                    }
                });
            }
        }
        found
    }

    /// Ajoute un favori à la fin de `folder`.
    pub fn add(&mut self, folder: ItemId, name: String, path: PathBuf) -> Option<ItemId> {
        let id = self.next_id;
        let bookmark = Bookmark { id, name, path };
        self.folder_mut(folder)?
            .children
            .push(Item::Bookmark(bookmark));
        self.next_id += 1;
        self.use_folder(folder);
        self.recount();
        Some(id)
    }

    /// Crée un dossier à la fin de `parent`.
    pub fn add_folder(&mut self, parent: ItemId, name: String) -> Option<ItemId> {
        let id = self.next_id;
        self.folder_mut(parent)?
            .children
            .push(Item::Folder(Folder::new(id, name)));
        self.next_id += 1;
        Some(id)
    }

    /// Renomme le favori `id` et le range dans `folder` (à la fin, s'il
    /// change de dossier). Retourne `false` si l'un des deux n'existe pas.
    pub fn update(&mut self, id: ItemId, name: String, folder: ItemId) -> bool {
        let Some(current) = self.parent_of(id) else {
            return false;
        };
        if self.folder(folder).is_none() || Root::from_id(id).is_some() {
            return false;
        }
        if current != folder {
            // Un dossier ne peut pas entrer dans lui-même.
            if let (Some(moved), Some(target)) = (self.folder(id), self.folder(folder))
                && target.is_inside(moved)
            {
                return false;
            }
            let Some(item) = self.roots.iter_mut().find_map(|r| r.take(id)) else {
                return false;
            };
            if let Some(target) = self.folder_mut(folder) {
                target.children.push(item);
            }
        }
        let renamed = self.roots.iter_mut().find_map(|root| {
            let parent = root.find_mut(folder)?;
            parent.children.iter_mut().find(|i| i.id() == id)
        });
        match renamed {
            Some(Item::Bookmark(b)) => b.name = name,
            Some(Item::Folder(f)) => f.name = name,
            None => {}
        }
        self.use_folder(folder);
        true
    }

    /// Retire tous les favoris qui pointent vers `path`. Retourne leur nombre.
    pub fn remove_path(&mut self, path: &Path) -> usize {
        let count = self.counts.get(path).copied().unwrap_or(0);
        if count > 0 {
            for root in &mut self.roots {
                root.retain_bookmarks(&|b| b.path != path);
            }
            self.recount();
        }
        count
    }

    /// Dossiers qui contiennent `id`, du plus proche à la racine.
    pub fn ancestors(&self, id: ItemId) -> Vec<ItemId> {
        let mut found = Vec::new();
        let mut current = id;
        while let Some(parent) = self.parent_of(current) {
            found.push(parent);
            current = parent;
        }
        found
    }

    /// Dossier qui contient l'élément `id`.
    fn parent_of(&self, id: ItemId) -> Option<ItemId> {
        fn search(folder: &Folder, id: ItemId) -> Option<ItemId> {
            if folder.children.iter().any(|i| i.id() == id) {
                return Some(folder.id);
            }
            folder.folders().find_map(|f| search(f, id))
        }
        self.roots.iter().find_map(|r| search(r, id))
    }

    /// `id` vient d'être choisi : il devient le dossier par défaut et passe
    /// en tête des dossiers récents.
    fn use_folder(&mut self, id: ItemId) {
        if self.folder(id).is_none() {
            return;
        }
        self.last_folder = id;
        if Root::from_id(id).is_none() {
            self.recent.retain(|&r| r != id);
            self.recent.insert(0, id);
            self.recent.truncate(RECENT);
        }
    }

    fn recount(&mut self) {
        let mut counts = HashMap::new();
        for root in &self.roots {
            root.for_each_bookmark(&mut |bookmark, _| {
                *counts.entry(bookmark.path.clone()).or_insert(0) += 1;
            });
        }
        self.counts = counts;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(p: &str) -> PathBuf {
        PathBuf::from(p)
    }

    #[test]
    fn adds_finds_and_removes() {
        let mut b = Bookmarks::default();
        assert!(!b.is_bookmarked(&path("/tmp")));
        let toolbar = Root::Toolbar.id();
        let projects = b.add_folder(toolbar, "Projets".into()).unwrap();
        let first = b.add(projects, "Temp".into(), path("/tmp")).unwrap();
        b.add(Root::Other.id(), "Temp 2".into(), path("/tmp"))
            .unwrap();
        assert!(b.is_bookmarked(&path("/tmp")));
        let found = b.find(&path("/tmp"));
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].id, first);
        assert_eq!(found[0].folder, projects);

        assert_eq!(b.remove_path(&path("/tmp")), 2);
        assert!(!b.is_bookmarked(&path("/tmp")));
        // Le dossier reste.
        assert!(b.folder(projects).is_some());
    }

    #[test]
    fn update_renames_and_moves() {
        let mut b = Bookmarks::default();
        let id = b.add(Root::Toolbar.id(), "a".into(), path("/a")).unwrap();
        let sub = b.add_folder(Root::Menu.id(), "Sous".into()).unwrap();
        assert!(b.update(id, "b".into(), sub));
        assert!(b.root(Root::Toolbar).children.is_empty());
        let found = b.find(&path("/a"));
        assert_eq!(found[0].name, "b");
        assert_eq!(found[0].folder, sub);
        // Inconnu, ou vers un dossier inexistant.
        assert!(!b.update(999, "x".into(), sub));
        assert!(!b.update(id, "x".into(), 999));
    }

    #[test]
    fn a_folder_never_enters_itself() {
        let mut b = Bookmarks::default();
        let outer = b.add_folder(Root::Toolbar.id(), "A".into()).unwrap();
        let inner = b.add_folder(outer, "B".into()).unwrap();
        assert!(!b.update(outer, "A".into(), inner));
        assert_eq!(b.ancestors(inner), [outer, Root::Toolbar.id()]);
        assert!(b.ancestors(Root::Toolbar.id()).is_empty());
        assert!(b.folder(inner).is_some());
    }

    #[test]
    fn remembers_recent_folders() {
        let mut b = Bookmarks::default();
        assert_eq!(b.last_folder(), Root::Toolbar.id());
        let folders: Vec<_> = (0..7)
            .map(|i| b.add_folder(Root::Other.id(), format!("{i}")).unwrap())
            .collect();
        for (i, &folder) in folders.iter().enumerate() {
            b.add(folder, "x".into(), path(&format!("/{i}")));
        }
        let recent: Vec<_> = b.recent().map(|f| f.id).collect();
        assert_eq!(recent, [6, 5, 4, 3, 2].map(|i| folders[i]));
        assert_eq!(b.last_folder(), folders[6]);
        // Les racines deviennent le dossier par défaut sans être « récentes ».
        b.add(Root::Menu.id(), "y".into(), path("/y"));
        assert_eq!(b.last_folder(), Root::Menu.id());
        assert_eq!(b.recent().count(), RECENT);
    }

    #[test]
    fn new_ids_follow_loaded_ones() {
        let mut toolbar = Folder::new(0, String::new());
        toolbar
            .children
            .push(Item::Folder(Folder::new(42, "x".into())));
        let empty = || Folder::new(0, String::new());
        let mut b = Bookmarks::from_parts([toolbar, empty(), empty()], vec![42, 7], 42);
        assert_eq!(b.root(Root::Toolbar).id, Root::Toolbar.id());
        assert_eq!(b.recent_ids(), [42]);
        assert_eq!(b.last_folder(), 42);
        assert_eq!(b.add_folder(42, "y".into()), Some(43));
    }
}
