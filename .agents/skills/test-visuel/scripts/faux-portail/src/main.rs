//! Faux portail XDG de test : `faux-portail <fichier>` publie la valeur du fichier.

use zbus::blocking::connection::Builder;
use zbus::zvariant::{OwnedValue, Value};

struct Settings(String);

fn scheme(path: &str) -> u32 {
    std::fs::read_to_string(path).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0)
}

#[zbus::interface(name = "org.freedesktop.portal.Settings")]
impl Settings {
    fn read(&self, _namespace: &str, _key: &str) -> OwnedValue {
        Value::Value(Box::new(Value::U32(scheme(&self.0)))).try_into().unwrap()
    }
}

fn main() -> zbus::Result<()> {
    let path = std::env::args().nth(1).unwrap();
    let connection = Builder::session()?
        .name("org.freedesktop.portal.Desktop")?
        .serve_at("/org/freedesktop/portal/desktop", Settings(path.clone()))?
        .build()?;
    let mut last = scheme(&path);
    loop {
        std::thread::sleep(std::time::Duration::from_millis(200));
        let now = scheme(&path);
        if now != last {
            last = now;
            connection.emit_signal(None::<&str>, "/org/freedesktop/portal/desktop", "org.freedesktop.portal.Settings", "SettingChanged", &("org.freedesktop.appearance", "color-scheme", Value::U32(now)))?;
        }
    }
}
