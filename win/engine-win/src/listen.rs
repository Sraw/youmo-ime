//! The typing pipe. All the connections there can be are made at once and used again, none ever closed: a program that
//! makes another of the same name would be given some of the callers.

use crate::server::Heard;
use std::collections::HashMap;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use windows::Win32::Foundation::{ERROR_IO_INCOMPLETE, ERROR_IO_PENDING, HANDLE};
use windows::Win32::System::IO::{GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{ConnectNamedPipe, GetNamedPipeClientProcessId};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject};
use windows::core::{PCWSTR, Result};
use youmo_win_common::pipe::{self, End, FOREVER};
use youmo_win_common::who::{self, Token};
use youmo_win_common::{descriptor, now_ms};
use youmo_wire::link::Pipe;
use youmo_wire::message::{Envelope, Request};

// The most a pipe can have: each thread of a program that takes text has one.
const MOST: usize = 254;
// of them, one process's, and all the sandboxed programs' together, so that none can keep the others out
const OF_ONE: usize = 64;
const SANDBOXED: usize = 160;

// for the greeting, which a caller sends at once, and for an answer to be read
const GREETING_MS: u64 = 5_000;
const ANSWER_MS: u64 = 1_000;
const STACK: usize = 256 << 10;

/// Every end of the pipe `name`; fails where another program has any.
pub fn ends(name: &str) -> Result<Vec<End>> {
    let user = Token::own()?.user()?;
    // Programs in an app container may read and write. The owner has no more than the list says (OW), or any process of
    // the user's could change the list. The label lets a caller tell this pipe from one a low process made.
    let access =
        descriptor(&format!("O:{user}G:{user}D:(A;;RC;;;OW)(A;;0x12019f;;;{user})(A;;0x12019b;;;AC)S:(ML;;NX;;;ME)"))?;
    (0..MOST).map(|n| pipe::make(name, access, MOST as u32, n == 0)).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Caller {
    process: u32,
    sandboxed: bool,
}

impl Caller {
    fn of(end: &End) -> Result<Caller> {
        let mut process = 0;
        // SAFETY: an out parameter.
        unsafe { GetNamedPipeClientProcessId(end.handle(), &mut process)? };
        let handle = who::process(process)?;
        // low integrity is as good as a sandbox; an elevated program's is not to be read
        let level = Token::of(HANDLE(handle.as_raw_handle())).and_then(|t| t.integrity());
        Ok(Caller { process, sandboxed: level.is_ok_and(|l| l < who::MEDIUM) })
    }

    fn fits(self, there: &HashMap<u32, Caller>) -> bool {
        there.values().filter(|c| c.process == self.process).count() < OF_ONE
            && (!self.sandboxed || there.values().filter(|c| c.sandboxed).count() < SANDBOXED)
    }
}

// Waits for callers on every free end at once, all told by the one event.
struct Waiting {
    event: Arc<OwnedHandle>,
    ends: Vec<Option<Wait>>,
}

struct Wait {
    end: End,
    // stays where it is until its operation is over; None: the caller was there before the wait
    operation: Option<Box<OVERLAPPED>>,
}

impl Waiting {
    fn new() -> Result<Waiting> {
        // SAFETY: an unnamed event that resets itself, owned from here.
        let event = unsafe { OwnedHandle::from_raw_handle(CreateEventW(None, false, false, PCWSTR::null())?.0) };
        Ok(Waiting { event: Arc::new(event), ends: Vec::new() })
    }

    fn add(&mut self, end: End) {
        let hold = HANDLE(self.event.as_raw_handle());
        let mut operation = Box::new(OVERLAPPED { hEvent: hold, ..Default::default() });
        // SAFETY: the OVERLAPPED stays with the end until its operation is over (`called`).
        let connected = unsafe { ConnectNamedPipe(end.handle(), Some(&mut *operation)) };
        // any other outcome is a caller, or none, which the first read tells
        let waits = connected.is_err_and(|e| e.code() == ERROR_IO_PENDING.to_hresult());
        let wait = Wait { end, operation: waits.then_some(operation) };
        match self.ends.iter_mut().find(|w| w.is_none()) {
            Some(place) => *place = Some(wait),
            None => self.ends.push(Some(wait)),
        }
    }

    // the ends a caller has come to
    fn called(&mut self) -> Vec<End> {
        let over = |w: &mut Wait| {
            let mut moved = 0;
            w.operation.as_ref().is_none_or(|o| {
                // SAFETY: the operation's own structure and end.
                let ended = unsafe { GetOverlappedResult(w.end.handle(), &**o, &mut moved, false) };
                !ended.is_err_and(|e| e.code() == ERROR_IO_INCOMPLETE.to_hresult())
            })
        };
        self.ends.iter_mut().filter_map(|w| Some(w.take_if(over)?.end)).collect()
    }
}

/// Serves the callers of `ends`, each on a thread of its own.
pub fn listen(ends: Vec<End>, to_engine: &Sender<Heard>) -> ! {
    let Ok(mut waiting) = Waiting::new() else { std::process::exit(1) };
    ends.into_iter().for_each(|end| waiting.add(end));
    let (back, returned) = channel();
    let mut there = HashMap::new();
    let mut connection = 0;
    loop {
        let (mut done, called) = (true, waiting.called());
        for end in called {
            done = false;
            connection += 1;
            let caller = Caller::of(&end).ok().filter(|c| c.fits(&there));
            let refused = match caller {
                Some(caller) => {
                    let talks = Talks {
                        connection,
                        process: caller.process,
                        to_engine: to_engine.clone(),
                        back: back.clone(),
                        event: waiting.event.clone(),
                    };
                    let refused = talks.start(end);
                    if refused.is_none() {
                        there.insert(connection, caller);
                    }
                    refused
                }
                None => Some(end),
            };
            if let Some(mut end) = refused {
                end.disconnect();
                waiting.add(end);
            }
        }
        while let Ok((connection, mut end)) = returned.try_recv() {
            done = false;
            there.remove(&connection);
            end.disconnect();
            waiting.add(end);
        }
        // a wait begun resets the event, so every one of them is looked at once more before this waits
        if done {
            // SAFETY: our own event.
            unsafe { WaitForSingleObject(HANDLE(waiting.event.as_raw_handle()), INFINITE) };
        }
    }
}

struct Talks {
    connection: u32,
    process: u32,
    to_engine: Sender<Heard>,
    back: Sender<(u32, End)>,
    event: Arc<OwnedHandle>,
}

impl Talks {
    // the end again where there is no thread for it
    fn start(self, end: End) -> Option<End> {
        let (give, given) = channel::<End>();
        let thread = std::thread::Builder::new().stack_size(STACK).spawn(move || {
            let Ok(mut end) = given.recv() else { return };
            talk(&mut end, self.connection, self.process, &self.to_engine);
            let _ = self.to_engine.send(Heard::Gone(self.connection));
            let _ = self.back.send((self.connection, end));
            // SAFETY: the listener's own event, held here.
            let _ = unsafe { SetEvent(HANDLE(self.event.as_raw_handle())) };
        });
        match thread {
            Ok(_) => give.send(end).err().map(|e| e.0),
            Err(_) => Some(end),
        }
    }
}

// Each message is dealt with before the next is read, answered or not, so a caller has no more than one waiting.
fn talk(end: &mut End, connection: u32, process: u32, to_engine: &Sender<Heard>) -> Option<()> {
    let until = now_ms() + GREETING_MS;
    let mut greeted = false;
    loop {
        let wait = if greeted { FOREVER } else { until.checked_sub(now_ms())? };
        let envelope = Envelope::read(&end.receive(wait)?)?;
        if matches!(envelope.request, Request::Hello { .. }) == greeted {
            return None;
        }
        let (reply, answered) = channel();
        to_engine.send(Heard::Said { connection, process, envelope, reply }).ok()?;
        if let Ok(reply) = answered.recv() {
            greeted = true;
            end.send(&reply.frame(), ANSWER_MS)?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::Receiver;
    use std::time::{Duration, Instant};
    use youmo_wire::message::{Answer, Key, Reply};

    // an engine that answers what is to be answered after `slow`, and counts what it is told
    fn engine(name: &str, slow: Duration) -> Receiver<u64> {
        let ends = ends(name).unwrap();
        let (to_engine, heard) = channel();
        let (count, counted) = channel();
        std::thread::spawn(move || listen(ends, &to_engine));
        std::thread::spawn(move || {
            while let Ok(said) = heard.recv() {
                let Heard::Said { envelope, reply, .. } = said else { continue };
                std::thread::sleep(slow);
                let _ = count.send(envelope.seq);
                if envelope.request.answered() {
                    let _ = reply.send(Reply { seq: envelope.seq, engine_us: 0, answer: Answer::Would(true) });
                }
            }
        });
        counted
    }

    fn say(end: &mut End, seq: u64, request: Request) -> Option<()> {
        end.send(&Envelope { seq, expires_ms: u64::MAX, request }.frame(), 1_000)
    }

    fn hello() -> Request {
        Request::Hello { proto: 1, client: 7, version: String::new() }
    }

    fn seen() -> Request {
        Request::Seen { context: 1, key: Key::default() }
    }

    fn greet(name: &str) -> Option<End> {
        let mut end = pipe::open(name).ok()?;
        say(&mut end, 1, hello())?;
        end.receive(1_000)?;
        Some(end)
    }

    #[test]
    fn nobody_adds_an_end_and_one_process_has_no_more_than_its_share() {
        let name = r"\\.\pipe\youmo-test-share";
        let _counted = engine(name, Duration::ZERO);
        let access = descriptor("D:(A;;GA;;;WD)").unwrap();
        assert!(pipe::make(name, access, MOST as u32, false).is_err());
        let mut held: Vec<End> = (0..OF_ONE).map(|_| greet(name).expect("within its share")).collect();
        assert!(greet(name).is_none());
        held.truncate(OF_ONE / 2);
        let again = (0..100).find_map(|_| {
            std::thread::sleep(Duration::from_millis(10));
            greet(name)
        });
        assert!(again.is_some(), "an end given back is used again");
        assert!(pipe::make(name, access, MOST as u32, false).is_err(), "none was ever closed");
    }

    #[test]
    fn a_caller_waits_until_what_it_said_was_dealt_with() {
        let name = r"\\.\pipe\youmo-test-wait";
        let counted = engine(name, Duration::from_millis(20));
        let mut end = greet(name).unwrap();
        let start = Instant::now();
        let mut said = 0;
        while start.elapsed() < Duration::from_millis(500) {
            if end.send(&Envelope { seq: 2 + said, expires_ms: u64::MAX, request: seen() }.frame(), 50).is_none() {
                break;
            }
            said += 1;
        }
        let handled = counted.try_iter().count();
        assert!(handled <= 60, "{handled}");
        // the rest is in the pipe's own buffer, and no more
        assert!(said * 40 < 64 << 10, "{said} taken in half a second");
    }

    #[test]
    fn a_caller_that_does_not_greet_is_let_go() {
        let name = r"\\.\pipe\youmo-test-greet";
        let _counted = engine(name, Duration::ZERO);
        let mut end = pipe::open(name).unwrap();
        say(&mut end, 1, seen()).unwrap();
        assert!(end.receive(1_000).is_none(), "said something else first");
        let mut silent = pipe::open(name).unwrap();
        let start = Instant::now();
        assert!(silent.receive(GREETING_MS * 2).is_none());
        assert!(start.elapsed() < Duration::from_millis(GREETING_MS + 1_000), "{:?}", start.elapsed());
        let mut twice = greet(name).unwrap();
        say(&mut twice, 2, hello()).unwrap();
        assert!(twice.receive(1_000).is_none());
    }
}
