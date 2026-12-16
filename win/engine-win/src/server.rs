//! The engine, and what its callers say to it one at a time.

use crate::front;
use crate::listen;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
use youmo_desk::{Desk, Shortcuts};
use youmo_typist::typist::Typist;
use youmo_win_common::now_ms;
use youmo_win_common::place::Place;
use youmo_wire::message::{Answer, Envelope, Reply, Request};
use youmo_zip::ZipStream;

const VERSION: &str = env!("CARGO_PKG_VERSION");

// what a page of the candidate window holds; with no word after the last one, a digit or a space typed next is itself
const OPTIONS: [(&str, &str); 2] = [("PageSize", "5"), ("Prediction", "False")];

const DICTIONARY: &str = "engine/pinyin.data";
const WARM_MOST: Duration = Duration::from_secs(2);

const ZONE_AGAIN: Duration = Duration::from_secs(60);
// between looks at whether this is still the engine told of
const SETTLE: Duration = Duration::from_secs(5);

const LOG_MOST: u64 = 4 << 20;
const NOTE_MOST: usize = 256;

pub enum Heard {
    /// By a connection, of a process. The sender is let go once it was dealt with, answered or not.
    Said {
        connection: u32,
        process: u32,
        envelope: Envelope,
        reply: Sender<Reply>,
    },
    Gone(u32),
}

/// Serves until the engine fails, the process then ending with it; returns where there is nothing to serve.
pub fn run(pack: &Path, log: Option<PathBuf>) -> i32 {
    if Place::read().is_some_and(|p| p.lives()) {
        return 0;
    }
    // told before the engine opens, so a caller finds it and waits; every pipe there can be of the name is made by then
    let Ok(place) = Place::new() else { return 1 };
    let Ok(ends) = listen::ends(&place.pipe) else { return 1 };
    if place.write().is_err() {
        return 1;
    }
    let (to_engine, heard) = channel();
    let (pack, log) = (pack.to_owned(), log.and_then(Log::open));
    let dictionary = pack.clone();
    std::thread::spawn(move || fetch(&dictionary));
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(SETTLE);
            match Place::read() {
                Some(p) if p == place => {}
                // two started together, and the other told of itself last
                Some(p) if p.lives() => std::process::exit(0),
                _ => drop(place.write()),
            }
        }
    });
    std::thread::spawn(move || {
        let served = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| serve(&pack, log, &heard)));
        // a dead process is started again; a live one with no engine would hold the pipe for nothing
        std::process::exit(i32::from(!matches!(served, Ok(Ok(())))));
    });
    listen::listen(ends, &to_engine)
}

struct Log {
    file: File,
    written: u64,
}

impl Log {
    fn open(path: PathBuf) -> Option<Log> {
        let file = File::options().create(true).append(true).open(path).ok()?;
        let written = file.metadata().ok()?.len();
        Some(Log { file, written })
    }

    // started over where it got long
    fn line(&mut self, line: &str) {
        let line = format!("{} {line}\n", now_ms());
        if self.written + line.len() as u64 > LOG_MOST && self.file.set_len(0).is_ok() {
            self.written = 0;
        }
        if self.written + line.len() as u64 <= LOG_MOST && self.file.write_all(line.as_bytes()).is_ok() {
            self.written += line.len() as u64;
        }
    }
}

fn serve(pack: &Path, mut log: Option<Log>, heard: &Receiver<Heard>) -> Result<(), String> {
    let notes = log.is_some();
    let mut note = |line: String| {
        if let Some(log) = &mut log {
            log.line(&line);
        }
    };
    let start = Instant::now();
    // in memory alone, as nothing typed is learned yet
    let opened =
        Typist::open(pack, None, offset_ms(), Duration::ZERO).map_err(|e| format!("{e:?}")).and_then(|mut t| {
            let options = OPTIONS.map(|(k, v)| (k.to_owned(), v.to_owned()));
            t.set_options("LOW", &options)?;
            warm(&mut t)?;
            Desk::new(t, VERSION, notes, Shortcuts::Shift)
        });
    let mut desk = opened.inspect_err(|e| note(format!("not opened: {e}")))?;
    note(format!("opened in {} ms", start.elapsed().as_millis()));
    let mut zone = Instant::now();
    let mut processes = HashMap::new();
    while let Ok(said) = heard.recv() {
        let (connection, process, envelope, reply) = match said {
            Heard::Said { connection, process, envelope, reply } => (connection, process, envelope, reply),
            Heard::Gone(connection) => {
                desk.gone(connection);
                processes.remove(&connection);
                continue;
            }
        };
        if let Request::Note(text) = &envelope.request {
            if desk.knows(connection) && text.len() <= NOTE_MOST {
                note(format!("{connection} {}", text.escape_debug()));
            }
            continue;
        }
        if zone.elapsed() > ZONE_AGAIN {
            zone = Instant::now();
            desk.set_offset(offset_ms());
        }
        processes.insert(connection, process);
        let front = OnceCell::new();
        let in_front = |c: u32| processes.get(&c).is_some_and(|p| front.get_or_init(front::processes).contains(p));
        let start = Instant::now();
        let answer = desk.hear(connection, &envelope, now_ms(), in_front);
        let engine_us = u32::try_from(start.elapsed().as_micros()).unwrap_or(u32::MAX);
        if let Some(answer) = answer {
            let hello = matches!(answer, Answer::Welcome { .. });
            let _ = reply.send(Reply { seq: envelope.seq, engine_us, answer });
            if hello {
                note(format!("{connection} hello"));
            }
        }
    }
    desk.close();
    Ok(())
}

// After the machine starts the dictionary is still on the disk, and a key would wait for each part it needs, some longer
// than its program waits for them. Read once here, the engine's mapping finds it in memory.
fn fetch(pack: &Path) -> Option<()> {
    let mut zip = ZipStream::new(File::open(pack).ok()?);
    while zip.next_entry().ok()??.name != DICTIONARY {}
    let mut buffer = vec![0; 1 << 20];
    while zip.read(&mut buffer).ok()? > 0 {}
    Some(())
}

// Each letter typed to nobody, for what the engine makes on first use.
fn warm(typist: &mut Typist) -> Result<(), String> {
    let start = Instant::now();
    for letter in b'a'..=b'z' {
        typist.hardware_key(letter.into(), 0, false, false)?;
        typist.reset()?;
        if start.elapsed() > WARM_MOST {
            break;
        }
    }
    Ok(())
}

fn offset_ms() -> i32 {
    let mut zone = TIME_ZONE_INFORMATION::default();
    // SAFETY: an out parameter; 2 is daylight time.
    let daylight = unsafe { GetTimeZoneInformation(&mut zone) } == 2;
    -(zone.Bias + if daylight { zone.DaylightBias } else { zone.StandardBias }) * 60_000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_starts_over_before_it_gets_too_long() {
        let path = std::env::temp_dir().join(format!("youmo-log-{}", std::process::id()));
        let mut log = Log::open(path.clone()).unwrap();
        let line = "x".repeat(1 << 20);
        (0..9).for_each(|_| log.line(&line));
        let length = path.metadata().unwrap().len();
        assert!(length <= LOG_MOST && length > 1 << 20, "{length}");
        drop(log);
        let _ = std::fs::remove_file(path);
    }
}
