//! Sélection `CLIPBOARD` d'X11 (ICCCM), pour les fichiers : Wasabi la
//! détient après « Copier » ou « Couper », et la lit chez une autre
//! application avant « Coller ».
//!
//! Une connexion et une fenêtre invisible à part, servies par leur propre
//! fil : egui garde la sienne pour le texte. Quand l'un des deux prend le
//! presse-papiers, l'autre le perd, comme deux applications.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::Event;
use x11rb::protocol::xfixes::{ConnectionExt as _, SelectionEventMask};
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, PropMode, Property,
    SELECTION_NOTIFY_EVENT, SelectionNotifyEvent, SelectionRequestEvent, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{COPY_DEPTH_FROM_PARENT, COPY_FROM_PARENT, CURRENT_TIME, NONE};

use crate::model::clipboard::{FileClip, kde_cut_flag};

x11rb::atom_manager! {
    pub Atoms: AtomsCookie {
        CLIPBOARD,
        TARGETS,
        MULTIPLE,
        INCR,
        UTF8_STRING,
        GNOME: b"x-special/gnome-copied-files",
        URI_LIST: b"text/uri-list",
        KDE_CUT: b"application/x-kde-cutselection",
        TEXT_UTF8: b"text/plain;charset=utf-8",
        // Propriétés de notre fenêtre où arrivent les réponses.
        PROBE: b"WASABI_CLIPBOARD_PROBE",
        FETCH: b"WASABI_CLIPBOARD_FETCH",
    }
}

/// Étape d'une lecture du presse-papiers d'une autre application.
#[derive(Debug)]
enum Step {
    /// Formats proposés.
    Targets,
    /// Contenu dans `target` ; `kde` : demander ensuite si c'est coupé.
    Data { target: Atom, kde: bool },
    /// `application/x-kde-cutselection`, la liste d'URI déjà lue.
    KdeCut { uris: Vec<u8> },
}

#[derive(Debug)]
pub struct Fetch {
    step: Step,
    pub started: Instant,
    /// Transfert en plusieurs morceaux (`INCR`) en cours : déjà reçu.
    incr: Option<Vec<u8>>,
}

#[derive(Debug, Default)]
pub struct State {
    /// Ce que Wasabi propose, tant qu'il détient le presse-papiers.
    pub offered: Option<FileClip>,
    /// Wasabi a perdu le presse-papiers (pris par une autre application ou
    /// par egui) depuis la dernière lecture de ce drapeau.
    pub lost: bool,
    /// Une autre application détient le presse-papiers et y propose des
    /// fichiers.
    pub files_elsewhere: bool,
    /// Lecture en cours.
    pub fetch: Option<Fetch>,
    /// Fin d'une lecture : les fichiers, ou rien d'utilisable.
    pub fetched: Option<Option<FileClip>>,
}

pub struct X11 {
    conn: RustConnection,
    atoms: Atoms,
    window: Window,
    /// XFixes signale les changements de propriétaire.
    pub watching: bool,
    state: Mutex<State>,
}

impl X11 {
    /// `None` sans serveur X joignable.
    pub fn connect() -> Option<Self> {
        let (conn, screen) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots[screen].root;
        let atoms = Atoms::new(&conn).ok()?.reply().ok()?;
        let window = conn.generate_id().ok()?;
        conn.create_window(
            COPY_DEPTH_FROM_PARENT,
            window,
            root,
            -1,
            -1,
            1,
            1,
            0,
            WindowClass::INPUT_ONLY,
            COPY_FROM_PARENT,
            // Les morceaux d'un transfert `INCR` arrivent par ces événements.
            &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
        )
        .ok()?;
        let watching = conn
            .xfixes_query_version(5, 0)
            .ok()
            .and_then(|c| c.reply().ok())
            .is_some()
            && conn
                .xfixes_select_selection_input(
                    window,
                    atoms.CLIPBOARD,
                    SelectionEventMask::SET_SELECTION_OWNER
                        | SelectionEventMask::SELECTION_WINDOW_DESTROY
                        | SelectionEventMask::SELECTION_CLIENT_CLOSE,
                )
                .is_ok();
        conn.flush().ok()?;
        let x11 = Self {
            conn,
            atoms,
            window,
            watching,
            state: Mutex::default(),
        };
        // Une autre application a peut-être déjà copié des fichiers.
        x11.probe();
        Some(x11)
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Prend le presse-papiers avec ces fichiers.
    pub fn offer(&self, clip: FileClip) {
        {
            let mut state = self.state();
            state.offered = Some(clip);
            state.files_elsewhere = false;
            state.lost = false;
        }
        let _ = self
            .conn
            .set_selection_owner(self.window, self.atoms.CLIPBOARD, CURRENT_TIME);
        let _ = self.conn.flush();
    }

    /// Vide le presse-papiers, qu'il soit à Wasabi ou à une autre
    /// application (après avoir collé des éléments coupés).
    pub fn clear(&self) {
        {
            let mut state = self.state();
            state.offered = None;
            state.files_elsewhere = false;
        }
        let _ = self
            .conn
            .set_selection_owner(NONE, self.atoms.CLIPBOARD, CURRENT_TIME);
        let _ = self.conn.flush();
    }

    /// Demande le contenu du presse-papiers ; la réponse arrive dans
    /// `State::fetched`.
    pub fn fetch(&self) {
        {
            let mut state = self.state();
            state.fetched = None;
            state.fetch = Some(Fetch {
                step: Step::Targets,
                started: Instant::now(),
                incr: None,
            });
        }
        self.convert(self.atoms.TARGETS, self.atoms.FETCH);
    }

    fn probe(&self) {
        self.convert(self.atoms.TARGETS, self.atoms.PROBE);
    }

    fn convert(&self, target: Atom, property: Atom) {
        let _ = self.conn.convert_selection(
            self.window,
            self.atoms.CLIPBOARD,
            target,
            property,
            CURRENT_TIME,
        );
        let _ = self.conn.flush();
    }

    /// Boucle des événements de notre fenêtre. À lancer dans un fil.
    pub fn serve(&self, wake: &dyn Fn()) {
        while let Ok(event) = self.conn.wait_for_event() {
            match event {
                Event::SelectionRequest(request) => self.answer(&request),
                Event::SelectionClear(clear) if clear.selection == self.atoms.CLIPBOARD => {
                    // Une ancienne perte peut arriver après une nouvelle prise.
                    if !self.owns() {
                        let mut state = self.state();
                        state.offered = None;
                        state.lost = true;
                        drop(state);
                        wake();
                    }
                }
                Event::XfixesSelectionNotify(notify)
                    if notify.selection == self.atoms.CLIPBOARD =>
                {
                    if notify.owner == NONE || notify.owner == self.window {
                        self.state().files_elsewhere = false;
                        wake();
                    } else {
                        self.probe();
                    }
                }
                Event::SelectionNotify(notify) if notify.requestor == self.window => {
                    // Un refus (`NONE`) se reconnaît à la cible attendue.
                    let fetching = notify.property == self.atoms.FETCH
                        || (notify.property == NONE && self.awaits(notify.target));
                    if fetching {
                        self.fetch_step(&notify);
                    } else if notify.property == self.atoms.PROBE
                        || notify.target == self.atoms.TARGETS
                    {
                        self.probed(&notify);
                    }
                    wake();
                }
                Event::PropertyNotify(change)
                    if change.window == self.window
                        && change.atom == self.atoms.FETCH
                        && change.state == Property::NEW_VALUE
                        && self.incr_chunk() =>
                {
                    wake();
                }
                _ => {}
            }
        }
    }

    fn owns(&self) -> bool {
        self.conn
            .get_selection_owner(self.atoms.CLIPBOARD)
            .ok()
            .and_then(|c| c.reply().ok())
            .is_some_and(|r| r.owner == self.window)
    }

    /// La lecture en cours attend-elle ce format ?
    fn awaits(&self, target: Atom) -> bool {
        let state = self.state();
        let expected = match state.fetch.as_ref().map(|f| &f.step) {
            Some(Step::Targets) => self.atoms.TARGETS,
            Some(Step::Data { target, .. }) => *target,
            Some(Step::KdeCut { .. }) => self.atoms.KDE_CUT,
            None => return false,
        };
        expected == target
    }

    /// Réponse à la question « des fichiers ? » posée à chaque changement.
    fn probed(&self, notify: &SelectionNotifyEvent) {
        let targets = if notify.property == NONE {
            Vec::new()
        } else {
            self.read_atoms(self.atoms.PROBE)
        };
        let files = targets.contains(&self.atoms.GNOME) || targets.contains(&self.atoms.URI_LIST);
        let mut state = self.state();
        state.files_elsewhere = files && state.offered.is_none();
    }

    fn read_atoms(&self, property: Atom) -> Vec<Atom> {
        self.conn
            .get_property(true, self.window, property, AtomEnum::ANY, 0, 4096)
            .ok()
            .and_then(|c| c.reply().ok())
            .and_then(|r| r.value32().map(Iterator::collect))
            .unwrap_or_default()
    }

    /// Une étape de la lecture est arrivée : la suivante, ou la fin.
    fn fetch_step(&self, notify: &SelectionNotifyEvent) {
        let mut state = self.state();
        let Some(fetch) = state.fetch.as_mut() else {
            return;
        };
        if notify.property == NONE {
            // Format refusé : pour la coupe de KDE, c'est une copie.
            let outcome = match std::mem::replace(&mut fetch.step, Step::Targets) {
                Step::KdeCut { uris } => FileClip::from_uri_list(&uris, false),
                _ => None,
            };
            finish(&mut state, outcome);
            return;
        }
        match &fetch.step {
            Step::Targets => {
                drop(state);
                let targets = self.read_atoms(self.atoms.FETCH);
                let atoms = &self.atoms;
                // Le format de GNOME dit aussi s'il faut déplacer.
                let wanted = if targets.contains(&atoms.GNOME) {
                    Some((atoms.GNOME, false))
                } else if targets.contains(&atoms.URI_LIST) {
                    Some((atoms.URI_LIST, targets.contains(&atoms.KDE_CUT)))
                } else {
                    None
                };
                let mut state = self.state();
                match (wanted, state.fetch.as_mut()) {
                    (Some((target, kde)), Some(fetch)) => {
                        fetch.step = Step::Data { target, kde };
                        drop(state);
                        self.convert(target, self.atoms.FETCH);
                    }
                    _ => finish(&mut state, None),
                }
            }
            Step::Data { .. } | Step::KdeCut { .. } => {
                drop(state);
                // Supprimer la propriété lance aussi un transfert `INCR`.
                let reply = self
                    .conn
                    .get_property(
                        true,
                        self.window,
                        self.atoms.FETCH,
                        AtomEnum::ANY,
                        0,
                        u32::MAX / 4,
                    )
                    .ok()
                    .and_then(|c| c.reply().ok());
                let mut state = self.state();
                match reply {
                    Some(reply) if reply.type_ == self.atoms.INCR => {
                        if let Some(fetch) = state.fetch.as_mut() {
                            fetch.incr = Some(Vec::new());
                        }
                    }
                    Some(reply) => {
                        drop(state);
                        self.received(reply.value);
                    }
                    None => finish(&mut state, None),
                }
            }
        }
    }

    /// Morceau d'un transfert `INCR`. Vrai à la fin du transfert.
    fn incr_chunk(&self) -> bool {
        if !self
            .state()
            .fetch
            .as_ref()
            .is_some_and(|f| f.incr.is_some())
        {
            return false;
        }
        let reply = self
            .conn
            .get_property(
                true,
                self.window,
                self.atoms.FETCH,
                AtomEnum::ANY,
                0,
                u32::MAX / 4,
            )
            .ok()
            .and_then(|c| c.reply().ok());
        let mut state = self.state();
        let Some(reply) = reply else {
            finish(&mut state, None);
            return true;
        };
        let Some(buffer) = state.fetch.as_mut().and_then(|f| f.incr.as_mut()) else {
            return false;
        };
        if !reply.value.is_empty() {
            buffer.extend_from_slice(&reply.value);
            return false;
        }
        let data = std::mem::take(buffer);
        if let Some(fetch) = state.fetch.as_mut() {
            fetch.incr = None;
        }
        drop(state);
        self.received(data);
        true
    }

    /// Données complètes d'une étape.
    fn received(&self, data: Vec<u8>) {
        let mut state = self.state();
        let Some(fetch) = state.fetch.as_mut() else {
            return;
        };
        match std::mem::replace(&mut fetch.step, Step::Targets) {
            Step::Data { target, kde: true } if target == self.atoms.URI_LIST => {
                fetch.step = Step::KdeCut { uris: data };
                drop(state);
                self.convert(self.atoms.KDE_CUT, self.atoms.FETCH);
            }
            Step::Data { target, .. } if target == self.atoms.GNOME => {
                finish(&mut state, FileClip::from_gnome(&data));
            }
            Step::Data { .. } => finish(&mut state, FileClip::from_uri_list(&data, false)),
            Step::KdeCut { uris } => {
                finish(
                    &mut state,
                    FileClip::from_uri_list(&uris, kde_cut_flag(&data)),
                );
            }
            Step::Targets => finish(&mut state, None),
        }
    }

    /// Une autre application demande ce que Wasabi a copié.
    fn answer(&self, request: &SelectionRequestEvent) {
        let atoms = &self.atoms;
        // Anciens clients : pas de propriété, on utilise la cible.
        let property = if request.property == NONE {
            request.target
        } else {
            request.property
        };
        let offered = self.state().offered.clone();
        let written = match offered {
            Some(clip) if request.selection == atoms.CLIPBOARD => {
                if request.target == atoms.TARGETS {
                    let targets = [
                        atoms.TARGETS,
                        atoms.GNOME,
                        atoms.URI_LIST,
                        atoms.KDE_CUT,
                        atoms.UTF8_STRING,
                        atoms.TEXT_UTF8,
                    ];
                    self.conn
                        .change_property32(
                            PropMode::REPLACE,
                            request.requestor,
                            property,
                            AtomEnum::ATOM,
                            &targets,
                        )
                        .is_ok()
                } else {
                    let data = if request.target == atoms.GNOME {
                        Some(clip.gnome())
                    } else if request.target == atoms.URI_LIST {
                        Some(clip.uri_list())
                    } else if request.target == atoms.KDE_CUT {
                        Some(clip.kde_cut().to_owned())
                    } else if request.target == atoms.UTF8_STRING
                        || request.target == atoms.TEXT_UTF8
                    {
                        Some(clip.text())
                    } else {
                        // `MULTIPLE` compris : rarement demandé, jamais seul.
                        None
                    };
                    data.is_some_and(|data| self.write(request, property, data.as_bytes()))
                }
            }
            _ => false,
        };
        let notify = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: request.time,
            requestor: request.requestor,
            selection: request.selection,
            target: request.target,
            property: if written { property } else { NONE },
        };
        let _ = self
            .conn
            .send_event(false, request.requestor, EventMask::NO_EVENT, notify);
        let _ = self.conn.flush();
    }

    /// Écrit la réponse d'un coup. Au-delà de la taille d'une requête, le
    /// transfert en morceaux (`INCR`) serait nécessaire : refusé (des
    /// dizaines de milliers de fichiers).
    fn write(&self, request: &SelectionRequestEvent, property: Atom, data: &[u8]) -> bool {
        if data.len() + 64 > self.conn.maximum_request_bytes() {
            return false;
        }
        self.conn
            .change_property8(
                PropMode::REPLACE,
                request.requestor,
                property,
                request.target,
                data,
            )
            .is_ok()
    }
}

fn finish(state: &mut State, outcome: Option<FileClip>) {
    state.fetch = None;
    state.fetched = Some(outcome);
}
