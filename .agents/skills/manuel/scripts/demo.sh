#!/usr/bin/env bash
# Usage : demo.sh BASE
# Crée un dossier personnel de démonstration dans BASE/alice (recréé à chaque
# appel) : documents, images, projets Rust (dépôt Git) et PHP, corbeille,
# favoris et préférences. Rien n'est écrit en dehors de BASE.
set -eu
BASE=$1
case "$BASE" in /tmp/*|/dev/shm/*) ;; *) echo "BASE doit être sous /tmp" >&2; exit 1 ;; esac
rm -rf "$BASE"; mkdir -p "$BASE"
H=$BASE/alice
mkdir -p "$H"/{Documents,Images/Vacances,Images/Paysages,Musique,Vidéos,Téléchargements,Projets}

# --- Images (synthétiques, ImageMagick) ---
img() { convert -size 640x420 "$@"; }
img gradient:'#ff9a3c'-'#5b2a86' -fill '#ffe08a' -draw 'circle 320,260 320,200' \
    -fill '#2b1640' -draw 'polygon 0,420 0,330 140,290 300,340 470,280 640,330 640,420' \
    "$H/Images/coucher-de-soleil.jpg"
img gradient:'#9fd8ff'-'#e8f6ff' -fill '#5d7a8c' -draw 'polygon 0,420 180,150 330,330 460,190 640,420' \
    -fill '#ffffff' -draw 'polygon 180,150 150,195 210,195' -draw 'polygon 460,190 435,225 485,225' \
    "$H/Images/montagne.png"
img plasma:'#2a6f97'-'#a9def9' -blur 0x2 "$H/Images/ocean.jpg"
img gradient:'#1d3c1d'-'#7cb342' -fill '#3e2723' -draw 'rectangle 300,240 340,420' \
    -fill '#2e7d32' -draw 'circle 320,200 320,110' "$H/Images/foret.jpg"
convert -size 420x420 radial-gradient:'#fff59d'-'#ef6c00' "$H/Images/soleil.png"
convert -size 640x420 pattern:checkerboard -fill '#3949ab80' -colorize 40 "$H/Images/damier.png"
cp "$H/Images/coucher-de-soleil.jpg" "$H/Images/Vacances/folder.jpg"
cp "$H/Images/ocean.jpg" "$H/Images/Vacances/plage-1.jpg"
cp "$H/Images/soleil.png" "$H/Images/Vacances/plage-2.png"
for f in montagne.png foret.jpg ocean.jpg damier.png; do cp "$H/Images/$f" "$H/Images/Paysages/"; done

# --- Documents ---
cat > "$H/Documents/notes.md" <<'MD'
# Notes de la semaine

- Préparer la **réunion** de lundi
- Relire le rapport annuel
- Commander des fournitures

> Penser à sauvegarder les photos de vacances.
MD
printf 'Rapport annuel\n==============\n\nChiffre d'"'"'affaires en hausse de 12 %%.\n' > "$H/Documents/rapport.txt"
printf 'mois;recettes;dépenses\njanvier;1200;800\nfévrier;1350;900\nmars;1500;950\n' > "$H/Documents/budget.csv"
head -c 180000 /dev/urandom > "$H/Documents/présentation.pdf"
# Document de Cracotte : dernier de la liste, ne décale pas les autres.
cat > "$H/Documents/tâches.crac" <<'CRAC'
@title Tâches de la semaine

* Maison :maison:
- [x] Payer le loyer
- [ ] Courses
  - [x] Pain
  - [ ] Fromage
- [ ] Réparer le vélo

* Travail [%] :bureau:
** DONE [#A] Rapport annuel
** TODO [#B] Préparer la réunion de lundi
Ordre du jour dans [les notes](crac://notes.crac), chiffres dans le budget.
** TODO Commander des fournitures
CRAC
head -c 3000000 /dev/urandom > "$H/Musique/concert.mp3"
head -c 9000000 /dev/urandom > "$H/Vidéos/anniversaire.mp4"
head -c 450000 /dev/urandom > "$H/Téléchargements/archive.zip"
printf '#!/bin/sh\necho "Bonjour"\n' > "$H/Téléchargements/installer.sh"; chmod +x "$H/Téléchargements/installer.sh"
printf 'secret=42\n' > "$H/Documents/.cache-notes"

# --- Projet Rust (dépôt Git, avec changements) ---
R=$H/Projets/outil-rust; mkdir -p "$R/src"
cat > "$R/Cargo.toml" <<'T'
[package]
name = "outil-rust"
version = "0.1.0"
edition = "2024"
T
cat > "$R/src/main.rs" <<'RS'
use std::env;

/// Compte les arguments passés au programme.
fn main() {
    let count = env::args().skip(1).count();
    println!("{count} argument(s)");
}
RS
cat > "$R/Makefile" <<'MK'
.PHONY: build test lint clean

build:
	cargo build --release

test:
	cargo test

lint:
	cargo clippy -- -D warnings

clean:
	cargo clean
MK
printf "/target\n" > "$R/.gitignore"
printf '# Outil Rust\n\nUn petit programme de démonstration.\n' > "$R/README.md"
G="git -C $R -c user.name=Démo -c user.email=demo@example.invalid -c init.defaultBranch=main"
$G init -q; $G add -A; $G commit -qm "Premier commit"
# D'autres branches pour le menu des branches de la barre d'état.
$G branch correctif-tri; $G branch fonction/export
# Une ligne modifiée et des lignes ajoutées : l'aperçu montre le diff.
sed -i 's/argument(s)"/argument(s) reçu(s)"/' "$R/src/main.rs"
cat >> "$R/src/main.rs" <<'RS'

#[cfg(test)]
mod tests {
    #[test]
    fn it_works() {
        assert_eq!(2 + 2, 4);
    }
}
RS
sed -i 's/Un petit/Un tout petit/' "$R/README.md"
printf 'Ajouts à venir.\n' > "$R/TODO.txt"

# --- Projet PHP (Symfony) ---
P=$H/Projets/site-symfony; mkdir -p "$P/src/Controller" "$P/public"
printf '{\n    "name": "demo/site",\n    "require": { "php": ">=8.2" }\n}\n' > "$P/composer.json"
printf '<?php\n\necho "Bonjour";\n' > "$P/public/index.php"
# Front compilé par Yarn (Webpack Encore) : bouton « Compiler ».
cat > "$P/package.json" <<'JSON'
{
    "private": true,
    "scripts": {
        "build": "encore production",
        "watch": "encore dev --watch"
    }
}
JSON
printf '# yarn lockfile v1\n' > "$P/yarn.lock"
cat > "$P/src/Controller/HomeController.php" <<'PHP'
<?php

namespace App\Controller;

final class HomeController
{
    public function index(): string
    {
        return 'Accueil';
    }
}
PHP

# --- Corbeille ---
T=$H/.local/share/Trash; mkdir -p "$T/files" "$T/info"
trash() { # nom contenu dossier-d-origine
  printf '%s\n' "$2" > "$T/files/$1"
  printf '[Trash Info]\nPath=%s/%s\nDeletionDate=2026-11-28T10:15:00\n' "$3" "$1" > "$T/info/$1.trashinfo"
}
trash brouillon.txt "Premier jet" "$H/Documents"
trash ancienne-liste.md "- lait" "$H/Documents"
cp "$H/Images/damier.png" "$T/files/vieux-fond.png"
printf '[Trash Info]\nPath=%s/Images/vieux-fond.png\nDeletionDate=2026-11-30T18:02:00\n' "$H" > "$T/info/vieux-fond.png.trashinfo"

# --- Shell du terminal ---
printf 'PS1="\\w \\$ "\n' > "$H/.bashrc"

# --- Configuration de Wasabi ---
C=$BASE/config/wasabi; mkdir -p "$C"
printf 'palette=chicago-95\nicons=wasabi\nshow_hidden=false\nfull_tree=false\ngitignore_declined=true\nlauncher_declined=true\nhide_bookmarks_bar=false\n' > "$C/preferences.conf"
TAB=$'\t'
cat > "$C/bookmarks.conf" <<B
# Favoris de Wasabi
toolbar
${TAB}bookmark${TAB}1${TAB}Documents${TAB}$H/Documents
${TAB}bookmark${TAB}2${TAB}Images${TAB}$H/Images
${TAB}folder${TAB}3${TAB}Projets
${TAB}${TAB}bookmark${TAB}4${TAB}Outil Rust${TAB}$R
${TAB}${TAB}bookmark${TAB}5${TAB}Site Symfony${TAB}$P
menu
${TAB}bookmark${TAB}6${TAB}Téléchargements${TAB}$H/Téléchargements
other
${TAB}bookmark${TAB}7${TAB}Musique${TAB}$H/Musique
B
echo "Démo prête : $H"
