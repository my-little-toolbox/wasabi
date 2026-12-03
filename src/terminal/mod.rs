//! Terminal intégré : un shell dans un pseudo-terminal (`session`) et le
//! dossier courant partagé avec l'explorateur (`sync`). Aucun dessin ici :
//! voir `ui/terminal/`.

pub mod session;
pub mod sync;

pub use session::Session;
