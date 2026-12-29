# 0005. L'AppImage dans le menu des applications

## Décision

Une AppImage s'ajoute elle-même au menu des applications (`src/launcher/`,
`ui/launcher.rs`), avec les fichiers d'`install.sh` et aux mêmes emplacements,
dans `~/.local/share`. Un Wasabi compilé ou installé par `install.sh` n'y touche
pas.

- **Rien n'est écrit sans accord.** Une boîte le propose au lancement tant que
  l'utilisateur n'a pas répondu ; « Non merci » est retenu (`launcher_declined`),
  Échap non. L'onglet « Système » des préférences permet de changer d'avis ;
  retirer Wasabi du menu vaut un refus, sinon la question reviendrait.
- **Le lanceur est marqué** (`X-Wasabi-AppImage=true`). Wasabi ne corrige et ne
  retire que celui-là. Un autre (`install.sh`, écrit à la main) n'est remplacé
  qu'après une question qui le dit ; Entrée n'y suffit pas.
- **Il suit l'AppImage** : au démarrage, si le fichier qu'il lance n'existe plus,
  son chemin est remplacé par celui de l'AppImage lancée, le reste du lanceur est
  gardé. S'il existe encore, rien ne change : essayer une seconde AppImage ne
  détourne pas le menu.
- **Être l'explorateur par défaut est un choix à part**, décoché : il change tout
  le bureau. Il s'écrit dans `~/.config/mimeapps.list`, devant les choix
  précédents, qui reprennent leur place quand on le retire.

Écarté : passer par AppImageLauncher ou `appimaged`, à installer en plus ;
s'enregistrer sans demander.

## Pas fait

Les associations de Cracotte (`.crac`), qui relèvent de son dépôt. Un lanceur pour
tous les utilisateurs : `install.sh`.
