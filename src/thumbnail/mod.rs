//! Miniatures : chargées ou fabriquées en arrière-plan, conservées sur disque
//! et en mémoire.
//!
//! - `contents`: images qui illustrent un dossier
//! - `size`    : les formats de miniatures
//! - `uri`     : URI et nom de fichier dans le cache
//! - `store`   : cache disque (spécification freedesktop)
//! - `render`  : décodage et réduction d'une image
//! - `worker`  : fils d'arrière-plan et file d'attente
//! - `service` : façade utilisée par l'interface (textures en mémoire)

mod contents;
mod render;
mod service;
mod size;
mod store;
mod uri;
mod worker;

pub use render::render as decode_image;
pub use service::{Thumbnail, Thumbnails};
pub use size::ThumbnailSize;
