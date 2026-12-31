//! The engine's process: one for a user, started by the session's D-Bus as the first shell asks for it, never by hand.
//! It says nothing of what is typed. Where it cannot run it says why on standard error, which systemd's journal has.

mod clipboard;
mod fcitx5;
mod log;
mod theme;

use fcitx5::Skin;
use log::Log;
use serde_json::Value as Json;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::channel;
use std::time::Duration;
use youmo_desk::manage::Answered;
use youmo_desk::system::{Computer, Ended, Front, Setup, System};
use youmo_desk_socket::doors::Numbers;
use youmo_desk_socket::folder::{self, TYPING};
use youmo_desk_socket::serve::{self, FAILED, Sockets};
use youmo_desk_socket::stream::Socket;
use youmo_desk_socket::system::{free, now_ms, offset_ms};
use youmo_desk_socket::watch::Own;
use youmo_linux_common::{NAME, data, ended};
use youmo_pack::built;
use youmo_wire::message::{Look, Program};

const LOOK: Duration = Duration::from_millis(20);

fn main() {
    youmo_linux_common::leaves_no_core();
    youmo_linux_common::panics_say_where();
    let own = Own::new();
    let fail = |why: &str| -> ! {
        eprintln!("youmo-engine: {why}");
        std::process::exit(FAILED)
    };
    let own = own.unwrap_or_else(|e| fail(&format!("its own file: {}", e.kind())));
    let run = folder::runtime().unwrap_or_else(|why| fail(&why));
    let data = data().unwrap_or_else(|| fail("no home folder"));
    let (to, heard) = channel();
    let there = run.clone();
    std::thread::spawn(move || told(&there));
    let skin = Skin::new(&data);
    let setup = Setup {
        computer: Computer::Linux,
        data,
        app: installed("share/youmo"),
        checker: built::checker(),
        shared: None,
    };
    let system = Linux { log: Log::open(), last: RefCell::default(), run: run.clone(), skin };
    serve::serve(&system, setup, &Sockets { run, typing: true }, own, &Numbers::default(), &to, &heard)
}

// The bus tells whoever had it start this process once the name is taken: not before the socket is there, so that one
// that ends before is told of as one that did not start.
fn told(run: &Path) {
    while Socket::connect(run, TYPING).is_err() {
        std::thread::sleep(LOOK);
    }
    let taken = zbus::blocking::connection::Builder::session().and_then(|b| b.name(NAME)).and_then(|b| b.build());
    match taken {
        // had for as long as the process lives
        Ok(connection) => std::mem::forget(connection),
        Err(e) => eprintln!("youmo-engine: not on the session's bus: {e}"),
    }
}

// what the packages put beside the `libexec/youmo` this program is in
fn installed(at: &str) -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    exe.ancestors().nth(3).map(|top| top.join(at)).unwrap_or_default()
}

struct Linux {
    log: Log,
    // of the notes: the one before the end has what it was
    last: RefCell<String>,
    run: PathBuf,
    skin: Skin,
}

impl System for Linux {
    fn now_ms(&self) -> u64 {
        now_ms()
    }

    // the framework gives a key only of the field the user is in
    fn front(&self) -> Front {
        Front::Whoever
    }

    // One connection is for every program: the shell says with each field what it is in.
    fn program(&self, _: u32) -> Result<Program, String> {
        Ok(Program::Unknown)
    }

    // fcitx5 and IBus draw the candidates by themes of their own: the look told with them is not used
    fn dark(&self) -> bool {
        false
    }

    fn looks(&self, at: &dyn Fn(bool) -> Look) {
        self.skin.looks([false, true].map(at));
    }

    fn asked(&self, ask: &Json) -> Option<Answered> {
        self.skin.asked(ask)
    }

    fn offset_ms(&self) -> i32 {
        offset_ms()
    }

    fn free(&self) -> fn(&Path) -> Option<u64> {
        free
    }

    fn clipboard(&self) -> Option<fn(&str) -> bool> {
        clipboard::is_there().then_some(clipboard::put)
    }

    fn open_settings(&self, page: &str) -> Result<(), String> {
        let mut child =
            Command::new(installed("bin/youmo-settings")).arg(page).spawn().map_err(|e| e.kind().to_string())?;
        std::thread::spawn(move || child.wait());
        Ok(())
    }

    fn notes(&self) -> bool {
        log::ON
    }

    fn note(&self, line: String) {
        self.log.line(&line);
        *self.last.borrow_mut() = line;
    }

    // a release has no log, and what is written here is kept by the system
    fn failed(&self, line: String) {
        eprintln!("youmo-engine: {line}");
        self.note(line);
    }

    fn ended(&self, code: i32, why: Ended) {
        self.log.flush();
        eprintln!("youmo-engine: ends with {code}, {why:?}: {}", self.last.borrow());
        // it may have ended before there was a folder
        if folder::make(&self.run).is_ok() {
            let _ = ended::tell(&self.run, &format!("{why:?}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_user_is_told_of_each_end_what_to_do() {
        // one more is one more here
        let next = |why| match why {
            Ended::NotOurs => Some(Ended::Folder),
            Ended::Folder => Some(Ended::NoLock),
            Ended::NoLock => Some(Ended::NoLocks),
            Ended::NoLocks => Some(Ended::Taken),
            Ended::Taken => Some(Ended::NoSockets),
            Ended::NoSockets => Some(Ended::Failed),
            Ended::Failed => None,
        };
        for why in std::iter::successors(Some(Ended::NotOurs), |why| next(*why)) {
            assert!(ended::said(&format!("{why:?}")).is_some(), "{why:?}");
        }
    }
}
