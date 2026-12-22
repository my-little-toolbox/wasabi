//! Dossier courant partagé entre l'explorateur et le shell du terminal.
//!
//! - L'explorateur change de dossier : on tape `cd` dans le shell, mais
//!   seulement quand il attend une commande (aucun programme au premier plan)
//!   et que l'utilisateur n'a rien commencé à taper. Sinon, le `cd` attend.
//! - Le shell change de dossier (`cd` tapé par l'utilisateur) : l'explorateur
//!   le suit. Une demande de `cd` en attente est alors abandonnée : c'est le
//!   choix le plus récent qui compte.
//! - Une commande tapée (Entrée) s'est terminée : l'explorateur relit le
//!   dossier (`touch`, `rm`…). On guette Entrée plutôt que le passage du
//!   shell d'occupé à libre : une commande brève passe souvent entre deux
//!   images, et une commande interne (`echo > f`) n'occupe jamais le terminal.
//!
//! - Une cible du Makefile est choisie (bouton « Makefile ») : `make <cible>`
//!   est tapé puis validé, aux mêmes conditions qu'un `cd` et après celui qui
//!   attendrait encore (`Job::Make`, `make_command`).
//!
//! - Le bouton « Lancer » d'un projet Rust : `cargo run`, aux mêmes
//!   conditions (`Job::CargoRun`, `cargo_command`).
//!
//! - L'éditeur de texte en ligne de commande (bouton « Éditeur », Ctrl+E) :
//!   sa commande suivie des fichiers choisis, aux mêmes conditions
//!   (`Job::Editor`, `editor_command`).
//!
//! - Des fichiers sont déposés sur le terminal : leurs chemins s'écrivent
//!   sur la ligne en cours, sans Entrée (`dropped_paths`), comme un collage.
//!
//! - Plusieurs terminaux : seul le terminal actif suit l'explorateur et le
//!   fait suivre. Les autres (`update` sans dossier de l'explorateur) gardent
//!   leur dossier et finissent leurs commandes. Un terminal qui redevient
//!   actif (`follow`) emmène l'explorateur dans son dossier.
//!
//! Seuls les *changements* sont suivis, ce qui évite les allers-retours :
//! l'explorateur lit ses dossiers en arrière-plan, et pendant cette lecture il
//! affiche encore l'ancien.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Sans effet visible au bout de ce délai, un `cd` envoyé est tenu pour
/// échoué (droits insuffisants…) : on ne l'attend plus.
const CD_TIMEOUT: Duration = Duration::from_secs(2);

/// Le shell doit être au repos depuis ce délai : juste après une commande,
/// il reprend la main avant de réafficher son invite, et un `cd` tapé à ce
/// moment s'afficherait deux fois.
pub const IDLE_DELAY: Duration = Duration::from_millis(150);

#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    /// Taper ces octets dans le shell.
    Type(Vec<u8>),
    /// Afficher ce dossier dans l'explorateur.
    Navigate(PathBuf),
    /// Relire le dossier de l'explorateur : une commande vient de finir.
    Refresh,
}

/// Commande lancée depuis l'interface, tapée puis validée dans le shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// `make <target>` pour le Makefile de `folder`.
    Make { folder: PathBuf, target: String },
    /// `cargo run` pour le projet Rust de `folder`.
    CargoRun { folder: PathBuf },
    /// L'éditeur de l'utilisateur (`command`, réglage des préférences), lancé
    /// depuis `folder` sur `files`.
    Editor {
        folder: PathBuf,
        command: String,
        files: Vec<PathBuf>,
    },
}

impl Job {
    /// Octets à taper, Entrée comprise ; `None` si c'est impossible sans
    /// risque. `shell` : dossier courant du shell.
    fn command(&self, shell: Option<&Path>) -> Option<Vec<u8>> {
        match self {
            Job::Make { folder, target } => make_command(folder, target, shell),
            Job::CargoRun { folder } => cargo_command(folder, shell),
            Job::Editor {
                folder,
                command,
                files,
            } => editor_command(command, folder, files, shell),
        }
    }
}

#[derive(Debug)]
pub struct DirectorySync {
    /// Dossier de l'explorateur à l'image précédente.
    explorer: PathBuf,
    /// Dossier du shell à l'image précédente.
    shell: Option<PathBuf>,
    /// `cd` à taper dès que possible.
    pending: Option<PathBuf>,
    /// Commande à lancer dès que possible (`make`, `cargo run`).
    job: Option<Job>,
    /// `cd` tapé, pas encore constaté.
    sent: Option<(PathBuf, Instant)>,
    /// L'utilisateur a commencé une ligne sans la valider.
    line_dirty: bool,
    /// Depuis quand le shell attend une commande.
    idle_since: Option<Instant>,
    /// Entrée vient d'être tapée (pas encore datée).
    entered: bool,
    /// Dernière commande validée, dont on attend la fin.
    submitted: Option<Instant>,
}

impl DirectorySync {
    /// Le shell démarre dans `start`, le dossier de l'explorateur.
    pub fn new(start: PathBuf) -> Self {
        Self {
            shell: Some(start.clone()),
            explorer: start,
            pending: None,
            job: None,
            sent: None,
            line_dirty: false,
            idle_since: None,
            entered: false,
            submitted: None,
        }
    }

    /// Octets tapés par l'utilisateur : la ligne est-elle entamée ?
    pub fn note_input(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            // Entrée, Ctrl+C, Ctrl+D, Ctrl+U : plus rien en cours de saisie.
            self.line_dirty = !matches!(byte, b'\r' | b'\n' | 0x03 | 0x04 | 0x15);
            self.entered |= byte == b'\r';
        }
    }

    /// Lance `job` dès que le shell attend une commande. Remplace une
    /// demande encore en attente : la dernière compte.
    pub fn run(&mut self, job: Job) {
        self.job = Some(job);
    }

    /// Le terminal redevient actif alors que l'explorateur est dans
    /// `explorer` : à la prochaine image, l'explorateur va dans le dossier du
    /// shell (le terminal garde le sien, et ce qu'on y faisait).
    pub fn follow(&mut self, explorer: &Path) {
        self.explorer = explorer.to_path_buf();
        self.shell = None;
        self.pending = None;
    }

    /// Une commande est lancée ou vient de l'être, ou l'utilisateur a
    /// commencé une ligne : une commande de l'interface la dérangerait (sans
    /// compter le programme au premier plan, que voit `Session::is_busy`).
    pub fn is_occupied(&self) -> bool {
        self.job.is_some() || self.entered || self.submitted.is_some() || self.line_dirty
    }

    /// Un `cd` ou une commande attend : il faut revenir voir sans attendre
    /// d'événement.
    pub fn is_waiting(&self) -> bool {
        self.pending.is_some() || self.job.is_some() || self.entered || self.submitted.is_some()
    }

    /// À appeler à chaque image. `explorer` : dossier de l'explorateur, pour
    /// le terminal actif seulement (les autres ne le suivent pas).
    /// `shell_idle` : le shell attend une commande.
    pub fn update(
        &mut self,
        explorer: Option<&Path>,
        shell: Option<&Path>,
        shell_idle: bool,
        now: Instant,
    ) -> Option<Step> {
        if std::mem::take(&mut self.entered) {
            self.submitted = Some(now);
        }
        if let Some(shell) = shell
            && self.shell.as_deref() != Some(shell)
        {
            self.shell = Some(shell.to_path_buf());
            let ours = self.sent.take().is_some_and(|(target, _)| target == shell);
            self.pending = None;
            if let Some(explorer) = explorer
                && !ours
                && shell != explorer
            {
                return Some(Step::Navigate(shell.to_path_buf()));
            }
        }

        match explorer {
            Some(explorer) if explorer != self.explorer => {
                self.explorer = explorer.to_path_buf();
                self.pending =
                    (self.shell.as_deref() != Some(explorer)).then(|| explorer.to_path_buf());
            }
            Some(_) => {}
            // Terminal inactif : aucun `cd` pour suivre l'explorateur.
            None => self.pending = None,
        }

        if self
            .sent
            .as_ref()
            .is_some_and(|(_, at)| now.duration_since(*at) > CD_TIMEOUT)
        {
            self.sent = None;
        }
        self.idle_since = match (shell_idle, self.idle_since) {
            (false, _) => None,
            (true, None) => Some(now),
            (true, since) => since,
        };
        let settled = self
            .idle_since
            .is_some_and(|since| now.duration_since(since) >= IDLE_DELAY);
        if self.sent.is_none()
            && settled
            && !self.line_dirty
            && let Some(target) = self.pending.take()
            // Un chemin impossible à taper sans risque est abandonné.
            && let Some(command) = cd_command(&target)
        {
            self.sent = Some((target, now));
            return Some(Step::Type(command));
        }
        // Après le `cd` : la commande s'affiche alors sans `-C` ni
        // `--manifest-path`.
        if self.sent.is_none()
            && self.pending.is_none()
            && settled
            && !self.line_dirty
            && let Some(job) = self.job.take()
        {
            // Une commande impossible à taper sans risque est abandonnée.
            if let Some(command) = job.command(self.shell.as_deref()) {
                // Comme une commande validée au clavier : relecture à la fin.
                self.idle_since = None;
                self.submitted = Some(now);
                return Some(Step::Type(command));
            }
        }

        let finished = self
            .submitted
            .is_some_and(|at| now.duration_since(at) >= IDLE_DELAY);
        if settled && finished {
            self.submitted = None;
            return Some(Step::Refresh);
        }
        None
    }
}

/// ` cd -- '<chemin>'` puis Entrée. L'espace en tête évite l'historique dans
/// la plupart des configurations (bash `ignorespace`, zsh
/// `HIST_IGNORE_SPACE`). Un chemin contenant un caractère de contrôle n'est
/// pas tapé (voir [`quoted`]).
pub fn cd_command(path: &Path) -> Option<Vec<u8>> {
    let mut command = b" cd -- ".to_vec();
    command.extend(quoted(path, true)?);
    command.push(b'\r');
    Some(command)
}

/// `make <cible>` puis Entrée, avec `-C '<dossier>'` si le shell n'est pas
/// dans le dossier du Makefile. Sans espace en tête : la commande reste dans
/// l'historique, pour la relancer. Rien si la cible commence par `-` (elle
/// serait lue comme une option) ou si la cible ou le dossier contiennent un
/// caractère de contrôle.
pub fn make_command(folder: &Path, target: &str, shell: Option<&Path>) -> Option<Vec<u8>> {
    if target.is_empty() || target.starts_with('-') {
        return None;
    }
    let mut command = b"make ".to_vec();
    if shell != Some(folder) {
        command.extend_from_slice(b"-C ");
        command.extend(quoted(folder, false)?);
        command.push(b' ');
    }
    command.extend(quoted(Path::new(target), false)?);
    command.push(b'\r');
    Some(command)
}

/// `cargo run` puis Entrée, avec `--manifest-path '<dossier>/Cargo.toml'`
/// si le shell n'est pas dans le dossier du projet. Gardée dans
/// l'historique, comme `make`. Rien si le dossier contient un caractère de
/// contrôle.
pub fn cargo_command(folder: &Path, shell: Option<&Path>) -> Option<Vec<u8>> {
    let mut command = b"cargo run".to_vec();
    if shell != Some(folder) {
        command.extend_from_slice(b" --manifest-path ");
        command.extend(quoted(&folder.join("Cargo.toml"), false)?);
    }
    command.push(b'\r');
    Some(command)
}

/// Commande de l'éditeur puis les fichiers, et Entrée. La commande vient des
/// préférences : elle est tapée telle quelle (arguments compris), mais
/// refusée si elle est vide ou contient un caractère de contrôle. Les
/// fichiers du dossier où est le shell s'écrivent par leur nom (`./-x` pour
/// un nom qui ressemble à une option), les autres par leur chemin complet ;
/// tous entre guillemets si besoin. Gardée dans l'historique, comme `make`.
pub fn editor_command(
    editor: &str,
    folder: &Path,
    files: &[PathBuf],
    shell: Option<&Path>,
) -> Option<Vec<u8>> {
    let editor = editor.trim();
    if editor.is_empty() || editor.chars().any(char::is_control) {
        return None;
    }
    let mut command = editor.as_bytes().to_vec();
    for file in files {
        let name = file
            .strip_prefix(folder)
            .ok()
            .filter(|name| shell == Some(folder) && name.components().count() == 1);
        let argument = match name {
            Some(name) if name.as_os_str().as_encoded_bytes().starts_with(b"-") => {
                Path::new(".").join(name)
            }
            Some(name) => name.to_path_buf(),
            None => file.clone(),
        };
        command.push(b' ');
        command.extend(quoted(&argument, false)?);
    }
    command.push(b'\r');
    Some(command)
}

/// Chemins déposés sur le terminal, à écrire sur la ligne en cours comme
/// arguments, sans Entrée : `vim ` puis un dépôt, et il ne reste qu'à
/// valider. Chacun est suivi d'une espace, pour enchaîner les dépôts. Rien
/// n'est écrit si l'un d'eux contient un caractère de contrôle.
pub fn dropped_paths(paths: &[PathBuf]) -> Option<Vec<u8>> {
    let mut text = Vec::new();
    for path in paths {
        text.extend(quoted(path, false)?);
        text.push(b' ');
    }
    (!text.is_empty()).then_some(text)
}

/// Le chemin tel qu'un shell le relit à l'identique. Entre guillemets
/// simples, qui marchent avec bash, zsh et fish ; un `'` du chemin devient
/// `'\''`. Sans `always`, un chemin fait seulement de caractères sans
/// signification pour le shell reste nu, plus lisible. Un chemin contenant un
/// caractère de contrôle (retour à la ligne, Échap…) est refusé : il pourrait
/// être interprété comme une touche.
fn quoted(path: &Path, always: bool) -> Option<Vec<u8>> {
    use std::os::unix::ffi::OsStrExt;
    let bytes = path.as_os_str().as_bytes();
    if bytes.iter().any(|b| b.is_ascii_control()) {
        return None;
    }
    let plain = |b: &u8| b.is_ascii_alphanumeric() || b"/._-+,:@".contains(b);
    if !always && !bytes.is_empty() && bytes.iter().all(plain) {
        return Some(bytes.to_vec());
    }
    let mut text = b"'".to_vec();
    for &byte in bytes {
        if byte == b'\'' {
            text.extend_from_slice(b"'\\''");
        } else {
            text.push(byte);
        }
    }
    text.push(b'\'');
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(path: &str) -> PathBuf {
        PathBuf::from(path)
    }

    fn make(folder: &str, target: &str) -> Job {
        Job::Make {
            folder: p(folder),
            target: target.to_owned(),
        }
    }

    /// Une image toutes les `IDLE_DELAY` : un shell au repos l'est depuis
    /// assez longtemps dès la deuxième image.
    struct Clock {
        sync: DirectorySync,
        now: Instant,
    }

    impl Clock {
        fn new(start: &str) -> Self {
            Self {
                sync: DirectorySync::new(p(start)),
                now: Instant::now(),
            }
        }

        fn update(&mut self, explorer: &str, shell: &str, idle: bool) -> Option<Step> {
            self.now += IDLE_DELAY;
            self.sync
                .update(Some(&p(explorer)), Some(&p(shell)), idle, self.now)
        }

        /// Image d'un terminal inactif.
        fn inactive(&mut self, shell: &str, idle: bool) -> Option<Step> {
            self.now += IDLE_DELAY;
            self.sync.update(None, Some(&p(shell)), idle, self.now)
        }

        fn typed(&mut self, explorer: &str, shell: &str) -> String {
            match self.update(explorer, shell, true) {
                Some(Step::Type(bytes)) => String::from_utf8(bytes).unwrap(),
                other => panic!("attendu un cd, obtenu {other:?}"),
            }
        }
    }

    #[test]
    fn explorer_change_types_cd_when_idle() {
        let mut c = Clock::new("/a");
        assert_eq!(c.update("/a", "/a", true), None);
        // Un programme tourne : on attend.
        assert_eq!(c.update("/b", "/a", false), None);
        // Il vient de finir : on laisse au shell le temps d'afficher l'invite.
        assert_eq!(c.update("/b", "/a", true), None);
        assert_eq!(c.typed("/b", "/a"), " cd -- '/b'\r");
        // Le shell arrive dans /b : rien à faire, pas de retour vers l'explorateur.
        assert_eq!(c.update("/b", "/b", true), None);
        assert_eq!(c.update("/b", "/b", true), None);
        assert!(!c.sync.is_waiting());
    }

    #[test]
    fn shell_change_moves_explorer_once() {
        let mut c = Clock::new("/a");
        assert_eq!(c.update("/a", "/c", true), Some(Step::Navigate(p("/c"))));
        // Lecture du dossier en cours : l'explorateur montre encore /a.
        assert_eq!(c.update("/a", "/c", true), None);
        // Lecture terminée.
        assert_eq!(c.update("/c", "/c", true), None);
        assert_eq!(c.update("/c", "/c", true), None);
    }

    #[test]
    fn unreadable_shell_folder_does_not_pull_the_shell_back() {
        let mut c = Clock::new("/a");
        c.update("/a", "/secret", true);
        // L'explorateur n'a pas pu lire /secret et reste sur /a.
        for _ in 0..3 {
            assert_eq!(c.update("/a", "/secret", true), None);
        }
    }

    #[test]
    fn waits_for_an_empty_line() {
        let mut c = Clock::new("/a");
        c.update("/a", "/a", true);
        c.sync.note_input(b"ls -");
        assert_eq!(c.update("/b", "/a", true), None);
        assert!(c.sync.is_waiting());
        c.sync.note_input(b"l\r");
        assert_eq!(c.typed("/b", "/a"), " cd -- '/b'\r");
    }

    #[test]
    fn shell_cd_cancels_a_pending_one() {
        let mut c = Clock::new("/a");
        c.sync.note_input(b"cd /d");
        assert_eq!(c.update("/b", "/a", true), None);
        c.sync.note_input(b"\r");
        // La commande tapée l'emporte sur le cd en attente.
        assert_eq!(c.update("/b", "/d", true), Some(Step::Navigate(p("/d"))));
        // Puis la commande est finie : relecture (utile pour `cd /d && touch x`).
        assert_eq!(c.update("/b", "/d", true), Some(Step::Refresh));
        assert_eq!(c.update("/d", "/d", true), None);
        assert!(!c.sync.is_waiting());
    }

    #[test]
    fn failed_cd_is_forgotten() {
        let mut c = Clock::new("/a");
        c.update("/a", "/a", true);
        c.typed("/b", "/a");
        // Le shell n'a pas pu y aller ; un nouveau dossier finit par passer.
        assert_eq!(c.update("/c", "/a", true), None);
        c.now += CD_TIMEOUT;
        assert_eq!(c.typed("/c", "/a"), " cd -- '/c'\r");
    }

    #[test]
    fn refreshes_when_a_typed_command_ends() {
        let mut c = Clock::new("/a");
        c.update("/a", "/a", true);
        // Commande brève : jamais vue en cours.
        c.sync.note_input(b"touch x\r");
        assert_eq!(c.update("/a", "/a", true), None);
        assert_eq!(c.update("/a", "/a", true), Some(Step::Refresh));
        assert_eq!(c.update("/a", "/a", true), None);
        assert!(!c.sync.is_waiting());

        // Commande longue : rien tant qu'elle tourne.
        c.sync.note_input(b"sleep 9\r");
        for _ in 0..3 {
            assert_eq!(c.update("/a", "/a", false), None);
        }
        assert_eq!(c.update("/a", "/a", true), None);
        assert_eq!(c.update("/a", "/a", true), Some(Step::Refresh));

        // Saisie sans Entrée : rien.
        c.sync.note_input(b"ls");
        assert_eq!(c.update("/a", "/a", true), None);
        assert_eq!(c.update("/a", "/a", true), None);
    }

    #[test]
    fn runs_make_after_the_pending_cd() {
        let mut c = Clock::new("/a");
        c.update("/a", "/a", true);
        // L'explorateur est allé dans /b et on y choisit une cible.
        c.sync.run(make("/b", "test"));
        assert_eq!(c.typed("/b", "/a"), " cd -- '/b'\r");
        assert!(c.sync.is_waiting());
        assert_eq!(c.typed("/b", "/b"), "make test\r");
        // La commande tourne, puis finit : relecture du dossier.
        assert_eq!(c.update("/b", "/b", false), None);
        assert_eq!(c.update("/b", "/b", true), None);
        assert_eq!(c.update("/b", "/b", true), Some(Step::Refresh));
        assert!(!c.sync.is_waiting());
    }

    #[test]
    fn make_waits_for_an_empty_line() {
        let mut c = Clock::new("/a");
        c.update("/a", "/a", true);
        c.sync.note_input(b"git sta");
        c.sync.run(make("/a", "build"));
        assert_eq!(c.update("/a", "/a", true), None);
        assert_eq!(c.update("/a", "/a", false), None);
        c.sync.note_input(b"\x15");
        assert_eq!(c.update("/a", "/a", true), None);
        assert_eq!(c.typed("/a", "/a"), "make build\r");
    }

    #[test]
    fn runs_cargo_after_the_pending_cd() {
        let mut c = Clock::new("/a");
        c.update("/a", "/a", true);
        c.sync.run(Job::CargoRun { folder: p("/b") });
        assert_eq!(c.typed("/b", "/a"), " cd -- '/b'\r");
        assert_eq!(c.typed("/b", "/b"), "cargo run\r");
        assert_eq!(c.update("/b", "/b", false), None);
        assert_eq!(c.update("/b", "/b", true), None);
        assert_eq!(c.update("/b", "/b", true), Some(Step::Refresh));
        assert!(!c.sync.is_waiting());
    }

    #[test]
    fn cargo_command_is_safe() {
        let cargo = |folder: &str, shell: &str| {
            cargo_command(Path::new(folder), Some(Path::new(shell)))
                .map(|b| String::from_utf8(b).unwrap())
        };
        assert_eq!(cargo("/a", "/a"), Some("cargo run\r".to_owned()));
        // Le shell n'a pas pu y aller : `--manifest-path`.
        assert_eq!(
            cargo("/l'été", "/a"),
            Some("cargo run --manifest-path '/l'\\''été/Cargo.toml'\r".to_owned())
        );
        assert_eq!(
            cargo("/x/projet", "/a"),
            Some("cargo run --manifest-path /x/projet/Cargo.toml\r".to_owned())
        );
        assert_eq!(cargo("/a\n", "/b"), None);
    }

    #[test]
    fn runs_the_editor_after_the_pending_cd() {
        let mut c = Clock::new("/a");
        c.update("/a", "/a", true);
        c.sync.run(Job::Editor {
            folder: p("/b"),
            command: "nano".to_owned(),
            files: vec![p("/b/notes.txt")],
        });
        assert_eq!(c.typed("/b", "/a"), " cd -- '/b'\r");
        assert_eq!(c.typed("/b", "/b"), "nano notes.txt\r");
    }

    #[test]
    fn editor_command_is_safe() {
        let editor = |command: &str, files: &[&str], shell: &str| {
            let files: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
            editor_command(command, Path::new("/a"), &files, Some(Path::new(shell)))
                .map(|b| String::from_utf8(b).unwrap())
        };
        assert_eq!(editor("nano", &[], "/a"), Some("nano\r".to_owned()));
        assert_eq!(
            editor(" vim -p ", &["/a/x.rs", "/a/l'été", "/a/-n"], "/a"),
            Some("vim -p x.rs 'l'\\''été' ./-n\r".to_owned())
        );
        // Le shell n'est pas dans le dossier : chemins complets.
        assert_eq!(
            editor("nano", &["/a/x.rs", "/a/$HOME"], "/b"),
            Some("nano /a/x.rs '/a/$HOME'\r".to_owned())
        );
        assert_eq!(editor("", &["/a/x"], "/a"), None);
        assert_eq!(editor("nano\rrm -rf ~", &[], "/a"), None);
        assert_eq!(editor("nano", &["/a/x\ny"], "/a"), None);
    }

    #[test]
    fn make_command_is_safe() {
        let make = |folder: &str, target: &str, shell: &str| {
            make_command(Path::new(folder), target, Some(Path::new(shell)))
                .map(|b| String::from_utf8(b).unwrap())
        };
        assert_eq!(make("/a", "all", "/a"), Some("make all\r".to_owned()));
        // Le shell n'a pas pu y aller : `-C`.
        assert_eq!(
            make("/l'été", "dist/x.tgz", "/a"),
            Some("make -C '/l'\\''été' dist/x.tgz\r".to_owned())
        );
        assert_eq!(make("/a", "a;rm", "/a"), Some("make 'a;rm'\r".to_owned()));
        assert_eq!(make("/a", "-k", "/a"), None);
        assert_eq!(make("/a", "", "/a"), None);
        assert_eq!(make("/a", "x\ry", "/a"), None);
        assert_eq!(make("/a\n", "x", "/b"), None);
    }

    #[test]
    fn an_inactive_terminal_neither_follows_nor_leads() {
        let mut c = Clock::new("/a");
        c.update("/a", "/a", true);
        // L'explorateur part ailleurs, puis le terminal devient inactif :
        // le `cd` en attente est abandonné.
        assert_eq!(c.update("/b", "/a", false), None);
        assert_eq!(c.inactive("/a", true), None);
        assert_eq!(c.inactive("/a", true), None);
        // Un `cd` tapé dans ce terminal n'emmène pas l'explorateur.
        assert_eq!(c.inactive("/c", true), None);
        assert!(!c.sync.is_waiting());
    }

    #[test]
    fn an_inactive_terminal_still_runs_its_job() {
        let mut c = Clock::new("/a");
        c.update("/a", "/a", true);
        c.sync.run(Job::CargoRun { folder: p("/a") });
        assert!(c.sync.is_occupied());
        match c.inactive("/a", true) {
            Some(Step::Type(bytes)) => assert_eq!(bytes, b"cargo run\r"),
            other => panic!("attendu cargo run, obtenu {other:?}"),
        }
        assert!(c.sync.is_occupied());
        assert_eq!(c.inactive("/a", false), None);
        assert_eq!(c.inactive("/a", true), None);
        assert_eq!(c.inactive("/a", true), Some(Step::Refresh));
        assert!(!c.sync.is_occupied());
    }

    #[test]
    fn a_reactivated_terminal_leads_the_explorer() {
        let mut c = Clock::new("/a");
        c.update("/a", "/a", true);
        c.inactive("/c", true);
        // L'explorateur est dans /b quand le terminal redevient actif.
        c.sync.follow(&p("/b"));
        assert_eq!(c.update("/b", "/c", true), Some(Step::Navigate(p("/c"))));
        assert_eq!(c.update("/b", "/c", true), None);
        assert_eq!(c.update("/c", "/c", true), None);
        // Déjà au même endroit : rien.
        c.sync.follow(&p("/c"));
        assert_eq!(c.update("/c", "/c", true), None);
        assert!(!c.sync.is_waiting());
    }

    #[test]
    fn a_started_line_occupies_the_terminal() {
        let mut c = Clock::new("/a");
        assert!(!c.sync.is_occupied());
        c.sync.note_input(b"git sta");
        assert!(c.sync.is_occupied());
        c.sync.note_input(b"\x15");
        assert!(!c.sync.is_occupied());
    }

    #[test]
    fn quotes_paths() {
        let cd = |path: &str| cd_command(Path::new(path)).map(|b| String::from_utf8(b).unwrap());
        assert_eq!(
            cd("/l'été $HOME"),
            Some(" cd -- '/l'\\''été $HOME'\r".to_owned())
        );
        assert_eq!(cd("/a\nrm -rf ~"), None);
        assert_eq!(cd("/a\u{1b}[A"), None);
    }

    #[test]
    fn writes_dropped_paths_as_arguments() {
        let drop = |paths: &[&str]| {
            let paths: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
            dropped_paths(&paths).map(|b| String::from_utf8(b).unwrap())
        };
        assert_eq!(drop(&["/a/notes.txt"]), Some("/a/notes.txt ".to_owned()));
        assert_eq!(
            drop(&["/a/b c", "/l'été", "/x-1.tar.gz"]),
            Some("'/a/b c' '/l'\\''été' /x-1.tar.gz ".to_owned())
        );
        // Caractères que le shell interpréterait : entre guillemets.
        for path in ["/a/*", "/a/$HOME", "/a/~", "/a/!x", "/a;rm", "/a=b", "/a#"] {
            assert_eq!(drop(&[path]), Some(format!("'{path}' ")));
        }
        // Pas d'Entrée, jamais : un chemin piégé ne passe pas.
        assert_eq!(drop(&["/a", "/b\rrm -rf ~"]), None);
        assert_eq!(drop(&[]), None);
    }
}
