//! The engine's process: in which order it takes what it needs, and that it ends where it cannot go on.

use crate::doors::{self, Numbers, Shut, There};
use crate::folder;
use crate::lock::{self, Lock, Taken};
use crate::watch::Own;
use std::fs::{self, File};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use youmo_desk::run::{self, Heard};
use youmo_desk::system::{Again, Ended, Setup, System};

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
// before the second try, where one is made
const AGAIN: Duration = Duration::from_secs(1);

pub struct Sockets {
    /// The folder they are in ([crate::folder]).
    pub run: PathBuf,
    /// Whether the shells come over one: without it there is no use in going on. Where not, the shell is in this process.
    pub typing: bool,
}

/// Serves on the thread that calls until the engine ends, and then ends the process with it: one that lived on would
/// hold the folder and answer nobody. Where it did not end well, [System::ended] is told first; and a process with the
/// shell in it whose engine could not start, twice, lives on without one, every key the program's, until another build
/// is installed: the system would start it again only for it to end again. `own`: made as the process began.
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
    let data = setup.data.clone();
    let setup = Again::from(setup);
    let mut held = None;
    let mut served = || {
        if held.is_none() {
            held = Some(hold(system, &data, sockets, &own, numbers, to_engine)?);
        }
        run::serve(system, setup.clone(), heard).map_err(|why| {
            system.note(format!("the engine ended: {why}"));
            Ended::Failed
        })
    };
    let mut once = || catch_unwind(AssertUnwindSafe(&mut served)).unwrap_or(Err(Ended::Failed));
    let mut ended = once();
    if let Err(why) = ended
        && why != Ended::Taken
        && lives_on(sockets.typing, start.elapsed())
    {
        std::thread::sleep(AGAIN);
        ended = once();
    }
    let Err(why) = ended else { std::process::exit(LEFT) };
    let code = if why == Ended::Taken { TAKEN } else { FAILED };
    // one that panics does not keep the process past the next build
    let _ = catch_unwind(AssertUnwindSafe(|| system.ended(code, why)));
    if !lives_on(sockets.typing, start.elapsed()) {
        // macOS counts how often an input method died, by any code but 0, and starts it no more after the eleventh
        std::process::exit(if sockets.typing { code } else { LEFT });
    }
    drop(held);
    while !own.replaced() {
        // each let go unanswered, so nobody waits for long
        let _ = heard.recv_timeout(LOOK);
    }
    std::process::exit(LEFT)
}

fn lives_on(typing: bool, served: Duration) -> bool {
    !typing && served < SERVED
}

// what an engine must have before anything there is touched: the folder, the lock on it (none where nothing can be
// written) and the sockets, which stay for as long as the process does
fn hold(
    system: &dyn System,
    data: &Path,
    sockets: &Sockets,
    own: &Own,
    numbers: &Numbers,
    to_engine: &Sender<Heard>,
) -> Result<Option<File>, Ended> {
    let writable = folder::keep(data).map_err(|why| {
        let ended = if why == folder::ANOTHERS { Ended::NotOurs } else { Ended::Folder };
        system.note(format!("the folder will not do: {why}"));
        ended
    })?;
    let unlocked = |why: String, ended| {
        // what is written there without it may be written by two
        if writable {
            system.note(format!("the folder's lock cannot be had: {why}"));
            return Err(ended);
        }
        system.note(format!("the folder cannot be written, nothing is kept: {why}"));
        Ok(None)
    };
    let lock = match lock::take(&data.join(DATA_LOCK), lock::WAIT) {
        Ok(Lock::Held(file)) => Some(file),
        Ok(Lock::None(why)) => unlocked(why, Ended::NoLock)?,
        Ok(Lock::Lockless(why)) => unlocked(why, Ended::NoLocks)?,
        Err(Taken) => {
            system.note("another engine has the folder".to_owned());
            return Err(Ended::Taken);
        }
    };
    let there = match doors::open(&sockets.run, sockets.typing) {
        Ok(doors) => {
            empty(&sockets.run);
            let there = doors.serve(numbers, to_engine);
            if writable && let Err(e) = folder::tell(data, &sockets.run) {
                system.note(format!("the user's other sessions are not told: {}", e.kind()));
            }
            Some(there)
        }
        Err(Shut { why, lock }) => {
            system.note(format!("no sockets: {why}"));
            if sockets.typing || (lock.is_some() && writable) {
                return Err(lock.unwrap_or(Ended::NoSockets));
            }
            None
        }
    };
    let to = to_engine.clone();
    let unheard = move || there.as_ref().is_some_and(There::gone);
    own.clone().watch(unheard, move || {
        let _ = to.send(Heard::Replaced);
    });
    Ok(lock)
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
