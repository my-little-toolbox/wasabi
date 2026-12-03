//! Affichage de chaque dossier (vue, taille d'icônes, tri, largeur des
//! colonnes de la vue « Détails »).
//!
//! Il est enregistré dans le dossier lui-même, fichier caché `.wasabicfg`,
//! et suit donc le dossier quand on le renomme ou le déplace.
//!
//! Vue, taille et tri sont hérités du parent (`model/folder_views.rs`) : ils
//! ne sont écrits que si le dossier a les siens, et alors `view=` l'est
//! toujours, même avec la valeur par défaut, pour l'indiquer. Des largeurs,
//! seules celles qui diffèrent des valeurs par défaut sont écrites. Un dossier
//! sans rien de propre perd son fichier :
//!
//! ```text
//! # Affichage de ce dossier dans Wasabi
//! view=details
//! sort_column=modified
//! sort_ascending=false
//! width_name=320
//! ```
//!
//! Exception : un dossier où l'on ne peut pas écrire (`/usr`, partage en
//! lecture seule…) a son affichage dans `$XDG_CONFIG_HOME/wasabi/folders.conf`,
//! une section par dossier, chemin échappé comme dans une URI :
//!
//! ```text
//! [/usr/share/icons]
//! icon_size=large
//! ```
//!
//! Les lectures sont tolérantes, comme celle des préférences.

use std::ffi::OsString;
use std::io;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use super::conf::{read_optional, remove_if_exists, write_atomic, write_config};
use super::preferences::{column_name, parse_column, parse_size, parse_view, size_name, view_name};
use super::uri;
use crate::model::folder_views::{FolderViews, SavedView};
use crate::model::settings::{ColumnWidths, DetailsColumn, FolderView};

/// Fichier caché écrit dans chaque dossier réglé.
pub const FILE_NAME: &str = ".wasabicfg";

const HEADER: &str = "# Affichage de ce dossier dans Wasabi";

/// Clé de la largeur de chaque colonne de la vue « Détails ».
fn width_key(column: DetailsColumn) -> &'static str {
    match column {
        DetailsColumn::Name => "width_name",
        DetailsColumn::Size => "width_size",
        DetailsColumn::GitLines => "width_git_lines",
        DetailsColumn::Type => "width_type",
        DetailsColumn::Modified => "width_modified",
    }
}

fn width_column(key: &str) -> Option<DetailsColumn> {
    DetailsColumn::ALL
        .into_iter()
        .find(|&column| width_key(column) == key)
}

/// Affichage enregistré dans `folder`, s'il y en a un. Disque : à appeler hors
/// du fil de l'interface.
pub fn read_folder(folder: &Path) -> Option<SavedView> {
    let text = std::fs::read_to_string(folder.join(FILE_NAME)).ok()?;
    let mut view = SavedView::default();
    for line in text.lines() {
        apply_line(&mut view, line);
    }
    Some(view)
}

/// Enregistre l'affichage dans `folder`, qui n'est jamais créé (il a pu
/// disparaître entre-temps). Les lignes que Wasabi ne connaît pas
/// (écrites par une version plus récente, ou à la main) sont conservées ;
/// s'il ne reste rien, le fichier est supprimé. Disque : hors du fil de
/// l'interface.
pub fn write_folder(folder: &Path, view: SavedView) -> io::Result<()> {
    let path = folder.join(FILE_NAME);
    // Illisible en UTF-8 : refusé plutôt que d'abîmer les lignes inconnues.
    let previous = String::from_utf8(read_optional(&path)?.unwrap_or_default())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    let kept: Vec<&str> = previous
        .lines()
        .filter(|line| line.trim() != HEADER && !is_known(line))
        .collect();
    let values = values(view);
    if values.is_empty() && kept.iter().all(|line| line.trim().is_empty()) {
        return remove_if_exists(&path);
    }
    let mut text = format!("{HEADER}\n");
    for line in kept.iter().filter(|line| !line.trim().is_empty()) {
        text += line;
        text.push('\n');
    }
    text += &values;
    write_atomic(&path, &text)
}

/// Une ligne `clé=valeur` reconnue ?
fn is_known(line: &str) -> bool {
    line.split_once('=').is_some_and(|(key, _)| {
        let key = key.trim();
        matches!(key, "view" | "icon_size" | "sort_column" | "sort_ascending")
            || width_column(key).is_some()
    })
}

/// Une ligne valide de vue, de taille ou de tri donne au dossier sa propre
/// vue (le reste aux valeurs par défaut) ; sans elle, il hérite.
fn apply_line(saved: &mut SavedView, line: &str) {
    let Some((key, value)) = line.split_once('=') else {
        return;
    };
    let value = value.trim();
    let view = &mut saved.view;
    let layout = match key.trim() {
        "view" => set(&mut view.mode, parse_view(value)),
        "icon_size" => set(&mut view.icon_size, parse_size(value)),
        "sort_column" => set(&mut view.sort.column, parse_column(value)),
        "sort_ascending" => set(&mut view.sort.ascending, value.parse().ok()),
        key => {
            if let Some(column) = width_column(key)
                && let Ok(width) = value.parse::<u32>()
            {
                let width = width.min(u32::from(ColumnWidths::MAX)) as u16;
                view.widths.set(column, width);
            }
            false
        }
    };
    saved.own_layout |= layout;
}

/// Vrai si la valeur était valide.
fn set<T>(field: &mut T, value: Option<T>) -> bool {
    value.map(|value| *field = value).is_some()
}

/// Lignes de ce que le dossier a en propre : sa vue s'il en a une (`view=`
/// toujours, le reste s'il diffère des valeurs par défaut), et les largeurs
/// qui diffèrent des valeurs par défaut.
fn values(saved: SavedView) -> String {
    let (view, default) = (saved.view, FolderView::default());
    let mut text = String::new();
    if saved.own_layout {
        text += &format!("view={}\n", view_name(view.mode));
        if view.icon_size != default.icon_size {
            text += &format!("icon_size={}\n", size_name(view.icon_size));
        }
        if view.sort.column != default.sort.column {
            text += &format!("sort_column={}\n", column_name(view.sort.column));
        }
        if view.sort.ascending != default.sort.ascending {
            text += &format!("sort_ascending={}\n", view.sort.ascending);
        }
    }
    for column in DetailsColumn::ALL {
        let width = view.widths.get(column);
        if width != ColumnWidths::default_width(column) {
            text += &format!("{}={width}\n", width_key(column));
        }
    }
    text
}

/// Fichier des dossiers en lecture seule.
pub fn central_path() -> Option<PathBuf> {
    Some(super::path::config_dir()?.join("folders.conf"))
}

/// Sans fichier lisible : aucun dossier retenu.
pub fn load_central(path: &Path) -> FolderViews {
    std::fs::read_to_string(path)
        .map(|text| parse_central(&text))
        .unwrap_or_default()
}

pub fn save_central(path: &Path, views: &FolderViews) -> io::Result<()> {
    write_config(path, &serialize_central(views))
}

fn parse_central(text: &str) -> FolderViews {
    let mut views = FolderViews::default();
    let mut current: Option<(PathBuf, SavedView)> = None;
    for line in text.lines().map(str::trim) {
        if let Some(header) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            if let Some((folder, view)) = current.take() {
                views.set(&folder, view);
            }
            current = uri::decode(header)
                .map(|bytes| PathBuf::from(OsString::from_vec(bytes)))
                .filter(|folder| folder.is_absolute())
                .map(|folder| (folder, SavedView::default()));
        } else if let Some((_, view)) = current.as_mut() {
            apply_line(view, line);
        }
    }
    if let Some((folder, view)) = current {
        views.set(&folder, view);
    }
    views
}

fn serialize_central(views: &FolderViews) -> String {
    let mut text = "# Affichage dans Wasabi des dossiers en lecture seule \
                    (seulement ce qui diffère des valeurs par défaut)\n"
        .to_owned();
    for (folder, view) in views.sorted() {
        text += &format!("\n[{}]\n", uri::encode(folder.as_os_str().as_bytes()));
        text += &values(view);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::settings::{IconSize, SortColumn, ViewMode};

    fn sandbox(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("wasabi-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Vue propre au dossier.
    fn own(view: FolderView) -> SavedView {
        SavedView {
            own_layout: true,
            view,
        }
    }

    #[test]
    fn folder_file_holds_only_what_is_its_own() {
        let dir = sandbox("wasabicfg");
        let file = dir.join(FILE_NAME);
        assert_eq!(read_folder(&dir), None);

        // Rien de propre sans fichier : rien n'est créé.
        write_folder(&dir, SavedView::default()).unwrap();
        assert!(!file.exists());

        let mut view = FolderView {
            mode: ViewMode::Details,
            ..FolderView::default()
        };
        view.sort.ascending = false;
        write_folder(&dir, own(view)).unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            format!("{HEADER}\nview=details\nsort_ascending=false\n")
        );
        assert_eq!(read_folder(&dir), Some(own(view)));

        // Vue propre égale aux valeurs par défaut : `view=` la marque.
        write_folder(&dir, own(FolderView::default())).unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            format!("{HEADER}\nview=icons\n")
        );
        assert_eq!(read_folder(&dir), Some(own(FolderView::default())));

        // Plus rien de propre : le fichier disparaît.
        write_folder(&dir, SavedView::default()).unwrap();
        assert!(!file.exists());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn any_layout_line_makes_the_view_its_own() {
        let dir = sandbox("wasabicfg-own");
        let file = dir.join(FILE_NAME);
        // Fichier d'une version précédente : seule la taille y est écrite.
        std::fs::write(&file, "icon_size=large\n").unwrap();
        let large = FolderView {
            icon_size: IconSize::Large,
            ..FolderView::default()
        };
        assert_eq!(read_folder(&dir), Some(own(large)));
        // Valeur invalide ou largeur seule : le dossier hérite.
        std::fs::write(&file, "view=?\nwidth_name=300\n").unwrap();
        let read = read_folder(&dir).unwrap();
        assert!(!read.own_layout);
        assert_eq!(read.view.widths.get(DetailsColumn::Name), 300);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn column_widths_read_back() {
        let dir = sandbox("wasabicfg-widths");
        let file = dir.join(FILE_NAME);
        let mut widths = ColumnWidths::default();
        widths.set(DetailsColumn::Name, 320);
        widths.set(DetailsColumn::GitLines, 60);
        let saved = SavedView::widths(widths);
        write_folder(&dir, saved).unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            format!("{HEADER}\nwidth_name=320\nwidth_git_lines=60\n")
        );
        assert_eq!(read_folder(&dir), Some(saved));

        // Largeur invalide ignorée, largeur hors bornes ramenée dedans.
        std::fs::write(
            &file,
            "width_size=abc\nwidth_type=5\nwidth_modified=99999\n",
        )
        .unwrap();
        let read = read_folder(&dir).unwrap().view;
        assert_eq!(read.widths.get(DetailsColumn::Size), 70);
        assert_eq!(read.widths.get(DetailsColumn::Type), ColumnWidths::MIN);
        assert_eq!(read.widths.get(DetailsColumn::Modified), ColumnWidths::MAX);

        // Retour aux largeurs par défaut : le fichier disparaît.
        write_folder(&dir, SavedView::default()).unwrap();
        assert!(!file.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn keeps_lines_it_does_not_know() {
        let dir = sandbox("wasabicfg-futur");
        let file = dir.join(FILE_NAME);
        std::fs::write(&file, "# à moi\nview=details\nfutur=1\n").unwrap();
        let large = own(FolderView {
            icon_size: IconSize::Large,
            ..FolderView::default()
        });
        write_folder(&dir, large).unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            format!("{HEADER}\n# à moi\nfutur=1\nview=icons\nicon_size=large\n")
        );
        assert_eq!(read_folder(&dir), Some(large));
        // Les lignes inconnues restent : le fichier aussi.
        write_folder(&dir, SavedView::default()).unwrap();
        assert_eq!(read_folder(&dir), Some(SavedView::default()));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn central_file_reads_back() {
        let mut views = FolderViews::default();
        let odd = PathBuf::from(OsString::from_vec(b"/x/[a]\nb\xFF".to_vec()));
        let mut sorted = FolderView::default();
        sorted.sort.column = SortColumn::Modified;
        views.set(&odd, own(sorted));
        views.set(
            Path::new("/usr/share"),
            own(FolderView {
                mode: ViewMode::Details,
                ..FolderView::default()
            }),
        );
        let mut widths = ColumnWidths::default();
        widths.set(DetailsColumn::Size, 100);
        views.set(Path::new("/usr/lib"), SavedView::widths(widths));
        let text = serialize_central(&views);
        assert!(text.contains("[/usr/share]\nview=details\n"));
        assert!(text.contains("[/usr/lib]\nwidth_size=100\n"));
        assert!(text.contains("[/x/%5Ba%5D%0Ab%FF]\nview=icons\nsort_column=modified\n"));
        assert_eq!(parse_central(&text), views);

        let dir = sandbox("folders-conf");
        let file = dir.join("folders.conf");
        assert_eq!(load_central(&file), FolderViews::default());
        save_central(&file, &views).unwrap();
        assert_eq!(load_central(&file), views);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn central_file_ignores_invalid_lines() {
        let views = parse_central(
            "view=details\n[relatif]\nview=details\n[/a]\nview=?\nfutur=1\n\
             [/b]\n view = details \n[/c]\nview=icons\n[%zz]\nview=details\n",
        );
        // `[/c]` garde une vue propre, même égale aux valeurs par défaut.
        assert_eq!(views.sorted().len(), 2);
        assert_eq!(
            views.find(Path::new("/b")).unwrap().view.mode,
            ViewMode::Details
        );
        assert!(views.find(Path::new("/c")).unwrap().own_layout);
    }
}
