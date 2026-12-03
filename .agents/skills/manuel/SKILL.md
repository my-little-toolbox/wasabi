---
name: manuel
description: Tenir à jour le manuel utilisateur (manuel/, Markdown et captures d'écran) en même temps que le code, et régénérer ses captures.
---

# Manuel de l'utilisateur

`manuel/` est le manuel de Wasabi, lu sur GitHub : un `README.md` (sommaire)
et un fichier par chapitre (`01-…md` à `16-…md`), captures dans
`manuel/images/`. **Il se met à jour dans la même modification que le code** :
une fonctionnalité, un menu, un raccourci, un réglage, une clé de thème, une
icône ou une limite qui change sans son chapitre est une livraison
incomplète.

## Aide intégrée

Le manuel est aussi l'aide de Wasabi (F1, `src/help/`, `src/ui/help/`) :
`build.rs` inclut **tous** les `manuel/*.md` et `manuel/images/*.png` dans
le programme. Conséquences :

- le sommaire de l'aide est la liste numérotée qui suit le titre
  « Sommaire » de `manuel/README.md` (premier lien de chaque élément) ; les
  titres `##` d'un chapitre en sont les rubriques, ses `##` et `###`
  l'index ;
- seul le Markdown déjà employé est rendu : titres, paragraphes, listes,
  tableaux, code, citations, images, liens. Pas de HTML ;
- un lien vers un fichier hors de `manuel/` (`../README.md`) reste du texte
  dans l'aide ; préférer un lien vers un chapitre ;
- `cargo test help::` échoue sur un lien ou une ancre cassés, une image
  citée absente ou une image présente mais citée nulle part ;
- garder les captures légères : `tout.sh` les convertit en PNG 8 bits
  (256 couleurs, sans tramage) ; une capture refaite à la main passe par la
  même commande (voir la fin de `tout.sh`).

## Quoi mettre à jour

| Changement | Chapitre(s) |
|---|---|
| menu, barre d'outils, zone de la fenêtre | `02-fenetre-principale.md` |
| vue, tri, colonnes, `.wasabicfg`, miniatures | `03-affichage.md`, `15-fichiers-configuration.md` |
| aperçus | `04-apercus.md` |
| opérations sur les fichiers, « Ouvrir avec » | `05-gerer-fichiers.md` |
| corbeille, favoris, terminal | `06-…`, `07-…`, `08-…` |
| Makefile, intégration (Cargo, Symfony, nouvelle) | `09-outils-developpement.md`, `11-preferences.md` |
| Git | `10-git.md` |
| réglage persistant | `11-preferences.md`, `15-fichiers-configuration.md` |
| thème, composant tartan lu par Wasabi, relief | `12-themes.md` |
| icône ajoutée ou renommée | `13-icones.md` (table dans l'ordre de `icons!`) |
| raccourci | `14-raccourcis.md` (et le chapitre de la fonction) |
| limite levée ou nouvelle | `16-limites.md` |
| version | `manuel/README.md` (« Ce manuel décrit la version… ») |

Un nouveau chapitre : fichier numéroté, entrée dans le sommaire, liens
« ← Précédent / Suivant → » des chapitres voisins.

## Règles d'écriture

- Français, pour l'utilisateur (pas l'architecture : elle est dans le README
  du dépôt et `AGENTS.md`). Menus écrits *Menu › Entrée*, touches **Ctrl+X**.
- Chemins **relatifs** partout (`images/x.png`, `05-gerer-fichiers.md#ancre`,
  `../README.md`) : le manuel doit s'afficher sur GitHub. Ancres GitHub : titre
  en minuscules, espaces → `-`, ponctuation supprimée, accents gardés.
- Captures : PNG dans `manuel/images/`, noms en minuscules sans accents.

## Captures d'écran

Elles sont produites par des scripts (skill `test-visuel` pour les bases :
Xvfb, xdotool) dans un dossier personnel de démonstration isolé
(`/tmp/wasabi-manuel/alice` : HOME, configuration, cache et corbeille ; rien
n'est écrit chez l'utilisateur, sauf `target/` de Cargo).

```bash
S=.agents/skills/manuel/scripts
$S/tout.sh                 # toutes (≈ 5 min), dans manuel/images/
$S/tout.sh chicago95       # un seul thème : clair, sombre, chicago95, ocean, cde
```

- `demo.sh BASE` : crée la démo (images synthétiques, projet Rust en dépôt Git
  avec changements et Makefile, projet PHP, corbeille, favoris, préférences).
- `capture.sh BASE scenario dossier sortie [thème]` : copie les thèmes
  tartan (`../tartan/themes`, ou `$TARTAN`, et `packaging/linux/themes`)
  dans les données de la démo, lance Wasabi et lit le scénario. Fonctions : `click`, `rclick`, `dclick`, `move`, `drag`, `key`,
  `type`, `pause`, `go chemin` (barre d'adresse), `shot nom`, `crop nom l h`,
  `shotwin nom titre` et `window titre` (fenêtres à part : Préférences,
  boîtes en thème en relief).
- `scenarios/<thème>.sh` : une capture par `shot`. Ajouter la capture d'une
  nouveauté au scénario du thème qui convient, puis l'intégrer au chapitre.
- `icones.png` vient de `cargo test planche`.

**Les coordonnées dépendent du thème et de la disposition** : si l'interface
bouge (nouveau bouton, menu plus long), relancer, regarder les images
(`montage` d'ImageMagick pour les voir d'un coup) et corriger les scénarios.
En thème en relief, tout est décalé d'environ 8 points vers le bas
(`ADDRESS_Y=97`). Une boîte en fenêtre à part garde le clavier : la viser par
`window` avant `key Escape`.

## Vérifier

```bash
# toute image citée existe, et toute image existe dans un chapitre
# (cargo test help:: le vérifie aussi, avec les liens et les ancres)
cd manuel && grep -oh 'images/[a-z0-9-]*\.png' *.md | sort -u > /tmp/cites
ls images | sed 's|^|images/|' | sort > /tmp/presentes; diff /tmp/cites /tmp/presentes
```

Les liens entre chapitres et les ancres se contrôlent avec le script Python
de la fin de `verifier-livrer`.
