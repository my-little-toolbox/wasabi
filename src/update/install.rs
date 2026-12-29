//! Remplace l'AppImage lancée par celle d'une version plus récente.
//!
//! Le paquet est reçu, vérifié et écrit dans un dossier de travail à côté du
//! fichier, puis prend sa place par un renommage : une erreur ou une
//! interruption laisse le fichier d'origine intact. Le programme en cours
//! continue de tourner (son AppImage reste montée) jusqu'à sa fermeture.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use sha2::{Digest, Sha256};

use super::release::{Package, unreachable};

/// Plus gros paquet accepté (une vingtaine de Mo aujourd'hui).
const MAX_SIZE: u64 = 256 * 1024 * 1024;
/// Début du nom du dossier de travail.
const WORK_PREFIX: &str = ".wasabi-update-";
/// Âge à partir duquel un dossier de travail est un reste, et non celui d'une
/// mise à jour en cours dans une autre fenêtre.
const STALE: Duration = Duration::from_secs(3600);
const INTERRUPTED: &str = "Le téléchargement a été interrompu.";

/// Le fichier `.AppImage` d'où vient le programme. `None` s'il est compilé
/// depuis les sources ou installé par `install.sh`.
pub fn running_appimage() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let program = crate::fs::opener::own_program(&exe);
    (program != exe).then_some(program)
}

/// Ce qu'envoie le fil de l'installation.
#[derive(Debug)]
pub enum Event {
    /// Part reçue, de 0 à 1.
    Progress(f32),
    Done(Result<(), String>),
}

/// Télécharge `package` et le met à la place de `program`, dans un fil ;
/// `wake` est appelée après chaque événement. Abandonner le récepteur annule.
pub fn start(
    program: PathBuf,
    package: Package,
    wake: impl Fn() + Send + 'static,
) -> Receiver<Event> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let progress = |part| {
            let wanted = sender.send(Event::Progress(part)).is_ok();
            wake();
            wanted
        };
        let result = install(&program, &package, || fetch(&package.url), progress);
        let _ = sender.send(Event::Done(result));
        wake();
    });
    receiver
}

fn fetch(url: &str) -> Result<Box<dyn Read>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        // Même sur une connexion lente.
        .timeout_recv_body(Some(Duration::from_secs(3600)))
        .https_only(true)
        .build()
        .into();
    let response = agent
        .get(url)
        .header("User-Agent", "Wasabi")
        .call()
        .map_err(unreachable)?;
    let body = response.into_body().into_with_config().limit(MAX_SIZE);
    Ok(Box::new(body.reader()))
}

/// Dossier à côté du programme, donc sur le même disque ; supprimé à la fin.
struct WorkDir(PathBuf);

impl WorkDir {
    fn new(program: &Path) -> Result<Self, String> {
        // Une mise à jour annulée est peut-être encore en train de retirer
        // le sien.
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let parent = program.parent().unwrap_or(Path::new("."));
        let dir = parent.join(format!(
            "{WORK_PREFIX}{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&dir).map_err(|error| {
            format!(
                "Impossible d'écrire dans le dossier de Wasabi ({}) : {error}",
                parent.display()
            )
        })?;
        Ok(Self(dir))
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn install(
    program: &Path,
    package: &Package,
    fetch: impl FnOnce() -> Result<Box<dyn Read>, String>,
    progress: impl Fn(f32) -> bool,
) -> Result<(), String> {
    // D'abord : ne pas télécharger pour rien.
    let work = WorkDir::new(program)?;
    let bytes = receive(&mut *fetch()?, package.size, &progress)?;
    if sha256(&bytes) != package.sha256 {
        return Err("Le fichier reçu est abîmé. Wasabi n'a pas été modifié.".to_owned());
    }
    let new = work.0.join("new");
    write_program(&new, &bytes)
        .map_err(|error| format!("Impossible d'écrire la nouvelle version : {error}"))?;
    // Annulé depuis la fin du téléchargement : ne plus rien changer.
    if !progress(1.0) {
        return Err(INTERRUPTED.to_owned());
    }
    std::fs::rename(&new, program)
        .map_err(|error| format!("Impossible de remplacer {} : {error}", program.display()))
}

fn receive(
    from: &mut dyn Read,
    size: u64,
    progress: impl Fn(f32) -> bool,
) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let mut buffer = vec![0; 64 * 1024];
    let mut percent = 0;
    loop {
        let read = from.read(&mut buffer).map_err(unreachable)?;
        if read == 0 {
            return Ok(bytes);
        }
        bytes.extend_from_slice(&buffer[..read]);
        let now = bytes.len() as u64 * 100 / size.max(1);
        if now != percent {
            percent = now;
            if !progress((now as f32 / 100.0).min(1.0)) {
                return Err(INTERRUPTED.to_owned());
            }
        }
    }
}

fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn write_program(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;
    let mut file = std::fs::File::create_new(path)?;
    file.write_all(bytes)?;
    file.set_permissions(std::fs::Permissions::from_mode(0o755))?;
    // Sur le disque avant de prendre la place du programme.
    file.sync_all()
}

/// Retire, dans un fil, les dossiers de travail laissés par une mise à jour
/// coupée par la fermeture de Wasabi.
pub fn clean() {
    if let Some(program) = running_appimage() {
        std::thread::spawn(move || {
            if let Some(dir) = program.parent() {
                clean_dir(dir, STALE);
            }
        });
    }
}

fn clean_dir(dir: &Path, age: Duration) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let ours = entry.file_name().to_string_lossy().starts_with(WORK_PREFIX);
        let old = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|time| time.elapsed().is_ok_and(|elapsed| elapsed >= age));
        if ours && old {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Lance l'AppImage `program`, ouverte sur `folder`.
pub fn restart(program: &Path, folder: &Path) -> std::io::Result<()> {
    // Une AppImage reste montée tant que quelqu'un garde un tuyau dont ses
    // programmes héritent : la nouvelle ne doit pas retenir l'ancienne.
    Command::new("/bin/sh")
        .args([
            "-c",
            "exec 3>&- 4>&- 5>&- 6>&- 7>&- 8>&- 9>&-; exec \"$0\" \"$@\"",
        ])
        .arg(program)
        .arg(folder)
        .spawn()
        .map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::io::Cursor;
    use std::os::unix::fs::PermissionsExt;

    /// Dossier de test avec une fausse AppImage, supprimé à la fin.
    struct Bench(PathBuf);

    impl Bench {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("wasabi-update-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("w.AppImage"), "old").unwrap();
            Self(dir)
        }

        fn program(&self) -> PathBuf {
            self.0.join("w.AppImage")
        }

        fn names(&self) -> Vec<String> {
            let mut names: Vec<_> = std::fs::read_dir(&self.0)
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn package(bytes: &[u8]) -> Package {
        Package {
            url: String::new(),
            sha256: sha256(bytes),
            size: bytes.len() as u64,
        }
    }

    fn source(bytes: &[u8]) -> Result<Box<dyn Read>, String> {
        Ok(Box::new(Cursor::new(bytes.to_vec())))
    }

    #[test]
    fn computes_the_checksum_given_by_github() {
        assert_eq!(
            sha256(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn replaces_the_appimage() {
        let bench = Bench::new("replace");
        let new = vec![7; 200_000];
        let last = Cell::new(0.0);
        let progress = |part| {
            last.set(part);
            true
        };
        install(&bench.program(), &package(&new), || source(&new), progress).unwrap();
        assert_eq!(std::fs::read(bench.program()).unwrap(), new);
        assert_eq!(last.get(), 1.0);
        assert_eq!(bench.names(), ["w.AppImage"]);
        let mode = std::fs::metadata(bench.program()).unwrap().permissions();
        assert_eq!(mode.mode() & 0o777, 0o755);
    }

    #[test]
    fn leaves_the_appimage_alone_on_error() {
        let bench = Bench::new("error");
        let program = bench.program();
        let good = package(&[1; 1000]);
        // Abîmé, coupé, annulé, hors ligne.
        assert!(install(&program, &good, || source(&[2; 1000]), |_| true).is_err());
        assert!(install(&program, &good, || source(&[1; 900]), |_| true).is_err());
        assert!(install(&program, &good, || source(&[1; 1000]), |_| false).is_err());
        let offline = || Err("hors ligne".to_owned());
        assert!(install(&program, &good, offline, |_| true).is_err());
        // Annulé une fois tout reçu.
        let calls = Cell::new(0);
        let late = |_| {
            calls.set(calls.get() + 1);
            calls.get() < 2
        };
        assert!(install(&program, &good, || source(&[1; 1000]), late).is_err());
        assert_eq!(calls.get(), 2);
        assert_eq!(std::fs::read(&program).unwrap(), b"old");
        assert_eq!(bench.names(), ["w.AppImage"]);
    }

    #[test]
    fn removes_only_old_working_folders() {
        let bench = Bench::new("clean");
        let work = bench.0.join(format!("{WORK_PREFIX}1"));
        std::fs::create_dir(&work).unwrap();
        std::fs::create_dir(bench.0.join("other")).unwrap();
        clean_dir(&bench.0, STALE);
        assert!(work.exists());
        clean_dir(&bench.0, Duration::ZERO);
        assert_eq!(bench.names(), ["other", "w.AppImage"]);
    }
}
