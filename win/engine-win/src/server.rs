//! The engine, and what its callers say to it one at a time.

use crate::front;
use crate::listen;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
use windows::core::w;
use youmo_desk::home::Home;
use youmo_desk::pace::{Pace, Timing};
use youmo_desk::{Desk, Shortcuts};
use youmo_pack::built;
use youmo_win_common::now_ms;
use youmo_win_common::place::Place;
use youmo_wire::message::{Answer, Envelope, Reply, Request};
use youmo_zip::ZipStream;

const VERSION: &str = env!("CARGO_PKG_VERSION");

// the pack's files the keys need
const READ_AHEAD: [&str; 3] =
    ["engine/pinyin.data", "engine/sentence-model.safetensors", "engine/sentence-model-large.safetensors"];
const WARM_MOST: Duration = Duration::from_secs(2);

// for the learning, which an engine just told to end may still have
const LEARNING_WAIT: Duration = Duration::from_secs(3);
// between looks at the settings, and for what is waited for with no key coming
const LOOK: Duration = Duration::from_secs(1);
// without a key before the engine is opened anew, which takes longer than a key waits
const QUIET: Duration = Duration::from_secs(2);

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
pub fn run(data: &Path, log: Option<PathBuf>) -> i32 {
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
    let (data, log) = (data.to_owned(), log.and_then(Log::open));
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
        let served = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| serve(&data, log, &heard)));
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

type Note<'a> = dyn FnMut(String) + 'a;

// the engine with where it keeps things, and what is still to do for it between keys
struct Work {
    home: Home,
    desk: Desk,
    timing: Option<Timing>,
    timed: bool,
    // a pack being checked, or checked and waiting for a quiet moment
    checking: Option<Receiver<Result<PathBuf, String>>>,
    arrived: Option<PathBuf>,
    looked: Instant,
    // Windows' own colours for programs
    dark: bool,
}

impl Work {
    fn new(data: &Path, notes: bool, note: &mut Note) -> Result<Work, String> {
        let app = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_owned())).unwrap_or_default();
        let mut home = Home::new(data, &app, built::checker()).map_err(|e| format!("{}: {e}", data.display()))?;
        let ahead = home.pack()?;
        std::thread::spawn(move || fetch(&ahead));
        let typist = home.start(offset_ms(), LEARNING_WAIT)?;
        let desk = Desk::new(typist, VERSION, notes, Shortcuts::Shift)?;
        let mut work = Work {
            home,
            desk,
            timing: Some(Timing::default()),
            timed: false,
            checking: None,
            arrived: None,
            looked: Instant::now(),
            dark: system_dark(),
        };
        work.settings(note);
        work.dress();
        work.opened(note)?;
        if work.timing.is_some() {
            // reads the models from the file, longer than a key waits, but not than a greeting does
            work.time(note)?;
        }
        Ok(work)
    }

    fn opened(&mut self, note: &mut Note) -> Result<(), String> {
        let typist = self.desk.typist();
        typist.take_logs().into_iter().for_each(&mut *note);
        if !typist.keeps() {
            note("what is learned is not kept: the learning is another process's, or cannot be written".into());
        }
        if let Err(e) = self.home.guide(&self.desk.all_methods()) {
            note(format!("{e}"));
        }
        self.desk.warm(WARM_MOST)
    }

    fn settings(&mut self, note: &mut Note) {
        match self.home.settings() {
            Some(Ok(settings)) => {
                settings.wrong.iter().cloned().for_each(&mut *note);
                // once a run, and not where the user chose the level
                self.timing = (settings.times_level() && !self.timed).then(Timing::default);
                match self.desk.set(settings) {
                    Ok(wrong) => wrong.into_iter().for_each(note),
                    Err(e) => note(format!("settings: {e}")),
                }
                self.dress();
            }
            Some(Err(e)) => note(e),
            None => {}
        }
    }

    // the candidate window, in the theme's colours
    fn dress(&mut self) {
        let look = self.home.look(self.desk.settings(), self.dark);
        self.desk.set_look(look);
    }

    // one pass, the keys that came meanwhile answered before the next
    fn time(&mut self, note: &mut Note) -> Result<(), String> {
        let took = self.desk.typist().time_models()?;
        let (Some(timing), Some(took)) = (&mut self.timing, took) else {
            self.timing = None;
            return Ok(());
        };
        let pace = timing.passed(took);
        note(format!("sentence models: {} ms, {pace:?}", took.as_millis()));
        if pace != Pace::Again {
            (self.timing, self.timed) = (None, true);
        }
        if pace == Pace::Medium {
            self.desk.set_level("MEDIUM")?;
        }
        Ok(())
    }

    // Whether something is waited for that comes with no key.
    fn waits(&self) -> bool {
        self.checking.is_some() || self.arrived.is_some() || !self.desk.typist().keeps()
    }

    // what the user put in or changed, with nothing typed; `quiet`: since the last key
    fn look(&mut self, quiet: Duration, note: &mut Note) -> Result<(), String> {
        if self.looked.elapsed() < LOOK || !self.desk.rests() {
            return Ok(());
        }
        self.looked = Instant::now();
        self.settings(note);
        if self.checking.is_none()
            && let Some(check) = self.home.dropped()
        {
            let (to, from) = channel();
            std::thread::spawn(move || to.send(check()));
            self.checking = Some(from);
        }
        if let Some(Ok(checked)) = self.checking.as_ref().map(Receiver::try_recv) {
            self.checking = None;
            match checked {
                Ok(pack) => self.arrived = Some(pack),
                Err(e) => note(format!("the pack put in is not taken: {e}")),
            }
        }
        // one more put in meanwhile is checked first, and is then the one to open
        if quiet < QUIET || self.checking.is_some() {
            return Ok(());
        }
        let store = !self.desk.typist().keeps() && self.home.learning_back(Instant::now());
        let Some(pack) = self.arrived.take().or_else(|| store.then(|| self.home.pack().ok())?) else { return Ok(()) };
        let start = Instant::now();
        let Work { home, desk, .. } = self;
        if let Err(e) = desk.reopen(|| home.open(&pack, offset_ms(), LEARNING_WAIT)) {
            note(format!("the pack put in does not open: {e}"));
            let before = home.pack()?;
            desk.reopen(|| home.open(&before, offset_ms(), LEARNING_WAIT))?;
        }
        self.opened(note)?;
        note(format!("opened again in {} ms", start.elapsed().as_millis()));
        Ok(())
    }
}

fn serve(data: &Path, mut log: Option<Log>, heard: &Receiver<Heard>) -> Result<(), String> {
    let notes = log.is_some();
    let mut note = |line: String| {
        if let Some(log) = &mut log {
            log.line(&line);
        }
    };
    let start = Instant::now();
    let mut work = Work::new(data, notes, &mut note).inspect_err(|e| note(format!("not opened: {e}")))?;
    note(format!("opened in {} ms", start.elapsed().as_millis()));
    let mut zone = Instant::now();
    let mut key = Instant::now();
    let mut processes = HashMap::new();
    loop {
        let next = if work.timing.is_some() {
            match heard.try_recv() {
                Err(TryRecvError::Empty) => {
                    work.time(&mut note)?;
                    continue;
                }
                next => next.ok(),
            }
        } else if work.waits() {
            match heard.recv_timeout(LOOK) {
                Err(RecvTimeoutError::Timeout) => {
                    work.look(key.elapsed(), &mut note)?;
                    continue;
                }
                next => next.ok(),
            }
        } else {
            heard.recv().ok()
        };
        let Some(said) = next else { break };
        if work.desk.rests() && work.dark != system_dark() {
            work.dark = !work.dark;
            work.dress();
        }
        let desk = &mut work.desk;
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
        if let Err(e) = work.home.keep(work.desk.typist(), Instant::now()) {
            note(format!("a setting was not kept: {e}"));
        }
        work.desk.settle()?;
        key = Instant::now();
        work.look(key.elapsed(), &mut note)?;
    }
    work.desk.close();
    Ok(())
}

// Windows is light where it does not say.
fn system_dark() -> bool {
    let (mut light, mut size) = (1_u32, size_of::<u32>() as u32);
    let key = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let to = Some(std::ptr::from_mut(&mut light).cast());
    // SAFETY: room for the number asked for, its size with it.
    let read = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key, w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, to, Some(&mut size))
    };
    read.is_ok() && light == 0
}

// After the machine starts the pack is still on the disk, and a key would wait for each part it needs, some longer than
// its program waits for them. Read once here, the engine's mapping finds it in memory.
fn fetch(pack: &Path) -> Option<()> {
    let mut zip = ZipStream::new(File::open(pack).ok()?);
    let mut buffer = vec![0; 1 << 20];
    let mut left = READ_AHEAD.len();
    while left > 0 {
        if READ_AHEAD.contains(&zip.next_entry().ok()??.name.as_str()) {
            left -= 1;
            while zip.read(&mut buffer).ok()? > 0 {}
        }
    }
    Some(())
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
