# 10. Git

[← Sommaire](README.md) · [← Précédent](09-outils-developpement.md) · [Suivant →](11-preferences.md)

Dans un dépôt Git (ou un de ses sous-dossiers), Wasabi affiche l'état du
dépôt. Il ne modifie rien et ne contacte aucun serveur.

![État Git en vue Détails](images/vue-details.png)

## Barre d'état

Elle commence par la branche, le nombre de modifications et les commits à
pousser ou à tirer (« main · 3 modifications »), avec une pastille :

| Couleur | État |
|---|---|
| vert | à jour |
| orange | modifications en attente de commit |
| bleu | commits à pousser (ou à tirer) |
| rouge | conflits |

« À pousser » et « à tirer » s'appuient sur le dernier `git fetch`.

## Badge des dépôts

Un dossier qui est lui-même un dépôt porte une icône « branche » (pas ses
sous-dossiers) : fond **orange** dès que le dépôt a des changements (fichier
modifié, indexé, non suivi, ou commit à pousser), **gris** sinon.

## Pastilles

Devant les noms, dans la liste et l'arborescence :

| Pastille | Signification |
|---|---|
| aucune | à jour (ou ignoré) |
| orange | pas encore indexé : modifié, non suivi, en conflit |
| verte | indexé (`git add`) ou commité, pas encore poussé |

Un dossier prend la pastille la plus forte de son contenu (l'orange
l'emporte).

## Zone d'informations

Pour l'élément sélectionné : à jour, modifié, ajouté, supprimé, renommé, non
suivi, ignoré ou en conflit ; indexé ou non ; lignes `+` / `-` depuis le
dernier commit (cumulées pour un dossier).

![État Git d'un fichier](images/apercu-texte.png)

L'aperçu d'un fichier texte modifié montre ses lignes ajoutées (vert) et
retirées (rouge), et le texte changé dans une ligne : voir
[Changements Git](04-apercus.md#changements-git).

## Colonne « Lignes Git »

En vue « Détails », dans un dépôt seulement : lignes ajoutées (vert) et
retirées (rouge) depuis le dernier commit, fichiers non suivis compris,
cumulées pour un dossier ; « binaire » si rien n'a pu être compté. Elle se
remplit quand Git a répondu et n'est pas triable.

## Fonctionnement

- Il faut la commande `git` (2.26 ou plus) ; sans elle, rien n'est affiché.
- L'état est relu à chaque navigation, au retour sur la fenêtre et avec F5.
- Une commande `git` qui dure plus de 15 secondes est arrêtée.
- Parcourir un dépôt téléchargé ne lance aucun programme désigné par sa
  configuration (`fsmonitor`, filtres, diff externe…). En contrepartie, un
  dépôt qui définit ses propres filtres peut paraître modifié.

## `.wasabicfg` et `.gitignore` global

Le fichier `.wasabicfg` où Wasabi retient l'[affichage d'un
dossier](03-affichage.md#affichage-retenu-pour-chaque-dossier) apparaîtrait
comme non suivi dans chaque dépôt. Si votre `.gitignore` global
(`core.excludesFile`, sinon `~/.config/git/ignore`) ne l'ignore pas, Wasabi
propose, au premier `.wasabicfg` écrit, de l'y ajouter :

- **Ajouter** : une ligne à la fin du fichier (créé au besoin) — c'est la
  seule écriture de Wasabi liée à Git ;
- **Plus tard** : la question revient à la session suivante ;
- **Ne plus demander** : se réactive dans *Préférences › Git*.
