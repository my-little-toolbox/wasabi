//! Intègre le manuel (`manuel/*.md` et `manuel/images/*.png`) au programme :
//! l'aide s'affiche sans fichier installé à côté. Écrit dans `OUT_DIR` la
//! table lue par `src/help/embedded.rs`.

use std::fmt::Write as _;
use std::path::Path;
use std::{env, fs};

fn main() {
    let root =
        Path::new(&env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("manuel");
    // Un dossier surveillé l'est avec tout son contenu.
    println!("cargo:rerun-if-changed={}", root.display());

    let mut out = String::new();
    out.push_str("pub static PAGES: &[(&str, &str)] = &[\n");
    for (name, path) in files(&root, "md") {
        writeln!(out, "    ({name:?}, include_str!({path:?})),").unwrap();
    }
    out.push_str("];\n\npub static IMAGES: &[(&str, &[u8])] = &[\n");
    for (name, path) in files(&root.join("images"), "png") {
        writeln!(out, "    (\"images/{name}\", include_bytes!({path:?})),").unwrap();
    }
    out.push_str("];\n");

    let target = Path::new(&env::var("OUT_DIR").expect("OUT_DIR")).join("manual.rs");
    fs::write(target, out).expect("écriture de manual.rs");
}

/// Fichiers de `dir` d'extension `extension`, triés : (nom, chemin absolu).
fn files(dir: &Path, extension: &str) -> Vec<(String, String)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<(String, String)> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|e| e == extension))
        .filter_map(|path| {
            let name = path.file_name()?.to_str()?.to_owned();
            let full = path.canonicalize().ok()?.to_str()?.to_owned();
            Some((name, full))
        })
        .collect();
    files.sort();
    files
}
