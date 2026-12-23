//! The engine's process: in which order it takes what it needs, and that it ends where it cannot go on.

use crate::doors::{self, Numbers};
use crate::lock::{self, Lock, Taken};
use crate::watch::Own;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use youmo_desk::run::{self, Heard};
use youmo_desk::system::{Setup, System};

/// The engine left, or another build is installed.
pub const LEFT: i32 = 0;
pub const FAILED: i32 = 1;
/// Another engine has the folder.
pub const TAKEN: i32 = 2;

/// In the data folder; the folders beside it in `run` are where macOS passes the user's files on.
pub const DATA_LOCK: &str = "data.lock";
const PASSED: [&str; 2] = ["in", "out"];

pub struct Sockets {
    /// The folder they are in ([crate::folder]).
    pub run: PathBuf,
    /// Whether the shells come over one: without it there is no use in going on.
    pub typing: bool,
}

/// Serves on the thread that calls until the engine ends, and then ends the process with it: one that lived on would
/// hold the folder and answer nobody. `own`: made as the process began.
pub fn serve(
    system: &dyn System,
    setup: Setup,
    sockets: &Sockets,
    own: Own,
    numbers: &Numbers,
    to_engine: &Sender<Heard>,
    heard: &Receiver<Heard>,
) -> ! {
    let served = AssertUnwindSafe(|| served(system, setup, sockets, own, numbers, to_engine, heard));
    std::process::exit(catch_unwind(served).unwrap_or(FAILED))
}

fn served(
    system: &dyn System,
    setup: Setup,
    sockets: &Sockets,
    own: Own,
    numbers: &Numbers,
    to_engine: &Sender<Heard>,
    heard: &Receiver<Heard>,
) -> i32 {
    // before anything there is touched
    let lock = lock::take(&setup.data.join(DATA_LOCK), lock::WAIT);
    let _held = match lock {
        Ok(Lock::Held(file)) => Some(file),
        Ok(Lock::None(why)) => {
            system.note(format!("the folder has no lock, nothing is kept: {why}"));
            None
        }
        Err(Taken) => {
            system.note("another engine has the folder".to_owned());
            return TAKEN;
        }
    };
    match doors::open(&sockets.run, sockets.typing) {
        Ok(doors) => {
            empty(&sockets.run);
            doors.serve(numbers, to_engine);
        }
        Err(why) => {
            system.note(format!("no sockets: {why}"));
            if sockets.typing {
                return FAILED;
            }
        }
    }
    let to = to_engine.clone();
    own.watch(move || {
        let _ = to.send(Heard::Replaced);
    });
    match run::serve(system, setup, heard) {
        Ok(()) => LEFT,
        Err(why) => {
            system.note(format!("the engine ended: {why}"));
            FAILED
        }
    }
}

// what a settings program before left
fn empty(run: &Path) {
    for dir in PASSED {
        let _ = fs::remove_dir_all(run.join(dir));
    }
}
