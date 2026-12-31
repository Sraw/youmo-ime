//! The process that listens, started with the first talk and again where it is gone. Threads of its own start it, read it
//! and watch it, so neither a key waits for it nor does its end wait for a key: one that hangs may have the microphone
//! open.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;
use youmo_desk_voice::ask::{Ask, answer};
use youmo_desk_voice::guard::ASKED_MS;
use youmo_desk_voice::line::{Order, Said};

use super::{Heard, Listener, Speech};

/// For the thread that writes to the process, as one that does not read holds it up.
enum Line {
    Order(Order),
    // to the child of that number
    Answer(u32, String),
}

struct Asked {
    of: u32,
    id: u64,
    ask: Ask,
}

const LOOK: Duration = Duration::from_millis(50);
const LINE_MOST: u64 = 1 << 18;
// a talk's words are in it whatever they are: JSON has a character in 6 bytes at most
const _: () = assert!(LINE_MOST > 7 * super::MOST as u64);
const FAILED: &str = "语音识别出错";

/// How long the process may take before it is ended.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// To answer an asking, and to close the microphone where it is to.
    pub hangs: Duration,
    /// From the lift to the last words.
    pub finish: Duration,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits { hangs: Duration::from_secs(3), finish: Duration::from_secs(15) }
    }
}

#[derive(Default)]
struct State {
    child: Option<Child>,
    // of the children, so that the end of one before is not taken for this one's
    started: u32,
    // the talk whose words are wanted, and the last one there was
    talk: Option<u32>,
    last: u32,
    said: Vec<(u32, Said)>,
    // the child has the order to begin: what is asked of it before waits for the start
    begun: bool,
    // when it is ended but for its answer, its microphone's closing, and its last words
    answer_by: Option<Instant>,
    shut_by: Option<Instant>,
    finish_by: Option<Instant>,
    dropped: bool,
}

impl State {
    fn order(&mut self, order: Order, limits: Limits) {
        let now = Instant::now();
        let hangs = now + limits.hangs;
        match order {
            Order::Begin(talk, _) => {
                (self.talk, self.last, self.begun) = (Some(talk), talk, false);
                (self.answer_by, self.shut_by, self.finish_by) = (None, None, None);
            }
            // over, it answers no more
            Order::Asked if self.begun && self.talk.is_some() => {
                self.answer_by.get_or_insert(hangs);
                // it closes by itself where nobody asks again
                if self.shut_by.is_some() && self.finish_by.is_none() {
                    self.shut_by = Some(hangs + Duration::from_millis(ASKED_MS));
                }
            }
            Order::Asked => {}
            Order::Lift => {
                self.shut_by = self.shut_by.map(|by| by.min(hangs));
                self.finish_by.get_or_insert(now + limits.finish);
            }
            Order::Stop => {
                self.talk = None;
                (self.answer_by, self.finish_by) = (None, None);
                self.shut_by = self.shut_by.map(|by| by.min(hangs));
            }
        }
    }

    fn writes(&mut self, talk: u32) {
        self.begun |= self.last == talk;
    }

    fn hears(&mut self, talk: u32, said: Said, limits: Limits) {
        if talk != self.last {
            return;
        }
        match said {
            Said::Here => self.answer_by = None,
            Said::Mic(false) => {
                self.shut_by = None;
                if self.talk.is_some() {
                    self.finish_by.get_or_insert(Instant::now() + limits.finish);
                }
            }
            Said::Over(_) => (self.answer_by, self.shut_by, self.finish_by) = (None, None, None),
            _ => {}
        }
        if self.talk == Some(talk) {
            if matches!(said, Said::Over(_)) {
                self.talk = None;
            }
            self.said.push((talk, said));
        }
    }

    fn late(&self) -> bool {
        let now = Instant::now();
        [self.answer_by, self.shut_by, self.finish_by].into_iter().flatten().any(|by| by <= now)
    }

    fn watched(&self) -> bool {
        self.answer_by.is_some() || self.shut_by.is_some() || self.finish_by.is_some()
    }

    // the process ends, and the talk with it
    fn fail(&mut self) {
        (self.answer_by, self.shut_by, self.finish_by) = (None, None, None);
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            // one stuck in a driver may take its time
            std::thread::spawn(move || child.wait());
        }
        if let Some(talk) = self.talk.take() {
            self.said.push((talk, Said::Over(FAILED.into())));
        }
    }
}

#[derive(Default)]
struct Shared(Mutex<State>, Condvar);

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct Process {
    shared: Arc<Shared>,
    limits: Limits,
    to: Sender<Line>,
    asked: Receiver<Asked>,
}

impl Process {
    pub fn new(listener: Listener, limits: Limits) -> Process {
        let shared = Arc::new(Shared::default());
        let (to, lines) = channel();
        let (asks, asked) = channel();
        let (writes, watches) = (shared.clone(), shared.clone());
        std::thread::spawn(move || write(&listener, limits, &writes, &lines, &asks));
        std::thread::spawn(move || watch(&watches));
        Process { shared, limits, to, asked }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let mut state = self.shared.state();
        state.dropped = true;
        state.fail();
        self.shared.1.notify_all();
    }
}

impl Speech for Process {
    fn order(&mut self, order: Order, _: u64) {
        self.shared.state().order(order, self.limits);
        self.shared.1.notify_all();
        let _ = self.to.send(Line::Order(order));
    }

    fn said(&mut self, _: u64) -> Vec<(u32, Said)> {
        std::mem::take(&mut self.shared.state().said)
    }

    fn answer(&mut self, with: &mut dyn FnMut(&Ask) -> Value) {
        for Asked { of, id, ask } in self.asked.try_iter() {
            let _ = self.to.send(Line::Answer(of, answer(id, &with(&ask))));
        }
    }
}

fn watch(shared: &Shared) {
    let mut state = shared.state();
    while !state.dropped {
        if state.late() {
            state.fail();
        }
        state = if state.watched() {
            shared.1.wait_timeout(state, LOOK).unwrap_or_else(PoisonError::into_inner).0
        } else {
            shared.1.wait(state).unwrap_or_else(PoisonError::into_inner)
        };
    }
}

fn write(listener: &Listener, limits: Limits, shared: &Arc<Shared>, lines: &Receiver<Line>, asks: &Sender<Asked>) {
    let mut to: Option<(u32, ChildStdin)> = None;
    for line in lines {
        let order = match line {
            Line::Order(order) => order,
            Line::Answer(of, answer) => {
                let there = {
                    let state = shared.state();
                    state.child.is_some() && state.started == of
                };
                if let Some((_, to)) = to.as_mut().filter(|(to, _)| there && *to == of) {
                    let _ = send(to, &answer);
                }
                continue;
            }
        };
        let Order::Begin(talk, _) = order else {
            if let Some((_, to)) = &mut to {
                let _ = send(to, &order.line());
            }
            continue;
        };
        {
            let state = shared.state();
            to = to.filter(|(of, _)| state.child.is_some() && *of == state.started);
        }
        // from here on it may have the microphone open
        let begins = |state: &mut State| {
            if state.last == talk {
                let most =
                    limits.hangs + if state.talk.is_some() { Duration::from_millis(ASKED_MS) } else { Duration::ZERO };
                state.shut_by = Some(Instant::now() + most);
            }
            shared.1.notify_all();
        };
        // it ends by itself some time after a talk
        let written = to.as_mut().is_some_and(|(_, to)| {
            begins(&mut shared.state());
            send(to, &order.line())
        });
        if written {
            shared.state().writes(talk);
            continue;
        }
        to = start(listener, limits, shared, asks);
        let written = to.as_mut().is_some_and(|(_, to)| {
            begins(&mut shared.state());
            send(to, &order.line())
        });
        let mut state = shared.state();
        if written {
            state.writes(talk);
        } else if state.last == talk {
            state.fail();
        }
    }
}

/// The program run once with nothing to do, which it says and ends; back once it is gone, for a thread of its own. A system
/// looks through one that never ran before it lets it start, Windows for seconds, and a talk hears nothing till then.
pub fn run_once(listener: &Listener, most: Duration) {
    let mut command = Command::new(&listener.program);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // no window, and behind what the user does
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000 | 0x4000);
    let Ok(mut child) = command.spawn() else { return };
    (listener.runs)(&child);
    let until = Instant::now() + most;
    while matches!(child.try_wait(), Ok(None)) {
        if Instant::now() >= until {
            let _ = child.kill();
            let _ = child.wait();
            return;
        }
        std::thread::sleep(LOOK);
    }
}

fn send(to: &mut ChildStdin, line: &str) -> bool {
    writeln!(to, "{line}").and_then(|()| to.flush()).is_ok()
}

fn start(listener: &Listener, limits: Limits, shared: &Arc<Shared>, asks: &Sender<Asked>) -> Option<(u32, ChildStdin)> {
    let mut command = Command::new(&listener.program);
    command.args(&listener.args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
    let mut child = command.spawn().ok()?;
    (listener.runs)(&child);
    let (to, from) = (child.stdin.take()?, child.stdout.take()?);
    let mut state = shared.state();
    state.child = Some(child);
    state.started += 1;
    let of = state.started;
    if state.dropped {
        state.fail();
    }
    let (reads, asks, wakes) = (shared.clone(), asks.clone(), listener.wakes.clone());
    std::thread::spawn(move || read(from, of, limits, &reads, &asks, &wakes));
    Some((of, to))
}

fn read(from: ChildStdout, of: u32, limits: Limits, shared: &Shared, asks: &Sender<Asked>, wakes: &Sender<Heard>) {
    let mut from = BufReader::new(from);
    let mut line = Vec::new();
    loop {
        line.clear();
        let _ = from.by_ref().take(LINE_MOST).read_until(b'\n', &mut line);
        // cut short, it is no JSON
        let line = str::from_utf8(&line).unwrap_or_default();
        if let Some((id, ask)) = Ask::read(line) {
            let _ = asks.send(Asked { of, id, ask });
            let _ = wakes.send(Heard::Voice);
            continue;
        }
        let Some((talk, said)) = Said::read(line) else { break };
        let mut state = shared.state();
        if state.started != of {
            return;
        }
        state.hears(talk, said, limits);
        shared.1.notify_all();
    }
    let mut state = shared.state();
    // the order to begin another talk may be on its way, and finds it gone by itself
    if state.started == of && state.child.is_some() {
        let begun = state.begun;
        let talk = if begun { None } else { state.talk.take() };
        state.fail();
        if !begun {
            state.talk = talk;
        }
    }
}
