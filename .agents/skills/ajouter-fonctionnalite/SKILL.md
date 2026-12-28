---
name: ajouter-fonctionnalite
description: Ajouter une action, une entrée de menu, un raccourci ou un réglage persistant à Wasabi en respectant son découpage.
---

# Ajouter une fonctionnalité

## Action

1. `src/model/action.rs` : nouvelle variante d'`Action`.
2. Logique : disque dans `src/fs/`, état dans `src/model/` (tous deux sans egui,
   avec tests dans le même fichier).
3. `src/app/actions.rs` : traiter la variante. Après une modification du disque,
   appeler `self.refresh(ctx)` (arbre, miniatures, aperçu, sélection conservée).
4. Déclencheurs : `ui/menu_bar.rs` (`commands::item`, `check`, `radio`),
   `ui/toolbar.rs` ; raccourci : variante de `ui/shortcut.rs` (touches et
   texte des menus, tests anti-doublon), action dans `app/shortcuts.rs`.
5. README : fonctionnalités, raccourcis, architecture, limites.
6. **Manuel** (`manuel/`, skill `manuel`) : le chapitre de la fonction, les
   raccourcis (`14-raccourcis.md`), une capture si elle se voit (scénario
   dans `.agents/skills/manuel/scripts/scenarios/`). Dans la même
   modification que le code.

## Raccourcis

`shortcuts::collect` ne fait rien si un champ a le clavier, si une boîte est
ouverte ou pendant un geste à la souris. Déclarer les variantes avec Maj **avant**
la touche seule.

## Données de l'interface

Ajouter un champ à `ui::View` (`ui/mod.rs`) et le remplir dans
`app/mod.rs`. Un état purement visuel va dans `ui::UiState` ; le remettre à zéro
dans `on_directory_changed` s'il dépend du dossier. Une nouvelle boîte de
dialogue doit être comptée dans `UiState::has_dialog`.

## Réglage persistant

1. Champ dans `model/settings.rs` (`Settings` est `Clone + PartialEq`, pas
   `Copy`).
2. `fs/preferences.rs` : table de noms, `parse`, `serialize`, test.
3. L'enregistrement est automatique dès que `Settings` change
   (`app/appearance.rs`).
4. Manuel : `manuel/11-preferences.md` et `manuel/15-fichiers-configuration.md`.
5. Le réglage se change dans la fenêtre « Préférences »
   (`ui/preferences.rs`), pas dans un menu, sauf s'il sert souvent (il garde
   alors aussi son entrée de menu ou son raccourci, comme Ctrl+H). Exception :
   `check_updates`, dans « À propos ».


## Réglage propre à chaque dossier

Vue, taille d'icônes, tri et largeur des colonnes sont dans `FolderView` (`model/settings.rs`) :
`Settings::view` est l'affichage du dossier courant, absent de
`preferences.conf`. Après l'avoir modifié, appeler `self.remember_view()`
(`app/appearance.rs`), qui écrit le `.wasabicfg` du dossier en arrière-plan
(`app/view_saving.rs` ; `folders.conf` si le dossier est en lecture seule).
Le fil de `app/loading.rs` le relit avec le dossier et ses parents
(`ViewChain`) ; `apply_loaded` choisit entre écriture en attente,
`folders.conf` et `.wasabicfg`. Vue, taille et tri descendent des parents
(`SavedView::own_layout`, `model/folder_views.rs`), pas les largeurs.
Nouveau champ : `fs/folder_views.rs` (`apply_line`, `is_known`, `values`,
test) et, s'il doit descendre, `same_layout`.
