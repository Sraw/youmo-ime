//! The typing pipes, one of them closed to what is in a sandbox; what is of low integrity can open neither. All the
//! connections there can be are made at once and used again, none ever closed: a program that makes another of the same
//! name would be given some of the callers.

use crate::{front, manage};
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use windows::Win32::Foundation::{ERROR_IO_INCOMPLETE, ERROR_IO_PENDING, HANDLE};
use windows::Win32::System::IO::{GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{ConnectNamedPipe, DisconnectNamedPipe, GetNamedPipeClientProcessId};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject};
use windows::core::{PCWSTR, Result};
use youmo_desk::run::Heard;
use youmo_desk::talk;
use youmo_win_common::pipe::{self, End};
use youmo_win_common::who::{self, Token};
use youmo_win_common::{descriptor, now_ms};

// The most a pipe can have: each thread of a program that takes text has one.
const MOST: usize = 254;
// Of them, all that are talked over at once, one process's, and all the sandboxed programs' together. Past any of these the
// one that said nothing for longest makes room, so that callers who only hold on keep nobody out.
const LIMITS: Limits = Limits { all: MOST - 8, of_one: 64, sandboxed: 160 };

const STACK: usize = 256 << 10;

/// Every end of the pipe `name`; fails where another program has any.
pub fn ends(name: &str) -> Result<Vec<End>> {
    let user = Token::own()?.user()?;
    // Programs in an app container may read and write. The owner has no more than the list says (OW), or any process of
    // the user's could change the list. The label lets a caller tell this pipe from one a low process made,
    // and keeps programs of low integrity out, whatever its policy: they write to nothing labelled above them.
    let access =
        descriptor(&format!("O:{user}G:{user}D:(A;;RC;;;OW)(A;;0x12019f;;;{user})(A;;0x12019b;;;AC)S:(ML;;NX;;;ME)"))?;
    (0..MOST).map(|n| pipe::make(name, access, MOST as u32, n == 0)).collect()
}

/// Every end of the pipe `name` that only a program neither in a sandbox nor of low integrity can open: Windows itself
/// says so of its caller, whose token may not be read or may not be trusted.
pub fn vouched_ends(name: &str) -> Result<Vec<End>> {
    let access = manage::no_sandboxed()?;
    (0..MOST).map(|n| pipe::make(name, access, MOST as u32, n == 0)).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Caller {
    process: u32,
    sandboxed: bool,
    // Nor is it known to be an ordinary program: one may keep its token from being read, as one raised above it does. Both type
    // only in front, where the user types.
    unsure: bool,
}

impl Caller {
    fn of(end: &End) -> Result<Caller> {
        let mut process = 0;
        // SAFETY: an out parameter.
        unsafe { GetNamedPipeClientProcessId(end.handle(), &mut process)? };
        let handle = who::process(process)?;
        // low integrity is as good as a sandbox; that of a program raised above this one is not to be read
        let level = Token::of(HANDLE(handle.as_raw_handle())).and_then(|t| t.integrity());
        let unsure = level.as_ref().map_or(true, |l| *l < who::MEDIUM);
        Ok(Caller { process, sandboxed: level.is_ok_and(|l| l < who::MEDIUM), unsure })
    }
}

#[derive(Clone, Copy)]
struct Limits {
    all: usize,
    of_one: usize,
    sandboxed: usize,
}

impl Limits {
    /// Who makes room for `new` among those `there`; None: there is room already. Err: nobody can, all of them being of
    /// programs the user is in.
    fn room(
        self,
        new: Caller,
        there: &HashMap<u32, There>,
        in_front: impl Fn(u32) -> bool,
    ) -> std::result::Result<Option<u32>, ()> {
        let limits: [(usize, &dyn Fn(Caller) -> bool); 3] = [
            (self.of_one, &|c| c.process == new.process),
            (self.sandboxed, &|c| c.sandboxed && new.sandboxed),
            (self.all, &|_| true),
        ];
        let full = |(most, counts): &&(usize, &dyn Fn(Caller) -> bool)| {
            there.values().filter(|t| !t.let_go && counts(t.caller)).count() >= *most
        };
        let Some((_, counts)) = limits.iter().find(full) else { return Ok(None) };
        let idle = there.iter().filter(|(_, t)| !t.let_go && counts(t.caller) && !in_front(t.caller.process));
        idle.min_by_key(|(_, t)| t.heard.load(Ordering::Relaxed)).map(|(&c, _)| Some(c)).ok_or(())
    }
}

// a caller's connection, while a thread talks to it
struct There {
    caller: Caller,
    // an end's handle, good for as long as this process lives
    end: isize,
    // when it last said something
    heard: Arc<AtomicU64>,
    let_go: bool,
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

/// Serves the callers of `ends` and of `vouched` ([vouched_ends]), each on a thread of its own.
pub fn listen(ends: Vec<End>, vouched: Vec<End>, to_engine: &Sender<Heard>) -> ! {
    let Ok(mut waiting) = Waiting::new() else { std::process::exit(1) };
    // none is ever closed, so a handle is always the same end's
    let closed: HashSet<isize> = vouched.iter().map(|end| end.handle().0 as isize).collect();
    ends.into_iter().chain(vouched).for_each(|end| waiting.add(end));
    let (back, returned) = channel();
    let mut there = HashMap::new();
    let mut connection = 0;
    loop {
        let (mut done, called) = (true, waiting.called());
        for end in called {
            done = false;
            connection += 1;
            let caller = Caller::of(&end).ok().filter(|c| make_room(*c, &mut there));
            let refused = match caller {
                Some(caller) => {
                    let (handle, heard) = (end.handle().0 as isize, Arc::new(AtomicU64::new(now_ms())));
                    let talks = Talks {
                        connection,
                        process: caller.process,
                        sandboxed: caller.unsure,
                        vouched: closed.contains(&handle),
                        heard: heard.clone(),
                        to_engine: to_engine.clone(),
                        back: back.clone(),
                        event: waiting.event.clone(),
                    };
                    let refused = talks.start(end);
                    if refused.is_none() {
                        there.insert(connection, There { caller, end: handle, heard, let_go: false });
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

// False: there is no room for `new`.
fn make_room(new: Caller, there: &mut HashMap<u32, There>) -> bool {
    let front = OnceCell::new();
    let in_front = |p: u32| front.get_or_init(front::processes).contains(&p);
    let Ok(goes) = LIMITS.room(new, there, in_front) else { return false };
    if let Some(t) = goes.and_then(|c| there.get_mut(&c)) {
        t.let_go = true;
        // SAFETY: an end of ours, none of which is ever closed. Its thread gives it back once its read has failed.
        let _ = unsafe { DisconnectNamedPipe(HANDLE(t.end as *mut c_void)) };
    }
    true
}

struct Talks {
    connection: u32,
    process: u32,
    sandboxed: bool,
    vouched: bool,
    heard: Arc<AtomicU64>,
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
            let Talks { connection, process, sandboxed, vouched, .. } = self;
            let caller = talk::Caller { connection, process, sandboxed, vouched };
            talk::typing(&mut end, caller, &self.to_engine, now_ms, || self.heard.store(now_ms(), Ordering::Relaxed));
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::Receiver;
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND};
    use windows::Win32::Security::Authorization::ConvertStringSidToSidW;
    use windows::Win32::Security::{
        DuplicateTokenEx, GetLengthSid, SID_AND_ATTRIBUTES, SecurityImpersonation, SetTokenInformation,
        TOKEN_ALL_ACCESS, TOKEN_MANDATORY_LABEL, TokenImpersonation, TokenIntegrityLevel,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken, SetThreadToken};
    use windows::core::w;
    use youmo_desk::talk::GREETING_MS;
    use youmo_wire::link::Pipe;
    use youmo_wire::message::{Answer, Envelope, Field, Key, Reply, Request};

    // an engine that answers what is to be answered after `slow`, and counts what it is told
    fn engine(name: &str, slow: Duration) -> Receiver<u64> {
        let ends = ends(name).unwrap();
        let (to_engine, heard) = channel();
        let (count, counted) = channel();
        std::thread::spawn(move || listen(ends, Vec::new(), &to_engine));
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
    fn nobody_adds_an_end_and_past_its_share_a_process_loses_its_idlest() {
        let name = r"\\.\pipe\youmo-test-share";
        let _counted = engine(name, Duration::ZERO);
        let access = descriptor("D:(A;;GA;;;WD)").unwrap();
        assert!(pipe::make(name, access, MOST as u32, false).is_err());
        let mut held: Vec<End> = (0..LIMITS.of_one).map(|_| greet(name).expect("within its share")).collect();
        std::thread::sleep(Duration::from_millis(100));
        let talks = |end: &mut End, seq| {
            say(end, seq, Request::Focus { context: None, field: Field::default() })?;
            end.receive(1_000)
        };
        for (i, end) in held.iter_mut().enumerate().filter(|(i, _)| *i != 2) {
            assert!(talks(end, 2).is_some(), "{i}");
        }
        assert!(greet(name).is_some(), "one more is let in");
        for (i, end) in held.iter_mut().enumerate() {
            assert_eq!(talks(end, 3).is_some(), i != 2, "{i}");
        }
        drop(held);
        for _ in 0..LIMITS.of_one * 5 {
            assert!(greet(name).is_some(), "an end given back is used again");
        }
        assert!(pipe::make(name, access, MOST as u32, false).is_err(), "none was ever closed");
    }

    #[test]
    fn the_idlest_not_in_front_makes_room_and_only_once_there_is_none() {
        let one = |process, sandboxed, heard: u64, let_go| There {
            caller: Caller { process, sandboxed, unsure: sandboxed },
            end: 0,
            heard: Arc::new(heard.into()),
            let_go,
        };
        let limits = Limits { all: 4, of_one: 2, sandboxed: 2 };
        let new = |process, sandboxed| Caller { process, sandboxed, unsure: sandboxed };
        let mut there: HashMap<u32, There> =
            [(1, one(10, true, 50, false)), (2, one(11, true, 40, false)), (3, one(12, false, 1, false))].into();
        assert_eq!(limits.room(new(13, false), &there, |_| false), Ok(None));
        assert_eq!(limits.room(new(13, true), &there, |_| false), Ok(Some(2)), "a sandboxed one for a sandboxed one");
        assert_eq!(limits.room(new(13, true), &there, |p| p == 11), Ok(Some(1)));
        assert_eq!(limits.room(new(13, true), &there, |p| p != 12), Err(()));
        there.insert(4, one(12, false, 90, false));
        assert_eq!(limits.room(new(12, false), &there, |_| false), Ok(Some(3)), "its own");
        assert_eq!(limits.room(new(13, false), &there, |p| p == 12), Ok(Some(2)));
        there.insert(2, one(11, true, 40, true));
        assert_eq!(limits.room(new(13, true), &there, |_| false), Ok(None), "its place is free already");
    }

    // this thread is as one of a program of low integrity
    fn low() {
        // SAFETY: out parameters; a copy of the process's own token, lowered; a label and its size with its SID.
        unsafe {
            let (mut own, mut copy, mut sid) = Default::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_ALL_ACCESS, &mut own).unwrap();
            DuplicateTokenEx(own, TOKEN_ALL_ACCESS, None, SecurityImpersonation, TokenImpersonation, &mut copy)
                .unwrap();
            ConvertStringSidToSidW(w!("S-1-16-4096"), &mut sid).unwrap();
            let label = TOKEN_MANDATORY_LABEL { Label: SID_AND_ATTRIBUTES { Sid: sid, Attributes: 0x20 } };
            let size = size_of_val(&label) as u32 + GetLengthSid(sid);
            SetTokenInformation(copy, TokenIntegrityLevel, (&raw const label).cast(), size).unwrap();
            SetThreadToken(None, Some(copy)).unwrap();
        }
    }

    #[test]
    fn who_comes_by_the_closed_pipe_is_vouched_for_and_low_integrity_comes_by_neither() {
        let (open, closed) = (r"\\.\pipe\youmo-test-open", r"\\.\pipe\youmo-test-closed");
        let (all, vouched) = (ends(open).unwrap(), vouched_ends(closed).unwrap());
        let (to_engine, heard) = channel();
        std::thread::spawn(move || listen(all, vouched, &to_engine));
        // again and again, as an end keeps its kind
        for _ in 0..3 {
            for (name, by) in [(open, false), (closed, true)] {
                let mut end = pipe::open(name).unwrap();
                say(&mut end, 1, hello()).unwrap();
                let told = std::iter::from_fn(|| heard.recv_timeout(Duration::from_secs(5)).ok())
                    .find_map(|h| if let Heard::Said { vouched, .. } = h { Some(vouched) } else { None });
                assert_eq!(told, Some(by), "{name}");
            }
        }
        let lowered = std::thread::spawn(move || {
            low();
            let refused = |name| pipe::open(name).err().map(|e| e.code());
            // nobody has the first: refused there, a thread like this one is refused everywhere
            [r"\\.\pipe\youmo-test-nobody", open, closed].map(refused)
        });
        assert_eq!(
            lowered.join().unwrap(),
            [ERROR_FILE_NOT_FOUND, ERROR_ACCESS_DENIED, ERROR_ACCESS_DENIED].map(|e| Some(e.to_hresult()))
        );
    }

    #[test]
    fn a_caller_refused_is_let_go() {
        let name = r"\\.\pipe\youmo-test-refused";
        let ends = ends(name).unwrap();
        let (to_engine, heard) = channel();
        std::thread::spawn(move || listen(ends, Vec::new(), &to_engine));
        std::thread::spawn(move || {
            while let Ok(said) = heard.recv() {
                let Heard::Said { envelope, reply, .. } = said else { continue };
                let answer = Answer::Refused { proto: 9 };
                let _ = reply.send(Reply { seq: envelope.seq, engine_us: 0, answer });
            }
        });
        let mut end = pipe::open(name).unwrap();
        say(&mut end, 1, hello()).unwrap();
        assert!(end.receive(1_000).is_some());
        assert!(end.receive(2_000).is_none());
        assert!(say(&mut end, 2, seen()).is_none(), "nobody at the other end");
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
        assert!(start.elapsed() < Duration::from_millis(GREETING_MS + 3_000), "{:?}", start.elapsed());
        let mut twice = greet(name).unwrap();
        say(&mut twice, 2, hello()).unwrap();
        assert!(twice.receive(1_000).is_none());
    }
}
