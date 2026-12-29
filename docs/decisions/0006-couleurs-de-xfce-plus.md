# 0006. Les couleurs de xfce-plus

## Décision

Le jeu de couleurs « xfce-plus » suit le thème de Windows 95/98 que xfce-plus
applique à XFCE. egui ne lit pas les thèmes GTK : Wasabi lit donc les couleurs
elles-mêmes, dans `~/.themes/xfce-plus/xfce-plus.theme` (`fs/xfce_plus.rs`).

- **Le contrat entre les deux projets est ce fichier** : section
  `[Control Panel\Colors]` des fichiers `.theme` de Windows, réécrite par
  xfce-plus à chaque thème appliqué. Wasabi ne fait que le lire, et ne dépend pas
  de xfce-plus.
- **Neuf couleurs** en sont prises, celles d'une `Palette` ; `theme/skin.rs` déduit
  les autres comme pour chaque jeu, arêtes éclairées et ombrées comprises.
- **Un texte trop peu lisible devient noir ou blanc** : certains thèmes d'origine
  n'atteignent pas le contraste exigé des autres jeux.
- **Le fichier est relu chaque seconde** par un fil d'arrière-plan
  (`app/desktop_colors.rs`) : il fait moins d'un kilo-octet, et xfce-plus remplace
  son dossier entier, ce qui perdrait une surveillance posée dessus. Absent ou
  incomplet, les dernières couleurs restent.
- **Il n'est proposé que si xfce-plus est détecté**, c'est-à-dire si ce fichier a
  été lu. Choisi puis introuvable au lancement suivant, il donne les couleurs de
  « Chicago 95 » ; le choix est gardé et reprend effet si le fichier revient.

Écarté : lire le CSS du thème GTK, généré et sans noms stables ; suivre n'importe
quel thème GTK, dont les couleurs ne suffisent pas à cette allure.

## Pas fait

Vérifier que XFCE utilise encore le thème de xfce-plus : si on en choisit un autre
dans les réglages de XFCE, Wasabi garde les dernières couleurs de xfce-plus.
