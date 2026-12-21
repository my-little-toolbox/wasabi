---
name: interface-themes-icones
description: Dessiner dans l'interface d'Wasabi (thèmes clair, sombre, Chicago 95, icônes SVG) et éviter les pièges d'egui 0.37.
---

# Interface, thèmes et icônes

## Thèmes

- Thèmes : clair et sombre intégrés (`theme/catalog.rs` : style d'egui,
  terminal retouché), puis les thèmes **tartan** (`../tartan`, mini-CSS
  communs avec Cracotte, lus par `tartan::Catalog::discover` dans
  `~/.local/share/tartan/` puis `$XDG_DATA_DIRS/tartan/`). Identifiants
  `light`, `dark`, `famille/variante` (`chicago/95`). Plus de `theme.conf`
  ni d'icônes de remplacement (sauf le ciel de nuit des thèmes sombres).
- Un thème tartan donne : les couleurs (`catalog::from_tartan` : `panel`,
  `field`, `window`, `list-item:selected`, `menu-item:hover`, `tooltip`,
  `wasabi-terminal`, variables `--ansi-N`…) et les composants que Wasabi
  dessine (`skin::Parts` : reliefs, marges, fonds tramés). Nouvelle chose
  réglable : un composant (ou un état) lu dans `Parts::of` ou
  `from_tartan`, déclaré dans `tartan::COMPONENTS` s'il est nouveau, écrit
  dans `../tartan/themes/chicago/style.css` (valeur d'avant, au pixel près),
  le tableau du README et `manuel/12-themes.md`.
- `theme::apply(ctx, &ThemeDef)` repart du style d'egui, ajoute la
  disposition compacte si les boutons du thème ont un relief
  (`Parts::beveled`), puis les couleurs, calcule le `Skin` et installe le
  thème tartan dans le contexte (`tartan::install`, pour les boîtes de
  dialogue). Choix de l'utilisateur et thème du bureau : `app/appearance.rs`.
- Couleurs et police : `Skin::of(ui.ctx())`. `skin.beveled` : thème en relief
  (pas forcément Chicago 95). Reliefs, cadres, boutons, progression :
  `theme::chrome` ; un relief se dessine par `bevel::paint(painter, rect,
  Part::…)`, celui du composant du thème. Un nouveau composant à deux apparences s'ajoute dans
  `chrome.rs`, pas dans `ui/`.
- Zones de défilement : `chrome::scroll_area(ui, salt, axes, |area, ui| ..)`,
  jamais `ScrollArea` directement. En relief, egui garde la place de ses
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
- Menus et popups en relief : `chrome::menu_style` (surlignage
  `menu_selection`/`menu_selection_text`, porté par `menu_config(ctx)` et
  hérité des sous-menus), `chrome::submenu_gap` (0 : sous-menus collés),
  ni ombre ni marge large (`bevel_layout`). Tout popup ou panneau flottant
  appelle `chrome::popup_bevel(ctx, layer)` une fois son contenu dessiné
  (`menu_body` le fait ; liste déroulante : `popup_style(menu_style)`).
  Boutons de dialogue : `widgets::dialog_button` (→ `chrome::button`) :
  marge `BUTTON_PADDING` autour du texte et largeur minimale
  `BUTTON_MIN_WIDTH`, jamais d'espaces ajoutées au libellé ; `button_bevel`
  seul pour un bouton qui garde sa taille (flèche collée à une liste). Entrées de menu
  à deux états : `chrome::menu_toggle` (`commands::check`, `radio`) ; en
  relief, bouton ordinaire avec case ou bouton radio façon Windows 98 dans la marge
  gauche (`MENU_ITEM_PADDING`, commune à toutes les entrées).
- Infobulles : `response.hint(texte)` (trait `widgets::Hint`) et
  `widgets::truncated_label`, jamais `on_hover_text`/`on_hover_ui` ni
  `Label::truncate` (test `every_tooltip_follows_the_theme`). En relief,
  celles de Windows 98 (`chrome::tooltip_frame`, clés `tooltip`,
  `tooltip_text`) ; thème plat : celles d'egui.
- Onglets d'une boîte de dialogue : `chrome::tabs(ui, salt, libellés,
  &mut choisi, |ui, onglet| ..)` (`theme/tabs.rs`) ; la page prend toute la
  place restante. En relief, onglets de Windows 98 (angles coupés, onglet
  choisi plus haut de 2 points et ouvert sur la page) ; sinon couleurs et
  arrondis d'egui. Ctrl+Tab, Ctrl+Pg. suiv./préc. changent d'onglet (test
  dans `tabs.rs` : sous Xvfb, le clavier n'atteint pas les fenêtres filles).
- Affichage modal (boîte de dialogue, confirmation, message) : toujours par
  `ui::modal::show(ctx, modal::KIND, titre, largeur, …)` (`tartan::modal`),
  jamais `Modal`/`Window` d'egui directement. Le thème choisit le rendu de
  chaque boîte (`mode` de `wasabi-modal-*`, de sa famille, puis `modal`) :
  `system` (Chicago 95) : fenêtre du système de taille fixe (celle du
  contenu), sans bouton réduire ni agrandir, centrée, fenêtre principale
  bloquée ; `web` (défaut) : boîte d'egui. Échap et Entrée se lisent dans
  `Shown` (`close`, `enter`), pas par `ctx.input` : la touche arrive à la
  fenêtre de la boîte. **Pas de `Grid`** (ni rien qui appelle
  `request_discard`) dans une boîte : en `system`, son contenu n'est dessiné
  qu'une fois par image et une seconde passe fait planter tartan (lignes
  `horizontal` à libellé de largeur fixe : `ui/rename.rs`). Un message en `web` reste une `Window` d'egui
  (`dialogs::message_box`, `modal::mode`). Hors boîtes de dialogue :
  « Préférences » et « Propriétés » (toujours des fenêtres à part), fenêtres des tâches,
  « Nouveau favori », mode « aperçu ».
- Clair/sombre intégrés : le style de base d'egui, sans le retoucher.
- Terminal : `wasabi-terminal` (`:selected`), `--ansi-0` … `--ansi-15`,
  `--terminal-cursor` → `Skin::terminal` (`theme/terminal.rs`), par défaut
  texte et fond des listes. Clair, sombre et Chicago 95 ont un terminal
  sombre : garder les invites usuelles (texte noir sur bleu, blanc sur fond)
  lisibles.

## Icônes

- SVG dans `assets/icons/`, inscrits dans la macro `icons!` de `theme/icons.rs`.
  Rendu avec `resvg` à la taille exacte en pixels, mis en cache.
- `resvg` n'a pas la gestion du texte : convertir le texte en tracés.
- `info-backdrop` (ciel de la zone d'informations) garde ses couleurs ; les
  thèmes sombres ont le sien (`assets/themes/dark/icons/`, posé par
  `Icons::set_overrides`, cache vidé au changement de thème).
- Doivent rester lisibles sur fond clair **et** sombre. Symbole monochrome :
  le dessiner en blanc et le teinter à l'affichage.
- Dossiers illustrés : `folder-back`, images, `folder-front-one|many`, repère
  commun 96 × 96 (`theme/folder.rs`).
- Planche de contrôle :
  `PLANCHE=/tmp/p.png cargo test planche -- --ignored`
- Manuel (skill `manuel`) : une icône ajoutée ou renommée va dans la table de
  `manuel/13-icones.md` (ordre de `icons!`) et la planche
  `manuel/images/icones.png` se régénère ; un composant lu dans le thème ou
  un effet du relief va dans `manuel/12-themes.md`, avec ses captures.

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
