# 5. Gérer les fichiers

[← Sommaire](README.md) · [← Précédent](04-apercus.md) · [Suivant →](06-corbeille.md)

> **Rien n'est jamais écrasé.** Si un nom existe déjà à destination, Wasabi
> demande quoi faire en collant ; en glissant-déposant, l'élément reste en
> place et un message l'indique. Toute suppression définitive est
> confirmée ; la mise à la corbeille ne l'est pas, puisqu'elle se restaure.

## Sélection

- **Clic** : un élément. **Ctrl+clic** : ajoute ou retire. **Maj+clic** : une
  plage (**Ctrl+Maj+clic** l'ajoute à la sélection).
- **Rectangle de sélection** : glisser depuis une zone vide ; en vue
  « Détails », aussi depuis les colonnes Taille, Type ou Date. Avec Ctrl, il
  inverse la sélection existante.
- **Clavier** : flèches, Début, Fin (avec Maj : étendre la sélection),
  **Ctrl+A** pour tout sélectionner, **Échap** pour désélectionner.

**Cible des commandes** : la sélection de la liste. Après un clic sur un
dossier de l'arborescence, c'est ce dossier (affiché) qui est coupé, copié
ou supprimé, jusqu'au prochain clic dans la liste. Le clic droit agit sur
l'élément visé, sans changer de dossier.

## Menu contextuel

Le clic droit sur un fichier, une sélection, un dossier de l'arborescence ou
le fond de la liste ouvre un menu avec les commandes qui s'y appliquent, et
en dernier ses [propriétés](#propriétés). Chaque commande existe aussi dans
la barre des menus et au clavier.

![Menu contextuel](images/clic-droit.png)

## Ouvrir

Double-clic ou **Entrée** : un dossier s'affiche ; un fichier s'ouvre avec
l'application par défaut du bureau (`xdg-open`).

Un **programme** se lance à part, depuis son dossier, sans occuper le
[terminal intégré](08-terminal.md) : ce qu'il écrit ne s'affiche nulle part.
Pour voir sa sortie, lancez-le vous-même dans le terminal (`./nom`). Est un
programme un fichier marqué comme exécutable (`chmod +x`) qui est un binaire
ou un script commençant par `#!`. Un fichier exécutable d'un autre
genre (une photo sur une clé USB, où tout est exécutable) s'ouvre comme les
autres, et rien n'est jamais lancé depuis la corbeille. Pour ouvrir un
script dans un éditeur plutôt que de le lancer : « Ouvrir avec » ou
« Ouvrir avec l'éditeur ».

### Ouvrir avec l'éditeur

Le bouton **Éditeur** de la barre d'outils, **Ctrl+E**, *Fichier › Ouvrir
avec l'éditeur* et la même entrée du clic droit sur un fichier lancent votre
éditeur de texte (`nano` par défaut, réglable dans les
[Préférences](11-preferences.md#éditeur)) :

- **depuis le dossier affiché**, sur les éléments sélectionnés : avec
  plusieurs fichiers, l'éditeur les reçoit tous ;
- sans sélection, l'éditeur s'ouvre seul, dans le dossier affiché ;
- un éditeur **en ligne de commande** (case *Lancer dans le terminal*,
  cochée par défaut) s'ouvre dans le [terminal intégré](08-terminal.md#éditeur-de-texte),
  en plein écran ; sinon, l'éditeur est lancé comme un programme à part
  (`code --wait`, `gedit`…).

L'entrée n'existe pas dans la corbeille : rien ne s'y modifie.

### Ouvrir avec

Le sous-menu **Ouvrir avec** du clic droit propose l'application par défaut,
marquée « (par défaut) », puis les autres par ordre alphabétique, chacune
avec son icône.

![Ouvrir avec](images/ouvrir-avec.png)

- Les applications sont celles du système, trouvées comme le fait GIO (GNOME) :
  type MIME du fichier (d'après son nom, sinon son contenu, types parents
  compris : un source Rust propose les éditeurs de texte), fichiers `.desktop`
  et préférences `mimeapps.list`.
- Les icônes viennent du thème d'icônes du bureau.
- Pour une sélection de plusieurs types, seules les applications qui les
  ouvrent tous sont proposées. Une application qui s'ouvre une fois par
  fichier est refusée au-delà de dix fichiers.
- Une application en terminal s'ouvre dans le terminal du bureau
  (`xdg-terminal-exec`, `x-terminal-emulator`…).

## Nouveau dossier

*Fichier › Nouveau dossier…*, clic droit, ou **Ctrl+Maj+N** : saisir le nom,
puis **Entrée** ou **Créer**.

![Nouveau dossier](images/nouveau-dossier.png)

## Renommer

*Fichier › Renommer…*, clic droit ou **F2** : saisir le nouveau nom, puis
**Entrée** ou **Renommer**. Seule la partie avant l'extension est choisie
d'emblée : taper remplace `rapport` sans toucher à `.txt`. Un nom déjà pris,
vide ou contenant « / » est signalé et le bouton reste grisé : rien n'est
jamais écrasé. Un dossier de l'arborescence se renomme aussi ; s'il est
affiché, Wasabi le suit.

### Renommer en masse

Avec plusieurs éléments sélectionnés, la commande devient *Renommer en
masse…*. On choisit une règle :

- **Remplacer** : chaque « Rechercher » devient « Remplacer par » (casse
  ignorée, sauf *Respecter la casse*) ;
- **Ajouter** : un texte avant et après le nom ;
- **Numéroter** : un nom commun suivi d'un numéro, dans l'ordre de la
  liste (premier numéro et nombre de chiffres au choix : `Vacances 01`,
  `Vacances 02`…) ;
- **Casse** : minuscules, majuscules, ou une majuscule à chaque mot.

L'extension (`.jpg`, `.tar.gz`) reste telle quelle, sauf si *Modifier aussi
l'extension* est coché ; un dossier n'en a pas. L'aperçu montre chaque nom
obtenu. Un nom déjà pris, donné deux fois, invalide, ou un échange de noms
en boucle (`a` ↔ `b`) s'affiche en rouge (le survoler en donne la raison) :
rien n'est renommé tant qu'il en reste un. Les noms qui se suivent
(`1 → 2`, `2 → 3`) sont renommés dans le bon ordre. Les éléments renommés
restent sélectionnés.

![Renommer en masse](images/renommer-en-masse.png)

Dans la corbeille, on ne renomme pas : seulement restaurer ou supprimer.

## Couper, copier, coller

*Édition › Couper*, *Copier*, *Coller*, le clic droit, ou le clavier :

- **Ctrl+C** puis **Ctrl+V** dans le dossier de destination : les éléments
  sont **copiés** ; les originaux restent.
- **Ctrl+X** puis **Ctrl+V** : les éléments sont **déplacés**. Ils restent
  estompés jusqu'au collage, qui vide ensuite le presse-papiers : des
  éléments coupés ne se collent qu'une fois.
- Coller dans le dossier d'origine : une copie se fait à côté, sous le nom
  « nom (copie) », puis « nom (copie 2) »… (l'extension reste à la fin :
  `photo (copie).jpg`) ; des éléments coupés ne bougent pas.
- Les éléments collés sont sélectionnés. Un dossier est copié avec tout son
  contenu ; un lien symbolique est copié comme un lien. Dates et permissions
  sont conservées.
- Copier depuis la corbeille est possible (l'élément y reste) ; couper ou
  coller dans la corbeille ne l'est pas.

Copies et déplacements sont des [actions en arrière-plan](#actions-en-cours) :
une copie annulée ne laisse rien dans le dossier de destination.

### Avec les autres applications

Le presse-papiers est celui du bureau :

- des fichiers copiés ou coupés dans Wasabi se collent dans un autre
  gestionnaire de fichiers (Nautilus, Thunar, Nemo, Caja, PCManFM, Dolphin…),
  qui les copie ou les déplace ;
- des fichiers copiés ou coupés dans un autre gestionnaire se collent dans
  Wasabi de la même façon (*Coller* est grisé s'il n'y a pas de fichier dans
  le presse-papiers) ;
- collés dans un éditeur de texte ou un terminal, des fichiers copiés dans
  Wasabi donnent leurs chemins, un par ligne (**Ctrl+Maj+C**, *Copier le
  chemin*, met seulement ces chemins, en texte).

Dans la barre d'adresse et les autres champs de saisie, Ctrl+C, Ctrl+X et
Ctrl+V gardent leur sens habituel : ils agissent sur le texte.

### Éléments du même nom

Si le dossier de destination contient déjà un élément du même nom, Wasabi
demande quoi faire, pour tous les éléments concernés :

![Éléments du même nom](images/coller-conflit.png)

- **Remplacer** : l'élément en place va à la **corbeille** (on peut l'en
  restaurer), l'élément collé prend sa place. Une copie n'y va qu'une fois
  terminée. Sur un disque sans corbeille utilisable, l'élément n'est pas
  remplacé et un message l'indique.
- **Garder les deux** (**Entrée**) : l'élément collé prend le nom
  « nom (copie) », ou le premier nom libre.
- **Ignorer** : ces éléments ne sont pas collés ; les autres le sont.
- **Annuler** : rien n'est collé.

Un dossier n'est jamais fusionné avec celui du même nom : il le remplace
(l'ancien va à la corbeille) ou se colle à côté.

## Glisser-déposer

Glisser la sélection sur un dossier de la liste ou de l'arborescence la
**déplace** dedans (en vue « Détails », la saisir par son nom). Une
bulle indique ce qui va se passer ; **Échap** annule.

![Glisser-déposer](images/glisser-deposer.png)

- Un nœud replié de l'arborescence s'ouvre si on le survole un moment ; les
  listes défilent près de leurs bords.
- Un dossier ne peut pas être déplacé dans lui-même. Si le dossier affiché
  est déplacé, l'affichage le suit.
- Vers un autre disque : copie complète, puis suppression de l'original
  seulement si la copie a réussi. Dates et permissions sont conservées.
- Déposer sur la **Corbeille** de l'arborescence met à la corbeille ; déposer
  sur le [terminal](08-terminal.md) y écrit les chemins.

### Avec les autres applications

- **Vers Wasabi** : des fichiers glissés depuis une autre application sont
  déplacés dans le dossier survolé (sur le fond de la liste : dans le dossier
  affiché).
- **Depuis un archiveur** (Engrampa, File Roller) : les fichiers glissés hors
  de l'archive sont extraits dans le dossier survolé ; l'étiquette indique
  « Enregistrer dans … ». C'est l'archiveur qui extrait : si un fichier du même
  nom existe déjà, c'est lui qui demande s'il faut le remplacer. Le dossier est
  relu à plusieurs reprises pendant l'extraction. Impossible dans la corbeille.
- **Depuis Wasabi** : un glisser qui sort de la fenêtre continue vers les
  autres applications. Wasabi propose une copie, ou un déplacement avec
  **Maj** ; c'est l'autre application qui agit. Si elle demande ensuite à
  Wasabi de supprimer l'original, Wasabi refuse.

## Supprimer

- **Suppr** (*Supprimer (corbeille)*) : met à la corbeille du bureau, sans
  confirmation : l'élément se restaure depuis la corbeille.
- **Maj+Suppr** (*Supprimer définitivement*) : irréversible, après
  confirmation. **Entrée** ne suffit pas à confirmer : il faut cliquer.

![Confirmation de suppression définitive](images/confirmation-suppression.png)

Protections :

- la racine, le dossier personnel (et ses parents) et les points de montage ne
  peuvent être ni déplacés ni supprimés ;
- une suppression définitive supprime les liens sans toucher à leur cible et
  n'entre jamais dans un autre disque monté ;
- sur un disque sans corbeille utilisable, la mise à la corbeille est refusée
  (plutôt que de recopier l'élément dans la corbeille personnelle) : utiliser
  Maj+Suppr.

## Propriétés

*Fichier › Propriétés*, *Propriétés* au bas du menu contextuel, ou
**Alt+Entrée** : une fenêtre à part montre les propriétés de l'élément
choisi, ou du dossier affiché si rien n'est sélectionné (une seule à la
fois ; avec plusieurs éléments choisis, la commande est grisée). Elle ne
bloque pas la fenêtre principale.

- **Général** : icône et nom, type, emplacement, taille (en octets aussi)
  ou nombre d'éléments d'un dossier, cible d'un lien, dates de création, de
  modification et de dernière ouverture.
- **Droits** : propriétaire et groupe, puis une case par droit — lecture,
  écriture, exécution — pour le propriétaire, le groupe et les autres. Pour
  un dossier, la colonne s'appelle *Accès* : sans elle, on ne peut pas y
  entrer. La ligne *Droits* les résume comme `ls -l` et en octal
  (`rw-r--r-- (0644)`) ; les bits spéciaux (setuid, setgid, sticky) sont
  montrés et gardés tels quels.

| Général | Droits |
|---|---|
| ![Propriétés, onglet Général](images/proprietes-general.png) | ![Propriétés, onglet Droits](images/proprietes-droits.png) |

Rien ne change avant **OK** (appliquer et fermer) ou **Appliquer** (la
fenêtre reste ouverte et se relit) ; **Annuler** ou **Échap** ferment sans
rien changer. **Ctrl+Tab** passe d'un onglet à l'autre.

Ce qui peut changer suit les règles du système :

- les droits et le **groupe**, seulement par le propriétaire de l'élément,
  et vers l'un de ses propres groupes ;
- le **propriétaire**, seulement si Wasabi tourne en tant que root ;
- rien pour un lien symbolique (il n'a pas de droits propres : ouvrir les
  propriétés de sa cible) ni dans la corbeille.

La modification vise l'élément affiché : s'il a été remplacé entre-temps par
un autre du même nom, elle est refusée.

## Actions en cours

Copies, déplacements, suppressions, restaurations et vidage de la corbeille
s'exécutent en arrière-plan ; la fenêtre reste utilisable.

- **Fenêtre de progression** : elle apparaît si l'action dure plus d'une
  demi-seconde. *Masquer* ou la croix la ferment sans arrêter l'action ;
  *Annuler* l'arrête.
- **Barre d'état** : tant qu'une action est en cours, une icône en bas à
  droite en indique le nombre. Un clic liste les tâches avec leur
  progression, *Détails* (rouvre la fenêtre) et *Annuler*.
- **Annulation** : les éléments déjà traités le restent ; celui en cours de
  copie reste intact à sa place, et sa copie partielle est supprimée.
- Plusieurs actions s'exécutent en parallèle ; celles qui touchent aux mêmes
  dossiers attendent leur tour.
- Sur un même disque, un déplacement est instantané : la progression se voit
  surtout vers une clé USB ou un autre disque.
