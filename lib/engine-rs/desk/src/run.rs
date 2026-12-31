//! The engine, and what its callers say to it one at a time. What it runs on is behind [System].

use crate::blank::Blank;
use crate::home::Home;
use crate::manage::{About, Answered, Here, Manager, voice_pack};
use crate::pace::{Pace, Timing};
use crate::settings::{HABITS, Settings};
use crate::system::{Again, Computer, System};
use crate::voice::{Limits, Process, Voice, run_once};
use crate::{Desk, Shortcuts, errors, voice};
use serde_json::{Value as Json, json};
use std::cell::OnceCell;
use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};
use youmo_desk_voice::line::Manner;
use youmo_scene::APP_VERSION;
use youmo_wire::message::{Answer, Envelope, Look, Program, Reply, Request, VoiceAsk};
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

// for a word being typed, where another build was installed
const LAST_WORD: Duration = Duration::from_secs(5);

// the settings program says so again and again while the user is in its window: one that ended says nothing more
const IN_SETTINGS: Duration = Duration::from_secs(3);

// what has nothing to do ends at once, the first time too once the system lets it start
const RUN_MOST: Duration = Duration::from_secs(10);

const START_AGAIN: Duration = Duration::from_secs(1);
const LAST_ANSWER: Duration = Duration::from_millis(500);

const NOTE_MOST: usize = 256;

pub enum Heard {
    /// By a connection, of a process. The sender is let go once it was dealt with, answered or not.
    Said {
        connection: u32,
        process: u32,
        sandboxed: bool,
        vouched: bool,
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
    /// The process that listens asked something, and waits for the answer.
    Voice,
}

// what opens an engine or tidies the packs, not while one put in is being checked
const OPENS: [&str; 7] =
    ["open", "pack.file", "pack.use", "backup.restore", "backup.undo", "backup.go_on", "backup.abandon"];

type Note<'a> = dyn FnMut(String) + 'a;

// the engine with where it keeps things, and what is still to do for it between keys
struct Work<'a> {
    system: &'a dyn System,
    computer: Computer,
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
    // the system's own colours for programs
    dark: bool,
    // when the settings were last started
    started: Option<Instant>,
    // when the settings program last said that the user is in its window
    in_settings: Option<Instant>,
    // when another build was installed
    replaced: Option<Instant>,
    // the program that listens has run since this process has
    listener_ran: Arc<AtomicBool>,
}

impl<'a> Work<'a> {
    fn new(system: &'a dyn System, setup: Again, note: &mut Note) -> Result<Work<'a>, String> {
        let Again { computer, data, app, shared, checker } = setup;
        if let Err(e) = std::fs::create_dir_all(&data).map_err(|e| e.to_string()).and_then(|()| system.shut(&data)) {
            note(format!("not all of the folder is kept from programs of low integrity: {e}"));
        }
        let mut home = Home::new(computer, &data, &app, checker).map_err(|e| format!("the folder: {}", e.kind()))?;
        home.shared = shared;
        if let Ok(ahead) = home.pack() {
            std::thread::spawn(move || fetch(&ahead));
        }
        let about = About {
            version: APP_VERSION.into(),
            notes: system.notes(),
            which: Shortcuts::Shift,
            voice: system.listener().is_some(),
            enhanced: youmo_pack::built::FUN_REFUSED.is_none(),
            free: system.free(),
        };
        let mut work = Work {
            system,
            computer,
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
            dark: system.dark(),
            started: None,
            in_settings: None,
            replaced: None,
            listener_ran: Arc::default(),
        };
        let mut here = Here { home: &mut work.home, desk: &mut work.desk, offset_ms: system.offset_ms() };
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
        self.tell_in_settings();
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
        self.system.keys_with_alt(&self.settings.shortcuts.with_alt());
        self.dress();
        taken
    }

    // the candidate window, in the theme's colours
    fn dress(&mut self) {
        self.look = self.home.look(&self.settings, self.dark);
        self.system.looks(&|dark| self.home.look(&self.settings, dark));
        if let Some(desk) = &mut self.desk {
            desk.set_look(self.look.clone());
            desk.set_clipboard(self.system.clipboard());
            if let Some(listener) = self.system.listener().filter(|_| !desk.has_voice()) {
                desk.set_voice(Some(Voice::new(
                    0,
                    Box::new(Process::new(listener, Limits::default())),
                    self.system.now_ms(),
                )));
                desk.set_holds(self.system.holds());
            }
            desk.set_voice_key(voice::key(self.computer, &self.settings.voice_key));
            desk.set_voice_manner(Manner { habits: self.settings.use_habits, ..self.settings.voice });
            desk.set_taps(!self.system.reads_aloud());
        }
        if let Some(run) = self.runs_listener() {
            run();
        }
    }

    // Has the program that listens run once ahead of the first talk ([run_once]), where there is a voice pack and a key.
    // None: it did, or nobody can talk. Nothing waits for it.
    fn runs_listener(&self) -> Option<impl FnOnce() + Send + 'static> {
        if self.listener_ran.load(Ordering::Relaxed) || voice::key(self.computer, &self.settings.voice_key) == 0 {
            return None;
        }
        let listener = self.system.listener()?;
        let (checker, packs, ran) = (self.home.checker().clone(), self.home.packs(), self.listener_ran.clone());
        Some(move || {
            std::thread::spawn(move || {
                if voice_pack::ready(&checker, &packs) && !ran.swap(true, Ordering::Relaxed) {
                    run_once(&listener, RUN_MOST);
                }
            });
        })
    }

    // the last settings program is gone, in the end of which it may have had no time to say so
    fn settings_left(&mut self) {
        self.manager.left();
        self.in_settings = None;
        self.tell_in_settings();
    }

    fn tell_in_settings(&mut self) {
        self.in_settings = self.in_settings.filter(|at| at.elapsed() < IN_SETTINGS);
        if let Some(desk) = &mut self.desk {
            desk.set_in_settings(self.in_settings.is_some());
        }
    }

    fn rests(&self) -> bool {
        self.desk.as_ref().is_none_or(|d| d.rests() && !d.talks())
    }

    // What the settings program asks. False: the engine there was is gone for good, and this process with it.
    fn asked(&mut self, ask: &Json, reply: &Sender<Answered>, note: &mut Note) -> Result<bool, String> {
        // of this process, whatever engine it has: a settings program of another version speaks of nothing else with it
        match ask["do"].as_str() {
            Some("hello") => {
                let _ = reply.send(Answered::Now(json!({"version": APP_VERSION})));
                return Ok(true);
            }
            Some("leave") => {
                self.replaced.get_or_insert_with(Instant::now);
                let _ = reply.send(Answered::Now(json!({})));
                return Ok(true);
            }
            Some("in_settings") => {
                self.in_settings = (ask["is"] == true).then(Instant::now);
                self.tell_in_settings();
                let _ = reply.send(Answered::Now(json!({})));
                return Ok(true);
            }
            _ => {}
        }
        if let Some(answer) = self.system.asked(ask) {
            let _ = reply.send(answer);
            return Ok(true);
        }
        let there = self.desk.is_some();
        if self.checking.is_some() && ask["do"].as_str().is_some_and(|what| OPENS.contains(&what)) {
            let _ = reply.send(Answered::Now(json!({"error": "busy"})));
            return Ok(true);
        }
        let mut here = Here { home: &mut self.home, desk: &mut self.desk, offset_ms: self.system.offset_ms() };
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
        if ask["do"] == "pack.voice"
            && let Answered::Later(puts_in) = answer
        {
            let run = self.runs_listener();
            answer = Answered::Later(Box::new(move || {
                let said = puts_in();
                if let Some(run) = run {
                    run();
                }
                said
            }));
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

    // How long to wait for a key, where something is waited for that comes with none.
    fn waits(&mut self) -> Option<Duration> {
        // a talk nobody asks after is forgotten by nobody else
        let talks = self.desk.as_ref().filter(|d| d.talks()).map(|_| LOOK);
        talks.into_iter().chain(self.waits_for()).min()
    }

    fn waits_for(&mut self) -> Option<Duration> {
        let keeps = self.desk.as_ref().is_some_and(|d| d.typist().keeps());
        let bases = keeps && self.manager.bases_wait(&self.settings.methods);
        if self.checking.is_some() || self.arrived.is_some() || !keeps || self.replaced.is_some() || bases {
            return Some(LOOK);
        }
        let now = Instant::now();
        let typed = self.desk.as_mut().and_then(|d| d.typed_left(now));
        // no sooner than [Work::look] looks
        let rests = self.rests();
        let files = self.desk.as_ref().and_then(|_| self.home.follows_in(now, rests));
        let settings = self.home.settings_in(now).filter(|_| rests);
        typed.into_iter().chain(files.into_iter().chain(settings).map(|left| left.max(LOOK))).min()
    }

    // the host's settings files, after what may have changed them
    fn keep(&mut self, note: &mut Note) {
        let Some(desk) = &mut self.desk else { return };
        let now = Instant::now();
        if let Err(e) = self.home.keep(desk.typist(), now) {
            note(format!("a setting was not kept: {e}"));
        }
        desk.set_toggle_unkept(self.home.cannot_keep(now));
    }

    // those that did not read or could not be written, by time
    fn follow(&mut self, note: &mut Note) {
        let Some(desk) = &mut self.desk else { return };
        let now = Instant::now();
        if let Err(e) = self.home.follow(desk.typist(), now) {
            note(format!("the settings files: {e}"));
        }
        desk.set_toggle_unkept(self.home.cannot_keep(now));
    }

    // what the user put in or changed, with nothing typed; `quiet`: since the last key
    fn look(&mut self, quiet: Duration, note: &mut Note) -> Result<(), String> {
        if let Some(desk) = &mut self.desk {
            desk.typed_left(Instant::now());
            desk.hear_voice(self.system.now_ms());
        }
        if self.looked.is_some_and(|at| at.elapsed() < LOOK) {
            return Ok(());
        }
        if !self.rests() {
            // a word left as it is keeps no toggle from its file
            self.keep(note);
            return Ok(());
        }
        self.looked = Some(Instant::now());
        if let Some(desk) = &mut self.desk {
            desk.set_taps(!self.system.reads_aloud());
        }
        self.follow(note);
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
        let here = Here { home: &mut self.home, desk: &mut self.desk, offset_ms: self.system.offset_ms() };
        self.manager.compile_owed(&here, &self.settings.methods);
        // the next key would wait for it to be read through
        if quiet >= QUIET {
            match self.manager.tell_bases(&here) {
                Ok(true) => here.desk.as_mut().map_or(Ok(()), |d| d.warm(WARM_MOST))?,
                Ok(false) => {}
                Err(e) => note(format!("the dictionaries: {e}")),
            }
        }
        // one more put in meanwhile is checked first, and is then the one to open
        if quiet < QUIET || self.checking.is_some() || self.manager.busy() || self.manager.compiling() {
            return Ok(());
        }
        let unkept = self.desk.as_ref().is_some_and(|d| !d.typist().keeps());
        let store = unkept && self.home.learning_back(Instant::now());
        let pack = self.arrived.take();
        if pack.is_none() && !store {
            return Ok(());
        }
        let start = Instant::now();
        let mut here = Here { home: &mut self.home, desk: &mut self.desk, offset_ms: self.system.offset_ms() };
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

    // 不用我的输入习惯 of the menu, written as the settings page writes it
    fn keeps_habits(&mut self, note: &mut Note) {
        let Some(on) = self.desk.as_mut().and_then(Desk::wants_habits) else { return };
        let ask = json!({"do": "settings.set", "values": {HABITS: on}});
        let mut here = Here { home: &mut self.home, desk: &mut self.desk, offset_ms: self.system.offset_ms() };
        if let Answered::Now(said) = self.manager.hear(&mut here, &ask)
            && let Some(error) = said.get("error")
        {
            note(format!("a setting was not kept: {error}"));
        }
        self.settings(note);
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
            note("the settings were asked for again too soon".into());
            return;
        }
        self.started = Some(Instant::now());
        if let Err(e) = self.system.open_settings(page) {
            note(format!("the settings do not open: {e}"));
        }
    }
}

/// The engine on the thread that calls, until there is nobody left to hear or another build is installed. Err: it failed,
/// and a process that goes on without it would hold its callers for nothing.
pub fn serve(system: &dyn System, setup: impl Into<Again>, heard: &Receiver<Heard>) -> Result<(), String> {
    let setup = setup.into();
    // the engine's own messages have whole paths, and the folder's names the user
    let data = setup.data.to_string_lossy().into_owned();
    let bare = |line: String| line.replace(&data, "…");
    served(system, setup, heard, |line| system.note(bare(line))).map_err(bare)
}

fn served(
    system: &dyn System,
    setup: Again,
    heard: &Receiver<Heard>,
    mut note: impl FnMut(String),
) -> Result<(), String> {
    errors::listen();
    let start = Instant::now();
    let work = Work::new(system, setup, &mut note);
    // not by `note`, which a release keeps nothing of
    errors::take().into_iter().for_each(|e| system.failed(e));
    let mut work = work.inspect_err(|e| note(format!("not opened: {e}")))?;
    note(format!("opened in {} ms", start.elapsed().as_millis()));
    let done = hears(&mut work, heard, &mut note);
    if let Err(e) = work.home.keep_last(work.desk.as_ref().map(Desk::typist)) {
        note(format!("a setting was not kept as the engine ended: {e}"));
    }
    if let Some(desk) = work.desk.filter(|_| done.is_ok()) {
        desk.close();
    }
    errors::take().into_iter().for_each(|e| system.failed(e));
    done
}

fn hears(work: &mut Work, heard: &Receiver<Heard>, note: &mut Note) -> Result<(), String> {
    let system = work.system;
    let mut zone = Instant::now();
    let mut key = Instant::now();
    let mut processes = HashMap::new();
    let mut managers = 0_u32;
    // what was learned is written down then, and the next engine started is the other build's
    while !work.replaced.is_some_and(|at| work.rests() || at.elapsed() > LAST_WORD) {
        errors::take().into_iter().for_each(|e| system.failed(e));
        let next = if work.timing.is_some() {
            match heard.try_recv() {
                Err(TryRecvError::Empty) => {
                    work.time(note)?;
                    continue;
                }
                next => next.ok(),
            }
        } else if let Some(wait) = work.waits() {
            match heard.recv_timeout(wait) {
                Err(RecvTimeoutError::Timeout) => {
                    work.look(key.elapsed(), note)?;
                    continue;
                }
                next => next.ok(),
            }
        } else {
            heard.recv().ok()
        };
        let Some(said) = next else { break };
        if work.rests() && work.dark != system.dark() {
            work.dark = !work.dark;
            work.dress();
        }
        let (connection, process, sandboxed, vouched, mut envelope, reply) = match said {
            Heard::Said { connection, process, sandboxed, vouched, envelope, reply } => {
                (connection, process, sandboxed, vouched, envelope, reply)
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
                if !work.asked(&ask, &reply, note)? {
                    // for the answer to be read; the next engine is started by whoever asks for one
                    std::thread::sleep(LAST_ANSWER);
                    break;
                }
                // a page that asks again and again leaves no silence to look in
                work.look(key.elapsed(), note)?;
                continue;
            }
            Heard::Voice => {
                if let Some(desk) = &mut work.desk {
                    desk.hear_voice(system.now_ms());
                }
                continue;
            }
            Heard::Replaced => {
                work.replaced = Some(Instant::now());
                continue;
            }
            Heard::Manager(here) => {
                // one open since before this engine started was never counted
                managers = if here { managers + 1 } else { managers.saturating_sub(1) };
                if managers == 0 {
                    work.settings_left();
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
        if work.home.computer() == Computer::Windows {
            by_its_process(&mut envelope.request);
        }
        if zone.elapsed() > ZONE_AGAIN {
            zone = Instant::now();
            if let Some(desk) = &work.desk {
                desk.set_offset(system.offset_ms());
            }
        }
        processes.insert(connection, process);
        work.tell_in_settings();
        let front = OnceCell::new();
        let in_front = |c: u32| processes.get(&c).is_some_and(|p| front.get_or_init(|| system.front()).has(*p));
        let start = Instant::now();
        let was = work.desk.as_ref().map(Desk::mode);
        let answer = match &mut work.desk {
            Some(desk) => {
                desk.set_vouched(vouched);
                desk.hear(connection, sandboxed, &envelope, system.now_ms(), in_front)
            }
            None => work.blank.hear(connection, &envelope, APP_VERSION, work.why, &work.look, in_front),
        };
        let engine_us = u32::try_from(start.elapsed().as_micros()).unwrap_or(u32::MAX);
        if let Some(chinese) = work.desk.as_ref().map(Desk::mode).filter(|now| was.is_some_and(|was| was != *now)) {
            note(format!("{connection} turned the mode: chinese {chinese}, by {}", turns(&envelope.request)));
        }
        if let Some(answer) = answer {
            let hello = matches!(answer, Answer::Welcome { .. });
            let _ = reply.send(Reply { seq: envelope.seq, engine_us, answer });
            if hello {
                note(format!("{connection} hello"));
                // a terminal's: English offers no words there, and nothing typed there is learned, as nothing is
                // where the file is not told
                match (&mut work.desk, system.program(process)) {
                    (Some(desk), Ok(program)) => desk.told_program(connection, program),
                    (None, Ok(program)) => work.blank.told_program(connection, program),
                    (_, Err(e)) => note(format!("{connection} is of a program not known: {e}")),
                }
            }
        }
        work.opens_settings(note);
        work.keeps_habits(note);
        work.keep(note);
        if let Some(desk) = &mut work.desk {
            desk.settle()?;
        }
        key = Instant::now();
        work.look(key.elapsed(), note)?;
    }
    Ok(())
}

// Windows' text service is in the program itself: the process is known, which any program that says otherwise is not.
fn by_its_process(request: &mut Request) {
    if let Request::Focus { field, .. } | Request::Voice(VoiceAsk { field, .. }) = request {
        field.program = Program::Untold;
    }
}

// what turned the mode, with nothing of what is typed
fn turns(request: &Request) -> &'static str {
    match request {
        Request::Key { .. } => "a key",
        Request::Mode { context: Some(_), .. } => "the switch, in a field",
        Request::Mode { context: None, .. } => "the switch, in no field",
        Request::MenuPick { .. } => "the menu",
        Request::Voice(_) => "a talk",
        _ => "something else",
    }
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

#[cfg(test)]
mod tests;
