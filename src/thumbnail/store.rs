//! Cache disque, selon la « Thumbnail Managing Standard » de freedesktop.

use std::fs::{DirBuilder, File};
use std::io::{self, BufReader, BufWriter, Cursor};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use image::RgbaImage;

use super::ThumbnailSize;
use super::render::Rendered;
use super::uri;
use crate::fs::conf;
use crate::fs::path::xdg_dir;

const KEY_URI: &str = "Thumb::URI";
const KEY_MTIME: &str = "Thumb::MTime";
const KEY_SIZE: &str = "Thumb::Size";
const KEY_WIDTH: &str = "Thumb::Image::Width";
const KEY_HEIGHT: &str = "Thumb::Image::Height";

/// État du fichier d'origine au moment où on le lit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Original {
    pub path: PathBuf,
    uri: String,
    /// Date de modification en secondes Unix.
    mtime: i64,
    len: u64,
}

impl Original {
    /// Échoue si ce n'est pas un fichier ordinaire lisible : la spécification
    /// interdit alors de toucher au cache.
    pub fn open(path: &Path) -> io::Result<Self> {
        // `metadata` d'abord : ouvrir un tube nommé bloquerait.
        let metadata = std::fs::metadata(path)?;
        if !metadata.is_file() {
            return Err(io::Error::other("pas un fichier ordinaire"));
        }
        File::open(path)?;
        let mtime = match metadata.modified()?.duration_since(UNIX_EPOCH) {
            Ok(after) => after.as_secs() as i64,
            Err(before) => -(before.duration().as_secs_f64().ceil() as i64),
        };
        Ok(Self {
            path: path.to_path_buf(),
            uri: uri::file_uri(path),
            mtime,
            len: metadata.len(),
        })
    }
}

/// `$XDG_CACHE_HOME/thumbnails`, sinon `~/.cache/thumbnails`. Une variable
/// vide ou relative est ignorée.
pub fn default_root() -> Option<PathBuf> {
    Some(xdg_dir("XDG_CACHE_HOME", ".cache")?.join("thumbnails"))
}

pub struct Store {
    root: PathBuf,
    /// Dossier des échecs, propre à cette application et à sa version.
    fail_dir: PathBuf,
}

impl Store {
    pub fn new(root: PathBuf) -> Self {
        let fail_dir = root.join("fail").join(concat!(
            env!("CARGO_PKG_NAME"),
            "-",
            env!("CARGO_PKG_VERSION")
        ));
        Self { root, fail_dir }
    }

    /// On ne fait pas de miniatures de miniatures.
    pub fn contains(&self, path: &Path) -> bool {
        path.starts_with(&self.root)
    }

    fn thumbnail_path(&self, original: &Original, size: ThumbnailSize) -> PathBuf {
        self.root
            .join(size.dir_name())
            .join(uri::thumbnail_file_name(&original.uri))
    }

    /// Miniature encore valide : cache personnel, puis dépôt partagé.
    pub fn load(&self, original: &Original, size: ThumbnailSize) -> Option<Rendered> {
        let personal = self.thumbnail_path(original, size);
        read_valid(&personal, original, size, &original.uri, true).or_else(|| {
            // Dépôt `.sh_thumbnails` à côté des originaux, en lecture seule.
            let relative = uri::relative_uri(&original.path)?;
            let shared = original
                .path
                .parent()?
                .join(".sh_thumbnails")
                .join(size.dir_name())
                .join(uri::thumbnail_file_name(&relative));
            read_valid(&shared, original, size, &relative, false)
        })
    }

    pub fn save(
        &self,
        original: &Original,
        size: ThumbnailSize,
        rendered: &Rendered,
    ) -> io::Result<()> {
        let mut texts = base_texts(original);
        if let Some([width, height]) = rendered.original_size {
            texts.push((KEY_WIDTH, width.to_string()));
            texts.push((KEY_HEIGHT, height.to_string()));
        }
        write_atomically(&self.thumbnail_path(original, size), &rendered.image, texts)
    }

    fn failure_path(&self, original: &Original) -> PathBuf {
        self.fail_dir.join(uri::thumbnail_file_name(&original.uri))
    }

    /// Ce fichier, dans cette version, a-t-il déjà échoué ?
    pub fn has_failure(&self, original: &Original) -> bool {
        std::fs::read(self.failure_path(original))
            .ok()
            .and_then(|bytes| read_texts(&bytes))
            .is_some_and(|texts| texts.matches(original, &original.uri, true))
    }

    pub fn save_failure(&self, original: &Original) -> io::Result<()> {
        let empty = RgbaImage::new(1, 1);
        write_atomically(&self.failure_path(original), &empty, base_texts(original))
    }
}

fn base_texts(original: &Original) -> Vec<(&'static str, String)> {
    vec![
        (KEY_URI, original.uri.clone()),
        (KEY_MTIME, original.mtime.to_string()),
        (KEY_SIZE, original.len.to_string()),
        ("Software", env!("CARGO_PKG_NAME").to_owned()),
    ]
}

/// Métadonnées textuelles d'un PNG.
struct Texts(Vec<(String, String)>);

impl Texts {
    fn get(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Règles de validité. `strict` : cache personnel, où URI et date sont
    /// obligatoires ; dans un dépôt partagé, l'URI est facultative.
    fn matches(&self, original: &Original, uri: &str, strict: bool) -> bool {
        let uri_ok = match self.get(KEY_URI) {
            Some(found) => found == uri,
            None => !strict,
        };
        let mtime_ok = match self.get(KEY_MTIME) {
            // Certains outils écrivent des fractions de seconde.
            Some(found) => found
                .split('.')
                .next()
                .and_then(|s| s.parse::<i64>().ok())
                .is_some_and(|t| t == original.mtime),
            None => !strict,
        };
        let size_ok = self
            .get(KEY_SIZE)
            .is_none_or(|found| found.parse::<u64>().is_ok_and(|s| s == original.len));
        uri_ok && mtime_ok && size_ok
    }
}

fn read_texts(bytes: &[u8]) -> Option<Texts> {
    let decoder = png::Decoder::new(BufReader::new(Cursor::new(bytes)));
    let mut reader = decoder.read_info().ok()?;
    // Certains programmes placent le texte après les pixels.
    let _ = reader.finish();

    let info = reader.info();
    let latin1 = info
        .uncompressed_latin1_text
        .iter()
        .map(|t| (t.keyword.clone(), t.text.clone()));
    let utf8 = info
        .utf8_text
        .iter()
        .filter_map(|t| Some((t.keyword.clone(), t.get_text().ok()?)));
    Some(Texts(latin1.chain(utf8).collect()))
}

fn read_valid(
    file: &Path,
    original: &Original,
    size: ThumbnailSize,
    uri: &str,
    strict: bool,
) -> Option<Rendered> {
    let bytes = std::fs::read(file).ok()?;
    let texts = read_texts(&bytes)?;
    if !texts.matches(original, uri, strict) {
        return None;
    }

    // Un fichier du cache anormalement grand est refusé.
    let mut reader = image::ImageReader::with_format(Cursor::new(&bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(size.pixels());
    limits.max_image_height = Some(size.pixels());
    reader.limits(limits);
    let image = reader.decode().ok()?.into_rgba8();

    let number = |key| texts.get(key).and_then(|v| v.parse::<u32>().ok());
    Some(Rendered {
        image,
        original_size: number(KEY_WIDTH)
            .zip(number(KEY_HEIGHT))
            .map(|(w, h)| [w, h]),
    })
}

/// Écrit dans un fichier temporaire puis renomme : les autres programmes ne
/// voient jamais une miniature à moitié écrite.
fn write_atomically(
    target: &Path,
    image: &RgbaImage,
    texts: Vec<(&str, String)>,
) -> io::Result<()> {
    let dir = target
        .parent()
        .ok_or_else(|| io::Error::other("chemin sans dossier"))?;
    // Dossiers en 700, fichiers en 600 : exigé par la spécification.
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    conf::write_atomic_with(target, 0o600, |file| write_png(file, image, texts))
}

fn write_png(file: &mut File, image: &RgbaImage, texts: Vec<(&str, String)>) -> io::Result<()> {
    let mut encoder = png::Encoder::new(BufWriter::new(file), image.width(), image.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    for (key, value) in texts {
        encoder
            .add_text_chunk(key.to_owned(), value)
            .map_err(io::Error::other)?;
    }
    let mut writer = encoder.write_header().map_err(io::Error::other)?;
    writer
        .write_image_data(image.as_raw())
        .map_err(io::Error::other)?;
    writer.finish().map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("wasabi-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn saves_reloads_and_detects_modification() {
        let base = temp_dir("store");
        let photo = base.join("photo é.png");
        std::fs::write(&photo, "version 1").unwrap();

        let store = Store::new(base.join("cache"));
        let original = Original::open(&photo).unwrap();
        let size = ThumbnailSize::Normal;
        assert!(store.load(&original, size).is_none());

        let rendered = Rendered {
            image: RgbaImage::new(128, 64),
            original_size: Some([800, 400]),
        };
        store.save(&original, size, &rendered).unwrap();

        let loaded = store.load(&original, size).unwrap();
        assert_eq!(loaded.image.dimensions(), (128, 64));
        assert_eq!(loaded.original_size, Some([800, 400]));
        // Les formats sont indépendants.
        assert!(store.load(&original, ThumbnailSize::Large).is_none());

        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            let file = store.thumbnail_path(&original, size);
            assert_eq!(mode(&file), 0o600);
            assert_eq!(mode(file.parent().unwrap()), 0o700);
        }

        std::fs::write(&photo, "version 2, plus longue").unwrap();
        let modified = Original::open(&photo).unwrap();
        assert!(store.load(&modified, size).is_none());

        assert!(!store.has_failure(&modified));
        store.save_failure(&modified).unwrap();
        assert!(store.has_failure(&modified));
        assert!(!store.has_failure(&original));

        std::fs::remove_dir_all(base).unwrap();
    }
}
