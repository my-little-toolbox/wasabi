---
name: test-visuel
description: Lancer Wasabi sans écran (Xvfb), simuler la souris et le clavier, capturer l'écran, simuler le thème du bureau et des copies lentes.
---

# Test visuel sans écran

Outils : `Xvfb`, `xdotool`, ImageMagick (`import`, `montage`), `dbus-run-session`.

## Lancer un scénario

```bash
cargo build
S=.agents/skills/test-visuel/scripts
$S/run.sh scenario.sh /dossier/de/test /tmp/sortie
```

`scenario.sh` est lu après le démarrage et dispose de `click x y`,
`drag x1 y1 x2 y2`, `shot nom`, `$W` (fenêtre), `$OUT`. Fenêtre de 1000 × 650.
La configuration et le cache sont isolés dans le dossier de sortie, **jamais**
dans ceux de l'utilisateur.

**Les coordonnées changent selon le thème et la version** : capturer d'abord,
regarder l'image, puis cliquer.

## Deux instances (glisser-déposer entre applications)

`$S/run-deux.sh scenario.sh gauche droite sortie` : écran de 2010 × 650, une
instance à gauche (`$WL`), l'autre décalée de 1010 points (`$WR`). Le scénario
dispose de `glisse x1 y1 x2 y2` (bouton gardé enfoncé), `lache`, `shot`, `$L`,
`$R`, `$OUT`. Sans gestionnaire de fenêtres, le clavier ne suit pas les clics :
`xdotool windowfocus "$WL"` avant une touche.

## Pièges

- Après un `drag`, attendre (≈ 0,4 s) avant tout autre mouvement : relâcher et
  bouger dans la même image fait perdre le dépôt (artefact du test).
- Pas de gestionnaire de fenêtres : les fenêtres filles s'ouvrent en (0, 0).
  Leur bouton « fermer » se simule avec
  `python3 -I $S/wmclose.py <id>` (`xdotool search --name placement`).

- Presse-papiers : `xclip -o -selection clipboard` dans le scénario, tant que
  l'application tourne (c'est elle qui détient le contenu).
- La liste est triée sans tenir compte de la casse : `gros` vient avant
  `Photos`.

- Grands dossiers (milliers d'éléments) : tester avec `cargo build --release`.
  En mise au point, une image peut durer assez pour qu'egui ne reconnaisse plus
  un double-clic, ou prenne un clic pour un glisser.
- L'arborescence défile parfois juste après le lancement : capturer, attendre
  qu'elle soit stable, puis viser. Un jeu d'essai sous `/tmp/0-…` reste près du
  haut de l'arbre. Le nom d'un nœud se double-clique (zone plus large que [+]).
- `xdotool type --delay 30` au moins : plus vite, des touches se perdent.

## Thème du bureau

- Sans portail : `GTK_THEME=Adwaita:dark`.
- Bascule en direct : compiler `scripts/faux-portail` (copier le dossier hors du
  projet), puis, **dans** `dbus-run-session`, lancer
  `faux-portail fichier` ; écrire `1` (sombre) ou `2` (clair) dans ce fichier.
  Lancer l'application dans la même session.
- Forcer un thème : écrire `theme=dark|light|chicago/95|cde/classic` dans
  `$OUT/config/wasabi/preferences.conf` (le dossier `config` est à créer
  avant `run.sh`). Les thèmes tartan se lisent dans `$XDG_DATA_HOME/tartan`
  : y copier `../tartan/themes/*` (et `packaging/linux/themes/chicago/` pour
  la variante `chicago/ocean`), avec `XDG_DATA_HOME` dans `$OUT` et
  `XDG_DATA_DIRS=/nonexistent`, jamais dans le `~/.local` de l'utilisateur.

## Progression et annulation

Un déplacement sur le même disque est instantané. Pour une copie lente : source
dans un tmpfs (`/dev/shm/<dossier-du-test>`), gros fichiers creux
(`truncate -s 3G`), et dans la source un lien symbolique vers un dossier d'un
autre disque comme destination. Vérifier la place libre avant, nettoyer après,
et ne toucher à rien d'autre dans `/dev/shm`.
