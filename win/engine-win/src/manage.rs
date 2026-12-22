//! The management door: a pipe of its own, for the settings program that lies beside this one and no other.

use crate::server::Heard;
use serde_json::Value as Json;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::core::Result;
use youmo_desk::manage::Answered;
use youmo_win_common::descriptor;
use youmo_win_common::engine::file;
use youmo_win_common::pipe::{self, End, FOREVER};
use youmo_win_common::who::{self, Token};

pub const SETTINGS_EXE: &str = "youmo-settings.exe";

// a settings program, and one started as the last one ends
const MOST: usize = 4;
const ANSWER_MS: u64 = 5_000;

/// The settings program of this build.
pub fn settings_exe() -> Result<PathBuf> {
    // SAFETY: no arguments.
    let own = who::process(unsafe { GetCurrentProcessId() })?;
    Ok(file(&own)?.with_file_name(SETTINGS_EXE))
}

/// Every end of the pipe `name`; fails where another program has any.
pub fn ends(name: &str) -> Result<Vec<End>> {
    let user = Token::own()?.user()?;
    // nothing for app containers, and the label keeps what is of low integrity from reading as well as writing
    let access = descriptor(&format!("O:{user}G:{user}D:(A;;RC;;;OW)(A;;0x12019f;;;{user})S:(ML;;NWNRNX;;;ME)"))?;
    (0..MOST).map(|n| pipe::make(name, access, MOST as u32, n == 0)).collect()
}

// Said by the pipe's own list already, but for the last: the caller is `theirs`.
fn allowed(end: &End, theirs: &Path) -> Result<bool> {
    let caller = end.caller()?;
    let process = who::process(caller)?;
    let token = Token::of(HANDLE(process.as_raw_handle()))?;
    Ok(!token.sandboxed()?
        && token.integrity()? >= who::MEDIUM
        && token.user()? == Token::own()?.user()?
        && who::session_of(caller)? == who::session()?
        && file(&process)?.as_os_str().eq_ignore_ascii_case(theirs))
}

/// Serves the callers of `ends` that are `theirs`, each end on a thread of its own.
pub fn listen(ends: Vec<End>, theirs: PathBuf, to_engine: &Sender<Heard>) {
    let theirs: Arc<Path> = theirs.into();
    for mut end in ends {
        let (theirs, to_engine) = (theirs.clone(), to_engine.clone());
        std::thread::spawn(move || {
            loop {
                end.accept();
                if allowed(&end, &theirs).unwrap_or(false) {
                    let _ = to_engine.send(Heard::Manager(true));
                    // one that panics costs its answer, not the end
                    let talked = std::panic::AssertUnwindSafe(|| talk(&mut end, &to_engine));
                    let _ = std::panic::catch_unwind(talked);
                    let _ = to_engine.send(Heard::Manager(false));
                }
                end.disconnect();
            }
        });
    }
}

// one request after another, each answered before the next is read
fn talk(end: &mut End, to_engine: &Sender<Heard>) -> Option<()> {
    loop {
        let ask: Json = serde_json::from_slice(&end.receive_long(FOREVER)?).ok()?;
        let (reply, answered) = channel();
        to_engine.send(Heard::Asked { ask, reply }).ok()?;
        let answer = match answered.recv().ok()? {
            Answered::Now(answer) => answer,
            Answered::Later(work) => work(),
        };
        end.send_long(answer.to_string().as_bytes(), ANSWER_MS)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn engine(name: &str, theirs: PathBuf) {
        let (to_engine, heard) = channel();
        listen(ends(name).unwrap(), theirs, &to_engine);
        std::thread::spawn(move || {
            while let Ok(said) = heard.recv() {
                let Heard::Asked { ask, reply } = said else { continue };
                let _ = reply.send(if ask["panics"] == true {
                    Answered::Later(Box::new(|| panic!("as asked")))
                } else if ask["later"] == true {
                    Answered::Later(Box::new(move || json!({"later": ask["n"]})))
                } else {
                    Answered::Now(json!({"now": ask["n"], "long": "长".repeat(100_000)}))
                });
            }
        });
    }

    fn ask(end: &mut End, ask: Json) -> Option<Json> {
        end.send_long(ask.to_string().as_bytes(), 1_000)?;
        serde_json::from_slice(&end.receive_long(2_000)?).ok()
    }

    #[test]
    fn only_the_settings_program_is_answered() {
        // SAFETY: no arguments.
        let this = file(&who::process(unsafe { GetCurrentProcessId() }).unwrap()).unwrap();
        let (name, other) = (r"\\.\pipe\youmo-test-manage", r"\\.\pipe\youmo-test-manage-other");
        engine(name, this.clone());
        // more times than there are ends
        for n in 0..MOST * 3 {
            let mut end = pipe::open(name).unwrap();
            let said = ask(&mut end, json!({"n": n})).unwrap();
            assert_eq!((said["now"].as_u64(), said["long"].as_str().unwrap().len()), (Some(n as u64), 300_000));
            assert_eq!(ask(&mut end, json!({"n": n, "later": true})), Some(json!({"later": n})));
            drop(end);
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        // a panic costs no end
        for _ in 0..MOST * 2 {
            assert_eq!(ask(&mut pipe::open(name).unwrap(), json!({"panics": true})), None);
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        assert!(ask(&mut pipe::open(name).unwrap(), json!({"n": 1})).is_some());
        engine(other, this.with_file_name(SETTINGS_EXE));
        let mut end = pipe::open(other).unwrap();
        assert_eq!(ask(&mut end, json!({"n": 1})), None);
    }

    #[test]
    fn nobody_adds_an_end() {
        let name = r"\\.\pipe\youmo-test-manage-ends";
        let held = ends(name).unwrap();
        let anyone = descriptor("D:(A;;GA;;;WD)").unwrap();
        assert!(pipe::make(name, anyone, MOST as u32, false).is_err());
        assert!(ends(name).is_err());
        drop(held);
    }
}
