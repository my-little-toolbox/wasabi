//! Couleurs du thème appliqué par xfce-plus, suivies par un fil
//! d'arrière-plan : le jeu « xfce-plus » change avec le bureau.

use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use eframe::egui::Context;

use crate::fs::xfce_plus;
use crate::model::palette::Palette;

/// Entre deux lectures du fichier (moins d'un kilo-octet).
const INTERVAL: Duration = Duration::from_secs(1);

pub struct DesktopColors {
    /// Dernières couleurs lues. Gardées quand le fichier disparaît :
    /// xfce-plus remplace tout son dossier à chaque thème appliqué.
    current: Option<Palette>,
    changes: Option<Receiver<Palette>>,
}

impl DesktopColors {
    /// Lit les couleurs aussitôt, pour la première image, puis les suit.
    pub fn start(ctx: &Context) -> Self {
        match xfce_plus::default_path() {
            Some(path) => Self::follow(&path, INTERVAL, ctx),
            None => Self {
                current: None,
                changes: None,
            },
        }
    }

    fn follow(path: &Path, interval: Duration, ctx: &Context) -> Self {
        let current = xfce_plus::load(path);
        let (sender, changes) = mpsc::channel();
        let (path, ctx) = (path.to_owned(), ctx.clone());
        let mut last = current;
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(interval);
                let read = xfce_plus::load(&path);
                if read.is_none() || read == last {
                    continue;
                }
                last = read;
                if let Some(palette) = read
                    && sender.send(palette).is_err()
                {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self {
            current,
            changes: Some(changes),
        }
    }

    /// Reçoit les couleurs lues depuis l'image précédente.
    pub fn poll(&mut self) {
        if let Some(palette) = self.changes.iter().flat_map(Receiver::try_iter).last() {
            self.current = Some(palette);
        }
    }

    /// `None` tant que xfce-plus n'a appliqué aucun thème.
    pub fn palette(&self) -> Option<&Palette> {
        self.current.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn theme(face: &str) -> String {
        let mut text = format!("[Control Panel\\Colors]\nButtonFace={face}\n");
        for name in ["ButtonText", "ButtonDkShadow", "WindowText", "HilightText"] {
            text += &format!("{name}=0 0 0\n");
        }
        for name in ["Window", "Hilight", "InfoWindow"] {
            text += &format!("{name}=255 255 255\n");
        }
        text + "InfoText=0 0 0\n"
    }

    fn wait_for(colors: &mut DesktopColors, face: u32) {
        let start = Instant::now();
        while colors.palette().map(|p| p.face) != Some(face) {
            assert!(start.elapsed() < Duration::from_secs(5), "{face:06x}");
            std::thread::sleep(Duration::from_millis(5));
            colors.poll();
        }
    }

    #[test]
    fn follows_the_applied_theme() {
        let dir = std::env::temp_dir().join(format!("wasabi-desktop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("xfce-plus.theme");
        let tick = Duration::from_millis(10);
        let mut colors = DesktopColors::follow(&path, tick, &Context::default());
        assert_eq!(colors.palette(), None);

        // Le premier thème peut être appliqué pendant que Wasabi tourne.
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, theme("192 192 192")).unwrap();
        wait_for(&mut colors, 0xc0c0c0);

        // Le dossier disparaît un instant à chaque remplacement.
        std::fs::remove_dir_all(&dir).unwrap();
        std::thread::sleep(tick * 5);
        colors.poll();
        assert_eq!(colors.palette().map(|p| p.face), Some(0xc0c0c0));

        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, theme("168 200 168")).unwrap();
        wait_for(&mut colors, 0xa8c8a8);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
