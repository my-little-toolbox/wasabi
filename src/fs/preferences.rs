//! Préférences enregistrées dans `$XDG_CONFIG_HOME/wasabi/preferences.conf`
//! (par défaut sous `~/.config`), une ligne `clé=valeur` par réglage.
//!
//! La lecture est tolérante : une ligne inconnue ou invalide est ignorée et le
//! réglage garde sa valeur par défaut.
//!
//! Pour ajouter une préférence : un champ dans `Settings`, puis une ligne dans
//! `parse` et dans `serialize` (et `names!` pour une énumération).
//!
//! L'affichage (vue, taille d'icônes, tri) est retenu par dossier :
//! `fs/folder_views.rs`.

use std::io;
use std::path::{Path, PathBuf};

use crate::model::editor::Editor;
use crate::model::integration::Integration;
use crate::model::settings::{IconSize, Settings, SortColumn, ThemeChoice, ViewMode};
use tartan::catalog::is_valid_id;

/// Nom écrit dans le fichier pour chaque valeur, et l'inverse. Le `match`
/// de `$name` est exhaustif : une variante ajoutée sans nom ne compile pas.
macro_rules! names {
    ($name:ident, $parse:ident, $type:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        pub(super) fn $name(value: $type) -> &'static str {
            match value {
                $($type::$variant => $text),+
            }
        }

        pub(super) fn $parse(text: &str) -> Option<$type> {
            match text {
                $($text => Some($type::$variant),)+
                _ => None,
            }
        }
    };
}

fn theme_name(value: &ThemeChoice) -> &str {
    match value {
        ThemeChoice::Auto => "auto",
        ThemeChoice::Named(id) => id,
    }
}

/// `auto`, `light`, `dark`, ou `famille/variante` d'un thème tartan.
/// `chicago95`, thème livré avant tartan, devient `chicago/95`.
fn parse_theme(text: &str) -> Option<ThemeChoice> {
    let named = |id: &str| Some(ThemeChoice::Named(id.to_owned()));
    match text {
        "auto" => Some(ThemeChoice::Auto),
        "light" | "dark" => named(text),
        "chicago95" => named("chicago/95"),
        _ => {
            let (family, variant) = text.split_once('/')?;
            (is_valid_id(family) && is_valid_id(variant))
                .then(|| ThemeChoice::Named(text.to_owned()))
        }
    }
}
names!(view_name, parse_view, ViewMode {
    Icons => "icons",
    Details => "details",
});
names!(size_name, parse_size, IconSize {
    Small => "small",
    Medium => "medium",
    Large => "large",
    ExtraLarge => "extra-large",
});
names!(column_name, parse_column, SortColumn {
    Name => "name",
    Size => "size",
    Type => "type",
    Modified => "modified",
});

pub fn default_path() -> Option<PathBuf> {
    Some(super::path::config_dir()?.join("preferences.conf"))
}

/// Nom du dossier de préférences avant que l'application s'appelle Wasabi.
const FORMER_DIRECTORY: &str = "explorateur98";

/// Sans fichier lisible : réglages par défaut.
pub fn load(path: &Path) -> Settings {
    std::fs::read_to_string(path)
        .or_else(|e| match (e.kind(), former_path(path)) {
            // Pas encore de préférences : on reprend les anciennes.
            (io::ErrorKind::NotFound, Some(former)) => std::fs::read_to_string(former),
            _ => Err(e),
        })
        .map(|text| parse(&text))
        .unwrap_or_default()
}

fn former_path(path: &Path) -> Option<PathBuf> {
    let base = path.parent()?.parent()?;
    Some(base.join(FORMER_DIRECTORY).join(path.file_name()?))
}

/// Écriture atomique : le fichier n'est jamais à moitié écrit, même après
/// une coupure (le contenu est sur le disque avant le renommage).
pub fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    super::conf::write_config(path, &serialize(settings))
}

fn parse(text: &str) -> Settings {
    fn set<T>(field: &mut T, value: Option<T>) {
        if let Some(value) = value {
            *field = value;
        }
    }

    let mut s = Settings::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "theme" => set(&mut s.theme, parse_theme(value)),
            "show_hidden" => set(&mut s.show_hidden, value.parse().ok()),
            "full_tree" => set(&mut s.full_tree, value.parse().ok()),
            "gitignore_declined" => set(&mut s.gitignore_declined, value.parse().ok()),
            "hide_bookmarks_bar" => set(&mut s.hide_bookmarks_bar, value.parse().ok()),
            "editor" => set(
                &mut s.editor.command,
                Editor::is_valid_command(value).then(|| value.to_owned()),
            ),
            "editor_in_terminal" => set(&mut s.editor.in_terminal, value.parse().ok()),
            key => {
                let integration = key
                    .strip_prefix("integration.")
                    .and_then(Integration::from_id);
                if let (Some(integration), Ok(enabled)) = (integration, value.parse()) {
                    s.integrations.set(integration, enabled);
                }
            }
        }
    }
    s
}

fn serialize(s: &Settings) -> String {
    let mut text = format!(
        "# Préférences de Wasabi\n\
         theme={}\nshow_hidden={}\nfull_tree={}\ngitignore_declined={}\n\
         hide_bookmarks_bar={}\neditor={}\neditor_in_terminal={}\n",
        theme_name(&s.theme),
        s.show_hidden,
        s.full_tree,
        s.gitignore_declined,
        s.hide_bookmarks_bar,
        s.editor.command,
        s.editor.in_terminal,
    );
    for integration in Integration::ALL {
        let enabled = s.integrations.enabled(integration);
        text += &format!("integration.{}={enabled}\n", integration.id());
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_reloads() {
        let dir = std::env::temp_dir().join(format!("wasabi-prefs-{}", std::process::id()));
        let path = dir.join("sub/preferences.conf");
        assert_eq!(load(&path), Settings::default());

        let settings = Settings {
            theme: ThemeChoice::Named("chicago/95".to_owned()),
            show_hidden: true,
            full_tree: true,
            gitignore_declined: true,
            hide_bookmarks_bar: true,
            editor: Editor {
                command: "vim -p".to_owned(),
                in_terminal: false,
            },
            ..Settings::default()
        };
        save(&path, &settings).unwrap();
        assert_eq!(load(&path), settings);

        let mut settings = settings;
        settings.integrations.set(Integration::Symfony, false);
        settings.integrations.set(Integration::Yarn, true);
        save(&path, &settings).unwrap();
        assert_eq!(load(&path), settings);
        assert_eq!(std::fs::read_dir(dir.join("sub")).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn takes_over_former_preferences() {
        let base = std::env::temp_dir().join(format!("wasabi-former-{}", std::process::id()));
        let former = base.join(FORMER_DIRECTORY).join("preferences.conf");
        let new = base.join("wasabi").join("preferences.conf");
        let hidden = Settings {
            show_hidden: !Settings::default().show_hidden,
            ..Settings::default()
        };
        save(&former, &hidden).unwrap();
        assert_eq!(load(&new), hidden);
        // Dès qu'elles existent, les nouvelles l'emportent.
        save(&new, &Settings::default()).unwrap();
        assert_eq!(load(&new), Settings::default());
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn every_name_reads_back() {
        for theme in [
            ThemeChoice::Auto,
            ThemeChoice::Named("chicago/ocean".to_owned()),
        ] {
            assert_eq!(parse_theme(theme_name(&theme)), Some(theme));
        }
        for size in IconSize::ALL {
            assert_eq!(parse_size(size_name(size)), Some(size));
        }
        for view in [ViewMode::Icons, ViewMode::Details] {
            assert_eq!(parse_view(view_name(view)), Some(view));
        }
        use SortColumn::*;
        for column in [Name, Size, Type, Modified] {
            assert_eq!(parse_column(column_name(column)), Some(column));
        }
    }

    /// Le thème livré avant tartan devient sa variante tartan ; un ancien
    /// thème de l'utilisateur (nom simple) n'est plus un choix.
    #[test]
    fn former_themes_are_migrated() {
        let theme = |t: &str| parse_theme(t);
        let named = |id: &str| Some(ThemeChoice::Named(id.to_owned()));
        assert_eq!(theme("chicago95"), named("chicago/95"));
        assert_eq!(theme("dark"), named("dark"));
        assert_eq!(theme("cde/classic"), named("cde/classic"));
        for bad in ["ocean", "a/../b", "../x", "a/b/c", "/abs"] {
            assert_eq!(theme(bad), None, "{bad}");
        }
    }

    #[test]
    fn ignores_invalid_lines() {
        let s = parse("theme=../fluo\nn'importe quoi\nfutur=1\n show_hidden = true \neditor=\n");
        assert_eq!(s.theme, ThemeChoice::Auto);
        assert!(s.show_hidden);
        assert_eq!(s.editor, Editor::default());
    }
}
