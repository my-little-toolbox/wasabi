# 11. Préférences

[← Sommaire](README.md) · [← Précédent](10-git.md) · [Suivant →](12-couleurs.md)

*Affichage › Préférences…* ou **Ctrl+,** ouvre la fenêtre **Préférences**,
une fenêtre à part, de taille fixe, qui laisse la fenêtre principale
utilisable. **Échap** ou *Fermer* la ferment ; la redemander la ramène au
premier plan.

Chaque changement s'applique aussitôt et est enregistré
(`~/.config/wasabi/preferences.conf`, voir
[Fichiers de configuration](15-fichiers-configuration.md)).

**Ctrl+Tab** ou **Ctrl+Pg. suiv.** passe à l'onglet suivant, **Ctrl+Maj+Tab**
ou **Ctrl+Pg. préc.** au précédent. **F1** ouvre ce chapitre dans l'[aide](02-fenetre-principale.md#aide).

## Couleurs

| | |
|---|---|
| ![Onglet Couleurs](images/preferences-couleurs.png) | Choix du **jeu de couleurs**, clairs puis sombres, chacun avec un échantillon : fond des fenêtres, liste et sélection. **Chicago 95** par défaut. **xfce-plus**, en tête s'il a appliqué un thème, suit les couleurs du bureau. Voir [Couleurs](12-couleurs.md). |

## Affichage

| | |
|---|---|
| ![Onglet Affichage](images/preferences-affichage.png) | **Fichiers cachés** (aussi Ctrl+H), **Arborescence complète** (à partir de `/` au lieu du dossier personnel), **Barre des favoris** (aussi Ctrl+Maj+B). **Icônes** : celles **du bureau** (par défaut) ou **de Wasabi**, voir [Icônes](13-icones.md#icônes-du-bureau). **Toujours afficher ces fichiers et dossiers cachés** : noms exacts séparés par des virgules (`.c64, .zshrc`), affichés même quand les fichiers cachés sont masqués ; la liste est enregistrée en quittant le champ (Entrée, Tab, autre onglet, fermeture). Voir [Fichiers cachés](03-affichage.md#fichiers-cachés). |

L'affichage de chaque dossier (vue, taille, tri) n'est pas ici : il reste dans
le menu *Affichage* et la barre d'outils (voir
[Affichage des dossiers](03-affichage.md)).

## Éditeur

| | |
|---|---|
| ![Onglet Éditeur](images/preferences-editeur.png) | **Commande de l'éditeur de texte** (`nano` par défaut) : le programme et ses options (`vim -p`, `code --wait`…), les fichiers sont ajoutés à la fin. Elle est enregistrée en quittant le champ (Entrée, Tab, autre onglet, fermeture) ; vide, elle redevient `nano`. **Lancer dans le terminal** (cochée par défaut) : pour un éditeur en ligne de commande, ouvert dans le terminal intégré en plein écran ; décochée, l'éditeur est lancé à part, sans shell. Voir [Ouvrir avec l'éditeur](05-gerer-fichiers.md#ouvrir-avec-léditeur). |

## Git

| | |
|---|---|
| ![Onglet Git](images/preferences-git.png) | **Proposer d'ajouter .wasabicfg au .gitignore global** : décocher équivaut à « Ne plus demander », recocher fait revenir la proposition. Voir [Git](10-git.md#wasabicfg-et-gitignore-global). |

## Intégrations

| | |
|---|---|
| ![Onglet Intégrations](images/preferences-integrations.png) | Une case par outil de développement qui ajoute des boutons à la barre d'outils : **PHP / Symfony** et **Rust / Cargo**, cochées par défaut, et **JavaScript / Yarn (expérimental)**, décochée par défaut. Décochée, une intégration n'affiche plus ses boutons et ne lance plus rien. Voir [Outils de développement](09-outils-developpement.md). |

## Système

| | |
|---|---|
| ![Onglet Système](images/preferences-systeme.png) | Pour l'AppImage seulement. **Wasabi dans le menu des applications** ajoute ou retire son lanceur et son icône. **Ouvrir les dossiers avec Wasabi** en fait l'explorateur par défaut du bureau ; la décocher rend sa place au précédent. Voir [Dans le menu des applications](01-installer-lancer.md#dans-le-menu-des-applications). |
