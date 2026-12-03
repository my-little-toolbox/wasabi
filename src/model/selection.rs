//! Sélection multiple, à la manière des explorateurs de fichiers.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct Selection {
    items: HashSet<PathBuf>,
    /// Point de départ des sélections avec Maj.
    anchor: Option<PathBuf>,
    /// Dernier élément atteint (clavier, défilement).
    focus: Option<PathBuf>,
}

impl Selection {
    pub fn contains(&self, path: &Path) -> bool {
        self.items.contains(path)
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn focus(&self) -> Option<&Path> {
        self.focus.as_deref()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Clic simple : cet élément seulement.
    pub fn only(&mut self, path: PathBuf) {
        self.items = HashSet::from([path.clone()]);
        self.anchor = Some(path.clone());
        self.focus = Some(path);
    }

    /// Ctrl+clic : ajoute ou retire.
    pub fn toggle(&mut self, path: PathBuf) {
        if !self.items.remove(&path) {
            self.items.insert(path.clone());
        }
        self.anchor = Some(path.clone());
        self.focus = Some(path);
    }

    /// Maj+clic : tout depuis l'ancre jusqu'à `target`, dans l'ordre `order`.
    /// `additive` (Ctrl+Maj) conserve le reste.
    pub fn extend(&mut self, order: &[&Path], target: &Path, additive: bool) {
        let position = |wanted: &Path| order.iter().position(|p| *p == wanted);
        let Some(end) = position(target) else {
            return;
        };
        let start = self.anchor.as_deref().and_then(position).unwrap_or(end);
        if !additive {
            self.items.clear();
        }
        let range = &order[start.min(end)..=start.max(end)];
        self.items.extend(range.iter().map(|p| p.to_path_buf()));
        self.anchor = Some(order[start].to_path_buf());
        self.focus = Some(target.to_path_buf());
    }

    /// Remplace l'ensemble (rectangle de sélection, « Tout sélectionner »).
    pub fn replace(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        let mut paths = paths.into_iter().peekable();
        let first = paths.peek().cloned();
        self.items = paths.collect();
        self.anchor = first.clone();
        self.focus = first;
    }

    /// Oublie ce qui n'est plus affiché : on n'agit jamais sur l'invisible.
    pub fn retain(&mut self, visible: &HashSet<&Path>) {
        self.items.retain(|p| visible.contains(p.as_path()));
        for slot in [&mut self.anchor, &mut self.focus] {
            if slot.as_deref().is_some_and(|p| !visible.contains(p)) {
                *slot = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_ctrl_and_shift() {
        let order: Vec<&Path> = ["a", "b", "c", "d", "e"].map(Path::new).to_vec();
        let list = |s: &Selection| {
            let mut v: Vec<String> = s.items.iter().map(|p| p.display().to_string()).collect();
            v.sort();
            v.join("")
        };
        let mut s = Selection::default();
        s.only("b".into());
        s.extend(&order, Path::new("d"), false);
        assert_eq!(list(&s), "bcd");
        // L'ancre ne bouge pas : on peut repartir dans l'autre sens.
        s.extend(&order, Path::new("a"), false);
        assert_eq!(list(&s), "ab");
        s.toggle("d".into());
        assert_eq!(list(&s), "abd");
        s.extend(&order, Path::new("e"), true);
        assert_eq!(list(&s), "abde");
        s.toggle("a".into());
        assert_eq!(list(&s), "bde");
        s.retain(&HashSet::from([Path::new("d")]));
        assert_eq!(list(&s), "d");
    }
}
