//! The engine's process on Windows: its pipes, told of in the registry, and what the engine asks of the system.

use crate::{clipboard, front, job, listen, manage};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_RCONTROL, VK_RMENU};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, SPI_GETSCREENREADER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::core::{HSTRING, w};
use youmo_desk::bindings::Combo;
use youmo_desk::run::{self, Heard};
use youmo_desk::system::{Computer, Front, Setup, System};
use youmo_desk::voice::Listener;
use youmo_host::key::KeyStates;
use youmo_pack::built;
use youmo_scene::APP_VERSION;
use youmo_win_common::diag::{self, Log};
use youmo_win_common::held_keys::{self, HeldKey};
use youmo_win_common::place::{Door, Place};
use youmo_win_common::{engine, installed, label, now_ms, program, who};
use youmo_wire::message::Program;

/// Beside this program alone.
pub const VOICE: &str = "youmo-voice.exe";

// between looks at whether this is still the engine told of
const SETTLE: Duration = Duration::from_secs(5);

/// Serves until the engine fails, the process then ending with it; returns where there is nothing to serve.
/// `listens`: no other can take the place of the program that listens.
pub fn run(data: &Path, log: Option<PathBuf>, listens: bool) -> i32 {
    if Place::read(Door::Typing).is_some_and(|p| p.lives()) {
        return 0;
    }
    diag::note(|| format!("engine {APP_VERSION} starts"));
    // told before the engine opens, so a caller finds it and waits; every pipe there can be of the names is made by then
    let (Ok(place), Ok(vouched), Ok(managing)) = (Place::new(), Place::new(), Place::new()) else { return 1 };
    let (Ok(ends), Ok(managed)) = (listen::ends(&place.pipe), manage::ends(&managing.pipe)) else { return 1 };
    let Ok(closed) = listen::vouched_ends(&vouched.pipe) else { return 1 };
    // first, as a text service that finds the other comes in by that
    let _ = vouched.write(Door::Vouched);
    if place.write(Door::Typing).is_err() {
        return 1;
    }
    let (to_engine, heard) = channel();
    let system = Windows {
        log: RefCell::new(log.and_then(Log::open)),
        packs: data.join("packs"),
        listens,
        wakes: Some(to_engine.clone()),
    };
    let setup = setup(data);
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
            for (door, place) in [(Door::Vouched, &vouched), (Door::Managing, &managing)] {
                if Place::read(door).as_ref() != Some(place) {
                    let _ = place.write(door);
                }
            }
        }
    });
    let replaced = to_engine.clone();
    installed::when_replaced(move || drop(replaced.send(Heard::Replaced)));
    std::thread::spawn(move || {
        let served = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run::serve(&system, setup, &heard)));
        // a dead process is started again; a live one with no engine would hold the pipe for nothing
        std::process::exit(i32::from(!matches!(served, Ok(Ok(())))));
    });
    listen::listen(ends, closed, &to_engine)
}

fn setup(data: &Path) -> Setup {
    let app = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_owned())).unwrap_or_default();
    Setup {
        computer: Computer::Windows,
        data: data.to_owned(),
        app,
        shared: installed::shared_pack(),
        checker: built::checker(),
    }
}

#[derive(Default)]
struct Windows {
    // asked for by `--log`
    log: RefCell<Option<Log>>,
    // the user's
    packs: PathBuf,
    listens: bool,
    wakes: Option<Sender<Heard>>,
}

impl System for Windows {
    fn now_ms(&self) -> u64 {
        now_ms()
    }

    fn front(&self) -> Front {
        Front::These(front::processes())
    }

    fn program(&self, process: u32) -> Result<Program, String> {
        let file = who::process(process).and_then(|p| engine::file(&p)).map_err(|e| e.to_string())?;
        Ok(if program::is_terminal(&file) { Program::Terminal } else { Program::Ordinary })
    }

    fn dark(&self) -> bool {
        system_dark()
    }

    fn offset_ms(&self) -> i32 {
        offset_ms()
    }

    fn free(&self) -> fn(&Path) -> Option<u64> {
        free
    }

    fn clipboard(&self) -> Option<fn(&str) -> bool> {
        Some(clipboard::put)
    }

    fn keys_with_alt(&self, keys: &[Combo]) {
        let has = |k: &Combo, state: i32| k.held & state != 0;
        let keys: Vec<HeldKey> =
            keys.iter().map(|k| HeldKey::new(has(k, KeyStates::CTRL), has(k, KeyStates::SHIFT), k.vk)).collect();
        if let Err(e) = held_keys::write(&keys) {
            self.note(format!("the shortcuts with Alt are not told: {e}"));
        }
    }

    fn open_settings(&self, page: &str) -> Result<(), String> {
        let mut start = installed::command("settings", installed::SETTINGS).ok_or("no file of its own")?;
        let child = start.arg(page).spawn().map_err(|e| e.to_string())?;
        // may come to the front if this process may, as the text service said it could
        // SAFETY: a process's number.
        let leave = unsafe { AllowSetForegroundWindow(child.id()) };
        self.note(format!("the settings started at {page}, their leave to the front: {leave:?}"));
        Ok(())
    }

    fn shut(&self, data: &Path) -> Result<(), String> {
        label::shut(data).map_err(|e| e.to_string())
    }

    fn listener(&self) -> Option<Listener> {
        if !cfg!(feature = "voice") || !self.listens {
            return None;
        }
        let program = std::env::current_exe().ok()?.with_file_name(VOICE);
        let fake = cfg!(feature = "fake-voice");
        let how = if fake { "--fake".to_owned() } else { format!("--packs={}", self.packs.display()) };
        let mut args = vec![how];
        if cfg!(feature = "wav-voice") {
            args.push(format!("--wav={}", self.packs.with_file_name("say.wav").display()));
        }
        let wakes = self.wakes.clone()?;
        // there is none for ARM
        program.is_file().then_some(Listener { program, args, runs: job::ends_with_us, wakes })
    }

    fn holds(&self) -> Option<fn(i32) -> bool> {
        Some(holds)
    }

    fn reads_aloud(&self) -> bool {
        reads_aloud()
    }

    fn notes(&self) -> bool {
        self.log.borrow().is_some() || diag::on()
    }

    fn note(&self, line: String) {
        match &mut *self.log.borrow_mut() {
            Some(log) => log.line(&line),
            None => diag::note(|| line),
        }
    }
}

// Whether a voice key is down.
fn holds(key: i32) -> bool {
    let key = match key {
        0xffe4 => VK_RCONTROL,
        0xffea => VK_RMENU,
        _ => return false,
    };
    // SAFETY: a plain question.
    unsafe { GetAsyncKeyState(key.0.into()) < 0 }
}

// NVDA and JAWS set the flag, which Windows' own Narrator does not.
fn reads_aloud() -> bool {
    let mut on = 0_i32;
    let to = Some(std::ptr::from_mut(&mut on).cast());
    // SAFETY: room for the number asked for.
    let read =
        unsafe { SystemParametersInfoW(SPI_GETSCREENREADER, 0, to, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS::default()) };
    read.is_ok() && on != 0 || front::runs("Narrator.exe")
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
    use serde_json::{Value as Json, json};
    use sha2::{Digest, Sha256};
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use windows::Win32::System::Threading::CREATE_NO_WINDOW;
    use youmo_desk::manage::Answered;
    use youmo_pack::built::TEXT_MIN_VERSION;
    use youmo_pack::testing::{scratch, stored_zip, test_seed};
    use youmo_wire::PROTO;
    use youmo_wire::message::{Answer, Envelope, Field, Key, Request};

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
    fn a_terminal_open_before_the_first_pack_comes_is_one_after_it() {
        let data = scratch("engine-terminal");
        let file = data.join("a.youmopack");
        std::fs::write(&file, pack()).unwrap();
        // two programs of their own names, and one that is gone, of which no file is read
        let mut programs = ["putty.exe", "notes.exe"].map(|name| {
            let exe = data.join(name);
            std::fs::copy(r"C:\Windows\System32\ping.exe", &exe).unwrap();
            // no part of the console the test is run in, which may be in front
            let mut ping = Command::new(exe);
            ping.args(["-n", "120", "127.0.0.1"]).stdout(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0);
            ping.spawn().unwrap()
        });
        let (to, heard) = channel();
        let folder = data.clone();
        let serving = std::thread::spawn(move || run::serve(&Windows::default(), setup(&folder), &heard));
        let ask = |ask: Json| {
            let (reply, answer) = channel();
            to.send(Heard::Asked { ask, reply }).unwrap();
            said(answer.recv().unwrap())
        };
        let say = |connection: u32, seq, request| {
            let (reply, answer) = channel();
            let process = programs.get(connection as usize).map_or(3, std::process::Child::id);
            let envelope = Envelope { seq, expires_ms: u64::MAX, request };
            to.send(Heard::Said { connection, process, sandboxed: false, vouched: false, envelope, reply }).unwrap();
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
}
