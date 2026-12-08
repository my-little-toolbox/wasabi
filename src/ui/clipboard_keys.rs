//! Ctrl+X, Ctrl+C et Ctrl+V.
//!
//! egui les traduit d'ordinaire en commandes de son presse-papiers, qui ne
//! connaît que le texte : Ctrl+V n'arrive même pas quand une autre
//! application a copié des fichiers sans texte. Wasabi les reçoit donc comme
//! des touches (`NativeOptions::clipboard_shortcuts` à faux) et ne rend ici
//! à egui que celles destinées à un champ de saisie ou au terminal : la liste
//! des fichiers les prend sinon pour copier, couper et coller des fichiers.
//!
//! À appeler au début de chaque fenêtre (principale, et fenêtres à part qui
//! ont des champs de saisie), avant ses widgets.

use eframe::egui::{Context, Event, Key, ViewportCommand};

/// Ce qu'egui aurait produit pour cette touche.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Cut,
    Copy,
    Paste,
}

pub fn apply(ctx: &Context) {
    // Rien n'a le clavier : les touches vont aux commandes de Wasabi.
    if !ctx.egui_wants_keyboard_input() {
        return;
    }
    let paste = ctx.input_mut(|input| translate(&mut input.events));
    if paste {
        // egui lit alors le texte du presse-papiers et l'envoie à l'image
        // suivante, comme il l'aurait fait pour Ctrl+V.
        ctx.send_viewport_cmd(ViewportCommand::RequestPaste);
    }
}

/// Remplace les touches par les commandes d'egui ; Ctrl+V est retiré.
/// Vrai si un collage est demandé.
fn translate(events: &mut Vec<Event>) -> bool {
    let mut paste = false;
    events.retain_mut(|event| match command(event) {
        Some(Command::Cut) => {
            *event = Event::Cut;
            true
        }
        Some(Command::Copy) => {
            *event = Event::Copy;
            true
        }
        Some(Command::Paste) => {
            paste = true;
            false
        }
        None => true,
    });
    paste
}

/// Mêmes règles que celles d'egui (`egui_winit`) sous Linux.
fn command(event: &Event) -> Option<Command> {
    let Event::Key {
        key,
        pressed: true,
        modifiers,
        ..
    } = event
    else {
        return None;
    };
    let ctrl = modifiers.command_only();
    match key {
        Key::Cut => Some(Command::Cut),
        Key::Copy => Some(Command::Copy),
        Key::Paste => Some(Command::Paste),
        Key::X if ctrl => Some(Command::Cut),
        Key::C if ctrl => Some(Command::Copy),
        Key::V if ctrl => Some(Command::Paste),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Modifiers;

    fn key(key: Key, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn gives_text_fields_what_egui_would() {
        let mut events = vec![
            key(Key::C, Modifiers::COMMAND),
            key(Key::X, Modifiers::COMMAND),
            key(Key::V, Modifiers::COMMAND),
            // Ctrl+Maj+C : une autre commande (terminal : copier).
            key(Key::C, Modifiers::COMMAND | Modifiers::SHIFT),
            key(Key::A, Modifiers::COMMAND),
        ];
        assert!(translate(&mut events));
        assert_eq!(events.len(), 4);
        assert_eq!(events[0], Event::Copy);
        assert_eq!(events[1], Event::Cut);
        assert!(matches!(events[2], Event::Key { key: Key::C, .. }));
        assert!(matches!(events[3], Event::Key { key: Key::A, .. }));

        let mut released = vec![Event::Key {
            key: Key::V,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        }];
        assert!(!translate(&mut released));
        assert_eq!(released.len(), 1);
    }
}
