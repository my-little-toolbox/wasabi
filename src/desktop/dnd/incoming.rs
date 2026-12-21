//! Protocole XDND côté cible : ce que les autres applications déposent sur
//! Wasabi.
//!
//! winit ne reçoit que `text/uri-list`, or les archiveurs (Engrampa, File
//! Roller) ne proposent que l'enregistrement direct (XDS) : les fichiers
//! n'existent pas encore. Wasabi pose donc `XdndProxy` sur sa fenêtre : les
//! sources s'adressent à une fenêtre invisible de sa propre connexion, et
//! winit ne voit plus aucun dépôt.
//!
//! - `text/uri-list` : fichiers lus dès le survol, comme le faisait winit.
//! - XDS (`XdndDirectSave0`,
//!   <https://www.freedesktop.org/wiki/Specifications/direct-save/>) : Wasabi
//!   indique le dossier visé, et c'est la source qui y écrit. Wasabi n'écrit
//!   rien ; le nom proposé par la source n'écrase jamais un élément existant
//!   (un nom libre est choisi).

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt as _, PropMode, SelectionNotifyEvent, Timestamp,
    Window,
};
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{CURRENT_TIME, NONE};

use super::xdnd::{Atoms, X11};
use crate::fs::paste::copy_name;
use crate::fs::uri::{file_uri, paths_of_uri_list};

/// Au-delà, un dépôt XDS sans réponse de l'interface ou de la source est
/// refusé : la source ne doit pas attendre indéfiniment.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(10);

/// Ce qu'une autre application fait glisser au-dessus de Wasabi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arrival {
    /// Fichiers existants ; `dropped` : déposés, à prendre par
    /// [`X11::take_dropped_files`].
    Files { paths: Vec<PathBuf>, dropped: bool },
    /// Enregistrement direct ; `dropped` : déposé, en attente du dossier
    /// ([`X11::direct_save`]).
    DirectSave { dropped: bool },
}

/// Format retenu parmi ceux de la source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    UriList,
    DirectSave,
}

#[derive(Debug)]
enum Phase {
    Hovering,
    /// Déposé ; pour XDS, l'interface doit encore désigner le dossier.
    Dropped(Instant),
    /// XDS : l'interface a répondu, le fil prépare la demande à la source.
    Answering(Instant),
    /// XDS : la source a reçu le dossier et doit répondre.
    Saving {
        folder: PathBuf,
        since: Instant,
    },
}

#[derive(Debug)]
struct Session {
    source: Window,
    /// Fenêtre visée, telle que la source la nomme (la nôtre, pas le proxy).
    target: Window,
    format: Option<Format>,
    /// Heure du dernier `XdndPosition`, pour demander la sélection.
    time: Timestamp,
    /// Fichiers lus (`text/uri-list`), et demande envoyée.
    paths: Option<Vec<PathBuf>>,
    requested: bool,
    /// Acceptation annoncée dans le dernier `XdndStatus`.
    told: Option<bool>,
    phase: Phase,
}

/// État partagé entre le fil X et l'interface.
#[derive(Debug, Default)]
pub struct Incoming {
    session: Option<Session>,
    /// L'interface désigne un dossier où enregistrer (XDS).
    accepting: bool,
    /// Dossier où une source vient d'enregistrer : à relire.
    saved: Option<PathBuf>,
}

impl X11 {
    /// Messages XDND adressés à notre proxy. Renvoie vrai s'il faut
    /// réveiller l'interface.
    pub(super) fn receive(&self, message: &ClientMessageEvent) -> bool {
        let atoms = &self.atoms;
        let data = message.data.as_data32();
        let kind = message.type_;
        let mut incoming = self.incoming();
        if kind == atoms.XdndEnter {
            let types = if data[1] & 1 == 1 {
                self.type_list(data[0])
            } else {
                data[2..5].iter().copied().filter(|&t| t != NONE).collect()
            };
            incoming.session = Some(Session {
                source: data[0],
                target: message.window,
                format: choose(&types, atoms),
                time: CURRENT_TIME,
                paths: None,
                requested: false,
                told: None,
                phase: Phase::Hovering,
            });
            incoming.accepting = false;
            return true;
        }
        let accepting = incoming.accepting;
        let Some(session) = incoming.session.as_mut().filter(|s| s.source == data[0]) else {
            return false;
        };
        if kind == atoms.XdndPosition {
            if !matches!(session.phase, Phase::Hovering) {
                return false;
            }
            session.time = data[3];
            if session.format == Some(Format::UriList) && !session.requested {
                session.requested = true;
                let _ = self.conn.convert_selection(
                    self.proxy,
                    atoms.XdndSelection,
                    atoms.TEXT_URI_LIST,
                    atoms.WASABI_XDND,
                    session.time,
                );
            }
            self.status(session, accepting);
            true
        } else if kind == atoms.XdndLeave {
            if matches!(session.phase, Phase::Hovering) {
                incoming.session = None;
            }
            true
        } else if kind == atoms.XdndDrop {
            if !matches!(session.phase, Phase::Hovering) {
                return false;
            }
            let accepted = match session.format {
                Some(Format::UriList) => true,
                Some(Format::DirectSave) => accepting,
                None => false,
            };
            if !accepted {
                self.finish(session, false);
                incoming.session = None;
                return true;
            }
            session.time = data[2];
            session.phase = Phase::Dropped(Instant::now());
            // Fichiers déjà lus : la source peut conclure tout de suite.
            if session.format == Some(Format::UriList) && session.paths.is_some() {
                self.finish(session, true);
            }
            true
        } else {
            false
        }
    }

    /// Réponse de la source à une demande de sélection sur notre proxy.
    pub(super) fn selection_arrived(&self, notify: &SelectionNotifyEvent) -> bool {
        let atoms = &self.atoms;
        let value = (notify.property != NONE)
            .then(|| self.read_property(notify.property))
            .flatten()
            .unwrap_or_default();
        let mut incoming = self.incoming();
        let Some(session) = incoming.session.as_mut() else {
            return false;
        };
        if notify.target == atoms.TEXT_URI_LIST && session.format == Some(Format::UriList) {
            let text = String::from_utf8_lossy(&value);
            session.paths = Some(paths_of_uri_list(&text));
            if matches!(session.phase, Phase::Dropped(_)) {
                self.finish(session, true);
            }
            return true;
        }
        if notify.target != atoms.XdndDirectSave0 {
            return false;
        }
        let Phase::Saving { folder, .. } = &session.phase else {
            return false;
        };
        let folder = folder.clone();
        // « S » : enregistré ; « E » : erreur, déjà signalée par la source ;
        // « F » : la source demande de copier les données elle-même, ce que
        // Wasabi ne fait pas.
        let saved = value.first() == Some(&b'S');
        if saved {
            incoming.saved = Some(folder);
        }
        if let Some(session) = incoming.session.take() {
            self.finish(&session, saved);
        }
        true
    }

    /// État du glisser venu d'ailleurs ; refuse ce qui attend depuis trop
    /// longtemps.
    pub fn arrival(&self) -> Option<Arrival> {
        let mut incoming = self.incoming();
        let session = incoming.session.as_ref()?;
        let expired = match &session.phase {
            Phase::Hovering => false,
            Phase::Dropped(since) | Phase::Answering(since) | Phase::Saving { since, .. } => {
                since.elapsed() > ANSWER_TIMEOUT
            }
        };
        if expired {
            let session = incoming.session.take()?;
            self.finish(&session, false);
            return None;
        }
        let dropped = matches!(session.phase, Phase::Dropped(_));
        match session.format? {
            Format::UriList => Some(Arrival::Files {
                paths: session.paths.clone().unwrap_or_default(),
                dropped: dropped && session.paths.is_some(),
            }),
            Format::DirectSave => match session.phase {
                Phase::Hovering | Phase::Dropped(_) => Some(Arrival::DirectSave { dropped }),
                Phase::Answering(_) | Phase::Saving { .. } => None,
            },
        }
    }

    /// Fichiers déposés, une seule fois.
    pub fn take_dropped_files(&self) -> Vec<PathBuf> {
        let mut incoming = self.incoming();
        let delivered = incoming.session.as_ref().is_some_and(|s| {
            s.format == Some(Format::UriList) && matches!(s.phase, Phase::Dropped(_))
        });
        if !delivered {
            return Vec::new();
        }
        incoming
            .session
            .take()
            .and_then(|s| s.paths)
            .unwrap_or_default()
    }

    /// L'interface désigne (ou non) un dossier où enregistrer : la source
    /// l'apprend sans attendre le prochain mouvement.
    pub fn set_accepting(&self, accepting: bool) {
        let mut incoming = self.incoming();
        incoming.accepting = accepting;
        if let Some(session) = incoming.session.as_mut()
            && session.format == Some(Format::DirectSave)
            && matches!(session.phase, Phase::Hovering)
            && session.told.is_some_and(|told| told != accepting)
        {
            self.status(session, accepting);
        }
    }

    /// L'interface répond à l'enregistrement direct déposé : une seule
    /// réponse est prise, [`X11::direct_save`] la donne ensuite à la source.
    pub fn claim(&self) -> bool {
        let mut incoming = self.incoming();
        let Some(session) = incoming.session.as_mut() else {
            return false;
        };
        let waiting = session.format == Some(Format::DirectSave)
            && matches!(session.phase, Phase::Dropped(_));
        if waiting {
            session.phase = Phase::Answering(Instant::now());
        }
        waiting
    }

    /// Dossier où la source doit enregistrer ce qu'elle a déposé, ou `None`
    /// pour refuser. Lit le disque : hors du fil de l'interface.
    pub fn direct_save(&self, folder: Option<&Path>) {
        let mut incoming = self.incoming();
        let Some(session) = incoming.session.as_mut() else {
            return;
        };
        if !matches!(session.phase, Phase::Answering(_)) {
            return;
        }
        let name = self
            .read_window_property(session.source, self.atoms.XdndDirectSave0)
            .and_then(|bytes| valid_name(&bytes));
        let target = folder.zip(name).and_then(|(folder, name)| {
            let path = free_path(folder, &name)?;
            Some((folder.to_path_buf(), path))
        });
        let Some((folder, path)) = target else {
            if let Some(session) = incoming.session.take() {
                self.finish(&session, false);
            }
            return;
        };
        let uri = file_uri(&path);
        let _ = self.conn.change_property8(
            PropMode::REPLACE,
            session.source,
            self.atoms.XdndDirectSave0,
            self.atoms.TEXT_PLAIN,
            uri.as_bytes(),
        );
        let _ = self.conn.convert_selection(
            self.proxy,
            self.atoms.XdndSelection,
            self.atoms.XdndDirectSave0,
            self.atoms.XdndDirectSave0,
            session.time,
        );
        let _ = self.conn.flush();
        session.phase = Phase::Saving {
            folder,
            since: Instant::now(),
        };
    }

    /// Dossier où une source vient d'enregistrer, une seule fois.
    pub fn take_saved(&self) -> Option<PathBuf> {
        self.incoming().saved.take()
    }

    fn status(&self, session: &mut Session, accepting: bool) {
        let atoms = &self.atoms;
        let (accepted, action) = match session.format {
            // Comme winit : l'action est décidée par Wasabi au dépôt.
            Some(Format::UriList) => (true, atoms.XdndActionPrivate),
            Some(Format::DirectSave) if accepting => (true, atoms.XdndActionCopy),
            _ => (false, NONE),
        };
        session.told = Some(accepted);
        // Bit 1 : envoyer toutes les positions, même sans changement d'état.
        let flags = 0b10 | u32::from(accepted);
        let data = [session.target, flags, 0, 0, action];
        self.send_to(session.source, atoms.XdndStatus, data);
    }

    fn finish(&self, session: &Session, accepted: bool) {
        let atoms = &self.atoms;
        let action = match (accepted, session.format) {
            (false, _) | (_, None) => NONE,
            (true, Some(Format::UriList)) => atoms.XdndActionPrivate,
            (true, Some(Format::DirectSave)) => atoms.XdndActionCopy,
        };
        let data = [session.target, u32::from(accepted), action, 0, 0];
        self.send_to(session.source, atoms.XdndFinished, data);
    }

    fn type_list(&self, source: Window) -> Vec<u32> {
        self.conn
            .get_property(
                false,
                source,
                self.atoms.XdndTypeList,
                AtomEnum::ATOM,
                0,
                64,
            )
            .ok()
            .and_then(|c| c.reply().ok())
            .and_then(|r| r.value32().map(Iterator::collect))
            .unwrap_or_default()
    }

    /// Lit et supprime une propriété de notre proxy.
    fn read_property(&self, property: u32) -> Option<Vec<u8>> {
        let reply = self
            .conn
            .get_property(true, self.proxy, property, AtomEnum::ANY, 0, u32::MAX / 4)
            .ok()?
            .reply()
            .ok()?;
        (reply.format == 8).then_some(reply.value)
    }

    fn read_window_property(&self, window: Window, property: u32) -> Option<Vec<u8>> {
        let reply = self
            .conn
            .get_property(false, window, property, AtomEnum::ANY, 0, 1024)
            .ok()?
            .reply()
            .ok()?;
        (reply.format == 8).then_some(reply.value)
    }
}

/// `text/uri-list` d'abord (fichiers existants), sinon l'enregistrement direct.
fn choose(types: &[u32], atoms: &Atoms) -> Option<Format> {
    if types.contains(&atoms.TEXT_URI_LIST) {
        Some(Format::UriList)
    } else if types.contains(&atoms.XdndDirectSave0) {
        Some(Format::DirectSave)
    } else {
        None
    }
}

/// Nom proposé par la source, s'il désigne bien un élément du dossier.
fn valid_name(bytes: &[u8]) -> Option<OsString> {
    let name = OsStr::from_bytes(bytes);
    let plain = !bytes.is_empty()
        && bytes.len() <= 255
        && !bytes.contains(&b'/')
        && !bytes.contains(&0)
        && name != "."
        && name != "..";
    plain.then(|| name.to_owned())
}

/// Premier nom libre dans `folder` : « nom », « nom (copie) »… Rien n'est
/// jamais écrasé.
fn free_path(folder: &Path, name: &OsStr) -> Option<PathBuf> {
    if !folder.is_dir() {
        return None;
    }
    (0..1000)
        .map(|n| folder.join(copy_name(name, n, false)))
        .find(|path| path.symlink_metadata().is_err())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_plain_names() {
        assert_eq!(valid_name(b"xds.txt"), Some(OsString::from("xds.txt")));
        assert_eq!(valid_name(b""), None);
        assert_eq!(valid_name(b"."), None);
        assert_eq!(valid_name(b".."), None);
        assert_eq!(valid_name(b"../evil"), None);
        assert_eq!(valid_name(b"/etc/passwd"), None);
        assert_eq!(valid_name(b"a\0b"), None);
        assert_eq!(valid_name(&[b'a'; 256]), None);
    }

    #[test]
    fn never_proposes_an_existing_name() {
        let dir = std::env::temp_dir().join(format!("wasabi-xds-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let name = OsStr::new("xds.txt");
        assert_eq!(free_path(&dir, name), Some(dir.join("xds.txt")));
        std::fs::write(dir.join("xds.txt"), "").unwrap();
        assert_eq!(free_path(&dir, name), Some(dir.join("xds (copie).txt")));
        assert_eq!(free_path(&dir.join("absent"), name), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
