//! Racine d'un projet PHP : dossier qui contient un `composer.json`, pour les
//! boutons Symfony de la barre d'outils. Lu par le fil de `app/loading.rs`,
//! avec le dossier.

use std::path::Path;

/// `folder` est la racine d'un projet PHP (ses sous-dossiers ne comptent pas).
pub fn is_project_root(folder: &Path) -> bool {
    folder.join("composer.json").is_file()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("wasabi-composer-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn only_the_folder_with_composer_json_is_a_root() {
        let project = temp_dir("root");
        let deep = project.join("src/Controller");
        std::fs::create_dir_all(&deep).unwrap();
        assert!(!is_project_root(&project));

        std::fs::write(project.join("composer.json"), "{}").unwrap();
        assert!(is_project_root(&project));
        assert!(!is_project_root(&deep));
        std::fs::remove_dir_all(project).unwrap();
    }

    #[test]
    fn a_folder_named_composer_json_does_not_count() {
        let root = temp_dir("folder");
        std::fs::create_dir_all(root.join("composer.json")).unwrap();
        assert!(!is_project_root(&root));
        std::fs::remove_dir_all(root).unwrap();
    }
}
