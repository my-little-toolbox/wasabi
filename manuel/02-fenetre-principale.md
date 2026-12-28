# 2. La fenêtre principale

[← Sommaire](README.md) · [← Précédent](01-installer-lancer.md) · [Suivant →](03-affichage.md)

![Fenêtre principale](images/fenetre-principale.png)

De haut en bas :

1. la **barre des menus** ;
2. la **barre d'outils** ;
3. la **barre d'adresse**, terminée par l'étoile des favoris ;
4. la **barre des favoris** (si elle a quelque chose à montrer) ;
5. au centre, l'**arborescence** à gauche, puis la **zone d'informations** et
   la **liste des fichiers** ; le [terminal](08-terminal.md) s'ouvre sous la
   liste ;
6. la **barre d'état**.

## Barre des menus

| Menu | Contenu |
|---|---|
| **Fichier** | Nouvelle fenêtre, Ouvrir, Aperçu, Ouvrir avec l'éditeur, Nouveau dossier…, Supprimer (corbeille), Supprimer définitivement, Renommer… (Renommer en masse… pour une sélection), Restaurer et Vider la corbeille… (dans la corbeille), Propriétés, Fermer |
| **Édition** | Couper, Copier, Coller, Copier le chemin, Tout sélectionner |
| **Affichage** | taille des icônes et vue « Détails », Trier par, Fichiers cachés, Terminal, Terminal en plein écran, Nouveau terminal, Actualiser, Préférences… |
| **Aller à** | Précédent, Suivant, Dossier parent, Dossier personnel, Corbeille |
| **Favoris** | ajouter ou modifier un favori, afficher la barre des favoris, les trois dossiers de favoris |
| **?** | Rubriques d'aide (F1), À propos |

| Fichier | Édition |
|---|---|
| ![Menu Fichier](images/menu-fichier.png) | ![Menu Édition](images/menu-edition.png) |

| Affichage | Aller à |
|---|---|
| ![Menu Affichage](images/menu-affichage.png) | ![Menu Aller à](images/menu-aller-a.png) |

Chaque entrée indique son raccourci clavier. Une entrée grisée n'est pas
disponible ici (rien à coller, sélection vide, corbeille…).

Un menu trop haut pour la fenêtre (cibles d'un Makefile, « Ouvrir avec »,
dossier de favoris…) défile, à la molette ou par sa barre de défilement. Un
menu ne se ferme que sur une entrée choisie, un clic à l'extérieur ou
**Échap**.

## Barre d'outils

| Bouton | Rôle |
|---|---|
| **Précédent**, **Suivant** | historique de navigation (Alt+← / Alt+→) |
| **Parent** | dossier parent (Retour arrière, Alt+↑) |
| **Actualiser** | relit le dossier, l'état Git et les aperçus (F5) |
| **Affichage** | passe à la taille d'icônes suivante, puis à la vue « Détails » ; sa flèche ▾ ouvre la liste pour choisir en un clic |
| **Terminal** | affiche ou masque le [terminal intégré](08-terminal.md) (Ctrl+T) |
| **Éditeur** | ouvre la sélection, ou le dossier affiché, avec votre [éditeur de texte](05-gerer-fichiers.md#ouvrir-avec-léditeur) (Ctrl+E) |

Selon le dossier affiché, d'autres boutons s'ajoutent : **Makefile**,
**Serveur** et **Proxy** (projet PHP), **Compiler** (projet Yarn),
**Lancer** (projet Rust). Voir
[Outils de développement](09-outils-developpement.md).

## Barre d'adresse

Elle affiche le chemin du dossier courant. On peut y taper un chemin puis
**Entrée** : `~` désigne le dossier personnel, et un chemin relatif part du
dossier affiché.

### Autocomplétion

En tapant, une liste propose jusqu'à dix éléments du dossier tapé dont le nom
commence par le dernier segment (sans tenir compte de la casse) : les
dossiers d'abord, suivis d'un `/`, puis les fichiers. Les éléments cachés n'y
figurent que s'ils sont affichés (Ctrl+H, ou
[toujours affichés](03-affichage.md#fichiers-cachés)) ou si le segment
commence par un point.

![Autocomplétion de la barre d'adresse](images/autocompletion.png)

| Touche | Action |
|---|---|
| ↓ / ↑ | choisir une proposition |
| Tab | compléter avec la proposition en surbrillance (la première par défaut) ; après un dossier, la liste propose son contenu |
| Entrée | aller à la proposition choisie aux flèches, ou à la première si ce qui est tapé n'existe pas ; sinon, aller à ce qui est tapé |
| Échap | fermer la liste ; une seconde fois, abandonner la saisie |
| Clic | compléter avec la proposition cliquée |

**Tab** ne quitte jamais la barre d'adresse.

L'**étoile** au bout de la barre ajoute le dossier aux
[favoris](07-favoris.md) ; elle est pleine quand il en a déjà un.

## Arborescence

Elle montre les dossiers ; les cases + / − ouvrent
et ferment une branche, lue à la demande. Un clic sur un dossier l'affiche à
droite.

- Par défaut, elle part du **Dossier personnel** (icône de maison) et masque
  les dossiers du système. L'option *Arborescence complète* des
  [préférences](11-preferences.md) la fait partir de `/` (**Poste de
  travail**). Les branches ouvertes sont conservées d'un mode à l'autre.
- La **Corbeille** est une racine de plus, sous le dossier personnel (voir
  [La corbeille](06-corbeille.md)).
- Dans un dépôt Git, les dossiers portent les
  [pastilles et badges Git](10-git.md).
- On peut y déposer des fichiers (déplacement) et en glisser les dossiers.
  Un nœud replié s'ouvre si on le survole un moment pendant un glisser.
- Le clic droit sur un dossier ouvre le même menu que dans la liste.

## Zone d'informations

Entre l'arborescence et la liste, elle décrit l'élément sélectionné : nom,
type, date de modification, taille, permissions, et l'état Git dans un dépôt.
En haut, un aperçu : miniature d'une image (avec ses dimensions), début d'un
fichier texte ou d'un [document Cracotte](04-apercus.md#documents-cracotte)
mis en page, ou grande icône à défaut, sur un ciel nuageux (de nuit avec
des [couleurs sombres](12-couleurs.md)). Sans sélection, elle donne le nombre de dossiers et de
fichiers du dossier affiché.

| Image | Fichier texte |
|---|---|
| ![Zone d'informations : image](images/fenetre-principale.png) | ![Zone d'informations : texte](images/apercu-texte.png) |

Dans la corbeille, elle donne aussi l'emplacement d'origine et la date de
suppression.

## Liste des fichiers

Le contenu du dossier, en icônes ou en vue « Détails » (voir
[Affichage des dossiers](03-affichage.md)). Double-clic ou **Entrée** :
ouvrir. Clic droit : [menu contextuel](05-gerer-fichiers.md#menu-contextuel).

## Barre d'état

De gauche à droite :

- dans un dépôt Git, la branche, le nombre de modifications et les commits à
  pousser ou à tirer, avec une pastille de couleur (voir [Git](10-git.md)) ;
  un clic dessus ouvre la liste des branches, pour [changer de
  branche](10-git.md#changer-de-branche) ou en supprimer une ;
- le nombre d'objets du dossier (et de fichiers cachés), ou le nom et le type
  de l'élément sélectionné ; « Chargement… » pendant la lecture d'un dossier
  lent ;
- la taille totale ou celle de la sélection ;
- pendant une action, une icône qui indique le nombre de tâches en cours
  (voir [Actions en cours](05-gerer-fichiers.md#actions-en-cours)).

## Aide

*? › Rubriques d'aide* (**F1**) ouvre ce manuel dans une fenêtre à part,
disposée comme l'aide de Windows 98. Le manuel est intégré au programme : il
s'affiche sans connexion et correspond toujours à la version lancée.

![Aide de Wasabi](images/aide.png)

- La **barre d'outils** : *Masquer* (ou *Afficher*) les onglets de gauche,
  *Précédent* et *Suivant* dans l'historique des pages lues (**Alt+←** /
  **Alt+→**), *Accueil* (le sommaire du manuel).
- L'onglet **Sommaire** : un livre par chapitre ; un clic l'ouvre sur ses
  rubriques et affiche le chapitre, un second clic le referme.
- L'onglet **Index** : les titres de toutes les pages, par ordre
  alphabétique ; taper le début ou une partie d'un mot réduit la liste.
- L'onglet **Rechercher** : les rubriques qui contiennent tous les mots tapés,
  sans tenir compte de la casse ni des accents, les plus pertinentes d'abord.
- Dans la page, un lien mène à un autre chapitre ; une adresse web s'ouvre
  dans le navigateur. Une capture réduite à la largeur de la page s'affiche
  en taille réelle d'un clic (un autre clic la réduit).

**F1** dans la fenêtre *Préférences* ouvre directement le chapitre
[Préférences](11-preferences.md).

## À propos

*? › À propos* affiche l'icône et la version de Wasabi, et sert à le
[mettre à jour](01-installer-lancer.md#mettre-à-jour).

![À propos](images/a-propos.png)
