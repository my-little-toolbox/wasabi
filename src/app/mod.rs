//! L'application : possède l'état, dessine l'interface, exécute les actions.

mod actions;
mod appearance;
mod bookmarks;
mod branches;
mod clipboard;
mod desktop_colors;
mod desktop_dnd;
mod editor;
mod file_actions;
mod gitignore;
mod launcher;
mod loading;
mod preview;
mod properties;
mod shortcuts;
mod tasks;
mod terminal;
mod tree_loading;
mod updates;
mod view_saving;

use std::path::PathBuf;
use std::time::Duration;

use eframe::egui;

use crate::apps::Applications;
use crate::completion::Completions;
use crate::desktop::dnd::Dnd;
use crate::fs::path::home_dir;
use crate::fs::preferences;
use crate::fs::tree::TreeNode;
use crate::git::GitService;
use crate::help::images::HelpImages;
use crate::launcher::Launcher;
use crate::model::action::Action;
use crate::model::directory::Directory;
use crate::model::history::History;
use crate::model::integration::Integration;
use crate::model::palette::Palette;
use crate::model::settings::Settings;
use crate::preview::{Documents, Pictures, TextPreviews};
use crate::symfony::SymfonyService;
use crate::theme::icons::Icons;
use crate::thumbnail::Thumbnails;
use crate::ui::{self, UiState};
use crate::update::Updates;
use crate::yarn::YarnService;
use loading::{Loader, Purpose};
use tasks::TaskManager;
use tree_loading::TreeLoader;
use view_saving::FolderViewStore;

pub struct ExplorerApp {
    settings: Settings,
    directory: Directory,
    history: History,
    tree: TreeNode,
    icons: Icons,
    thumbnails: Thumbnails,
    previews: TextPreviews,
    /// Mode « aperçu » : texte entier et image en pleine résolution.
    full_texts: TextPreviews,
    /// Documents de Cracotte (zone d'information et mode « aperçu »).
    documents: Documents,
    pictures: Pictures,
    /// Captures du manuel, pour l'aide.
    help_images: HelpImages,
    completions: Completions,
    /// Applications de « Ouvrir avec ».
    applications: Applications,
    git: GitService,
    /// `git switch` et `git branch -D` demandés depuis la barre d'état.
    branches: branches::BranchCommands,
    /// Serveur et proxy Symfony du projet PHP affiché.
    symfony: SymfonyService,
    /// `yarn build` et `yarn watch` des projets Yarn.
    yarn: YarnService,
    /// Fenêtre « Propriétés » : lecture et modifications.
    properties: properties::PropertiesService,
    /// Recherche et installation d'une version plus récente.
    updates: Updates,
    /// Entrée de l'AppImage dans le menu des applications.
    launcher: Launcher,
    ui_state: UiState,
    tasks: TaskManager,
    /// Lecture du prochain dossier à afficher.
    loader: Loader,
    /// Lecture des dossiers de l'arborescence.
    tree_loader: TreeLoader,
    /// Glisser-déposer avec les autres applications (X11 seulement).
    dnd: Option<Dnd>,
    /// Relectures prévues après un dépôt chez une autre application.
    refresh_at: Vec<std::time::Instant>,
    /// La position du pointeur a été donnée à egui pendant un survol externe.
    pointer_injected: bool,
    /// Fichiers copiés ou coupés, et presse-papiers du système.
    clipboard: clipboard::Clipboard,
    /// Terminaux intégrés, le premier lancé au premier affichage.
    terminal: Option<terminal::TerminalState>,
    /// Jeu de couleurs appliqué à l'écran.
    applied_palette: Option<Palette>,
    /// Couleurs du thème appliqué par xfce-plus.
    desktop_colors: desktop_colors::DesktopColors,
    /// Fichier des préférences (absent sans dossier personnel).
    preferences_file: Option<PathBuf>,
    saved_settings: Settings,
    /// Affichage propre à chaque dossier (`.wasabicfg`, `folders.conf`).
    folder_views: FolderViewStore,
    /// Ajout de `.wasabicfg` au `.gitignore` global.
    gitignore: gitignore::GitignoreOffer,
    /// Favoris et leur fichier.
    bookmarks: bookmarks::BookmarkStore,
}

impl ExplorerApp {
    pub fn new(cc: &eframe::CreationContext<'_>, start_dir: Option<PathBuf>) -> Self {
        let preferences_file = preferences::default_path();
        let settings = preferences_file
            .as_deref()
            .map(preferences::load)
            .unwrap_or_default();
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
        let wanted = start_dir
            .map(|p| crate::fs::path::resolve(&p, &cwd))
            .or_else(home_dir)
            .unwrap_or(cwd);

        let mut app = Self {
            settings: settings.clone(),
            // Vide le temps de la lecture, qui se fait en arrière-plan.
            directory: Directory::empty(wanted.clone()),
            history: History::default(),
            tree: TreeNode::new(actions::tree_root(&settings)),
            icons: Icons::default(),
            thumbnails: Thumbnails::new(&cc.egui_ctx),
            previews: TextPreviews::head(&cc.egui_ctx),
            full_texts: TextPreviews::full(&cc.egui_ctx),
            documents: Documents::new(&cc.egui_ctx),
            pictures: Pictures::new(&cc.egui_ctx),
            help_images: HelpImages::new(&cc.egui_ctx),
            completions: Completions::new(&cc.egui_ctx),
            applications: Applications::new(&cc.egui_ctx),
            git: GitService::new(&cc.egui_ctx),
            branches: branches::BranchCommands::new(&cc.egui_ctx),
            symfony: SymfonyService::new(&cc.egui_ctx),
            yarn: YarnService::new(&cc.egui_ctx),
            properties: properties::PropertiesService::new(&cc.egui_ctx),
            updates: Updates::start(&cc.egui_ctx, settings.check_updates),
            launcher: Launcher::start(&cc.egui_ctx),
            ui_state: UiState::default(),
            tasks: TaskManager::new(&cc.egui_ctx),
            loader: Loader::new(&cc.egui_ctx),
            tree_loader: TreeLoader::new(&cc.egui_ctx),
            dnd: connect_dnd(cc),
            refresh_at: Vec::new(),
            pointer_injected: false,
            clipboard: clipboard::Clipboard::new(&cc.egui_ctx),
            terminal: None,
            applied_palette: None,
            desktop_colors: desktop_colors::DesktopColors::start(&cc.egui_ctx),
            preferences_file,
            saved_settings: settings.persistent(),
            folder_views: FolderViewStore::new(&cc.egui_ctx),
            gitignore: gitignore::GitignoreOffer::start(&cc.egui_ctx),
            bookmarks: bookmarks::BookmarkStore::load(),
        };
        if let Some(problem) = app.bookmarks.problem.take() {
            app.ui_state.report(problem);
        }
        // Avant la première image : pas d'éclair dans d'autres couleurs.
        app.sync_appearance(&cc.egui_ctx);
        let root = app.tree.expand();
        app.read_tree(root.into_iter().collect());
        app.on_directory_changed(&cc.egui_ctx);
        app.load(wanted, Purpose::Start, &cc.egui_ctx);
        app
    }

    /// Synchronise tout ce qui dépend du dossier courant.
    fn on_directory_changed(&mut self, ctx: &egui::Context) {
        // La corbeille a son entrée à part : l'arbre ne s'ouvre pas jusqu'à
        // `.local/share/Trash`.
        if !crate::fs::trash_bin::contains(&self.directory.path) {
            self.reveal_in_tree(&self.directory.path.clone());
        }
        self.thumbnails.forget_folders();
        self.close_preview();
        let path = &self.directory.path;
        self.ui_state.on_directory_changed(path);

        let title = folder_title(path);
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!("{title} - Wasabi")));
    }
}

impl ExplorerApp {
    /// Résultats des tâches terminées.
    fn collect_tasks(&mut self, ctx: &egui::Context) {
        while let Some(report) = self.tasks.poll() {
            self.follow_moves(&report.moved, ctx);
            self.refresh(ctx);
            // Ce qui vient d'être collé ou renommé ici est sélectionné.
            let here: Vec<PathBuf> = report
                .placed
                .into_iter()
                .filter(|p| p.parent() == Some(self.directory.path.as_path()))
                .collect();
            if !here.is_empty() {
                self.directory.set_selection(here);
                self.ui_state.tree_focus = None;
                self.ui_state.scroll_to_selection = true;
            }
            if !report.errors.is_empty() {
                const SHOWN: usize = 8;
                let mut message = "Certaines opérations ont échoué :".to_owned();
                for error in report.errors.iter().take(SHOWN) {
                    message += &format!("\n• {error}");
                }
                if report.errors.len() > SHOWN {
                    message += &format!("\n… et {} autres.", report.errors.len() - SHOWN);
                }
                self.ui_state.report(message);
            }
        }
        if self.tasks.busy() {
            // La progression doit avancer même sans mouvement de souris.
            ctx.request_repaint_after(Duration::from_millis(100));
            // Quitter au milieu d'une copie laisserait un travail à moitié fait.
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.updates.restart_in(None);
                self.ui_state.report(
                    "Des actions sont en cours. Attendez leur fin ou annulez-les \
                     (icône en bas à droite) avant de fermer."
                        .to_owned(),
                );
            }
        }
    }
}

impl ExplorerApp {
    /// Ce que les fils d'arrière-plan ont terminé depuis l'image précédente.
    fn poll_background(&mut self, ctx: &egui::Context) {
        self.poll_clipboard(ctx);
        self.desktop_colors.poll();
        self.icons.poll(ctx, self.settings.icons);
        self.collect_loaded(ctx, Duration::ZERO);
        self.tree_loader.apply(&mut self.tree, Duration::ZERO);
        // Le fil réveille l'interface à la fin ; avant, il faut une image
        // pour annoncer une lecture qui traîne.
        if let Some((_, elapsed)) = self.loader.pending()
            && elapsed < ui::LOADING_NOTICE
        {
            ctx.request_repaint_after(ui::LOADING_NOTICE - elapsed);
        }
        self.collect_tasks(ctx);
        self.collect_saved_views();
        self.offer_gitignore();
        self.update_terminal(ctx);
        let directory = &self.directory;
        let symfony = self.settings.integrations.enabled(Integration::Symfony);
        let project = (symfony && directory.php_project).then_some(directory.path.as_path());
        for failure in self.symfony.poll(project, ctx) {
            self.ui_state.report(failure);
        }
        self.collect_yarn(ctx);
        self.collect_branch_commands(ctx);
        self.collect_properties(ctx);
        self.collect_updates();
        self.collect_launcher(ctx);
        // On a pu travailler ailleurs (éditeur, terminal) : relire Git.
        let refocused = ctx.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::WindowFocused(true)))
        });
        if refocused {
            self.git.invalidate();
            // Un commit change les lignes montrées comme modifiées.
            self.previews.revise();
            self.full_texts.revise();
        }
    }
}

impl ExplorerApp {
    /// Fin d'un `yarn build` ou `yarn watch` : échec signalé ; le dossier
    /// affiché est relu s'il est dans le projet (fichiers compilés).
    fn collect_yarn(&mut self, ctx: &egui::Context) {
        let mut reread = false;
        for finished in self.yarn.poll() {
            if let Some(failure) = finished.failure {
                self.ui_state.report(failure);
            }
            reread |= self.directory.path.starts_with(&finished.project);
        }
        if reread {
            self.refresh(ctx);
        }
    }
}

/// Nom d'un dossier pour la fenêtre et les favoris.
fn folder_title(path: &std::path::Path) -> String {
    if path.parent().is_none() {
        "Poste de travail".to_owned()
    } else if crate::fs::trash_bin::is_root(path) {
        "Corbeille".to_owned()
    } else {
        crate::fs::entry::display_name(path)
    }
}

fn connect_dnd(cc: &eframe::CreationContext<'_>) -> Option<Dnd> {
    use raw_window_handle::HasWindowHandle;
    let window = cc.window_handle().ok()?.as_raw();
    let ctx = cc.egui_ctx.clone();
    Dnd::connect(window, move || ctx.request_repaint())
}

impl eframe::App for ExplorerApp {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.inject_external_pointer(ctx, raw_input);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.updates.on_exit();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Avant tout widget : Ctrl+C, Ctrl+X et Ctrl+V d'un champ de saisie.
        ui::clipboard_keys::apply(ui.ctx());
        self.poll_background(ui.ctx());
        let tasks = self.tasks.snapshot();

        let mut actions: Vec<Action> = Vec::new();
        shortcuts::collect(
            ui.ctx(),
            &self.ui_state,
            &self.settings,
            &self.directory,
            &mut actions,
        );

        self.follow_external_drag(ui.ctx());
        self.thumbnails.begin_frame(ui.ctx());

        let marker = self.git.marker(&self.directory.path);
        let view = ui::View {
            settings: &self.settings,
            desktop_palette: self.desktop_colors.palette(),
            directory: &self.directory,
            history: &self.history,
            tree: &self.tree,
            icons: &self.icons,
            bookmarks: &self.bookmarks.bookmarks,
            terminal: self
                .terminal
                .as_ref()
                .filter(|t| t.visible)
                .map(|t| t.view()),
            terminal_maximized: self.terminal_maximized(),
            thumbnails: &self.thumbnails,
            previews: &self.previews,
            full_texts: &self.full_texts,
            documents: &self.documents,
            pictures: &self.pictures,
            help_images: &self.help_images,
            completions: &self.completions,
            applications: &self.applications,
            git: &self.git,
            branch_busy: self.branches.busy(),
            properties: self.properties.sheet(),
            symfony: &self.symfony,
            yarn: &self.yarn,
            updates: &self.updates,
            launcher: &self.launcher,
            marker: marker.as_ref(),
            tasks: &tasks,
            cut: self.clipboard.cut_paths(),
            can_paste: self.clipboard.can_paste(),
            loading: self.loader.pending(),
        };
        ui::show(ui, &view, &mut self.ui_state, &mut actions);
        self.thumbnails.end_frame();
        self.answer_external_drag();
        self.follow_drag_out(ui.ctx());

        if !actions.is_empty() {
            let ctx = ui.ctx().clone();
            for action in actions {
                self.handle(action, &ctx);
            }
            ctx.request_repaint();
        }
        self.sync_preview();
        self.save_preferences();
        self.sync_appearance(ui.ctx());
    }
}
