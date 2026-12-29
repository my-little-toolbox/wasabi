#!/usr/bin/env python3
"""Écrit les licences et mentions du code Rust lié au programme (repris de Kernal Studio).

    packaging/notices.py [--target TRIPLET] DOSSIER

Lancé par packaging/linux/appimage/build.sh et par la CI (décision 0004). Il écrit dans DOSSIER :

- RustCrates.txt : les crates liées pour cette cible (par défaut : cette machine) et leurs textes ;
- RustStandardLibrary.html : les mentions de la bibliothèque standard, livrées avec Rust.

Il échoue quand les textes trouvés ne couvrent pas la licence déclarée par une crate : les chercher
là où elle est développée, puis les ajouter à packaging/notices/ et à SUPPLEMENTS.
Il faut cargo et Python 3.9 (celui du conteneur), rien d'autre.
"""

import argparse
import html
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TEXTS = ROOT / "packaging" / "notices"

# Du même auteur que Wasabi : pas de mention à donner.
OWN = "https://github.com/my-little-toolbox/"

# Crates publiées sans leur licence : début de leur dépôt -> dossier de TEXTS, dont les fichiers
# viennent de ce dépôt.
SUPPLEMENTS = {
    "https://github.com/AccessKit/accesskit": "accesskit",
    "https://github.com/emilk/egui": "egui",
    "https://github.com/madsmtm/objc2": "objc2",
    "https://github.com/aclysma/profiling": "profiling",
}

# Fichiers à ajouter, que leur nom ne révèle pas : dans la crate, ou dans TEXTS.
EXTRAS = {
    "epaint_default_fonts": [
        (TEXTS, "epaint_default_fonts/COPYRIGHT"),
        (None, "fonts/Hack-Regular.txt"),
        (None, "fonts/UFL.txt"),
    ],
    # Le seul protocole de cette crate utilisé par winit. Il est sous LGPL, contrairement à elle.
    "wayland-protocols-plasma": [(None, "plasma-wayland-protocols/src/protocols/blur.xml")],
}

# Crates de la bibliothèque standard pour d'autres systèmes, sans fichier de licence.
FOREIGN_CRATES = ("fortanix-sgx-abi-", "r-efi-", "vex-sdk-", "wasip1-")

LICENCE_FILE = re.compile(r"(un)?licen[cs]e|copying|copyright|notice|ofl\.txt|.*-license\.txt", re.I)
# Pas dans le programme.
SKIPPED_FOLDERS = {"assets", "benches", "examples", "tests"}

# Ce qui prouve qu'un fichier contient le texte d'une licence, et pas seulement son nom.
PROOFS = {
    "0BSD": "Permission to use, copy, modify, and/or distribute this software for any purpose",
    "Apache-2.0": "TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION",
    "Apache-2.0 WITH LLVM-exception": "LLVM Exceptions to the Apache 2.0 License",
    "BSD-2-Clause": "Redistributions in binary form must reproduce the above copyright notice",
    "BSD-3-Clause": "endorse or promote products derived from this software",
    "BSL-1.0": "Boost Software License - Version 1.0",
    "CC0-1.0": "CC0 1.0 Universal",
    "CDLA-Permissive-2.0": "Community Data License Agreement - Permissive - Version 2.0",
    "ISC": "the above copyright notice and this permission notice appear in all copies",
    "MIT": "Permission is hereby granted, free of charge, to any person obtaining a copy",
    "MIT-0": "Permission is hereby granted, free of charge, to any person obtaining a copy",
    "OFL-1.1": "SIL OPEN FONT LICENSE Version 1.1",
    "Ubuntu-font-1.0": "UBUNTU FONT LICENCE Version 1.0",
    "Unicode-3.0": "UNICODE LICENSE V3",
    "Unlicense": "This is free and unencumbered software released into the public domain",
    "Zlib": "This software is provided 'as-is', without any express or implied warranty",
}


def run(*command):
    result = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, encoding="utf-8")
    if result.returncode != 0:
        sys.exit(f"Échec : {' '.join(command)}")
    return result.stdout


def linked_crates(target):
    """Les paquets d'autres auteurs liés au programme, triés."""
    tree = run("cargo", "tree", "--locked", "--target", target,
               "-e", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}")
    linked = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    metadata = json.loads(run("cargo", "metadata", "--locked", "--format-version", "1",
                              "--filter-platform", target))
    crates = [package for package in metadata["packages"]
              if (package["name"], f"v{package['version']}") in linked]
    if len(crates) != len(linked):
        sys.exit(f"cargo tree donne {len(linked)} crates, cargo metadata en connaît {len(crates)}.")
    members = set(metadata["workspace_members"])
    return sorted((c for c in crates if c["id"] not in members and OWN not in (c["source"] or "")),
                  key=lambda c: (c["name"], c["version"]))


def licence_files(crate):
    """(nom à montrer, chemin) des textes d'une crate."""
    folder = Path(crate["manifest_path"]).parent
    found = set()
    if crate["license_file"]:
        found.add(folder / crate["license_file"])
    for path in folder.rglob("*"):
        inside = path.relative_to(folder)
        if (LICENCE_FILE.match(path.name) and path.suffix != ".rs" and path.is_file()
                and inside.parts[0] not in SKIPPED_FOLDERS):
            found.add(path)
    at_top = any(path.parent == folder for path in found)
    files = sorted((path.relative_to(folder).as_posix(), path) for path in found)
    if not at_top:
        for repository, name in SUPPLEMENTS.items():
            if (crate["repository"] or "").startswith(repository):
                files += [(path.name, path) for path in sorted((TEXTS / name).iterdir())]
    for base, name in EXTRAS.get(crate["name"], []):
        files.append((name, (base or folder) / name))
    return files


def flat(text):
    """Le texte sans ce qui varie d'une copie à l'autre : fins de ligne, espaces, commentaires, guillemets."""
    text = re.sub(r"[“”‘’`\"]", "'", text)
    return " ".join(re.sub(r"[#*]|//", " ", text).split())


def is_covered(expression, texts):
    """`texts` (aplatis, en minuscules) ont-ils les licences que demande une expression SPDX ?"""
    tokens = re.findall(r"[()]|[^\s()]+", expression.replace("/", " OR "))

    def any_of():
        covered = all_of()
        while tokens and tokens[0] == "OR":
            tokens.pop(0)
            covered = all_of() or covered
        return covered

    def all_of():
        covered = one()
        while tokens and tokens[0] == "AND":
            tokens.pop(0)
            covered = one() and covered
        return covered

    def one():
        token = tokens.pop(0)
        if token == "(":
            covered = any_of()
            tokens.pop(0)
            return covered
        if tokens and tokens[0] == "WITH":
            token = f"{token} WITH {tokens[1]}"
            del tokens[:2]
        proof = PROOFS.get(token)
        return proof is not None and any(flat(proof).lower() in text for text in texts)

    covered = any_of()
    return covered and not tokens


def notices(crates, target):
    """Le contenu de RustCrates.txt."""
    numbers = {}  # texte aplati -> numéro
    texts = []  # (texte, crates qui l'utilisent)
    summary = []
    missing = []
    for crate in crates:
        label = f"{crate['name']} {crate['version']}"
        licence = crate["license"]
        used = {}
        for name, path in licence_files(crate):
            text = path.read_text(encoding="utf-8", errors="replace").strip()
            key = flat(text)
            # D'un choix de licences, jamais la GPL : is_covered vérifie qu'une autre est là.
            if not key or key.startswith("GNU GENERAL PUBLIC LICENSE"):
                continue
            if key not in numbers:
                numbers[key] = len(texts) + 1
                texts.append((text, []))
            number = numbers[key]
            if number not in used:
                used[number] = name
                texts[number - 1][1].append(f"{label} ({name})")
        if not licence or not is_covered(licence, [key.lower() for key, n in numbers.items() if n in used]):
            missing.append(f"  {label}: {licence or 'aucune licence déclarée'}, {crate['repository']}, "
                           f"trouvé : {', '.join(used.values()) or 'rien'}")
            continue
        source = crate["repository"] or f"https://crates.io/crates/{crate['name']}"
        summary.append(f"{label}\n    {licence}\n    {source}\n"
                       f"    Textes : {', '.join(str(number) for number in sorted(used))}\n")
    if missing:
        sys.exit("Crates sans le texte de leur licence (voir packaging/notices.py) :\n" + "\n".join(missing))

    line = "=" * 80
    parts = [
        f"Wasabi contient les {len(summary)} crates Rust ci-dessous ({target}), polices comprises.\n"
        "Chacune est suivie de sa licence et des numéros de ses textes, donnés après la liste.\n"
        "« OR » laisse le choix de la licence.\n",
        "\n".join(summary),
    ]
    for number, (text, users) in enumerate(texts, 1):
        parts.append(f"{line}\nTexte {number}, pour :\n" + "\n".join(f"  {user}" for user in users)
                     + f"\n{line}\n\n{text}\n")
    return "\n".join(parts)


def standard_library_notices():
    """Le contenu de RustStandardLibrary.html."""
    sysroot = Path(run("rustc", "--print", "sysroot").strip())
    page = sysroot / "share/doc/rust/COPYRIGHT-library.html"
    if not page.is_file():
        sys.exit(f"Mentions de la bibliothèque standard de Rust introuvables : {page}")
    text = page.read_text(encoding="utf-8")
    if "https://crates.io/crates/" in text:
        return text
    # Le Rust des distributions : sa page omet les crates de la bibliothèque standard, livrées
    # avec ses sources.
    vendor = sysroot / "lib/rustlib/src/rust/library/vendor"
    crates = sorted(path for path in vendor.glob("*") if path.is_dir())
    if not crates:
        sys.exit(f"Aucune crate dans les mentions de la bibliothèque standard, ni dans {vendor} : installer rust-src.")
    parts = []
    for crate in crates:
        files = sorted(path for path in crate.iterdir() if LICENCE_FILE.match(path.name))
        if not files and not crate.name.startswith(FOREIGN_CRATES):
            sys.exit(f"Crate de la bibliothèque standard sans sa licence : {crate}")
        if files:
            parts.append(f"<h3>{html.escape(crate.name)}</h3>")
        for path in files:
            content = html.escape(path.read_text(encoding="utf-8", errors="replace"))
            parts.append(f"<p><b>{html.escape(path.name)}</b></p>\n<pre>\n{content}</pre>")
    if text.count("</body>") != 1:
        sys.exit(f"Contenu inattendu : {page}")
    return text.replace("</body>", "\n".join(parts) + "\n</body>")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--target", help="triplet de la cible (par défaut : cette machine)")
    parser.add_argument("folder", type=Path)
    arguments = parser.parse_args()
    target = arguments.target or re.search(r"^host: (.+)$", run("rustc", "-vV"), re.M).group(1)

    text = notices(linked_crates(target), target)
    standard_library = standard_library_notices()
    arguments.folder.mkdir(parents=True, exist_ok=True)
    (arguments.folder / "RustCrates.txt").write_bytes(text.encode("utf-8"))
    (arguments.folder / "RustStandardLibrary.html").write_bytes(standard_library.encode("utf-8"))


if __name__ == "__main__":
    main()
