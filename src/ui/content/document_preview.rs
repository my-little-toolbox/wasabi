//! Document de Cracotte affiché par le rendu de Cracotte
//! (`cracotte::render::show`), en lecture seule : zone d'information et mode
//! « aperçu ». Couleurs du thème tartan courant (composants `cracotte-*`),
//! sinon celles d'egui, comme dans Cracotte.

use std::path::{Path, PathBuf};

use cracotte::render::ViewState;
use cracotte::theme::DocTheme;
use eframe::egui::{Margin, Ui};

use crate::model::action::Action;

/// Couleurs du document : celles que Cracotte prendrait avec le même thème.
pub fn theme(ui: &Ui) -> DocTheme {
    let fallback = DocTheme::from_visuals(ui.visuals());
    match tartan::current(ui.ctx()) {
        Some(theme) => DocTheme::from_theme(&theme, &fallback),
        None => fallback,
    }
}

/// Taille du texte d'un document dans la zone d'informations (Cracotte :
/// 15 points), et ses marges : la zone n'a que 200 points de large.
const COMPACT_TEXT_SIZE: f32 = 10.5;
const COMPACT_PADDING: Margin = Margin::same(6);

/// Dessine le document dans son cadre (fond et marges du thème). `compact` :
/// texte et marges réduits, par le réglage `text_size` du rendu de
/// Cracotte. Un clic sur un lien donne l'action qui l'ouvre.
pub fn show(
    ui: &mut Ui,
    doc: &cracotte::Document,
    state: &mut ViewState,
    compact: bool,
    folder: &Path,
) -> Option<Action> {
    let mut theme = theme(ui);
    if compact {
        theme.text_size = COMPACT_TEXT_SIZE;
        theme.padding = COMPACT_PADDING;
    }
    let followed = cracotte::style::frame(&theme)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            cracotte::render::show(ui, doc, &theme, state)
        })
        .inner;
    followed.and_then(|target| follow(&target, folder))
}

/// Action d'un lien du document, comme dans Cracotte : page web dans le
/// navigateur ; fichier (`file://`) ou document (`crac://`) ouvert par son
/// application, Cracotte pour un `.crac`. Chemin relatif au dossier du
/// document. Les pages du manuel de Cracotte (`doc://`) n'existent pas ici.
pub fn follow(target: &str, folder: &Path) -> Option<Action> {
    let target = target.trim();
    if target.starts_with("http://") || target.starts_with("https://") {
        return Some(Action::OpenUrl(target.to_owned()));
    }
    let path = target
        .strip_prefix("file://")
        .or_else(|| target.strip_prefix("crac://"))?;
    Some(Action::Open(place(path, folder)))
}

/// `~/` développé, chemin relatif rattaché au dossier du document.
fn place(path: &str, folder: &Path) -> PathBuf {
    let path = match (path.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => PathBuf::from(path),
    };
    folder.join(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_open_like_in_cracotte() {
        let folder = Path::new("/notes");
        assert!(matches!(
            follow("https://example.org", folder),
            Some(Action::OpenUrl(url)) if url == "https://example.org"
        ));
        assert!(matches!(
            follow("crac://projet.crac", folder),
            Some(Action::Open(path)) if path == Path::new("/notes/projet.crac")
        ));
        assert!(matches!(
            follow("file:///tmp/a.pdf", folder),
            Some(Action::Open(path)) if path == Path::new("/tmp/a.pdf")
        ));
        assert!(follow("doc://index", folder).is_none());
        assert!(follow("javascript:alert(1)", folder).is_none());
    }
}
