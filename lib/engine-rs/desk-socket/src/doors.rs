//! The engine's sockets: one for typing, one for the settings program.

use crate::folder::{self, ADMIN, TYPING};
use crate::lock::{self, Lock, Taken};
use crate::stream::Socket;
use crate::system::now_ms;
use std::fs;
use std::io;
use std::os::unix::net::UnixListener;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;
use youmo_desk::run::Heard;
use youmo_desk::system::Ended;
use youmo_desk::talk::{self, Caller};
use youmo_os_file::FileId;

const TYPING_MOST: u32 = 32;
const ADMIN_MOST: u32 = 4;
// where the process has no room for one more connection
const REST: Duration = Duration::from_millis(100);

/// The connections' numbers, none used twice: one row of them for all that speak to an engine.
#[derive(Clone, Default)]
pub struct Numbers(Arc<AtomicU32>);

impl Numbers {
    pub fn next(&self) -> u32 {
        self.0.fetch_add(1, Ordering::Relaxed) + 1
    }
}

pub struct Doors {
    // no other engine takes the sockets away while this one lives, whatever folder of the user's it keeps
    lock: Lock,
    typing: Option<UnixListener>,
    admin: UnixListener,
    there: There,
}

/// The sockets' files as they were made, whose numbers are no others' while the sockets are listened at.
pub struct There(Vec<(PathBuf, FileId)>);

impl There {
    /// One is not there any more, or is another's: nobody finds this engine.
    pub fn gone(&self) -> bool {
        self.0
            .iter()
            .any(|(at, id)| FileId::at(at).map_or_else(|e| e.kind() == io::ErrorKind::NotFound, |now| now != *id))
    }
}

/// Why there are no sockets. `lock`: why the lock on them is not had, where it is for want of that.
pub struct Shut {
    pub why: String,
    pub lock: Option<Ended>,
}

impl From<String> for Shut {
    fn from(why: String) -> Shut {
        Shut { why, lock: None }
    }
}

/// The sockets in `run`, those an engine before left there taken away. `typing`: whether shells come over one.
pub fn open(run: &Path, typing: bool) -> Result<Doors, Shut> {
    folder::make(run)?;
    for name in [TYPING, ADMIN] {
        folder::fits(&run.join(name))?;
    }
    let lock = match lock::take(&run.join("run.lock"), lock::WAIT) {
        Ok(lock @ Lock::Held(_)) => lock,
        Ok(Lock::None(why)) => return Err(Shut { why, lock: Some(Ended::NoLock) }),
        Ok(Lock::Lockless(why)) => return Err(Shut { why, lock: Some(Ended::NoLocks) }),
        Err(Taken) => return Err(Shut { why: "another engine has them".to_owned(), lock: Some(Ended::Taken) }),
    };
    let mut there = There(Vec::new());
    let mut listen = |name: &str| {
        let at = run.join(name);
        let made = match fs::remove_file(&at) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => UnixListener::bind(&at).and_then(|door| Ok((door, FileId::at(&at)?))),
        };
        let (door, id) = made.map_err(|e| format!("{name}: {}", e.kind()))?;
        there.0.push((at, id));
        Ok::<_, String>(door)
    };
    let typing = typing.then(|| listen(TYPING)).transpose()?;
    let admin = listen(ADMIN)?;
    Ok(Doors { lock, typing, admin, there })
}

impl Doors {
    /// Lets this user's in from now on, each on a thread of its own, until the process ends.
    pub fn serve(self, numbers: &Numbers, to_engine: &Sender<Heard>) -> There {
        let Doors { lock, typing, admin, there } = self;
        if let Some(typing) = typing {
            let (numbers, to_engine) = (numbers.clone(), to_engine.clone());
            accept(typing, TYPING_MOST, move |mut socket| {
                let connection = numbers.next();
                let caller = Caller { connection, process: 0, sandboxed: false, vouched: false };
                // one that panics is gone as any other
                let _ = catch_unwind(AssertUnwindSafe(|| talk::typing(&mut socket, caller, &to_engine, now_ms, || {})));
                let _ = to_engine.send(Heard::Gone(connection));
            });
        }
        let to_engine = to_engine.clone();
        accept(admin, ADMIN_MOST, move |mut socket| {
            let _held = &lock;
            let _ = to_engine.send(Heard::Manager(true));
            // one that panics costs its answer, not the count of them
            let _ = catch_unwind(AssertUnwindSafe(|| talk::managing(&mut socket, &to_engine)));
            let _ = to_engine.send(Heard::Manager(false));
        });
        there
    }
}

fn accept(door: UnixListener, most: u32, talk: impl Fn(Socket) + Send + Sync + 'static) {
    let (talk, there) = (Arc::new(talk), Arc::new(AtomicU32::new(0)));
    std::thread::spawn(move || {
        loop {
            let Ok((stream, _)) = door.accept() else {
                std::thread::sleep(REST);
                continue;
            };
            let Ok(socket) = Socket::of(stream) else { continue };
            if there.load(Ordering::Acquire) >= most {
                continue;
            }
            there.fetch_add(1, Ordering::AcqRel);
            let (talk, there) = (talk.clone(), Left(there.clone()));
            // where no thread starts, what it was given is let go, the socket with it
            let _ = std::thread::Builder::new().spawn(move || {
                let _there = there;
                talk(socket);
            });
        }
    });
}

// one fewer is there, however its thread ended
struct Left(Arc<AtomicU32>);

impl Drop for Left {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}
