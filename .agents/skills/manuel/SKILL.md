---
name: manuel
description: Tenir à jour le manuel utilisateur (manuel/, Markdown et captures d'écran) en même temps que le code, et régénérer ses captures.
---

# Manuel de l'utilisateur

`manuel/` est le manuel de Wasabi, lu sur GitHub : un `README.md` (sommaire)
et un fichier par chapitre (`01-…md` à `16-…md`), captures dans
`manuel/images/`. **Il se met à jour dans la même modification que le code** :
une fonctionnalité, un menu, un raccourci, un réglage, un jeu de couleurs, une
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
| jeu de couleurs, style de l'interface | `12-couleurs.md` |
| icône ajoutée ou renommée | `13-icones.md` (table dans l'ordre de `icons!`) |
| raccourci | `14-raccourcis.md` (et le chapitre de la fonction) |
| limite levée ou nouvelle | `16-limites.md` |
| installation, mise à jour | `01-installer-lancer.md` |
| version | `manuel/README.md` : changée par `packaging/release.py`, pas à la main |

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
$S/tout.sh                 # toutes (≈ 1 min 30, en parallèle), dans manuel/images/
$S/tout.sh menus wheat     # seulement un scénario, ou la fenêtre dans un jeu de couleurs
```

- `demo.sh BASE` : crée la démo (images synthétiques, projet Rust en dépôt Git
  avec changements et Makefile, projet PHP, corbeille, favoris, préférences).
- `capture.sh BASE scenario dossier sortie [couleurs]` : lance Wasabi sur un
  écran virtuel libre et lit le scénario. Fonctions : `click`, `rclick`, `dclick`, `move`, `drag`, `key`,
  `type`, `pause`, `go chemin` (barre d'adresse), `shot nom`, `crop nom l h`,
  `shotwin nom titre` et `window titre` (fenêtres à part : Préférences,
  boîtes de dialogue), `ferme titre` (Échap dans une fenêtre à part).
- `scenarios/*.sh` : `fenetre`, `menus`, `boites`, `outils`, `appimage`
  (boîte du premier lancement), `xfce-plus` (couleurs du bureau), indépendants, et
  `couleurs` ; une capture par `shot`. Ajouter la capture d'une
  nouveauté au scénario qui convient, puis l'intégrer au chapitre.
- `icones.png` vient de `cargo test planche`.

**Les coordonnées dépendent de la disposition** : si l'interface
bouge (nouveau bouton, menu plus long), relancer, regarder les images
(`montage` d'ImageMagick pour les voir d'un coup) et corriger les scénarios.
Une boîte en fenêtre à part garde le clavier : la fermer par `ferme`.

## Vérifier

```bash
# toute image citée existe, et toute image existe dans un chapitre
# (cargo test help:: le vérifie aussi, avec les liens et les ancres)
cd manuel && grep -oh 'images/[a-z0-9-]*\.png' *.md | sort -u > /tmp/cites
ls images | sed 's|^|images/|' | sort > /tmp/presentes; diff /tmp/cites /tmp/presentes
```

Les liens entre chapitres et les ancres se contrôlent avec le script Python
de la fin de `verifier-livrer`.
