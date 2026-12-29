# 0007. Les icônes du bureau

## Décision

Wasabi prend par défaut les icônes du thème choisi dans le bureau, pour s'y
intégrer. Le réglage *Préférences › Affichage › Icônes* revient à celles de Wasabi.

- **Seules les icônes qui ont un nom dans la norme freedesktop** viennent du
  bureau : dossiers, lieux, types de fichiers, une partie de la barre d'outils
  (`Icon::desktop_names`). Les autres (Git, PHP, Rust, Yarn, Makefile…) et toute
  icône absente du thème restent celles de Wasabi : l'interface n'a jamais de trou.
- **La barre d'outils change en bloc** (`Icon::TOOLBAR`) : s'il manque au thème une
  seule de ses huit icônes, toutes restent celles de Wasabi. Adwaita n'a pas les
  flèches sous leur nom ordinaire, et un mélange de styles s'y verrait trop.
- **Un thème sans icône de dossier est ignoré** : quand le thème du bureau est
  inconnu, `hicolor` ne donnerait que des icônes éparses.
- **L'icône d'un fichier vient de son nom seul** (type MIME de la base du système),
  sans lire son contenu : un dossier peut avoir des dizaines de milliers de fichiers,
  parfois sur un disque lent.
- **Un fil d'arrière-plan** cherche et décode (`theme/desktop_icons.rs`) ; l'icône de
  Wasabi est dessinée en attendant. Une image ne sert qu'une texture, quel que soit
  le nombre de fichiers qui la montrent.
- **Le thème est suivi sans relancer** : toutes les deux secondes, son nom et la date
  de son `index.theme` sont comparés. xfce-plus réécrit le sien sous le même nom.
- **Les dossiers illustrés restent ceux de Wasabi** : les images se glissent entre un
  dos et un rabat, que les thèmes ne séparent pas.

Les icônes d'un thème sont lues sur l'ordinateur de l'utilisateur, jamais copiées dans
le dépôt ni dans l'AppImage. Les captures du manuel se font donc avec celles de Wasabi,
et ne dépendent pas de l'ordinateur qui les produit.

## Pas fait

Lire le thème d'icônes de GNOME, réglé dans dconf ; prendre les icônes propres aux
dossiers « Téléchargements », « Images »…
