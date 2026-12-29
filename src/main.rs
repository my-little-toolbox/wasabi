//! Wasabi : explorateur de fichiers, disposé comme celui de Windows 98.

mod app;
mod apps;
mod completion;
mod desktop;
mod fs;
mod git;
mod help;
mod launcher;
mod model;
mod preview;
mod symfony;
mod terminal;
mod theme;
mod thumbnail;
mod ui;
mod update;
mod util;
mod yarn;

use std::path::PathBuf;

use app::ExplorerApp;

/// Identifiant de la fenêtre : doit être le nom du lanceur
/// `packaging/linux/wasabi.desktop` et de l'icône installée, pour que le bureau
/// les associe.
const APP_ID: &str = "wasabi";

/// Le glisser-déposer avec les autres applications n'existe qu'en X11 (winit
/// ne le gère pas sous Wayland) : sur une session Wayland, on passe par
/// XWayland. Sans serveur X, on laisse winit choisir, pour pouvoir démarrer.
fn prefer_x11(builder: &mut winit::event_loop::EventLoopBuilder<eframe::UserEvent>) {
    use winit::platform::x11::EventLoopBuilderExtX11;
    if std::env::var_os("DISPLAY").is_some() {
        builder.with_x11();
    }
}

fn main() -> eframe::Result {
    // Dossier de départ optionnel : `cargo run -- /chemin/voulu`
    let start_dir = std::env::args_os().nth(1).map(PathBuf::from);

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Wasabi")
            .with_app_id(APP_ID)
            .with_icon(theme::icons::window_icon())
            .with_inner_size([1000.0, 650.0])
            .with_min_inner_size([480.0, 320.0]),
        event_loop_builder: Some(Box::new(prefer_x11)),
        // Ctrl+C, Ctrl+X et Ctrl+V copient aussi des fichiers : voir
        // `ui::clipboard_keys`.
        clipboard_shortcuts: false,
        ..Default::default()
    };

    eframe::run_native(
        "wasabi",
        options,
        Box::new(|cc| Ok(Box::new(ExplorerApp::new(cc, start_dir)))),
    )
}

#[cfg(test)]
mod tests {
    use super::APP_ID;

    #[test]
    fn desktop_entry_matches_the_window_app_id() {
        let entry = include_str!("../packaging/linux/wasabi.desktop");
        let value = |key: &str| {
            entry
                .lines()
                .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
        };
        assert_eq!(value("StartupWMClass"), Some(APP_ID));
        assert_eq!(value("Icon"), Some(APP_ID));
        // install.sh remplace cette ligne : elle doit garder cette forme.
        assert_eq!(value("Exec"), Some("wasabi %f"));
    }
}
