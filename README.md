# Wasabi

Wasabi est un explorateur de fichiers pour Linux, avec la disposition et l'allure de celui de Windows 98, écrit en Rust avec egui (eframe 0.37).

Le **[manuel de l'utilisateur](manuel/README.md)** décrit toutes les
fonctionnalités, avec des captures d'écran. Il est aussi intégré au
programme : **F1** ou *? › Rubriques d'aide* l'ouvre dans une fenêtre d'aide.

## Lancer

```bash
cargo run                      # ouvre votre dossier personnel
cargo run -- /usr/share        # ouvre un dossier précis
cargo run --release            # version optimisée
cargo test                     # tests unitaires
```

Il faut **Rust 1.95 ou plus récent**. Avec rustup : `rustup update stable`
(installation : https://rustup.rs). Le premier `cargo run` télécharge les
dépendances, il faut donc une connexion internet.

L'aperçu des documents de Cracotte (`.crac`) utilise le moteur de rendu de
**Cracotte** : cargo le télécharge depuis GitHub, à un commit fixé (seule sa
bibliothèque est compilée, sans eframe). Pour compiler avec le dépôt voisin
`../cracotte` : `cargo run --config 'paths=["../cracotte"]'`
([décision 0002](docs/decisions/0002-dependances.md)).

### Paquets système

Un bureau Linux courant les possède déjà. Sur une installation minimale
(Debian / Ubuntu) :

```bash
sudo apt install build-essential libxkbcommon-x11-0 libgl1 libegl1 libfontconfig1 xdg-utils
```

## Installer

Le script `packaging/linux/install.sh` compile la version optimisée puis
installe le programme, son lanceur (`wasabi.desktop`), son icône et ses
métadonnées AppStream aux emplacements freedesktop. Wasabi apparaît alors dans
le menu des applications.

```bash
packaging/linux/install.sh                  # dans ~/.local, sans sudo
packaging/linux/install.sh --uninstall      # retire ces quatre fichiers
```

Pour tous les utilisateurs, compiler d'abord sans `sudo` (sinon `target/`
appartiendrait à root), puis installer dans `/usr/local` :

```bash
cargo build --release --locked
sudo packaging/linux/install.sh             # implique --no-build
```

Autres options : `--prefix /un/dossier`, `--no-build` ; la variable `DESTDIR`
est respectée (créateurs de paquets). Le lanceur contient le chemin complet du
programme : `~/.local/bin` n'a pas besoin d'être dans le `PATH`.

Le lanceur déclare savoir ouvrir les dossiers (`inode/directory`) : Wasabi est
proposé dans « Ouvrir avec », mais le gestionnaire de fichiers par défaut ne
change pas. Pour en faire le défaut :
`xdg-mime default wasabi.desktop inode/directory`.

Après `--uninstall`, les préférences (`~/.config`) et les miniatures restent.

## AppImage

```bash
packaging/linux/appimage/package.sh
```

Fabrique `target/package/wasabi-<version>-linux-<arch>.AppImage`, un seul
fichier qui tourne sans installation sur RHEL 9, Debian 12, Ubuntu 22.04,
Fedora et leurs versions suivantes. Seul Docker est nécessaire. Les versions
publiées sont sur la
[page des versions](https://github.com/my-little-toolbox/wasabi/releases).
Procédé repris de Kernal Studio :

- compilation dans un conteneur **AlmaLinux 9** (glibc 2.34, la plus ancienne
  des cibles), Rust des paquets signés de la distribution ; cache dans
  `target/appimage` ;
- runtime AppImage **statique** (`AppImage/type2-runtime`, version et SHA-256
  fixés) : pas besoin de libfuse2 ; ni linuxdeploy ni appimagetool, le
  script range le dossier et ajoute une image squashfs au runtime ;
- bibliothèques chargées par winit (libxkbcommon-x11, libXcursor, libXi…)
  livrées **en secours** : `AppRun` ne les ajoute à `LD_LIBRARY_PATH` que si
  le système en manque ; pilotes OpenGL, libX11 et libxcb toujours ceux du
  système ;
- lanceur seulement à la racine, pour que Wasabi ne se propose pas lui-même dans « Ouvrir avec » ;
- « Nouvelle fenêtre » relance le fichier `.AppImage` (`$APPIMAGE`), pas le
  programme du montage temporaire, qui disparaît avec la première fenêtre.

Pour la lancer : `chmod +x`, puis l'ouvrir ; sans FUSE (conteneur), ajouter
`--appimage-extract-and-run`.

Au premier lancement, elle propose de s'ajouter au menu des applications
(lanceur, icône, métadonnées, comme `install.sh`, dans `~/.local/share`) et de
devenir l'explorateur par défaut ; ensuite, Préférences › Système. Elle corrige
son lanceur si elle a été déplacée. Détails :
[décision 0005](docs/decisions/0005-menu-des-applications.md).

## Mise à jour

*? › À propos* recherche la dernière version publiée sur GitHub, à la demande
ou au démarrage (case décochée par défaut), télécharge son AppImage, vérifie
sa somme SHA-256 et remplace le fichier, puis propose de relancer Wasabi.
Seule une AppImage se remplace ainsi. Détails :
[décision 0001](docs/decisions/0001-versions-et-publications.md).

## Fonctionnalités

- Arborescence à gauche (chargée à la demande, cases [+]/[-]). Par défaut,
  elle part du dossier personnel (racine « Dossier personnel », icône de
  maison) et masque les dossiers du système ; « Arborescence complète »
  (Préférences) la fait partir de `/` (« Poste de travail »). Les branches ouvertes
  sont conservées d'un mode à l'autre. Hors du dossier personnel, aucun nœud
  n'est mis en évidence en mode « dossier personnel »
- Fichiers à droite, avec la zone d'informations sur la sélection (grande
  icône à défaut d'aperçu, ciel nuageux en haut à gauche comme sous Windows 98)
- Miniatures des images dans la liste et aperçu dans la zone d'information
  (PNG, JPEG, GIF, BMP, WebP, ICO, TIFF), calculées en arrière-plan
- Documents de Cracotte (`.crac`) mis en page par le rendu de Cracotte, en
  lecture seule (zone d'information et mode « aperçu »)
- Mode « aperçu » (Espace) : l'image ou le texte sélectionné occupe toute la
  zone de droite ; ← et → passent au fichier suivant (voir ci-dessous)
- Dossiers illustrés comme sous Windows XP : couverture ou mosaïque (voir ci-dessous)
- Quatre tailles d'icônes (32, 64, 128, 256) et une vue « Détails » (tri par
  colonne, colonnes redimensionnables en glissant le bord droit de leur
  en-tête), retenues pour chaque dossier. Le bouton « Affichage » de la barre
  d'outils les fait défiler ; sa flèche ▾ ouvre la liste pour choisir en un clic
- Nouvelle fenêtre (Ctrl+N, *Fichier › Nouvelle fenêtre*, clic droit dans
  une zone vide) : une autre instance de Wasabi, ouverte sur le dossier affiché
- Propriétés d'un élément (Alt+Entrée, *Fichier › Propriétés*, clic droit) :
  type, taille, dates, et modification des droits, du groupe et (en root)
  du propriétaire (voir ci-dessous)
- Précédent / Suivant / Parent, barre d'adresse (`~` et chemins relatifs
  acceptés) avec autocomplétion (voir ci-dessous)
- Sélection multiple, copie et déplacement par copier / couper / coller
  (presse-papiers du bureau : avec les autres gestionnaires de fichiers),
  déplacement par glisser-déposer, y compris avec les autres applications
  (voir ci-dessous) ; noms déjà pris : remplacer (l'ancien à la corbeille),
  garder les deux ou ignorer
- Nouveau dossier, renommage (F2) d'un élément ou en masse d'une sélection
  (remplacer, ajouter, numéroter, casse, avec aperçu), mise à la corbeille et
  suppression définitive
- Corbeille dans l'arborescence, au même niveau que la racine (aussi : Aller à
  › Corbeille) : contenu affiché comme un dossier, restauration, vidage (voir
  ci-dessous)
- Ouverture des fichiers avec l'application par défaut (`xdg-open`), ou avec
  une autre au choix : « Ouvrir avec » du clic droit (voir ci-dessous)
- Double-clic sur un programme (exécutable, binaire ELF ou script `#!`) :
  lancé à part, depuis son dossier, sans shell ni terminal (sortie perdue) ;
  jamais depuis la corbeille, et un fichier exécutable d'un autre genre (clé
  FAT) s'ouvre normalement (`opener::is_program`, `opener::run_program`)
- État Git dans la barre d'état et sur le fichier sélectionné ; un clic sur
  la branche pour changer de branche ou en supprimer une (voir ci-dessous)
- Terminaux intégrés sous la liste des fichiers (ou en plein écran sur toute la
  zone de droite), un onglet chacun ; le terminal actif suit le dossier affiché ;
  y déposer des fichiers écrit leurs chemins (voir ci-dessous)
- Bouton « Éditeur » (Ctrl+E, Fichier › Ouvrir avec l'éditeur, clic droit
  sur un fichier) : l'éditeur de texte de l'utilisateur (`nano` par défaut)
  sur la sélection, depuis le dossier affiché ; dans le terminal en plein
  écran pour un éditeur en ligne de commande (voir ci-dessous)
- Bouton « Makefile » dans la barre d'outils quand le dossier en a un : liste
  des cibles, celle choisie se lance dans le terminal (voir ci-dessous)
- Projets PHP : boutons « Serveur » et « Proxy » au bout de la barre d'outils,
  pour lancer ou arrêter le serveur web et le proxy de la CLI Symfony (voir
  ci-dessous)
- Projets Rust : bouton « Lancer » tout au bout de la barre d'outils, qui
  tape `cargo run` dans le terminal (voir ci-dessous)
- Projets Yarn (expérimental, désactivé par défaut) : bouton « Compiler » à
  droite de la barre d'outils, qui lance `yarn build`, ou `yarn watch` et
  l'arrête, au choix (voir ci-dessous)
- Favoris comme dans Firefox : barre des favoris, dossiers et sous-dossiers,
  ajout par l'étoile de la barre d'adresse (voir ci-dessous)
- Barre de menus, barre d'état, fichiers cachés, dont certains toujours
  affichés au choix (`.c64, .zshrc`)
- Un menu trop haut pour la fenêtre (cibles d'un Makefile, « Ouvrir avec »,
  dossier de favoris…) reste sous son bouton s'il a au moins la moitié de la
  fenêtre en dessous, sinon prend toute la hauteur ; il défile (molette ou
  barre de défilement, celle de Windows 95). Un menu ne se
  ferme que sur une entrée choisie, un clic à l'extérieur ou Échap

| Touche | Action |
|---|---|
| Flèches, Début, Fin | Parcourir la liste (avec Maj : étendre la sélection) |
| Espace | Mode « aperçu » (entrer, sortir) |
| Ctrl+A | Tout sélectionner |
| Ctrl+N | Nouvelle fenêtre sur le dossier affiché |
| Ctrl+Maj+N | Nouveau dossier |
| F2 | Renommer (un élément, ou en masse une sélection) |
| Ctrl+C / Ctrl+X | Copier / Couper (aussi vers les autres applications) |
| Ctrl+V | Coller (copier ou déplacer) |
| Ctrl+Maj+C | Copier le chemin |
| Suppr | Mettre à la corbeille |
| Maj+Suppr | Supprimer définitivement |
| Ctrl+R | Restaurer (dans la corbeille) |
| Ctrl+Maj+Suppr | Vider la corbeille |
| Échap | Désélectionner, ou annuler un glisser |
| Entrée / double-clic | Ouvrir |
| Retour arrière, Alt+↑ | Dossier parent |
| Alt+← / Alt+→ | Précédent / Suivant |
| Alt+Début | Dossier personnel |
| Ctrl+H | Fichiers cachés |
| Ctrl+E | Ouvrir la sélection (ou le dossier) avec l'éditeur de texte |
| Alt+Entrée | Propriétés de l'élément choisi (ou du dossier affiché) |
| Ctrl+T | Afficher ou masquer le terminal |
| Ctrl+Maj+T | Terminal en plein écran (toute la zone de droite) ou sous les fichiers |
| Ctrl+Maj+Entrée | Nouveau terminal |
| Ctrl+D | Ajouter le dossier affiché aux favoris (ou modifier son favori) |
| Ctrl+Maj+B | Afficher ou masquer la barre des favoris |
| Ctrl + / Ctrl − / Ctrl+molette | Taille des icônes |
| F5 | Actualiser |
| Ctrl+, | Préférences |
| Ctrl+Q | Quitter |

### Autocomplétion de la barre d'adresse

En modifiant l'adresse, une liste propose jusqu'à dix éléments du dossier tapé
dont le nom commence par le dernier segment (sans tenir compte de la casse) :
dossiers d'abord, suivis d'un `/`, puis fichiers. Les éléments cachés n'y sont
que s'ils sont affichés (Ctrl+H, ou toujours affichés) ou si le segment commence par un point. Le
dossier est lu et filtré en arrière-plan.

| Touche | Action |
|---|---|
| ↓ / ↑ | Choisir une proposition |
| Tab | Compléter avec la proposition en surbrillance (la première par défaut) ; après un dossier, la liste propose son contenu |
| Entrée | Aller à la proposition choisie aux flèches, ou à la première si ce qui est tapé n'existe pas ; sinon, aller à ce qui est tapé |
| Échap | Fermer la liste ; une seconde fois, abandonner la saisie |
| Clic | Compléter avec la proposition cliquée |

Tab ne quitte jamais la barre d'adresse.

## Favoris

Rangés comme dans Firefox, en trois dossiers fixes :

- **Barre des favoris** : sous la barre d'adresse, seulement si elle a
  quelque chose à montrer (pas de barre vide). Même avec des favoris, on
  peut la masquer ou l'afficher (Favoris › Afficher la barre des favoris,
  Préférences, Ctrl+Maj+B) ; ce choix est retenu dans les
  préférences. Un clic sur un favori ouvre son dossier ; un
  dossier de favoris ouvre un menu (sous-dossiers en sous-menus). Ce qui ne
  tient pas passe dans le chevron « » » ;
- **Menu des favoris** : le contenu du menu « Favoris » de la barre des menus,
  qui donne aussi accès aux deux autres, avec toute leur arborescence en
  sous-menus (seconde manière d'atteindre les favoris, barre masquée ou non) ;
- **Autres favoris** : au bout de la barre des favoris (s'il n'est pas vide).

L'étoile au bout de la barre d'adresse (ou Ctrl+D, ou Favoris › Ajouter aux
favoris) ouvre la fenêtre « Nouveau favori » : son nom (celui du dossier par
défaut) et le dossier où le ranger. La liste propose les trois dossiers fixes,
les cinq derniers dossiers choisis, et « Choisir… », qui affiche
l'arborescence complète (aussi : bouton à droite de la liste) avec
« Nouveau dossier ». Le dossier proposé est le dernier choisi. Enregistrer,
Entrée ou un clic en dehors valident ; Annuler ou Échap abandonnent.

L'étoile est pleine quand le dossier affiché a un favori : elle ouvre alors
« Modifier ce favori » (renommer, déplacer, ou « Supprimer le favori » ; s'il y
en a plusieurs vers ce dossier, tous sont supprimés).

Pas encore d'interface d'édition (réordonner, renommer un dossier de favoris,
glisser-déposer dans la barre) : en attendant, le fichier
`$XDG_CONFIG_HOME/wasabi/bookmarks.conf` se modifie à la main, Wasabi fermé.
Un élément par ligne, décalé d'une tabulation par niveau, champs séparés par
des tabulations (`folder` numéro nom, `bookmark` numéro nom chemin) ;
`\\`, `\t`, `\n` et `\xHH` y échappent les caractères spéciaux. Une ligne
invalide est ignorée.

## Terminal

Bouton « Terminal » de la barre d'outils, Affichage › Terminal ou Ctrl+T : un
panneau s'ouvre sous la liste des fichiers (pas sous l'arborescence). Le
shell de l'utilisateur (`$SHELL`) n'est lancé qu'au premier affichage, dans le
dossier affiché. Masquer le panneau ne l'arrête pas : il continue en
arrière-plan et réapparaît tel quel. `exit` ferme le panneau ; le prochain
affichage lance un nouveau shell. Tirer la barre de titre change la hauteur.

Plein écran : le bouton à gauche de la croix, Affichage › Terminal en plein
écran, Ctrl+Maj+T ou un double-clic sur la barre de titre font prendre au
terminal toute la zone de droite (informations et liste des fichiers
disparaissent, l'arborescence reste) ; les mêmes gestes l'y remettent sous
les fichiers. Masqué, le terminal s'affiche directement en plein écran.
Masquer le terminal quitte le plein écran ; le mode « aperçu » est quitté et
ne s'ouvre pas tant qu'il dure. État dans `TerminalState::maximized`
(`app/terminal.rs`), `Action::ToggleTerminalMaximized` ;
`set_terminal_maximized` servira à lancer un éditeur en ligne de commande
directement en plein écran.

Plusieurs terminaux : « + » dans la barre de titre, Affichage › Nouveau
terminal ou Ctrl+Maj+Entrée en lancent un de plus, dans le dossier affiché ;
il devient actif. Un onglet par terminal dans la barre de titre (titre donné
par le shell, sinon « Terminal n »), l'actif enfoncé ; clic pour l'afficher,
Ctrl+Pg. suiv./préc. dans le terminal pour passer au suivant ou au
précédent ; ✕ de l'onglet, clic du milieu ou Ctrl+Maj+W pour le fermer,
après la boîte `wasabi-modal-close-terminal` si un programme est au premier
plan (`Session::is_busy`, nom lu dans `/proc/<pgrp>/comm`). Seul le terminal
actif suit l'explorateur et le fait suivre (`DirectorySync::update` reçoit
`None` pour les autres, qui finissent leurs commandes sans taper de `cd`) ;
en redevenant actif, il emmène l'explorateur dans son dossier
(`DirectorySync::follow`). `exit` ferme son terminal ; le dernier ferme le
panneau. État dans `TerminalState` (`app/terminal.rs` : `Tab`, `active`,
identifiants `TerminalId` stables), lu par l'interface par `ui::Terminals`.

Une commande lancée par l'interface (cible du Makefile, `cargo run`,
éditeur : `run_job`) va dans le terminal actif, ou dans un nouveau terminal
si l'actif est occupé : programme au premier plan, commande lancée ou ligne
entamée (`Tab::is_busy`, `DirectorySync::is_occupied`).

Le dossier courant est partagé dans les deux sens :

- l'explorateur change de dossier : Wasabi tape ` cd -- '<dossier>'` dans le
  shell, mais seulement quand celui-ci attend une commande (aucun programme
  au premier plan, lu par `tcgetpgrp`) et que la ligne n'est pas entamée. Sinon
  le `cd` attend ; un `cd` tapé entre-temps l'annule. L'espace en tête évite
  l'historique (bash `ignorespace`, zsh `HIST_IGNORE_SPACE`) ;
- le shell change de dossier (`cd` tapé) : l'explorateur le suit
  (`/proc/<pid>/cwd`).

Une commande tapée dans le terminal (Entrée) qui se termine relit le dossier
affiché : `touch`, `rm`, `mkdir`, `echo … > fichier` apparaissent sans F5.
« Terminée » : le shell attend de nouveau une commande depuis 150 ms. Un
programme lancé en arrière-plan (`&`) ou un autre terminal ne déclenchent rien.

Au clavier, dans le terminal : toutes les touches vont au shell (Tab, flèches,
Échap, Ctrl+C qui interrompt). Ctrl+T masque le terminal, Ctrl+Maj+T le passe
en plein écran ou l'en sort, Ctrl+Maj+Entrée en ouvre un autre, Ctrl+Maj+W
le ferme, Ctrl+Pg. suiv./préc. changent de terminal, Ctrl+Maj+C copie la
sélection, Ctrl+V ou Ctrl+Maj+V collent, Maj+Page↑/↓ et la molette parcourent
l'historique. Un clic ailleurs rend le clavier à l'explorateur. Sélection à la
souris, double-clic pour un mot.

Un programme qui demande la souris (htop, mc, tmux, vim avec `set mouse=a`)
reçoit clics, glisser et molette, selon le protocole xterm (modes 1000, 1002,
1003 ; codages SGR, UTF-8 et d'origine) ; le pointeur devient une flèche.
Maj maintenue garde alors la sélection et l'historique du terminal.

Glisser des fichiers ou dossiers sur le terminal (depuis la liste,
l'arborescence ou une autre application) écrit leurs chemins sur la ligne en
cours, sans valider : taper `vim `, déposer un fichier, puis Entrée. Le
terminal s'encadre pendant le survol et prend le clavier après le dépôt.
Chaque chemin est suivi d'une espace ; il est mis entre guillemets simples
s'il contient un caractère que le shell interpréterait (espace, `*`, `$`,
`~`, `'`…). Un chemin contenant un caractère de contrôle (retour à la ligne)
n'est pas écrit : il pourrait valider une commande.

### Makefile

Quand le dossier affiché contient un `Makefile` (ou `makefile`,
`GNUmakefile`, le premier dans l'ordre de GNU make), un bouton « Makefile »
s'ajoute au bout de la barre d'outils. Il n'a pas d'action par défaut : un
clic déplie toujours la liste des cibles, dans l'ordre du fichier. En choisir
une affiche le terminal (lancé au besoin) et y tape `make <cible>` puis
Entrée, aux mêmes conditions qu'un `cd` : quand le shell attend une commande
et que la ligne n'est pas entamée, après le `cd` qui attendrait encore. Si le
shell n'est pas dans le dossier du Makefile, la commande devient
`make -C '<dossier>' <cible>`. Elle reste dans l'historique du shell, et le
dossier est relu à la fin comme après une commande tapée.

Les cibles sont lues dans le texte du fichier, avec le dossier (en
arrière-plan), sans lancer `make` : seules celles écrites telles quelles
(`build:`, `test lint:`) apparaissent ; pas les cibles calculées (`$(OBJS):`),
les règles génériques (`%.o:`), les cibles spéciales (`.PHONY:`) ni celles des
fichiers inclus. Pas de Makefile proposé dans la corbeille.

Émulation : `alacritty_terminal` (séquences xterm, 256 couleurs et couleurs
exactes, écran alternatif pour less, vim, htop). Les couleurs sont
celles de l'invite MS-DOS (palette VGA, bleu éclairci) quel que soit le jeu de
couleurs, la plupart des invites étant pensées pour un fond sombre.

## Projets Rust : cargo run

Intégration « Rust / Cargo », active par défaut ; elle se désactive dans
Préférences › Intégrations.

À la racine d'un projet Rust (dossier qui contient un `Cargo.toml`), un
bouton « Lancer » (icône de lecture et petit crabe orange) s'ajoute tout au
bout de la barre d'outils. Il ne s'affiche pas dans les sous-dossiers du
projet ni dans la corbeille. Un clic affiche le terminal (lancé au besoin) et
y tape `cargo run` puis Entrée, aux mêmes conditions qu'une cible du
Makefile : quand le shell attend une commande sur une ligne vide, après le
`cd` qui attendrait encore. Si le shell n'est pas dans le dossier du projet,
la commande devient `cargo run --manifest-path '<dossier>/Cargo.toml'`. Elle
reste dans l'historique du shell ; le programme s'arrête par Ctrl+C dans le
terminal, et le dossier est relu à la fin.

## Projets PHP : serveur et proxy Symfony

Intégration « PHP / Symfony », active par défaut ; elle se désactive dans
Préférences › Intégrations (plus de boutons ni de lecture de l'état).

À la racine d'un projet PHP (dossier qui contient un `composer.json`), deux
boutons s'ajoutent à l'extrémité droite de la barre d'outils : « Serveur »
(`symfony server:*`) et « Proxy » (`symfony proxy:*`). Ils ne s'affichent pas
dans les sous-dossiers du projet, ni dans la corbeille.

Chaque bouton montre une icône « lancer » (triangle vert) quand le démon est
arrêté, « arrêter » (carré rouge) quand il tourne, avec un petit éléphant
bleu (PHP) :

- lancer le serveur : `symfony server:start --daemon --dir=<projet>` ;
- lancer le proxy : `symfony proxy:start` (en arrière-plan par défaut) ;
- arrêter : `server:stop` ou `proxy:stop`.

Les commandes tournent en arrière-plan, sans le terminal ; le bouton est
grisé jusqu'à leur résultat. Les démons survivent à la fermeture de Wasabi.
L'état est relu (`server:status`, `proxy:status`) juste après chaque
commande, puis toutes les trois secondes tant qu'un projet PHP est affiché :
un serveur lancé ou arrêté ailleurs (dans un terminal) met le bouton à jour
tout seul. Un échec (port occupé…) s'affiche avec le message de la CLI. Sans
la commande `symfony`, les boutons restent grisés.

Le serveur est propre au projet ; le proxy est commun à toute la session.

Après un redémarrage, le fichier PID du proxy
(`~/.config/symfony-cli/var/<empreinte>.pid`, `"dir": "__proxy__"`) peut
rester et désigner un autre processus : la CLI croit alors le proxy lancé, et
`proxy:stop` tuerait ce processus (souvent la session). Avant chaque appel au
proxy (lecture de l'état, démarrage, arrêt), Wasabi lit ce fichier et le
supprime si son processus n'est pas un `symfony … proxy:start`
(`/proc/<pid>/cmdline`). Les fichiers PID du serveur ne sont pas vérifiés.

## Projets Yarn : yarn build et yarn watch

Intégration « JavaScript / Yarn », **expérimentale** : désactivée par défaut
(`Integration::experimental`), elle s'active dans Préférences › Intégrations,
où sa case porte la mention « (expérimental) ».

À la racine d'un projet qui contient un `yarn.lock` (pas ses sous-dossiers,
ni la corbeille), un bouton s'ajoute à droite de la barre d'outils, avant
« Lancer » d'un projet Rust et après « Serveur » et « Proxy » d'un projet
PHP, avec un petit chat bleu qui joue avec une pelote de laine. **Le
`package.json` doit définir les scripts `build` et `watch`** : Wasabi lance
exactement `yarn build` et `yarn watch`.

- Par défaut, le bouton est « Compiler » (marteau) : `yarn build`, bouton
  grisé jusqu'à la fin.
- Sa flèche déplie une liste : « Compiler (yarn build) » et « Surveiller
  (yarn watch) », boutons radio du mode choisi. « Surveiller » lance
  `yarn watch` ; le bouton devient « Arrêter » (carré rouge) tant qu'il
  tourne, « Surveiller » (symbole de l'infini) une fois arrêté.
- « Compiler » choisi dans la liste pendant une surveillance l'arrête d'abord
  (le build attend sa fin, dix secondes au plus), puis compile.
- Arrêter termine le processus : chaque script est lancé dans son propre
  groupe de processus, qui reçoit SIGTERM, puis SIGKILL au bout de trois
  secondes. Fermer Wasabi arrête les surveillances qu'il a lancées.
- Sans terminal ni affichage de la sortie : un échec (code de sortie non nul,
  `yarn` introuvable, script absent) s'affiche avec les quinze dernières lignes,
  sans couleurs (`NO_COLOR=1`, `FORCE_COLOR=0`). La fin d'une compilation
  relit le dossier affiché s'il est dans le projet.
- Mode et script en cours sont propres à chaque projet et ne sont pas
  enregistrés : une surveillance continue quand on change de dossier.

`yarn` et `symfony` reçoivent l'environnement du shell de l'utilisateur
(`util/shell_env.rs`) : `$SHELL -l -i -c 'env -0'`, lancé une fois par le
premier fil qui en a besoin (au plus 15 s), gardé jusqu'à la fermeture et
appliqué par-dessus celui de Wasabi (sauf `PWD`, `OLDPWD`, `SHLVL`, `_`).
Sans cela, Wasabi ouvert depuis le menu des applications ne voit pas le
`PATH` complété dans `~/.zshrc` (nvm…). `git` n'en profite pas : il reste
isolé de l'environnement (`git/command.rs`).

## Couleurs

Une seule allure, celle de Windows 95 et 98 : reliefs, champs de
saisie, cases à cocher et boutons radio en creux, pointillés, angles droits,
barres de défilement tramées (un clic sur une flèche : une ligne ; sur le
fond : une page ; maintenu : en rafale), infobulles au contour d'un point.
Boîtes de dialogue (nouveau dossier, confirmations, erreurs, À propos) dans
des fenêtres à part, à la taille de leur contenu, ni redimensionnables ni
réductibles, centrées sur la fenêtre principale, qui reste bloquée tant
qu'elles sont ouvertes (un clic dessus ramène la boîte devant).

Affichage › Préférences… (Ctrl+,), onglet « Couleurs » : 43 jeux de couleurs,
« Chicago 95 » (par défaut) et les 42 préréglages de
[Redmond97 SE](https://codeberg.org/Sliver_X/Redmond97-SE), 9 d'entre eux
sombres (ciel de nuit dans la zone d'informations). Ils sont dans
`model/palette.rs`, neuf couleurs chacun : fond et texte des fenêtres, arête
des reliefs, fond et texte des listes, de la sélection et des infobulles ;
`theme/skin.rs` en déduit les autres (arêtes éclairées et ombrées, survol,
texte secondaire). Le texte des fenêtres de trois jeux (Dangerous Creatures,
Mystery, Underwater), noir et peu lisible à l'origine, est blanc : un test
exige un contraste d'au moins 4,5.

Un jeu de plus, « xfce-plus », suit le thème appliqué à XFCE par xfce-plus, sans
relancer Wasabi : ses couleurs sont lues dans `~/.themes/xfce-plus/xfce-plus.theme`
(`fs/xfce_plus.rs`), relu chaque seconde en arrière-plan (`app/desktop_colors.rs`).
Il n'est proposé que si ce fichier existe
([décision 0006](docs/decisions/0006-couleurs-de-xfce-plus.md)).

Les tailles, marges et espacements de tous les composants sont dans
`theme/metrics.rs`, les reliefs dans `theme/bevel.rs`.

## Préférences

Fenêtre « Préférences » (Affichage › Préférences…, Ctrl+,), fenêtre à part
de taille fixe qui laisse la fenêtre principale utilisable (Échap ou « Fermer » la ferme ;
la redemander la ramène au premier plan), en six onglets : « Couleurs » ;
« Affichage » (fichiers cachés, arborescence complète, barre des favoris,
icônes du bureau ou de Wasabi,
liste des fichiers et dossiers cachés à toujours afficher : noms exacts
séparés par des virgules, enregistrée quand le champ perd le clavier) ;
« Éditeur » (commande de l'éditeur de texte, `nano` par défaut, enregistrée
quand le champ perd le clavier ; case « Lancer dans le terminal », cochée) ;
« Git » (proposition d'ajouter `.wasabicfg` au `.gitignore` global :
décocher équivaut à « Ne plus demander », recocher la fait revenir) ;
« Intégrations » (une case par outil de développement qui ajoute des boutons
à la barre d'outils : « PHP / Symfony » et « Rust / Cargo », cochées par
défaut ; « JavaScript / Yarn (expérimental) », décochée par défaut) ; « Système »
(AppImage dans le menu des applications, explorateur par défaut).
Ctrl+Tab ou Ctrl+Pg. suiv. passe à l'onglet suivant, Ctrl+Maj+Tab ou
Ctrl+Pg. préc. au précédent ; l'onglet ouvert est retrouvé à la réouverture
(pas d'un lancement à l'autre). Ce sont les onglets de
Windows 98 (celui qui est choisi, plus haut, s'ouvre sur la page). Chaque changement s'applique aussitôt. Ce qui
change souvent garde aussi son entrée de menu ou son raccourci (Ctrl+H,
Ctrl+Maj+B) ; l'affichage de chaque dossier (vue, taille, tri) reste dans le
menu « Affichage » et la barre d'outils.

Enregistrées à chaque changement dans
`$XDG_CONFIG_HOME/wasabi/preferences.conf` (par défaut
`~/.config/wasabi/`) et appliquées au lancement : jeu de couleurs
(`palette=dusk-blue`), icônes (`icons=desktop` ou `wasabi`), fichiers cachés,
fichiers cachés toujours affichés (`always_shown=.c64, .zshrc`),
arborescence complète ou à partir du dossier personnel (`full_tree`),
barre des favoris masquée (`hide_bookmarks_bar`), éditeur (`editor`,
`editor_in_terminal`) et « Ne plus demander »
pour le `.gitignore` global, intégrations désactivées ou activées
(`integration.symfony=false`, `integration.cargo=false`,
`integration.yarn=true`). Les favoris ont leur propre fichier,
`bookmarks.conf` (voir « Favoris »).
C'est un fichier `clé=valeur` ; le supprimer rétablit les réglages par défaut.

### Affichage de chaque dossier

L'affichage (vue, taille des icônes, tri, largeur des colonnes de la vue
« Détails ») est propre à chaque dossier et
enregistré dans le dossier lui-même, fichier caché `.wasabicfg` : il suit le
dossier quand on le renomme, le déplace ou le copie sur une clé. Seul ce qui
est propre au dossier (voir « Héritage » ci-dessous ; largeurs différentes de
celles d'origine) y est
écrit ; revenir aux valeurs par défaut supprime le fichier (sauf s'il contient
des lignes que Wasabi ne connaît pas, qui sont conservées).

```
# Affichage de ce dossier dans Wasabi
view=details
sort_column=modified
sort_ascending=false
width_name=320
```

Largeurs, en points : `width_name`, `width_size`, `width_git_lines`,
`width_type`, `width_modified` (entre 30 et 2000). Une largeur n'est écrite
qu'au relâchement de la souris.

**Héritage** : la vue, la taille des icônes et le tri descendent dans les
sous-dossiers. Un dossier qui n'a pas les siens prend ceux du parent le plus
proche qui en a (`.wasabicfg` ou `folders.conf`), sinon les valeurs par
défaut : régler un dossier règle tous ses sous-dossiers qui n'ont pas été
réglés autrement. Les largeurs de colonnes, elles, ne descendent pas. Un
sous-dossier réglé autrement que son parent écrit sa vue, toujours avec la
ligne `view=` (même `view=icons`) ; réglé comme son parent, il ne l'écrit
plus et suit de nouveau son parent. Dans la corbeille, l'héritage ne remonte
pas au-delà de la corbeille.

Le fichier est lu en même temps que le dossier (ainsi que ceux des parents,
jusqu'au premier qui a sa vue) et écrit en arrière-plan : un partage réseau
lent ne fige pas la fenêtre.

Exception : dans un dossier où l'on ne peut pas écrire (`/usr`, partage en
lecture seule…), l'affichage va dans `$XDG_CONFIG_HOME/wasabi/folders.conf`,
une section par dossier, chemin échappé comme dans une URI.

Les lignes `view`, `icon_size` et `sort_*` des anciennes versions de
`preferences.conf` sont ignorées.

**Git** : un `.wasabicfg` apparaîtrait comme fichier non suivi dans chaque
dépôt. Au démarrage, Wasabi vérifie (en arrière-plan) que le `.gitignore`
global l'ignore : `core.excludesFile`, sinon `~/.config/git/ignore`. Sinon, au
premier `.wasabicfg` écrit dans la session, il propose de l'y ajouter :
« Ajouter » (une ligne à la fin du fichier, créé au besoin), « Plus tard »
(la question revient à la session suivante) ou « Ne plus demander » (case
« Proposer d'ajouter… » des préférences, pour revenir sur ce choix).

Au premier lancement sous ce nom, les préférences de l'ancien dossier
`explorateur98/` sont reprises.

## Sélection

- Clic : un élément. Ctrl+clic : ajoute ou retire. Maj+clic : une plage
  (Ctrl+Maj+clic l'ajoute à la sélection).
- Rectangle de sélection : glisser depuis une zone vide ; en vue « Détails »,
  aussi depuis les colonnes Taille, Type ou Date. Avec Ctrl, il inverse la
  sélection existante.

## Déplacer des fichiers

Glisser la sélection sur un dossier de l'arborescence ou du panneau de droite
(en vue « Détails », la saisir par le nom). Un nœud replié s'ouvre si on le
survole un moment, et les listes défilent près de leurs bords.

- **Rien n'est jamais écrasé** : si le nom existe déjà à destination, l'élément
  reste en place et un message l'indique. Les autres sont déplacés.
- Un dossier ne peut pas être déplacé dans lui-même.
- Certains systèmes de fichiers (FUSE, NFS anciens) ne savent pas renommer sans
  risque d'écraser : les fichiers y passent par un lien physique, mais les
  dossiers ne peuvent pas y être déplacés.
- Vers un autre disque : copie complète, puis suppression de l'original
  seulement si la copie a réussi. Dates et permissions sont conservées, mais pas
  le propriétaire, les attributs étendus, les ACL ni les liens physiques.
- Interrompre le programme de force pendant une copie peut laisser un élément
  `.wasabi-partiel-*` à destination.
- Il n'y a pas encore de retour en arrière (Ctrl+Z).

### Avec les autres applications

- **Vers Wasabi** : des fichiers glissés depuis une autre application (gestionnaire
  de fichiers, bureau…) sont **déplacés** dans le dossier survolé (liste ou
  arborescence) ; sur le fond de la liste, dans le dossier affiché. Mêmes règles
  que ci-dessus : rien n'est écrasé.
- **Depuis un archiveur** (Engrampa, File Roller) : les fichiers glissés hors
  de l'archive sont **extraits** dans le dossier survolé (« Enregistrer
  dans … »), par le protocole d'enregistrement direct (XDS) : Wasabi donne le
  dossier, l'archiveur extrait et demande lui-même avant de remplacer un
  fichier. Refusé dans la corbeille ; dossier relu pendant l'extraction.
- **Depuis Wasabi** : un glisser qui sort de la fenêtre continue vers les autres
  applications. Wasabi propose une copie, ou un déplacement avec Maj ; c'est
  l'autre application qui choisit et qui agit. Si elle demande ensuite à Wasabi
  de supprimer l'original, Wasabi refuse : le fichier reste en place.
  Échap annule. Revenir au-dessus de Wasabi reprend le glisser interne.
- Le dossier affiché est relu après un dépôt chez une autre application.
- Cela passe par le protocole XDND de X11 : sur une session Wayland, Wasabi
  s'ouvre donc via XWayland (s'il n'y a pas de serveur X, il démarre en Wayland,
  sans glisser-déposer avec l'extérieur).

## Créer, copier, couper, supprimer

Chaque commande est dans le menu principal (Fichier, Édition), dans le menu du
clic droit (fichiers, fond de la liste, arborescence) et au clavier.

**Cible** : la sélection de la liste des fichiers. Après un clic sur un dossier de
l'arborescence, c'est ce dossier (affiché) qui est copié, coupé ou supprimé, jusqu'au
prochain clic ou à la prochaine sélection dans la liste. Le clic droit agit sur
l'élément visé, sans changer de dossier.

- **Copier** (Ctrl+C) puis **Coller** (Ctrl+V) copie ; **Couper** (Ctrl+X)
  puis **Coller** déplace, une seule fois (le presse-papiers est ensuite
  vidé). Une copie dans son propre dossier prend le nom « nom (copie) »,
  « nom (copie 2) »… Les éléments collés sont sélectionnés.
- **Presse-papiers du bureau** (sélection `CLIPBOARD` d'X11,
  `desktop/clipboard/`) : Wasabi propose `x-special/gnome-copied-files`
  (Nautilus, Thunar, Nemo, Caja, PCManFM), `text/uri-list` avec
  `application/x-kde-cutselection` (Dolphin) et les chemins en texte (éditeur,
  terminal) ; il lit les deux premiers chez les autres. XFixes signale les
  changements de propriétaire : *Coller* est grisé sans fichier à coller.
  Ctrl+X, Ctrl+C et Ctrl+V arrivent comme des touches
  (`clipboard_shortcuts: false`) ; `ui/clipboard_keys.rs` les rend à egui
  dans un champ de saisie ou le terminal.
- **Noms déjà pris** : avant de coller, un fil cherche les conflits
  (`fs/paste.rs`, `conflicts`) ; s'il y en a, une boîte propose *Remplacer*
  (l'élément en place va à la corbeille, après la fin de la copie),
  *Garder les deux* (Entrée ; nom « (copie) ») ou *Ignorer*. Jamais de fusion
  de dossiers ni d'écrasement : un nom pris entre-temps fait échouer
  l'élément (ou prendre le nom libre suivant).
- **Renommer** (F2, *Fichier › Renommer…*, clic droit ; pas dans la
  corbeille) : pour un élément, un nom à saisir, la partie avant
  l'extension choisie d'emblée. Pour une sélection, « Renommer en masse… » :
  une règle (*Remplacer* un texte, *Ajouter* avant et après le nom,
  *Numéroter* dans l'ordre de la liste, changer la *Casse*), l'extension
  gardée sauf demande, et l'aperçu des noms obtenus. Un nom pris, en double,
  invalide ou un échange en boucle est signalé, et rien n'est renommé tant
  qu'il en reste un. Les renommages en chaîne (`1 → 2`, `2 → 3`) se font
  dans le bon ordre (`model/rename.rs`, `Plan`). Exécution en tâche
  (`Operation::Rename`, `fs/rename.rs` → `operations::move_as` : jamais
  d'écrasement, mêmes garde-fous qu'un déplacement ; changement de casse
  seule sur une clé FAT par un nom temporaire). Les éléments renommés sont
  sélectionnés ; le dossier affiché, s'il est renommé, est suivi.
- Les dossiers de l'arborescence se glissent sur un autre dossier. Si le dossier
  affiché est déplacé, l'affichage le suit.
- **Corbeille** : celle du bureau (norme freedesktop), sans confirmation
  (Suppr, dépôt sur « Corbeille ») : l'élément se restaure. Sur un disque sans
  corbeille utilisable (racine non inscriptible, sans `.Trash-<uid>`), la mise
  à la corbeille est refusée plutôt que de recopier l'élément dans la corbeille
  personnelle : utiliser Maj+Suppr.
- **Suppression définitive** : irréversible ; Entrée ne la confirme pas. Les liens
  sont supprimés sans toucher à leur cible, et elle n'entre jamais dans un autre
  disque monté. L'annuler laisse ce qui n'est pas encore supprimé.
- La racine, le dossier personnel (et ses parents) et les points de montage ne
  peuvent être ni déplacés ni supprimés.

## Propriétés

Alt+Entrée, *Fichier › Propriétés* et *Propriétés* au bas de chaque menu
contextuel ouvrent la fenêtre des propriétés de l'élément choisi (du dossier
affiché sans sélection ; grisé pour plusieurs éléments). Comme
« Préférences », c'est une fenêtre du système à part, qui ne bloque pas la
fenêtre principale (`ui/properties.rs`), avec deux onglets et les boutons
OK, Annuler, Appliquer d'une feuille de propriétés de Windows 98 :

- **Général** : icône, type, emplacement, taille (ou nombre d'éléments d'un
  dossier), cible d'un lien, dates de création, de modification et
  d'ouverture ;
- **Droits** : propriétaire, groupe, et une case par droit (lecture,
  écriture, exécution — *Accès* pour un dossier) pour le propriétaire, le
  groupe et les autres ; résumé `rw-r--r-- (0644)`. Les bits setuid,
  setgid et sticky sont montrés et gardés.

Lecture et modifications passent par un fil d'arrière-plan
(`app/properties.rs`, `fs/properties.rs`), qui relit l'élément après chaque
modification. Les droits et le groupe ne changent que pour le propriétaire
(vers l'un de ses groupes), le propriétaire seulement pour root ; rien pour
un lien symbolique ni dans la corbeille. La modification ne suit jamais un
lien : l'élément est ouvert en `O_PATH | O_NOFOLLOW`, reconnu par son disque,
son inode et sa date de création (refus s'il a été remplacé entre-temps),
puis `fchownat` (`AT_EMPTY_PATH`) et `chmod` par `/proc/self/fd`. Noms des comptes :
`/etc/passwd` et `/etc/group` (`fs/accounts.rs`).

## Éditeur de texte

Le bouton « Éditeur » de la barre d'outils (après « Terminal »), Ctrl+E,
Fichier › Ouvrir avec l'éditeur et « Ouvrir avec l'éditeur » au clic droit
sur un fichier lancent l'éditeur réglé dans les préférences (onglet
« Éditeur », `nano` par défaut) **depuis le dossier affiché**, sur les
éléments sélectionnés (aucun : l'éditeur seul). La commande peut porter des
options (`vim -p`, `code --wait`) ; les fichiers sont ajoutés à la fin.

- Case « Lancer dans le terminal » cochée (par défaut) : la commande est
  tapée dans le terminal intégré, qui s'affiche et passe en plein écran,
  aux mêmes conditions qu'un `cd` (shell libre, ligne vide). Les fichiers du
  dossier s'écrivent par leur nom (`./-x` pour un nom qui commence par `-`),
  entre guillemets si besoin ; une commande ou un nom contenant un caractère
  de contrôle n'est jamais tapé (`sync::editor_command`). Le terminal reste
  en plein écran quand l'éditeur se termine (Ctrl+Maj+T).
- Décochée : l'éditeur est lancé à part, sans shell (commande découpée comme
  une ligne `Exec`, chemins complets, `opener::open_in_editor`).
- Rien dans la corbeille : bouton grisé, entrée absente, Ctrl+E refusé.

## Ouvrir avec

Le clic droit sur un fichier (ou une sélection, ou un dossier) propose
**Ouvrir** puis le sous-menu **Ouvrir avec** : l'application par défaut,
marquée « (par défaut) », puis les autres par ordre alphabétique, chacune
précédée de son icône, comme dans Thunar. Les applications sont celles du système, lues comme le fait GIO :

- le type MIME de l'élément vient de la base freedesktop (`globs2` d'après le
  nom, puis le contenu par `magic` si le nom ne suffit pas) ; ses types
  parents comptent aussi (un source Rust propose les éditeurs de texte) ;
- les fichiers `.desktop` de `~/.local/share/applications` et des dossiers
  `applications` de `$XDG_DATA_DIRS` (ligne `MimeType=`), sans ceux d'un
  autre bureau (`OnlyShowIn`, `NotShowIn`) ni ceux dont le programme manque
  (`TryExec`) ;
- les préférences des `mimeapps.list` (application par défaut, ajouts et
  retraits), y compris celles propres au bureau (`xfce-mimeapps.list`) et
  l'ancien `defaults.list`.

Les icônes viennent du thème d'icônes du bureau (réglage `IconThemeName`
de Xfce, sinon `gtk-icon-theme-name` de GTK 3 ou 4, sinon le thème de KDE),
cherché dans `~/.icons`, `~/.local/share/icons` et les dossiers `icons` de
`$XDG_DATA_DIRS`, puis dans ses parents (`Inherits`), `hicolor` et
`/usr/share/pixmaps` (norme freedesktop « Icon Theme »). PNG et SVG sont
lus, ramenés à 16 points, hors du fil de l'interface.

Pour une sélection de plusieurs types, seules les applications qui les
ouvrent tous sont proposées. La ligne `Exec` est lancée sans shell : un nom
de fichier n'est jamais interprété. Une application qui s'ouvre une fois par
fichier (`%f`) est refusée au-delà de dix fichiers. Une application en
terminal (`Terminal=true`) s'ouvre dans `xdg-terminal-exec`,
`x-terminal-emulator` ou le premier terminal connu trouvé.

## Corbeille

« Corbeille » est une racine de l'arborescence, sous « Dossier personnel » (ou
« Poste de travail ») et au même niveau ; aussi : Aller à › Corbeille. Y
déposer des éléments les met à la corbeille, sans confirmation, comme Suppr.
Son contenu s'affiche comme un dossier ordinaire : vues,
tri, miniatures, aperçu, ouverture des fichiers, navigation dans les dossiers
jetés. C'est le dossier `$XDG_DATA_HOME/Trash/files` (par défaut
`~/.local/share/Trash/files`), créé s'il n'existe pas encore.

- **Vider la corbeille** : menu Fichier, clic droit sur l'entrée « Corbeille »
  ou sur le fond de la corbeille affichée, Ctrl+Maj+Suppr. Confirmation
  obligatoire (Entrée ne suffit pas) ; le vidage est une tâche comme les autres
  (progression, annulation : ce qui n'est pas encore supprimé reste).
- **Restaurer** : Ctrl+R, clic droit ou menu Fichier, sur des éléments de la
  corbeille. Chacun retourne à son emplacement d'origine sous son nom d'origine
  (`a.2.txt` redevient `a.txt`) ; le dossier d'origine est recréé s'il a
  disparu. Si un élément du même nom y est revenu entre-temps, rien n'est
  remplacé : la restauration de cet élément échoue avec un message. C'est une
  tâche (progression, annulation) qui se déplace sans risque entre disques.
  La zone d'informations montre l'emplacement d'origine, la date de
  suppression et le nom d'origine s'il a changé.
- **Supprimer un élément** : dans la corbeille, Suppr comme Maj+Suppr
  suppriment définitivement, après confirmation. Sa fiche `info/*.trashinfo`
  est supprimée avec lui.
- On ne peut rien y créer, ni en couper ou en glisser au-dehors (restaurer à la
  place), ni y déposer ailleurs qu'à sa racine dans l'arborescence :
  les fiches `.trashinfo` deviendraient fausses. Ces commandes sont grisées, et
  refusées avec un message.
- L'affichage de la corbeille (vue, tri) est retenu dans `folders.conf`, pas
  dans un `.wasabicfg` qui passerait pour un élément jeté.

## Git

Dans un dépôt (ou un de ses sous-dossiers), la barre d'état commence par la
branche, le nombre de modifications et les commits à pousser ou à tirer.
Un clic dessus ouvre la liste des branches locales (lue en arrière-plan,
`git/branches.rs`) : un clic sur une branche y passe (`git switch
--no-guess`), la poubelle au bout la supprime après confirmation
(`git branch -D` ; si ses commits ne sont ni dans la branche courante ni sur
sa branche distante, la boîte `wasabi-modal-delete-branch` le dit et Entrée
ne suffit pas). Ces commandes tournent dans un fil (`app/branches.rs`), puis
le dossier est relu (ou son plus proche parent, s'il n'existe pas sur la
nouvelle branche) ; un refus de Git s'affiche avec son message.

| Couleur | État |
|---|---|
| vert | à jour |
| orange | modifications en attente de commit |
| bleu | commits en attente de push (ou à tirer) |
| rouge | conflits |

**Badge** : un dossier qui est lui-même un dépôt porte une icône « branche »
(pas ses sous-dossiers). Son fond est **orange** dès que le dépôt a des
changements (fichier modifié, indexé ou non suivi, ou commit à pousser sur la
branche courante), **gris** sinon.

**Pastilles** devant les noms, dans la liste et l'arborescence, quand le dossier
affiché est dans un dépôt :

| Pastille | Signification |
|---|---|
| aucune | à jour (ou ignoré) |
| orange | pas encore indexé : modifié, non suivi, en conflit |
| verte | indexé (`git add`) ou commité, pas encore poussé |

Un dossier prend la pastille la plus forte de son contenu (l'orange l'emporte), y
compris pour un fichier qui y a été supprimé. Sans dépôt distant, la pastille verte
ne signale que les fichiers indexés.

Pour l'élément sélectionné, la colonne d'informations indique : à jour, modifié,
ajouté, supprimé, renommé, non suivi, ignoré ou en conflit, indexé ou non, et les
lignes `+` / `-` depuis le dernier commit (cumulées pour un dossier).

En vue « Détails », la colonne **Lignes Git** (présente seulement dans un dépôt)
donne pour chaque élément les lignes ajoutées (vert) et retirées (rouge) depuis
le dernier commit, fichiers non suivis compris, cumulées pour un dossier ;
« binaire » si rien n'a pu être compté. Elle est lue en arrière-plan, après la
liste, et se remplit quand Git a répondu ; elle n'est pas triable. Comme pour la
zone d'informations, au-delà de 200 fichiers non suivis ou de 2 Mo par fichier,
le compte est partiel.

- Nécessite la commande `git` (2.26 ou plus) ; sans elle, rien n'est affiché.
- Relecture à chaque navigation, au retour sur la fenêtre et avec F5.
- Une commande `git` qui dure plus de 15 secondes est arrêtée (rien n'est
  alors affiché pour ce dépôt).
- Rien n'est contacté, et rien n'est modifié sans demande (changer de branche,
  en supprimer une, `.gitignore` global) : « à pousser » et « à tirer »
  s'appuient sur le dernier `fetch`. Une branche sans suivi est comparée à toutes
  les branches distantes ; sans dépôt distant, un dépôt sans modification est dit
  « à jour ».
- Parcourir un dépôt téléchargé ne lance aucun programme désigné par sa
  configuration (`fsmonitor`, filtres, diff externe…). En contrepartie, un dépôt
  qui définit ses propres filtres peut paraître modifié. Changer de branche ne
  lance pas non plus ses crochets (`post-checkout`…).

## Actions en cours

Les déplacements et suppressions s'exécutent en arrière-plan.

- **Fenêtre de progression** : elle apparaît si l'action dure plus d'une
  demi-seconde. « Masquer » ou la croix la ferment sans arrêter l'action ;
  « Annuler » l'arrête.
- **Barre d'état** : tant qu'une action est en cours, une icône en bas à droite
  indique leur nombre. Un clic liste chaque tâche avec sa progression, « Détails »
  (rouvre sa fenêtre) et « Annuler ».
- **Annulation** : les éléments déjà déplacés le restent. Celui en cours de copie
  reste intact à sa place, et sa copie partielle est supprimée. Une fois sa copie
  terminée, la suppression de l'original va jusqu'au bout.
- Plusieurs actions s'exécutent en parallèle. Celles qui touchent aux mêmes
  dossiers attendent leur tour (par exemple, déposer un fichier dans un dossier en
  cours de déplacement ; il restera alors en place, avec un message).
- La fenêtre principale refuse de se fermer tant qu'une action est en cours.
- Sur un même disque, un déplacement est instantané : la progression se voit
  surtout vers une clé USB ou un autre disque.

## Miniatures

Elles suivent la
[Thumbnail Managing Standard](https://specifications.freedesktop.org/thumbnail/latest-single)
de freedesktop : le cache est partagé avec les autres applications qui
respectent ce standard.

- Emplacement : `$XDG_CACHE_HOME/thumbnails`, sinon `~/.cache/thumbnails`.
- Formats : `normal` (128 px), `large` (256), `x-large` (512), `xx-large` (1024).
  Le format est choisi selon la taille affichée et la densité de l'écran.
- Nom : MD5 de l'URI du fichier, en `.png`.
- Une miniature est réutilisée si son URI, la date de modification et la taille
  du fichier correspondent ; sinon elle est refaite.
- Les échecs sont mémorisés dans `fail/wasabi-<version>/`.
- Dossiers en 700, fichiers en 600, écriture atomique.
- Les dépôts partagés `.sh_thumbnails` sont lus, jamais modifiés.
- Seules les miniatures visibles à l'écran sont demandées.

## Aperçu des fichiers texte

La zone d'information montre le début du fichier texte sélectionné, à la hauteur
maximale d'un aperçu d'image (pas dans la liste des fichiers).

- Le code est coloré (`syntect`, avec les syntaxes étendues de `bat`), selon
  l'extension, le nom (`Makefile`…) ou la ligne `#!`. Les teintes s'adaptent
  au fond des listes, clair ou sombre.
- Le texte courant et le Markdown passent à la ligne ; le code est coupé au bord.
- Le texte est reconnu à son contenu : un fichier sans extension convient, un
  binaire est ignoré. Les images (dont le SVG), sons, vidéos et archives ne sont
  pas lus.
- Seuls les 32 premiers Ko sont lus, en arrière-plan. F5 force la relecture.
- **Changements Git**, comme sur GitHub ou GitLab : dans un dépôt, un fichier
  modifié depuis le dernier commit (`HEAD`, indexé ou non) montre ses lignes
  ajoutées sur fond vert et ses lignes retirées sur fond rouge, à leur place,
  avec un filet au bord gauche ; dans une ligne modifiée, le texte changé est
  surligné plus fort (lignes appariées une à une dans chaque bloc, mots
  comparés si elles ont au moins la moitié en commun). Un fichier non suivi
  ou ajouté est tout en vert. Diff de Myers comme `git diff` (crate
  `similar`), sur les deux versions entières jusqu'à 1 Mo chacune, puis seul
  le début est montré ; version commitée lue par `git cat-file blob`, sans
  filtre ni `textconv`. Relu au retour sur la fenêtre (commit fait
  ailleurs). Même chose en mode « aperçu ».

## Aperçu des documents Cracotte

Un document de Cracotte (`.crac`) s'affiche mis en page, dans la zone
d'information (son début, inerte, en texte réduit : réglage `text_size` du
rendu de Cracotte) et en mode « aperçu » (entier, titres
repliables, liens cliquables), par le **moteur de rendu de Cracotte** :
dépendance `cracotte` de `Cargo.toml` (la bibliothèque seule, sans eframe ;
commit fixé de son dépôt GitHub).

- Lecture et analyse en arrière-plan (`preview/document.rs`, un seul fil,
  `cracotte::parse`), affichage par `cracotte::render::show`
  (`ui/content/document_preview.rs`) avec les couleurs de
  `cracotte::theme::DocTheme`, tirées de celles de l'interface.
- Lecture seule : Wasabi ne réécrit jamais un `.crac`. L'édition passe par
  Cracotte (Ouvrir, application par défaut des `.crac`). Un repli de titre
  en mode « aperçu » n'est pas enregistré.
- Liens : `http(s)://` dans le navigateur, `file://` et `crac://` ouverts
  par leur application (chemin relatif au dossier du document, `~/`
  développé) ; `doc://` (manuel de Cracotte) est ignoré.
- Au-delà de 1 Mo, le document s'affiche comme un texte (son début).

## Mode « aperçu »

Espace, **Aperçu** au clic droit ou dans le menu **Fichier** : le fichier
sélectionné occupe toute la zone de droite (zone d'information, liste et
terminal, qui continue masqué). Un bandeau en haut donne le nom, le rang
(« 3 / 12 »), les dimensions et le zoom d'une image, avec les boutons
précédent, suivant et fermer.

- **← / →** : fichier suivant ou précédent qui a un aperçu, en bouclant (après
  le dernier, le premier). Le zoom repart de l'image ajustée.
- **Échap** ou **Espace** : sortie ; la liste montre le dernier fichier vu.
  Changer de dossier, ou de sélection, en sort aussi.
- **Images** (PNG, JPEG, GIF, BMP, WebP, ICO, TIFF) : ajustées à la zone sans
  jamais être agrandies (100 % = un pixel de l'image par pixel de l'écran),
  centrées. La **molette** zoome autour du pointeur (jusqu'à 1600 %) ; plus
  grande que la zone, l'image défile avec les barres ou en la saisissant à la
  souris. Double-clic : taille réelle, ou retour à l'image ajustée. Autour
  d'une image qui ne remplit pas la zone, la vue des fichiers reste visible,
  floutée et assombrie (capture de l'écran à l'entrée, floutée en
  arrière-plan). L'image entière est décodée en arrière-plan ; sa miniature
  s'affiche en attendant.
- **Textes** : comme dans la zone d'information (coloration, retour à la
  ligne du texte courant, changements Git), mais le fichier entier, jusqu'à 256 Ko et
  20 000 lignes. ↑ / ↓, Page préc. / Page suiv., Début / Fin le font défiler.
- **Documents Cracotte** : mis en page par Cracotte (voir plus haut).
- Ont un aperçu : les images ci-dessus (pas le SVG), les fichiers texte, et
  les fichiers de type inconnu (sans extension, comme `Makefile`, ou à
  extension non répertoriée, comme `.go`) sauf quelques extensions sûrement
  binaires (`.pdf`, `.so`, `.docx`…). Un binaire non repéré s'annonce « pas du
  texte ».

## Aide intégrée

*? › Rubriques d'aide* (**F1**) ouvre le manuel dans une fenêtre du système à
part, redimensionnable, disposée comme l'aide HTML de Windows 98 : barre
d'outils (Masquer, Précédent, Suivant, Accueil ; Alt+← / Alt+→), onglets
**Sommaire** (un livre par chapitre du sommaire de `manuel/README.md`, ses
titres `##` comme rubriques), **Index** (titres de toutes les pages, triés
sans tenir compte des accents, filtrés par la saisie) et **Rechercher**
(rubriques qui contiennent tous les mots, sans casse ni accents), page à
droite. Les liens entre chapitres et vers un titre (`#ancre` à la manière de
GitHub) se suivent ; une adresse web s'ouvre par `xdg-open` (`http`, `https`,
`mailto` seulement) ; un lien vers un fichier du dépôt hors du manuel reste
du texte. Les captures tiennent dans la largeur de la page ; un clic les
montre en taille réelle. F1 dans les Préférences ouvre leur chapitre.

Le Markdown et les PNG de `manuel/` sont intégrés au programme par
`build.rs` (table `PAGES` / `IMAGES` dans `OUT_DIR`) : rien à installer à
côté, et l'aide correspond toujours à la version lancée. Les captures sont
des PNG 8 bits (`tout.sh` du skill `manuel` les convertit), environ 1 Mo en
tout. `cargo test` vérifie que chaque lien mène à une page et à un titre
existants, que chaque image citée est intégrée et que chaque image intégrée
est citée.

## Dossiers illustrés

1. Si un dossier contient `folder.jpg`, `folder.png`, `.folder.jpg` ou
   `.folder.png` (dans cet ordre de priorité), cette image apparaît seule dans
   son icône. Les variantes `Folder` et `.JPG` / `.PNG` sont aussi reconnues,
   mais pas `.jpeg` ni les autres mélanges de casse.
2. Sinon (ou si cette image est illisible), l'icône présente jusqu'à quatre
   miniatures : les premières images du dossier par ordre alphabétique, sans
   les fichiers cachés, les SVG ni les sous-dossiers. Au plus douze fichiers sont essayés.
3. Sans image, le dossier reste vide.

Visible dans la vue « Icônes » et la zone d'information ; l'arborescence et la
vue « Détails » gardent l'icône simple. Après avoir changé le contenu d'un
dossier affiché, appuyer sur F5.

## Architecture

```
src/
├── main.rs            fenêtre et lancement
├── completion.rs      propositions de la barre d'adresse (fil d'arrière-plan)
├── apps/              « Ouvrir avec » (fil d'arrière-plan)
│   ├── mime.rs        type MIME : globs2, magic, alias, types parents
│   ├── desktop_entry.rs fichiers .desktop
│   ├── associations.rs  catalogue des applications, mimeapps.list
│   ├── icon_theme.rs  thème d'icônes du bureau : fichier d'une icône nommée
│   ├── icon_image.rs  icône PNG ou SVG ramenée à un carré
│   └── exec.rs        ligne Exec : arguments et codes %f, %U…
├── app/               état global
│   ├── actions.rs     exécution des actions
│   ├── shortcuts.rs   clavier
│   ├── file_actions.rs créer, renommer, supprimer, restaurer
│   ├── clipboard.rs   copier, couper, coller : presse-papiers, conflits
│   ├── appearance.rs  couleurs à l'écran, enregistrement des préférences
│   │                  et de l'affichage des dossiers
│   ├── desktop_colors.rs couleurs du thème appliqué par xfce-plus, suivies
│   ├── view_saving.rs affichage par dossier : .wasabicfg écrits en
│   │                  arrière-plan, folders.conf (FolderViewStore)
│   ├── gitignore.rs   proposer d'ajouter .wasabicfg au .gitignore global
│   ├── launcher.rs    proposer l'AppImage pour le menu des applications
│   ├── branches.rs    changer de branche, en supprimer une (fil à part)
│   ├── properties.rs  fenêtre « Propriétés » : lecture et modifications (fil à part)
│   ├── bookmarks.rs   favoris : lecture, modifications, enregistrement
│   ├── loading.rs     lecture des dossiers en arrière-plan
│   ├── tree_loading.rs lecture de l'arborescence en arrière-plan
│   ├── desktop_dnd.rs glisser-déposer avec les autres applications
│   ├── tasks.rs       actions en arrière-plan, progression, annulation
│   ├── editor.rs      éditeur de texte : terminal en plein écran ou à part
│   └── terminal.rs    terminal : lancement, commandes, synchronisation
├── model/             état sans affichage
│   ├── action.rs      liste des actions possibles
│   ├── clipboard.rs   fichiers du presse-papiers, formats d'échange,
│   │                  réponse aux noms déjà pris (OnConflict)
│   ├── bookmarks.rs   favoris : racines, dossiers, dossiers récents
│   ├── directory.rs   contenu, tri, sélection
│   ├── editor.rs      éditeur de texte de l'utilisateur (réglage)
│   ├── history.rs     précédent / suivant
│   ├── selection.rs   sélection multiple
│   ├── settings.rs    préférences, affichage d'un dossier (FolderView)
│   ├── folder_views.rs affichages en mémoire (lecture seule, en attente)
│   ├── palette.rs     jeux de couleurs (Chicago 95, Redmond97 SE)
│   ├── symfony.rs     démons de la CLI Symfony et leur état
│   ├── yarn.rs        mode et visage du bouton Yarn (compiler, surveiller)
│   ├── integration.rs intégrations d'outils (onglet « Intégrations »)
│   ├── properties.rs  propriétés d'un élément, droits Unix (Mode), modification demandée
│   ├── rename.rs      contrôle d'un nom, règles du renommage en masse, ordre des renommages
│   ├── task.rs        progression d'une action
│   └── terminal.rs    demandes de l'interface au terminal
├── terminal/          session.rs (shell dans un pseudo-terminal, alacritty_terminal),
│                      sync.rs (dossier courant partagé, chemins déposés,
│                      `make` d'une cible, `cargo run`, éditeur, sans affichage)
├── desktop/           dnd/ : glisser-déposer avec les autres applications (XDND :
│                      source dans xdnd.rs ; cible dans incoming.rs, par un
│                      proxy qui remplace winit, avec l'enregistrement direct) ;
│                      clipboard/ : presse-papiers des fichiers (X11, XFixes)
├── fs/                accès disque (sans egui)
│   ├── conf.rs        petits fichiers : lecture si présent, écriture atomique
│   │                  (temporaire neuf, jamais un lien suivi)
│   ├── preferences.rs lecture et écriture des préférences
│   ├── xfce_plus.rs   couleurs du thème appliqué par xfce-plus
│   ├── bookmarks.rs   bookmarks.conf (lecture tolérante, écriture atomique)
│   ├── folder_views.rs .wasabicfg de chaque dossier, folders.conf
│   ├── entry.rs       un fichier et son type
│   ├── reader.rs      lecture des dossiers
│   ├── tree.rs        arborescence
│   ├── path.rs        résolution des chemins
│   ├── completion.rs  autocomplétion : contenu d'un dossier, filtrage
│   ├── operations.rs  déplacement sans écrasement
│   ├── paste.rs       coller : copie ou déplacement, noms déjà pris
│   ├── create.rs      nouveau dossier
│   ├── rename.rs      renommer dans le même dossier, sans écraser
│   ├── removal.rs     corbeille et suppression définitive
│   ├── trash_bin.rs   corbeille personnelle : emplacement, fiches .trashinfo,
│   │                  restauration
│   ├── guard.rs       emplacements protégés
│   ├── properties.rs  propriétés d'un élément ; droits, propriétaire et groupe
│   │                  changés sans suivre de lien
│   ├── accounts.rs    utilisateurs et groupes (/etc/passwd, /etc/group)
│   ├── makefile.rs    cibles du Makefile d'un dossier
│   ├── composer.rs    racine d'un projet PHP (composer.json)
│   ├── cargo.rs       racine d'un projet Rust (Cargo.toml)
│   ├── yarn.rs        racine d'un projet Yarn (yarn.lock)
│   └── opener.rs      xdg-open, lancement d'une application choisie,
│                      programme reconnu et lancé (is_program, run_program),
│                      nouvelle fenêtre de Wasabi (open_new_window)
├── git/               état Git : command.rs, porcelain.rs, repository.rs, marks.rs, badges.rs, file.rs, lines.rs, service.rs ;
│                      branches.rs (liste, git switch, git branch -D, à la demande) ;
│                      excludes.rs (.gitignore global, à la demande)
├── symfony/           serveur et proxy Symfony : cli.rs (commandes, lecture de
│                      l'état), mod.rs (fil d'arrière-plan, relecture régulière),
│                      pid_file.rs (fichier PID obsolète du proxy)
├── yarn/              yarn build et yarn watch : mod.rs (scripts par projet,
│                      fils d'attente, arrêt à la fermeture), job.rs (groupe
│                      de processus, arrêt, dernières lignes de la sortie)
├── help/              aide intégrée (sans egui, sauf images.rs) : embedded.rs
│                      (fichiers inclus par build.rs), markdown.rs (Markdown →
│                      blocs, liens, ancres), search.rs (index, recherche),
│                      images.rs (captures décodées par un fil)
├── preview/           aperçus : read.rs, highlight.rs, service.rs (texte),
│                      diff.rs (lignes et mots changés depuis le commit),
│                      picture.rs (image entière du mode « aperçu »),
│                      document.rs (document Cracotte, lu par sa bibliothèque)
├── thumbnail/         miniatures
│   ├── contents.rs        images qui illustrent un dossier
│   ├── size.rs, uri.rs    formats et nommage
│   ├── store.rs           cache disque freedesktop
│   ├── render.rs          décodage et réduction
│   ├── worker.rs          fils d'arrière-plan
│   └── service.rs         textures en mémoire, utilisé par l'interface
├── ui/                un module par zone de la fenêtre
│   ├── menu_bar.rs, toolbar.rs, address_bar.rs, status_bar.rs
│   ├── tree_panel.rs, dialogs.rs, widgets.rs (dont les menus qui défilent)
│   ├── launcher.rs    menu des applications : question, onglet « Système »
│   ├── preferences.rs fenêtre « Préférences »
│   ├── properties.rs  fenêtre « Propriétés » (Général, Droits)
│   ├── rename.rs      boîte « Renommer » (un élément, ou règle et aperçu)
│   ├── help/          fenêtre « Aide de Wasabi » : mod.rs (fenêtre, historique,
│   │                  barre d'outils), navigation.rs (Sommaire, Index,
│   │                  Rechercher), page.rs (dessin du Markdown)
│   ├── modal.rs       affichage des boîtes de dialogue (fenêtre à part en relief)
│   ├── drag_drop.rs   glisser-déposer
│   ├── git_status.rs  état Git à l'écran
│   ├── commands.rs    commandes communes aux menus, et leur cible
│   ├── shortcut.rs    raccourcis : touches et texte affiché dans les menus
│   ├── clipboard_keys.rs Ctrl+X/C/V rendus à egui dans un champ de saisie
│   ├── bookmarks/     bar.rs (barre des favoris), menu.rs (menus des
│   │                  dossiers, menu « Favoris »), panel.rs (fenêtre de l'étoile)
│   ├── tasks/         window.rs (progression), indicator.rs (barre d'état)
│   ├── terminal/      panneau, grid.rs (dessin), keys.rs (touches → séquences),
│   │                  mouse.rs (souris → séquences xterm)
│   └── content/       info_pane.rs, text_preview.rs, icon_view.rs, details_view.rs, gestures.rs ;
│                      document_preview.rs (rendu de Cracotte, liens) ;
│                      preview_mode/ (mode « aperçu » : backdrop.rs, image.rs, text.rs,
│                      document.rs)
├── theme/             mod.rs (application au style d'egui), metrics.rs (tailles
│                      et marges), skin.rs (couleurs déduites de la palette),
│                      bevel.rs (reliefs), chrome.rs (cadres, boutons, menus),
│                      scrollbar.rs (barres de défilement), tabs.rs (onglets),
│                      terminal.rs (palette du terminal), icons.rs (SVG),
│                      desktop_icons.rs (icônes du bureau), folder.rs (dossiers illustrés)
├── launcher/          AppImage dans le menu des applications : entry.rs (texte
│                      du lanceur), files.rs (fichiers), default_app.rs
│                      (explorateur par défaut, mimeapps.list), xfce.rs
│                      (celui de XFCE, helpers.rc)
├── update/            version.rs, release.rs (dernière version sur GitHub),
│                      install.rs (remplacement de l'AppImage, relance)
└── util/              format.rs (tailles, dates, permissions), worker.rs (fils
                       d'arrière-plan : dernière demande seulement, ou par lots),
                       blur.rs (flou du fond du mode « aperçu »), process.rs
                       (programmes externes bornés dans le temps), shell_env.rs
                       (environnement du shell de l'utilisateur : yarn, symfony)

build.rs               intègre manuel/ (Markdown, PNG) au programme ; son commit
                       et s'il est la version publiée
docs/decisions/        choix de conception et leurs raisons
.github/, .githooks/   CI, publication, Dependabot ; refus des envois directs
deny.toml              failles et licences des dépendances (cargo deny)
manuel/                manuel de l'utilisateur (GitHub et aide intégrée)
packaging/linux/       wasabi.desktop, wasabi.metainfo.xml, install.sh,
                       appimage/ (Dockerfile, package.sh, build.sh, AppRun)
packaging/             release.py (versions, nouveautés, publication),
                       notices.py et notices/ (licences des crates)
```

Les modules de `ui/` ne choisissent aucune couleur : ils passent par
`theme::Skin` et `theme::chrome`, pour que chaque jeu de couleurs
s'applique partout. Les tailles et les marges sont dans `theme/metrics.rs`.

Le flux va dans un seul sens : l'interface lit l'état (`ui::View`), émet des
`Action`, puis `app/actions.rs` les exécute.

### Ajouter une fonctionnalité

Exemple « Renommer » :

1. ajouter `Action::AskRename` et `Action::Rename` dans `model/action.rs`
   (et leurs chemins dans `changes_in`) ;
2. écrire l'opération disque dans `fs/` (sans écraser), et l'ajouter aux
   tâches (`Operation` dans `app/tasks.rs`) si elle peut durer ;
3. la traiter dans `app/file_actions.rs` ;
4. ajouter la commande dans `ui/commands.rs` (menu principal et menus
   contextuels) et le raccourci dans `ui/shortcut.rs` (touches et texte),
   son action dans `app/shortcuts.rs`.

## Icônes

Par défaut, dossiers, lieux, types de fichiers et boutons courants de la barre
d'outils prennent les icônes du thème du bureau (norme freedesktop, trouvé comme
pour « Ouvrir avec »), suivi sans relancer Wasabi. Celles que le thème n'a pas, et
celles qui n'ont pas de nom dans la norme, sont celles de Wasabi. Préférences ›
Affichage › Icônes choisit l'un ou l'autre
([décision 0007](docs/decisions/0007-icones-du-bureau.md)).

Les icônes de Wasabi sont des fichiers SVG dans `assets/icons/`, intégrés à
l'exécutable et convertis à la taille exacte d'affichage (écrans haute densité
compris). Pour en changer une, remplacer le fichier puis recompiler. Pour en
ajouter une, créer le SVG et l'inscrire dans la liste `icons!` de
`src/theme/icons.rs`. Le moteur de rendu (`resvg`) est compilé sans gestion du
texte : convertir les textes en tracés.

Les dossiers illustrés superposent `folder-back.svg`, les images, puis
`folder-front-one.svg` ou `folder-front-many.svg` (même repère de 96 × 96).

Planche de contrôle : `PLANCHE=planche.png cargo test planche -- --ignored`.

## Reprendre le développement avec un agent

`AGENTS.md` décrit le projet et ses règles ; `.agents/skills/` détaille les
procédures (ajout de fonctionnalité, opérations sur les fichiers, thèmes,
aperçus, tests visuels, manuel, livraison, pull requests, publication).
`CONTRIBUTING.md` décrit les branches et les vérifications, `docs/decisions/`
les choix et leurs raisons. Le manuel (`manuel/`) est mis à
jour en même temps que le code. `CLAUDE.md` renvoie vers `AGENTS.md`.

## Limites actuelles

- Miniatures : pas de rendu SVG (une miniature déjà créée par un autre
  programme est affichée) ; GIF animés figés ; fichiers de plus de 100 Mo ignorés.
- Mode « aperçu » : le fond flouté est figé à l'entrée (il ne suit ni un
  redimensionnement, étiré, ni un changement de couleurs) ; GIF animés figés ;
  pas de miniatures SVG ni de vidéos ; une image plus grande que la taille de
  texture de la carte graphique est réduite ; le fichier suivant n'est pas
  préparé à l'avance ; les touches ←/→ ne servent plus à la vue « Icônes »
  pendant l'aperçu. Une suppression depuis l'aperçu en sort.
- La taille de la fenêtre et la largeur de l'arborescence ne sont pas conservées.
- Plusieurs explorateurs ouverts partagent les mêmes fichiers de préférences : le
  dernier changement l'emporte (pour `folders.conf`, le dernier qui enregistre
  écrase les dossiers réglés entre-temps par l'autre).
- Régler l'affichage d'un dossier y écrit `.wasabicfg` : sa date de
  modification change, et le fichier part dans les archives et les
  synchronisations. Il compte parmi les fichiers cachés de la barre d'état.
- Un `.wasabicfg` modifié par un autre programme n'est relu qu'en revenant
  dans le dossier.
- Le `.gitignore` global : seuls les motifs simples sont reconnus (`*`, `?`,
  `**/` en tête, `!`) ; un motif plus savant qui ignorerait déjà `.wasabicfg`
  peut faire poser la question pour rien.
- Les `.wasabicfg` sont écrits un par un : un partage réseau bloqué retient
  l'enregistrement des dossiers suivants (l'affichage reste juste à l'écran).
- Linux uniquement.
- Le rendu passe par X11 (XWayland sur une session Wayland) : en mise à
  l'échelle fractionnaire (125 %, 150 %…), il peut être un peu flou.
- Glisser-déposer avec l'extérieur : seulement des fichiers (`text/uri-list`)
  et l'enregistrement direct des archiveurs (XDS, sans le repli `F` qui
  ferait copier les données par Wasabi) ; essayé sous Xvfb entre deux Wasabi,
  depuis Thunar et depuis Engrampa, pas encore sur un bureau réel.
- Pas encore de Ctrl+Z ; le glisser-déposer interne déplace
  toujours (pas de copie avec Ctrl).
- Coller ne fusionne pas deux dossiers du même nom (remplacer ou garder les
  deux).
- Presse-papiers des fichiers : X11 seulement (hors X11, il reste interne à
  Wasabi) ; son contenu disparaît à la fermeture de Wasabi (pas de
  gestionnaire de presse-papiers pour les fichiers) ; pas de transfert en
  morceaux (`INCR`) vers les autres applications, donc pas au-delà de la
  taille d'une requête X (des dizaines de milliers de fichiers) ; `MULTIPLE`
  et `TIMESTAMP` non proposés. Essayé avec `xclip`, pas encore avec Nautilus,
  Thunar ou Dolphin.
- Corbeille : seule la corbeille personnelle est affichée et vidée ; celles des
  autres disques (`.Trash-<uid>` d'une clé USB) ne le sont pas. Les éléments
  s'affichent sous leur nom dans la corbeille (parfois suffixé, `a.2.txt`) ;
  l'emplacement d'origine et la date ne sont que dans la zone d'informations
  (pas de colonne en vue « Détails »).
- Favoris : pas d'interface d'édition (ordre, dossiers à renommer ou
  supprimer, glisser-déposer) ; un favori vers un dossier disparu reste et
  affiche une erreur quand on l'ouvre. Ils sont enregistrés à chaque
  modification : deux Wasabi ouverts s'écrasent (le dernier l'emporte).
- Pas de vitesse ni de temps restant estimé.
- Propriétés : un seul élément à la fois ; pas de taille totale d'un dossier
  ni d'application des droits à son contenu ; comptes locaux seulement
  (`/etc/passwd`, `/etc/group` : un compte LDAP apparaît par son numéro).
- La position des fenêtres de progression est choisie par le bureau.
- Les dossiers sont lus en arrière-plan : la liste (l'ancien dossier reste
  affiché, « Chargement… » dans la barre d'état au-delà de 0,3 s) comme
  l'arborescence (« Lecture… » sous un nœud lent ; les cases [+] des
  sous-dossiers apparaissent au fur et à mesure).
- L'arborescence n'est pas virtualisée : un nœud déplié de dizaines de milliers
  de sous-dossiers ralentit l'affichage.
- Pas d'actualisation automatique : utiliser F5.
- Autocomplétion : seulement le début des noms (pas de recherche au milieu) ;
  un nom qui n'est pas de l'UTF-8 ou contient un caractère de contrôle n'est
  pas proposé. Le contenu d'un dossier est gardé deux secondes.
- Le type des fichiers affiché est déduit de l'extension et des permissions
  (« Ouvrir avec » et les icônes du bureau utilisent, eux, la base MIME du système).
- Icônes du bureau : thème de GNOME non détecté (réglage dans dconf), icônes XPM non
  lues : celles de Wasabi les remplacent. Les dossiers illustrés et la plupart des
  outils de développement gardent toujours celles de Wasabi.
- « Ouvrir avec » : icônes XPM non lues (place vide), thème d'icônes de
  GNOME non détecté (réglage dans dconf : `hicolor` est utilisé) ; pas de choix d'une
  application hors de la liste, pas de réglage de l'application par défaut
  (se fait dans les réglages du bureau). L'application par défaut affichée
  est celle des `mimeapps.list` ; « Ouvrir » passe par `xdg-open`, qui peut
  en choisir une autre sur certains bureaux. Le catalogue des applications
  est relu au plus toutes les dix secondes.
- Sans installation (`cargo run`), il n'y a pas de lanceur : sous Wayland
  natif, l'icône de fenêtre peut manquer. Voir « Installer ».
- AppImage : déplacée, elle quitte le menu des applications jusqu'à son prochain
  lancement ; publiée pour x86_64 seulement et sans signature ; pas de distribution sans glibc (Alpine). `LD_LIBRARY_PATH`
  (bibliothèques de secours, s'il en faut) et `XDG_DATA_DIRS` passent aux
  programmes lancés depuis Wasabi, terminal compris.
- L'identifiant `wasabi` n'est pas au format « nom de domaine inversé » attendu
  par AppStream et Flathub (`appstreamcli validate` le signale).
- Terminal : onglets dans le panneau seulement (pas de terminaux côte à
  côte, pas de déplacement d'un onglet) ; pas de collage du bouton du milieu
  (sélection primaire de X11) ; police à chasse fixe d'egui, sans gras ni
  italique (le gras éclaircit la couleur) ; emoji et écritures complexes
  approximatifs ; Ctrl+T n'atteint pas le shell (transposition de bash).
- Makefile : cibles lues dans le texte (pas d'`include`, pas de cibles
  calculées par des variables) ; un Makefile modifié est relu avec le dossier
  (F5). Une cible choisie pendant qu'un programme tourne dans le terminal, ou
  sur une ligne entamée, attend que le shell soit libre (Ctrl+U vide la ligne).
- `cargo run` : sans option (ni `--release`, ni `--bin`, ni arguments) ; un
  espace de travail sans paquet à sa racine n'a de bouton que si `cargo run`
  y sait quel programme lancer (sinon `cargo` le dit dans le terminal). Pas de
  bouton d'arrêt : Ctrl+C dans le terminal.
- Serveur et proxy Symfony : l'état est déduit du texte de `server:status`
  et `proxy:status` (« Listening on » / « Not Running ») ; une autre
  formulation d'une future version de la CLI laisserait les boutons grisés.
  Pas d'options (port, `--no-tls`…) : celles du `.symfony.local.yaml` du
  projet s'appliquent. Pas de lien vers l'adresse du serveur ni d'accès à ses
  journaux (`symfony server:log` dans le terminal). L'état est relu toutes les
  trois secondes, même fenêtre en arrière-plan. Seul le fichier PID du proxy
  est vérifié, pas ceux du serveur et de ses « workers ».
- Yarn : seulement `yarn build` et `yarn watch`, sans options ; sortie montrée
  seulement en cas d'échec (quinze dernières lignes). Une surveillance lancée
  hors de Wasabi n'est pas vue ; une surveillance lancée par Wasabi survit s'il
  est tué (SIGKILL, plantage) au lieu d'être fermé.
- Une seule allure ; ni police, ni taille de texte, ni couleurs personnelles ;
  les couleurs du bureau ne sont suivies que si elles viennent de xfce-plus.
- La police est celle fournie par egui, sans police pixelisée. Les
  caractères qu'elle n'a pas (japonais, chinois, coréen, arabe…) sont pris dans
  les polices du système (fontconfig) : il faut en avoir une qui les couvre,
  par exemple `fonts-noto-cjk`. Les emoji restent monochromes et approximatifs
  (police d'egui ; les emoji en couleur ne sont pas pris en charge).
- Aide : pas d'impression ni de copie d'une page, mots trouvés non surlignés,
  captures en « Chicago 95 » quelles que soient les couleurs ; seul le Markdown utilisé
  par le manuel est rendu.
