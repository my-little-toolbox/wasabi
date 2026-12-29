//! Version du programme lancé et comparaison des versions
//! (docs/decisions/0001-versions-et-publications.md).

/// Prochaine version publiée, ou celle-ci si [`RELEASE`].
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Commit court d'où vient le programme ; vide sans Git.
const COMMIT: &str = env!("WASABI_COMMIT");
/// Compilé depuis l'étiquette `v` + [`VERSION`].
const RELEASE: bool = !env!("WASABI_RELEASE").is_empty();

/// Version montrée à l'utilisateur : `0.55.0`, ou `0.55.0-dev+314c2c0` si ce
/// n'est pas celle qui a été publiée.
pub fn text() -> String {
    shown(VERSION, COMMIT, RELEASE)
}

fn shown(version: &str, commit: &str, release: bool) -> String {
    match (release, commit.is_empty()) {
        (true, _) => version.to_owned(),
        (false, true) => format!("{version}-dev"),
        (false, false) => format!("{version}-dev+{commit}"),
    }
}

/// Version ordonnée selon le versionnage sémantique : les nombres, puis une
/// version publiée après ses préversions (`0.2.0-dev` < `0.2.0`). Ce qui suit
/// `+` ne compte pas.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    numbers: [u64; 3],
    /// Sans préversion : après toutes celles des mêmes nombres.
    published: bool,
    pre: String,
}

impl Version {
    /// Lit `1.2.3`, `v1.2.3`, `1.2.3-dev`, `1.2.3-dev+abc`.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let text = text.strip_prefix('v').unwrap_or(text);
        let text = text.split('+').next()?;
        let (core, pre) = match text.split_once('-') {
            Some((_, "")) => return None,
            Some(parts) => parts,
            None => (text, ""),
        };
        let mut numbers = [0; 3];
        let mut parts = core.split('.');
        for number in &mut numbers {
            *number = parts.next()?.parse().ok()?;
        }
        parts.next().is_none().then(|| Self {
            numbers,
            published: pre.is_empty(),
            pre: pre.to_owned(),
        })
    }

    pub fn running() -> Self {
        Self::parse(&text()).expect("la version de Cargo.toml suit le versionnage sémantique")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn shows_whether_the_build_is_published() {
        assert_eq!(shown("0.2.0", "314c2c0", true), "0.2.0");
        assert_eq!(shown("0.2.0", "314c2c0", false), "0.2.0-dev+314c2c0");
        assert_eq!(shown("0.2.0", "", false), "0.2.0-dev");
        assert!(Version::parse(&text()).is_some());
    }

    #[test]
    fn orders_versions() {
        assert!(v("0.2.0-dev+abc") < v("0.2.0"));
        assert!(v("0.1.0") < v("0.2.0-dev"));
        assert!(v("0.1.9") < v("0.1.10"));
        assert!(v("0.9.0") < v("1.0.0"));
        assert_eq!(v("v0.2.0"), v("0.2.0+abc"));
        for bad in ["", "1.2", "1.2.3.4", "1.x.3", "1.2.3-", "beta"] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
    }

    /// `packaging/release.py` les change ensemble.
    #[test]
    fn the_manual_describes_this_version() {
        let manual = include_str!("../../manuel/README.md");
        assert!(manual.contains(&format!("Ce manuel décrit la version **{VERSION}**")));
    }
}
