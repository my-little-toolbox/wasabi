# 3. Affichage des dossiers

[← Sommaire](README.md) · [← Précédent](02-fenetre-principale.md) · [Suivant →](04-apercus.md)

## Vues et tailles d'icônes

Quatre tailles d'icônes (petites, moyennes, grandes, très grandes : 32, 64,
128 et 256 points) et une vue **Détails**. Pour changer :

- le bouton **Affichage** de la barre d'outils passe à la suivante ; sa
  flèche ▾ ouvre la liste ;
- le menu **Affichage** ;
- **Ctrl +** / **Ctrl −** ou **Ctrl+molette** pour la taille des icônes.

![Choix de la vue](images/menu-vue.png)

En très grandes icônes, les miniatures occupent presque toute la place :

![Très grandes icônes](images/tres-grandes-icones.png)

## Vue « Détails »

![Vue Détails dans un dépôt Git](images/vue-details.png)

Colonnes **Nom**, **Taille**, **Type**, **Modifié le**, et **Lignes Git**
dans un dépôt (voir [Git](10-git.md)).

- **Tri** : un clic sur l'en-tête d'une colonne trie par elle ; un second clic
  inverse l'ordre (flèche ▲ / ▼). Aussi : *Affichage › Trier par*. Les dossiers
  restent en tête ; le tri ne tient pas compte de la casse.
- **Largeur** : glisser le bord droit de l'en-tête d'une colonne. La largeur
  est enregistrée au relâchement de la souris.

## Affichage retenu pour chaque dossier

Vue, taille des icônes, tri et largeur des colonnes sont **propres à chaque
dossier** et retenus d'une fois sur l'autre.

- Ils sont enregistrés dans le dossier lui-même, dans un fichier caché
  `.wasabicfg` : ils suivent le dossier quand on le renomme, le déplace ou le
  copie sur une clé. Seul ce qui diffère des valeurs par défaut y est écrit ;
  revenir aux valeurs par défaut supprime le fichier.
- **Héritage** : la vue, la taille et le tri descendent dans les
  sous-dossiers. Un dossier qui n'a pas les siens prend ceux du parent le plus
  proche qui en a. Régler un dossier règle donc tous ses sous-dossiers qui ne
  sont pas réglés autrement. Les largeurs de colonnes, elles, ne descendent
  pas.
- Dans un dossier en lecture seule (`/usr`, partage réseau…), l'affichage est
  enregistré dans `~/.config/wasabi/folders.conf`. La corbeille aussi.

Le format de ces fichiers est décrit dans
[Fichiers de configuration](15-fichiers-configuration.md). Dans un dépôt Git,
Wasabi peut proposer d'ignorer `.wasabicfg` (voir [Git](10-git.md#wasabicfg-et-gitignore-global)).

## Fichiers cachés

Les fichiers dont le nom commence par un point sont masqués par défaut ; la
barre d'état en donne le nombre (« 5 objets (plus 1 caché) »). **Ctrl+H**,
*Affichage › Fichiers cachés* ou les [préférences](11-preferences.md) les
affichent. Ce choix est retenu.

Pour en voir certains **tout le temps**, par exemple `.c64` ou `.zshrc`, les
indiquer dans *Affichage › Préférences… › Affichage*, « Toujours afficher ces
fichiers et dossiers cachés », séparés par des virgules : `.c64, .zshrc`. Ils
apparaissent alors dans tous les dossiers, dans l'arborescence et dans les
propositions de la barre d'adresse, même quand les autres sont masqués, et ne
sont plus comptés parmi les cachés de la barre d'état. Le nom doit être exact,
point et majuscules compris ; un nom qui contient une virgule ne peut pas
être indiqué.

## Miniatures

Les images (PNG, JPEG, GIF, BMP, WebP, ICO, TIFF) s'affichent en miniature
dans la liste et dans la zone d'informations. Elles sont calculées en
arrière-plan, seulement pour les éléments visibles à l'écran.

Elles suivent la norme freedesktop
([Thumbnail Managing Standard](https://specifications.freedesktop.org/thumbnail/latest-single)) :
le cache, `~/.cache/thumbnails`, est partagé avec les autres applications qui
la respectent. Une miniature est refaite si le fichier a changé. Les fichiers
de plus de 100 Mo et les SVG ne sont pas réduits.

## Dossiers illustrés

Comme sous Windows XP, l'icône d'un dossier montre son contenu (vue
« Icônes » et zone d'informations) :

1. **Couverture** : si le dossier contient `folder.jpg`, `folder.png`,
   `.folder.jpg` ou `.folder.png` (dans cet ordre ; aussi `Folder` et
   `.JPG` / `.PNG`), cette image apparaît seule — dossier *Vacances* ;
2. **Mosaïque** : sinon, jusqu'à quatre miniatures des premières images du
   dossier par ordre alphabétique — dossier *Paysages* ;
3. sans image, le dossier reste vide.

![Dossiers illustrés : mosaïque et couverture](images/tres-grandes-icones.png)

L'arborescence et la vue « Détails » gardent l'icône simple. Après avoir
changé le contenu d'un dossier affiché, appuyer sur **F5**.

## Actualiser

Wasabi ne surveille pas le disque : **F5** (ou le bouton **Actualiser**)
relit le dossier, l'arborescence, l'état Git, les miniatures et les aperçus.
Le dossier est aussi relu après chaque action de Wasabi et après chaque
commande tapée dans le [terminal](08-terminal.md).
