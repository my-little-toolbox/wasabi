# 7. Les favoris

[← Sommaire](README.md) · [← Précédent](06-corbeille.md) · [Suivant →](08-terminal.md)

Les favoris sont rangés comme dans Firefox, en trois dossiers fixes :

- **Barre des favoris** : la barre sous la barre d'adresse ;
- **Menu des favoris** : le contenu du menu **Favoris** ;
- **Autres favoris** : au bout de la barre des favoris.

![Menu Favoris](images/menu-favoris.png)

## Barre des favoris

Un clic sur un favori ouvre son dossier ; un dossier de favoris ouvre un menu
(sous-dossiers en sous-menus). Ce qui ne tient pas passe dans le chevron
« » ».

![Dossier de favoris dans la barre](images/dossier-favoris.png)

La barre n'apparaît que si elle a quelque chose à montrer. On peut la masquer
ou l'afficher : *Favoris › Afficher la barre des favoris*, **Ctrl+Maj+B** ou
les [préférences](11-preferences.md).

Le menu **Favoris** donne accès aux trois dossiers, avec toute leur
arborescence en sous-menus, barre masquée ou non.

## Ajouter un favori

L'**étoile** au bout de la barre d'adresse, **Ctrl+D** ou *Favoris › Ajouter
aux favoris* ouvre la fenêtre **Nouveau favori** :

![Nouveau favori](images/nouveau-favori.png)

- **Nom** : celui du dossier par défaut ;
- **Dossier** : où le ranger. La liste propose les trois dossiers fixes, les
  cinq derniers dossiers choisis, et *Choisir…*, qui affiche l'arborescence
  complète des favoris avec un bouton *Nouveau dossier* (aussi : le bouton à
  droite de la liste).

*Enregistrer*, **Entrée** ou un clic en dehors valident ; *Annuler* ou
**Échap** abandonnent.

## Modifier ou supprimer un favori

Quand le dossier affiché a un favori, l'étoile est pleine : elle ouvre
**Modifier ce favori** (renommer, déplacer, ou *Supprimer le favori* ; s'il y
en a plusieurs vers ce dossier, tous sont supprimés).

Il n'y a pas encore d'interface pour réordonner les favoris ou renommer un
dossier de favoris : en attendant, le fichier `bookmarks.conf` se modifie à
la main, Wasabi fermé (voir
[Fichiers de configuration](15-fichiers-configuration.md#bookmarksconf)).
