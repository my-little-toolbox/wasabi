//! Contenu du dossier courant et sélection.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

use super::selection::Selection;
use super::settings::{Settings, Sort, SortColumn};
use crate::fs::entry::FileEntry;
use crate::fs::makefile::Makefile;
use crate::fs::reader;
use crate::fs::trash_bin::TrashInfo;

#[derive(Debug)]
pub struct Directory {
    pub path: PathBuf,
    entries: Vec<FileEntry>,
    /// Nombre d'éléments affichés (les premiers de `entries`).
    visible_count: usize,
    selection: Selection,
    /// Corbeille affichée : la fiche de chaque élément (emplacement d'origine).
    pub trash_info: HashMap<PathBuf, TrashInfo>,
    /// Makefile du dossier, et ses cibles (bouton « Makefile »).
    pub makefile: Option<Makefile>,
    /// Racine d'un projet PHP (`composer.json`) : boutons Symfony de la
    /// barre d'outils.
    pub php_project: bool,
    /// Racine d'un projet Rust (`Cargo.toml`) : bouton « cargo run » de la
    /// barre d'outils.
    pub rust_project: bool,
    /// Racine d'un projet Yarn (`yarn.lock`) : bouton « Compiler » de la
    /// barre d'outils.
    pub yarn_project: bool,
}

impl Directory {
    pub fn load(path: PathBuf, settings: &Settings) -> io::Result<Self> {
        let entries = reader::read_entries(&path)?;
        let mut dir = Self {
            path,
            entries,
            visible_count: 0,
            selection: Selection::default(),
            trash_info: HashMap::new(),
            makefile: None,
            php_project: false,
            rust_project: false,
            yarn_project: false,
        };
        dir.apply(settings);
        Ok(dir)
    }

    /// Dossier sans contenu, utilisé quand rien n'est lisible.
    pub fn empty(path: PathBuf) -> Self {
        Self {
            path,
            entries: Vec::new(),
            visible_count: 0,
            selection: Selection::default(),
            trash_info: HashMap::new(),
            makefile: None,
            php_project: false,
            rust_project: false,
            yarn_project: false,
        }
    }

    /// Réapplique le filtre et le tri après un changement de préférences.
    pub fn apply(&mut self, settings: &Settings) {
        let visible = |e: &FileEntry| {
            !e.hidden || e.path.file_name().is_some_and(|n| settings.shows_hidden(n))
        };
        self.entries.sort_by(|a, b| {
            visible(b)
                .cmp(&visible(a))
                .then_with(|| compare(a, b, settings.view.sort))
        });
        self.visible_count = self.entries.iter().filter(|e| visible(e)).count();
        let shown: HashSet<&Path> = self.entries[..self.visible_count]
            .iter()
            .map(|e| e.path.as_path())
            .collect();
        self.selection.retain(&shown);
    }

    pub fn visible(&self) -> &[FileEntry] {
        &self.entries[..self.visible_count]
    }

    /// Tous les éléments lus, cachés compris (les visibles d'abord).
    pub fn entries(&self) -> &[FileEntry] {
        &self.entries
    }

    pub fn hidden_count(&self) -> usize {
        self.entries.len() - self.visible_count
    }

    // --- Sélection -------------------------------------------------------

    pub fn is_selected(&self, path: &Path) -> bool {
        self.selection.contains(path)
    }

    pub fn selection_len(&self) -> usize {
        self.selection.len()
    }

    /// Éléments sélectionnés, dans l'ordre d'affichage.
    pub fn selected_entries(&self) -> impl Iterator<Item = &FileEntry> {
        self.visible()
            .iter()
            .filter(|e| self.selection.contains(&e.path))
    }

    /// Chemins des éléments sélectionnés, dans l'ordre d'affichage.
    pub fn selected_paths<C: FromIterator<PathBuf>>(&self) -> C {
        self.selected_entries().map(|e| e.path.clone()).collect()
    }

    /// L'élément sélectionné, s'il est le seul.
    pub fn single_selected(&self) -> Option<&FileEntry> {
        (self.selection.len() == 1)
            .then(|| self.selected_entries().next())
            .flatten()
    }

    /// Position du dernier élément atteint.
    pub fn focus_index(&self) -> Option<usize> {
        let focus = self.selection.focus()?;
        self.visible().iter().position(|e| e.path == focus)
    }

    pub fn clear_selection(&mut self) {
        self.selection.clear();
    }

    pub fn select_only(&mut self, path: PathBuf) {
        self.selection.only(path);
    }

    pub fn set_selection(&mut self, paths: Vec<PathBuf>) {
        self.selection.replace(paths);
    }

    pub fn select_all(&mut self) {
        let all: Vec<PathBuf> = self.visible().iter().map(|e| e.path.clone()).collect();
        self.selection.replace(all);
    }

    pub fn click(&mut self, path: PathBuf, toggle: bool, range: bool) {
        if range {
            let order: Vec<&Path> = self.entries[..self.visible_count]
                .iter()
                .map(|e| e.path.as_path())
                .collect();
            self.selection.extend(&order, &path, toggle);
        } else if toggle {
            self.selection.toggle(path);
        } else {
            self.selection.only(path);
        }
    }

    /// Clavier : va à la position `index` ; `extend` correspond à Maj.
    pub fn select_index(&mut self, index: usize, extend: bool) {
        let Some(last) = self.visible_count.checked_sub(1) else {
            return;
        };
        let path = self.entries[index.min(last)].path.clone();
        self.click(path, false, extend);
    }

    pub fn move_selection(&mut self, delta: isize, extend: bool) {
        let index = match self.focus_index() {
            Some(i) => i.saturating_add_signed(delta),
            None => 0,
        };
        self.select_index(index, extend);
    }

    /// Élément qui suit (`forward`) ou précède `from` parmi ceux qu'accepte
    /// `accept`, en bouclant : après le dernier vient le premier. `from`
    /// lui-même s'il est seul accepté ; `None` s'il n'est plus affiché.
    pub fn cycle(
        &self,
        from: &Path,
        forward: bool,
        accept: impl Fn(&FileEntry) -> bool,
    ) -> Option<&FileEntry> {
        let visible = self.visible();
        let count = visible.len();
        let start = visible.iter().position(|e| e.path == from)?;
        (1..=count)
            .map(|step| {
                let index = if forward {
                    (start + step) % count
                } else {
                    (start + count - step) % count
                };
                &visible[index]
            })
            .find(|e| accept(e))
    }

    /// Rang (à partir de 1) de `path` parmi les éléments qu'accepte
    /// `accept`, et leur nombre.
    pub fn rank(&self, path: &Path, accept: impl Fn(&FileEntry) -> bool) -> (usize, usize) {
        let mut rank = 0;
        let mut count = 0;
        for entry in self.visible().iter().filter(|e| accept(e)) {
            count += 1;
            if entry.path == path {
                rank = count;
            }
        }
        (rank, count)
    }

    /// Après relecture du même dossier : garde la sélection encore valable.
    pub fn restore_selection(&mut self, previous: &Directory, settings: &Settings) {
        self.selection = previous.selection.clone();
        self.apply(settings);
    }
}

/// Les dossiers restent toujours en tête, quel que soit le sens du tri.
fn compare(a: &FileEntry, b: &FileEntry, sort: Sort) -> Ordering {
    let by_name = || {
        a.sort_key
            .cmp(&b.sort_key)
            .then_with(|| a.path.cmp(&b.path))
    };
    let by_column = match sort.column {
        SortColumn::Name => by_name(),
        SortColumn::Size => a.size.cmp(&b.size).then_with(by_name),
        SortColumn::Type => a.type_label().cmp(&b.type_label()).then_with(by_name),
        SortColumn::Modified => a.modified.cmp(&b.modified).then_with(by_name),
    };
    b.is_dir().cmp(&a.is_dir()).then(if sort.ascending {
        by_column
    } else {
        by_column.reverse()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::always_shown::AlwaysShown;

    #[test]
    fn folders_first_hidden_filtered_selection_bounded() {
        let base = std::env::temp_dir().join(format!("wasabi-dir-{}", std::process::id()));
        std::fs::create_dir_all(base.join("zeta")).unwrap();
        std::fs::write(base.join("Alpha.txt"), "abc").unwrap();
        std::fs::write(base.join(".cache"), "").unwrap();

        let mut settings = Settings::default();
        settings.view.sort.ascending = false;
        let mut dir = Directory::load(base.clone(), &settings).unwrap();
        let names: Vec<_> = dir.visible().iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["zeta", "Alpha.txt"]);
        assert_eq!(dir.hidden_count(), 1);

        dir.move_selection(1, false);
        dir.move_selection(10, false);
        assert_eq!(dir.single_selected().unwrap().name, "Alpha.txt");
        dir.move_selection(-1, true);
        assert_eq!(dir.selection_len(), 2);

        // Caché, mais toujours affiché : seul lui échappe au filtre.
        std::fs::write(base.join(".zshrc"), "").unwrap();
        settings.always_shown = AlwaysShown::parse(".zshrc");
        let mut dir = Directory::load(base.clone(), &settings).unwrap();
        let names: Vec<_> = dir.visible().iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["zeta", "Alpha.txt", ".zshrc"]);
        assert_eq!(dir.hidden_count(), 1);

        settings.show_hidden = true;
        dir.apply(&settings);
        assert_eq!(dir.visible().len(), 4);

        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn cycles_through_accepted_entries() {
        let base = std::env::temp_dir().join(format!("wasabi-cycle-{}", std::process::id()));
        std::fs::create_dir_all(base.join("dossier")).unwrap();
        for name in ["a.png", "b.txt", "c.png", "d.png"] {
            std::fs::write(base.join(name), "x").unwrap();
        }
        let dir = Directory::load(base.clone(), &Settings::default()).unwrap();
        let png = |e: &FileEntry| e.path.extension().is_some_and(|x| x == "png");
        let name = |e: Option<&FileEntry>| e.map(|e| e.name.clone());
        let next = |from: &str, forward| name(dir.cycle(&base.join(from), forward, png));

        assert_eq!(next("a.png", true).as_deref(), Some("c.png"));
        assert_eq!(next("d.png", true).as_deref(), Some("a.png"));
        assert_eq!(next("a.png", false).as_deref(), Some("d.png"));
        assert_eq!(next("b.txt", true).as_deref(), Some("c.png"));
        assert_eq!(next("disparu.png", true), None);
        let only_b = |e: &FileEntry| e.name == "b.txt";
        assert_eq!(
            name(dir.cycle(&base.join("b.txt"), true, only_b)).as_deref(),
            Some("b.txt")
        );
        assert_eq!(dir.rank(&base.join("c.png"), png), (2, 3));
        assert_eq!(dir.rank(&base.join("b.txt"), png), (0, 3));

        std::fs::remove_dir_all(base).unwrap();
    }
}
