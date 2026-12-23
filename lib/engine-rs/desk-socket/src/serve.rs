//! The engine's process: in which order it takes what it needs, and that it ends where it cannot go on.

use crate::doors::{self, Numbers, Shut, There};
use crate::folder;
use crate::lock::{self, Lock, Taken};
use crate::watch::Own;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use youmo_desk::run::{self, Heard};
use youmo_desk::system::{Setup, System};

/// The engine left: it was asked to, another build is installed, or its sockets are gone.
pub const LEFT: i32 = 0;
pub const FAILED: i32 = 1;
/// Another engine has the folder.
pub const TAKEN: i32 = 2;

/// In the data folder; the folders beside it in `run` are where macOS passes the user's files on.
pub const DATA_LOCK: &str = "data.lock";
const PASSED: [&str; 2] = ["in", "out"];

// one that served this long is worth starting again, where the shell's process ends with it
const SERVED: Duration = Duration::from_secs(60);
const LOOK: Duration = Duration::from_secs(3);

pub struct Sockets {
    /// The folder they are in ([crate::folder]).
    pub run: PathBuf,
    /// Whether the shells come over one: without it there is no use in going on. Where not, the shell is in this process.
    pub typing: bool,
}

/// Serves on the thread that calls until the engine ends, and then ends the process with it: one that lived on would
/// hold the folder and answer nobody. Where it did not end well, [System::ended] is told first; and a process with the
/// shell in it whose engine could not start lives on without one, every key the program's, until another build is
/// installed: the system would start it again only for it to end again. `own`: made as the process began.
pub fn serve(
    system: &dyn System,
    setup: Setup,
    sockets: &Sockets,
    own: Own,
    numbers: &Numbers,
    to_engine: &Sender<Heard>,
    heard: &Receiver<Heard>,
) -> ! {
    let start = Instant::now();
    let served = AssertUnwindSafe(|| served(system, setup, sockets, own.clone(), numbers, to_engine, heard));
    let code = catch_unwind(served).unwrap_or(FAILED);
    if code == LEFT {
        std::process::exit(code);
    }
    system.ended(code);
    if !lives_on(sockets.typing, start.elapsed()) {
        std::process::exit(code);
    }
    while !own.replaced() {
        // each let go unanswered, so nobody waits for long
        let _ = heard.recv_timeout(LOOK);
    }
    std::process::exit(LEFT)
}

fn lives_on(typing: bool, served: Duration) -> bool {
    !typing && served < SERVED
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
    let writable = match folder::keep(&setup.data) {
        Ok(writable) => writable,
        Err(why) => {
            system.note(format!("the folder will not do: {why}"));
            return FAILED;
        }
    };
    let _held = match lock::take(&setup.data.join(DATA_LOCK), lock::WAIT) {
        Ok(Lock::Held(file)) => Some(file),
        // what is written there without it may be written by two
        Ok(Lock::None(why)) if writable => {
            system.note(format!("the folder's lock cannot be had: {why}"));
            return FAILED;
        }
        Ok(Lock::None(why)) => {
            system.note(format!("the folder cannot be written, nothing is kept: {why}"));
            None
        }
        Err(Taken) => {
            system.note("another engine has the folder".to_owned());
            return TAKEN;
        }
    };
    let there = match doors::open(&sockets.run, sockets.typing) {
        Ok(doors) => {
            empty(&sockets.run);
            let there = doors.serve(numbers, to_engine);
            if writable && let Err(e) = folder::tell(&setup.data, &sockets.run) {
                system.note(format!("the user's other sessions are not told: {}", e.kind()));
            }
            Some(there)
        }
        Err(Shut { why, lock }) => {
            system.note(format!("no sockets: {why}"));
            if sockets.typing || (lock && writable) {
                return FAILED;
            }
            None
        }
    };
    let to = to_engine.clone();
    let unheard = move || there.as_ref().is_some_and(There::gone);
    own.watch(unheard, move || {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_shells_process_whose_engine_never_got_going_lives_on() {
        assert!(lives_on(false, lock::WAIT * 2));
        assert!(!lives_on(false, SERVED) && !lives_on(true, Duration::ZERO));
    }
}
