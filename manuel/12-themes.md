# 12. Thèmes

[← Sommaire](README.md) · [← Précédent](11-preferences.md) · [Suivant →](13-icones.md)

Le thème se choisit dans *Préférences › Thème* (voir
[Préférences](11-preferences.md)).

## Thèmes intégrés

### Automatique (par défaut)

Clair ou sombre comme le bureau. Le choix vient du portail XDG
(`org.freedesktop.appearance color-scheme`) et suit ses changements en
direct. Sans portail, Wasabi consulte au lancement `GTK_THEME`, les réglages
de GNOME puis ceux de KDE ; à défaut : clair.

### Clair et Sombre

Le style de base d'egui ; la zone d'informations montre un ciel de jour ou de
nuit.

| Clair | Sombre |
|---|---|
| ![Thème clair](images/fenetre-principale.png) | ![Thème sombre](images/theme-sombre.png) |

![Thème sombre avec le terminal](images/theme-sombre-terminal.png)

## Thèmes tartan

Les autres thèmes sont des feuilles de style **communes à Wasabi et à
Cracotte** (prise de notes) : le projet *tartan*. Une modification se
voit dans les deux applications ; chacune garde son propre choix de thème.
Ils s'installent avec tartan (`install.sh` du dépôt tartan, dans
`~/.local/share/tartan/`). Sans eux, seuls Automatique, Clair et Sombre sont
proposés.

Un thème tartan est une **famille** (la forme : reliefs, marges, rendu des
boîtes de dialogue) et une **variante** (les couleurs) : *Chicago 95*,
*CDE Classic*, *CDE Emacs*. Les thèmes dont les boutons ont un relief
passent Wasabi en disposition compacte, comme ci-dessous.

### Chicago 95

Gris, reliefs, pointillés et angles droits, à la manière de Windows 95 / 98.

![Thème Chicago 95](images/theme-chicago95.png)

Il apporte :

- des menus, listes déroulantes et boutons en relief, sans ombre, l'élément
  survolé en blanc sur bleu ;

  ![Menu en Chicago 95](images/chicago95-menu.png)

- les **barres de défilement de Windows 95** : fond tramé, curseur en relief,
  bouton fléché à chaque bout (un clic : une ligne ; sur le fond : une page ;
  maintenu : en rafale) ;

  ![Barres de défilement en relief](images/chicago95-defilement.png)

- des **boîtes de dialogue dans des fenêtres à part** (nouveau dossier,
  confirmations, erreurs, À propos), à la taille de leur contenu, ni
  redimensionnables ni réductibles, centrées sur la fenêtre principale, qui
  reste bloquée tant qu'elles sont ouvertes ;

  ![Boîte de dialogue en Chicago 95](images/chicago95-nouveau-dossier.png)

- des **infobulles de Windows 98** : jaune pâle, texte et contour noirs,
  angles droits, sans ombre ;

  ![Infobulle en Chicago 95](images/chicago95-infobulle.png)

- des onglets de Windows 98 dans les [préférences](11-preferences.md) ;
- des cases à cocher et boutons radio façon Windows 98.

### CDE Classic et CDE Emacs

L'habillage de CDE (Common Desktop Environment), celui de Cracotte :
reliefs de deux points, barre de menus et menus bleu canard (l'entrée
choisie s'enfonce et s'assombrit), flèches en triangles en relief, boutons
de la barre d'outils en relief, boîtes de dialogue dans la fenêtre.
*CDE Classic* et *CDE Emacs* ont le même habillage, sable et bleu canard ;
ils ne diffèrent que par les couleurs des documents de Cracotte.

![Thème CDE Classic](images/theme-cde.png)

## Écrire un thème

Un thème tartan est un fichier `.css` dans
`~/.local/share/tartan/<famille>/` (ou sous `$XDG_DATA_HOME`) ; les thèmes
installés pour tout le système sont dans `/usr/local/share/tartan/` et
`/usr/share/tartan/`. Le plus simple est une **variante** d'une famille
existante : elle importe sa forme (`@import "style.css";`) et ne change que
des couleurs. Son identifiant est `famille/nom-du-fichier`. Après une
modification : *Préférences › Thème › Recharger les thèmes*.

### Exemple : Océan

Le dépôt fournit une variante d'exemple commentée, en relief sur fond
sombre :
[`packaging/linux/themes/chicago/ocean.css`](../packaging/linux/themes/chicago/ocean.css).

```bash
mkdir -p ~/.local/share/tartan/chicago
cp packaging/linux/themes/chicago/ocean.css ~/.local/share/tartan/chicago/
```

![Thème Océan](images/theme-ocean.png)

Son début :

```css
@import "style.css";
@variant "Océan";

:root {
  --face: #1b2a38;
  --field: #0f1a24;
  --text: #e0ecf5;
  --selection: #2f6f9f;
}
```

### Ce que lit Wasabi

Une feuille décrit des **composants** (`menu`, `button`, `field`…) :
couleurs, reliefs (`bevel`), marges (`padding`), taille du texte, rendu des
boîtes de dialogue. Le format complet est décrit dans le README de tartan.
Wasabi en lit :

| Composant | Rôle |
|---|---|
| `window` | texte (`color`), taille du texte (`font-size`) ; `:disabled`, texte secondaire |
| `panel`, `field` | fond des panneaux ; fond des listes et des champs, relief des champs |
| `list-item:selected` | sélection et texte posé dessus |
| `button`, `:hover`, `:active` | boutons, relief et marges ; un relief passe Wasabi en disposition compacte |
| `dialog-button` | marges des boutons des boîtes de dialogue |
| `toolbar-button`, `:hover`, `:active` | fond et relief des boutons de la barre d'outils (au repos, survolés, enfoncés) ; `padding` : marges en haut et en bas, entre le relief et le contenu |
| `menu-bar`, `menu-bar-item:open` | barre de menus : fond, texte, relief ; menu ouvert |
| `menu`, `menu-item`, `menu-item:hover`, `menu-separator` | menus (fond, texte, relief, marges), entrée survolée (fond, texte, relief), séparateurs |
| `menu-arrow` | flèche de sous-menu (`arrow-shape: relief` : triangle de Motif) ; sans elle, celle d'egui |
| `status-bar`, `progress`, `tab` | cadres de la barre d'état, barre de progression (`color` : les blocs), onglets |
| `tooltip` | infobulles : fond, texte, contour, marges |
| `scrollbar` (`:active`), `scrollbar-thumb`, `scrollbar-arrow` (`:active`) | barres de défilement des thèmes en relief ; `arrow-shape` : `glyph` (bouton de Windows 95) ou `relief` (triangle de Motif) |
| `wasabi-terminal`, `:selected` | terminal : fond et texte, sélection ; variables `--ansi-0` à `--ansi-15` (couleurs ANSI) et `--terminal-cursor` |
| `modal`, `modal-message`, `modal-confirm`, `modal-prompt` | rendu des boîtes de dialogue : `mode: web` (dans la fenêtre) ou `system` (fenêtre à part) |
| `wasabi-modal-about`, `-error`, `-delete`, `-delete-branch`, `-empty-trash`, `-gitignore`, `-new-folder` | rendu d'une boîte en particulier |

Un thème dont le fond des panneaux est sombre part du style sombre d'egui
et montre le ciel de nuit dans la zone d'informations.

### Règles

- Une valeur invalide est signalée puis ignorée.
- Si le thème enregistré dans les préférences disparaît, Wasabi revient au
  mode automatique.
- Les anciens thèmes (`~/.config/wasabi/themes/<id>/theme.conf`) ne sont
  plus lus : Wasabi les signale au démarrage, sans y toucher. Pour en
  garder un, l'écrire en variante tartan, comme l'exemple Océan.
- Un thème ne remplace plus les icônes de Wasabi.
