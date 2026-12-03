//! Fichiers du manuel inclus dans le programme : `PAGES` (nom, Markdown) et
//! `IMAGES` (`images/nom.png`, octets), triés par nom. Table écrite par
//! `build.rs`.

include!(concat!(env!("OUT_DIR"), "/manual.rs"));
