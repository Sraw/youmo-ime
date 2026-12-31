//! Reaching the engine's process: its pipe, the process started if there is none.

use crate::module;
use std::hash::{BuildHasher, RandomState};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PIPE_BUSY};
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
use windows::core::Result;
use youmo_win_common::engine::{refused, whose};
use youmo_win_common::now_ms;
use youmo_win_common::pipe::{self, End};
use youmo_win_common::place::{Door, Place};
use youmo_win_common::task::start;
use youmo_win_common::who::{self, Token};
use youmo_wire::link::{Ports, Welcome, hello};

// from the task's start to the engine's pipe, the process loaded cold
const START_MS: u64 = 5_000;
// for who cannot start it: till the task has looked again, which it does every minute. Failing at once instead, the dials
// would be up to half a minute apart by then
const AWAY_MS: u64 = 65_000;
// a start just after the engine's end does nothing, the scheduler still taking it for running
const RESTART_MS: u64 = 500;

type Outcome = Option<(End, Welcome)>;

/// A text service's way to the engine: each connection is made on a thread of its own, so no key waits for it.
pub struct Dialer {
    client: u64,
    dialled: Arc<Mutex<Option<Outcome>>>,
}

impl Dialer {
    pub fn new() -> Dialer {
        Dialer { client: RandomState::new().hash_one(()), dialled: Arc::default() }
    }
}

impl Ports for Dialer {
    type Pipe = End;

    fn now_ms(&self) -> u64 {
        now_ms()
    }

    fn dial(&mut self, seq: u64) {
        self.dialled = Arc::default();
        let (client, dialled) = (self.client, self.dialled.clone());
        // asked for here: by the time the thread runs, the next test may have its own
        #[cfg(test)]
        let name = crate::service::tests::engine();
        let started = module::spawn(move || {
            // told even where it panics, or no later key would dial again
            struct Told(Arc<Mutex<Option<Outcome>>>, Outcome);
            impl Drop for Told {
                fn drop(&mut self) {
                    *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(self.1.take());
                }
            }
            let mut told = Told(dialled, None);
            let began = std::time::Instant::now();
            let waits = || Arc::strong_count(&told.0) > 1;
            #[cfg(test)]
            let connected = name.map_or_else(|| connect(&waits), |name| pipe::open(&name));
            #[cfg(not(test))]
            let connected = connect(&waits);
            if let Err(e) = &connected {
                youmo_win_common::diag::note(|| format!("no engine: {e} after {} ms", began.elapsed().as_millis()));
            }
            told.1 = connected.ok().and_then(|mut end| {
                let welcome = hello(&mut end, client, seq, env!("CARGO_PKG_VERSION"));
                youmo_win_common::diag::note(|| {
                    format!("engine greeted: {} in {} ms", welcome.is_some(), began.elapsed().as_millis())
                });
                Some((end, welcome?))
            });
        });
        if started.is_err() {
            *self.dialled.lock().unwrap_or_else(PoisonError::into_inner) = Some(None);
        }
    }

    // a test's engine, in a program just copied to a busy machine, may be held up for longer than a key waits
    #[cfg(test)]
    fn first_ms(&self) -> u64 {
        5_000
    }

    fn dialled(&mut self) -> Option<Outcome> {
        self.dialled.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// Lets the engine bring the settings to the front, as only the program the user is in can.
pub fn may_open() -> Option<Result<()>> {
    Place::read(Door::Typing).map(|place| {
        // SAFETY: a process's number.
        unsafe { AllowSetForegroundWindow(place.process) }
    })
}

// The engine's pipe, started if there is none, while somebody `waits` for it.
fn connect(waits: &dyn Fn() -> bool) -> Result<End> {
    let token = Token::own()?;
    let user = token.user()?;
    let sandboxed = token.sandboxed()?;
    // with UAC off every program is of high integrity, and none raised
    let ordinary = !sandboxed && token.integrity()? >= who::MEDIUM;
    let service = who::service();
    // one raised above the engine too: the task runs it at its own level, whoever asks
    let may_start = ordinary && !service;
    let until = now_ms() + if may_start || service { START_MS } else { AWAY_MS };
    let mut start_at = 0;
    loop {
        // read anew each time: another engine has another name
        let place = Place::read(Door::Typing);
        // The engine takes the voice key on the word of who comes in by this one: in a program raised above it, it cannot
        // see the keys itself. Looked for once the other is read, which an engine tells of last.
        if ordinary
            && let Some(place) = Place::read(Door::Vouched)
            && let Ok(end) = pipe::open(&place.pipe)
            && whose(&end, &place, &user, Some(&module::path()?)).is_ok()
        {
            return Ok(end);
        }
        let opened = place.as_ref().map_or(Err(ERROR_FILE_NOT_FOUND.into()), |p| pipe::open(&p.pipe));
        match (opened, place) {
            (Ok(end), Some(place)) => {
                let ours = if sandboxed { None } else { Some(module::path()?) };
                return whose(&end, &place, &user, ours.as_deref()).map(|()| end);
            }
            (Err(e), _) if e.code() == ERROR_PIPE_BUSY.to_hresult() && now_ms() < until => {}
            (Err(e), _) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() && !service && now_ms() < until => {
                if may_start && now_ms() >= start_at {
                    start(&user)?;
                    start_at = now_ms() + RESTART_MS;
                }
            }
            (Err(e), _) => return Err(e),
            (Ok(_), None) => return Err(refused()),
        }
        if !waits() {
            return Err(ERROR_FILE_NOT_FOUND.into());
        }
        std::thread::sleep(Duration::from_millis(if may_start { 30 } else { 200 }));
    }
}
