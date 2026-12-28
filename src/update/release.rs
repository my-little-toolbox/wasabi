//! Dernière version publiée sur GitHub, et son paquet pour ce programme.

use std::time::Duration;

use super::version::Version;

/// Dépôt dont les publications GitHub sont les versions de Wasabi.
pub const REPOSITORY: &str = "https://github.com/my-little-toolbox/wasabi";
/// Laisse de côté brouillons et préversions.
const LATEST: &str = "https://api.github.com/repos/my-little-toolbox/wasabi/releases/latest";

/// Fichier d'une version, à télécharger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

/// Ce qu'a donné la recherche d'une version plus récente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    UpToDate,
    Newer {
        version: String,
        /// Page web de cette version.
        page: String,
        /// Son AppImage pour cette architecture, si elle existe et se vérifie.
        package: Option<Package>,
    },
    /// Rien n'est encore publié.
    NoRelease,
    Failed(String),
}

#[derive(serde::Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(serde::Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
    /// `sha256:…`, calculée par GitHub à l'envoi du fichier.
    digest: Option<String>,
}

/// Nom donné au paquet par `packaging/linux/appimage/build.sh`. Le changer
/// empêcherait les versions déjà installées de se mettre à jour.
fn package_name(version: &str) -> String {
    format!("wasabi-{version}-linux-{}.AppImage", std::env::consts::ARCH)
}

/// Demande à GitHub la dernière version (réseau : fil d'arrière-plan).
pub fn latest() -> Answer {
    match fetch() {
        Ok(Some(release)) => compare(&Version::running(), &release),
        Ok(None) => Answer::NoRelease,
        Err(error) => Answer::Failed(error),
    }
}

pub fn unreachable(error: impl std::fmt::Display) -> String {
    format!("GitHub est injoignable : {error}")
}

fn fetch() -> Result<Option<Release>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .https_only(true)
        .http_status_as_error(false)
        .build()
        .into();
    let mut response = agent
        .get(LATEST)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "Wasabi")
        .call()
        .map_err(unreachable)?;
    match response.status().as_u16() {
        200 => {}
        404 => return Ok(None),
        code => return Err(format!("GitHub a répondu par l'erreur {code}.")),
    }
    let body = response
        .body_mut()
        .with_config()
        .limit(1 << 20)
        .read_to_vec()
        .map_err(unreachable)?;
    serde_json::from_slice(&body)
        .map(Some)
        .map_err(|error| format!("Réponse inattendue de GitHub : {error}"))
}

fn compare(running: &Version, release: &Release) -> Answer {
    let tag = release.tag_name.as_str();
    match Version::parse(tag) {
        Some(latest) if latest > *running => {
            let version = tag.strip_prefix('v').unwrap_or(tag);
            Answer::Newer {
                version: version.to_owned(),
                page: format!("{REPOSITORY}/releases/tag/{tag}"),
                package: package(&release.assets, &package_name(version)),
            }
        }
        Some(_) => Answer::UpToDate,
        None => Answer::Failed(format!("Numéro de version inconnu : {tag}")),
    }
}

/// Le fichier `name`, s'il vient du dépôt et que sa somme est connue.
fn package(assets: &[Asset], name: &str) -> Option<Package> {
    let asset = assets.iter().find(|asset| asset.name == name)?;
    asset
        .browser_download_url
        .strip_prefix(REPOSITORY)?
        .strip_prefix("/releases/download/")?;
    Some(Package {
        url: asset.browser_download_url.clone(),
        sha256: asset.digest.as_ref()?.strip_prefix("sha256:")?.to_owned(),
        size: asset.size,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str) -> Release {
        let name = package_name("0.2.0");
        Release {
            tag_name: tag.into(),
            assets: vec![Asset {
                browser_download_url: format!("{REPOSITORY}/releases/download/v0.2.0/{name}"),
                name,
                size: 12,
                digest: Some("sha256:ab".into()),
            }],
        }
    }

    fn check(running: &str, release: &Release) -> Answer {
        compare(&Version::parse(running).unwrap(), release)
    }

    #[test]
    fn compares_the_latest_release_with_the_running_one() {
        for running in ["0.1.0", "0.2.0-dev+abc"] {
            let answer = check(running, &release("v0.2.0"));
            let Answer::Newer {
                version,
                page,
                package,
            } = answer
            else {
                panic!("{running} : {answer:?}");
            };
            assert_eq!(version, "0.2.0");
            assert_eq!(page, format!("{REPOSITORY}/releases/tag/v0.2.0"));
            assert_eq!(package.unwrap().sha256, "ab");
        }
        for running in ["0.2.0", "0.3.0-dev"] {
            assert_eq!(check(running, &release("v0.2.0")), Answer::UpToDate);
        }
        assert!(matches!(
            check("0.2.0", &release("nightly")),
            Answer::Failed(_)
        ));
    }

    #[test]
    fn only_takes_a_package_it_can_check() {
        let found = |change: fn(&mut Asset)| {
            let mut release = release("v0.2.0");
            change(&mut release.assets[0]);
            match check("0.1.0", &release) {
                Answer::Newer { package, .. } => package.is_some(),
                other => panic!("{other:?}"),
            }
        };
        assert!(found(|_| ()));
        assert!(!found(|a| a.digest = None));
        assert!(!found(|a| a.name = "wasabi.AppImage".into()));
        assert!(!found(
            |a| a.browser_download_url = "https://example.org/w".into()
        ));
    }

    /// Le script qui fabrique l'AppImage et ce module s'accordent sur le nom.
    #[test]
    fn the_package_has_the_name_given_by_the_build() {
        let script = include_str!("../../packaging/linux/appimage/build.sh");
        assert!(script.contains("wasabi-$version-linux-$arch.AppImage"));
    }

    /// Interroge vraiment GitHub (réseau).
    #[test]
    #[ignore]
    fn asks_github() {
        let answer = latest();
        assert!(!matches!(answer, Answer::Failed(_)), "{answer:?}");
    }
}
