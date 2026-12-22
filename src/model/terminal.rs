//! Demandes de l'interface au terminal intégré (sans egui ni moteur de
//! terminal : de simples données).

/// Identifiant d'un terminal, stable tant qu'il tourne (sa place dans les
/// onglets change quand on en ferme un autre).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TerminalId(pub u32);

/// Taille de la grille du terminal, et d'une case en pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridSize {
    pub columns: u16,
    pub lines: u16,
    pub cell_width: u16,
    pub cell_height: u16,
}

/// Case de la grille : ligne (négative dans l'historique) et colonne.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellPoint {
    pub line: i32,
    pub column: usize,
    /// Le pointeur est dans la moitié droite de la case.
    pub right_half: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalCommand {
    /// Octets à envoyer au shell (clavier, collage).
    Input(Vec<u8>),
    /// Fichiers déposés sur le terminal : leurs chemins s'écrivent sur la
    /// ligne en cours.
    InsertPaths(Vec<std::path::PathBuf>),
    Resize(GridSize),
    /// Défile dans l'historique : positif vers le haut.
    Scroll(i32),
    /// Revient en bas de l'historique.
    ScrollToBottom,
    /// Début d'une sélection ; `words` : par mots (double-clic).
    SelectFrom {
        point: CellPoint,
        words: bool,
    },
    SelectTo(CellPoint),
    ClearSelection,
}
