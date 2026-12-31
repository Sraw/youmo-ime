//! The desktop's light or dark, which GTK 3 by itself knows only from the name of its theme.

use gtk::prelude::GtkSettingsExt;
use tauri::AppHandle;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedValue, Value};

const OF: (&str, &str) = ("org.freedesktop.appearance", "color-scheme");

/// GTK's windows and the page in them go by the desktop's from now on.
pub fn follow(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        // where no portal answers, GTK's own stays
        let _ = followed(&app);
    });
}

fn followed(app: &AppHandle) -> zbus::Result<()> {
    let bus = Connection::session()?;
    let portal = Proxy::new(
        &bus,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Settings",
    )?;
    let changes = portal.receive_signal("SettingChanged")?;
    let now: OwnedValue = portal.call("Read", &OF)?;
    set(app, &now);
    for change in changes {
        let (of, key, value): (String, String, OwnedValue) = change.body().deserialize()?;
        if (&*of, &*key) == OF {
            set(app, &value);
        }
    }
    Ok(())
}

fn set(app: &AppHandle, value: &Value<'_>) {
    let Some(dark) = is_dark(value) else { return };
    let _ = app.run_on_main_thread(move || {
        if let Some(settings) = gtk::Settings::default() {
            settings.set_gtk_application_prefer_dark_theme(dark);
        }
    });
}

// None: the user has not said
fn is_dark(value: &Value<'_>) -> Option<bool> {
    match value {
        // `Read` has one more round it
        Value::Value(inner) => is_dark(inner),
        Value::U32(1) => Some(true),
        Value::U32(2) => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_scheme_is_read_through_what_is_round_it() {
        let round = |n: u32| Value::Value(Box::new(Value::Value(Box::new(Value::U32(n)))));
        assert_eq!([0, 1, 2].map(|n| is_dark(&round(n))), [None, Some(true), Some(false)]);
        assert_eq!(is_dark(&Value::from("dark")), None);
    }
}
