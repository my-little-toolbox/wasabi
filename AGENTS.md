# AGENTS.md — Wasabi

Explorateur de fichiers Linux en Rust + egui (eframe 0.37), avec la disposition
et l'allure de celui de Windows 98. **Un seul style** à maintenir (`theme/`) ;
l'utilisateur ne choisit que les couleurs (`model/palette.rs`), ou suit celles de
xfce-plus (`fs/xfce_plus.rs`, `app/desktop_colors.rs`, décision 0006). Pas de système
de thèmes, pas de feuilles de style : essayé avec **tartan**, abandonné à sa
demande. Ni Wasabi ni Cracotte n'en dépendent plus.

Le `README.md` décrit les fonctionnalités et le comportement ; `manuel/` est
le manuel de l'utilisateur, illustré ; `docs/decisions/`, les choix de
conception et leurs raisons. Ce fichier dit comment travailler sur le
projet.

## Attentes de l'utilisateur

- Lui répondre **en français** ; interface, commentaires et README en français,
  identifiants du code en anglais.
- Code **bien découpé** : le projet grossit à chaque demande.
- `cargo run` doit fonctionner **du premier coup**.
- Travail directement dans le dépôt : **pas de zip** à produire. `Cargo.lock`
  reste versionné.
- **Linux seulement** pour l'instant : ne pas ajouter Windows ni macOS.
- Miniatures selon la norme freedesktop.

## Commandes

```bash
cargo run -- /un/dossier
cargo fmt --check
cargo clippy --all-targets -- -D warnings    # doit passer sans avertissement
cargo test
```

Édition 2024, `rust-version = "1.95"` (développé avec 1.97). Pas de
`rust-toolchain.toml` : il forcerait un téléchargement chez l'utilisateur.

## Architecture

```
src/app/       état global, exécution des actions, tâches, couleurs, préférences
src/model/     état sans affichage (aucun egui)
src/fs/        accès disque (aucun egui)
src/desktop/   échanges avec le bureau : dnd/ (XDND) ;
               clipboard/ : sélection CLIPBOARD d'X11 pour les fichiers
               (connexion et fil à part, XFixes ; sans egui)
src/thumbnail/ miniatures (cache freedesktop, fils d'arrière-plan)
src/help/      aide intégrée : manuel/ inclus par build.rs (embedded.rs),
               Markdown → blocs (markdown.rs, pulldown-cmark), index et
               recherche (search.rs) ; seul images.rs dépend d'egui
src/preview/   aperçu texte coloré, avec ses changements Git (diff.rs,
               version commitée par git/committed.rs) ; document.rs : document Cracotte lu
               et analysé par la bibliothèque de Cracotte (dépendance
               Git à un commit fixé, sans eframe : décision 0002), rendu par `cracotte::render`
               (ui/content/document_preview.rs) : jamais réimplémenté ici
src/util/      format.rs ; worker.rs : fils requête/réponse (`latest`,
               `deduplicated`), à réutiliser plutôt que recopier ;
               process.rs : programme externe borné dans le temps ;
               shell_env.rs : environnement du shell de l'utilisateur
               (`$SHELL -l -i`, lu une fois, fil d'arrière-plan seulement)
               pour `yarn` et `symfony` (PATH de nvm…), jamais pour `git`
src/apps/      « Ouvrir avec » : type MIME (globs2, magic), .desktop,
               mimeapps.list, ligne Exec, icônes du thème d'icônes du
               bureau ; lu par un fil d'arrière-plan
src/symfony/   serveur et proxy de la CLI Symfony (racine d'un projet PHP :
               composer.json, fs/composer.rs) ; `symfony` lancé par un fil
               d'arrière-plan (util/process.rs, borné dans le temps) ;
               pid_file.rs supprime le PID du proxy qui désigne un autre
               processus (sinon `proxy:stop` le tuerait)
src/yarn/      `yarn build` / `yarn watch` d'un projet Yarn (yarn.lock,
               fs/yarn.rs) : chaque script dans son groupe de processus
               (job.rs), gardé par Wasabi pour l'arrêter ; arrêtés à la
               fermeture (Drop)
src/completion.rs autocomplétion de la barre d'adresse (fil d'arrière-plan ;
               lecture et filtrage dans fs/completion.rs)
src/git/       état Git (lecture, fils d'arrière-plan ; écritures à la
               demande seulement : `git switch` et `git branch -D` depuis le
               menu des branches (branches.rs), ajout de `.wasabicfg` au
               .gitignore global)
src/ui/bookmarks/ favoris : barre, menus, fenêtre de l'étoile (Firefox)
src/update/    mise à jour depuis GitHub : version.rs, release.rs (dernière
               version), install.rs (remplacement de l'AppImage, relance) ;
               affichée par ui/about.rs, décision 0001
src/launcher/  AppImage dans le menu des applications (lanceur, icône,
               explorateur par défaut), par un fil d'arrière-plan ; affichée
               par ui/launcher.rs, décision 0005
src/terminal/  terminaux intégrés : shell en pseudo-terminal (alacritty_terminal,
               son propre fil), dossier partagé avec l'explorateur par le
               terminal actif (sync.rs) ; onglets dans app/terminal.rs
src/ui/        une zone de la fenêtre par module
src/theme/     le style : metrics.rs (tailles, marges), bevel.rs (reliefs),
               icons.rs (SVG de Wasabi) et desktop_icons.rs (thème d'icônes du
               bureau, fil d'arrière-plan : décision 0007),
               skin.rs (couleurs déduites de la palette), chrome.rs (cadres,
               boutons, menus), barres de défilement, onglets, terminal,
               icônes SVG, dossiers illustrés
assets/icons/  icônes SVG originales
packaging/linux/ lanceur .desktop, métadonnées AppStream, install.sh ;
               appimage/ : AppImage construite dans Docker (AlmaLinux 9)
packaging/     release.py : versions et publication ; notices.py : licences
               des crates dans l'AppImage
docs/decisions/ un fichier par sujet : l'état actuel et ses raisons
.github/       CI, publication, dépendances ; .githooks/ : hooks locaux
manuel/        manuel de l'utilisateur (Markdown lu sur GitHub **et** intégré
               au programme comme aide, F1 ; un chapitre par fichier,
               captures PNG 8 bits dans manuel/images/)
```

Flux à sens unique : `ui` lit `ui::View` (lecture seule), émet des
`model::Action`, `app/actions.rs` les exécute. Un widget ne modifie jamais
l'état métier ; seul `ui::UiState` (état purement visuel) est mutable.

Un fichier `.rs` non déclaré par `mod` n'est jamais compilé ni testé : la
revue du 30/11/2026 en a trouvé trois, morts et divergents. Après un
déplacement de code, supprimer l'ancien fichier.

## Règles à ne pas casser

1. **Aucune perte de données** : rien n'est écrasé, une suppression
   définitive est confirmée (pas la mise à la corbeille, qui se restaure),
   toute suppression respecte `fs/guard.rs` (voir le skill `operations-fichiers`).
   Toute commande sur les fichiers existe dans le menu principal, au clic droit
   et au clavier (`ui/commands.rs`, `ui/shortcut.rs`, `app/shortcuts.rs`).
   Une action qui ajoute ou retire un élément déclare ses chemins dans
   `Action::changes_in` (refus dans la corbeille). Un fichier de Wasabi
   s'écrit par `fs/conf.rs` (jamais `File::create` sur un temporaire).
2. **L'interface ne bloque pas** : copies, miniatures et aperçus hors du fil
   principal ; un dossier se lit par `app/loading.rs` (jamais
   `Directory::load` dans le fil de l'interface), l'arborescence par
   `app/tree_loading.rs` (`TreeNode` ne lit jamais le disque). Un dossier peut
   avoir des dizaines de milliers d'enfants : pas de recherche linéaire par
   enfant dans le fil de l'interface.
3. **Aucune couleur ni marge en dur dans `ui/`** : les couleurs par
   `theme::Skin`, le dessin par `theme::chrome`, les tailles et marges dans
   `theme/metrics.rs`. Texte sur un panneau, un bouton, un menu : `text`,
   `weak_text` ; sur une liste ou un champ : `field_text`, `weak_field_text`
   (`chrome::field_text`, `widgets::line_edit`). Vérifier avec `chicago-95`,
   un jeu sombre (`dusk-blue`) et `underwater` (texte blanc sur les fenêtres,
   noir dans les listes).
4. Icônes **originales** en SVG : ne pas reproduire celles de Microsoft, ni
   copier dans le dépôt (captures comprises) celles d'un thème du bureau.
5. `git` ne se lance que par `git/command.rs`, qui empêche la configuration d'un
   dépôt d'exécuter des programmes. Toute nouvelle sous-commande doit respecter
   le test `never_runs_programs_named_by_the_repository`.
6. Le terminal ne tape **jamais** dans le shell en dehors de
   `terminal/sync.rs` : un `cd` seulement quand le shell attend une commande
   depuis `IDLE_DELAY`, ligne non entamée, chemin entre guillemets et sans
   caractère de contrôle ; des chemins déposés (`dropped_paths`) sans Entrée
   ni caractère de contrôle, quotés si besoin (tests dans ce fichier).
7. Un nouveau réglage persistant s'ajoute à `Settings` **et** à
   `fs/preferences.rs` (`parse` et `serialize`). Un réglage propre à chaque
   dossier va dans `FolderView` et `fs/folder_views.rs` (fichier `.wasabicfg`
   du dossier, lu par `app/loading.rs`, écrit par `app/view_saving.rs` :
   jamais dans le fil de l'interface).
8. Toute boîte de dialogue passe par `ui/modal.rs` (`modal::show`), jamais
   `Modal` ou `Window` d'egui directement : fenêtre du système à part, à la
   taille de son contenu, ni redimensionnable ni réductible, fenêtre
   principale bloquée. Son contenu n'est dessiné qu'une fois par image : pas
   de `Grid`. Ne sont pas des boîtes de dialogue : « Préférences »,
   « Propriétés », tâches, aide (toujours à part), bulle « Nouveau favori »,
   mode « aperçu ».
9. **Le manuel suit le code** : toute modification visible par
   l'utilisateur (fonction, menu, raccourci, réglage, couleurs, icône, limite)
   met à jour `manuel/` dans la même livraison, captures comprises (skill
   `manuel`). Chemins relatifs uniquement : il est lu sur GitHub et dans
   l'aide intégrée ; `cargo test` vérifie ses liens, ancres et images.

## Skills

Lire le `SKILL.md` concerné avant de travailler (dossier `.agents/skills/`,
aussi visible sous `.claude/skills`).

| Skill | Quand |
|---|---|
| `ajouter-fonctionnalite` | nouvelle action, menu, raccourci, réglage |
| `operations-fichiers` | copier, déplacer, supprimer, renommer, progression |
| `interface-themes-icones` | tout dessin, thème, icône, API egui 0.37 |
| `apercus-miniatures` | miniatures, dossiers illustrés, aperçu texte |
| `test-visuel` | contrôler l'interface sans écran |
| `manuel` | manuel utilisateur et ses captures : à chaque changement visible |
| `verifier-livrer` | avant toute livraison |
| `pull-request` | issue, branche, commit, pull request, CI, fusion |
| `release` | publier une version, construire l'AppImage |

## État au 28/12/2026

Cet historique s'arrête à la version 0.54.0 : ensuite, les pull requests et les
nouveautés de chaque version publiée, et `docs/decisions/` pour les choix.

Historique des demandes, dans l'ordre : explorateur de base ; aperçu d'image ;
miniatures et tailles d'icônes ; dossiers avec `folder.jpg` ; dossiers avec
miniatures ; sélection multiple et glisser-déposer ; fenêtre de progression et
suivi dans la barre d'état ; icônes SVG ; thèmes et préférences ; aperçu texte ;
nouveau dossier, suppression, couper/coller et glisser depuis l'arborescence ; état Git (barre d'état et fichier sélectionné) ;
badge sur les dossiers-dépôts et pastilles (orange : non indexé ;
verte : indexé ou commité non poussé) ; renommage en « Wasabi » (ex « Explorateur 98 ») ;
fond du badge de dépôt orange s'il y a des commits à pousser, gris sinon
(puis orange dès qu'il y a des changements, même non commités) ;
revue complète et assainissement (sûreté des déplacements entre disques et de
la corbeille, `git` borné dans le temps et isolé de l'environnement, couleurs
via `Skin`, Ctrl+Maj+C) ; lecture des dossiers en arrière-plan ; presse-papiers du système (fonctionnalité
`clipboard` d'eframe, absente jusque-là) ; Unicode (fonctionnalité `system_fonts`
d'eframe : polices du système pour le japonais, l'arabe…) ; arborescence lue en
arrière-plan ; glisser-déposer avec les autres applications (XDND, X11 forcé) ; installation
(lanceur `.desktop`, métadonnées AppStream, `packaging/linux/install.sh` ;
le nom du lanceur et de l'icône doit rester l'`APP_ID` de `main.rs`, un test
le vérifie) ; zone d'informations : grande icône à défaut de miniature, ciel
nuageux en haut à gauche façon Windows 98 (nuit en thème sombre) ; thèmes
écrits par l'utilisateur (`~/.config/wasabi/themes/<id>/theme.conf` et
`icons/*.svg`, héritage `base=`, « Recharger les thèmes ») ; terminal
intégré sous la liste des fichiers (Ctrl+T, bouton, menu ; lancé au premier
affichage, continue masqué ; dossier courant suivi dans les deux sens ;
prend le clavier à l'affichage ; couleurs `terminal_*` dans les thèmes ;
dossier relu à la fin de chaque commande tapée) ; colonne « Lignes Git » (+/-)
en vue « Détails », lue en arrière-plan (`git/lines.rs`) ; affichage (vue,
taille d'icônes, tri) retenu dans un `.wasabicfg` caché de chaque dossier,
seulement ce qui diffère des valeurs par défaut (`folders.conf` pour les
dossiers en lecture seule ; `fs/folder_views.rs`, `app/view_saving.rs` ;
`Settings::view` est celui du dossier courant, hors de `preferences.conf`) ;
proposition d'ajouter `.wasabicfg` au `.gitignore` global (`git/excludes.rs`,
`app/gitignore.rs`) ; flèche ▾ à côté du bouton « Affichage » pour choisir
en un clic ; arborescence à partir du dossier personnel par défaut (racine
« Dossier personnel », icône `home.svg`), complète (`/`) au choix
(Affichage › Arborescence complète, réglage `full_tree`), branches ouvertes
conservées (`TreeNode::into_subtree` et `graft`) ; corbeille (d'abord une entrée fixe,
puis une racine de l'arborescence), contenu affiché comme un dossier
(`~/.local/share/Trash/files`, `fs/trash_bin.rs`), vidage (tâche
`Operation::EmptyTrash`, Ctrl+Maj+Suppr), suppression définitive seulement à
l'intérieur (fiche `.trashinfo` supprimée avec l'élément ; déposer, créer,
couper y sont refusés) ; restauration (Ctrl+R, `trash_bin::restore`,
`operations::move_as`, tâche `Operation::Restore`, jamais d'écrasement) ;
corbeille intégrée à l'arborescence comme une racine de plus (`places()` dans
`ui/tree_panel.rs`, prévu pour les médias amovibles : CD, disquette, USB),
dépôt dessus = mise à la corbeille ; barres de défilement de Windows 95 en
thème en relief (`theme/scrollbar.rs`, par-dessus celles d'egui rendues
inertes ; toute zone de défilement passe par `chrome::scroll_area`) ;
autocomplétion de la barre d'adresse (`CompletionPopup` d'egui, dix
propositions au plus, lues et filtrées par `completion.rs` hors du fil de
l'interface ; Tab complète, Entrée prend la proposition choisie aux flèches
ou si la saisie n'existe pas ; `chrome::with_selection_text` pour le texte
de la ligne choisie quand un thème fixe la couleur du texte) ; favoris
comme dans Firefox (`model/bookmarks.rs`, `fs/bookmarks.rs` →
`bookmarks.conf`, `app/bookmarks.rs`, `ui/bookmarks/` : barre sous
l'adresse, menu « Favoris », étoile au bout de la barre d'adresse et sa
fenêtre « Nouveau favori » ; trois racines fixes, dossiers récents, Ctrl+D,
Ctrl+Maj+B ; **pas d'interface d'édition**, demandée pour plus tard) ;
colonnes de la vue « Détails » redimensionnables (bord droit de l'en-tête,
`ColumnWidths` dans `FolderView`, clés `width_*` du `.wasabicfg` ; largeur
suivie dans `UiState::column_resize`, enregistrée au relâchement par
`Action::SetColumnWidth`) ; vue, taille d'icônes et tri descendants (un
dossier sans les siens hérite du parent le plus proche qui en a, largeurs
exclues : `SavedView` et `inherited` dans `model/folder_views.rs`,
`ViewChain` dans `app/loading.rs`, `inherited_view` de l'application ;
`view=` toujours écrit pour une vue propre) ; fenêtre « Préférences »
(Affichage › Préférences…, Ctrl+, ; `ui/preferences.rs`) : thème et
arborescence complète quittent le menu « Affichage », la barre des favoris
n'y est plus en double (reste dans « Favoris ») ; fichiers cachés gardent
leur entrée ; proposition `.gitignore` réactivable
(`Action::SetGitignoreDeclined`) ; `chrome::dialog_controls` rend cases et
radios visibles en relief ; fichiers déposés sur le terminal : chemins écrits
sur la ligne en cours sans Entrée (`sync::dropped_paths`,
`drag_drop::offer_terminal`, `UiState::terminal_drop`,
`TerminalCommand::InsertPaths`) ; « Ouvrir avec » au clic droit, comme
Thunar (`src/apps/` : type MIME par la base freedesktop et `tree_magic_mini`,
`.desktop`, `mimeapps.list` et `defaults.list` ; défaut, puis les autres par
ordre alphabétique ; `Action::OpenWith`, `opener::open_with`, Exec sans
shell) ; icône de chaque application dans ce sous-menu (thème d'icônes du
bureau, norme « Icon Theme » : `apps/icon_theme.rs`, décodage par le fil
dans `apps/icon_image.rs`, textures dans `Applications::icon`) ; mode « aperçu » (Espace, clic droit,
menu Fichier ; `UiState::preview`, `ui/content/preview_mode/`,
`app/preview.rs`) : image ou texte sur toute la zone de droite, ←/→ en
boucle parmi les fichiers qui ont un aperçu (`preview::kind`,
`Directory::cycle`), image entière par `preview/picture.rs`, zoom à la
molette, fond = capture d'écran floutée (`util/blur.rs`), texte entier
jusqu'à 256 Ko (`TextPreviews::full`) ; bouton « Makefile » dans la barre
d'outils si le dossier en a un, qui déplie toujours la liste des cibles
(`fs/makefile.rs`, lu par `app/loading.rs` dans `Directory::makefile`) ;
une cible choisie lance `make <cible>` dans le terminal
(`Action::RunMake`, `DirectorySync::run_make`, `sync::make_command` ;
`Session::shell_is_idle` attend la première invite) ; menus trop hauts pour
la fenêtre qui défilent (`widgets::menu_body`, tout menu passe par
`ui::widgets`, fermés seulement par un clic à l'extérieur ou une entrée) ;
thème en relief façon menus de Windows 98 : menus, listes déroulantes et
boutons en relief, sous-menus collés, aucune ombre, élément survolé blanc sur
bleu (clés `menu_selection`, `menu_selection_text` ; `chrome::menu_style`,
`chrome::popup_bevel`, `chrome::button`) ; entrées de menu plus aérées,
cases et choix surlignés comme les autres entrées, case et bouton radio façon Windows 98
(`chrome::menu_toggle`) ; « Préférences » dans une fenêtre du système à
part, non modale (`preferences::window`, `show_viewport_immediate` comme les
fenêtres des tâches), de taille fixe, sans bouton pour la réduire ni
l'agrandir ; plus d'air dans les boutons de dialogue
(`chrome::BUTTON_PADDING`, `BUTTON_MIN_WIDTH`) ; en thème en relief, tout
affichage modal dont la forme n'a pas été demandée telle quelle s'ouvre dans
une fenêtre du système à part, de taille fixe, sans bouton pour la réduire
ni l'agrandir (`ui/modal.rs` ; thèmes plats inchangés ; hors mode
« aperçu ») ; « Préférences » en onglets (Thème, Affichage, Git ;
`chrome::tabs` → `theme/tabs.rs`, onglets de Windows 98 en relief ;
Ctrl+Tab, Ctrl+Pg. suiv./préc. ; `UiState::preferences_tab`) ; boutons
« Serveur » et « Proxy » de la CLI Symfony à droite de la barre d'outils
à la racine d'un projet PHP seulement (`composer.json` dans le dossier :
`fs/composer.rs`, `Directory::php_project`) ; icône `play`/`stop` selon
l'état, avec un petit éléphant (`php-elephant.svg`, `Face::badge` dans
`ui/toolbar.rs`), grisée pendant la commande
(`DaemonState`, `model/symfony.rs`) ; `server:start --daemon`,
`proxy:start`, `*:stop` par `Action::Symfony` → `symfony/` (fil
d'arrière-plan, état relu après chaque commande et toutes les 3 s ;
`util/process.rs`, partagé avec `git/command.rs`) ; fichier PID du proxy
resté après un redémarrage supprimé s'il ne désigne pas un
`symfony … proxy:start` (`symfony/pid_file.rs`, avant chaque appel au
proxy) ; onglet « Intégrations » des préférences, une case par outil
(« PHP / Symfony », cochée par défaut ; `model/integration.rs` :
`Integration`, `Settings::integrations`, clés `integration.<id>=` de
`preferences.conf`, `Action::SetIntegration`). D'autres outils de ce type
viendront : chacun est une variante d'`Integration` (id, libellé,
description), sa case et son enregistrement suivent ; ses boutons et ses
fils ne travaillent que si elle est active. Un réglage
de `preferences.conf` s'ajoute à cette fenêtre, dans l'onglet qui
convient ; bouton « Lancer » (icône `play` et petit crabe,
`rust-crab.svg`) tout au bout de la barre d'outils à la racine d'un projet
Rust (`Cargo.toml` : `fs/cargo.rs`, `Directory::rust_project`), qui tape
`cargo run` dans le terminal comme une cible du Makefile
(`Action::CargoRun`, `sync::Job` généralise la commande en attente,
`sync::cargo_command` ; intégration `Integration::Cargo`, id `cargo`) ;
manuel intégré comme une aide HTML de Windows 98 (*? › Rubriques d'aide*,
F1 ; `Action::ShowHelp`, `UiState::help`, `ui/help/` : fenêtre du système à
part, redimensionnable ; onglets Sommaire, Index, Rechercher ; liens web par
`Action::OpenUrl` ; F1 dans les Préférences ouvre leur chapitre) ; le
manuel et ses captures sont inclus par `build.rs` ; captures converties en
PNG 8 bits par `tout.sh` (3,1 → 1 Mo, toutes gardées, taille inchangée) ;
terminal en plein écran sur toute la zone de droite (bouton de sa barre de
titre, double-clic sur celle-ci, *Affichage › Terminal en plein écran*,
Ctrl+Maj+T ; `TerminalState::maximized`, `Action::ToggleTerminalMaximized`,
`set_terminal_maximized` ; masquer le terminal l'annule, l'aperçu ne s'ouvre
pas pendant ce temps), qui sert aussi à l'éditeur en ligne de commande ;
souris transmise aux programmes du terminal qui la demandent (htop, mc,
tmux ; `ui/terminal/mouse.rs` : protocole xterm, modes 1000/1002/1003,
codages SGR, UTF-8, d'origine ; Maj garde la sélection ;
`UiState::terminal_mouse`) ; infobulles de Windows 98 en thème en relief
(jaune pâle, contour noir, angles droits : clés `tooltip`, `tooltip_text`,
`chrome::tooltip_frame` ; toute infobulle par `widgets::Hint::hint` ou
`widgets::truncated_label`, test `every_tooltip_follows_the_theme`) ;
éditeur de texte de l'utilisateur (onglet « Éditeur » des préférences :
commande, `nano` par défaut, et case « Lancer dans le terminal », cochée ;
`model/editor.rs`, `Settings::editor`, clés `editor=` et
`editor_in_terminal=`, champ saisi dans `UiState::editor_draft` et
enregistré quand il perd le clavier) : bouton « Éditeur » après
« Terminal », Ctrl+E, *Fichier › Ouvrir avec l'éditeur*, « Ouvrir avec
l'éditeur » au clic droit sur un fichier (`MenuTarget::edit`) ;
`Action::OpenInEditor` (sélection de la liste, depuis le dossier affiché,
`commands::open_in_editor`) → `app/editor.rs` : dans le terminal en plein
écran (`sync::Job::Editor`, `sync::editor_command`) ou à part, sans shell
(`opener::open_in_editor`) ; jamais dans la corbeille. Le terminal reste en
plein écran à la sortie de l'éditeur ; bouton Yarn à la racine d'un projet
qui a un `yarn.lock` (`fs/yarn.rs`, `Directory::yarn_project`, intégration
`Integration::Yarn`, id `yarn`, **expérimentale** : désactivée par défaut,
« (expérimental) » dans les préférences ; `Integration::experimental`,
`Integrations` ne retient que ce qui diffère du défaut), entre Symfony et Cargo, avec un petit chat
à la pelote (`yarn-cat.svg`) : « Compiler » (`hammer.svg`, `yarn build`) par
défaut ; flèche ▾ pour passer en « Surveiller » (`infinity.svg`,
`yarn watch`), où le bouton montre « Arrêter » (`stop.svg`) tant que la
surveillance tourne ; revenir à « Compiler » l'arrête avant de compiler
(`model/yarn.rs` : `YarnStatus`, `face`, `click`, `choose` ;
`Action::Yarn`, `src/yarn/` : processus gardés par Wasabi, groupe tué par
SIGTERM puis SIGKILL, échec signalé avec les dernières lignes, dossier relu
après un build) ; `yarn` et `symfony` reçoivent l'environnement du shell de
l'utilisateur (`util/shell_env.rs`), faute de quoi Wasabi lancé depuis le
menu ne trouvait pas le `yarn` de nvm ; icône des documents de Cracotte
(`.crac`, texte : `file-cracotte.svg`, page blanche et logo de Cracotte,
la même que celle installée par Cracotte ; `Icon::for_entry`,
`FileEntry::is_cracotte`, libellé « Document Cracotte ») ; thèmes communs
avec Cracotte par **tartan** (`../tartan`) : `theme.conf` retiré (anciens
thèmes de l'utilisateur signalés, jamais touchés ; plus d'icônes de
remplacement), `theme=chicago95` lu comme `chicago/95`, reliefs, marges,
taille du texte, barres de défilement et rendu de chaque boîte de dialogue
lus dans le CSS ; Chicago 95 identique au pixel près (sauf la pointe des
petites flèches, qu'egui n'affichait pas : tartan dessine les flèches en
maillage) ; CDE comme le Cracotte d'avant tartan, validé par
l'utilisateur (reliefs de 2 points, menus bleu canard, entrée choisie
enfoncée, flèches `tartan::arrow`, boutons de barre d'outils en relief :
`chrome::toolbar_button`) ; aperçu des documents de Cracotte (`.crac`)
par le moteur de rendu de Cracotte, sans le réimplémenter (dépendance
`cracotte`, `default-features = false` : la bibliothèque seule ;
`preview::is_document`, `PreviewKind::Document`, `preview/document.rs`,
`ui/content/document_preview.rs`, `preview_mode/document.rs`) : début
inerte dans la zone d'information, en texte réduit (`DocTheme::text_size`
de Cracotte, ajouté pour cela), document entier en mode « aperçu »
(titres repliables, liens) ; **affichage seulement**, l'édition passe
toujours par Cracotte, Wasabi n'écrit jamais un `.crac` ; copier / couper /
coller de fichiers, dans Wasabi et avec les autres applications : Ctrl+C,
Ctrl+X, Ctrl+V, *Édition* et clic droit (`Action::Copy`, `Cut`, `Paste`,
`PasteFiles` ; `app/clipboard.rs`) ; presse-papiers du bureau par
`desktop/clipboard/` (Wasabi détient `CLIPBOARD` : `x-special/gnome-copied-files`,
`text/uri-list` + `application/x-kde-cutselection`, chemins en texte ; il lit
les deux premiers chez les autres, fil à part, `INCR` en lecture ; XFixes
pour griser « Coller » ; `model/clipboard.rs` : `FileClip`, formats) ;
`clipboard_shortcuts: false` dans `main.rs` : Ctrl+X/C/V arrivent comme des
touches, `ui/clipboard_keys.rs` les rend à egui quand un widget a le clavier
(champ, terminal ; à appeler au début de chaque fenêtre à part qui a un
champ, et `ui/modal.rs` le fait) ; tâche `Operation::Paste` (copie ou
déplacement, remplace `Move`) → `fs/paste.rs` (copie dans un temporaire puis
renommage sans écrasement ; copie sur place : « nom (copie) ») ; noms déjà
pris cherchés par un fil (`paste::conflicts`), boîte `wasabi-modal-paste`
(`dialogs::ConfirmPaste`) : Remplacer (l'élément en place à la corbeille,
après la copie), Garder les deux (Entrée), Ignorer (`OnConflict`) ; collés
sélectionnés (`Report::placed`) ; coupés collés une fois (presse-papiers vidé) ; aperçu texte avec les
changements Git comme GitHub/GitLab (zone d'informations et mode
« aperçu ») : lignes ajoutées sur fond vert, retirées sur fond rouge à
leur place, filet au bord gauche, texte changé d'une ligne surligné plus
fort (`git/committed.rs` : `HEAD:<chemin>` par `cat-file blob`, sans
filtre ; `preview/diff.rs` : Myers de `similar`, lignes d'un bloc
appariées une à une, mots si ratio ≥ 0,5 ; `Highlighter::changes`,
`Snippet::changes`, `Span::changed` ; couleurs `Skin::diff_colors` ;
`text_preview::paint_changes` ; `TextPreviews::revise` au retour sur la
fenêtre) ; menu des branches au clic sur l'état Git de la barre d'état
(flèche ▴, `git_status::branch_menu`) : branches locales lues à
l'ouverture (`git/branches.rs`, `GitService::branches`), clic = `git switch
--no-guess` (dossier relu, ou plus proche parent existant), poubelle
(`Atom::custom` au bout de l'entrée) = `git branch -D` après la boîte
`wasabi-modal-delete-branch` (avertit si des commits seraient perdus :
`Branch::unmerged`) ; commandes dans un fil (`app/branches.rs`,
`Git::try_run` rend le message d'erreur de Git), crochets jamais lancés ;
extraction par glisser-déposer depuis Engrampa / File Roller, qui ne
proposent que l'enregistrement direct (XDS, `XdndDirectSave0`) que winit
refusait : `XdndProxy` posé sur la fenêtre, une fenêtre invisible de notre
connexion reçoit **tous** les dépôts à la place de winit
(`desktop/dnd/incoming.rs` : `text/uri-list` comme avant, XDS : nom libre
choisi dans le dossier visé, jamais d'écrasement, l'archiveur demande
lui-même ; réponses `S`/`E`/`F`, `F` refusé ; délai de 10 s) ; la source
XDND de Wasabi suit à son tour le proxy d'une cible ; `Drag::origin`
(`Origin::Internal`, `External`, `DirectSave`), `Action::DirectSave`,
`app/desktop_dnd.rs` : état du glisser externe donné par le proxy (winit en
secours), dossier relu jusqu'à 20 s après une extraction ; double-clic (ou Entrée)
sur un programme : lancé à part, sans shell ni terminal (`opener::run_program` ;
le terminal intégré n'a qu'un shell, il ne doit pas être monopolisé :
des onglets seraient à ajouter avant), seulement s'il est exécutable
**et** binaire ELF ou script `#!` (`opener::is_program` : une clé FAT rend
tout exécutable), jamais depuis la corbeille ; nouvelle fenêtre (Ctrl+N,
*Fichier › Nouvelle fenêtre*, clic droit dans une zone vide) : une autre
instance de Wasabi (`current_exe`) ouverte sur le dossier affiché
(`Action::NewWindow`, `opener::open_new_window`) ; fenêtre « Propriétés »
comme dans les autres explorateurs (Alt+Entrée, *Fichier › Propriétés*,
dernière entrée de chaque menu contextuel ; élément choisi, ou dossier
affiché sans sélection, un seul : `commands::properties`,
`Action::ShowProperties`) : fenêtre du système à part comme
« Préférences » (`ui/properties.rs`, `UiState::properties`, brouillon des
valeurs jusqu'à OK / Appliquer), onglets Général (type, taille ou nombre
d'éléments, dates) et Droits (propriétaire : root seulement ; groupe parmi
ceux de l'utilisateur ; cases lecture/écriture/exécution, bits spéciaux
gardés : `model/properties.rs`, `Mode`, `Change`) ; lecture et
`Action::SetProperties` par un fil (`app/properties.rs`,
`fs/properties.rs` : `O_PATH | O_NOFOLLOW`, identité disque + inode + date de création
vérifiée, jamais un lien ni la corbeille ; comptes : `fs/accounts.rs`) ;
F1 ouvre son chapitre (`HelpState::show` accepte `page.md#titre`) ;
renommer (F2, *Fichier › Renommer…*, clic droit ; jamais dans la
corbeille) : boîte `wasabi-modal-rename` (`ui/rename.rs`), un nom saisi
(nom sans extension choisi d'emblée : `widgets::text_field_selecting`) ou,
pour une sélection, « Renommer en masse… » : règle Remplacer / Ajouter /
Numéroter / Casse, extension gardée sauf case cochée, aperçu des noms
(`model/rename.rs` : `check_name`, partagé avec `fs/create.rs`, `Rule`,
`Plan` : nom pris, en double, invalide, boucle ; chaînes dans l'ordre) ;
`Action::AskRename`, `Action::Rename` → tâche `Operation::Rename` →
`fs/rename.rs` (`operations::move_as`, casse seule sur FAT par un nom
temporaire) ; renommés sélectionnés (`Report::placed`), dossier affiché
suivi (`follow_moves`). Pas de `Grid` d'egui dans une boîte : en fenêtre
à part, `tartan::modal` n'accepte qu'une passe par image (plantage).
Mise à la corbeille sans confirmation (Suppr, menus, dépôt sur
« Corbeille » : `ask_delete` lance la tâche) ; la boîte
`wasabi-modal-delete` ne sert plus qu'à la suppression définitive ;
AppImage reprise de Kernal Studio (`packaging/linux/appimage/package.sh`,
Docker seul requis) : conteneur AlmaLinux 9 (glibc 2.34, Rust de la
distribution), runtime type2 statique fixé par SHA-256, squashfs ajouté
au runtime sans appimagetool ; `../tartan` et `../cracotte` montés en
lecture seule ; bibliothèques dlopen de winit en secours (`AppRun` ne les
met dans `LD_LIBRARY_PATH` que si le système en manque) ; thèmes tartan
dans `usr/share/tartan`, ajouté en fin de `XDG_DATA_DIRS` ; lanceur à la
racine seulement (pas de `usr/share/applications` : Wasabi ne se
propose pas dans « Ouvrir avec ») ; « Nouvelle fenêtre » relance
`$APPIMAGE` quand l'exécutable est dans `$APPDIR`
(`opener::appimage_file`). Essayée sous Xvfb dans Debian 12, Ubuntu
22.04 et 26.04, AlmaLinux 9, Fedora et Arch (bibliothèques de secours,
Chicago 95 embarqué) et par montage FUSE sur l'hôte. Dans Docker,
`--appimage-extract-and-run` est tué en écrivant sur l'overlay : essayer
avec `--tmpfs /tmp:exec` ; plusieurs terminaux, un onglet chacun dans la
barre de titre du panneau (« + », *Affichage › Nouveau terminal*,
Ctrl+Maj+Entrée ; Ctrl+Pg. suiv./préc., Ctrl+Maj+W dans le terminal ;
boîte `wasabi-modal-close-terminal` si un programme y tourne :
`Session::is_busy`, `foreground_program`) : `TerminalState` (`Tab`,
`TerminalId`, `active`), `ui::Terminals` ; seul l'actif suit l'explorateur
(`DirectorySync::update` avec `None` pour les autres, `follow` au retour,
qui emmène l'explorateur dans son dossier) ; `run_job` (Makefile, `cargo
run`, éditeur) va dans l'actif, ou un nouveau terminal s'il est occupé
(`Tab::is_busy` : programme au premier plan ou `DirectorySync::is_occupied`) ;
éléments cachés toujours affichés (champ de l'onglet « Affichage » des
préférences, noms exacts séparés par des virgules : `model/always_shown.rs`,
clé `always_shown=`, `Action::SetAlwaysShown`, `UiState::always_shown_draft`) :
liste, arborescence et complétion passent par `Settings::shows_hidden(nom)`,
jamais par `show_hidden` seul ; `tree::Subdirs::Hidden` garde les noms pour
la case [+] ;
fin des thèmes (0.52.0) : tartan, clair, sombre, automatique, CDE et la
lecture du thème du bureau sont retirés ; Chicago 95 réintégré comme
style unique (tout ce qui précède sur `theme.conf`, tartan, `Skin::parts`,
`skin.beveled`, « thème en relief » ou plat est de l'histoire), avec 43 jeux de couleurs
(`model/palette.rs` : Chicago 95 et les 42 préréglages de Redmond97 SE, sans
l'allure XP, refusée), onglet « Couleurs » des préférences,
`Action::SetPalette`, clé `palette=` (`theme=` ignorée) ; texte des fenêtres
et texte des listes distincts (`Skin::text`, `Skin::field_text`), contraste
de 4,5 au moins vérifié par un test (texte blanc pour Dangerous Creatures,
Mystery et Underwater, illisibles à l'origine) ; terminal toujours en
palette MS-DOS ; captures du manuel en parallèle, chacune sur un écran
virtuel libre ; champs de saisie tous en creux (0.53.0 : `widgets::line_edit`,
`widgets::number_field`, test `every_field_is_sunken`) ; cases et boutons radio des boîtes de
dialogue creusés comme ceux des menus (0.54.0 : `chrome::check_box`,
`radio_value`, `dialog_toggle`, à la place de `dialog_controls` ; test
`every_toggle_is_sunken`).
Toutes sont livrées.

**Jamais testé** : glisser-déposer sur un vrai bureau (essayé sous Xvfb avec
Thunar et Engrampa),
presse-papiers des fichiers avec un vrai gestionnaire (essayé avec `xclip`), Wayland, vrai bureau GNOME/KDE, clé USB réelle, `xdg-open`
réel, écran haute densité, icône de fenêtre dans la barre des tâches, lanceur
installé dans un vrai menu d'applications. Les essais
ont eu lieu sous Xvfb (X11 sans gestionnaire de fenêtres).

**Limites** : voir la fin du README.

**Pistes proposées, non demandées** : « Autre application… » dans « Ouvrir
avec », renommer dans « Propriétés », expressions régulières dans le
renommage en masse, taille totale d'un dossier et
droits appliqués à son contenu dans « Propriétés », propriétés de plusieurs
éléments, copie au glisser-déposer
(Ctrl), fusion de dossiers en collant, corbeilles des autres disques, colonne « Emplacement
d'origine » en vue « Détails », Ctrl+Z, zone
d'information redimensionnable, miniatures SVG, paquets `.deb`/`.rpm`
(`cargo-deb`).
Ne pas les implémenter sans demande.

## Dépôt et méthode

- **Jamais de commit ni d'envoi sur `master`** (version publiée) **ni sur
  `develop`** (prochaine version) : issue, branche depuis `develop`, pull request
  vers `develop` (skill `pull-request`). `master` ne reçoit que des publications
  (skill `release`). Les deux sont protégées sur GitHub.
- Ne pas committer, pousser, fusionner ni publier sans demande.
- Le numéro de version ne change que par `packaging/release.py`.
- Un choix qui engage s'écrit dans `docs/decisions/`, dans la même pull request.
