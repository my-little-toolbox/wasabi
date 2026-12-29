# 13. Icônes

[← Sommaire](README.md) · [← Précédent](12-couleurs.md) · [Suivant →](14-raccourcis.md)

## Icônes du bureau

Par défaut, Wasabi prend les icônes du **thème choisi dans votre bureau** (Xfce,
GTK 3 ou 4, sinon KDE), selon la norme freedesktop :

- dossiers, dossier personnel, corbeille, poste de travail, favoris ;
- fichiers, selon leur type : un PDF, une page web ou un script Python ont chacun la
  leur si le thème la prévoit ;
- boutons Précédent, Suivant, Parent, Actualiser, Terminal, Éditeur, lancer et
  arrêter : tous ensemble, ou aucun s'il en manque un au thème.

Un autre thème choisi dans les réglages du bureau change aussi Wasabi, en quelques
secondes, sans le relancer.

Les autres icônes, et celles que le thème n'a pas, sont celles de Wasabi. C'est aussi
le cas des [dossiers illustrés](03-affichage.md#dossiers-illustrés).

*Affichage › Préférences… › Affichage*, **Icônes : de Wasabi** les reprend toutes à
Wasabi. Les captures de ce manuel sont faites ainsi.

## Icônes de Wasabi

Les icônes de Wasabi sont des dessins **originaux** en SVG, dans
`assets/icons/` du dépôt. Elles sont intégrées au programme et converties à la
taille exacte d'affichage : elles restent nettes à toutes les tailles.

![Planche des icônes, en 16, 24, 32 et 96 points](images/icones.png)

## Liste

Dans l'ordre de la planche ci-dessus (cinq par ligne) :

| Nom | Rôle |
|---|---|
| `folder` | dossier |
| `folder-open` | dossier ouvert (zone d'informations) |
| `folder-back`, `folder-front-one`, `folder-front-many` | fond et devant d'un [dossier illustré](03-affichage.md#dossiers-illustrés) (une image, plusieurs images) |
| `computer` | racine « Poste de travail » |
| `home` | racine « Dossier personnel » |
| `trash` | corbeille |
| `git-repository`, `git-repository-unpushed` | badge d'un dépôt Git : à jour (gris), changements (orange) |
| `file` | fichier de type inconnu |
| `file-text` | texte |
| `file-cracotte` | document Cracotte (`.crac`), avec le logo de Cracotte |
| `image`, `audio`, `video` | image, son, vidéo |
| `archive` | archive |
| `executable` | programme exécutable |
| `file-broken` | lien cassé |
| `back`, `forward`, `up` | Précédent, Suivant, Parent |
| `refresh` | Actualiser |
| `views` | Affichage |
| `tasks` | actions en cours (barre d'état) |
| `tree-expand`, `tree-collapse` | ouvrir, fermer une branche |
| `sort-ascending`, `sort-descending` | sens du tri |
| `app` | icône de l'application |
| `info-backdrop`, `info-backdrop-night` | ciel de la zone d'informations, de jour et de nuit (couleurs sombres) |
| `terminal` | Terminal |
| `makefile` | Makefile |
| `editor` | Éditeur |
| `play`, `stop` | lancer, arrêter (Cargo, Symfony, Yarn) |
| `php-elephant`, `rust-crab`, `yarn-cat` | petits emblèmes de PHP, de Rust et de Yarn |
| `hammer`, `infinity` | compiler, surveiller (Yarn) |
| `star`, `star-filled` | étoile des favoris, vide ou pleine |
| `bookmark-folder` | dossier de favoris |
| `help-book`, `help-book-open` | chapitre du sommaire de l'[aide](02-fenetre-principale.md#aide), fermé ou ouvert |
| `help-page` | rubrique de l'aide |
| `help-pane` | bouton « Masquer » / « Afficher » de l'aide |

## Dessiner une icône

Le moteur de rendu ne gère pas le texte : convertir les textes en tracés.
Les dossiers illustrés superposent `folder-back.svg`, les images, puis
`folder-front-one.svg` ou `folder-front-many.svg`, dans le même repère de
96 × 96.

## Icônes des applications

Les icônes du sous-menu [Ouvrir avec](05-gerer-fichiers.md#ouvrir-avec)
viennent toujours du thème d'icônes du bureau (Xfce, GTK 3 ou 4, sinon KDE),
selon la norme freedesktop « Icon Theme ». Les icônes XPM ne sont pas lues.

## Pour les développeurs

Pour modifier une icône de Wasabi, remplacer le fichier dans `assets/icons/`
puis recompiler. Pour en ajouter une, créer le SVG et l'inscrire dans la liste
`icons!` de `src/theme/icons.rs`. La planche ci-dessus se régénère avec :

```bash
PLANCHE=planche.png cargo test planche -- --ignored
```
