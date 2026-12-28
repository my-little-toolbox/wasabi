//! Panneau des terminaux, sous la liste des fichiers ou, en plein écran, sur
//! toute la zone de droite : barre de titre avec un onglet par terminal et
//! « + » pour en ouvrir un autre (à tirer pour changer la hauteur,
//! double-clic pour le plein écran), grille de caractères du terminal
//! actif, souris et clavier. Un programme qui demande la souris (htop, mc, tmux) la reçoit
//! (`mouse.rs`) ; Maj maintenue garde alors la sélection du terminal.
//!
//! Comme le reste de l'interface, le panneau ne fait que lire la grille ;
//! saisie, défilement et sélection passent par des `Action::Terminal`.

mod grid;
pub mod keys;
pub mod mouse;

use eframe::egui::{
    self, Align2, CursorIcon, Event, EventFilter, FontId, Id, Key, Modifiers, Rect, Sense, Stroke,
    StrokeKind, Ui, pos2, vec2,
};

use super::{UiState, drag_drop};
use crate::model::action::Action;
use crate::model::terminal::{CellPoint, GridSize, TerminalCommand, TerminalId};
use crate::terminal::Session;
use crate::theme::{Skin, chrome};
use crate::ui::shortcut::Shortcut;
use crate::ui::widgets::Hint;

const DEFAULT_HEIGHT: f32 = 220.0;
const MIN_HEIGHT: f32 = 80.0;
const HEADER: f32 = 20.0;
const FONT_SIZE: f32 = 13.0;
const PADDING: f32 = 4.0;
/// Largeur d'un onglet au plus ; ils rétrécissent s'ils sont nombreux.
const TAB_MAX_WIDTH: f32 = 180.0;
const TAB_MIN_WIDTH: f32 = 48.0;

/// Les terminaux lancés, tels que l'interface les lit.
pub struct Terminals<'a> {
    pub tabs: Vec<TerminalTab<'a>>,
    /// Place du terminal actif (le seul affiché) dans `tabs`.
    pub active: usize,
}

pub struct TerminalTab<'a> {
    pub id: TerminalId,
    pub session: &'a Session,
}

impl<'a> Terminals<'a> {
    pub fn session(&self) -> &'a Session {
        self.tabs[self.active].session
    }
}

/// Hauteur du panneau, bornée par la place disponible.
pub fn height(state: &UiState, available: f32) -> f32 {
    let wanted = if state.terminal_height > 0.0 {
        state.terminal_height
    } else {
        DEFAULT_HEIGHT
    };
    let max = (available - MIN_HEIGHT).max(MIN_HEIGHT);
    wanted.clamp(MIN_HEIGHT, max)
}

pub fn show(
    ui: &mut Ui,
    rect: Rect,
    terminals: &Terminals<'_>,
    maximized: bool,
    state: &mut UiState,
    actions: &mut Vec<Action>,
) {
    let header = Rect::from_min_size(rect.min, vec2(rect.width(), HEADER));
    let body = Rect::from_min_max(pos2(rect.left(), header.bottom()), rect.max);
    header_bar(ui, header, rect, terminals, maximized, state, actions);
    let session = terminals.session();

    let font = FontId::monospace(FONT_SIZE);
    let (cell_width, cell_height) =
        ui.fonts_mut(|f| (f.glyph_width(&font, 'M'), f.row_height(&font)));
    let area = body.shrink(PADDING);
    let size = GridSize {
        columns: (area.width() / cell_width).floor().max(1.0) as u16,
        lines: (area.height() / cell_height).floor().max(1.0) as u16,
        cell_width: cell_width.round() as u16,
        cell_height: cell_height.round() as u16,
    };
    let current = session.size();
    if (size.columns, size.lines) != (current.columns, current.lines) {
        actions.push(Action::Terminal(TerminalCommand::Resize(size)));
    }

    // Un glisser au-dessus du terminal y écrira les chemins.
    let targeted = drag_drop::offer_terminal(ui, state, body);

    let id = Id::unique("terminal-grid");
    let response = ui.interact(body, id, Sense::click_and_drag());
    let response = response.on_hover_cursor(CursorIcon::Text);
    if response.clicked() || response.drag_started() || state.focus_terminal {
        response.request_focus();
        state.focus_terminal = false;
    }
    if response.clicked_elsewhere() && response.has_focus() {
        ui.memory_mut(|m| m.surrender_focus(id));
    }
    let focused = response.has_focus();

    let layout = grid::Layout {
        origin: area.min,
        cell: vec2(cell_width, cell_height),
        font,
    };
    let term = session.lock();
    grid::paint(ui, body, &layout, &term, focused);
    if targeted {
        let skin = Skin::of(ui.ctx());
        let stroke = Stroke::new(2.0, skin.selection);
        let painter = ui.painter();
        painter.rect_stroke(body.shrink(1.0), 0.0, stroke, StrokeKind::Inside);
    }

    let display_offset = term.grid().display_offset() as i32;
    let cell_at = |pos: egui::Pos2| layout.cell_at(pos, size, display_offset);
    let mode = *term.mode();
    let selection_text = || term.selection_to_string();

    // Souris : transmise au programme qui la demande, sinon sélection et
    // défilement. Un bouton enfoncé reste transmis jusqu'à son relâchement,
    // même si Maj est enfoncée entre-temps.
    use alacritty_terminal::term::TermMode;
    let shift = ui.input(|i| i.modifiers.shift);
    let reporting =
        mode.intersects(TermMode::MOUSE_MODE) && (state.terminal_mouse.held.is_some() || !shift);
    if reporting {
        if response.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Default);
        }
        let cell_of = |pos| layout.viewport_cell(pos, size);
        report_mouse(ui, &response, mode, &cell_of, state, actions);
    } else {
        state.terminal_mouse = mouse::Tracking::default();
    }
    if let Some(pos) = response.interact_pointer_pos()
        && !reporting
    {
        if response.double_clicked() {
            let point = cell_at(pos);
            command(actions, TerminalCommand::SelectFrom { point, words: true });
            command(actions, TerminalCommand::SelectTo(point));
        } else if response.drag_started() {
            command(
                actions,
                TerminalCommand::SelectFrom {
                    point: cell_at(pos),
                    words: false,
                },
            );
        } else if response.dragged() {
            command(actions, TerminalCommand::SelectTo(cell_at(pos)));
        } else if response.clicked() {
            command(actions, TerminalCommand::ClearSelection);
        }
    }
    if response.hovered() {
        let pointer = ui.input(|i| i.pointer.hover_pos());
        let wheel_cell = pointer
            .filter(|_| reporting)
            .map(|p| layout.viewport_cell(p, size));
        wheel(ui, cell_height, mode, wheel_cell, state, actions);
    }

    if !focused {
        return;
    }
    // Tab, flèches et Échap vont au terminal, pas à la navigation d'egui.
    ui.memory_mut(|m| {
        m.set_focus_lock_filter(
            id,
            EventFilter {
                tab: true,
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: true,
            },
        );
    });
    keyboard(ui, mode, session.size().lines, &selection_text, actions);
}

fn command(actions: &mut Vec<Action>, command: TerminalCommand) {
    actions.push(Action::Terminal(command));
}

fn header_bar(
    ui: &mut Ui,
    header: Rect,
    panel: Rect,
    terminals: &Terminals<'_>,
    maximized: bool,
    state: &mut UiState,
    actions: &mut Vec<Action>,
) {
    let skin = Skin::of(ui.ctx());
    chrome::header_row(ui, header);

    // Tirer la barre change la hauteur du panneau (sauf en plein écran) ;
    // un double-clic passe en plein écran ou en sort, comme une fenêtre.
    let handle = ui.interact(
        header,
        Id::unique("terminal-resize"),
        Sense::click_and_drag(),
    );
    let handle = if maximized {
        handle
    } else {
        handle.on_hover_cursor(CursorIcon::ResizeVertical)
    };
    if handle.dragged() && !maximized {
        state.terminal_height = panel.height() - handle.drag_delta().y;
    }
    if handle.double_clicked() {
        actions.push(Action::ToggleTerminalMaximized);
    }

    let button = vec2(HEADER, HEADER);
    let close = Rect::from_min_size(header.right_top() - vec2(HEADER, 0.0), button);
    let maximize = close.translate(vec2(-HEADER, 0.0));
    let strip = Rect::from_min_max(header.min + vec2(2.0, 0.0), maximize.left_bottom());
    tabs(ui, strip, terminals, actions);

    let hint = if maximized {
        "Remettre le terminal sous les fichiers"
    } else {
        "Terminal en plein écran sur la zone de droite"
    };
    let hint = format!("{hint} ({})", Shortcut::ToggleTerminalMaximized.label());
    if header_button(ui, maximize, "terminal-maximize", &hint) {
        actions.push(Action::ToggleTerminalMaximized);
    }
    maximize_glyph(ui, maximize.center(), maximized, skin.text);

    let hint = format!(
        "Masquer le terminal ({}) ; il continue en arrière-plan",
        Shortcut::ToggleTerminal.label()
    );
    if header_button(ui, close, "terminal-close", &hint) {
        actions.push(Action::ToggleTerminal);
    }
    ui.painter().text(
        close.center(),
        Align2::CENTER_CENTER,
        "✕",
        skin.font.clone(),
        skin.text,
    );
}

/// Un onglet par terminal (titre donné par le shell, ou « Terminal n »),
/// l'actif enfoncé, puis « + ». Clic : terminal actif ; clic du milieu ou
/// ✕ de l'onglet : le fermer. Les onglets rétrécissent jusqu'à
/// `TAB_MIN_WIDTH` ; au-delà, les derniers ne se voient plus (Ctrl+Pg.
/// suiv. y mène toujours).
fn tabs(ui: &mut Ui, strip: Rect, terminals: &Terminals<'_>, actions: &mut Vec<Action>) {
    let skin = Skin::of(ui.ctx());
    let room = (strip.width() - HEADER).max(0.0);
    let count = terminals.tabs.len() as f32;
    let width = (room / count).clamp(TAB_MIN_WIDTH, TAB_MAX_WIDTH).floor();
    let mut left = strip.left();
    for (index, tab) in terminals.tabs.iter().enumerate() {
        let rect = Rect::from_min_size(pos2(left, strip.top()), vec2(width, HEADER));
        if rect.right() > strip.left() + room {
            break;
        }
        left = rect.right();
        let title = match tab.session.title() {
            Some(title) if !title.trim().is_empty() => title.to_owned(),
            _ => format!("Terminal {}", index + 1),
        };
        let active = index == terminals.active;
        let response = ui
            .interact(rect, Id::unique(("terminal-tab", tab.id.0)), Sense::click())
            .hint(&title);
        let pressed = active || response.is_pointer_button_down_on();
        let offset = chrome::flat_button(
            ui,
            rect.shrink2(vec2(0.0, 1.0)),
            response.hovered(),
            pressed,
        );

        let close = Rect::from_min_size(rect.right_top() - vec2(HEADER, 0.0), vec2(HEADER, HEADER));
        let text = Rect::from_min_max(rect.min + vec2(6.0, 0.0), close.left_bottom());
        let color = if active { skin.text } else { skin.weak_text };
        ui.painter().with_clip_rect(text).text(
            text.left_center() + offset,
            Align2::LEFT_CENTER,
            title,
            skin.font.clone(),
            color,
        );
        let salt = format!("terminal-tab-close-{}", tab.id.0);
        let closed = header_button(ui, close, &salt, "Fermer ce terminal (Ctrl+Maj+W)");
        ui.painter().text(
            close.center() + offset,
            Align2::CENTER_CENTER,
            "✕",
            skin.font.clone(),
            color,
        );
        if closed || response.middle_clicked() {
            actions.push(Action::AskCloseTerminal(Some(tab.id)));
        } else if response.clicked() && !active {
            actions.push(Action::SelectTerminal(tab.id));
        }
    }

    let new = Rect::from_min_size(pos2(left, strip.top()), vec2(HEADER, HEADER));
    let hint = format!("Nouveau terminal ({})", Shortcut::NewTerminal.label());
    if header_button(ui, new, "terminal-new", &hint) {
        actions.push(Action::NewTerminal);
    }
    ui.painter().text(
        new.center(),
        Align2::CENTER_CENTER,
        "+",
        skin.font.clone(),
        skin.text,
    );
}

/// Bouton plat de la barre de titre ; le symbole est dessiné par-dessus.
fn header_button(ui: &mut Ui, rect: Rect, salt: &str, hint: &str) -> bool {
    let response = ui
        .interact(rect, Id::unique(salt), Sense::click())
        .hint(hint);
    chrome::flat_button(
        ui,
        rect.shrink(2.0),
        response.hovered(),
        response.is_pointer_button_down_on(),
    );
    response.clicked()
}

/// Symbole du bouton « plein écran » : une fenêtre (agrandir) ou deux
/// fenêtres décalées (restaurer), bord du haut épaissi. Tracé en rectangles
/// pleins d'un point, nets à toutes les tailles entières.
fn maximize_glyph(ui: &Ui, center: egui::Pos2, maximized: bool, color: egui::Color32) {
    let painter = ui.painter();
    let origin = center.round();
    let bar = |x: f32, y: f32, w: f32, h: f32| {
        let rect = Rect::from_min_size(origin + vec2(x, y), vec2(w, h));
        painter.rect_filled(rect, 0.0, color);
    };
    // Fenêtre de `w` × `h` dont le coin haut gauche est en (x, y).
    let window = |x: f32, y: f32, w: f32, h: f32| {
        bar(x, y, w, 2.0);
        bar(x, y, 1.0, h);
        bar(x + w - 1.0, y, 1.0, h);
        bar(x, y + h - 1.0, w, 1.0);
    };
    if maximized {
        // Derrière : seulement ce que la fenêtre de devant ne cache pas.
        bar(-2.0, -5.0, 8.0, 2.0);
        bar(5.0, -5.0, 1.0, 7.0);
        bar(3.0, 1.0, 3.0, 1.0);
        window(-5.0, -2.0, 8.0, 7.0);
    } else {
        window(-5.0, -5.0, 10.0, 9.0);
    }
}

/// Molette : boutons 64 et 65 pour un programme qui demande la souris
/// (`reporting`, case sous le pointeur), historique du terminal, ou flèches
/// pour un programme plein écran (less, vim) qui le demande.
fn wheel(
    ui: &Ui,
    cell_height: f32,
    mode: alacritty_terminal::term::TermMode,
    reporting: Option<(usize, usize)>,
    state: &mut UiState,
    actions: &mut Vec<Action>,
) {
    use alacritty_terminal::term::TermMode;
    state.terminal_wheel += ui.input(|i| i.smooth_scroll_delta.y) / cell_height;
    let lines = state.terminal_wheel.trunc() as i32;
    if lines == 0 {
        return;
    }
    state.terminal_wheel -= lines as f32;
    if let Some((column, line)) = reporting {
        let button = if lines > 0 {
            mouse::Button::WheelUp
        } else {
            mouse::Button::WheelDown
        };
        let report = mouse::Report {
            button,
            kind: mouse::Kind::Press,
            column,
            line,
            mods: mods_of(ui.input(|i| i.modifiers)),
        };
        if let Some(bytes) = mouse::encode(report, encoding(mode)) {
            let bytes = bytes.repeat(lines.unsigned_abs() as usize);
            command(actions, TerminalCommand::Input(bytes));
        }
    } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
        let arrow: &[u8] = match (lines > 0, mode.contains(TermMode::APP_CURSOR)) {
            (true, true) => b"\x1bOA",
            (true, false) => b"\x1b[A",
            (false, true) => b"\x1bOB",
            (false, false) => b"\x1b[B",
        };
        let bytes = arrow.repeat(lines.unsigned_abs() as usize);
        command(actions, TerminalCommand::Input(bytes));
    } else {
        command(actions, TerminalCommand::Scroll(lines));
    }
}

/// Clics, relâchements et déplacements pour un programme qui demande la
/// souris : 1000 (clics), 1002 (et déplacements bouton enfoncé), 1003 (tout
/// déplacement).
fn report_mouse(
    ui: &Ui,
    response: &egui::Response,
    mode: alacritty_terminal::term::TermMode,
    cell_of: &dyn Fn(egui::Pos2) -> (usize, usize),
    state: &mut UiState,
    actions: &mut Vec<Action>,
) {
    use alacritty_terminal::term::TermMode;
    let encoding = encoding(mode);
    let tracking = &mut state.terminal_mouse;
    let mut input = Vec::new();
    let mut send = |button, kind, (column, line): (usize, usize), modifiers| {
        let report = mouse::Report {
            button,
            kind,
            column,
            line,
            mods: mods_of(modifiers),
        };
        if let Some(bytes) = mouse::encode(report, encoding) {
            input.extend(bytes);
        }
    };
    let (events, modifiers) = ui.input(|i| (i.events.clone(), i.modifiers));
    for event in events {
        match event {
            Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers,
            } => {
                let button = match button {
                    egui::PointerButton::Primary => mouse::Button::Left,
                    egui::PointerButton::Middle => mouse::Button::Middle,
                    egui::PointerButton::Secondary => mouse::Button::Right,
                    _ => continue,
                };
                let cell = cell_of(pos);
                if pressed && response.hovered() && response.rect.contains(pos) {
                    if tracking.held.is_none() {
                        tracking.held = Some(button);
                    }
                    tracking.cell = Some(cell);
                    send(button, mouse::Kind::Press, cell, modifiers);
                } else if !pressed
                    && (tracking.held.is_some()
                        || (response.hovered() && response.rect.contains(pos)))
                {
                    if tracking.held == Some(button) {
                        tracking.held = None;
                    }
                    tracking.cell = Some(cell);
                    send(button, mouse::Kind::Release, cell, modifiers);
                }
            }
            Event::PointerMoved(pos) => {
                let cell = cell_of(pos);
                if tracking.cell == Some(cell) {
                    continue;
                }
                let button = match tracking.held {
                    Some(held)
                        if mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION) =>
                    {
                        held
                    }
                    None if mode.contains(TermMode::MOUSE_MOTION) && response.hovered() => {
                        mouse::Button::None
                    }
                    _ => continue,
                };
                tracking.cell = Some(cell);
                send(button, mouse::Kind::Motion, cell, modifiers);
            }
            _ => {}
        }
    }
    if !input.is_empty() {
        command(actions, TerminalCommand::Input(input));
    }
}

fn encoding(mode: alacritty_terminal::term::TermMode) -> mouse::Encoding {
    use alacritty_terminal::term::TermMode;
    if mode.contains(TermMode::SGR_MOUSE) {
        mouse::Encoding::Sgr
    } else if mode.contains(TermMode::UTF8_MOUSE) {
        mouse::Encoding::Utf8
    } else {
        mouse::Encoding::Legacy
    }
}

fn mods_of(modifiers: Modifiers) -> mouse::Mods {
    mouse::Mods {
        shift: modifiers.shift,
        alt: modifiers.alt,
        ctrl: modifiers.ctrl,
    }
}

fn keyboard(
    ui: &Ui,
    mode: alacritty_terminal::term::TermMode,
    lines: u16,
    selection_text: &dyn Fn() -> Option<String>,
    actions: &mut Vec<Action>,
) {
    use alacritty_terminal::term::TermMode;
    let app_cursor = mode.contains(TermMode::APP_CURSOR);
    let bracketed = mode.contains(TermMode::BRACKETED_PASTE);
    let (events, alt) = ui.input(|i| (i.events.clone(), i.modifiers.alt));

    let mut input = Vec::new();
    for event in events {
        match event {
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => {
                let ctrl_shift = Modifiers::CTRL | Modifiers::SHIFT;
                if modifiers.matches_exact(Modifiers::CTRL) && key == Key::T {
                    actions.push(Action::ToggleTerminal);
                } else if modifiers.matches_exact(ctrl_shift) && key == Key::T {
                    actions.push(Action::ToggleTerminalMaximized);
                } else if modifiers.matches_exact(ctrl_shift) && key == Key::Enter {
                    actions.push(Action::NewTerminal);
                } else if modifiers.matches_exact(ctrl_shift) && key == Key::W {
                    actions.push(Action::AskCloseTerminal(None));
                } else if modifiers.matches_exact(Modifiers::CTRL)
                    && matches!(key, Key::PageUp | Key::PageDown)
                {
                    let step = if key == Key::PageDown { 1 } else { -1 };
                    actions.push(Action::CycleTerminal(step));
                } else if modifiers.matches_exact(ctrl_shift) && key == Key::C {
                    if let Some(text) = selection_text() {
                        ui.ctx().copy_text(text);
                    }
                } else if modifiers.matches_exact(ctrl_shift) && key == Key::V {
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                } else if modifiers.matches_exact(Modifiers::SHIFT)
                    && matches!(key, Key::PageUp | Key::PageDown)
                {
                    let page = i32::from(lines.max(2) - 1);
                    let delta = if key == Key::PageUp { page } else { -page };
                    command(actions, TerminalCommand::Scroll(delta));
                } else if let Some(bytes) = keys::key_bytes(key, modifiers, app_cursor) {
                    input.extend(bytes);
                }
            }
            Event::Text(text) => {
                if alt {
                    input.push(0x1b);
                }
                input.extend(text.into_bytes());
            }
            // egui transforme Ctrl+C, Ctrl+X et Ctrl+V en commandes du
            // presse-papiers : dans un terminal, Ctrl+C interrompt.
            Event::Copy => input.push(0x03),
            Event::Cut => input.push(0x18),
            Event::Paste(text) => input.extend(keys::paste_bytes(&text, bracketed)),
            _ => {}
        }
    }
    if !input.is_empty() {
        command(actions, TerminalCommand::ScrollToBottom);
        command(actions, TerminalCommand::Input(input));
    }
}

impl grid::Layout {
    /// Case visible sous le pointeur (colonne, ligne), bornée à la grille :
    /// ce que reçoit un programme qui demande la souris.
    fn viewport_cell(&self, pos: egui::Pos2, size: GridSize) -> (usize, usize) {
        let x = ((pos.x - self.origin.x) / self.cell.x).max(0.0);
        let y = ((pos.y - self.origin.y) / self.cell.y).max(0.0);
        let column = (x.floor() as usize).min(usize::from(size.columns.max(1) - 1));
        let line = (y.floor() as usize).min(usize::from(size.lines.max(1) - 1));
        (column, line)
    }

    /// Case sous le pointeur, en coordonnées de la grille (historique compris).
    fn cell_at(&self, pos: egui::Pos2, size: GridSize, display_offset: i32) -> CellPoint {
        let x = ((pos.x - self.origin.x) / self.cell.x).max(0.0);
        let y = ((pos.y - self.origin.y) / self.cell.y).max(0.0);
        let column = (x.floor() as usize).min(usize::from(size.columns.max(1) - 1));
        let row = (y.floor() as i32).min(i32::from(size.lines.max(1)) - 1);
        CellPoint {
            line: row - display_offset,
            column,
            right_half: x.fract() > 0.5,
        }
    }
}
