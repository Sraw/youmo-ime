//! The engine, and what its callers say to it one at a time.

use crate::front;
use crate::{listen, manage};
use serde_json::{Value as Json, json};
use std::cell::OnceCell;
use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
use windows::core::{HSTRING, w};
use youmo_desk::blank::Blank;
use youmo_desk::home::Home;
use youmo_desk::manage::{About, Answered, Here, Manager};
use youmo_desk::pace::{Pace, Timing};
use youmo_desk::settings::Settings;
use youmo_desk::{Desk, Shortcuts};
use youmo_pack::built;
use youmo_scene::APP_VERSION;
use youmo_win_common::diag::{self, Log};
use youmo_win_common::place::{Door, Place};
use youmo_win_common::{installed, label, now_ms};
use youmo_wire::message::{Answer, Envelope, Look, Reply, Request};
use youmo_zip::ZipStream;

// the pack's files the keys need
const READ_AHEAD: [&str; 3] =
    ["engine/pinyin.data", "engine/sentence-model.safetensors", "engine/sentence-model-large.safetensors"];
const WARM_MOST: Duration = Duration::from_secs(2);

// between looks at the settings, and for what is waited for with no key coming
const LOOK: Duration = Duration::from_secs(1);
// without a key before the engine is opened anew, which takes longer than a key waits
const QUIET: Duration = Duration::from_secs(2);

const ZONE_AGAIN: Duration = Duration::from_secs(60);
// between looks at whether this is still the engine told of
const SETTLE: Duration = Duration::from_secs(5);

// for a word being typed, where another build was installed
const LAST_WORD: Duration = Duration::from_secs(5);

const START_AGAIN: Duration = Duration::from_secs(1);
const LAST_ANSWER: Duration = Duration::from_millis(500);

const NOTE_MOST: usize = 256;

pub enum Heard {
    /// By a connection, of a process. The sender is let go once it was dealt with, answered or not.
    Said {
        connection: u32,
        process: u32,
        sandboxed: bool,
        envelope: Envelope,
        reply: Sender<Reply>,
    },
    Gone(u32),
    /// By the settings program.
    Asked {
        ask: Json,
        reply: Sender<Answered>,
    },
    /// Such a program came, or went.
    Manager(bool),
    /// Another build was installed, or none is any more.
    Replaced,
}

// what opens an engine or tidies the packs, not while one put in is being checked
const OPENS: [&str; 7] =
    ["open", "pack.file", "pack.use", "backup.restore", "backup.undo", "backup.go_on", "backup.abandon"];

/// Serves until the engine fails, the process then ending with it; returns where there is nothing to serve.
pub fn run(data: &Path, log: Option<PathBuf>) -> i32 {
    if Place::read(Door::Typing).is_some_and(|p| p.lives()) {
        return 0;
    }
    diag::note(|| format!("engine {APP_VERSION} starts"));
    // told before the engine opens, so a caller finds it and waits; every pipe there can be of the names is made by then
    let (Ok(place), Ok(managing)) = (Place::new(), Place::new()) else { return 1 };
    let (Ok(ends), Ok(managed)) = (listen::ends(&place.pipe), manage::ends(&managing.pipe)) else { return 1 };
    if place.write(Door::Typing).is_err() {
        return 1;
    }
    let (to_engine, heard) = channel();
    let (data, log) = (data.to_owned(), log.and_then(Log::open));
    if let Ok(theirs) = manage::settings_exe() {
        let _ = managing.write(Door::Managing);
        manage::listen(managed, theirs, &to_engine);
    }
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(SETTLE);
            match Place::read(Door::Typing) {
                Some(p) if p == place => {}
                // two started together, and the other told of itself last
                Some(p) if p.lives() => std::process::exit(0),
                _ => drop(place.write(Door::Typing)),
            }
            if Place::read(Door::Managing).as_ref() != Some(&managing) {
                let _ = managing.write(Door::Managing);
            }
        }
    });
    let replaced = to_engine.clone();
    installed::when_replaced(move || drop(replaced.send(Heard::Replaced)));
    std::thread::spawn(move || {
        let served = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| serve(&data, log, &heard)));
        // a dead process is started again; a live one with no engine would hold the pipe for nothing
        std::process::exit(i32::from(!matches!(served, Ok(Ok(())))));
    });
    listen::listen(ends, &to_engine)
}

type Note<'a> = dyn FnMut(String) + 'a;

// the engine with where it keeps things, and what is still to do for it between keys
struct Work {
    home: Home,
    manager: Manager,
    // None while no pack opens, the programs then told so by `blank`
    desk: Option<Desk>,
    blank: Blank,
    why: &'static str,
    look: Look,
    settings: Settings,
    // engines opened, all told the settings
    opened: u32,
    timing: Option<Timing>,
    timed: bool,
    // a pack being checked, or checked and waiting for a quiet moment
    checking: Option<Receiver<Result<PathBuf, String>>>,
    arrived: Option<PathBuf>,
    looked: Option<Instant>,
    // Windows' own colours for programs
    dark: bool,
    // when the settings were last started
    started: Option<Instant>,
    // when another build was installed
    replaced: Option<Instant>,
}

impl Work {
    fn new(data: &Path, notes: bool, note: &mut Note) -> Result<Work, String> {
        if let Err(e) = std::fs::create_dir_all(data).and_then(|()| label::shut(data)) {
            note(format!("not all of the folder is kept from programs of low integrity: {e}"));
        }
        let app = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_owned())).unwrap_or_default();
        let mut home = Home::new(data, &app, built::checker()).map_err(|e| format!("{}: {e}", data.display()))?;
        if let Ok(ahead) = home.pack() {
            std::thread::spawn(move || fetch(&ahead));
        }
        let about = About { version: APP_VERSION.into(), notes, which: Shortcuts::Shift, free };
        let mut work = Work {
            why: "",
            home,
            manager: Manager::new(about),
            desk: None,
            blank: Blank::default(),
            look: Look::default(),
            settings: Settings::default(),
            opened: 0,
            timing: None,
            timed: false,
            checking: None,
            arrived: None,
            looked: None,
            dark: system_dark(),
            started: None,
            replaced: None,
        };
        let mut here = Here { home: &mut work.home, desk: &mut work.desk, offset_ms: offset_ms() };
        if let Err(e) = work.manager.start(&mut here) {
            note(format!("no engine: {e}"));
        }
        work.settings(note);
        work.came(note)?;
        if work.timing.is_some() && work.desk.is_some() {
            // reads the models from the file, longer than a key waits, but not than a greeting does
            work.time(note)?;
        }
        Ok(work)
    }

    // for an engine opened since the last time
    fn came(&mut self, note: &mut Note) -> Result<(), String> {
        let Some(desk) = &mut self.desk else {
            self.why = self.home.why_none();
            return Ok(());
        };
        if self.opened == self.manager.opened() {
            return Ok(());
        }
        self.opened = self.manager.opened();
        if desk.kept_aside() {
            note("the learning did not read in full: its file was set aside".into());
        }
        let typist = desk.typist();
        typist.take_logs().into_iter().for_each(&mut *note);
        if !typist.keeps() {
            note("what is learned is not kept: the learning is another process's, or cannot be written".into());
        }
        if let Err(e) = self.home.guide(&desk.all_methods()) {
            note(format!("{e}"));
        }
        desk.warm(WARM_MOST)?;
        desk.take_over(&mut self.blank);
        // with no engine there was nothing to time
        if self.timing.is_none() && !self.timed && self.settings.times_level() {
            self.timing = Some(Timing::default());
        }
        Ok(())
    }

    // Told to an engine where they changed, or where it is a new one. False: it did not take them.
    fn settings(&mut self, note: &mut Note) -> bool {
        let changed = match self.home.settings() {
            Some(Ok(settings)) => {
                settings.wrong.iter().cloned().for_each(&mut *note);
                // once a run, and not where the user chose the level
                self.timing = (settings.times_level() && !self.timed).then(Timing::default);
                self.settings = settings;
                true
            }
            Some(Err(e)) => {
                note(e);
                self.timing = self.timing.take().or_else(|| (self.opened == 0).then(Timing::default));
                self.opened == 0
            }
            None => false,
        };
        if !changed && self.opened == self.manager.opened() {
            return true;
        }
        let mut taken = true;
        if let Some(desk) = &mut self.desk {
            match desk.set(self.settings.clone()) {
                Ok(wrong) => wrong.into_iter().for_each(note),
                Err(e) => {
                    note(format!("settings: {e}"));
                    taken = false;
                }
            }
        }
        self.dress();
        taken
    }

    // the candidate window, in the theme's colours
    fn dress(&mut self) {
        self.look = self.home.look(&self.settings, self.dark);
        if let Some(desk) = &mut self.desk {
            desk.set_look(self.look.clone());
        }
    }

    fn rests(&self) -> bool {
        self.desk.as_ref().is_none_or(Desk::rests)
    }

    // What the settings program asks. False: the engine there was is gone for good, and this process with it.
    fn asked(&mut self, ask: &Json, reply: &Sender<Answered>, note: &mut Note) -> Result<bool, String> {
        let there = self.desk.is_some();
        if self.checking.is_some() && ask["do"].as_str().is_some_and(|what| OPENS.contains(&what)) {
            let _ = reply.send(Answered::Now(json!({"error": "busy"})));
            return Ok(true);
        }
        let mut here = Here { home: &mut self.home, desk: &mut self.desk, offset_ms: offset_ms() };
        let mut answer = self.manager.hear(&mut here, ask);
        if self.desk.is_some() || !there {
            if !self.settings(note)
                && let Answered::Now(said) = &mut answer
                && said.get("error").is_none()
            {
                *said = json!({"error": "settings.not_taken"});
            }
            self.came(note)?;
        }
        // the theme in use may be the one put in anew, which no setting tells
        if ask["do"] == "theme.import" && matches!(&answer, Answered::Now(said) if said.get("error").is_none()) {
            self.dress();
        }
        let _ = reply.send(answer);
        Ok(self.desk.is_some() || !there)
    }

    // one pass, the keys that came meanwhile answered before the next
    fn time(&mut self, note: &mut Note) -> Result<(), String> {
        let took = self.desk.as_ref().map_or(Ok(None), |d| d.typist().time_models())?;
        let (Some(timing), Some(desk), Some(took)) = (&mut self.timing, &mut self.desk, took) else {
            self.timing = None;
            return Ok(());
        };
        let pace = timing.passed(took);
        note(format!("sentence models: {} ms, {pace:?}", took.as_millis()));
        if pace != Pace::Again {
            (self.timing, self.timed) = (None, true);
        }
        if pace == Pace::Medium {
            desk.set_level("MEDIUM")?;
        }
        Ok(())
    }

    // Whether something is waited for that comes with no key.
    fn waits(&self) -> bool {
        let keeps = self.desk.as_ref().is_some_and(|d| d.typist().keeps());
        self.checking.is_some() || self.arrived.is_some() || !keeps || self.replaced.is_some()
    }

    // what the user put in or changed, with nothing typed; `quiet`: since the last key
    fn look(&mut self, quiet: Duration, note: &mut Note) -> Result<(), String> {
        if self.looked.is_some_and(|at| at.elapsed() < LOOK) || !self.rests() {
            return Ok(());
        }
        self.looked = Some(Instant::now());
        self.settings(note);
        // the settings program puts a file there itself
        if self.checking.is_none()
            && !self.manager.busy()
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
        if quiet < QUIET || self.checking.is_some() || self.manager.busy() {
            return Ok(());
        }
        let unkept = self.desk.as_ref().is_some_and(|d| !d.typist().keeps());
        let store = unkept && self.home.learning_back(Instant::now());
        let pack = self.arrived.take();
        if pack.is_none() && !store {
            return Ok(());
        }
        let start = Instant::now();
        let mut here = Here { home: &mut self.home, desk: &mut self.desk, offset_ms: offset_ms() };
        if let Err(e) = self.manager.again(&mut here, pack.as_deref(), |_, _| {}) {
            note(format!("the pack put in does not open: {e}"));
            if here.desk.is_none() {
                return Ok(());
            }
            self.manager.again(&mut here, None, |_, _| {})?;
        }
        self.settings(note);
        self.came(note)?;
        note(format!("opened again in {} ms", start.elapsed().as_millis()));
        Ok(())
    }

    // the settings program, where the user asked for it in a menu or quick input
    fn opens_settings(&mut self, note: &mut Note) {
        let page = match &mut self.desk {
            Some(desk) => desk.opens_settings(),
            None => self.blank.opens_settings(),
        };
        let Some(page) = page else { return };
        // a program may ask without end, and typing waits for each start
        if self.started.is_some_and(|at| at.elapsed() < START_AGAIN) {
            return;
        }
        self.started = Some(Instant::now());
        match manage::settings_exe().map_err(std::io::Error::other).and_then(|exe| Command::new(exe).arg(page).spawn())
        {
            // may come to the front if this process may, as the text service said it could
            // SAFETY: a process's number.
            Ok(child) => _ = unsafe { AllowSetForegroundWindow(child.id()) },
            Err(e) => note(format!("the settings do not open: {e}")),
        }
    }
}

fn serve(data: &Path, mut log: Option<Log>, heard: &Receiver<Heard>) -> Result<(), String> {
    let notes = log.is_some() || diag::on();
    let mut note = |line: String| match &mut log {
        Some(log) => log.line(&line),
        None => diag::note(|| line),
    };
    let start = Instant::now();
    let mut work = Work::new(data, notes, &mut note).inspect_err(|e| note(format!("not opened: {e}")))?;
    note(format!("opened in {} ms", start.elapsed().as_millis()));
    let mut zone = Instant::now();
    let mut key = Instant::now();
    let mut processes = HashMap::new();
    let mut managers = 0_u32;
    // what was learned is written down then, and the next engine started is the other build's
    while !work.replaced.is_some_and(|at| work.rests() || at.elapsed() > LAST_WORD) {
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
        if work.rests() && work.dark != system_dark() {
            work.dark = !work.dark;
            work.dress();
        }
        let (connection, process, sandboxed, envelope, reply) = match said {
            Heard::Said { connection, process, sandboxed, envelope, reply } => {
                (connection, process, sandboxed, envelope, reply)
            }
            Heard::Gone(connection) => {
                match &mut work.desk {
                    Some(desk) => desk.gone(connection),
                    None => work.blank.gone(connection),
                }
                processes.remove(&connection);
                continue;
            }
            Heard::Asked { ask, reply } => {
                if !work.asked(&ask, &reply, &mut note)? {
                    // for the answer to be read; the next engine is started by whoever asks for one
                    std::thread::sleep(LAST_ANSWER);
                    break;
                }
                continue;
            }
            Heard::Replaced => {
                work.replaced = Some(Instant::now());
                continue;
            }
            Heard::Manager(here) => {
                managers = if here { managers + 1 } else { managers - 1 };
                if managers == 0 {
                    work.manager.left();
                }
                continue;
            }
        };
        if let Request::Note(text) = &envelope.request {
            if work.desk.as_ref().is_some_and(|d| d.knows(connection)) && text.len() <= NOTE_MOST {
                note(format!("{connection} {}", text.escape_debug()));
            }
            continue;
        }
        if zone.elapsed() > ZONE_AGAIN {
            zone = Instant::now();
            if let Some(desk) = &work.desk {
                desk.set_offset(offset_ms());
            }
        }
        processes.insert(connection, process);
        let front = OnceCell::new();
        let in_front = |c: u32| processes.get(&c).is_some_and(|p| front.get_or_init(front::processes).contains(p));
        let start = Instant::now();
        let answer = match &mut work.desk {
            Some(desk) => desk.hear(connection, sandboxed, &envelope, now_ms(), in_front),
            None => work.blank.hear(connection, &envelope, APP_VERSION, work.why, &work.look, in_front),
        };
        let engine_us = u32::try_from(start.elapsed().as_micros()).unwrap_or(u32::MAX);
        if let Some(answer) = answer {
            let hello = matches!(answer, Answer::Welcome { .. });
            let _ = reply.send(Reply { seq: envelope.seq, engine_us, answer });
            if hello {
                note(format!("{connection} hello"));
                // a terminal's: English offers no words there, and nothing typed there is learned, as nothing is
                // where the file is not told
                let file = youmo_win_common::who::process(process).and_then(|p| youmo_win_common::engine::file(&p));
                match (&mut work.desk, file.as_deref().map(Path::to_string_lossy)) {
                    (Some(desk), Ok(file)) => desk.told_program(connection, &file),
                    (None, Ok(file)) => work.blank.told_program(connection, &file),
                    (_, Err(e)) => note(format!("{connection} is of a program not known: {e}")),
                }
            }
        }
        work.opens_settings(&mut note);
        if let Some(desk) = &mut work.desk {
            if let Err(e) = work.home.keep(desk.typist(), Instant::now()) {
                note(format!("a setting was not kept: {e}"));
            }
            desk.settle()?;
        }
        key = Instant::now();
        work.look(key.elapsed(), &mut note)?;
    }
    if let Some(desk) = work.desk {
        desk.close();
    }
    Ok(())
}

// the bytes the user may still write where `path` is
fn free(path: &Path) -> Option<u64> {
    let mut free = 0;
    // SAFETY: an out parameter.
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(path), Some(&mut free), None, None).ok()? };
    Some(free)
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
    use ed25519_dalek::{Signer, SigningKey};
    use sha2::{Digest, Sha256};
    use std::process::Stdio;
    use youmo_pack::built::TEXT_MIN_VERSION;
    use youmo_pack::testing::{scratch, stored_zip, test_seed};
    use youmo_wire::PROTO;
    use youmo_wire::message::{Field, Key};

    fn said(answered: Answered) -> Json {
        let said = match answered {
            Answered::Now(said) => said,
            Answered::Later(does) => does(),
        };
        assert!(said.get("error").is_none(), "{said}");
        said
    }

    // a small text pack, signed with the test key
    fn pack() -> Vec<u8> {
        let data = include_bytes!("../../../lib/engine-rs/parity/fixture.data").as_slice();
        let files = [("engine/pinyin.data", data), ("engine/english.data", b"none")];
        let hex = |b: &[u8]| Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect::<String>();
        let line = |(name, b): &(&str, &[u8])| json!({"path": name, "size": b.len(), "sha256": hex(b)});
        let list: Vec<Json> = files.iter().map(line).collect();
        let (version, format) = (TEXT_MIN_VERSION, built::TEXT_FORMAT);
        let manifest =
            json!({"pack": "text", "version": version, "format": format, "key": "test", "files": list}).to_string();
        let sig = SigningKey::from_bytes(&test_seed()).sign(manifest.as_bytes()).to_bytes();
        stored_zip(&[("manifest.json", manifest.as_bytes()), ("manifest.sig", &sig), files[0], files[1]])
    }

    #[test]
    fn the_first_engine_after_an_import_is_timed_as_one_at_the_start_is() {
        let data = scratch("engine-timed");
        let file = data.join("a.youmopack");
        std::fs::write(&file, pack()).unwrap();
        let mut work = Work::new(&data, false, &mut |_| {}).unwrap();
        // as the loop does, with no engine to time
        work.time(&mut |_| {}).unwrap();
        assert!(work.desk.is_none() && work.timing.is_none());
        let ask = |work: &mut Work, ask: Json| {
            let (reply, answer) = channel();
            assert_eq!(work.asked(&ask, &reply, &mut |_| {}), Ok(true));
            said(answer.recv().unwrap())
        };
        let read = ask(&mut work, json!({"do": "pack.file", "path": file}));
        ask(&mut work, json!({"do": "pack.use", "token": read["token"]}));
        assert!(work.desk.is_some() && work.timing.is_some());
    }

    #[test]
    fn a_terminal_open_before_the_first_pack_comes_is_one_after_it() {
        let data = scratch("engine-terminal");
        let file = data.join("a.youmopack");
        std::fs::write(&file, pack()).unwrap();
        // two programs of their own names, and one that is gone, of which no file is read
        let mut programs = ["putty.exe", "notes.exe"].map(|name| {
            let exe = data.join(name);
            std::fs::copy(r"C:\Windows\System32\ping.exe", &exe).unwrap();
            Command::new(exe).args(["-n", "120", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap()
        });
        let (to, heard) = channel();
        let folder = data.clone();
        let serving = std::thread::spawn(move || serve(&folder, None, &heard));
        let ask = |ask: Json| {
            let (reply, answer) = channel();
            to.send(Heard::Asked { ask, reply }).unwrap();
            said(answer.recv().unwrap())
        };
        let say = |connection: u32, seq, request| {
            let (reply, answer) = channel();
            let process = programs.get(connection as usize).map_or(3, std::process::Child::id);
            let envelope = Envelope { seq, expires_ms: u64::MAX, request };
            to.send(Heard::Said { connection, process, sandboxed: false, envelope, reply }).unwrap();
            answer.recv().unwrap().answer
        };
        for c in 0..3 {
            let hello = Request::Hello { proto: PROTO, client: u64::from(c) + 10, version: String::new() };
            assert!(matches!(say(c, 1, hello), Answer::Welcome { .. }));
            say(c, 2, Request::Focus { context: Some(1), field: Field::default() });
        }
        let read = ask(json!({"do": "pack.file", "path": file}));
        ask(json!({"do": "pack.use", "token": read["token"]}));
        let marks = [0, 1, 2].map(|c| {
            let key = Key { sym: ',' as i32, time_ms: 20 + i64::from(c), ..Key::default() };
            match say(c, 3, Request::Key { context: 1, key }) {
                Answer::Shown(shown) => shown.commit,
                other => panic!("{other:?}"),
            }
        });
        for p in &mut programs {
            p.kill().unwrap();
            p.wait().unwrap();
        }
        drop(to);
        assert_eq!(serving.join().unwrap(), Ok(()));
        assert!(marks[0] != "，" && marks[1] == "，" && marks[2] == "，", "{marks:?}");
    }

    #[test]
    fn a_theme_in_use_put_in_anew_is_the_candidate_windows_at_once() {
        let data = scratch("engine-theme");
        let file = data.join("夜.theme");
        let mut work = Work::new(&data, false, &mut |_| {}).unwrap();
        let ask = |work: &mut Work, ask: Json| {
            let (reply, answer) = channel();
            assert_eq!(work.asked(&ask, &reply, &mut |_| {}), Ok(true));
            said(answer.recv().unwrap())
        };
        let put_in = |work: &mut Work, paper: &str| {
            let xml = youmo_scene::built_in::theme("amoled-black").unwrap();
            let xml = xml.replacen("name=\"amoled-black\"", "name=\"夜\"", 1).replace("#000000", paper);
            std::fs::write(&file, stored_zip(&[("theme.xml", xml.as_bytes())])).unwrap();
            let read = ask(work, json!({"do": "theme.file", "path": file}));
            ask(work, json!({"do": "theme.import", "token": read["token"]}))["value"].clone()
        };
        let value = put_in(&mut work, "#102030");
        let values = json!({"follow_system_dark_mode": false, "normal_mode_theme": value});
        let (reply, _answer) = channel();
        work.asked(&json!({"do": "settings.set", "values": values}), &reply, &mut |_| {}).unwrap();
        assert_eq!(work.look.paper, 0xff10_2030);
        assert_eq!(put_in(&mut work, "#302010"), value);
        assert_eq!(work.look.paper, 0xff30_2010);
        // one that failed changed nothing to show
        work.look.paper = 0;
        let (reply, _answer) = channel();
        work.asked(&json!({"do": "theme.import", "token": "gone"}), &reply, &mut |_| {}).unwrap();
        assert_eq!(work.look.paper, 0);
    }
}
