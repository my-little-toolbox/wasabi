---
name: operations-fichiers
description: Règles de sûreté et système de tâches (progression, annulation) pour toute opération qui modifie des fichiers dans Wasabi.
---

# Opérations sur les fichiers

Code : `src/fs/{operations,paste,create,removal,guard}.rs` (disque),
`src/app/file_actions.rs` (commandes), `src/app/tasks.rs` (exécution),
`src/model/task.rs` (progression), `src/ui/tasks/` (affichage).

## Invariants

- **Ne jamais écraser** : `renameat2(NOREPLACE)` via rustix ; un nom existant est
  une erreur.
- Vérifier sur les **chemins canoniques** : pas dans soi-même, pas un point de
  montage.
- Autre disque : copier dans `.wasabi-partiel-<pid>-<n>`, renommer, et
  **seulement ensuite** supprimer l'original.
- La copie ne suit pas les liens, refuse les fichiers spéciaux et les autres
  systèmes de fichiers imbriqués.
- **Annulation** : possible tant que l'original est intact ; elle supprime la
  copie partielle. Une fois la suppression de l'original commencée, aller au bout.
- Deux tâches qui touchent aux mêmes dossiers ne tournent **jamais en même temps**
  (`Footprint::conflicts_with`). Sans cela, un fichier déposé dans un dossier en
  cours de copie serait supprimé avec l'original.
- La fenêtre principale refuse de se fermer tant qu'une tâche existe.

- Après la copie, synchroniser les dossiers créés et le dossier de destination
  **avant** de supprimer l'original (`removal::remove_original`, par
  descripteurs, sans annulation possible).
- Sans `RENAME_NOREPLACE` : lien physique puis suppression, jamais `rename`
  simple ; un dossier est alors refusé.
- Une annulation se reconnaît à son erreur (`operations::is_cancellation`), pas
  à `monitor.cancelled()` : une vraie erreur reste une erreur.

- Tout ce qui retire un élément de sa place passe par `guard::ensure_removable`.
- Suppression définitive : parcours par descripteurs (`openat`, `NOFOLLOW`,
  `unlinkat`) ; ne pas la remplacer par un parcours par chemins.
- Corbeille : crate `trash` (norme freedesktop). Jamais de repli silencieux vers
  une suppression définitive, ni vers sa recopie entre disques
  (`ensure_trash_on_same_disk`).
- Corbeille affichée (`fs/trash_bin.rs`) : à l'intérieur, seulement la
  restauration (`trash_bin::restore` : relit la fiche, refuse si l'origine est
  occupée, `operations::move_as`, puis supprime la fiche), la suppression
  définitive (`ask_delete` la force, `move_to_trash` refuse) et le vidage. `refuse_in_trash` (`app/file_actions.rs`) bloque déposer, créer,
  couper : toute nouvelle opération qui ajoute ou retire un élément doit
  l'appeler. Un élément supprimé de `files/` perd sa fiche
  (`trash_bin::forget`). Une mise à la corbeille et un vidage ne tournent
  jamais ensemble (empreinte de `Operation::Trash`).
- Glisser-déposer avec les autres applications (`desktop/dnd`) : ce qui arrive
  devient un `Action::Move` comme le reste ; ce qui part est confié à l'autre
  application, et une demande `DELETE` de sa part est toujours refusée.
- Les actions portent leurs chemins : la cible est figée à l'ouverture du menu ou
  de la confirmation (`ui/commands.rs`).
- Coller (`fs/paste.rs`, `Operation::Paste`) : une copie se fait dans
  `.wasabi-partiel-…` puis se renomme sans écrasement ; « Remplacer » met
  l'élément en place à la corbeille (jamais de suppression), pour une copie
  seulement une fois celle-ci terminée, et seulement si la destination est
  inscriptible ; jamais un élément qui contient ce qui est collé. Un nom pris
  entre la boîte de conflit et la tâche : refus, ou nom libre suivant pour
  « Garder les deux ».

## Ajouter une opération (copier, renommer…)

- Écrire la fonction dans `fs/` avec un `&mut dyn Monitor` si elle peut durer.
- L'ajouter à `Operation` dans `app/tasks.rs` (titre, volume, exécution,
  empreinte des chemins touchés), sans dupliquer le gestionnaire.
- Tests obligatoires : conflit de nom, annulation en cours, liens symboliques,
  autre système de fichiers (`/dev/shm`, voir `moves_across_filesystems`).

Ne jamais tester sur des fichiers que le test n'a pas créés. Dans les essais à
l'écran, isoler la corbeille (`XDG_DATA_HOME`) et **regarder la capture du
dialogue avant de confirmer** : l'arborescence défile, un clic aux coordonnées
supposées peut viser un autre dossier.
