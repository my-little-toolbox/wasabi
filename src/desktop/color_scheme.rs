//! Thème clair ou sombre du bureau.
//!
//! La source de référence est le portail XDG
//! (`org.freedesktop.appearance color-scheme`), suivi en direct. Sans portail
//! ou sans préférence de sa part, on consulte une fois les réglages GTK, GNOME
//! et KDE. À défaut de tout : clair.

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use eframe::egui::Context;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedValue, Value};

const NAMESPACE: &str = "org.freedesktop.appearance";
const KEY: &str = "color-scheme";
/// Attente maximale au lancement, pour éviter un éclair du mauvais thème.
const STARTUP_WAIT: Duration = Duration::from_millis(400);

pub struct ColorScheme {
    dark: Arc<AtomicBool>,
}

impl ColorScheme {
    /// Lance le suivi ; `ctx` est redessiné à chaque changement.
    pub fn watch(ctx: &Context) -> Self {
        let dark = Arc::new(AtomicBool::new(false));
        let (ready, first) = mpsc::channel();
        let (flag, ctx) = (dark.clone(), ctx.clone());
        std::thread::spawn(move || {
            let publish = |value: bool| {
                if flag.swap(value, Ordering::Relaxed) != value {
                    ctx.request_repaint();
                }
                let _ = ready.send(());
            };
            if follow_portal(&publish).is_err() {
                // Pas de portail : réglages lus une seule fois.
                publish(from_settings().unwrap_or(false));
            }
        });
        let _ = first.recv_timeout(STARTUP_WAIT);
        Self { dark }
    }

    pub fn is_dark(&self) -> bool {
        self.dark.load(Ordering::Relaxed)
    }
}

/// Ne revient que si le portail est absent ou la connexion perdue.
fn follow_portal(publish: &dyn Fn(bool)) -> zbus::Result<()> {
    let connection = Connection::session()?;
    let portal = Proxy::new(
        &connection,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Settings",
    )?;
    // S'abonner avant de lire : aucun changement ne peut être manqué.
    let changes = portal.receive_signal("SettingChanged")?;

    // `Read` existe sur toutes les versions du portail.
    let value: OwnedValue = portal.call("Read", &(NAMESPACE, KEY))?;
    let resolve = |value: &Value<'_>| preference(value).or_else(from_settings).unwrap_or(false);
    publish(resolve(&value));

    for message in changes {
        let body = message.body();
        let Ok((namespace, key, value)) = body.deserialize::<(String, String, OwnedValue)>() else {
            continue;
        };
        if namespace == NAMESPACE && key == KEY {
            publish(resolve(&value));
        }
    }
    Ok(())
}

/// Valeur du portail : 1 = sombre, 2 = clair, 0 = sans préférence.
fn preference(value: &Value<'_>) -> Option<bool> {
    match value {
        // `Read` emballe la valeur dans un variant supplémentaire.
        Value::Value(inner) => preference(inner),
        Value::U32(1) => Some(true),
        Value::U32(2) => Some(false),
        _ => None,
    }
}

fn from_settings() -> Option<bool> {
    if let Ok(theme) = std::env::var("GTK_THEME")
        && !theme.is_empty()
    {
        return Some(names_dark_theme(&theme));
    }
    match gsettings("color-scheme").as_deref() {
        Some(v) if v.contains("prefer-dark") => return Some(true),
        Some(v) if v.contains("prefer-light") => return Some(false),
        _ => {}
    }
    if gsettings("gtk-theme").is_some_and(|v| names_dark_theme(&v)) {
        return Some(true);
    }
    kde_scheme().map(|name| names_dark_theme(&name))
}

fn names_dark_theme(name: &str) -> bool {
    name.to_ascii_lowercase().contains("dark")
}

fn gsettings(key: &str) -> Option<String> {
    let output = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", key])
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn kde_scheme() -> Option<String> {
    let config = crate::fs::path::xdg_config_home()?;
    let text = std::fs::read_to_string(config.join("kdeglobals")).ok()?;
    text.lines()
        .find_map(|line| line.strip_prefix("ColorScheme="))
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_portal_values() {
        assert_eq!(preference(&Value::U32(1)), Some(true));
        assert_eq!(preference(&Value::U32(2)), Some(false));
        assert_eq!(preference(&Value::U32(0)), None);
        let wrapped = Value::Value(Box::new(Value::U32(1)));
        assert_eq!(preference(&wrapped), Some(true));
        assert!(names_dark_theme("'Adwaita-dark'"));
        assert!(names_dark_theme("BreezeDark"));
        assert!(!names_dark_theme("Adwaita"));
    }
}
