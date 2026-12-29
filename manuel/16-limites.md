# 16. Limites connues

[← Sommaire](README.md) · [← Précédent](15-fichiers-configuration.md)

Ce que Wasabi ne fait pas encore, ou fait avec des restrictions. La liste
complète et à jour est à la fin du [README du dépôt](../README.md#limites-actuelles).

## Fichiers

- Pas encore d'annulation (**Ctrl+Z**), même d'un renommage. Le
  glisser-déposer dans Wasabi déplace toujours (pas de copie avec Ctrl).
- Coller ne fusionne pas deux dossiers du même nom : l'un remplace l'autre
  (qui va à la corbeille), ou les deux sont gardés.
- Le presse-papiers des fichiers est celui d'X11 : des fichiers copiés dans
  Wasabi ne se collent plus ailleurs une fois Wasabi fermé. Au-delà de
  quelques dizaines de milliers de fichiers, les autres applications ne
  peuvent pas les lire.
- Pas d'actualisation automatique : **F5** après un changement fait par un
  autre programme (sauf depuis le terminal intégré).
- Pas de vitesse ni de temps restant estimé pendant une action.
- *Propriétés* : un seul élément à la fois, sans taille totale d'un
  dossier (seulement son nombre d'éléments) ni application des droits à
  son contenu. Les noms d'utilisateurs et de groupes viennent de
  `/etc/passwd` et `/etc/group` : un compte d'annuaire (LDAP…) apparaît
  par son numéro.
- Le type affiché est déduit de l'extension et des permissions (« Ouvrir
  avec » et les icônes du bureau utilisent, eux, la base MIME du système).

## Corbeille et favoris

- Seule la corbeille personnelle est affichée et vidée ; pas celles des
  autres disques. Pas de colonne « Emplacement d'origine » en vue « Détails ».
- Favoris : pas d'interface d'édition (ordre, renommage des dossiers,
  glisser-déposer dans la barre).

## Affichage

- Changements Git dans l'aperçu : toujours par rapport au dernier commit
  (pas à l'index seul) ; un fichier renommé paraît tout nouveau ; pas plus
  de 1 Mo par version ; la zone d'informations montre le début du fichier,
  pas forcément ses changements.
- Miniatures : pas de SVG, GIF animés figés, fichiers de plus de 100 Mo
  ignorés.
- Icônes du bureau : le thème choisi dans GNOME n'est pas détecté, et les icônes XPM
  ne sont pas lues ; celles de Wasabi les remplacent.
- La taille de la fenêtre et la largeur de l'arborescence ne sont pas
  conservées.
- Une police à chasse fixe d'egui pour le terminal, sans gras ni italique ;
  les caractères absents de la police d'egui (japonais, arabe…) viennent des
  polices du système, il faut en avoir une qui les couvre
  (`fonts-noto-cjk`…). Emoji monochromes.
- Une seule allure ; ni la police ni la taille du texte ne se règlent, et on
  ne peut pas ajouter ses propres couleurs. Celles du bureau ne sont suivies
  que si elles viennent de [xfce-plus](12-couleurs.md#suivre-xfce-plus).

## Aide

- Pas d'impression ni de copie d'une page ; les mots trouvés par la
  recherche ne sont pas surlignés dans la page.
- Captures faites avec les couleurs « Chicago 95 », quelles que soient celles
  choisies.
- Seul le Markdown utilisé par le manuel est rendu (titres, listes,
  tableaux, code, citations, images, liens) ; un lien vers un fichier du
  dépôt hors du manuel s'affiche comme du texte.

## Outils

- Terminal : onglets dans le panneau seulement (pas de terminaux côte à
  côte, pas de déplacement d'un onglet) ; pas de collage du bouton du milieu
  (sélection primaire de X11).
- Makefile : cibles lues dans le texte (pas d'`include` ni de cibles
  calculées).
- `cargo run` sans options ; pas de bouton d'arrêt (Ctrl+C dans le
  terminal).
- Symfony : pas d'options (port…) ; l'état est déduit du texte de la CLI.
- Yarn : seulement `yarn build` et `yarn watch`, sans options ; leur sortie
  n'est montrée qu'en cas d'échec (dernières lignes). Une surveillance lancée
  hors de Wasabi n'est pas vue par le bouton.
- L'environnement du shell (pour `yarn` et `symfony`) est lu une seule fois ;
  un shell qui met plus de 15 secondes à démarrer est ignoré.

## Système

- Linux seulement. Rendu par X11 (XWayland sous Wayland) : un peu flou en
  mise à l'échelle fractionnaire.
- Glisser-déposer avec l'extérieur : fichiers seulement, et l'extraction
  depuis un archiveur. Le contenu d'un glisser qui n'est pas un fichier
  (texte, image d'une page web) est refusé.
- Plusieurs Wasabi ouverts partagent les mêmes préférences et favoris : le
  dernier qui enregistre l'emporte.
- AppImage : pas de distribution sans glibc (Alpine). Déplacée, elle disparaît
  du menu des applications jusqu'à ce qu'on la relance.
- Explorateur par défaut : les icônes du bureau et « Afficher dans le dossier »
  des navigateurs s'adressent directement à l'explorateur du bureau (Thunar sous
  XFCE), pas à Wasabi. Sous XFCE, le chemin de l'AppImage ne peut contenir ni
  `;`, ni `%`, ni guillemet.
