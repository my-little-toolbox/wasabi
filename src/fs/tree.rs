//! Modèle de l'arborescence, chargée à la demande.
//!
//! Les méthodes de [`TreeNode`] ne touchent jamais au disque : elles disent
//! quels dossiers lire, et reçoivent les résultats ([`TreeNode::apply_listing`],
//! [`TreeNode::apply_probes`]). Les lectures elles-mêmes ([`list`], [`probe`])
//! se font hors du fil de l'interface (`app/tree_loading.rs`) : un montage
//! réseau lent ne fige pas la fenêtre.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};

use super::entry::{display_name, is_hidden};
use super::reader;

/// Ce qu'un dossier contient comme sous-dossiers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subdirs {
    /// Au moins un sous-dossier non caché.
    Visible,
    /// Aucun non caché : noms des sous-dossiers cachés (vide : aucun). Les
    /// réglages disent lesquels s'affichent, sans relire le disque.
    Hidden(Vec<OsString>),
}

impl Subdirs {
    /// S'arrête au premier sous-dossier non caché.
    fn of(paths: impl IntoIterator<Item = impl AsRef<Path>>) -> Self {
        let mut hidden = Vec::new();
        for path in paths {
            let path = path.as_ref();
            if !is_hidden(path) {
                return Self::Visible;
            }
            hidden.extend(path.file_name().map(OsStr::to_owned));
        }
        Self::Hidden(hidden)
    }
}

#[derive(Debug)]
pub struct TreeNode {
    pub path: PathBuf,
    pub name: String,
    pub hidden: bool,
    pub expanded: bool,
    /// `None` tant que le dossier n'a pas été lu.
    pub children: Option<Vec<TreeNode>>,
    /// Une lecture de ce dossier est en cours.
    pub loading: bool,
    /// `None` tant qu'on ne sait pas : la case [+] est alors affichée.
    subdirs: Option<Subdirs>,
}

impl TreeNode {
    pub fn new(path: PathBuf) -> Self {
        Self {
            name: display_name(&path),
            hidden: is_hidden(&path),
            path,
            expanded: false,
            children: None,
            loading: false,
            subdirs: None,
        }
    }

    /// Faut-il dessiner la case [+]/[-] ? `shows_hidden` dit si un dossier
    /// caché de ce nom est affiché.
    pub fn is_expandable(&self, shows_hidden: impl Fn(&OsStr) -> bool) -> bool {
        match &self.subdirs {
            None | Some(Subdirs::Visible) => true,
            Some(Subdirs::Hidden(names)) => names.iter().any(|n| shows_hidden(n)),
        }
    }

    /// Ouvre le nœud. Renvoie le dossier à lire s'il ne l'a jamais été.
    pub fn expand(&mut self) -> Option<PathBuf> {
        self.expanded = true;
        (self.children.is_none() && !self.loading).then(|| self.start_loading())
    }

    /// Ouvre le nœud et le fait relire (ouverture par l'utilisateur, nouveau
    /// dossier créé dedans). Les anciens enfants restent affichés d'ici là.
    pub fn reopen(&mut self) -> PathBuf {
        self.expanded = true;
        self.start_loading()
    }

    fn start_loading(&mut self) -> PathBuf {
        self.loading = true;
        self.path.clone()
    }

    /// Relit les branches ouvertes en conservant leur état. Les branches
    /// fermées seront relues à leur ouverture.
    pub fn refresh(&mut self, reads: &mut Vec<PathBuf>) {
        if !self.expanded {
            self.children = None;
            return;
        }
        reads.push(self.start_loading());
        for child in self.children.iter_mut().flatten() {
            child.refresh(reads);
        }
    }

    #[cfg(test)]
    pub fn find(&self, path: &Path) -> Option<&TreeNode> {
        if self.path == path {
            return Some(self);
        }
        if !path.starts_with(&self.path) {
            return None;
        }
        self.children.iter().flatten().find_map(|c| c.find(path))
    }

    pub fn find_mut(&mut self, path: &Path) -> Option<&mut TreeNode> {
        if self.path == path {
            return Some(self);
        }
        if !path.starts_with(&self.path) {
            return None;
        }
        self.children
            .iter_mut()
            .flatten()
            .find_map(|c| c.find_mut(path))
    }

    /// Le nœud `path` et ce qu'il contient, détaché du reste de l'arbre.
    pub fn into_subtree(self, path: &Path) -> Option<TreeNode> {
        if self.path == path {
            return Some(self);
        }
        if !path.starts_with(&self.path) {
            return None;
        }
        self.children?
            .into_iter()
            .find(|c| path.starts_with(&c.path))?
            .into_subtree(path)
    }

    /// Accroche `subtree` (un descendant) à sa place, avec son état : les
    /// branches ouvertes le restent. Les dossiers à lire pour l'atteindre
    /// sont ajoutés à `reads` ; leur lecture conservera ce nœud.
    pub fn graft(&mut self, subtree: TreeNode, reads: &mut Vec<PathBuf>) {
        self.reveal(&subtree.path, reads);
        if let Some(node) = self.find_mut(&subtree.path) {
            *node = subtree;
        }
    }

    /// Ouvre tous les ancêtres de `target` pour qu'il soit visible. Les
    /// dossiers à lire pour cela sont ajoutés à `reads`.
    pub fn reveal(&mut self, target: &Path, reads: &mut Vec<PathBuf>) {
        if self.path == target || !target.starts_with(&self.path) {
            return;
        }
        reads.extend(self.expand());
        let Some(first) = target
            .strip_prefix(&self.path)
            .ok()
            .and_then(|rest| rest.components().next())
        else {
            return;
        };
        let child_path = self.path.join(first);
        // En attendant la lecture (ou si le parent, traversable, n'est pas
        // lisible), on ajoute le maillon qui mène au dossier.
        let children = self.children.get_or_insert_with(Vec::new);
        if !children.iter().any(|c| c.path == child_path) {
            children.push(TreeNode::new(child_path.clone()));
            sort_nodes(children);
        }
        if let Some(child) = children.iter_mut().find(|c| c.path == child_path) {
            child.reveal(target, reads);
        }
    }

    /// Résultat de [`list`] pour `dir`. Les nœuds déjà connus gardent leur
    /// état (ouverts, enfants lus).
    pub fn apply_listing(&mut self, dir: &Path, listing: io::Result<Vec<PathBuf>>) {
        let Some(node) = self.find_mut(dir) else {
            return;
        };
        node.loading = false;
        let old = node.children.take().unwrap_or_default();
        let children = match listing {
            Ok(paths) => {
                // Index par chemin : un dossier peut avoir des dizaines de
                // milliers d'enfants, une recherche linéaire serait quadratique.
                let mut old: HashMap<PathBuf, TreeNode> =
                    old.into_iter().map(|n| (n.path.clone(), n)).collect();
                let mut children: Vec<TreeNode> = paths
                    .into_iter()
                    .map(|path| old.remove(&path).unwrap_or_else(|| TreeNode::new(path)))
                    .collect();
                sort_nodes(&mut children);
                children
            }
            // Illisible : on garde ce qu'on avait (dont un maillon ajouté par
            // `reveal`).
            Err(_) => old,
        };
        node.subdirs = Some(Subdirs::of(children.iter().map(|c| &c.path)));
        node.children = Some(children);
    }

    /// Résultat de [`probe`] pour les enfants de `dir`.
    pub fn apply_probes(&mut self, dir: &Path, probes: Vec<(PathBuf, Subdirs)>) {
        let Some(children) = self.find_mut(dir).and_then(|n| n.children.as_mut()) else {
            return;
        };
        let mut probes: HashMap<PathBuf, Subdirs> = probes.into_iter().collect();
        for child in children.iter_mut() {
            if let Some(subdirs) = probes.remove(&child.path) {
                child.subdirs = Some(subdirs);
            }
        }
    }
}

fn sort_nodes(nodes: &mut [TreeNode]) {
    nodes.sort_by_cached_key(|n| (n.name.to_lowercase(), n.path.clone()));
}

/// Sous-dossiers de `dir` (liens vers des dossiers compris). Lit le disque.
pub fn list(dir: &Path) -> io::Result<Vec<PathBuf>> {
    Ok(reader::subdirectories(dir)?.collect())
}

/// Sous-dossiers que contient `dir`. Lit le disque.
pub fn probe(dir: &Path) -> Subdirs {
    reader::subdirectories(dir).map_or(Subdirs::Hidden(Vec::new()), Subdirs::of)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Exécute les lectures demandées, comme le ferait le chargeur.
    fn serve(root: &mut TreeNode, reads: Vec<PathBuf>) {
        for dir in reads {
            let listing = list(&dir);
            let probes = listing
                .iter()
                .flatten()
                .map(|child| (child.clone(), probe(child)))
                .collect();
            root.apply_listing(&dir, listing);
            root.apply_probes(&dir, probes);
        }
    }

    #[test]
    fn reveal_and_refresh_keep_branches_open() {
        let base = std::env::temp_dir().join(format!("wasabi-tree-{}", std::process::id()));
        let deep = base.join("a/b/c");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::create_dir_all(base.join("vide")).unwrap();

        let mut root = TreeNode::new(base.clone());
        let mut reads = Vec::new();
        root.reveal(&deep, &mut reads);
        // Rien n'est lu ici : le chemin est déjà visible, en attente.
        assert_eq!(reads, [base.clone(), base.join("a"), base.join("a/b")]);
        assert!(root.find(&deep).is_some());
        assert!(root.find(&base.join("a")).unwrap().loading);
        serve(&mut root, reads);
        assert!(root.find(&base.join("a/b")).unwrap().expanded);
        assert!(!root.find(&base.join("a")).unwrap().loading);
        // Le sondage a appris que « vide » n'a pas de sous-dossier.
        assert!(
            !root
                .find(&base.join("vide"))
                .unwrap()
                .is_expandable(|_| true)
        );
        assert!(root.find(&base.join("a")).unwrap().is_expandable(|_| false));

        std::fs::create_dir(base.join("a/nouveau")).unwrap();
        let mut reads = Vec::new();
        root.refresh(&mut reads);
        assert_eq!(reads.len(), 3);
        // Pendant la relecture, les enfants restent affichés.
        assert!(root.find(&deep).is_some());
        serve(&mut root, reads);
        assert!(root.find(&base.join("a/b")).unwrap().expanded);
        assert!(root.find(&base.join("a/nouveau")).is_some());
        assert!(root.find(&deep).is_some());

        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn switching_roots_keeps_open_branches() {
        let base = std::env::temp_dir().join(format!("wasabi-graft-{}", std::process::id()));
        let home = base.join("home/moi");
        let deep = home.join("a/b");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::create_dir_all(base.join("usr")).unwrap();

        // Arborescence complète, ouverte jusqu'à « a/b ».
        let mut full = TreeNode::new(base.clone());
        let mut reads = Vec::new();
        full.reveal(&deep, &mut reads);
        serve(&mut full, reads);

        // Dossier personnel : la branche reste ouverte.
        let mut home_tree = full.into_subtree(&home).unwrap();
        assert!(home_tree.find(&home.join("a")).unwrap().expanded);

        // Retour à l'arborescence complète : idem, une fois les parents relus.
        home_tree.find_mut(&home.join("a")).unwrap().expanded = true;
        let mut full = TreeNode::new(base.clone());
        let mut reads = Vec::new();
        full.graft(home_tree, &mut reads);
        assert_eq!(reads, [base.clone(), base.join("home")]);
        serve(&mut full, reads);
        assert!(full.find(&base.join("usr")).is_some());
        assert!(full.find(&home.join("a")).unwrap().expanded);
        assert!(full.find(&deep).is_some());

        std::fs::remove_dir_all(base).unwrap();
    }

    /// Un dossier qui ne contient que des dossiers cachés s'ouvre si l'un
    /// d'eux est affiché.
    #[test]
    fn hidden_subfolders_count_when_shown() {
        let base = std::env::temp_dir().join(format!("wasabi-hidden-{}", std::process::id()));
        std::fs::create_dir_all(base.join("a/.c64")).unwrap();
        let mut root = TreeNode::new(base.clone());
        let reads = root.expand().into_iter().collect();
        serve(&mut root, reads);
        let a = root.find(&base.join("a")).unwrap();
        assert!(!a.is_expandable(|_| false));
        assert!(!a.is_expandable(|n| n == ".zshrc"));
        assert!(a.is_expandable(|n| n == ".c64"));
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn an_unreadable_parent_keeps_the_revealed_link() {
        let mut root = TreeNode::new(PathBuf::from("/nexiste/pas"));
        let target = Path::new("/nexiste/pas/dedans");
        let mut reads = Vec::new();
        root.reveal(target, &mut reads);
        root.apply_listing(Path::new("/nexiste/pas"), list(&reads[0]));
        assert!(root.find(target).is_some());
        assert!(root.is_expandable(|_| false));
    }
}
