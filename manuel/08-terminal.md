# 8. Le terminal intégré

[← Sommaire](README.md) · [← Précédent](07-favoris.md) · [Suivant →](09-outils-developpement.md)

Le bouton **Terminal** de la barre d'outils, *Affichage › Terminal* ou
**Ctrl+T** ouvre un panneau sous la liste des fichiers (pas sous
l'arborescence).

![Terminal intégré](images/terminal.png)

- Votre shell (`$SHELL`) n'est lancé qu'au premier affichage, dans le dossier
  affiché.
- Masquer le panneau ne l'arrête pas : il continue en arrière-plan et
  réapparaît tel quel. `exit` ferme le terminal ; quand c'est le dernier, le
  panneau se ferme et le prochain affichage lance un nouveau shell.
- Tirer la barre de titre du panneau change sa hauteur ; la croix tout à
  droite le masque (avec tous ses terminaux).

## Plusieurs terminaux

Le **+** de la barre de titre, *Affichage › Nouveau terminal* ou
**Ctrl+Maj+Entrée** lancent un terminal de plus, dans le dossier affiché.
Chaque terminal a son onglet dans la barre de titre, avec le titre que lui
donne le shell (le programme en cours, le dossier…) ou « Terminal 2 ».

![Deux terminaux](images/terminaux.png)

- Un clic sur un onglet affiche son terminal ; **Ctrl+Pg. suiv.** et
  **Ctrl+Pg. préc.** passent au suivant ou au précédent.
- La croix d'un onglet, un clic du milieu ou **Ctrl+Maj+W** ferment ce
  terminal. Si un programme y tourne encore (un éditeur, `make`…), Wasabi
  demande confirmation : le fermer arrête ce programme.
- Seul le terminal affiché (l'**actif**) suit l'explorateur et le fait
  suivre (voir [plus bas](#dossier-partagé-avec-lexplorateur)). Les autres
  gardent leur dossier et ce qui y tourne continue. Revenir à un terminal
  emmène l'explorateur dans le dossier de son shell.
- Trop d'onglets pour la largeur : ils rétrécissent, puis les derniers ne
  se voient plus ; **Ctrl+Pg. suiv.** y mène toujours.

### Commandes lancées par Wasabi

Une cible du [Makefile](09-outils-developpement.md#makefile), `cargo run`
ou l'[éditeur](#éditeur-de-texte) vont dans le **terminal actif**. S'il est
occupé (un programme y tourne, une commande vient d'y être lancée ou vous y
avez commencé une ligne), Wasabi ouvre un **nouveau terminal** pour elle :
une compilation en cours n'est jamais interrompue ni retardée.

## Plein écran

Le bouton à gauche de la croix (une petite fenêtre), *Affichage › Terminal
en plein écran*, **Ctrl+Maj+T** ou un double-clic sur la barre de titre font
prendre au terminal **toute la zone de droite** : zone d'informations et
liste des fichiers disparaissent, l'arborescence reste. Le même bouton (deux
fenêtres décalées), la même touche ou un autre double-clic le remettent sous
la liste des fichiers.

![Terminal en plein écran](images/terminal-plein-ecran.png)

- Si le terminal était masqué, il s'affiche (et démarre s'il le faut)
  directement en plein écran.
- Le dossier reste partagé avec l'explorateur : cliquer un dossier dans
  l'arborescence y fait aller le shell.
- Le mode « [aperçu](04-apercus.md) » est quitté en passant en plein écran,
  et ne s'ouvre pas tant qu'il dure.
- Masquer le terminal (**Ctrl+T**, croix) quitte le plein écran : il
  réapparaîtra sous la liste des fichiers.

## Éditeur de texte

Un éditeur en ligne de commande (`nano`, `vim`…, voir
[Ouvrir avec l'éditeur](05-gerer-fichiers.md#ouvrir-avec-léditeur)) est tapé
dans le shell du terminal actif (ou d'un nouveau, s'il est occupé), qui
s'affiche au besoin et passe **en plein écran** : par exemple `nano notes.txt`, comme si vous l'aviez saisi. La
commande attend, comme un `cd`, que le shell soit libre et la ligne vide ;
elle reste dans l'historique. Une fois l'éditeur quitté, **Ctrl+Maj+T**
remet le terminal sous la liste des fichiers.

![Éditeur dans le terminal](images/editeur-terminal.png)

## Dossier partagé avec l'explorateur

Le dossier courant est suivi **dans les deux sens**, par le terminal
actif :

- quand l'explorateur change de dossier, Wasabi tape ` cd -- '<dossier>'`
  dans le shell, mais seulement quand celui-ci attend une commande et que la
  ligne n'est pas entamée ; sinon le `cd` attend. L'espace en tête évite
  l'historique (bash `ignorespace`, zsh `HIST_IGNORE_SPACE`) ;
- quand on tape `cd` dans le shell, l'explorateur suit.

Une commande tapée dans le terminal qui se termine relit le dossier affiché :
`touch`, `rm`, `mkdir`… apparaissent sans F5.

## Clavier et souris

- Toutes les touches vont au shell (Tab, flèches, Échap, Ctrl+C…), sauf
  **Ctrl+T** qui masque le terminal, **Ctrl+Maj+T** qui le passe en plein
  écran ou l'en sort, et celles des [onglets](#plusieurs-terminaux) :
  **Ctrl+Maj+Entrée**, **Ctrl+Maj+W**, **Ctrl+Pg. suiv. / Pg. préc.**
- **Ctrl+Maj+C** copie la sélection ; **Ctrl+V** ou **Ctrl+Maj+V** collent.
- **Maj+Pg. préc. / Pg. suiv.** et la molette parcourent l'historique.
- Sélection à la souris, double-clic pour un mot.
- Un programme qui gère la souris (htop, mc, tmux, vim avec
  `set mouse=a`) reçoit les clics, le glisser et la molette : le pointeur
  devient alors une flèche. **Maj** maintenue rend la sélection et la
  molette au terminal, pour copier un texte affiché par ce programme.
- Un clic ailleurs dans la fenêtre rend le clavier à l'explorateur ; le
  terminal prend le clavier quand il s'affiche.

## Déposer des fichiers

Glisser des fichiers ou dossiers sur le terminal (depuis la liste,
l'arborescence ou une autre application) écrit leurs chemins sur la ligne en
cours, **sans valider** : taper `vim `, déposer un fichier, puis Entrée.

- Chaque chemin est suivi d'une espace et mis entre guillemets simples s'il
  contient un caractère que le shell interpréterait (espace, `*`, `$`…).
- Un chemin qui contient un retour à la ligne n'est pas écrit : il pourrait
  valider une commande.

## Émulation et couleurs

Séquences xterm, 256 couleurs et couleurs exactes, écran alternatif (less,
vim, htop). Les couleurs viennent du [thème](12-themes.md) (clés
`terminal_*`) : les thèmes livrés ont un terminal sombre ; Chicago 95 reprend
la palette de l'invite MS-DOS.

![Terminal en Chicago 95](images/chicago95-terminal.png)
