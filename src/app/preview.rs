//! Mode « aperçu » : entrée, sortie et passage d'un fichier à l'autre.
//! L'affichage est dans `ui/content/preview_mode/`.

use std::path::PathBuf;

use super::ExplorerApp;
use crate::fs::entry::FileEntry;
use crate::preview;
use crate::ui::PreviewMode;

fn has_preview(entry: &FileEntry) -> bool {
    preview::kind(entry).is_some()
}

impl ExplorerApp {
    /// Montre `path` en mode « aperçu », seul sélectionné. Sans effet si ce
    /// n'est pas un élément affiché qui a un aperçu.
    pub(super) fn open_preview(&mut self, path: PathBuf) {
        // Il serait caché sous le terminal en plein écran.
        if self.terminal_maximized() {
            return;
        }
        let Some(kind) = self
            .directory
            .visible()
            .iter()
            .find(|e| e.path == path)
            .and_then(preview::kind)
        else {
            return;
        };
        self.directory.select_only(path.clone());
        match &mut self.ui_state.preview {
            Some(mode) => mode.show_file(path, kind),
            None => self.ui_state.preview = Some(PreviewMode::new(path, kind)),
        }
        self.count_previews(true);
    }

    /// Espace : entre en mode « aperçu » sur l'élément sélectionné, ou en sort.
    pub(super) fn toggle_preview(&mut self) {
        if self.ui_state.preview.is_some() {
            self.close_preview();
        } else if let Some(entry) = self.directory.single_selected() {
            self.open_preview(entry.path.clone());
        }
    }

    pub(super) fn close_preview(&mut self) {
        if self.ui_state.preview.take().is_some() {
            // La liste montre le dernier fichier vu.
            self.ui_state.scroll_to_selection = true;
            self.pictures.forget();
            self.full_texts.forget();
        }
    }

    /// Fichier suivant (`delta` > 0) ou précédent qui a un aperçu, en bouclant.
    pub(super) fn step_preview(&mut self, delta: isize) {
        let Some(current) = self.ui_state.preview.as_ref().map(|m| m.path.clone()) else {
            return;
        };
        let next = self
            .directory
            .cycle(&current, delta > 0, has_preview)
            .map(|e| e.path.clone());
        match next {
            Some(next) => self.open_preview(next),
            None => self.close_preview(),
        }
    }

    /// Après les actions de chaque image : le mode cesse si son fichier n'est
    /// plus le seul sélectionné (disparu, autre sélection, autre dossier).
    pub(super) fn sync_preview(&mut self) {
        let Some(mode) = &self.ui_state.preview else {
            return;
        };
        let shown = self
            .directory
            .single_selected()
            .is_some_and(|e| e.path == mode.path);
        if shown {
            self.count_previews(false);
        } else {
            self.close_preview();
        }
    }

    /// Rang du fichier montré ; recalculé seulement si le dossier a changé
    /// (`force` : le fichier a changé).
    fn count_previews(&mut self, force: bool) {
        let shown = self.directory.visible().len();
        let Some(mode) = &mut self.ui_state.preview else {
            return;
        };
        if force || mode.counted_among != shown {
            mode.rank = self.directory.rank(&mode.path, has_preview);
            mode.counted_among = shown;
        }
    }
}
