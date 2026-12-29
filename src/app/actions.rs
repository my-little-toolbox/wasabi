//! Exécution des actions.

use std::path::{Path, PathBuf};
use std::time::Duration;

use eframe::egui;

use super::ExplorerApp;
use super::loading::{Loaded, Purpose, Travel};
use super::tasks::Operation;
use crate::fs::entry::{FileEntry, FileKind};
use crate::fs::tree::TreeNode;
use crate::fs::{opener, path, trash_bin};
use crate::model::action::Action;
use crate::model::always_shown::AlwaysShown;
use crate::model::clipboard::{ClipMode, OnConflict};
use crate::model::editor::Editor;
use crate::model::settings::{FolderView, Settings, ViewMode};
use crate::terminal::sync::Job;

/// Attente maximale d'une lecture, dans l'image qui la demande : un dossier
/// lu plus vite s'affiche sans passer par l'état « chargement ».
const QUICK_LOAD: Duration = Duration::from_millis(50);

/// Programmes lancés au plus pour ouvrir une sélection.
const MAX_OPENED: usize = 10;

impl ExplorerApp {
    pub(super) fn handle(&mut self, action: Action, ctx: &egui::Context) {
        // Agir sur la liste des fichiers lui rend les commandes.
        if action.acts_on_file_list() {
            self.ui_state.tree_focus = None;
        }
        // Déposé sur la corbeille de l'arborescence : mis à la corbeille,
        // après confirmation comme avec Suppr.
        if let Action::Move {
            sources,
            destination,
        } = &action
            && trash_bin::is_root(destination)
            && !sources.iter().any(|s| trash_bin::contains(s))
        {
            self.ask_delete(sources.clone(), false, ctx);
            return;
        }
        // Rien n'entre dans la corbeille ni n'en sort autrement.
        if self.refuse_in_trash(action.changes_in()) {
            if let Action::DirectSave(_) = action {
                // L'autre application attend une réponse.
                self.direct_save(None);
            }
            return;
        }
        match action {
            Action::Navigate(target) => self.go(target, Travel::Visit, ctx),
            Action::GoToAddress(text) => self.go_to_address(&text, ctx),
            Action::Back => {
                if let Some(target) = self.history.peek_back().map(Path::to_path_buf) {
                    self.go(target, Travel::Back, ctx);
                }
            }
            Action::Forward => {
                if let Some(target) = self.history.peek_forward().map(Path::to_path_buf) {
                    self.go(target, Travel::Forward, ctx);
                }
            }
            Action::Up => {
                if let Some(parent) = self.directory.path.parent().map(Path::to_path_buf) {
                    self.go(parent, Travel::Visit, ctx);
                }
            }
            Action::Home => {
                if let Some(home) = path::home_dir() {
                    self.go(home, Travel::Visit, ctx);
                }
            }
            Action::Refresh => self.refresh(ctx),

            Action::ToggleNode(node_path) => self.toggle_node(node_path, ctx),

            Action::ExpandNode(node_path) => {
                if let Some(node) = self.tree.find_mut(&node_path) {
                    let reads = node.expand().into_iter().collect();
                    self.read_tree(reads);
                }
            }

            Action::Click {
                path,
                toggle,
                range,
            } => self.directory.click(path, toggle, range),
            Action::SetSelection(paths) => self.directory.set_selection(paths),
            Action::SelectAll => self.directory.select_all(),
            Action::ClearSelection => self.directory.clear_selection(),
            Action::MoveSelection { delta, extend } => {
                self.directory.move_selection(delta, extend);
                self.ui_state.scroll_to_selection = true;
            }
            Action::SelectFirst { extend } => {
                self.directory.select_index(0, extend);
                self.ui_state.scroll_to_selection = true;
            }
            Action::SelectLast { extend } => {
                self.directory.select_index(usize::MAX, extend);
                self.ui_state.scroll_to_selection = true;
            }
            Action::DirectSave(folder) => self.direct_save(folder),
            Action::Move {
                sources,
                destination,
            } => {
                let operation = Operation::Paste {
                    destination,
                    mode: ClipMode::Cut,
                    on_conflict: OnConflict::Refuse,
                };
                self.tasks.start(operation, sources);
            }
            Action::AskNewFolder(parent) => self.ask_new_folder(parent, ctx),
            Action::CreateFolder { parent, name } => self.create_folder(parent, &name, ctx),
            Action::AskRename(paths) => self.ask_rename(paths, ctx),
            Action::Rename(renames) => self.rename(renames),
            Action::Copy(paths) => self.clip(ClipMode::Copy, paths),
            Action::Cut(paths) => self.clip(ClipMode::Cut, paths),
            Action::Paste(destination) => self.paste(destination, ctx),
            Action::PasteFiles {
                clip,
                destination,
                on_conflict,
            } => self.paste_files(clip, destination, on_conflict),
            Action::Restore(paths) => self.restore(paths),
            Action::AskEmptyTrash => self.ask_empty_trash(ctx),
            Action::EmptyTrash => self.empty_trash(),
            Action::AskDelete { paths, permanent } => self.ask_delete(paths, permanent, ctx),
            Action::Delete { paths, permanent } => self.delete(paths, permanent),
            Action::BookmarkCurrent => self.bookmark_current(),
            Action::SaveBookmark {
                id,
                path,
                name,
                folder,
            } => self.save_bookmark(id, path, name, folder),
            Action::RemoveBookmarks(path) => self.remove_bookmarks(&path),
            Action::CreateBookmarkFolder { parent, name } => {
                self.create_bookmark_folder(parent, name)
            }
            Action::ToggleBookmarksBar => {
                self.settings.hide_bookmarks_bar = !self.settings.hide_bookmarks_bar
            }
            Action::CancelTask(id) => self.tasks.cancel(id),
            Action::Open(target) => self.open(target, ctx),
            Action::OpenSelected => self.open_selected(ctx),
            Action::OpenWith { app, paths } => self.open_with(&app, &paths),
            Action::OpenInEditor { folder, files } => self.open_in_editor(folder, files, ctx),
            Action::Preview(path) => self.open_preview(path),
            Action::TogglePreview => self.toggle_preview(),
            Action::ClosePreview => self.close_preview(),
            Action::PreviewStep(delta) => self.step_preview(delta),
            Action::CopyPaths(mut paths) => {
                if paths.is_empty() {
                    paths.push(self.directory.path.clone());
                }
                super::file_actions::copy_paths_text(ctx, &paths);
            }

            Action::SetViewMode(mode) => {
                self.ui_state.scroll_to_selection |= self.change_view(|view| view.mode = mode);
            }
            Action::SetIconSize(size) => {
                self.ui_state.scroll_to_selection |= self.change_view(|view| {
                    view.icon_size = size;
                    view.mode = ViewMode::Icons;
                });
            }
            Action::ZoomIcons(step) => {
                self.ui_state.scroll_to_selection |= self.change_view(|view| {
                    if view.mode == ViewMode::Icons {
                        view.icon_size = view.icon_size.step(step);
                    }
                });
            }
            Action::SortBy(column) => {
                if self.change_view(|view| view.sort.toggle(column)) {
                    self.directory.apply(&self.settings);
                }
            }
            Action::SetColumnWidth(column, width) => {
                self.change_view(|view| view.widths.set(column, width));
            }
            Action::ToggleFullTree => {
                self.settings.full_tree = !self.settings.full_tree;
                self.rebuild_tree();
            }
            Action::ToggleHidden => {
                self.settings.show_hidden = !self.settings.show_hidden;
                self.directory.apply(&self.settings);
                self.ui_state.scroll_tree_to_current = true;
            }
            Action::SetAlwaysShown(names) => {
                self.settings.always_shown = AlwaysShown::parse(&names);
                self.directory.apply(&self.settings);
            }

            Action::SetPalette(palette) => self.settings.palette = palette,
            Action::SetIconSource(source) => self.settings.icons = source,
            Action::AddToGitignore(file) => self.add_to_gitignore(&file),
            Action::SetGitignoreDeclined(declined) => self.settings.gitignore_declined = declined,
            Action::SetEditorCommand(command) => {
                self.settings.editor.command = Editor::normalized(&command);
            }
            Action::SetEditorInTerminal(in_terminal) => {
                self.settings.editor.in_terminal = in_terminal;
            }
            Action::SetIntegration(integration, enabled) => {
                self.settings.integrations.set(integration, enabled);
            }

            Action::ToggleTerminal => self.toggle_terminal(ctx),
            Action::ToggleTerminalMaximized => self.toggle_terminal_maximized(ctx),
            Action::NewTerminal => {
                self.new_terminal(ctx);
            }
            Action::SelectTerminal(id) => self.select_terminal(id),
            Action::CycleTerminal(step) => self.cycle_terminal(step),
            Action::AskCloseTerminal(id) => self.ask_close_terminal(id),
            Action::CloseTerminal(id) => self.close_terminal(id),
            Action::Terminal(command) => self.terminal_command(command),
            Action::RunMake { folder, target } => self.run_job(Job::Make { folder, target }, ctx),
            Action::CargoRun { folder } => self.run_job(Job::CargoRun { folder }, ctx),
            Action::Symfony {
                daemon,
                start,
                project,
            } => self.symfony.run(daemon, start, project),
            Action::Yarn { project, request } => self.yarn.run(project, request),
            Action::SwitchBranch { repository, branch } => self.switch_branch(repository, branch),
            Action::AskDeleteBranch { repository, branch } => {
                self.ui_state.confirm_delete_branch = Some((repository, branch));
            }
            Action::DeleteBranch { repository, branch } => self.delete_branch(repository, branch),

            Action::ShowAbout => self.ui_state.show_about = true,
            Action::CheckUpdates => self.updates.check(),
            Action::InstallUpdate => self.updates.install(),
            Action::CancelUpdate => self.updates.cancel(),
            Action::RestartUpdated => self.restart_updated(ctx),
            Action::SetCheckUpdates(check) => self.settings.check_updates = check,
            Action::AskRegisterLauncher => self.ask_register_launcher(),
            Action::RegisterLauncher { open_folders } => {
                self.settings.launcher_declined = false;
                self.launcher.register(open_folders);
            }
            Action::RemoveLauncher => {
                self.settings.launcher_declined = true;
                self.launcher.remove();
            }
            Action::DeclineLauncher => self.settings.launcher_declined = true,
            Action::SetOpensFolders(enabled) => self.launcher.open_folders(enabled),
            Action::ShowHelp(page) => self.ui_state.help.show(page.as_deref()),
            Action::OpenUrl(url) => {
                if let Err(err) = opener::open_url(&url) {
                    self.ui_state
                        .report(format!("Impossible d'ouvrir {url} : {err}"));
                }
            }
            Action::ShowProperties(paths) => match <[PathBuf; 1]>::try_from(paths) {
                Ok([path]) => self.show_properties(path),
                Err(_) => self
                    .ui_state
                    .report("Choisissez un seul élément pour voir ses propriétés."),
            },
            Action::SetProperties { path, change } => {
                if crate::fs::trash_bin::contains(&path) {
                    self.ui_state
                        .report("Les propriétés ne se modifient pas dans la corbeille.");
                } else {
                    self.set_properties(path, change);
                }
            }
            Action::ShowPreferences => {
                self.ui_state.show_preferences = true;
                self.ui_state.focus_preferences = true;
                self.launcher.look();
            }
            Action::NewWindow(folder) => {
                if let Err(err) = opener::open_new_window(&folder) {
                    self.ui_state
                        .report(format!("Impossible d'ouvrir une nouvelle fenêtre : {err}"));
                }
            }
            Action::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }

    /// Change l'affichage du dossier courant ; il n'est enregistré que s'il a
    /// vraiment changé (un zoom déjà au maximum n'écrit rien).
    fn change_view(&mut self, change: impl FnOnce(&mut FolderView)) -> bool {
        let before = self.settings.view;
        change(&mut self.settings.view);
        let changed = self.settings.view != before;
        if changed {
            self.remember_view();
        }
        changed
    }

    /// Le dossier affiché a changé de place : ce n'est pas une navigation.
    /// Si l'utilisateur est déjà en train d'aller ailleurs, on le laisse faire.
    pub(super) fn relocate(&mut self, target: PathBuf, ctx: &egui::Context) {
        if !matches!(self.loader.pending_purpose(), Some(Purpose::Go(_))) {
            self.load(target, Purpose::Relocate, ctx);
        }
    }

    /// Change de dossier. En cas d'échec, on reste où l'on est.
    pub(super) fn go(&mut self, target: PathBuf, travel: Travel, ctx: &egui::Context) {
        if travel == Travel::Visit && target == self.directory.path {
            // Revenir au dossier affiché abandonne une lecture en cours.
            self.loader.cancel();
            return;
        }
        self.load(target, Purpose::Go(travel), ctx);
    }

    /// Lit un dossier en arrière-plan ; le résultat est appliqué par
    /// [`Self::collect_loaded`], tout de suite s'il arrive vite.
    pub(super) fn load(&mut self, target: PathBuf, purpose: Purpose, ctx: &egui::Context) {
        let known = self.folder_views.known_views(&target);
        self.loader
            .request(target, purpose, self.settings.clone(), known);
        self.collect_loaded(ctx, QUICK_LOAD);
    }

    /// Applique la lecture terminée, s'il y en a une (attendue au plus `wait`).
    pub(super) fn collect_loaded(&mut self, ctx: &egui::Context, wait: Duration) {
        if let Some(loaded) = self.loader.poll(wait) {
            self.apply_loaded(loaded, ctx);
        }
    }

    fn apply_loaded(&mut self, loaded: Loaded, ctx: &egui::Context) {
        let Loaded {
            purpose,
            requested,
            settings,
            views,
            result,
        } = loaded;
        let mut directory = match result {
            Ok(directory) => directory,
            Err(err) => {
                let message = format!("Impossible d'ouvrir {} : {err}", requested.display());
                match purpose {
                    Purpose::Go(_) => {
                        self.ui_state.report(message);
                        self.ui_state.address = self.directory.path.display().to_string();
                    }
                    Purpose::Start => {
                        self.ui_state.report(message);
                        // « / » est toujours le repli.
                        if requested != Path::new("/") {
                            self.load(PathBuf::from("/"), Purpose::Relocate, ctx);
                        }
                    }
                    // Rien de lisible : on garde ce qui est affiché.
                    Purpose::Relocate | Purpose::Refresh => {}
                }
                return;
            }
        };
        // Sauf relecture du dossier affiché : l'affichage du dossier lu. (Au
        // lancement, le dossier vide affiché a déjà le même chemin.)
        if purpose != Purpose::Refresh || directory.path != self.directory.path {
            let (inherited, view) = views.resolve(|path| self.folder_views.known_view(path));
            self.folder_views.inherited = inherited;
            self.settings.view = view;
        }
        // Tri ou fichiers cachés changés pendant la lecture.
        if settings != self.settings {
            directory.apply(&self.settings);
        }
        match purpose {
            Purpose::Go(travel) => {
                let from = self.directory.path.clone();
                // En remontant, on sélectionne le dossier d'où l'on vient.
                if from.parent() == Some(directory.path.as_path()) {
                    directory.select_only(from.clone());
                    directory.apply(&self.settings);
                }
                match travel {
                    Travel::Visit => self.history.visit(from),
                    Travel::Back => self.history.commit_back(from),
                    Travel::Forward => self.history.commit_forward(from),
                }
            }
            // Même dossier relu : la sélection encore valable est conservée.
            Purpose::Refresh if directory.path == self.directory.path => {
                directory.restore_selection(&self.directory, &self.settings);
                self.directory = directory;
                self.reveal_in_tree(&requested);
                return;
            }
            Purpose::Refresh | Purpose::Relocate | Purpose::Start => {}
        }
        self.directory = directory;
        self.on_directory_changed(ctx);
    }

    fn go_to_address(&mut self, text: &str, ctx: &egui::Context) {
        if text.is_empty() {
            return;
        }
        let target = path::resolve(Path::new(text), &self.directory.path);
        if target.is_file() {
            self.open(target, ctx);
            self.ui_state.address = self.directory.path.display().to_string();
        } else {
            self.go(target, Travel::Visit, ctx);
        }
    }

    /// Entrée : ouvre l'élément, ou tous les fichiers sélectionnés.
    fn open_selected(&mut self, ctx: &egui::Context) {
        if let Some(target) = self.directory.single_selected().map(|e| e.path.clone()) {
            self.open(target, ctx);
            return;
        }
        let files: Vec<PathBuf> = self
            .directory
            .selected_entries()
            .filter(|e| !e.is_dir())
            .map(|e| e.path.clone())
            .collect();
        if files.len() > MAX_OPENED {
            self.ui_state.report(format!(
                "Sélectionnez au plus {MAX_OPENED} fichiers à ouvrir à la fois."
            ));
            return;
        }
        for file in files {
            self.open(file, ctx);
        }
    }

    /// « Ouvrir avec » : l'application choisie dans le menu.
    fn open_with(&mut self, id: &str, paths: &[PathBuf]) {
        let Some(app) = self.applications.find(id) else {
            self.ui_state
                .report(format!("L'application {id} n'est plus proposée."));
            return;
        };
        if opener::launch_count(&app, paths.len()) > MAX_OPENED {
            self.ui_state.report(format!(
                "{} s'ouvrirait une fois par fichier : sélectionnez-en au plus {MAX_OPENED}.",
                app.name
            ));
            return;
        }
        if let Err(err) = opener::open_with(&app, paths) {
            self.ui_state
                .report(format!("Impossible de lancer {} : {err}", app.name));
        }
    }

    fn open(&mut self, target: PathBuf, ctx: &egui::Context) {
        let Some(entry) = FileEntry::from_path(target.clone()) else {
            self.ui_state
                .report(format!("{} n'existe plus.", target.display()));
            self.refresh(ctx);
            return;
        };
        match entry.kind {
            FileKind::Folder => self.go(target, Travel::Visit, ctx),
            FileKind::BrokenLink | FileKind::Special => {
                self.ui_state
                    .report(format!("{} ne peut pas être ouvert.", entry.name));
            }
            // Jamais depuis la corbeille : un programme y est un déchet.
            _ if !trash_bin::contains(&target) && opener::is_program(&target, entry.mode) => {
                if let Err(err) = opener::run_program(&target) {
                    self.ui_state
                        .report(format!("Impossible de lancer {} : {err}", entry.name));
                }
            }
            _ => {
                if let Err(err) = opener::open_with_default_app(&target) {
                    self.ui_state.report(format!("Échec de xdg-open : {err}"));
                }
            }
        }
    }

    /// Ouvre l'arborescence jusqu'à `path`.
    pub(super) fn reveal_in_tree(&mut self, path: &Path) {
        let mut reads = Vec::new();
        self.tree.reveal(path, &mut reads);
        self.read_tree(reads);
    }

    /// Lit en arrière-plan ces dossiers de l'arborescence ; ce qui arrive vite
    /// s'affiche tout de suite.
    pub(super) fn read_tree(&mut self, reads: Vec<PathBuf>) {
        if !reads.is_empty() {
            self.tree_loader.request(reads);
            self.tree_loader.apply(&mut self.tree, QUICK_LOAD);
        }
    }

    pub(super) fn refresh(&mut self, ctx: &egui::Context) {
        let mut reads = Vec::new();
        self.tree.refresh(&mut reads);
        self.read_tree(reads);
        self.thumbnails.forget_failures();
        self.thumbnails.forget_folders();
        self.previews.forget();
        self.full_texts.forget();
        self.documents.forget();
        self.pictures.forget();
        self.git.invalidate();

        // Une lecture en cours (navigation, dossier suivi après un
        // déplacement) est relancée : c'est elle qui doit être fraîche.
        let folder_views = &self.folder_views;
        let restarted = self
            .loader
            .restart(self.settings.clone(), |path| folder_views.known_views(path));
        if !restarted {
            self.load(self.directory.path.clone(), Purpose::Refresh, ctx);
        } else {
            self.collect_loaded(ctx, QUICK_LOAD);
        }
    }

    /// Change la racine de l'arborescence selon le réglage. Les branches
    /// ouvertes sont conservées.
    fn rebuild_tree(&mut self) {
        let root = tree_root(&self.settings);
        if root == self.tree.path {
            return;
        }
        let old = std::mem::replace(&mut self.tree, TreeNode::new(root.clone()));
        let mut reads = Vec::new();
        if old.path.starts_with(&root) {
            self.tree.graft(old, &mut reads);
        } else if let Some(subtree) = old.into_subtree(&root) {
            self.tree = subtree;
        }
        reads.extend(self.tree.expand());
        self.tree.reveal(&self.directory.path, &mut reads);
        self.read_tree(reads);
        self.ui_state.scroll_tree_to_current = true;
    }

    fn toggle_node(&mut self, node_path: PathBuf, ctx: &egui::Context) {
        let Some(node) = self.tree.find_mut(&node_path) else {
            return;
        };
        if node.expanded {
            node.expanded = false;
            // Comme sous Windows 98 : replier un parent du dossier courant le sélectionne.
            if self.directory.path != node_path && self.directory.path.starts_with(&node_path) {
                self.go(node_path, Travel::Visit, ctx);
            }
        } else {
            // Relu à chaque ouverture.
            let read = node.reopen();
            self.read_tree(vec![read]);
        }
    }
}

/// Racine de l'arborescence : `/`, ou le dossier personnel (par défaut).
pub(super) fn tree_root(settings: &Settings) -> PathBuf {
    let home = (!settings.full_tree)
        .then(path::home_dir)
        .flatten()
        .filter(|home| home.is_absolute());
    home.unwrap_or_else(|| PathBuf::from("/"))
}
