// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `youmo-voice --packs=<dir>`: what is said into the microphone, recognized with the voice pack there; silero lies
//! beside the program or in the app's Resources. With `--import=<file>` it puts that pack
//! there. `youmo-voice --fake`: made-up words and no microphone.
//!
//! What closes the microphone is in no thread that recognizes, nor in the one that opens it: the orders are read in one,
//! the clock is looked at in another, and each has it closed by itself, however long the others take.

use std::io::{BufRead, Write};
use std::process::ExitCode;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant, SystemTime};
use youmo_desk_voice::ask::{Ask, read_answer};
use youmo_desk_voice::guard::{Close, Limits};
use youmo_desk_voice::line::{Order, Said};

use mic::{Device, Mic, Silence};
use talker::{Did, MadeUp, Talker};

#[cfg(target_os = "macos")]
mod apple;
mod mic;
mod real;
mod talker;
#[cfg(windows)]
mod wasapi;
#[cfg(feature = "recordings")]
mod wav;

// the phones' driver, till it has a crate of its own; what of it only a phone calls is dead here
#[allow(dead_code)]
#[path = "../../ffi-ohos/src/packs.rs"]
mod packs;
#[allow(dead_code)]
#[path = "../../ffi-ohos/src/voice.rs"]
mod voice;
#[allow(dead_code)]
#[path = "../../ffi-ohos/src/voice_models.rs"]
mod voice_models;
#[allow(dead_code)]
#[path = "../../ffi-ohos/src/voice_room.rs"]
mod voice_room;
#[allow(dead_code)]
#[path = "../../ffi-ohos/src/voice_watch.rs"]
mod voice_watch;
use driver::*;

/// What the phones' driver has of its crate.
mod driver {
    /// In the program itself: macOS loads no library into one that is not signed by the same developer.
    pub(crate) fn voice_door() -> Result<*const std::ffi::c_void, String> {
        #[cfg(voice_native)]
        {
            unsafe extern "C" {
                fn youmo_voice_door_table() -> *const std::ffi::c_void;
            }
            // SAFETY: door.h's
            Ok(unsafe { youmo_voice_door_table() })
        }
        #[cfg(not(voice_native))]
        Err("built without YOUMO_VOICE_NATIVE".into())
    }

    /// The engine reads none of it: for a terminal.
    pub(crate) fn voice_log(line: &str) {
        eprintln!("{line}");
    }

    pub(crate) fn voice_numbers(line: &str) {
        eprintln!("{line}");
    }

    // Ahead of what the computer does by itself: the enhanced recognizer's threads wait for each other at every step,
    // and beside a build that has all the cores one of them left out holds up the rest
    #[cfg(target_os = "macos")]
    fn first(is: bool) {
        unsafe extern "C" {
            fn pthread_set_qos_class_self_np(class: std::ffi::c_uint, below: std::ffi::c_int) -> std::ffi::c_int;
        }
        // sys/qos.h's USER_INITIATED and DEFAULT
        let class = if is { 0x19 } else { 0x15 };
        // SAFETY: sets the calling thread's own
        unsafe { pthread_set_qos_class_self_np(class, 0) };
    }
    #[cfg(windows)]
    fn first(is: bool) {
        use windows::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL, THREAD_PRIORITY_NORMAL,
        };
        // SAFETY: sets the calling thread's own
        let _ = unsafe {
            SetThreadPriority(
                GetCurrentThread(),
                if is { THREAD_PRIORITY_ABOVE_NORMAL } else { THREAD_PRIORITY_NORMAL },
            )
        };
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    fn first(_: bool) {}

    pub(crate) fn voice_user_waits() -> i32 {
        first(true);
        -1
    }

    pub(crate) extern "C" fn voice_thread_busy() {
        first(true);
    }

    pub(crate) extern "C" fn voice_thread_idle() {
        first(false);
    }

    pub(crate) fn voice_qos() -> i32 {
        -1
    }

    pub(crate) struct VoiceBusy;

    impl VoiceBusy {
        pub(crate) fn new() -> VoiceBusy {
            first(true);
            VoiceBusy
        }
    }

    impl Drop for VoiceBusy {
        fn drop(&mut self) {
            first(false);
        }
    }
}

const LOOK: Duration = Duration::from_millis(20);
// less than the talk waits for the language itself
const ANSWERS: Duration = Duration::from_millis(900);
// after one unanswered, till another is asked
const SILENT: Duration = Duration::from_secs(5);
/// The models are given up this long after the last talk, and the process with them, as only that gives all the memory
/// back.
const KEEP: Duration = Duration::from_secs(120);

/// To the thread that recognizes.
pub enum Heard {
    Order(Order),
    Sound(u32, Vec<i16>),
    /// The microphone is to be closed; by itself, for that.
    Closed(u32, Option<Close>),
    Failed(u32, String),
    /// It was open and gives no more, for that; [Heard::Closed] is next.
    Lost(u32, &'static str),
    /// It is closed.
    Shut,
    /// What recognizes has something.
    News,
}

fn main() -> ExitCode {
    // what was said and the user's words are in memory, which a crash report to Microsoft could hold
    #[cfg(windows)]
    {
        use windows::Win32::System::ErrorReporting::{WER_FAULT_REPORTING_FLAG_NOHEAP, WerSetFlags};
        // SAFETY: a flag
        let _ = unsafe { WerSetFlags(WER_FAULT_REPORTING_FLAG_NOHEAP) };
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let of = |name: &str| args.iter().find_map(|a| a.strip_prefix(name));
    let ms = |name: &str| of(name).and_then(|v| v.parse().ok());
    let is = |name: &str| args.iter().any(|a| a == name);
    let usual = Limits::default();
    let limits = Limits {
        quiet: ms("--quiet-ms=").unwrap_or(usual.quiet),
        longest: ms("--longest-ms=").unwrap_or(usual.longest),
    };
    if let (Some(file), Some(packs)) = (of("--import="), of("--packs=")) {
        let done = real::import(file.as_ref(), packs.as_ref());
        println!("{}", done.as_ref().map_or_else(Clone::clone, i32::to_string));
        return if done.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE };
    }
    let (to, heard) = mpsc::channel();
    let (answers, answered) = mpsc::channel();
    let (talker, device): (Box<dyn Talker>, Box<dyn Device>) = if is("--fake") {
        #[cfg(unix)]
        if is("--stuck") {
            unsafe extern "C" {
                fn atexit(last: extern "C" fn()) -> i32;
                fn pause() -> i32;
            }
            extern "C" fn hangs() {
                loop {
                    // SAFETY: waits for a signal
                    unsafe { pause() };
                }
            }
            // SAFETY: as a recognizer's teardown may
            unsafe { atexit(hangs) };
        }
        (
            Box::new(MadeUp::new(is("--refuses"))),
            Box::new(Silence { stuck: is("--stuck-mic"), gone: is("--gone-mic"), lost: is("--lost-mic") }),
        )
    } else {
        match (of("--packs="), device(of("--wav="))) {
            (Some(packs), Some(device)) => {
                // where a macOS app has what is no program, else beside this one
                let read = |place: &str| std::fs::read(std::env::current_exe().ok()?.with_file_name(place)).ok();
                // without it the quiet between two sentences is told by the words alone
                let silero = read("../Resources/silero_vad.ort").or_else(|| read("silero_vad.ort")).unwrap_or_default();
                (Box::new(real::Real::new(packs.into(), silero, to.clone(), Engine::new(answered))), device)
            }
            _ => {
                eprintln!("youmo-voice: --fake, or --packs=<dir> where there is a microphone it knows");
                return ExitCode::from(2);
            }
        }
    };
    let mic = Mic::new(limits, to.clone());
    let (watches, opens, reads) = (mic.clone(), mic.clone(), mic.clone());
    std::thread::spawn(move || watches.watch());
    std::thread::spawn(move || opens.run(&*device));
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if let Some(answer) = read_answer(&line) {
                let _ = answers.send(answer);
                continue;
            }
            let Some(order) = Order::read(&line) else { continue };
            match order {
                Order::Asked => reads.asked(),
                Order::Lift => reads.lifted(),
                Order::Begin(..) | Order::Stop => reads.close(None),
            }
            let _ = to.send(Heard::Order(order));
        }
        // the engine is gone, and the microphone with this process, whatever the rest of it does
        leave();
    });
    run(talker, &mic, &heard, ms("--keep-ms=").map_or(KEEP, Duration::from_millis), is("--stuck"));
    leave()
}

fn device(_recording: Option<&str>) -> Option<Box<dyn Device>> {
    #[cfg(feature = "recordings")]
    if let Some(file) = _recording {
        return Some(Box::new(wav::Recording(file.into())));
    }
    // the installed one alone: any other would have macOS ask for the microphone of whoever builds it
    #[cfg(target_os = "macos")]
    return std::env::current_exe()
        .is_ok_and(|own| own.starts_with("/Library/Input Methods"))
        .then(|| Box::new(apple::Microphone) as Box<dyn Device>);
    #[cfg(windows)]
    return Some(Box::new(wasapi::Microphone));
    #[cfg(not(any(target_os = "macos", windows)))]
    None
}

/// The process ends now. Not by the C library's way, which takes the recognizers down first and waits for one that hangs.
fn leave() -> ! {
    #[cfg(unix)]
    {
        unsafe extern "C" {
            fn _exit(code: i32) -> !;
        }
        // SAFETY: ends the process
        unsafe { _exit(0) }
    }
    #[cfg(windows)]
    {
        use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
        // SAFETY: ends this process
        let _ = unsafe { TerminateProcess(GetCurrentProcess(), 0) };
        std::process::abort()
    }
}

// goes on while the computer sleeps, as an Instant need not
fn now_ms() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// The engine, asked.
struct Engine {
    next: u64,
    answers: mpsc::Receiver<(u64, serde_json::Value)>,
    // it left one unanswered then: several waits in a row, and this process is taken for one that hangs
    silent: Option<Instant>,
}

impl Engine {
    fn new(answers: mpsc::Receiver<(u64, serde_json::Value)>) -> Engine {
        Engine { next: 0, answers, silent: None }
    }

    /// Another talk begins.
    fn again(&mut self) {
        self.silent = None;
    }

    /// None: it did not answer in time.
    fn ask(&mut self, ask: &Ask) -> Option<serde_json::Value> {
        if self.silent.is_some_and(|at| at.elapsed() < SILENT) {
            return None;
        }
        self.next += 1;
        write(&ask.line(self.next));
        let until = Instant::now() + ANSWERS;
        loop {
            let Ok((id, said)) = self.answers.recv_timeout(until.saturating_duration_since(Instant::now())) else {
                self.silent = Some(Instant::now());
                return None;
            };
            // a late one is of a question given up on
            if id == self.next {
                return Some(said);
            }
        }
    }
}

struct Talk {
    number: u32,
    // told at its end, for what it says itself
    notice: Option<&'static str>,
    // its end, told once the microphone is closed: nobody watches over one after that
    over: Option<String>,
}

// `stuck`: hangs as soon as something was said, for the tests of what ends it then
fn run(mut talker: Box<dyn Talker>, mic: &Mic, heard: &mpsc::Receiver<Heard>, keep: Duration, stuck: bool) {
    let mut talk: Option<Talk> = None;
    loop {
        let next = match heard.recv_timeout(if talk.is_some() { LOOK } else { keep }) {
            Ok(next) => Some(next),
            Err(RecvTimeoutError::Timeout) if talk.is_some() => None,
            Err(_) => return,
        };
        let now = now_ms();
        if let Some(Heard::Order(Order::Begin(number, manner))) = next {
            talker.stop();
            let mut over = talker.begin(manner, now).err();
            // here and not where orders are read, so that it opens for nobody who hangs, nor where nothing can recognize
            if over.is_none() {
                mic.open(number);
                over = talker.ready().err();
                if over.is_some() {
                    mic.close(None);
                }
            }
            talk = Some(Talk { number, notice: None, over });
        }
        let Some(t) = &mut talk else { continue };
        match next {
            // by this thread, where it gets on: the engine is to know when it, or the microphone, hangs
            Some(Heard::Order(Order::Asked)) if !mic.closing() && (t.over.is_some() || talker.lives()) => {
                tell(t.number, &Said::Here);
            }
            Some(Heard::Order(Order::Lift)) => {
                // again: it may have been read before the microphone was opened
                mic.lifted();
                talker.lift(now);
            }
            Some(Heard::Order(Order::Stop)) => {
                mic.close(None);
                talker.stop();
                talk = None;
                continue;
            }
            Some(Heard::Sound(number, samples)) if number == t.number => talker.sound(&samples),
            Some(Heard::Closed(number, why)) if number == t.number => {
                talker.closed(now);
                talker.lift(now);
                t.notice = match why {
                    Some(Close::Long) => Some("说了 10 分钟，先停下"),
                    Some(Close::Gone) => t.notice.or(Some("没有找到麦克风")),
                    _ => t.notice,
                };
            }
            Some(Heard::Lost(number, why)) if number == t.number => t.notice = Some(why),
            Some(Heard::Failed(number, why)) if number == t.number => {
                talker.stop();
                t.over.get_or_insert(why);
            }
            _ => {}
        }
        if t.over.is_none() {
            for did in talker.did(now) {
                match did {
                    Did::Heard => mic.close(None),
                    Did::Say(Said::Over(said)) => {
                        mic.close(None);
                        t.over = Some(t.notice.map_or(said, str::to_owned));
                    }
                    Did::Say(said) => {
                        let words = matches!(&said, Said::Tail(_));
                        if let Said::Tail(tail) = &said {
                            mic.heard(tail);
                        }
                        tell(t.number, &said);
                        if stuck && words {
                            loop {
                                std::thread::park();
                            }
                        }
                    }
                }
            }
        }
        if let Some(said) = t.over.take_if(|_| mic.shut(t.number)) {
            tell(t.number, &Said::Over(said));
            talk = None;
        }
    }
}

fn tell(talk: u32, said: &Said) {
    write(&said.line(talk));
}

fn write(line: &str) {
    let mut out = std::io::stdout().lock();
    if writeln!(out, "{line}").and_then(|()| out.flush()).is_err() {
        // the engine reads no more
        leave();
    }
}
