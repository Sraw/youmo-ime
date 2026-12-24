//! The settings program on macOS. The input method it asks is a program of its own, which macOS starts when the user
//! switches to it and this one where it does not run; the page to show is in `run/page`, left there by the input
//! method's menu, as macOS brings a program that runs to the front with no word of why.

mod files;
mod system;
mod window;

use serde_json::json;
use std::path::PathBuf;
use youmo_desk_socket::watch::Own;
use youmo_scene::APP_VERSION;
use youmo_settings::{door::Door, passed};

pub fn main() {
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
    let door = Door::new(data, run.clone(), APP_VERSION, own, Box::new(start));
    window::run(door, run);
}
