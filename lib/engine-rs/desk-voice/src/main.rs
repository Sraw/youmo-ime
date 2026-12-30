// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `youmo-voice --fake`: made-up words until the real ones are in. No other way to run yet: it opens no microphone.

use std::io::{BufRead, Write};
use std::process::ExitCode;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, SystemTime};
use youmo_desk_voice::fake::Fake;
use youmo_desk_voice::guard::{Close, Guard};
use youmo_desk_voice::line::{Order, Said};

const LOOK: Duration = Duration::from_millis(20);
/// The models are given up this long after the last talk, and the process with them, as only that gives all the memory
/// back.
const KEEP: Duration = Duration::from_secs(120);

struct Talk {
    number: u32,
    fake: Fake,
    // while the microphone is open
    guard: Option<Guard>,
    // told at its end
    notice: &'static str,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let keep = args.iter().find_map(|a| a.strip_prefix("--keep-ms=")?.parse().ok()).map_or(KEEP, Duration::from_millis);
    if !args.iter().any(|a| a == "--fake") {
        eprintln!("youmo-voice: only --fake for now");
        return ExitCode::from(2);
    }
    let (to, orders) = mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if to.send(Order::read(&line)).is_err() {
                break;
            }
        }
        // the engine is gone: `to` with it ends the process below, the microphone with that
    });
    run(&orders, keep);
    ExitCode::SUCCESS
}

// goes on while the computer sleeps, as an Instant need not; set back, it closes no microphone late by more than that
fn now_ms() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn run(orders: &mpsc::Receiver<Option<Order>>, keep: Duration) {
    let mut talk: Option<Talk> = None;
    loop {
        let order = match orders.recv_timeout(if talk.is_some() { LOOK } else { keep }) {
            Ok(order) => order,
            Err(RecvTimeoutError::Timeout) if talk.is_some() => None,
            Err(_) => return,
        };
        let now = now_ms();
        if let Some(Order::Begin(number)) = order {
            talk = Some(Talk { number, fake: Fake::new(now), guard: Some(Guard::new(now)), notice: "" });
            if !tell(number, &Said::Mic(true)) || !tell(number, &Said::Status("准备中…".into())) {
                return;
            }
        }
        let Some(t) = &mut talk else { continue };
        let mut lifts = false;
        match order {
            Some(Order::Asked) => {
                t.guard.iter_mut().for_each(|g| g.asked(now));
                if !tell(t.number, &Said::Here) {
                    return;
                }
            }
            Some(Order::Typed) => t.fake.typed(),
            Some(Order::Lift) => lifts = true,
            Some(Order::Stop) => {
                if t.guard.is_some() && !tell(t.number, &Said::Mic(false)) {
                    return;
                }
                talk = None;
                continue;
            }
            Some(Order::Begin(_)) | None => {}
        }
        let mut why = None;
        if let Some(guard) = &mut t.guard {
            why = guard.look(now);
            lifts |= why.is_some();
        }
        if lifts && t.guard.take().is_some() {
            t.fake.lift(now);
            if !tell(t.number, &Said::Mic(false)) || !tell(t.number, &Said::Status("识别中…".into())) {
                return;
            }
            if why == Some(Close::Long) {
                t.notice = "说了 10 分钟，先停下";
            }
        }
        let mut over = false;
        for said in t.fake.said(now) {
            if let (Said::Tail(_), Some(guard)) = (&said, &mut t.guard) {
                guard.heard(now);
            }
            let ends = matches!(&said, Said::Over(_));
            over |= ends;
            let said = if ends && !t.notice.is_empty() { Said::Over(t.notice.into()) } else { said };
            if !tell(t.number, &said) {
                return;
            }
        }
        if over {
            talk = None;
        }
    }
}

// false: the engine reads no more
fn tell(talk: u32, said: &Said) -> bool {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{}", said.line(talk)).and_then(|()| out.flush()).is_ok()
}
