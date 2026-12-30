//! The settings program on macOS. The input method it asks is a program of its own, which macOS starts when the user
//! switches to it and this one where it does not run; the page to show is in `run/page`, left there by the input
//! method's menu, as macOS brings a program that runs to the front with no word of why.
//!
//! `youmo-settings register`: for the installer, no window: macOS is told of the two apps in their places.
//! `youmo-settings logins`: for it too: who is logged in at the screen ([system::logins]).
//! `youmo-settings remove-apps`: asks for an administrator's password and takes them out ([system::remove_apps]).

mod files;
mod system;
mod window;

use objc2::MainThreadMarker;
use serde_json::json;
use std::path::{Path, PathBuf};
use youmo_desk_socket::watch::Own;
use youmo_scene::APP_VERSION;
use youmo_settings::{door::Door, passed, removal};

pub fn main() {
    if let (Some(what), Some(main)) = (std::env::args().nth(1), MainThreadMarker::new()) {
        let (method, settings) = (Path::new(removal::METHOD), Path::new(removal::SETTINGS));
        match what.as_str() {
            "register" => std::process::exit(i32::from(!system::register(main, method, settings))),
            "logins" => {
                println!("{}", system::logins(None).join(","));
                std::process::exit(0)
            }
            system::REMOVE => std::process::exit(system::take_out(main)),
            _ => {}
        }
    }
    let Some(data) = system::support().map(|s| s.join("Youmo")) else {
        std::process::exit(2)
    };
    // as this process began: later another build may have its file
    let Ok(own) = Own::new() else {
        std::process::exit(2)
    };
    let start = || {
        let app = system::input_method().ok_or_else(|| json!({"error": "not_installed"}))?;
        if system::runs(&app) {
            return Ok(false);
        }
        let done = system::open(&[app.as_os_str()]);
        done.map(|()| true)
            .map_err(|why| json!({"error": "not_started", "why": why}))
    };
    let run: PathBuf = data.join("run");
    passed::clear(&run);
    let door = Door::new(data.clone(), run.clone(), APP_VERSION, own, Box::new(start));
    window::run(door, run, data);
}
