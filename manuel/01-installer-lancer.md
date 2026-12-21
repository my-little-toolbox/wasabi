# 1. Installer et lancer

[← Sommaire](README.md) · [Chapitre suivant →](02-fenetre-principale.md)

## Prérequis

- Linux (Wasabi ne fonctionne pas sous Windows ni macOS).
- **Rust 1.95 ou plus récent** pour le compiler : `rustup update stable`
  (installation : <https://rustup.rs>). La première compilation télécharge les
  dépendances : il faut une connexion internet.
- Sur une installation minimale de Debian ou Ubuntu, quelques paquets système :

  ```bash
  sudo apt install build-essential libxkbcommon-x11-0 libgl1 libegl1 libfontconfig1 xdg-utils
  ```

- Les dépôts **tartan** (thèmes) et **Cracotte** (rendu des documents
  `.crac`) à côté de celui de Wasabi : `../tartan` et `../cracotte`.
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

## Installer dans le menu des applications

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

Une AppImage est un fichier unique qui contient Wasabi et les thèmes tartan
(Chicago 95, CDE). Elle tourne sans rien installer ni compiler sur RHEL 9,
Debian 12, Ubuntu 22.04, Fedora et leurs versions suivantes :

```bash
chmod +x wasabi-0.49.0-linux-x86_64.AppImage
./wasabi-0.49.0-linux-x86_64.AppImage            # ou un double-clic dessus
./wasabi-0.49.0-linux-x86_64.AppImage /usr/share # ouvre un dossier précis
```

Sur un système sans FUSE (un conteneur, par exemple), ajouter
`--appimage-extract-and-run`. L'AppImage ne s'ajoute pas au menu des
applications et ne se met pas à jour toute seule. Des thèmes tartan
installés sur la machine l'emportent sur ceux qu'elle contient.

Pour la fabriquer depuis les sources, seul **Docker** est nécessaire (ni
Rust ni paquets système) ; `../tartan` et `../cracotte` doivent être à côté
du dépôt :

```bash
packaging/linux/appimage/package.sh
```

Le fichier est écrit dans `target/package/`.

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
