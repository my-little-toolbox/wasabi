//! Intègre le manuel (`manuel/*.md` et `manuel/images/*.png`) au programme :
//! l'aide s'affiche sans fichier installé à côté. Écrit dans `OUT_DIR` la
//! table lue par `src/help/embedded.rs`.
//!
//! Donne aussi au programme son commit et s'il est la version publiée
//! (`src/update/version.rs`, docs/decisions/0001-versions-et-publications.md).

use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;
use std::{env, fs};

fn main() {
    embed_manual();
    identify_build();
}

fn embed_manual() {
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

/// `WASABI_COMMIT` : commit court, vide sans Git. `WASABI_RELEASE` : non vide si
/// ce commit porte l'étiquette `v` + version. Les variables `WASABI_COMMIT` et
/// `WASABI_TAG` remplacent Git, absent du conteneur de l'AppImage.
fn identify_build() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=WASABI_COMMIT");
    println!("cargo:rerun-if-env-changed=WASABI_TAG");
    // Relancé quand HEAD bouge ou qu'une étiquette est posée (seulement les
    // fichiers présents : un absent ferait recompiler à chaque fois).
    let git = Path::new(".git");
    if git.is_dir() {
        let head = git_output(&["symbolic-ref", "-q", "HEAD"]);
        let watched = ["HEAD", "packed-refs", "refs/tags"];
        for file in watched.into_iter().chain(head.as_deref()) {
            if git.join(file).exists() {
                println!("cargo:rerun-if-changed=.git/{file}");
            }
        }
    }
    let given = |name: &str| env::var(name).ok().filter(|value| !value.is_empty());
    let commit = given("WASABI_COMMIT")
        .or_else(|| git_output(&["rev-parse", "--short=7", "HEAD"]))
        .unwrap_or_default();
    let tag = given("WASABI_TAG")
        .or_else(|| git_output(&["describe", "--exact-match", "--tags", "HEAD"]));
    let version = env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
    let release = tag.is_some_and(|tag| tag == format!("v{version}"));
    println!("cargo:rustc-env=WASABI_COMMIT={commit}");
    println!(
        "cargo:rustc-env=WASABI_RELEASE={}",
        if release { "1" } else { "" }
    );
}

/// Sortie d'une commande Git ; `None` si Git manque ou échoue.
fn git_output(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?.trim().to_owned();
    (output.status.success() && !text.is_empty()).then_some(text)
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
