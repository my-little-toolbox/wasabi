//! Icônes du thème d'icônes du bureau, cherchées et décodées par un fil
//! d'arrière-plan (norme freedesktop, `apps/icon_theme.rs`). Ce module ne
//! décide que de l'image : `icons.rs` dessine l'icône de Wasabi tant que la
//! réponse n'est pas là, ou si le thème n'a pas l'icône.

use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Weak};
use std::time::Duration;

use eframe::egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};

use super::icons::Icon;
use crate::apps::icon_image;
use crate::apps::icon_theme::{self, IconThemes};
use crate::apps::mime::MimeDb;
use crate::util::worker;

/// Entre deux vérifications du thème choisi (quelques `stat`).
const INTERVAL: Duration = Duration::from_secs(2);

/// Ce qu'il faut dessiner.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Subject {
    Icon(Icon),
    /// Fichier, d'après le type MIME de son nom ; `family` à défaut.
    File {
        name: String,
        family: Icon,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Request {
    /// Augmente à chaque changement de thème : le fil relit alors tout.
    generation: u64,
    subject: Subject,
    side: u32,
}

struct Answer {
    request: Request,
    /// Fichier de l'icône ; `None` si le thème ne l'a pas.
    file: Option<PathBuf>,
    /// Image, seulement la première fois que ce fichier sert à cette taille.
    image: Option<ColorImage>,
}

pub struct DesktopIcons {
    ctx: Context,
    requests: Sender<Request>,
    answers: Receiver<Answer>,
    changes: Receiver<()>,
    /// Le fil qui surveille le thème s'arrête quand il disparaît.
    _alive: Arc<()>,
    generation: u64,
    pending: HashSet<(Subject, u32)>,
    files: HashMap<(Subject, u32), Option<PathBuf>>,
    /// Une texture par fichier et par taille, partagée par tous les éléments
    /// de même type.
    textures: HashMap<(PathBuf, u32), TextureHandle>,
}

impl DesktopIcons {
    pub fn start(ctx: &Context) -> Self {
        Self::with(ctx, IconThemes::load, icon_theme::fingerprint, INTERVAL)
    }

    fn with(
        ctx: &Context,
        load: impl Fn() -> IconThemes + Send + 'static,
        fingerprint: impl Fn() -> Option<String> + Send + 'static,
        interval: Duration,
    ) -> Self {
        let alive = Arc::new(());
        let changes = watch(ctx, fingerprint, interval, Arc::downgrade(&alive));
        let mut finder: Option<Finder> = None;
        let (requests, answers) = worker::deduplicated(ctx, PartialEq::eq, move |r: Request| {
            let finder = match &mut finder {
                Some(finder) if finder.generation == r.generation => finder,
                stale => stale.insert(Finder::new(load(), r.generation)),
            };
            // Une image défectueuse ne doit pas arrêter le fil.
            let found = catch_unwind(AssertUnwindSafe(|| finder.answer(&r)));
            let (file, image) = found.unwrap_or_default();
            Answer {
                request: r,
                file,
                image,
            }
        });
        Self {
            ctx: ctx.clone(),
            requests,
            answers,
            changes,
            _alive: alive,
            generation: 0,
            pending: HashSet::new(),
            files: HashMap::new(),
            textures: HashMap::new(),
        }
    }

    /// Reçoit les icônes prêtes et les changements de thème.
    pub fn poll(&mut self) {
        if self.changes.try_iter().count() > 0 {
            self.generation += 1;
            self.pending.clear();
            self.files.clear();
            self.textures.clear();
        }
        for answer in self.answers.try_iter() {
            let Request {
                generation,
                subject,
                side,
            } = answer.request;
            if generation != self.generation {
                continue;
            }
            if let (Some(file), Some(image)) = (&answer.file, answer.image) {
                let texture = self.ctx.load_texture(
                    format!("desktop-icon-{}-{side}", file.display()),
                    image,
                    TextureOptions::LINEAR,
                );
                self.textures.insert((file.clone(), side), texture);
            }
            let key = (subject, side);
            self.pending.remove(&key);
            self.files.insert(key, answer.file);
        }
    }

    /// Texture de `subject` en `side` pixels ; `None` si elle n'est pas
    /// encore prête ou si le thème ne l'a pas.
    pub fn texture(&mut self, subject: Subject, side: u32) -> Option<TextureId> {
        let key = (subject, side);
        if let Some(file) = self.files.get(&key) {
            return Some(self.textures.get(&(file.clone()?, side))?.id());
        }
        if !self.pending.contains(&key) {
            let _ = self.requests.send(Request {
                generation: self.generation,
                subject: key.0.clone(),
                side,
            });
            self.pending.insert(key);
        }
        None
    }
}

/// Prévient à chaque changement du thème d'icônes. Un thème introuvable est
/// ignoré : xfce-plus remplace le dossier du sien à chaque changement.
fn watch(
    ctx: &Context,
    fingerprint: impl Fn() -> Option<String> + Send + 'static,
    interval: Duration,
    alive: Weak<()>,
) -> Receiver<()> {
    let (sender, changes) = mpsc::channel();
    let ctx = ctx.clone();
    // Relevée avant que le fil des icônes ne lise le thème.
    let mut last = fingerprint();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(interval);
            if alive.strong_count() == 0 {
                break;
            }
            let current = fingerprint();
            if current.is_none() || current == last {
                continue;
            }
            last = current;
            if sender.send(()).is_err() {
                break;
            }
            ctx.request_repaint();
        }
    });
    changes
}

/// Ce que le fil garde d'une demande à l'autre, pour un thème.
struct Finder {
    generation: u64,
    themes: IconThemes,
    mime: MimeDb,
    /// Le thème a de quoi dessiner des dossiers : sinon (`hicolor` seul),
    /// il ne donnerait que quelques icônes éparses.
    usable: bool,
    /// Le thème a toutes les icônes de la barre d'outils : elles changent
    /// ensemble, pour ne pas mélanger deux styles dans la barre.
    toolbar: bool,
    files: HashMap<(Vec<String>, u32), Option<PathBuf>>,
    /// Images déjà envoyées.
    sent: HashSet<(PathBuf, u32)>,
}

impl Finder {
    fn new(themes: IconThemes, generation: u64) -> Self {
        let has = |icon: &Icon| themes.find_first(icon.desktop_names(), 24).is_some();
        Self {
            generation,
            usable: has(&Icon::Folder),
            toolbar: Icon::TOOLBAR.iter().all(has),
            themes,
            mime: MimeDb::load(),
            files: HashMap::new(),
            sent: HashSet::new(),
        }
    }

    fn answer(&mut self, request: &Request) -> (Option<PathBuf>, Option<ColorImage>) {
        let side = request.side;
        let Some(file) = self.file(self.names(&request.subject), side) else {
            return (None, None);
        };
        let key = (file, side);
        if self.sent.contains(&key) {
            return (Some(key.0), None);
        }
        let Some(image) = icon_image::load(&key.0, side) else {
            return (None, None);
        };
        self.sent.insert(key.clone());
        (Some(key.0), Some(image))
    }

    /// Noms à chercher, du plus précis au plus général.
    fn names(&self, subject: &Subject) -> Vec<String> {
        let own = |icon: Icon| icon.desktop_names().iter().map(|&n| n.to_owned());
        match subject {
            _ if !self.usable => Vec::new(),
            Subject::Icon(icon) if !self.toolbar && Icon::TOOLBAR.contains(icon) => Vec::new(),
            Subject::Icon(icon) => own(*icon).collect(),
            Subject::File { name, family } => {
                let mime = self.mime.by_name(name);
                let mut names = mime.map_or_else(Vec::new, |m| self.mime.icon_names(&m));
                names.extend(own(*family));
                names
            }
        }
    }

    fn file(&mut self, names: Vec<String>, side: u32) -> Option<PathBuf> {
        let key = (names, side);
        if let Some(file) = self.files.get(&key) {
            return file.clone();
        }
        let file = self.themes.find_first(&key.0, side);
        self.files.insert(key, file.clone());
        file
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;
    use std::sync::Mutex;
    use std::time::Instant;

    const INDEX: &str = "[Icon Theme]\nDirectories=16\n[16]\nSize=16\nType=Fixed\n";

    fn theme(base: &Path, name: &str, icons: &[&str]) {
        let dir = base.join(name);
        fs::create_dir_all(dir.join("16")).unwrap();
        fs::write(dir.join("index.theme"), INDEX).unwrap();
        for icon in icons {
            let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="red"/></svg>"#;
            fs::write(dir.join("16").join(format!("{icon}.svg")), svg).unwrap();
        }
    }

    fn base(name: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("wasabi-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        base
    }

    fn finder(base: &Path, name: &str) -> Finder {
        Finder::new(IconThemes::new(vec![base.to_owned()], vec![], name), 0)
    }

    fn found(finder: &mut Finder, subject: Subject) -> Option<String> {
        let request = Request {
            generation: 0,
            subject,
            side: 16,
        };
        let stem = |p: PathBuf| p.file_stem().unwrap().to_string_lossy().into_owned();
        finder.answer(&request).0.map(stem)
    }

    #[test]
    fn toolbar_icons_change_together() {
        let base = base("toolbar-icons");
        let all: Vec<&str> = Icon::TOOLBAR.iter().map(|i| i.desktop_names()[0]).collect();
        theme(&base, "complet", &[all.as_slice(), &["folder"]].concat());
        theme(&base, "partiel", &["folder", "go-previous"]);
        theme(&base, "sans-dossier", &all);
        let back = || Subject::Icon(Icon::Back);
        let folder = || Subject::Icon(Icon::Folder);

        let mut complete = finder(&base, "complet");
        assert_eq!(found(&mut complete, back()).as_deref(), Some("go-previous"));
        // Sans équivalent dans la norme : toujours celle de Wasabi.
        assert_eq!(found(&mut complete, Subject::Icon(Icon::RustCrab)), None);
        let mut partial = finder(&base, "partiel");
        assert_eq!(found(&mut partial, folder()).as_deref(), Some("folder"));
        assert_eq!(found(&mut partial, back()), None);
        assert_eq!(found(&mut finder(&base, "sans-dossier"), back()), None);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn files_fall_back_to_their_family() {
        let base = base("file-icons");
        theme(&base, "essai", &["folder", "text-x-generic"]);
        let mut finder = finder(&base, "essai");
        let file = |name: &str, family| Subject::File {
            name: name.to_owned(),
            family,
        };
        let text = found(&mut finder, file("a.type-inconnu", Icon::Text));
        assert_eq!(text.as_deref(), Some("text-x-generic"));
        assert_eq!(
            found(&mut finder, file("b.type-inconnu", Icon::Audio)),
            None
        );
        // L'image n'est décodée et envoyée qu'une fois.
        assert_eq!(finder.sent.len(), 1);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn follows_the_desktop_theme() {
        let base = base("follow-icons");
        theme(&base, "un", &["folder"]);
        theme(&base, "deux", &["folder", "user-trash"]);
        let current = Arc::new(Mutex::new(Some("un".to_owned())));
        let mut icons = DesktopIcons::with(
            &Context::default(),
            {
                let (base, current) = (base.clone(), current.clone());
                move || {
                    let name = current.lock().unwrap().clone().unwrap();
                    IconThemes::new(vec![base.clone()], vec![], &name)
                }
            },
            {
                let current = current.clone();
                move || current.lock().unwrap().clone()
            },
            Duration::from_millis(5),
        );
        let mut wait = |subject: Icon, expected: bool| {
            let start = Instant::now();
            let key = (Subject::Icon(subject), 16);
            loop {
                icons.poll();
                let shown = icons.texture(key.0.clone(), 16).is_some();
                if shown == expected && icons.files.contains_key(&key) {
                    break;
                }
                assert!(start.elapsed() < Duration::from_secs(10), "{subject:?}");
                std::thread::sleep(Duration::from_millis(2));
            }
        };
        wait(Icon::Folder, true);
        wait(Icon::Trash, false);
        // Le thème disparaît un instant : rien ne change.
        *current.lock().unwrap() = None;
        std::thread::sleep(Duration::from_millis(30));
        wait(Icon::Folder, true);
        *current.lock().unwrap() = Some("deux".to_owned());
        wait(Icon::Trash, true);
        fs::remove_dir_all(base).unwrap();
    }
}
