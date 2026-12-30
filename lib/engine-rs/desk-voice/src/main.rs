// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `youmo-voice --fake`: made-up words until the real ones are in. No other way to run yet: it opens no microphone.
//!
//! What closes the microphone is in no thread that recognizes: the orders are read in one, the clock is looked at in
//! another, and each closes it by itself, however long the recognizer takes.

use std::io::{BufRead, Write};
use std::process::ExitCode;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};
use youmo_desk_voice::fake::Fake;
use youmo_desk_voice::guard::{Close, Guard, Limits};
use youmo_desk_voice::line::{Order, Said};

const LOOK: Duration = Duration::from_millis(20);
/// The models are given up this long after the last talk, and the process with them, as only that gives all the memory
/// back.
const KEEP: Duration = Duration::from_secs(120);

/// The microphone, open for a talk or not.
#[derive(Clone)]
struct Mic {
    // the talk it may be opened for, and when that was last asked after
    open: Arc<Mutex<Option<Open>>>,
    limits: Limits,
    to: Sender<Heard>,
}

struct Open {
    talk: u32,
    guard: Guard,
}

enum Heard {
    Order(Order),
    Closed(u32, Option<Close>),
}

impl Mic {
    fn state(&self) -> MutexGuard<'_, Option<Open>> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn open(&self, talk: u32) {
        *self.state() = Some(Open { talk, guard: Guard::new(now_ms(), self.limits) });
        tell(talk, &Said::Mic(true));
    }

    // `why`: by itself, for that
    fn close(&self, why: Option<Close>) {
        // out of the lock before a word is written, which waits where nobody reads
        let Some(Open { talk, .. }) = self.state().take() else { return };
        let _ = self.to.send(Heard::Closed(talk, why));
        tell(talk, &Said::Mic(false));
    }

    fn asked(&self) {
        self.state().iter_mut().for_each(|o| o.guard.asked(now_ms()));
    }

    fn heard(&self) {
        self.state().iter_mut().for_each(|o| o.guard.heard(now_ms()));
    }

    fn watch(&self) {
        loop {
            std::thread::sleep(LOOK);
            let why = self.state().as_mut().and_then(|o| o.guard.look(now_ms()));
            if why.is_some() {
                self.close(why);
            }
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ms = |name: &str| args.iter().find_map(|a| a.strip_prefix(name)?.parse().ok());
    if !args.iter().any(|a| a == "--fake") {
        eprintln!("youmo-voice: only --fake for now");
        return ExitCode::from(2);
    }
    let usual = Limits::default();
    let limits = Limits {
        quiet: ms("--quiet-ms=").unwrap_or(usual.quiet),
        longest: ms("--longest-ms=").unwrap_or(usual.longest),
    };
    let (to, heard) = mpsc::channel();
    let mic = Mic { open: Arc::default(), limits, to: to.clone() };
    let (watches, reads) = (mic.clone(), mic.clone());
    std::thread::spawn(move || watches.watch());
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Some(order) = line.ok().map(|l| Order::read(&l)) else { break };
            let Some(order) = order else { continue };
            match order {
                Order::Begin(talk) => {
                    reads.close(None);
                    reads.open(talk);
                }
                Order::Asked => reads.asked(),
                Order::Lift | Order::Stop => reads.close(None),
            }
            let _ = to.send(Heard::Order(order));
        }
        // the engine is gone, and the microphone with this process, whatever the rest of it does
        std::process::exit(0);
    });
    let keep = ms("--keep-ms=").map_or(KEEP, Duration::from_millis);
    run(&mic, &heard, keep, args.iter().any(|a| a == "--stuck"));
    ExitCode::SUCCESS
}

// goes on while the computer sleeps, as an Instant need not
fn now_ms() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

struct Talk {
    number: u32,
    fake: Fake,
    // told at its end
    notice: &'static str,
}

// `stuck`: hangs as soon as something was said, for the tests of what ends it then
fn run(mic: &Mic, heard: &mpsc::Receiver<Heard>, keep: Duration, stuck: bool) {
    let mut talk: Option<Talk> = None;
    loop {
        let next = match heard.recv_timeout(if talk.is_some() { LOOK } else { keep }) {
            Ok(next) => Some(next),
            Err(RecvTimeoutError::Timeout) if talk.is_some() => None,
            Err(_) => return,
        };
        let now = now_ms();
        if let Some(Heard::Order(Order::Begin(number))) = next {
            talk = Some(Talk { number, fake: Fake::new(now), notice: "" });
            tell(number, &Said::Status("准备中…".into()));
        }
        let Some(t) = &mut talk else { continue };
        match next {
            // by the thread that recognizes: the engine is to know that it goes on
            Some(Heard::Order(Order::Asked)) => tell(t.number, &Said::Here),
            Some(Heard::Order(Order::Stop)) => {
                talk = None;
                continue;
            }
            Some(Heard::Closed(number, why)) if number == t.number => {
                t.fake.lift(now);
                tell(t.number, &Said::Status("识别中…".into()));
                if why == Some(Close::Long) {
                    t.notice = "说了 10 分钟，先停下";
                }
            }
            _ => {}
        }
        let mut over = false;
        for said in t.fake.said(now) {
            if matches!(said, Said::Tail(_)) {
                mic.heard();
            }
            let ends = matches!(&said, Said::Over(_));
            over |= ends;
            let words = matches!(&said, Said::Tail(_));
            let said = if ends && !t.notice.is_empty() { Said::Over(t.notice.into()) } else { said };
            tell(t.number, &said);
            if stuck && words {
                loop {
                    std::thread::park();
                }
            }
        }
        if over {
            talk = None;
        }
    }
}

fn tell(talk: u32, said: &Said) {
    let mut out = std::io::stdout().lock();
    if writeln!(out, "{}", said.line(talk)).and_then(|()| out.flush()).is_err() {
        // the engine reads no more
        std::process::exit(0);
    }
}
