---
name: apercus-miniatures
description: Modifier les miniatures freedesktop, les icônes de dossier illustrées ou l'aperçu texte coloré d'Wasabi.
---

# Miniatures et aperçus

## Miniatures (`src/thumbnail/`)

- Norme freedesktop : `$XDG_CACHE_HOME/thumbnails/{normal,large,x-large,xx-large}`,
  nom = MD5 de l'URI échappée **comme GLib** (`uri.rs`), clés PNG `Thumb::URI`,
  `Thumb::MTime`, `Thumb::Size`, échecs dans `fail/wasabi-<version>/`,
  droits 700/600, écriture atomique. Ne pas s'en écarter : le cache est partagé
  avec les autres programmes.
- `service.rs` : textures en mémoire (budget borné), `worker.rs` : fils.
- Dossiers : `folder|.folder.{jpg,png}` en priorité, sinon jusqu'à quatre images
  (`contents.rs`). Visible en vue icônes et zone d'information seulement.

## Aperçu texte (`src/preview/`)

- Dans la **zone d'information** et le mode « aperçu », jamais dans la liste
  (demande explicite). Deux services : `TextPreviews::head` (32 Ko, 40
  lignes) et `TextPreviews::full` (256 Ko, mode « aperçu »), limites dans
  `read.rs`. Hauteur maximale commune avec les images (`PREVIEW_HEIGHT`).
- `read.rs` : 32 Ko, 40 lignes, 200 colonnes ; détection du binaire.
  `highlight.rs` : syntect + two-face. `service.rs` : un seul fil, seule la
  dernière demande compte.
- `View` ne donne qu'un accès partagé : le service garde son état dans un
  `RefCell` et appelle `request_repaint` quand un résultat arrive.
- Changements Git : `service.rs` demande la version commitée
  (`git::committed`, seul passage par Git) ; `diff.rs` compare les deux
  textes entiers (1 Mo au plus, `read::whole`), `Highlighter::changes`
  colore puis coupe aux limites. Couleurs : `Skin::diff_colors` (fondues
  dans le fond des listes), dessin : `text_preview::paint_changes`.
- Les paquets de coloration sont optimisés même en mise au point
  (`[profile.dev.package]` dans `Cargo.toml`).

## Documents de Cracotte (`.crac`)

- Rendus par la bibliothèque de Cracotte (`cracotte::parse`,
  `cracotte::render::show`, `cracotte::theme::DocTheme`) : ne rien
  réimplémenter du format ni du rendu ici ; ce qui manque s'ajoute à
  Cracotte (sa bibliothèque ne dépend que d'egui).
- Lecture seule : jamais d'écriture d'un `.crac`, l'édition passe par
  Cracotte. Lecture et analyse dans un fil (`preview/document.rs`, 1 Mo au
  plus, sinon aperçu texte : `preview::is_document`).
- Couleurs : `document_preview::theme` (thème tartan courant, composants
  `cracotte-*`, sinon egui), comme Cracotte.

## Mode « aperçu » (`ui/content/preview_mode/`, `app/preview.rs`)

- Ce qui a un aperçu : `preview::kind` (sans lecture du disque). Le fichier
  montré est le seul sélectionné ; `sync_preview` quitte le mode sinon.
- Image entière : `preview/picture.rs` (une seule texture, réduite à
  `max_texture_side`), miniature `Large` en attendant.
- Fond : capture d'écran (`ctx.request_screenshot`) à l'image qui suit
  l'entrée, pour que le menu contextuel soit refermé ; flou dans un fil
  (`util/blur.rs`). La molette est retirée de `smooth_scroll_delta` pour
  zoomer au lieu de défiler.
- Le décodage des images est optimisé même en mise au point
  (`[profile.dev.package]`).
