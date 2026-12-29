# 1. Installer et lancer

[← Sommaire](README.md) · [Chapitre suivant →](02-fenetre-principale.md)

Wasabi ne fonctionne que sous Linux. Le plus simple est de télécharger
l'[AppImage](#appimage--un-seul-fichier-sans-installation), qui se met à jour
depuis Wasabi ; on peut aussi le compiler.

## Prérequis pour compiler

- **Rust 1.95 ou plus récent** pour le compiler : `rustup update stable`
  (installation : <https://rustup.rs>). La première compilation télécharge les
  dépendances : il faut une connexion internet.
- Sur une installation minimale de Debian ou Ubuntu, quelques paquets système :

  ```bash
  sudo apt install build-essential libxkbcommon-x11-0 libgl1 libegl1 libfontconfig1 xdg-utils
  ```

- Facultatif : `git` (2.26 ou plus) pour l'[état Git](10-git.md), la CLI
  `symfony` pour les [boutons Symfony](09-outils-developpement.md#projets-php--serveur-et-proxy-symfony),
  `cargo` et `make` pour les autres outils de développement.

## Lancer depuis les sources

Dans le dossier du dépôt :

```bash
cargo run                      # ouvre votre dossier personnel
cargo run -- /usr/share        # ouvre un dossier précis
cargo run --release            # version optimisée (plus rapide)
```

## Installer depuis les sources

Le script `packaging/linux/install.sh` compile la version optimisée puis
installe le programme, son lanceur (`wasabi.desktop`), son icône et ses
métadonnées AppStream. Wasabi apparaît alors dans le menu des applications.

```bash
packaging/linux/install.sh                  # dans ~/.local, sans sudo
packaging/linux/install.sh --uninstall      # désinstalle
```

Pour tous les utilisateurs, compiler d'abord sans `sudo`, puis installer dans
`/usr/local` :

```bash
cargo build --release --locked
sudo packaging/linux/install.sh             # implique --no-build
```

L'AppImage n'a pas besoin de ce script : elle
[s'ajoute elle-même au menu](#dans-le-menu-des-applications).

Autres options : `--prefix /un/dossier`, `--no-build` ; la variable `DESTDIR`
est respectée. Le lanceur contient le chemin complet du programme :
`~/.local/bin` n'a pas besoin d'être dans le `PATH`. La désinstallation laisse
les préférences (`~/.config/wasabi`) et les miniatures.

Wasabi est proposé pour ouvrir les dossiers, sans devenir le gestionnaire de
fichiers par défaut. Pour qu'il le devienne :

```bash
xdg-mime default wasabi.desktop inode/directory
```

## AppImage : un seul fichier, sans installation

Une AppImage est un fichier unique qui contient Wasabi, à télécharger sur la
[page des versions](https://github.com/my-little-toolbox/wasabi/releases). Elle tourne sans rien installer ni compiler sur RHEL 9,
Debian 12, Ubuntu 22.04, Fedora et leurs versions suivantes :

```bash
chmod +x wasabi-0.55.0-linux-x86_64.AppImage
./wasabi-0.55.0-linux-x86_64.AppImage            # ou un double-clic dessus
./wasabi-0.55.0-linux-x86_64.AppImage /usr/share # ouvre un dossier précis
```

Sur un système sans FUSE (un conteneur, par exemple), ajouter
`--appimage-extract-and-run`.

Pour la fabriquer depuis les sources, seul **Docker** est nécessaire (ni
Rust ni paquets système) :

```bash
packaging/linux/appimage/package.sh
```

Le fichier est écrit dans `target/package/`.

### Dans le menu des applications

Au premier lancement, l'AppImage propose de s'ajouter au menu des applications.
La ranger d'abord à sa place définitive (`~/Applications`, par exemple).

![Ajouter Wasabi au menu des applications](images/menu-applications.png)

- **Ajouter** installe son lanceur et son icône, pour votre compte seulement et
  sans `sudo`. **Ouvrir les dossiers avec Wasabi** (décochée) en fait aussi
  l'explorateur par défaut du bureau, y compris dans les *Applications par
  défaut* de XFCE. Les icônes du bureau et « Afficher dans le dossier » d'un
  navigateur peuvent continuer d'ouvrir l'explorateur d'origine (voir
  [Limites](16-limites.md)).
- **Non merci** ne repose plus la question. **Échap** la remet au prochain
  lancement.

Si le menu a déjà un lanceur pour Wasabi, installé par `install.sh` ou modifié à
la main, la boîte le dit et propose de le **remplacer**. Le programme installé par
`install.sh` (`~/.local/bin/wasabi`) n'est pas touché.

Une [mise à jour](#mettre-à-jour) ne change rien au menu. Si l'AppImage est
déplacée ou renommée, la lancer une fois de sa nouvelle place corrige le lanceur.
Lancer une seconde AppImage ne change pas le menu tant que la première existe.

Tout se change dans
[*Préférences › Système*](11-preferences.md#système). Avant de supprimer
l'AppImage, y décocher **Wasabi dans le menu des applications** retire son lanceur
et son icône.

## Mettre à jour

*? › À propos* montre la version de Wasabi. **Rechercher une mise à jour**
demande à GitHub la dernière version publiée. S'il y en a une plus récente :

1. **Voir ses nouveautés** ouvre sa page dans le navigateur ;
2. **Mettre à jour** la télécharge et la vérifie, puis remplace le fichier
   `.AppImage`, à la même place et sous le même nom. *Annuler* ou une erreur
   laissent l'ancien fichier intact. La boîte peut être fermée pendant le
   téléchargement : elle revient à la fin ;
3. **Relancer Wasabi** ferme la fenêtre et ouvre la nouvelle version sur le
   même dossier. Sans cela, elle servira au prochain démarrage. La relance
   est refusée tant qu'une copie est en cours ou qu'un programme tourne dans
   un terminal.

**Rechercher au démarrage de Wasabi** (décochée par défaut) fait la recherche à
chaque lancement ; la boîte ne s'ouvre que s'il y a une version plus récente.
Sans cette case ni un clic, Wasabi ne contacte jamais GitHub.

Seule une AppImage se remplace ainsi. Un Wasabi compilé, ou installé par
`install.sh`, se met à jour comme il a été installé (`git pull`, puis
`install.sh`). Le dossier de l'AppImage doit être accessible en écriture.

Une version suivie de `-dev` (`0.55.0-dev+314c2c0`) a été compilée depuis les
sources avant la publication de ce numéro.

## Session X11 ou Wayland

Wasabi passe par X11 (XWayland sur une session Wayland), ce qui permet le
glisser-déposer avec les autres applications. Sans serveur X, il démarre en
Wayland natif, sans glisser-déposer avec l'extérieur.

## Plusieurs fenêtres

*Fichier › Nouvelle fenêtre*, **Ctrl+N** ou *Nouvelle fenêtre* au clic droit
dans une zone vide de la liste ouvre une autre fenêtre de Wasabi sur le
dossier affiché. Chaque fenêtre est indépendante : fermer l'une laisse les
autres ouvertes.

## Quitter

*Fichier › Fermer* ou **Ctrl+Q**. La fenêtre refuse de se fermer tant qu'une
copie, un déplacement ou une suppression est en cours (voir
[Actions en cours](05-gerer-fichiers.md#actions-en-cours)).
