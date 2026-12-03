//! Images qui illustrent l'icône d'un dossier, comme sous Windows XP :
//! sa couverture, sinon les premières images qu'il contient.

use std::path::{Path, PathBuf};

use crate::fs::entry::{display_name, is_hidden};

/// Radicaux par ordre de priorité. Linux distingue la casse : on teste aussi
/// les variantes à majuscule, courantes sur les fichiers venus de Windows.
const STEMS: [&str; 4] = ["folder", "Folder", ".folder", ".Folder"];
const EXTENSIONS: [&str; 4] = ["jpg", "png", "JPG", "PNG"];

/// Images que l'explorateur sait réduire. Pas le SVG : il occuperait l'un
/// des essais limités d'un dossier sans jamais pouvoir l'illustrer.
const IMAGE_EXTENSIONS: [&str; 9] = [
    "png", "jpg", "jpeg", "gif", "bmp", "webp", "ico", "tif", "tiff",
];

/// Images visibles directement dans le dossier, triées par nom comme dans la
/// vue. Les sous-dossiers ne sont pas parcourus.
pub fn images(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut images: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| !is_hidden(p) && has_image_extension(p) && p.is_file())
        .collect();
    images.sort_by_cached_key(|p| (display_name(p).to_lowercase(), p.clone()));
    images
}

fn has_image_extension(path: &Path) -> bool {
    path.extension().is_some_and(|ext| {
        IMAGE_EXTENSIONS
            .iter()
            .any(|known| ext.eq_ignore_ascii_case(known))
    })
}

/// Quelques `stat` ciblés, sans lire tout le contenu du dossier.
pub fn cover(dir: &Path) -> Option<PathBuf> {
    STEMS
        .iter()
        .flat_map(|stem| EXTENSIONS.map(|ext| dir.join(format!("{stem}.{ext}"))))
        .find(|candidate| candidate.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_visible_images_by_name() {
        let dir = std::env::temp_dir().join(format!("wasabi-images-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sous.png")).unwrap();
        for name in ["b.JPG", "A.png", ".cache.png", "notes.txt", "c.gif"] {
            std::fs::write(dir.join(name), "x").unwrap();
        }
        let names: Vec<_> = images(&dir).iter().map(|p| display_name(p)).collect();
        assert_eq!(names, ["A.png", "b.JPG", "c.gif"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn finds_covers_by_priority() {
        let dir = std::env::temp_dir().join(format!("wasabi-cover-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("folder.jpg")).unwrap(); // un dossier ne compte pas
        assert_eq!(cover(&dir), None);

        for name in [".folder.png", "Folder.jpg", "folder.png"] {
            std::fs::write(dir.join(name), "x").unwrap();
            assert_eq!(cover(&dir), Some(dir.join(name)));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
