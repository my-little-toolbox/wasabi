use std::path::Path;

use eframe::egui::{Align, Button, Layout, Rect, Response, Sense, Ui, pos2, vec2};

use super::shortcut::Shortcut;
use super::{View, commands, widgets};
use crate::model::action::Action;
use crate::model::integration::Integration;
use crate::model::settings::{IconSize, ViewMode};
use crate::model::symfony::{Daemon, DaemonState};
use crate::model::yarn::{Face as YarnFace, Script};
use crate::theme::chrome::MenuMark;
use crate::theme::icons::Icon;
use crate::theme::{Skin, chrome};
use crate::ui::widgets::Hint;

const BUTTON: eframe::egui::Vec2 = vec2(64.0, 44.0);
const ICON: f32 = 24.0;
/// Petite icône posée sur la principale (éléphant PHP, crabe Rust).
const BADGE: f32 = 21.0;
/// Flèche qui ouvre la liste des affichages, collée au bouton « Affichage ».
const ARROW: eframe::egui::Vec2 = vec2(14.0, 44.0);

/// Marges du thème en haut et en bas d'un bouton (`toolbar-button
/// { padding }`, entre le relief et le contenu).
fn padding(ui: &Ui) -> (f32, f32) {
    Skin::of(ui.ctx())
        .parts
        .toolbar
        .padding
        .map_or((0.0, 0.0), |p| (p.top, p.bottom))
}

/// Taille d'un bouton (`BUTTON`, `ARROW`), marges du thème comprises.
fn size(ui: &Ui, base: eframe::egui::Vec2) -> eframe::egui::Vec2 {
    let (top, bottom) = padding(ui);
    base + vec2(0.0, top + bottom)
}

/// Haut du contenu d'un bouton, sous la marge du thème.
fn content_top(ui: &Ui, rect: Rect) -> eframe::egui::Pos2 {
    rect.center_top() + vec2(0.0, padding(ui).0)
}

pub fn show(ui: &mut Ui, view: &View<'_>, actions: &mut Vec<Action>) {
    chrome::bar_separator(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 1.0;
        let mut add = |ui: &mut Ui, icon, label, enabled, action| {
            if button(ui, view, Face::new(icon, label), enabled, false).clicked() {
                actions.push(action);
            }
        };

        let back = view.history.peek_back().is_some();
        let forward = view.history.peek_forward().is_some();
        let up = view.directory.path.parent().is_some();
        add(ui, Icon::Back, "Précédent", back, Action::Back);
        add(ui, Icon::Forward, "Suivant", forward, Action::Forward);
        add(ui, Icon::Up, "Parent", up, Action::Up);
        add(ui, Icon::Refresh, "Actualiser", true, Action::Refresh);

        // Fait défiler les tailles d'icônes puis la vue « Détails ».
        let next = match (view.settings.view.mode, view.settings.view.icon_size) {
            (ViewMode::Details, _) => Action::SetIconSize(IconSize::Small),
            (ViewMode::Icons, IconSize::ExtraLarge) => Action::SetViewMode(ViewMode::Details),
            (ViewMode::Icons, size) => Action::SetIconSize(size.step(1)),
        };
        ui.spacing_mut().item_spacing.x = 0.0;
        add(ui, Icon::Views, "Affichage", true, next);
        view_menu(ui, view, actions);
        ui.spacing_mut().item_spacing.x = 1.0;

        let shown = view.terminal.is_some();
        if button(ui, view, Face::new(Icon::Terminal, "Terminal"), true, shown)
            .hint(format!(
                "Afficher ou masquer le terminal ({})",
                Shortcut::ToggleTerminal.label()
            ))
            .clicked()
        {
            actions.push(Action::ToggleTerminal);
        }

        editor_button(ui, view, actions);

        if let Some(makefile) = &view.directory.makefile {
            makefile_menu(ui, view, &makefile.targets, actions);
        }

        // Boutons des intégrations, au bout de la barre (de droite à gauche) :
        // projet Rust tout au bout, puis front Yarn, puis serveur et proxy
        // d'un projet PHP.
        let integrations = &view.settings.integrations;
        let rust = view.directory.rust_project && integrations.enabled(Integration::Cargo);
        let yarn = view.directory.yarn_project && integrations.enabled(Integration::Yarn);
        let php = view.directory.php_project && integrations.enabled(Integration::Symfony);
        if rust || yarn || php {
            let project = &view.directory.path;
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if rust {
                    cargo_button(ui, view, project, actions);
                }
                if yarn {
                    yarn_button(ui, view, project, actions);
                }
                if php {
                    for daemon in [Daemon::Proxy, Daemon::Server] {
                        symfony_button(ui, view, project, daemon, actions);
                    }
                }
            });
        }
    });
    chrome::bar_separator(ui);
}

/// Bouton « Éditeur » : l'éditeur de l'utilisateur sur la sélection, ou seul
/// dans le dossier affiché. Inactif dans la corbeille.
fn editor_button(ui: &mut Ui, view: &View<'_>, actions: &mut Vec<Action>) {
    let enabled = !crate::fs::trash_bin::contains(&view.directory.path);
    let editor = &view.settings.editor;
    let place = if editor.in_terminal {
        " dans le terminal"
    } else {
        ""
    };
    let response = button(ui, view, Face::new(Icon::Editor, "Éditeur"), enabled, false);
    if response
        .hint(format!(
            "Ouvrir la sélection, ou le dossier, avec {}{place} ({})",
            editor.program(),
            Shortcut::OpenInEditor.label()
        ))
        .clicked()
    {
        actions.push(commands::open_in_editor(view.directory));
    }
}

/// Flèche du bouton « Affichage » : choisit l'affichage en un clic, là où le
/// bouton les fait défiler.
fn view_menu(ui: &mut Ui, view: &View<'_>, actions: &mut Vec<Action>) {
    let (rect, response) = ui.allocate_exact_size(size(ui, ARROW), Sense::CLICK);
    let pressed = widgets::menu_open(ui, &response) || response.is_pointer_button_down_on();
    let offset = chrome::toolbar_button(ui, rect, response.hovered(), pressed);

    // Triangle pointe en bas, à la hauteur de l'icône des boutons voisins.
    let center = content_top(ui, rect) + vec2(0.0, 15.0) + offset;
    widgets::triangle(ui, center, 3.5, -2.0, 2.0, Skin::of(ui.ctx()).text);

    let response = response.hint("Choisir l'affichage");
    widgets::popup_menu(&response, |ui| commands::view_choices(ui, view, actions));
}

/// Bouton « Makefile », présent si le dossier en a un : il déplie toujours
/// la liste des cibles (pas d'action par défaut) ; en choisir une la lance
/// dans le terminal.
fn makefile_menu(ui: &mut Ui, view: &View<'_>, targets: &[String], actions: &mut Vec<Action>) {
    let (rect, response) = ui.allocate_exact_size(size(ui, BUTTON), Sense::CLICK);
    let open = widgets::menu_open(ui, &response);
    let face = Face::new(Icon::Makefile, "Makefile");
    paint_button(ui, view, rect, &response, face, true, open);
    let response = response.hint("Lancer une cible du Makefile dans le terminal");
    widgets::popup_menu(&response, |ui| makefile_targets(ui, view, targets, actions));
}

fn makefile_targets(ui: &mut Ui, view: &View<'_>, targets: &[String], actions: &mut Vec<Action>) {
    {
        if targets.is_empty() {
            ui.add_enabled(false, Button::new("Aucune cible"));
        }
        for target in targets {
            let action = Action::RunMake {
                folder: view.directory.path.clone(),
                target: target.clone(),
            };
            commands::item(ui, actions, true, target, None, action);
        }
    }
}

/// Bouton « Lancer » d'un projet Rust : `cargo run` dans le terminal.
fn cargo_button(ui: &mut Ui, view: &View<'_>, project: &Path, actions: &mut Vec<Action>) {
    let face = Face {
        badge: Some(Icon::RustCrab),
        ..Face::new(Icon::Play, "Lancer")
    };
    if button(ui, view, face, true, false)
        .hint("Lancer le projet Rust dans le terminal (cargo run)")
        .clicked()
    {
        actions.push(Action::CargoRun {
            folder: project.to_path_buf(),
        });
    }
}

/// Bouton Yarn et sa flèche (disposition de droite à gauche : la flèche
/// d'abord). Le bouton compile (`yarn build`), ou, en mode « surveiller »,
/// lance et arrête `yarn watch` ; la flèche choisit le mode.
fn yarn_button(ui: &mut Ui, view: &View<'_>, project: &Path, actions: &mut Vec<Action>) {
    let status = view.yarn.status(project);
    let request = |request| Action::Yarn {
        project: project.to_path_buf(),
        request,
    };

    let spacing = ui.spacing().item_spacing.x;
    ui.spacing_mut().item_spacing.x = 0.0;
    let (rect, response) = ui.allocate_exact_size(size(ui, ARROW), Sense::CLICK);
    let pressed = widgets::menu_open(ui, &response) || response.is_pointer_button_down_on();
    let offset = chrome::toolbar_button(ui, rect, response.hovered(), pressed);
    let center = content_top(ui, rect) + vec2(0.0, 15.0) + offset;
    widgets::triangle(ui, center, 3.5, -2.0, 2.0, Skin::of(ui.ctx()).text);
    let response = response.hint("Choisir : compiler ou surveiller");
    widgets::popup_menu(&response, |ui| {
        for script in [Script::Build, Script::Watch] {
            let label = format!("{} (yarn {})", script.label(), script.name());
            let checked = status.mode == script;
            match status.choose(script) {
                Some(choice) => commands::radio(ui, actions, checked, &label, request(choice)),
                None => {
                    ui.add_enabled_ui(false, |ui| {
                        chrome::menu_toggle(ui, MenuMark::Radio(checked), &label, "");
                    });
                }
            }
        }
    });

    let (icon, label, hint) = match (status.face(), status.running) {
        (_, Some(Script::Build)) => (
            Icon::Hammer,
            "Compiler",
            "Compilation en cours (yarn build)…",
        ),
        (YarnFace::Build, _) => (Icon::Hammer, "Compiler", "Compiler le front (yarn build)"),
        (YarnFace::Watch, _) => (
            Icon::Infinity,
            "Surveiller",
            "Recompiler le front à chaque modification (yarn watch)",
        ),
        (YarnFace::Stop, _) => (Icon::Stop, "Arrêter", "Arrêter yarn watch"),
    };
    let face = Face {
        badge: Some(Icon::YarnCat),
        ..Face::new(icon, label)
    };
    let click = status.click();
    let response = button(ui, view, face, click.is_some(), false);
    if response.hint(hint).clicked()
        && let Some(click) = click
    {
        actions.push(request(click));
    }
    ui.spacing_mut().item_spacing.x = spacing;
}

/// Bouton d'un démon de la CLI Symfony : « lancer » s'il est arrêté,
/// « arrêter » s'il tourne ; inactif tant que l'état n'est pas connu ou
/// qu'une commande attend son résultat.
fn symfony_button(
    ui: &mut Ui,
    view: &View<'_>,
    project: &Path,
    daemon: Daemon,
    actions: &mut Vec<Action>,
) {
    let (name, verb) = match daemon {
        Daemon::Server => ("le serveur Symfony", "server"),
        Daemon::Proxy => ("le proxy Symfony", "proxy"),
    };
    let (icon, start, hint) = match view.symfony.state(daemon) {
        DaemonState::Stopped => (
            Icon::Play,
            Some(true),
            format!("Lancer {name} en arrière-plan (symfony {verb}:start)"),
        ),
        DaemonState::Running => (
            Icon::Stop,
            Some(false),
            format!("Arrêter {name} (symfony {verb}:stop)"),
        ),
        DaemonState::Busy { starting: true } => (Icon::Stop, None, format!("Démarrage de {name}…")),
        DaemonState::Busy { starting: false } => (Icon::Play, None, format!("Arrêt de {name}…")),
        DaemonState::Unknown => (Icon::Play, None, format!("État de {name} inconnu")),
        DaemonState::Missing => (
            Icon::Play,
            None,
            "La commande « symfony » est introuvable".to_owned(),
        ),
    };
    let face = Face {
        badge: Some(Icon::PhpElephant),
        ..Face::new(icon, daemon.label())
    };
    let response = button(ui, view, face, start.is_some(), false);
    if response.hint(hint).clicked()
        && let Some(start) = start
    {
        actions.push(Action::Symfony {
            daemon,
            start,
            project: project.to_path_buf(),
        });
    }
}

/// Ce qu'affiche un bouton de la barre.
pub(super) struct Face<'a> {
    icon: Icon,
    /// Petite icône en bas à droite de la principale (éléphant PHP, crabe
    /// Rust).
    badge: Option<Icon>,
    label: &'a str,
}

impl<'a> Face<'a> {
    pub(super) fn new(icon: Icon, label: &'a str) -> Self {
        Self {
            icon,
            badge: None,
            label,
        }
    }
}

/// Bouton plat qui prend du relief au survol, comme dans IE4 / Windows 98.
/// `active` : bouton bascule enfoncé (terminal affiché).
pub(super) fn button(
    ui: &mut Ui,
    view: &View<'_>,
    face: Face<'_>,
    enabled: bool,
    active: bool,
) -> Response {
    let sense = if enabled { Sense::CLICK } else { Sense::HOVER };
    let (rect, response) = ui.allocate_exact_size(size(ui, BUTTON), sense);
    paint_button(ui, view, rect, &response, face, enabled, active);
    response
}

/// Dessin d'un bouton de la barre : relief, icône et libellé.
fn paint_button(
    ui: &Ui,
    view: &View<'_>,
    rect: Rect,
    response: &Response,
    face: Face<'_>,
    enabled: bool,
    active: bool,
) {
    let pressed = enabled && (active || response.is_pointer_button_down_on());
    let skin = Skin::of(ui.ctx());
    let offset = chrome::toolbar_button(ui, rect, enabled && response.hovered(), pressed);
    let icon_rect =
        Rect::from_center_size(content_top(ui, rect) + vec2(0.0, 15.0), vec2(ICON, ICON));
    let (tint, text_color) = if enabled {
        (Skin::PLAIN_TINT, skin.text)
    } else {
        (skin.disabled_tint(), skin.weak_text)
    };
    let painter = ui.painter();
    view.icons
        .paint(painter, icon_rect.translate(offset), face.icon, tint);
    if let Some(badge) = face.badge {
        let badge_rect =
            Rect::from_min_size(icon_rect.center() + vec2(0.0, -7.0), vec2(BADGE, BADGE));
        view.icons
            .paint(painter, badge_rect.translate(offset), badge, tint);
    }

    let bottom = rect.max - vec2(0.0, padding(ui).1);
    let text_rect = Rect::from_min_max(pos2(rect.left(), bottom.y - 16.0), bottom);
    widgets::centered_text(ui, text_rect.translate(offset), face.label, text_color);
}
