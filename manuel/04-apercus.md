# 4. Aperçus

[← Sommaire](README.md) · [← Précédent](03-affichage.md) · [Suivant →](05-gerer-fichiers.md)

## Dans la zone d'informations

Sélectionner un fichier en montre un aperçu en haut de la zone
d'informations :

- **image** : sa miniature et ses dimensions ;
- **fichier texte** : son début, avec la coloration du code et, dans un
  dépôt Git, ses changements depuis le dernier commit (voir
  [Changements Git](#changements-git)) ;
- **document Cracotte** (`.crac`) : son début, mis en page comme dans
  Cracotte (voir [Documents Cracotte](#documents-cracotte)).

![Aperçu d'un fichier Rust](images/apercu-texte.png)

Pour le texte :

- le code est coloré selon l'extension, le nom (`Makefile`…) ou la ligne `#!` ;
  les couleurs suivent le thème clair ou sombre ;
- le texte courant et le Markdown passent à la ligne, le code est coupé au
  bord ;
- le texte est reconnu à son contenu : un fichier sans extension convient, un
  binaire est ignoré ; images, sons, vidéos et archives ne sont pas lus ;
- seuls les 32 premiers Ko sont lus, en arrière-plan. **F5** force la
  relecture.

### Changements Git

Dans un dépôt Git, un fichier texte modifié depuis le dernier commit montre
ses changements comme GitHub ou GitLab, dans la zone d'informations comme en
mode « aperçu » :

- les **lignes ajoutées** ont un fond vert, les **lignes retirées** un fond
  rouge, à leur place (juste avant celles qui les remplacent), avec un filet
  de la même couleur au bord gauche ;
- dans une ligne modifiée, le **texte changé** est surligné plus fort, sur
  la ligne retirée comme sur la nouvelle (si les deux se ressemblent assez ;
  sinon, toute la ligne a changé) ;
- un fichier non suivi, ou ajouté depuis le dernier commit, est tout en vert ;
- la comparaison se fait avec le dernier commit (`HEAD`), changements
  indexés ou non, comme la colonne « Lignes Git » ; un fichier inchangé ou
  ignoré s'affiche normalement ;
- les deux versions sont comparées en entier jusqu'à 1 Mo chacune ; au-delà,
  ou pour un binaire, l'aperçu est le texte seul ;
- après un commit fait ailleurs (terminal…), l'aperçu suit au retour sur la
  fenêtre, ou avec **F5**.

## Mode « aperçu »

**Espace**, *Aperçu* au clic droit ou *Fichier › Aperçu* : le fichier
sélectionné occupe toute la zone de droite (zone d'informations, liste et
terminal). Un bandeau en haut donne le nom, le rang (« 1 / 6 »), les
dimensions et le zoom d'une image, avec les boutons précédent, suivant et
fermer.

![Mode aperçu d'une image](images/mode-apercu-image.png)

| Touche, geste | Action |
|---|---|
| → / ← | fichier suivant / précédent qui a un aperçu, en boucle |
| Échap ou Espace | sortir ; la liste montre le dernier fichier vu |
| Molette (image) | zoom autour du pointeur, jusqu'à 1600 % |
| Glisser (image) | déplacer une image plus grande que la zone |
| Double-clic (image) | taille réelle, ou retour à l'image ajustée |
| ↑ / ↓, Pg. préc. / Pg. suiv., Début / Fin (texte) | faire défiler |

- **Images** : ajustées à la zone sans jamais être agrandies (100 % = un pixel
  de l'image par pixel de l'écran), centrées. Autour d'une image qui ne
  remplit pas la zone, la vue des fichiers reste visible, floutée et
  assombrie. L'image entière est décodée en arrière-plan ; sa miniature
  s'affiche en attendant.
- **Textes** : le fichier entier, jusqu'à 256 Ko et 20 000 lignes, coloré
  comme dans la zone d'informations, avec ses
  [changements Git](#changements-git).

![Mode aperçu d'un fichier texte](images/mode-apercu-texte.png)

Ont un aperçu : les images (pas le SVG), les fichiers texte (dont les
documents Cracotte), et les fichiers
de type inconnu (sans extension, ou à extension non répertoriée) sauf
quelques extensions sûrement binaires (`.pdf`, `.so`, `.docx`…). Un binaire
non repéré s'annonce « pas du texte ».

Changer de dossier ou de sélection fait sortir du mode « aperçu », comme une
suppression.

## Documents Cracotte

Les documents de [Cracotte](https://github.com/my-little-toolbox/cracotte)
(prise de notes, fichiers `.crac`) s'affichent **mis en page**, avec le
moteur de rendu de Cracotte lui-même : titre du document, titres de
sections, listes à cocher et leur avancement, états À FAIRE / FAIT,
priorités, étiquettes, dates et liens, comme dans Cracotte.

| Zone d'informations | Mode « aperçu » |
|---|---|
| ![Aperçu d'un document Cracotte](images/apercu-cracotte.png) | ![Mode aperçu d'un document Cracotte](images/mode-apercu-cracotte.png) |

- Dans la zone d'informations, le début du document en plus petit, à lire
  seulement.
- En mode « aperçu » (**Espace**), le document entier, qui défile comme un
  texte (↑ / ↓, Pg. préc. / Pg. suiv., Début / Fin). Un clic sur un titre
  le replie ou le déplie (pour la lecture seulement : le fichier n'est pas
  modifié). Un clic sur un lien l'ouvre : une page web dans le navigateur,
  un fichier ou un autre document avec son application.
- Les couleurs sont celles du thème choisi, comme dans Cracotte avec le
  même thème (thèmes tartan, clair, sombre).
- **Wasabi ne modifie jamais un document Cracotte** : pour l'éditer, l'ouvrir
  (double-clic ou **Entrée**) dans Cracotte, application par défaut des
  `.crac` une fois installée.
- Un document de plus de 1 Mo s'affiche comme un texte (son début).

