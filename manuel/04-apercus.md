# 4. Aperçus

[← Sommaire](README.md) · [← Précédent](03-affichage.md) · [Suivant →](05-gerer-fichiers.md)

## Dans la zone d'informations

Sélectionner un fichier en montre un aperçu en haut de la zone
d'informations :

- **image** : sa miniature et ses dimensions ;
- **fichier texte** : son début, avec la coloration du code.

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
  comme dans la zone d'informations.

![Mode aperçu d'un fichier texte](images/mode-apercu-texte.png)

Ont un aperçu : les images (pas le SVG), les fichiers texte, et les fichiers
de type inconnu (sans extension, ou à extension non répertoriée) sauf
quelques extensions sûrement binaires (`.pdf`, `.so`, `.docx`…). Un binaire
non repéré s'annonce « pas du texte ».

Changer de dossier ou de sélection fait sortir du mode « aperçu », comme une
suppression.
