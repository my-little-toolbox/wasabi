//! Mesures de l'interface, en points : tailles, marges et espacements des
//! composants. Tout ce qui se règle à l'œil est ici ; les reliefs sont dans
//! `bevel`, les couleurs dans `skin`.

use eframe::egui::{Margin, Vec2};

// --- Texte et widgets ---

/// Texte courant et libellés des boutons.
pub const TEXT_SIZE: f32 = 12.5;
/// Écart entre deux éléments.
pub const ITEM_SPACING: Vec2 = Vec2::new(4.0, 3.0);
/// Marge entre le texte d'un bouton et son bord.
pub const BUTTON_PADDING: Vec2 = Vec2::new(8.0, 2.0);
/// La même, pour un bouton de boîte de dialogue.
pub const DIALOG_BUTTON_PADDING: Vec2 = Vec2::new(14.0, 5.0);
/// Largeur minimale d'un bouton de dialogue : « OK » n'est pas un timbre.
pub const DIALOG_BUTTON_MIN_WIDTH: f32 = 80.0;
/// Champ de saisie : entre le bord et le texte, relief (2) compris. Avec le
/// texte, le champ a la hauteur de celui de la barre d'adresse.
pub const FIELD_PADDING: Margin = Margin::symmetric(5, 3);
/// Largeur minimale d'un champ numérique.
pub const NUMBER_WIDTH: f32 = 64.0;
/// Côté d'une case à cocher, dans un menu ou une boîte de dialogue.
pub const TOGGLE_MARK: f32 = 13.0;
/// Entre la case (ou le bouton radio) et son libellé.
pub const TOGGLE_GAP: f32 = 6.0;
/// Infobulle : entre le contour et le texte.
pub const TOOLTIP_PADDING: Margin = Margin::symmetric(4, 2);

// --- Fenêtre principale ---

/// Barres (menus, outils, adresse, favoris, état).
pub const BAR_MARGIN: Margin = Margin::symmetric(4, 2);
/// Arborescence et contenu.
pub const BODY_MARGIN: Margin = Margin::same(2);
/// Champ de la barre d'adresse.
pub const ADDRESS_HEIGHT: f32 = 22.0;
/// Bouton de la barre d'outils.
pub const TOOLBAR_BUTTON: Vec2 = Vec2::new(64.0, 44.0);
/// Flèche qui ouvre une liste, collée à son bouton.
pub const TOOLBAR_ARROW: Vec2 = Vec2::new(14.0, 44.0);
pub const TOOLBAR_ICON: f32 = 24.0;
/// Petite icône posée sur la principale (éléphant PHP, crabe Rust).
pub const TOOLBAR_BADGE: f32 = 21.0;

// --- Menus ---

/// Entre le bord d'un menu et ses entrées : le relief (2), puis un point.
pub const MENU_MARGIN: Margin = Margin::same(3);
/// Marge intérieure d'une entrée. À gauche, la case à cocher y tient.
pub const MENU_ITEM_PADDING: Vec2 = Vec2::new(20.0, 2.0);
/// Entre un menu et ses sous-menus : collés.
pub const SUBMENU_GAP: f32 = 0.0;

// --- Boîtes de dialogue ---

/// Icône de Wasabi dans « À propos », haute comme les lignes à sa droite.
pub const ABOUT_ICON: f32 = 64.0;
/// Boîte de dialogue : entre la fenêtre et son contenu.
pub const DIALOG_MARGIN: Margin = Margin::same(12);
/// Feuille d'onglets (Préférences, Propriétés) : autour de la page.
pub const SHEET_MARGIN: i8 = 7;
/// Entre le bord d'une page d'onglet et son contenu.
pub const PAGE_MARGIN: f32 = 10.0;
/// Marges du libellé dans un onglet non choisi.
pub const TAB_PADDING: Vec2 = Vec2::new(6.0, 3.0);
/// L'onglet choisi dépasse ses voisins, en haut et sur les côtés.
pub const TAB_RAISE: f32 = 2.0;

// --- Barres de défilement et de progression ---

pub const SCROLLBAR_WIDTH: f32 = 16.0;
/// Longueur minimale du curseur.
pub const SCROLLBAR_MIN_THUMB: f32 = 8.0;
pub const PROGRESS_HEIGHT: f32 = 16.0;
/// Largeur d'un bloc de progression, et écart entre deux.
pub const PROGRESS_BLOCK: f32 = 8.0;
pub const PROGRESS_GAP: f32 = 2.0;
