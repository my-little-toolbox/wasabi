//! Fichiers `.desktop` des applications (norme « Desktop Entry ») : nom
//! traduit, ligne de commande, types MIME acceptés.

use std::path::{Path, PathBuf};

/// Application installée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopApp {
    /// Identifiant freedesktop : chemin sous `applications/`, `/` remplacés
    /// par `-` (`org.videolan.vlc.desktop`).
    pub id: String,
    /// Nom affiché, traduit si possible.
    pub name: String,
    /// Ligne `Exec`, déjà déséchappée comme une chaîne.
    pub exec: String,
    pub terminal: bool,
    pub icon: Option<String>,
    /// Dossier de travail (`Path`).
    pub working_dir: Option<PathBuf>,
    /// Fichier `.desktop` (code `%k`).
    pub file: PathBuf,
    pub mime_types: Vec<String>,
}

/// Ce que dit un fichier `.desktop`.
#[derive(Debug, PartialEq, Eq)]
pub enum Entry {
    App(DesktopApp),
    /// `Hidden=true` : l'application est désinstallée, et masque celles
    /// de même identifiant dans les dossiers moins prioritaires.
    Hidden,
    /// Pas une application utilisable ici (autre type, autre bureau,
    /// programme absent).
    Unusable,
}

/// Contexte de lecture : langue et bureau.
pub struct Context {
    /// Suffixes de langue, du plus précis au plus général (`fr_FR`, `fr`).
    pub locales: Vec<String>,
    /// Bureaux de `$XDG_CURRENT_DESKTOP`.
    pub desktops: Vec<String>,
}

impl Context {
    pub fn from_env() -> Self {
        let var = |name| std::env::var(name).ok().filter(|v: &String| !v.is_empty());
        let locale = var("LC_ALL")
            .or_else(|| var("LC_MESSAGES"))
            .or_else(|| var("LANG"))
            .unwrap_or_default();
        Self {
            locales: locale_variants(&locale),
            desktops: var("XDG_CURRENT_DESKTOP")
                .unwrap_or_default()
                .split(':')
                .filter(|d| !d.is_empty())
                .map(str::to_owned)
                .collect(),
        }
    }
}

/// `fr_FR.UTF-8@euro` → `fr_FR@euro`, `fr_FR`, `fr@euro`, `fr`.
pub fn locale_variants(locale: &str) -> Vec<String> {
    let (base, modifier) = match locale.split_once('@') {
        Some((base, modifier)) => (base, Some(modifier)),
        None => (locale, None),
    };
    let base = base.split('.').next().unwrap_or_default();
    if base.is_empty() || base == "C" || base == "POSIX" {
        return Vec::new();
    }
    let lang = base.split('_').next().unwrap_or(base);
    let country = (lang != base).then_some(base);
    let mut variants = Vec::new();
    if let (Some(country), Some(modifier)) = (country, modifier) {
        variants.push(format!("{country}@{modifier}"));
    }
    variants.extend(country.map(str::to_owned));
    if let Some(modifier) = modifier {
        variants.push(format!("{lang}@{modifier}"));
    }
    variants.push(lang.to_owned());
    variants
}

/// Lit le texte d'un fichier `.desktop`. `exists(programme)` dit si un
/// programme (`TryExec`) est installé.
pub fn parse(
    id: &str,
    file: &Path,
    text: &str,
    context: &Context,
    exists: impl Fn(&str) -> bool,
) -> Entry {
    let mut in_group = false;
    let mut keys: Vec<(&str, &str)> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            // Seul le premier groupe compte ; les actions suivent.
            if in_group {
                break;
            }
            in_group = line == "[Desktop Entry]";
        } else if in_group
            && !line.starts_with('#')
            && let Some((key, value)) = line.split_once('=')
        {
            keys.push((key.trim(), value.trim()));
        }
    }
    let get = |wanted: &str| {
        keys.iter()
            .rev()
            .find(|(key, _)| *key == wanted)
            .map(|(_, value)| *value)
    };
    let flag = |wanted: &str| get(wanted) == Some("true");
    let localized = |wanted: &str| {
        context
            .locales
            .iter()
            .find_map(|locale| get(&format!("{wanted}[{locale}]")))
            .or_else(|| get(wanted))
            .map(unescape)
    };

    if flag("Hidden") {
        return Entry::Hidden;
    }
    let shown_here = |key: &str| {
        get(key).map(|value| {
            list(value)
                .iter()
                .any(|d| context.desktops.iter().any(|c| c.eq_ignore_ascii_case(d)))
        })
    };
    if get("Type") != Some("Application")
        || shown_here("OnlyShowIn") == Some(false)
        || shown_here("NotShowIn") == Some(true)
        || get("TryExec").is_some_and(|program| !exists(&unescape(program)))
    {
        return Entry::Unusable;
    }
    let (Some(name), Some(exec)) = (localized("Name"), get("Exec").map(unescape)) else {
        return Entry::Unusable;
    };
    if exec.trim().is_empty() {
        return Entry::Unusable;
    }
    Entry::App(DesktopApp {
        id: id.to_owned(),
        name,
        exec,
        terminal: flag("Terminal"),
        icon: localized("Icon").filter(|i| !i.is_empty()),
        working_dir: get("Path")
            .map(|p| PathBuf::from(unescape(p)))
            .filter(|p| p.is_absolute()),
        file: file.to_path_buf(),
        mime_types: get("MimeType").map(list).unwrap_or_default(),
    })
}

/// Échappements d'une valeur de type chaîne : `\s`, `\n`, `\t`, `\r`, `\\`.
pub fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Liste séparée par `;` (`\;` est un point-virgule dans un élément).
pub fn list(value: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut current = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.as_str().starts_with(';') => {
                current.push(';');
                chars.next();
            }
            ';' => items.push(std::mem::take(&mut current)),
            _ => current.push(c),
        }
    }
    items.push(current);
    items
        .into_iter()
        .map(|item| item.trim().to_owned())
        .filter(|item| !item.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> Context {
        Context {
            locales: locale_variants("fr_FR.UTF-8"),
            desktops: vec!["XFCE".to_owned()],
        }
    }

    fn read(text: &str) -> Entry {
        parse(
            "vlc.desktop",
            Path::new("/a/vlc.desktop"),
            text,
            &context(),
            |p| p != "absent",
        )
    }

    const VLC: &str = "\
[Desktop Entry]
Type=Application
Name=VLC media player
Name[fr]=Lecteur multimédia VLC
Exec=/usr/bin/vlc --started-from-file %U
Icon=vlc
MimeType=video/mp4;audio/ogg;
Terminal=false

[Desktop Action new]
Name=Autre
Exec=autre
";

    #[test]
    fn reads_an_application() {
        let Entry::App(app) = read(VLC) else {
            panic!("application attendue");
        };
        assert_eq!(app.name, "Lecteur multimédia VLC");
        assert_eq!(app.exec, "/usr/bin/vlc --started-from-file %U");
        assert_eq!(app.mime_types, ["video/mp4", "audio/ogg"]);
        assert_eq!(app.icon.as_deref(), Some("vlc"));
        assert!(!app.terminal);
    }

    #[test]
    fn skips_what_cannot_run_here() {
        assert_eq!(
            read(&VLC.replace("Type=Application", "Type=Link")),
            Entry::Unusable
        );
        // Une clé d'un autre groupe ne compte pas.
        assert!(matches!(
            read(&format!("{VLC}Hidden=true\n")),
            Entry::App(_)
        ));
        let hidden = VLC.replace("Terminal=false", "Hidden=true");
        assert_eq!(read(&hidden), Entry::Hidden);
        let gnome = VLC.replace("Terminal=false", "OnlyShowIn=GNOME;KDE;");
        assert_eq!(read(&gnome), Entry::Unusable);
        let not_xfce = VLC.replace("Terminal=false", "NotShowIn=xfce;");
        assert_eq!(read(&not_xfce), Entry::Unusable);
        let missing = VLC.replace("Terminal=false", "TryExec=absent");
        assert_eq!(read(&missing), Entry::Unusable);
        let present = VLC.replace("Terminal=false", "TryExec=vlc");
        assert!(matches!(read(&present), Entry::App(_)));
    }

    #[test]
    fn locales_from_most_to_least_precise() {
        assert_eq!(
            locale_variants("fr_FR.UTF-8@euro"),
            ["fr_FR@euro", "fr_FR", "fr@euro", "fr"]
        );
        assert_eq!(locale_variants("de"), ["de"]);
        assert!(locale_variants("C.UTF-8").is_empty());
    }

    #[test]
    fn unescapes_strings_and_lists() {
        assert_eq!(unescape(r"a\sb\\c\n"), "a b\\c\n");
        assert_eq!(list(r"a;b\;c;;"), ["a", "b;c"]);
    }
}
