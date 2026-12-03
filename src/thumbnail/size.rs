/// Les quatre formats de la spécification freedesktop, du plus petit au plus grand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ThumbnailSize {
    Normal,
    Large,
    XLarge,
    XxLarge,
}

impl ThumbnailSize {
    /// Plus grand côté autorisé, en pixels.
    pub fn pixels(self) -> u32 {
        match self {
            Self::Normal => 128,
            Self::Large => 256,
            Self::XLarge => 512,
            Self::XxLarge => 1024,
        }
    }

    pub fn dir_name(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Large => "large",
            Self::XLarge => "x-large",
            Self::XxLarge => "xx-large",
        }
    }

    /// Plus petit format couvrant un affichage de `pixels` pixels physiques.
    pub fn for_pixels(pixels: f32) -> Self {
        [Self::Normal, Self::Large, Self::XLarge]
            .into_iter()
            .find(|s| s.pixels() as f32 >= pixels)
            .unwrap_or(Self::XxLarge)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_smallest_covering_size() {
        assert_eq!(ThumbnailSize::for_pixels(32.0), ThumbnailSize::Normal);
        assert_eq!(ThumbnailSize::for_pixels(180.0), ThumbnailSize::Large);
        assert_eq!(ThumbnailSize::for_pixels(512.0), ThumbnailSize::XLarge);
        assert_eq!(ThumbnailSize::for_pixels(4000.0), ThumbnailSize::XxLarge);
    }
}
