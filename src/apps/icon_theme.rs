//! Fichier d'une icône nommée (`Icon=vlc`), d'après la norme freedesktop
//! « Icon Theme » : thème d'icônes du bureau, ses parents (`Inherits`),
//! `hicolor`, puis `/usr/share/pixmaps`. Comme le veut la norme, un thème
//! qui a l'icône l'emporte sur ses parents, même dans une autre taille.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::fs::path;

/// Extensions lisibles, dans l'ordre de préférence (le XPM ne l'est pas).
const EXTENSIONS: [&str; 2] = ["png", "svg"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Fixed,
    Scalable,
    Threshold,
}

/// Sous-dossier d'un thème (`apps/16`, `16x16/apps`, `scalable/apps`).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Subdir {
    name: String,
    size: u32,
    min: u32,
    max: u32,
    threshold: u32,
    kind: Kind,
}

impl Subdir {
    fn matches(&self, size: u32) -> bool {
        match self.kind {
            Kind::Fixed => self.size == size,
            Kind::Scalable => (self.min..=self.max).contains(&size),
            Kind::Threshold => size.abs_diff(self.size) <= self.threshold,
        }
    }

    fn distance(&self, size: u32) -> u32 {
        match self.kind {
            Kind::Fixed => self.size.abs_diff(size),
            Kind::Scalable if size < self.min => self.min - size,
            Kind::Scalable if size > self.max => size - self.max,
            Kind::Scalable => 0,
            Kind::Threshold if size + self.threshold < self.size => {
                self.size - self.threshold - size
            }
            Kind::Threshold if size > self.size + self.threshold => {
                size - self.size - self.threshold
            }
            Kind::Threshold => 0,
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Theme {
    parents: Vec<String>,
    subdirs: Vec<Subdir>,
    /// Dossiers du thème dans chaque dossier de base où il existe.
    roots: Vec<PathBuf>,
}

/// Lit un `index.theme`. Seuls les dossiers à l'échelle 1 sont gardés.
fn parse_index(text: &str) -> Theme {
    let mut groups: HashMap<&str, HashMap<&str, &str>> = HashMap::new();
    let mut current = None;
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            current = Some(name);
        } else if let (Some(group), Some((key, value))) = (current, line.split_once('=')) {
            groups
                .entry(group)
                .or_default()
                .insert(key.trim(), value.trim());
        }
    }
    let header = groups.get("Icon Theme").cloned().unwrap_or_default();
    let names = |key: &str| {
        header
            .get(key)
            .map(|v| v.split(',').map(str::trim).filter(|s| !s.is_empty()))
            .into_iter()
            .flatten()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let subdirs = names("Directories")
        .into_iter()
        .filter_map(|name| {
            let keys = groups.get(name.as_str())?;
            let number = |key: &str| keys.get(key).and_then(|v| v.parse::<u32>().ok());
            if number("Scale").unwrap_or(1) != 1 {
                return None;
            }
            let size = number("Size")?;
            let kind = match keys.get("Type").copied().unwrap_or("Threshold") {
                "Fixed" => Kind::Fixed,
                "Scalable" => Kind::Scalable,
                _ => Kind::Threshold,
            };
            Some(Subdir {
                size,
                min: number("MinSize").unwrap_or(size),
                max: number("MaxSize").unwrap_or(size),
                threshold: number("Threshold").unwrap_or(2),
                kind,
                name,
            })
        })
        .collect();
    Theme {
        parents: names("Inherits"),
        subdirs,
        roots: Vec::new(),
    }
}

/// Thèmes d'icônes installés, lus à la demande.
pub struct IconThemes {
    /// `~/.icons`, `$XDG_DATA_HOME/icons`, `$XDG_DATA_DIRS/icons`.
    bases: Vec<PathBuf>,
    /// `/usr/share/pixmaps` : dernier recours.
    pixmaps: Vec<PathBuf>,
    /// Thème du bureau, ses parents, puis `hicolor`.
    chain: Vec<String>,
    themes: HashMap<String, Theme>,
}

impl IconThemes {
    /// Thème d'icônes du bureau (voir [`desktop_theme`]).
    pub fn load() -> Self {
        let mut pixmaps: Vec<PathBuf> = data_dirs().map(|d| d.join("pixmaps")).collect();
        pixmaps.push(PathBuf::from("/usr/share/pixmaps"));
        pixmaps.dedup();
        Self::new(
            base_dirs(),
            pixmaps,
            desktop_theme().as_deref().unwrap_or("hicolor"),
        )
    }

    pub(crate) fn new(bases: Vec<PathBuf>, pixmaps: Vec<PathBuf>, theme: &str) -> Self {
        let mut themes = Self {
            bases,
            pixmaps,
            chain: Vec::new(),
            themes: HashMap::new(),
        };
        themes.add_to_chain(theme);
        themes.add_to_chain("hicolor");
        themes
    }

    /// Ajoute `name` puis ses parents, en profondeur, sans doublon.
    fn add_to_chain(&mut self, name: &str) {
        if self.chain.iter().any(|n| n == name) || self.chain.len() > 32 {
            return;
        }
        let Some(theme) = self.read_theme(name) else {
            return;
        };
        self.chain.push(name.to_owned());
        for parent in theme.parents.clone() {
            self.add_to_chain(&parent);
        }
        self.themes.insert(name.to_owned(), theme);
    }

    fn read_theme(&self, name: &str) -> Option<Theme> {
        // Un nom avec `/` sortirait des dossiers de base.
        if name.is_empty() || name.contains('/') || name.starts_with('.') {
            return None;
        }
        let roots: Vec<PathBuf> = self
            .bases
            .iter()
            .map(|base| base.join(name))
            .filter(|dir| dir.is_dir())
            .collect();
        let text = roots
            .iter()
            .find_map(|root| fs::read_to_string(root.join("index.theme")).ok())?;
        Some(Theme {
            roots,
            ..parse_index(&text)
        })
    }

    /// Fichier de la première icône trouvée parmi `names`, de la plus précise à
    /// la plus générale. Comme le veut la norme, un thème qui a l'une d'elles
    /// l'emporte sur ses parents. `pixmaps` n'est pas consulté.
    pub fn find_first<S: AsRef<str>>(&self, names: &[S], size: u32) -> Option<PathBuf> {
        self.chain
            .iter()
            .filter_map(|theme| self.themes.get(theme))
            .find_map(|theme| {
                names
                    .iter()
                    .map(AsRef::as_ref)
                    .filter(|name| !name.is_empty() && !name.contains('/'))
                    .find_map(|name| lookup(theme, name, size))
            })
    }

    /// Fichier de l'icône `icon` pour un carré de `size` pixels. `icon` peut
    /// aussi être un chemin absolu.
    pub fn find(&self, icon: &str, size: u32) -> Option<PathBuf> {
        if icon.starts_with('/') {
            let path = PathBuf::from(icon);
            return path.is_file().then_some(path);
        }
        // Certains `.desktop` donnent l'extension, contre la norme.
        let name = EXTENSIONS
            .iter()
            .chain(&["xpm"])
            .find_map(|ext| icon.strip_suffix(&format!(".{ext}")))
            .unwrap_or(icon);
        if name.is_empty() || name.contains('/') {
            return None;
        }
        self.chain
            .iter()
            .filter_map(|theme| self.themes.get(theme))
            .find_map(|theme| lookup(theme, name, size))
            .or_else(|| {
                self.pixmaps
                    .iter()
                    .find_map(|dir| existing(&dir.join(name)))
            })
    }
}

/// Dossiers de données de l'utilisateur, puis du système.
fn data_dirs() -> impl Iterator<Item = PathBuf> {
    path::xdg_data_home()
        .into_iter()
        .chain(path::xdg_data_dirs())
}

/// Dossiers où chercher les thèmes, du plus prioritaire au moins prioritaire.
fn base_dirs() -> Vec<PathBuf> {
    path::home_dir()
        .map(|h| h.join(".icons"))
        .into_iter()
        .chain(data_dirs().map(|d| d.join("icons")))
        .collect()
}

/// De quoi reconnaître un changement de thème d'icônes sans le lire : son nom
/// et la date de ses `index.theme` (xfce-plus réécrit le sien, sous le même
/// nom). `None` si le thème est introuvable.
pub fn fingerprint() -> Option<String> {
    theme_fingerprint(&base_dirs(), &desktop_theme()?)
}

fn theme_fingerprint(bases: &[PathBuf], theme: &str) -> Option<String> {
    let files: Vec<_> = bases
        .iter()
        .filter_map(|base| {
            let meta = fs::metadata(base.join(theme).join("index.theme")).ok()?;
            Some((base, meta.modified().ok(), meta.len()))
        })
        .collect();
    (!files.is_empty()).then(|| format!("{theme} {files:?}"))
}

/// Icône dans un seul thème : taille exacte, sinon la plus proche.
fn lookup(theme: &Theme, name: &str, size: u32) -> Option<PathBuf> {
    let mut closest: Option<(u32, PathBuf)> = None;
    for subdir in &theme.subdirs {
        for root in &theme.roots {
            let Some(file) = existing(&root.join(&subdir.name).join(name)) else {
                continue;
            };
            if subdir.matches(size) {
                return Some(file);
            }
            let distance = subdir.distance(size);
            if closest.as_ref().is_none_or(|(best, _)| distance < *best) {
                closest = Some((distance, file));
            }
        }
    }
    closest.map(|(_, file)| file)
}

/// `stem.png` ou `stem.svg`, s'il existe.
fn existing(stem: &Path) -> Option<PathBuf> {
    EXTENSIONS.iter().find_map(|ext| {
        let mut file = stem.as_os_str().to_owned();
        file.push(".");
        file.push(ext);
        let file = PathBuf::from(file);
        file.is_file().then_some(file)
    })
}

/// Nom du thème d'icônes du bureau : réglages de Xfce, de GTK, puis de KDE.
pub fn desktop_theme() -> Option<String> {
    let config = path::xdg_config_home()?;
    let read = |file: PathBuf| fs::read_to_string(file).ok();
    let xfce = config.join("xfce4/xfconf/xfce-perchannel-xml/xsettings.xml");
    read(xfce)
        .and_then(|xml| xfconf_icon_theme(&xml))
        .or_else(|| {
            [
                config.join("gtk-3.0/settings.ini"),
                config.join("gtk-4.0/settings.ini"),
            ]
            .into_iter()
            .chain([PathBuf::from("/etc/gtk-3.0/settings.ini")])
            .find_map(|file| ini_value(&read(file)?, "Settings", "gtk-icon-theme-name"))
        })
        .or_else(|| ini_value(&read(config.join("kdeglobals"))?, "Icons", "Theme"))
}

/// `IconThemeName` dans les réglages `xsettings` de Xfce.
fn xfconf_icon_theme(xml: &str) -> Option<String> {
    let line = xml.lines().find(|l| l.contains("name=\"IconThemeName\""))?;
    let value = line.split("value=\"").nth(1)?.split('"').next()?;
    (!value.is_empty()).then(|| value.to_owned())
}

/// Valeur d'une clé dans un groupe d'un fichier `.ini`.
fn ini_value(text: &str, group: &str, key: &str) -> Option<String> {
    let header = format!("[{group}]");
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == header;
        } else if inside
            && let Some((k, v)) = line.split_once('=')
            && k.trim() == key
        {
            let value = v.trim().trim_matches('"');
            return (!value.is_empty()).then(|| value.to_owned());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const INDEX: &str = "\
[Icon Theme]
Name=Essai
Inherits=parent
Directories=apps/16,apps/48,scalable/apps,apps/16@2

[apps/16]
Size=16
Type=Fixed

[apps/48]
Size=48
Type=Fixed

[scalable/apps]
Size=128
MinSize=8
MaxSize=512
Type=Scalable

[apps/16@2]
Size=16
Scale=2
Type=Fixed
";

    #[test]
    fn reads_index() {
        let theme = parse_index(INDEX);
        assert_eq!(theme.parents, ["parent"]);
        let names: Vec<&str> = theme.subdirs.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["apps/16", "apps/48", "scalable/apps"]);
        assert!(theme.subdirs[2].matches(16));
        assert_eq!(theme.subdirs[1].distance(16), 32);
    }

    fn touch(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "").unwrap();
    }

    #[test]
    fn finds_icons_through_the_chain() {
        let root = std::env::temp_dir().join(format!("wasabi-icons-{}", std::process::id()));
        let base = root.join("icons");
        let pixmaps = root.join("pixmaps");
        let parent_index = "[Icon Theme]\nDirectories=apps/16\n[apps/16]\nSize=16\nType=Fixed\n";
        let hicolor_index = parent_index;
        for (theme, index) in [
            ("essai", INDEX),
            ("parent", parent_index),
            ("hicolor", hicolor_index),
        ] {
            touch(&base.join(theme).join("index.theme"));
            fs::write(base.join(theme).join("index.theme"), index).unwrap();
        }
        touch(&base.join("essai/apps/48/grand.png"));
        touch(&base.join("essai/scalable/apps/vecteur.svg"));
        touch(&base.join("essai/apps/16/exact.png"));
        touch(&base.join("essai/apps/48/exact.png"));
        touch(&base.join("parent/apps/16/grand.png"));
        touch(&base.join("parent/apps/16/herite.png"));
        touch(&base.join("hicolor/apps/16/couleur.png"));
        touch(&pixmaps.join("vieux.png"));

        let themes = IconThemes::new(vec![base.clone()], vec![pixmaps.clone()], "essai");
        assert_eq!(themes.chain, ["essai", "parent", "hicolor"]);
        let found = |icon: &str| {
            themes
                .find(icon, 16)
                .map(|p| p.strip_prefix(&root).unwrap().to_path_buf())
        };
        let at = |p: &str| Some(PathBuf::from(p));
        assert_eq!(found("exact"), at("icons/essai/apps/16/exact.png"));
        assert_eq!(
            found("vecteur"),
            at("icons/essai/scalable/apps/vecteur.svg")
        );
        // Le thème l'emporte sur son parent, même en 48.
        assert_eq!(found("grand"), at("icons/essai/apps/48/grand.png"));
        assert_eq!(found("herite"), at("icons/parent/apps/16/herite.png"));
        assert_eq!(
            found("couleur.png"),
            at("icons/hicolor/apps/16/couleur.png")
        );
        assert_eq!(found("vieux"), at("pixmaps/vieux.png"));
        assert_eq!(found("absent"), None);
        assert_eq!(found("../essai"), None);

        // Un nom général du thème passe avant un nom précis de son parent.
        let first = |names: &[&str]| {
            let file = themes.find_first(names, 16)?;
            Some(file.strip_prefix(&base).unwrap().to_path_buf())
        };
        assert_eq!(first(&["herite", "exact"]), at("essai/apps/16/exact.png"));
        assert_eq!(
            first(&["absent", "herite"]),
            at("parent/apps/16/herite.png")
        );
        assert_eq!(first(&["../essai", "vieux"]), None);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn fingerprint_follows_the_index() {
        let base = std::env::temp_dir().join(format!("wasabi-empreinte-{}", std::process::id()));
        let bases = [base.clone()];
        assert_eq!(theme_fingerprint(&bases, "essai"), None);
        let index = base.join("essai/index.theme");
        touch(&index);
        let before = theme_fingerprint(&bases, "essai");
        assert!(before.is_some());
        assert_eq!(theme_fingerprint(&bases, "essai"), before);
        fs::write(&index, "[Icon Theme]\nInherits=autre\n").unwrap();
        assert_ne!(theme_fingerprint(&bases, "essai"), before);
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn reads_desktop_settings() {
        let xml = r#"<property name="IconThemeName" type="string" value="SE98"/>"#;
        assert_eq!(xfconf_icon_theme(xml).as_deref(), Some("SE98"));
        let ini = "[Settings]\ngtk-icon-theme-name = \"Papirus\"\n";
        assert_eq!(
            ini_value(ini, "Settings", "gtk-icon-theme-name").as_deref(),
            Some("Papirus")
        );
        assert_eq!(ini_value(ini, "Icons", "Theme"), None);
    }
}
