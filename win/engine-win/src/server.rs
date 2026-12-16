//! The typing pipe's server.

use std::fs::File;
use std::io::Write;
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FILE_FLAGS_AND_ATTRIBUTES, PIPE_ACCESS_DUPLEX,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
    PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
use windows::core::{Error, PCWSTR, Result};
use youmo_desk::{Desk, Shortcuts};
use youmo_typist::typist::Typist;
use youmo_win_common::pipe::{End, FOREVER};
use youmo_win_common::who::{Token, pipe_name};
use youmo_win_common::{now_ms, wide};
use youmo_wire::link::Pipe;
use youmo_wire::message::{Answer, Envelope, Reply, Request};
use youmo_zip::ZipStream;

const VERSION: &str = env!("CARGO_PKG_VERSION");

// what a page of the candidate window holds; with no word after the last one, a digit or a space typed next is itself
const OPTIONS: [(&str, &str); 2] = [("PageSize", "5"), ("Prediction", "False")];

const DICTIONARY: &str = "engine/pinyin.data";
const WARM_MOST: Duration = Duration::from_secs(2);

enum Heard {
    Said(u32, Envelope, Sender<Reply>),
    Gone(u32),
}

/// Serves until the engine fails, the process then ending with it; returns where there is nothing to serve.
pub fn run(pack: &Path, log: Option<PathBuf>) -> i32 {
    let (name, descriptor) = match Token::own().and_then(|t| t.user()).and_then(|u| Ok((pipe_name(&u)?, access(&u)?))) {
        Ok(v) => v,
        Err(_) => return 1,
    };
    // taken before the engine opens, so a caller finds it and waits; held by another engine: nothing to do here
    let Ok(first) = instance(&name, descriptor, FILE_FLAG_FIRST_PIPE_INSTANCE) else { return 0 };
    let (to_engine, heard) = channel();
    let (pack, log) = (pack.to_owned(), log.and_then(|p| File::options().create(true).append(true).open(p).ok()));
    let dictionary = pack.clone();
    std::thread::spawn(move || fetch(&dictionary));
    std::thread::spawn(move || {
        let served = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| serve(&pack, log, &heard)));
        // a dead process is started again; a live one with no engine would hold the pipe for nothing
        std::process::exit(i32::from(!matches!(served, Ok(Ok(())))));
    });
    listen(&name, descriptor, first, &to_engine)
}

// Programs in an app container and ones of low integrity may read and write, not make an instance of the pipe (0x4). The
// label stays medium, its policy only no-execute-up, so a caller can tell this pipe from one a low process made.
fn access(user: &str) -> Result<PSECURITY_DESCRIPTOR> {
    let sddl = wide(&format!("O:{user}G:{user}D:(A;;0x12019f;;;{user})(A;;0x12019b;;;AC)S:(ML;;NX;;;ME)"));
    let mut out = PSECURITY_DESCRIPTOR::default();
    // SAFETY: a NUL-terminated string and an out parameter; kept for the life of the process.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(PCWSTR(sddl.as_ptr()), SDDL_REVISION_1, &mut out, None)?
    };
    Ok(out)
}

fn instance(name: &str, descriptor: PSECURITY_DESCRIPTOR, first: FILE_FLAGS_AND_ATTRIBUTES) -> Result<End> {
    let name = wide(name);
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: false.into(),
    };
    let mode = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
    // SAFETY: the name and the attributes outlive the call; the handle is owned from here.
    let pipe = unsafe {
        let open = PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | first;
        let h = CreateNamedPipeW(
            PCWSTR(name.as_ptr()),
            open,
            mode,
            PIPE_UNLIMITED_INSTANCES,
            8192,
            8192,
            0,
            Some(&attributes),
        );
        if h.is_invalid() {
            return Err(Error::from_thread());
        }
        OwnedHandle::from_raw_handle(h.0)
    };
    End::new(pipe)
}

fn listen(name: &str, descriptor: PSECURITY_DESCRIPTOR, first: End, to_engine: &Sender<Heard>) -> ! {
    let mut waiting = Some(first);
    let mut connection = 0;
    loop {
        connection += 1;
        let Some(end) = waiting.take().or_else(|| instance(name, descriptor, FILE_FLAGS_AND_ATTRIBUTES(0)).ok()) else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        // None: a caller was there before the wait, or it failed, as the first read tells
        // SAFETY: `run` keeps the OVERLAPPED until a caller connects.
        let _ = end.run(FOREVER, |pipe, o| unsafe { ConnectNamedPipe(pipe, Some(o)) });
        // the next is there before this one is served, or a caller in between finds no pipe
        waiting = instance(name, descriptor, FILE_FLAGS_AND_ATTRIBUTES(0)).ok();
        let to_engine = to_engine.clone();
        std::thread::spawn(move || {
            talk(end, connection, &to_engine);
            let _ = to_engine.send(Heard::Gone(connection));
        });
    }
}

fn talk(mut end: End, connection: u32, to_engine: &Sender<Heard>) -> Option<()> {
    loop {
        let envelope = Envelope::read(&end.receive(FOREVER)?)?;
        let (reply, answered) = channel();
        let waits = envelope.request.answered();
        to_engine.send(Heard::Said(connection, envelope, reply)).ok()?;
        if waits && let Ok(reply) = answered.recv() {
            end.send(&reply.frame(), 1_000)?;
        }
    }
}

fn serve(pack: &Path, mut log: Option<File>, heard: &Receiver<Heard>) -> std::result::Result<(), String> {
    let notes = log.is_some();
    let mut note = |line: String| {
        if let Some(f) = &mut log {
            let _ = writeln!(f, "{} {line}", now_ms());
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
    while let Ok(said) = heard.recv() {
        let (connection, envelope, reply) = match said {
            Heard::Said(connection, envelope, reply) => (connection, envelope, reply),
            Heard::Gone(connection) => {
                desk.gone(connection);
                continue;
            }
        };
        if let Request::Note(text) = &envelope.request {
            note(format!("{connection} {}", text.escape_debug()));
            continue;
        }
        let start = Instant::now();
        let answer = desk.hear(connection, &envelope, now_ms());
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
fn warm(typist: &mut Typist) -> std::result::Result<(), String> {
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
