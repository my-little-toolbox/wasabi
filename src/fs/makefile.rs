//! Cibles du Makefile d'un dossier, pour le bouton « Makefile » de la barre
//! d'outils. Lu par le fil de `app/loading.rs`, avec le dossier.
//!
//! Lecture du texte, sans lancer `make` (qui évaluerait le fichier) : les
//! cibles écrites telles quelles (`build:`, `test lint:`), pas celles
//! calculées (`$(OBJS):`), ni les règles génériques (`%.o:`), ni les cibles
//! spéciales (`.PHONY:`), ni celles des fichiers inclus (`include`).

use std::fs::File;
use std::io::Read;
use std::path::Path;

/// Noms cherchés, dans l'ordre de GNU make.
const NAMES: [&str; 3] = ["GNUmakefile", "makefile", "Makefile"];

/// Au-delà, le reste du fichier est ignoré.
const MAX_SIZE: u64 = 1024 * 1024;

/// Makefile d'un dossier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Makefile {
    /// Cibles, dans l'ordre du fichier, sans doublon.
    pub targets: Vec<String>,
}

/// Le Makefile du dossier, s'il en a un (fichier ordinaire et lisible).
pub fn read(folder: &Path) -> Option<Makefile> {
    let path = NAMES
        .iter()
        .map(|name| folder.join(name))
        .find(|path| path.is_file())?;
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(MAX_SIZE)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(Makefile {
        targets: targets(&String::from_utf8_lossy(&bytes)),
    })
}

/// Cibles écrites dans le texte d'un Makefile.
pub fn targets(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut in_define = false;
    for line in logical_lines(text) {
        // Recette : jamais une cible.
        if line.starts_with('\t') {
            continue;
        }
        let line = strip_comment(&line);
        let line = line.trim();
        let first_word = line.split_whitespace().next().unwrap_or("");
        if in_define {
            in_define = first_word != "endef";
            continue;
        }
        if first_word == "define" {
            in_define = true;
            continue;
        }
        let Some((head, rest)) = line.split_once(':') else {
            continue;
        };
        // Affectation (`A = b:c`, `A := b`, `A ::= b`).
        if head.contains('=') || rest.starts_with('=') || rest.starts_with(":=") {
            continue;
        }
        for target in head.split_whitespace().filter(|t| is_plain(t)) {
            if !found.iter().any(|known| known == target) {
                found.push(target.to_owned());
            }
        }
    }
    found
}

/// Une cible qu'on peut proposer et taper telle quelle.
fn is_plain(target: &str) -> bool {
    let first = target.chars().next();
    first.is_some_and(|c| c != '.' && c != '-')
        && !target
            .chars()
            .any(|c| c.is_control() || "%$()*?[]{}\\'\"`;&|<>~#=!".contains(c))
}

/// Lignes du fichier, celles prolongées par `\` réunies.
fn logical_lines(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for line in text.lines() {
        match line.strip_suffix('\\') {
            Some(start) => {
                current.push_str(start);
                current.push(' ');
            }
            None => {
                current.push_str(line);
                lines.push(std::mem::take(&mut current));
            }
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// La ligne sans son commentaire (`#` non précédé de `\`).
fn strip_comment(line: &str) -> &str {
    let mut escaped = false;
    for (i, c) in line.char_indices() {
        match c {
            '#' if !escaped => return &line[..i],
            '\\' => escaped = !escaped,
            _ => escaped = false,
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_written_targets_in_order() {
        let text = "\
# Construction
CC := gcc
FLAGS = -O2 -DX=a:b
PREFIX ?= /usr:local
OBJS ::= a.o
.PHONY: all test clean
.DEFAULT_GOAL := all

all: build # le défaut
\techo all: pas une cible

build test: $(OBJS)
\t$(CC) -o x
%.o: %.c
\tcc -c $<
$(OBJS): config.h
lint \\
  doc:: README
test: FLAGS += -g
define RECIPE
fake: target
endef
install: ; cp x $(PREFIX)
-weird:
dist/app.tar.gz: all
";
        assert_eq!(
            targets(text),
            [
                "all",
                "build",
                "test",
                "lint",
                "doc",
                "install",
                "dist/app.tar.gz"
            ]
        );
    }

    #[test]
    fn reads_the_makefile_of_a_folder() {
        let base = std::env::temp_dir().join(format!("wasabi-makefile-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        assert_eq!(read(&base), None);
        std::fs::write(base.join("Makefile"), "run:\n\tcargo run\n").unwrap();
        assert_eq!(read(&base).unwrap().targets, ["run"]);
        // GNU make préfère `makefile` à `Makefile`.
        std::fs::write(base.join("makefile"), "check:\n").unwrap();
        assert_eq!(read(&base).unwrap().targets, ["check"]);
        std::fs::remove_dir_all(base).unwrap();
    }
}
