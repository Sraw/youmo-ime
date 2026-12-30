//! The engine's process, which the session's bus starts.

use crate::fcitx5::program;
use serde_json::{Value as Json, json};
use std::time::Duration;
use youmo_desk_socket::folder;
use youmo_desk_socket::watch::Own;
use youmo_linux_common::{NAME, data, ended};
use youmo_scene::APP_VERSION;
use youmo_settings::door::{Door, Start};
use zbus::blocking::{Proxy, connection::Builder};

// longer than the engine waits for one that is leaving
const WAIT: Duration = Duration::from_secs(20);

/// None with it: why no engine can be asked, in its own way of saying what is wrong.
pub struct Engine(Result<Door, Json>);

impl Engine {
    /// To be made as the program begins: later another build may have its file.
    pub fn new() -> Engine {
        let own = Own::new().map_err(|e| json!({"error": "io", "why": e.to_string()}));
        Engine(own.and_then(|own| {
            let run = folder::runtime().map_err(|_| json!({"error": "no_session"}))?;
            let data = data().ok_or_else(|| json!({"error": "no_session"}))?;
            let there = run.clone();
            let start: Start = Box::new(move || {
                ended::forget(&there);
                started().map_err(|why| match (why, ended::told(&there)) {
                    (_, Some(said)) => json!({"error": "not_started", "why": said}),
                    (Why::Unknown, _) => json!({"error": "not_installed"}),
                    (Why::Other(why), _) => json!({"error": "not_started", "why": why}),
                })
            });
            Ok(Door::new(data, run, APP_VERSION, own, start))
        }))
    }

    pub fn ask(&self, ask: &Json) -> Json {
        self.0.as_ref().map_or_else(Json::clone, |door| door.ask(ask))
    }
}

impl Default for Engine {
    fn default() -> Engine {
        Engine::new()
    }
}

enum Why {
    /// No such service is installed.
    Unknown,
    Other(String),
}

// false: it ran already. It has its name once its sockets are there.
fn started() -> Result<bool, Why> {
    const STARTED: u32 = 1;
    let asked = || {
        let bus = Builder::session()?.method_timeout(WAIT).build()?;
        let all = Proxy::new(&bus, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus")?;
        all.call::<_, _, u32>("StartServiceByName", &(NAME, 0_u32))
    };
    asked().map(|how| how == STARTED).map_err(|e| match &e {
        zbus::Error::MethodError(name, ..) if name.as_str().ends_with(".ServiceUnknown") => Why::Unknown,
        _ => Why::Other(e.to_string()),
    })
}

/// KDE's page of who types.
pub fn open_keyboard() -> bool {
    let page = [("systemsettings", "kcm_virtualkeyboard"), ("kcmshell6", "kcm_virtualkeyboard")];
    let found = page.into_iter().find_map(|(name, page)| Some((program(name)?, page)));
    let Some(mut child) = found.and_then(|(at, page)| std::process::Command::new(at).arg(page).spawn().ok()) else {
        return false;
    };
    std::thread::spawn(move || child.wait());
    true
}
