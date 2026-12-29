//! Zone « affichage web » : informations sur la sélection.

use std::path::Path;

use super::{document_preview, text_preview};
use eframe::egui::{
    Frame, Margin, Rect, RichText, Sense, TextureHandle, Ui, UiBuilder, pos2, vec2,
};

use crate::fs::entry::{FileEntry, display_name};
use crate::fs::trash_bin;
use crate::preview::{self, DocumentPreview, TextPreview};
use crate::theme::folder;
use crate::theme::icons::Icon;
use crate::theme::{Skin, chrome};
use crate::thumbnail::{Thumbnail, ThumbnailSize};
use crate::ui::{View, git_status, widgets};
use crate::util::format;

const PREVIEW_HEIGHT: f32 = 180.0;

pub fn show(ui: &mut Ui, view: &View<'_>) {
    // Fixe : le filigrane ne défile pas avec le texte.
    chrome::info_backdrop(ui, view.icons, ui.max_rect());
    chrome::scroll_area(ui, "info_scroll", [false, true], |area, ui| {
        area.auto_shrink(false).show(ui, |ui| {
            Frame::new()
                .inner_margin(Margin::same(10))
                .show(ui, |ui| contents(ui, view));
        })
    });
}

fn contents(ui: &mut Ui, view: &View<'_>) {
    let directory = view.directory;
    let is_root = directory.path.parent().is_none();

    header_picture(ui, view, is_root);

    let title = if is_root {
        "Poste de travail".to_owned()
    } else if trash_bin::is_root(&directory.path) {
        "Corbeille".to_owned()
    } else {
        display_name(&directory.path)
    };
    wrapped(ui, RichText::new(title).size(20.0).strong());
    rule(ui);
    ui.add_space(8.0);

    match directory.single_selected() {
        Some(entry) => {
            entry_details(ui, entry);
            if let Some(info) = directory.trash_info.get(&entry.path) {
                // Renommé dans la corbeille (« a.2.txt ») : il retrouvera son nom.
                if let Some(name) = info.original.file_name()
                    && Some(name) != entry.path.file_name()
                {
                    field(ui, "Nom d'origine", &name.to_string_lossy());
                }
                field(
                    ui,
                    "Emplacement d'origine",
                    &info
                        .original
                        .parent()
                        .unwrap_or(&info.original)
                        .display()
                        .to_string(),
                );
                if let Some(date) = &info.deleted {
                    field(ui, "Supprimé le", date);
                }
            }
            if let Some(status) = view.git.file(&entry.path, entry.modified) {
                git_status::file_details(ui, &status, entry.is_dir());
            }
        }
        None if directory.selection_len() > 1 => selection_summary(ui, view),
        None => {
            wrapped(
                ui,
                RichText::new("Sélectionnez un élément pour afficher sa description."),
            );
            ui.add_space(8.0);
            let folders = directory.visible().iter().filter(|e| e.is_dir()).count();
            let files = directory.visible().len() - folders;
            field(ui, "Dossiers", &folders.to_string());
            field(ui, "Fichiers", &files.to_string());
        }
    }
}

/// En tête de zone : l'aperçu de l'image ou du texte sélectionné, sinon le
/// dossier (sélectionné ou courant), illustré s'il contient des images.
fn header_picture(ui: &mut Ui, view: &View<'_>, is_root: bool) {
    let wanted = ThumbnailSize::for_pixels(PREVIEW_HEIGHT * ui.pixels_per_point());
    let selected = view.directory.single_selected();

    let image = selected.filter(|e| !e.is_dir());
    match image.map_or(Thumbnail::Unsupported, |e| view.thumbnails.get(e, wanted)) {
        Thumbnail::Ready {
            texture,
            original_size,
        } => {
            picture(ui, &texture);
            if let Some([width, height]) = original_size {
                wrapped(ui, RichText::new(format!("{width} × {height} pixels")));
            }
            ui.add_space(8.0);
        }
        Thumbnail::Loading => placeholder(ui, "Chargement…"),
        Thumbnail::Failed | Thumbnail::Unsupported | Thumbnail::Folder(_) => match image {
            Some(entry) => {
                if !text_header(ui, view, entry) {
                    let rect = allocate_header(ui, header_side(ui));
                    let tint = Skin::PLAIN_TINT;
                    view.icons.paint_entry(ui.painter(), rect, entry, tint);
                    ui.add_space(8.0);
                }
            }
            None => {
                let path = selected.map_or(view.directory.path.as_path(), |e| e.path.as_path());
                folder_header(ui, view, path, is_root);
            }
        },
    }
}

/// Aperçu d'un fichier texte. `false` si ce n'en est pas un.
fn text_header(ui: &mut Ui, view: &View<'_>, entry: &FileEntry) -> bool {
    if preview::is_document(entry) {
        document_header(ui, view, entry);
        return true;
    }
    match view.previews.get(entry, ui.visuals().dark_mode) {
        TextPreview::Ready(snippet) => {
            text_preview::show(ui, &snippet, PREVIEW_HEIGHT);
            ui.add_space(8.0);
        }
        TextPreview::Loading => placeholder(ui, "Chargement…"),
        TextPreview::Empty => placeholder(ui, "Fichier vide"),
        TextPreview::Failed => placeholder(ui, "Aperçu indisponible"),
        TextPreview::Unsupported => return false,
    }
    true
}

/// Début d'un document de Cracotte, mis en page par son rendu, de la même
/// hauteur au plus qu'une image. Sans lien ni repli : un aperçu à lire ;
/// le mode « aperçu » (Espace) montre le document entier.
fn document_header(ui: &mut Ui, view: &View<'_>, entry: &FileEntry) {
    let doc = match view.documents.get(entry) {
        DocumentPreview::Ready(doc) => doc,
        DocumentPreview::Loading => return placeholder(ui, "Chargement…"),
        DocumentPreview::Failed => return placeholder(ui, "Aperçu indisponible"),
    };
    if doc.title.is_empty() && doc.blocks.iter().all(|b| b.text.trim().is_empty()) {
        return placeholder(ui, "Document vide");
    }
    let width = (ui.available_width() - 4.0).max(1.0);
    let area = Rect::from_min_size(ui.cursor().min, vec2(width, PREVIEW_HEIGHT));
    let mut child = ui.new_child(UiBuilder::new().id_salt("info_document").max_rect(area));
    child.shrink_clip_rect(area);
    // Inerte, mais sans le voile des éléments désactivés.
    // (le voile est appliqué par `disable` : régler le style avant).
    child.style_mut().visuals.disabled_alpha = 1.0;
    child.disable();
    let folder = entry.path.parent().unwrap_or(&entry.path);
    let mut folds = cracotte::render::ViewState::default();
    document_preview::show(&mut child, &doc, &mut folds, true, folder);
    let height = child.min_rect().height().min(PREVIEW_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    if response.hovered() {
        // Le rendu montre la main sur un lien, qui ne s'ouvre pas d'ici.
        ui.ctx().set_cursor_icon(eframe::egui::CursorIcon::Default);
    }
    chrome::thin_frame(ui, rect);
    ui.add_space(8.0);
}

fn folder_header(ui: &mut Ui, view: &View<'_>, path: &Path, is_root: bool) {
    if trash_bin::is_root(path) {
        icon_header(ui, view, Icon::Trash);
        return;
    }
    let side = header_side(ui);
    let size = ThumbnailSize::for_pixels(side * ui.pixels_per_point());
    if let Thumbnail::Folder(images) = view.thumbnails.folder(path, size) {
        let rect = allocate_header(ui, side);
        folder::paint(ui.painter(), view.icons, rect, &images, Skin::PLAIN_TINT);
        ui.add_space(8.0);
        return;
    }
    let icon = if is_root && path == view.directory.path {
        Icon::Computer
    } else {
        Icon::FolderOpen
    };
    icon_header(ui, view, icon);
}

/// Icône à la place d'une miniature absente, aussi grande qu'une miniature.
fn icon_header(ui: &mut Ui, view: &View<'_>, icon: Icon) {
    let rect = allocate_header(ui, header_side(ui));
    view.icons.paint(ui.painter(), rect, icon, Skin::PLAIN_TINT);
    ui.add_space(8.0);
}

/// Côté du carré d'en-tête : la place qu'occuperait une miniature.
fn header_side(ui: &Ui) -> f32 {
    (ui.available_width() - 4.0).clamp(1.0, PREVIEW_HEIGHT)
}

/// Réserve une ligne d'en-tête et renvoie le carré centré dedans.
fn allocate_header(ui: &mut Ui, side: f32) -> Rect {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), side), Sense::empty());
    Rect::from_center_size(row.center(), vec2(side, side))
}

/// Image ajustée à la largeur disponible, proportions conservées.
fn picture(ui: &mut Ui, texture: &TextureHandle) {
    let max = vec2((ui.available_width() - 4.0).max(1.0), PREVIEW_HEIGHT);
    let bounds = Rect::from_min_size(pos2(0.0, 0.0), max);
    let size = widgets::fit(texture.size_vec2(), bounds).size();

    let (rect, _) = ui.allocate_exact_size(size + vec2(4.0, 4.0), Sense::empty());
    chrome::thin_frame(ui, rect);
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let target = Rect::from_center_size(rect.center(), size);
    ui.painter()
        .image(texture.id(), target, uv, Skin::PLAIN_TINT);
}

/// Cadre affiché tant qu'il n'y a pas d'image à montrer.
fn placeholder(ui: &mut Ui, text: &str) {
    let size = vec2((ui.available_width() - 4.0).max(1.0), 64.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::empty());
    chrome::thin_frame(ui, rect);
    widgets::centered_text(ui, rect, text, Skin::of(ui.ctx()).weak_field_text);
    ui.add_space(8.0);
}

fn selection_summary(ui: &mut Ui, view: &View<'_>) {
    const SHOWN: usize = 10;
    let count = view.directory.selection_len();
    wrapped(
        ui,
        RichText::new(format!("{count} éléments sélectionnés")).strong(),
    );
    ui.add_space(8.0);

    let bytes: u64 = view.directory.selected_entries().map(|e| e.size).sum();
    field(ui, "Taille des fichiers", &format::size(bytes));
    ui.add_space(5.0);
    for entry in view.directory.selected_entries().take(SHOWN) {
        wrapped(ui, RichText::new(&entry.name));
    }
    if count > SHOWN {
        wrapped(ui, RichText::new("…"));
    }
}

fn entry_details(ui: &mut Ui, entry: &FileEntry) {
    wrapped(ui, RichText::new(&entry.name).strong());
    wrapped(ui, RichText::new(entry.type_label()));
    ui.add_space(8.0);

    field(ui, "Modifié le", &format::date(entry.modified));
    if !entry.is_dir() {
        field(ui, "Taille", &format::size(entry.size));
    }
    field(ui, "Attributs", &format::permissions(entry.mode));
    if let Some(target) = &entry.link_target {
        field(ui, "Lien vers", &target.display().to_string());
    }
}

fn field(ui: &mut Ui, label: &str, value: &str) {
    if !value.is_empty() {
        wrapped(ui, RichText::new(format!("{label} : {value}")));
        ui.add_space(3.0);
    }
}

fn wrapped(ui: &mut Ui, text: RichText) {
    ui.add(eframe::egui::Label::new(text).wrap());
}

/// Filet en dégradé sous le titre.
fn rule(ui: &mut Ui) {
    const STEPS: usize = 32;
    let skin = Skin::of(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 3.0), Sense::empty());
    let step = rect.width() / STEPS as f32;
    for i in 0..STEPS {
        let t = i as f32 / (STEPS - 1) as f32;
        let part = Rect::from_min_size(
            rect.min + vec2(step * i as f32, 0.0),
            vec2(step + 0.5, rect.height()),
        );
        ui.painter()
            .rect_filled(part, 0.0, skin.selection.lerp_to_gamma(skin.field, t));
    }
}
