//! Protocole XDND (glisser-déposer entre applications X11) : connexion,
//! côté source ici, côté cible dans [`super::incoming`].
//!
//! Spécification : <https://www.freedesktop.org/wiki/Specifications/XDND/>.
//! Source : Wasabi propose `text/uri-list` et les actions copier et déplacer. Quand la
//! cible déplace, c'est elle qui agit sur les fichiers ; si elle demande
//! ensuite à la source de supprimer l'original (cible `DELETE`), on refuse :
//! le fichier reste, l'opération devient une copie, rien n'est perdu.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::incoming::Incoming;

use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt as _, CreateWindowAux, EventMask, GrabMode,
    KeyButMask, Keycode, PropMode, SELECTION_NOTIFY_EVENT, SelectionNotifyEvent,
    SelectionRequestEvent, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{COPY_DEPTH_FROM_PARENT, COPY_FROM_PARENT, CURRENT_TIME, NONE};

/// Version du protocole parlée par Wasabi.
const VERSION: u32 = 5;

x11rb::atom_manager! {
    pub Atoms: AtomsCookie {
        XdndAware,
        XdndSelection,
        XdndEnter,
        XdndPosition,
        XdndStatus,
        XdndLeave,
        XdndDrop,
        XdndFinished,
        XdndActionCopy,
        XdndActionMove,
        XdndActionPrivate,
        XdndProxy,
        XdndDirectSave0,
        XdndActionList,
        XdndTypeList,
        TARGETS,
        DELETE,
        TEXT_URI_LIST: b"text/uri-list",
        TEXT_PLAIN: b"text/plain",
        // Propriété de notre proxy où arrivent les fichiers déposés.
        WASABI_XDND: b"_WASABI_XDND",
    }
}

/// Position et état des boutons, lus sur le serveur X.
#[derive(Debug, Clone, Copy)]
pub struct Pointer {
    /// Coordonnées dans notre fenêtre, en pixels physiques.
    pub x: i32,
    pub y: i32,
    /// Coordonnées sur l'écran.
    pub root_x: i16,
    pub root_y: i16,
    pub inside: bool,
    pub button1: bool,
    pub shift: bool,
}

/// Fenêtre sous le pointeur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Under {
    /// Notre propre fenêtre : le glisser redevient interne.
    Ours,
    /// Une fenêtre qui accepte XDND, et sa version du protocole.
    Target(Window, u32),
    /// Rien qui accepte un dépôt.
    Nothing,
}

/// Ce que la cible a répondu.
#[derive(Debug, Default)]
pub struct Replies {
    /// Fichiers proposés, au format `text/uri-list`.
    pub payload: Vec<u8>,
    /// Dernier `XdndStatus` : cible, accepté, déplacement.
    pub status: Option<(Window, bool, bool)>,
    /// `XdndFinished` reçu : la cible a-t-elle déplacé ?
    pub finished: Option<bool>,
    /// Échap pressé pendant le glisser.
    pub escape: bool,
}

pub struct X11 {
    pub conn: RustConnection,
    pub atoms: Atoms,
    root: Window,
    /// Notre fenêtre (celle de winit).
    window: Window,
    /// Fenêtre invisible qui porte la sélection et reçoit les réponses.
    source: Window,
    /// Fenêtre invisible qui reçoit les dépôts à la place de winit
    /// (`XdndProxy`).
    pub(super) proxy: Window,
    /// Touches qui produisent Échap.
    escape: Vec<Keycode>,
    replies: Mutex<Replies>,
    incoming: Mutex<Incoming>,
}

impl X11 {
    /// `None` sans serveur X joignable.
    pub fn connect(window: Window) -> Option<Arc<Self>> {
        let (conn, screen) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots[screen].root;
        let atoms = Atoms::new(&conn).ok()?.reply().ok()?;
        let source = invisible_window(&conn, root)?;
        let proxy = invisible_window(&conn, root)?;
        // La norme demande que le proxy se désigne lui-même, et porte
        // `XdndAware` (GTK le lit sur lui).
        conn.change_property32(
            PropMode::REPLACE,
            proxy,
            atoms.XdndAware,
            AtomEnum::ATOM,
            &[VERSION],
        )
        .ok()?;
        for window in [proxy, window] {
            conn.change_property32(
                PropMode::REPLACE,
                window,
                atoms.XdndProxy,
                AtomEnum::WINDOW,
                &[proxy],
            )
            .ok()?;
        }
        conn.change_property32(
            PropMode::REPLACE,
            source,
            atoms.XdndActionList,
            AtomEnum::ATOM,
            &[atoms.XdndActionCopy, atoms.XdndActionMove],
        )
        .ok()?;
        conn.change_property32(
            PropMode::REPLACE,
            source,
            atoms.XdndTypeList,
            AtomEnum::ATOM,
            &[atoms.TEXT_URI_LIST],
        )
        .ok()?;
        conn.flush().ok()?;
        let escape = escape_keycodes(&conn).unwrap_or_default();
        Some(Arc::new(Self {
            conn,
            atoms,
            root,
            window,
            source,
            proxy,
            escape,
            replies: Mutex::default(),
            incoming: Mutex::default(),
        }))
    }

    pub fn replies(&self) -> MutexGuard<'_, Replies> {
        self.replies.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn incoming(&self) -> MutexGuard<'_, Incoming> {
        self.incoming.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn pointer(&self) -> Option<Pointer> {
        let reply = self.conn.query_pointer(self.window).ok()?.reply().ok()?;
        let geometry = self.conn.get_geometry(self.window).ok()?.reply().ok()?;
        let (x, y) = (i32::from(reply.win_x), i32::from(reply.win_y));
        Some(Pointer {
            x,
            y,
            root_x: reply.root_x,
            root_y: reply.root_y,
            inside: reply.same_screen
                && (0..i32::from(geometry.width)).contains(&x)
                && (0..i32::from(geometry.height)).contains(&y),
            button1: reply.mask.contains(KeyButMask::BUTTON1),
            shift: reply.mask.contains(KeyButMask::SHIFT),
        })
    }

    /// Descend de la racine jusqu'à la première fenêtre qui annonce XDND.
    pub fn under(&self, root_x: i16, root_y: i16) -> Under {
        let mut current = self.root;
        loop {
            let Some(reply) = self
                .conn
                .translate_coordinates(self.root, current, root_x, root_y)
                .ok()
                .and_then(|c| c.reply().ok())
            else {
                return Under::Nothing;
            };
            let child = reply.child;
            if child == NONE {
                return Under::Nothing;
            }
            if child == self.window {
                return Under::Ours;
            }
            if let Some(version) = self.xdnd_version(child) {
                return if self.contains(child, self.window) {
                    Under::Ours
                } else {
                    Under::Target(child, version.min(VERSION))
                };
            }
            current = child;
        }
    }

    fn xdnd_version(&self, window: Window) -> Option<u32> {
        let reply = self
            .conn
            .get_property(false, window, self.atoms.XdndAware, AtomEnum::ATOM, 0, 1)
            .ok()?
            .reply()
            .ok()?;
        reply.value32()?.next()
    }

    /// `window` est-elle `ancestor` ou l'une de ses descendantes ?
    fn contains(&self, ancestor: Window, window: Window) -> bool {
        let mut current = window;
        for _ in 0..32 {
            if current == ancestor {
                return true;
            }
            match self
                .conn
                .query_tree(current)
                .ok()
                .and_then(|c| c.reply().ok())
            {
                Some(tree) if tree.parent != NONE => current = tree.parent,
                _ => return false,
            }
        }
        false
    }

    /// Devient propriétaire de la sélection XDND, avec ces fichiers.
    pub fn offer(&self, payload: Vec<u8>) {
        *self.replies() = Replies {
            payload,
            ..Replies::default()
        };
        let _ = self
            .conn
            .set_selection_owner(self.source, self.atoms.XdndSelection, CURRENT_TIME);
        let _ = self.conn.flush();
    }

    /// Pendant un glisser, Échap doit l'annuler, quelle que soit la fenêtre qui
    /// a le clavier : comme GTK, on le saisit le temps du geste.
    pub fn grab_keyboard(&self, grab: bool) {
        self.replies().escape = false;
        if grab {
            let _ = self.conn.grab_keyboard(
                false,
                self.root,
                CURRENT_TIME,
                GrabMode::ASYNC,
                GrabMode::ASYNC,
            );
        } else {
            let _ = self.conn.ungrab_keyboard(CURRENT_TIME);
        }
        let _ = self.conn.flush();
    }

    /// Message à une cible : à son proxy s'il en a un (une autre instance de
    /// Wasabi, par exemple), le message nommant toujours la cible.
    fn send(&self, target: Window, kind: u32, data: [u32; 5]) {
        let destination = self.proxy_of(target).unwrap_or(target);
        let event = ClientMessageEvent::new(32, target, kind, data);
        let _ = self
            .conn
            .send_event(false, destination, EventMask::NO_EVENT, event);
        let _ = self.conn.flush();
    }

    /// Message à une source, qui n'a pas de proxy.
    pub(super) fn send_to(&self, source: Window, kind: u32, data: [u32; 5]) {
        let event = ClientMessageEvent::new(32, source, kind, data);
        let _ = self
            .conn
            .send_event(false, source, EventMask::NO_EVENT, event);
        let _ = self.conn.flush();
    }

    /// Proxy XDND valide de `window` : il doit se désigner lui-même.
    fn proxy_of(&self, window: Window) -> Option<Window> {
        let read = |window: Window| {
            self.conn
                .get_property(false, window, self.atoms.XdndProxy, AtomEnum::WINDOW, 0, 1)
                .ok()?
                .reply()
                .ok()?
                .value32()?
                .next()
        };
        let proxy = read(window)?;
        (read(proxy) == Some(proxy)).then_some(proxy)
    }

    pub fn enter(&self, target: Window, version: u32) {
        self.replies().status = None;
        let data = [
            self.source,
            version << 24,
            self.atoms.TEXT_URI_LIST,
            NONE,
            NONE,
        ];
        self.send(target, self.atoms.XdndEnter, data);
    }

    pub fn position(&self, target: Window, root_x: i16, root_y: i16, wants_move: bool) {
        let action = if wants_move {
            self.atoms.XdndActionMove
        } else {
            self.atoms.XdndActionCopy
        };
        // Coordonnées positives sur un écran X : le transtypage est sans perte.
        let packed = (u32::from(root_x as u16) << 16) | u32::from(root_y as u16);
        let data = [self.source, 0, packed, CURRENT_TIME, action];
        self.send(target, self.atoms.XdndPosition, data);
    }

    pub fn leave(&self, target: Window) {
        self.send(target, self.atoms.XdndLeave, [self.source, 0, 0, 0, 0]);
    }

    pub fn drop_on(&self, target: Window) {
        let data = [self.source, 0, CURRENT_TIME, 0, 0];
        self.send(target, self.atoms.XdndDrop, data);
    }

    /// Boucle des événements reçus par la source (réponses de la cible,
    /// demandes de données) et par le proxy (dépôts). À lancer dans un fil.
    pub fn serve(&self, wake: &dyn Fn()) {
        let atoms = &self.atoms;
        let to_target = [
            atoms.XdndEnter,
            atoms.XdndPosition,
            atoms.XdndLeave,
            atoms.XdndDrop,
        ];
        while let Ok(event) = self.conn.wait_for_event() {
            match event {
                Event::SelectionRequest(request) => self.answer(&request),
                Event::SelectionNotify(notify) if notify.requestor == self.proxy => {
                    if self.selection_arrived(&notify) {
                        wake();
                    }
                }
                // Le message nomme la cible (notre fenêtre), pas le proxy.
                Event::ClientMessage(message) if to_target.contains(&message.type_) => {
                    if self.receive(&message) {
                        wake();
                    }
                }
                Event::KeyPress(key) if self.escape.contains(&key.detail) => {
                    self.replies().escape = true;
                    wake();
                }
                Event::ClientMessage(message) if message.window == self.source => {
                    let data = message.data.as_data32();
                    let mut replies = self.replies();
                    if message.type_ == self.atoms.XdndStatus {
                        let moving = data[4] == self.atoms.XdndActionMove;
                        replies.status = Some((data[0], data[1] & 1 == 1, moving));
                    } else if message.type_ == self.atoms.XdndFinished {
                        replies.finished = Some(data[2] == self.atoms.XdndActionMove);
                    }
                    drop(replies);
                    wake();
                }
                _ => {}
            }
        }
    }

    fn answer(&self, request: &SelectionRequestEvent) {
        let atoms = &self.atoms;
        // Anciens clients : pas de propriété, on utilise la cible.
        let property = if request.property == NONE {
            request.target
        } else {
            request.property
        };
        let written = if request.selection != atoms.XdndSelection {
            false
        } else if request.target == atoms.TEXT_URI_LIST {
            let payload = self.replies().payload.clone();
            self.conn
                .change_property8(
                    PropMode::REPLACE,
                    request.requestor,
                    property,
                    atoms.TEXT_URI_LIST,
                    &payload,
                )
                .is_ok()
        } else if request.target == atoms.TARGETS {
            self.conn
                .change_property32(
                    PropMode::REPLACE,
                    request.requestor,
                    property,
                    AtomEnum::ATOM,
                    &[atoms.TARGETS, atoms.TEXT_URI_LIST],
                )
                .is_ok()
        } else {
            // `DELETE` compris : Wasabi ne supprime jamais à la demande d'une
            // autre application.
            false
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
}

/// Fenêtre invisible de 1 × 1, hors de l'écran.
fn invisible_window(conn: &RustConnection, root: Window) -> Option<Window> {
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
        &CreateWindowAux::new(),
    )
    .ok()?;
    Some(window)
}

/// Codes des touches associées au symbole Échap (`XK_Escape`).
fn escape_keycodes(conn: &RustConnection) -> Option<Vec<Keycode>> {
    const XK_ESCAPE: u32 = 0xff1b;
    let setup = conn.setup();
    let (first, last) = (setup.min_keycode, setup.max_keycode);
    let mapping = conn
        .get_keyboard_mapping(first, last - first + 1)
        .ok()?
        .reply()
        .ok()?;
    let per = usize::from(mapping.keysyms_per_keycode.max(1));
    Some(
        mapping
            .keysyms
            .chunks(per)
            .zip(first..=last)
            .filter(|(syms, _)| syms.contains(&XK_ESCAPE))
            .map(|(_, code)| code)
            .collect(),
    )
}
