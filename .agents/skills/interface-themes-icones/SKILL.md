---
name: interface-themes-icones
description: Dessiner dans l'interface d'Wasabi (style Windows 98, jeux de couleurs, icônes SVG) et éviter les pièges d'egui 0.37.
---

# Interface, couleurs et icônes

## Style et couleurs

- **Un seul style**, celui de Windows 95/98. Pour le régler : tailles, marges
  et espacements dans `theme/metrics.rs`, reliefs dans `theme/bevel.rs`
  (`Raised`, `Sunken`, `ThinRaised`, `ThinSunken`), dessin des composants dans
  `theme/chrome.rs`. Pas de nombre en dur ailleurs, pas de deuxième apparence.
- Jeux de couleurs : `model/palette.rs` (Chicago 95, puis les préréglages de
  Redmond97 SE) ; neuf couleurs chacun, dont `Skin::new` déduit arêtes,
  survol et texte secondaire. `theme::apply(ctx, &Palette)` repart du style
  d'egui, pose la disposition et les couleurs, installe le `Skin`.
- Couleurs et police : `Skin::of(ui.ctx())`. **Deux textes** : `text` et
  `weak_text` sur les panneaux, boutons et menus ; `field_text` et
  `weak_field_text` sur les listes et champs. `widgets::sunken_view` donne
  déjà le second aux étiquettes d'egui ; ailleurs, `chrome::field_text(ui)`.
  Champ de saisie, toujours en creux : `widgets::line_edit` (ou `text_field`),
  `widgets::number_field` pour un nombre, jamais `TextEdit` ni `DragValue`
  directement (test `every_field_is_sunken`).
- États Git sur un fond : `skin.status_colors(fond)`.
- Contraste : 4,5 au moins entre un texte et son fond (test
  `text_stands_out_everywhere`). « Underwater » révèle une confusion entre
  les deux textes : blanc sur les fenêtres, noir dans les listes.
- Zones de défilement : `chrome::scroll_area(ui, salt, axes, |area, ui| ..)`,
  jamais `ScrollArea` directement. egui garde la place de ses
  barres (16 points, sans marge) mais ne les anime plus ; `theme/scrollbar.rs`
  dessine par-dessus les barres de Windows 95 et applique le défilement à
  l'image suivante. Les axes sont explicites : une zone verticale peut avoir
  un contenu plus large qu'elle.
- Menus : toujours par `ui::widgets` (`menu_button`, `context_menu`,
  `popup_menu`, `submenu` ; barre de menus avec `menu_config()`), jamais
  `ui.menu_button`, `response.context_menu`, `Popup::menu` ou
  `SubMenuButton::from_button` (test `every_menu_can_scroll`). Un menu trop
  haut pour la fenêtre défile (`menu_body`) ; il ne se ferme que sur un clic
  à l'extérieur, pour qu'un clic sur sa barre de défilement le laisse
  ouvert : chaque entrée appelle `ui.close()` (`commands::item`…).
- Menus et popups : `chrome::menu_style` (surlignage aux couleurs de la
  sélection, porté par `menu_config(ctx)` et
  hérité des sous-menus), `metrics::SUBMENU_GAP` (0 : sous-menus collés),
  ni ombre ni marge large. Tout popup ou panneau flottant
  appelle `chrome::popup_bevel(ctx, layer)` une fois son contenu dessiné
  (`menu_body` le fait ; liste déroulante : `popup_style(menu_style)`).
  Boutons de dialogue : `widgets::dialog_button` (→ `chrome::button`) :
  marge `DIALOG_BUTTON_PADDING` autour du texte et largeur minimale
  `DIALOG_BUTTON_MIN_WIDTH`, jamais d'espaces ajoutées au libellé ; `button_bevel`
  seul pour un bouton qui garde sa taille (flèche collée à une liste). Entrées de menu
  à deux états : `chrome::menu_toggle` (`commands::check`, `radio`) :
  bouton ordinaire avec case ou bouton radio façon Windows 98 dans la marge
  gauche (`MENU_ITEM_PADDING`, commune à toutes les entrées).
- Cases et boutons radio d'une boîte de dialogue : `chrome::check_box`,
  `radio_value` ou `dialog_toggle`, jamais `ui.checkbox` ni `ui.radio` (test
  `every_toggle_is_sunken`) ; même dessin que dans les menus (`paint_mark`).
- Infobulles : `response.hint(texte)` (trait `widgets::Hint`) et
  `widgets::truncated_label`, jamais `on_hover_text`/`on_hover_ui` ni
  `Label::truncate` (test `every_tooltip_has_our_frame`) : cadre de
  Windows 98 (`chrome::tooltip_frame`).
- Onglets d'une boîte de dialogue : `chrome::tabs(ui, salt, libellés,
  &mut choisi, |ui, onglet| ..)` (`theme/tabs.rs`) ; la page prend toute la
  place restante. Onglets de Windows 98 (angles coupés, onglet choisi plus
  haut de 2 points et ouvert sur la page). Ctrl+Tab, Ctrl+Pg. suiv./préc. changent d'onglet (test
  dans `tabs.rs` : sous Xvfb, le clavier n'atteint pas les fenêtres filles).
- Affichage modal (boîte de dialogue, confirmation, message) : toujours par
  `ui::modal::show`, jamais `Modal`/`Window` d'egui directement : fenêtre du
  système de taille fixe (celle du contenu), sans bouton réduire ni agrandir,
  centrée, fenêtre principale bloquée. Échap et Entrée se lisent dans `Shown`
  (`close`, `enter`), pas par `ctx.input` : la touche arrive à la fenêtre de
  la boîte. **Pas de `Grid`** (ni rien qui appelle `request_discard`) dans
  une boîte : son contenu n'est dessiné qu'une fois par image (lignes
  `horizontal` à libellé de largeur fixe : `ui/rename.rs`). Hors boîtes de
  dialogue : « Préférences » et « Propriétés » (toujours des fenêtres à part),
  fenêtres des tâches, « Nouveau favori », mode « aperçu ».
- Terminal (`theme/terminal.rs`) : toujours la palette VGA de l'invite MS-DOS.
  Garder les invites usuelles (texte noir sur bleu, blanc sur fond) lisibles.

## Icônes

- SVG dans `assets/icons/`, inscrits dans la macro `icons!` de `theme/icons.rs`.
  Rendu avec `resvg` à la taille exacte en pixels, mis en cache.
- Icônes du bureau (décision 0007) : `icons.paint` et `icons.image` prennent d'eux-mêmes
  celle du thème si `Icon::desktop_names` donne un nom freedesktop et que
  l'utilisateur le veut ; un fichier ou dossier se dessine par `icons.paint_entry`
  (type MIME). Une icône ajoutée qui a un nom dans la norme s'y inscrit, et dans
  `Icon::TOOLBAR` si elle est dans la barre d'outils.
- `resvg` n'a pas la gestion du texte : convertir le texte en tracés.
- `info-backdrop` et `info-backdrop-night` (ciel de la zone d'informations)
  gardent leurs couleurs ; `chrome::info_backdrop` prend celui de nuit avec un
  jeu sombre (`Skin::dark`).
- Doivent rester lisibles sur fond clair **et** sombre. Symbole monochrome :
  le dessiner en blanc et le teinter à l'affichage.
- Dossiers illustrés : `folder-back`, images, `folder-front-one|many`, repère
  commun 96 × 96 (`theme/folder.rs`).
- Planche de contrôle :
  `PLANCHE=/tmp/p.png cargo test planche -- --ignored`
- Manuel (skill `manuel`) : une icône ajoutée ou renommée va dans la table de
  `manuel/13-icones.md` (ordre de `icons!`) et la planche
  `manuel/images/icones.png` se régénère ; un jeu de couleurs ou un
  effet du style va dans `manuel/12-couleurs.md`, avec ses captures.

## Texte et polices

eframe est compilé sans ses fonctionnalités par défaut (`Cargo.toml`) :
`clipboard` (presse-papiers du système) et `system_fonts` (polices du système
pour les écritures absentes de celles d'egui, chargées par `dlopen`) y sont
réactivées. Ne pas les retirer. Essai : noms en japonais, coréen, arabe.

## egui 0.37 (différent d'anciens exemples)

- `eframe::App::fn ui(&mut self, ui, frame)` ; `Panel::top/left/bottom`.
- `egui::MenuBar::new().ui(..)`, `ui.close()`.
- `Id::unique(..)` et `ui.scope_id()` (pas `Id::new` ni `ui.id()`).
- `ctx.egui_wants_keyboard_input()`, `Sense::CLICK | Sense::DRAG`.
- `ctx.global_style()`, `ctx.set_style_of(theme, style)`.
- Fenêtres système : `ctx.show_viewport_immediate(..)`.
- Listes déroulantes : `egui::Popup::from_toggle_button_response(..)`.

En cas de doute, lire les sources dans `~/.cargo/registry/src/*/egui-0.37.*`
plutôt que deviner.
