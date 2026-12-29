# 15. Fichiers de configuration

[← Sommaire](README.md) · [← Précédent](14-raccourcis.md) · [Suivant →](16-limites.md)

Tous ces fichiers sont du texte, modifiables à la main **Wasabi fermé**.
`$XDG_CONFIG_HOME` vaut `~/.config` par défaut.

| Fichier | Contenu |
|---|---|
| `$XDG_CONFIG_HOME/wasabi/preferences.conf` | préférences |
| `$XDG_CONFIG_HOME/wasabi/bookmarks.conf` | favoris |
| `$XDG_CONFIG_HOME/wasabi/folders.conf` | affichage des dossiers en lecture seule et de la corbeille |
| `.wasabicfg` dans chaque dossier | affichage de ce dossier |
| `$XDG_DATA_HOME/applications/wasabi.desktop` (`~/.local/share/applications`) | lanceur de l'AppImage, si elle est dans le menu des applications |
| `$XDG_CONFIG_HOME/mimeapps.list` | applications par défaut du bureau : Wasabi n'y change que celle des dossiers, à la demande |
| `$XDG_CONFIG_HOME/xfce4/helpers.rc` et `$XDG_DATA_HOME/xfce4/helpers/wasabi.desktop` | sous XFCE, l'explorateur choisi, à la demande |
| `~/.themes/xfce-plus/xfce-plus.theme` | couleurs du thème appliqué par xfce-plus, seulement lues |
| `$XDG_CACHE_HOME/thumbnails/` (`~/.cache/thumbnails`) | miniatures, partagées avec les autres applications |

## `preferences.conf`

Un réglage `clé=valeur` par ligne, écrit à chaque changement. Le supprimer
rétablit les réglages par défaut.

```ini
# Préférences de Wasabi
palette=chicago-95
icons=desktop
show_hidden=false
always_shown=.c64, .zshrc
full_tree=false
gitignore_declined=false
hide_bookmarks_bar=false
editor=nano
editor_in_terminal=true
check_updates=false
launcher_declined=false
integration.symfony=true
integration.cargo=true
integration.yarn=false
```

| Clé | Valeurs |
|---|---|
| `palette` | jeu de couleurs : son nom en minuscules, avec des tirets (`chicago-95`, `dusk-blue`, `the-60s-usa`) ; inconnu, il redevient `chicago-95`. `xfce-plus` suit le thème appliqué par xfce-plus ([Couleurs](12-couleurs.md#suivre-xfce-plus)). L'ancienne clé `theme` n'est plus lue |
| `icons` | `desktop` : [icônes du bureau](13-icones.md#icônes-du-bureau) ; `wasabi` : celles de Wasabi |
| `show_hidden` | fichiers cachés affichés |
| `always_shown` | noms des fichiers et dossiers cachés toujours affichés, séparés par des virgules (vide par défaut) |
| `full_tree` | arborescence à partir de `/` |
| `gitignore_declined` | ne plus proposer d'ajouter `.wasabicfg` au `.gitignore` global |
| `hide_bookmarks_bar` | barre des favoris masquée |
| `editor` | commande de l'éditeur de texte, options comprises (`nano` par défaut) |
| `editor_in_terminal` | l'éditeur s'ouvre dans le terminal intégré, en plein écran |
| `check_updates` | rechercher une version plus récente au démarrage (case de *? › À propos*) |
| `launcher_declined` | ne plus proposer d'ajouter l'AppImage au menu des applications |
| `integration.<id>` | intégration active (`symfony`, `cargo`, `yarn`) |

## `.wasabicfg`

Fichier caché écrit dans chaque dossier dont l'affichage a été réglé (voir
[Affichage des dossiers](03-affichage.md#affichage-retenu-pour-chaque-dossier)).
Seul ce qui diffère des valeurs par défaut est écrit ; les lignes inconnues
sont conservées.

```ini
# Affichage de ce dossier dans Wasabi
view=details
sort_column=modified
sort_ascending=false
width_name=320
```

| Clé | Valeurs |
|---|---|
| `view` | `icons` ou `details` |
| `icon_size` | `small`, `medium`, `large`, `extra-large` |
| `sort_column` | `name`, `size`, `type`, `modified` |
| `sort_ascending` | `true` ou `false` |
| `width_name`, `width_size`, `width_git_lines`, `width_type`, `width_modified` | largeur des colonnes, en points (30 à 2000) |

## `folders.conf`

Même contenu que `.wasabicfg`, pour les dossiers où l'on ne peut pas écrire
(et la corbeille) : une section par dossier, chemin échappé comme dans une
URI.

## `bookmarks.conf`

Un élément par ligne, décalé d'une tabulation par niveau ; champs séparés par
des tabulations (→ ci-dessous). Les trois racines sont `toolbar` (barre des
favoris), `menu` (menu des favoris) et `other` (autres favoris).

```text
# Favoris de Wasabi
toolbar
→bookmark→1→Documents→/home/alice/Documents
→folder→3→Projets
→→bookmark→4→Outil Rust→/home/alice/Projets/outil-rust
menu
→bookmark→6→Téléchargements→/home/alice/Téléchargements
other
recent→3
last→3
```

- `folder` numéro nom ; `bookmark` numéro nom chemin (absolu) ;
- `recent` et `last` : dossiers récemment choisis dans la fenêtre « Nouveau
  favori » ;
- `\\`, `\t`, `\n` et `\xHH` échappent les caractères spéciaux ;
- une ligne invalide est ignorée.
