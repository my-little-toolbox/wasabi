//! Fenêtre « Aide de Wasabi » : le manuel intégré, disposé comme l'aide HTML
//! de Windows 98. Barre d'outils (Masquer, Précédent, Suivant, Accueil),
//! onglets Sommaire / Index / Rechercher à gauche, page à droite. Fenêtre du
//! système à part, redimensionnable, qui ne bloque pas la fenêtre
//! principale. La navigation est un état purement visuel ; seuls les liens
//! web passent par une action (`Action::OpenUrl`).

mod navigation;
mod page;

use std::collections::HashSet;

use eframe::egui::{
    CentralPanel, Context, Frame, Key, Margin, Modifiers, Panel, Ui, ViewportBuilder,
    ViewportCommand, ViewportId, vec2,
};

use super::toolbar::{Face, button};
use super::{UiState, View};
use crate::help::markdown::Target;
use crate::help::search::Hit;
use crate::help::{self, HOME};
use crate::model::action::Action;
use crate::theme::icons::Icon;
use crate::theme::{Skin, chrome};
use crate::ui::widgets::Hint;

/// Page affichée et titre visé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub page: String,
    pub anchor: Option<String>,
}

impl Location {
    /// `page.md`, ou `page.md#titre` pour un titre de la page.
    fn page(page: &str) -> Self {
        let (page, anchor) = match page.split_once('#') {
            Some((page, anchor)) => (page, Some(anchor.to_owned())),
            None => (page, None),
        };
        Self {
            page: page.to_owned(),
            anchor,
        }
    }
}

/// État de la fenêtre d'aide, gardé à sa fermeture.
pub struct HelpState {
    open: bool,
    /// La fenêtre doit passer au premier plan.
    focus: bool,
    location: Location,
    back: Vec<Location>,
    forward: Vec<Location>,
    /// Onglet de gauche : Sommaire, Index, Rechercher.
    tab: usize,
    /// Onglets masqués (bouton « Masquer »).
    navigation_hidden: bool,
    /// Livres ouverts du sommaire (page du chapitre).
    expanded: HashSet<String>,
    index_query: String,
    search_query: String,
    /// Résultats de `searched`.
    hits: Vec<Hit>,
    searched: String,
    /// Captures affichées en taille réelle plutôt qu'à la largeur de la page.
    enlarged: HashSet<String>,
    /// La page doit revenir en haut, ou montrer ce titre (image suivante).
    scroll: Option<Option<String>>,
}

impl Default for HelpState {
    fn default() -> Self {
        Self {
            open: false,
            focus: false,
            location: Location::page(HOME),
            back: Vec::new(),
            forward: Vec::new(),
            tab: 0,
            navigation_hidden: false,
            expanded: HashSet::new(),
            index_query: String::new(),
            search_query: String::new(),
            hits: Vec::new(),
            searched: String::new(),
            enlarged: HashSet::new(),
            scroll: None,
        }
    }
}

impl HelpState {
    /// Ouvre l'aide (au premier plan), à la page `page` (`page.md#titre`)
    /// si elle est donnée.
    pub fn show(&mut self, page: Option<&str>) {
        self.open = true;
        self.focus = true;
        if let Some(page) = page {
            self.go(Location::page(page));
        }
    }

    /// Affiche `location`, gardée dans l'historique.
    fn go(&mut self, location: Location) {
        if help::manual().page(&location.page).is_none() {
            return;
        }
        if location.page == self.location.page && location.anchor == self.location.anchor {
            self.scroll = Some(location.anchor);
            return;
        }
        let previous = std::mem::replace(&mut self.location, location);
        self.back.push(previous);
        self.forward.clear();
        self.arrive();
    }

    fn go_back(&mut self) {
        if let Some(location) = self.back.pop() {
            let current = std::mem::replace(&mut self.location, location);
            self.forward.push(current);
            self.arrive();
        }
    }

    fn go_forward(&mut self) {
        if let Some(location) = self.forward.pop() {
            let current = std::mem::replace(&mut self.location, location);
            self.back.push(current);
            self.arrive();
        }
    }

    /// Nouvelle page : défilement vers le titre visé, livre du chapitre
    /// ouvert dans le sommaire.
    fn arrive(&mut self) {
        self.scroll = Some(self.location.anchor.clone());
        if self.location.page != HOME {
            self.expanded.insert(self.location.page.clone());
        }
    }

    /// Suit un lien de la page ou des onglets.
    fn follow(&mut self, target: Target, actions: &mut Vec<Action>) {
        match target {
            Target::Page { page, anchor } => self.go(Location { page, anchor }),
            Target::Web(url) => actions.push(Action::OpenUrl(url)),
            Target::Outside(_) => {}
        }
    }
}

/// Affiche la fenêtre si elle est ouverte ; la ferme sur le bouton de
/// fermeture du gestionnaire de fenêtres.
pub fn window(ctx: &Context, view: &View<'_>, state: &mut UiState, actions: &mut Vec<Action>) {
    let help = &mut state.help;
    if !help.open {
        return;
    }
    let builder = ViewportBuilder::default()
        .with_title("Aide de Wasabi")
        .with_inner_size(vec2(900.0, 620.0))
        .with_min_inner_size(vec2(480.0, 320.0))
        .with_icon(view.icons.window_icon());
    let focus = std::mem::take(&mut help.focus);
    let id = ViewportId::from_hash_of("help");
    let close = ctx.show_viewport_immediate(id, builder, |ui, _class| {
        super::clipboard_keys::apply(ui.ctx());
        if focus {
            ui.ctx().send_viewport_cmd(ViewportCommand::Focus);
        }
        contents(ui, view, help, actions);
        ui.input(|i| i.viewport().close_requested())
    });
    if close {
        help.open = false;
    }
}

fn contents(ui: &mut Ui, view: &View<'_>, help: &mut HelpState, actions: &mut Vec<Action>) {
    let skin = Skin::of(ui.ctx());
    let lines = !skin.beveled;
    let bar = Frame::new()
        .fill(skin.panel)
        .inner_margin(Margin::symmetric(4, 2));
    let body = Frame::new().fill(skin.panel).inner_margin(Margin::same(4));

    // Alt+← et Alt+→, comme dans la fenêtre principale.
    let (back, forward) = ui.input_mut(|i| {
        (
            i.consume_key(Modifiers::ALT, Key::ArrowLeft),
            i.consume_key(Modifiers::ALT, Key::ArrowRight),
        )
    });
    if back {
        help.go_back();
    }
    if forward {
        help.go_forward();
    }

    Panel::top("help_toolbar")
        .frame(bar)
        .show_separator_line(lines)
        .show(ui, |ui| toolbar(ui, view, help));

    let mut clicked = None;
    if !help.navigation_hidden {
        Panel::left("help_navigation")
            .resizable(true)
            .default_size(260.0)
            .size_range(160.0..=(ui.available_width() * 0.6).max(160.0))
            .frame(body)
            .show_separator_line(lines)
            .show(ui, |ui| navigation::show(ui, view, help, &mut clicked));
    }
    CentralPanel::default()
        .frame(body)
        .show(ui, |ui| page::show(ui, view, help, &mut clicked));
    if let Some(target) = clicked {
        help.follow(target, actions);
    }
}

fn toolbar(ui: &mut Ui, view: &View<'_>, help: &mut HelpState) {
    chrome::bar_separator(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 1.0;
        let label = if help.navigation_hidden {
            "Afficher"
        } else {
            "Masquer"
        };
        if button(ui, view, Face::new(Icon::HelpPane, label), true, false)
            .hint("Afficher ou masquer les onglets Sommaire, Index et Rechercher")
            .clicked()
        {
            help.navigation_hidden = !help.navigation_hidden;
        }
        let back = !help.back.is_empty();
        let forward = !help.forward.is_empty();
        if button(ui, view, Face::new(Icon::Back, "Précédent"), back, false).clicked() {
            help.go_back();
        }
        if button(
            ui,
            view,
            Face::new(Icon::Forward, "Suivant"),
            forward,
            false,
        )
        .clicked()
        {
            help.go_forward();
        }
        if button(ui, view, Face::new(Icon::Home, "Accueil"), true, false)
            .hint("Sommaire du manuel")
            .clicked()
        {
            help.go(Location::page(HOME));
        }
    });
    chrome::bar_separator(ui);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_goes_back_and_forward() {
        let mut help = HelpState::default();
        help.show(Some("02-fenetre-principale.md"));
        help.go(Location {
            page: "07-favoris.md".into(),
            anchor: Some("barre-des-favoris".into()),
        });
        assert_eq!(help.scroll, Some(Some("barre-des-favoris".into())));
        help.go_back();
        assert_eq!(help.location, Location::page("02-fenetre-principale.md"));
        help.go_back();
        assert_eq!(help.location, Location::page(HOME));
        help.go_forward();
        help.go_forward();
        assert_eq!(help.location.page, "07-favoris.md");
        assert!(help.forward.is_empty());
        // Le livre du chapitre visité s'ouvre dans le sommaire.
        assert!(help.expanded.contains("07-favoris.md"));
    }

    #[test]
    fn opens_at_a_heading() {
        let mut help = HelpState::default();
        help.show(Some("05-gerer-fichiers.md#propriétés"));
        assert_eq!(help.location.page, "05-gerer-fichiers.md");
        assert_eq!(help.location.anchor.as_deref(), Some("propriétés"));
        let page = crate::help::manual().page("05-gerer-fichiers.md").unwrap();
        let heading = |b: &crate::help::markdown::Block| matches!(b, crate::help::markdown::Block::Heading { anchor, .. } if anchor == "propriétés");
        assert!(page.blocks.iter().any(heading));
    }

    #[test]
    fn unknown_pages_and_outside_links_are_ignored() {
        let mut help = HelpState::default();
        help.go(Location::page("inconnue.md"));
        let mut actions = Vec::new();
        help.follow(Target::Outside("../README.md".into()), &mut actions);
        assert_eq!(help.location, Location::page(HOME));
        assert!(help.back.is_empty() && actions.is_empty());
        help.follow(Target::Web("https://rustup.rs".into()), &mut actions);
        assert!(matches!(&actions[..], [Action::OpenUrl(url)] if url == "https://rustup.rs"));
    }
}
