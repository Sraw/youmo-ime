//! The settings program's way to the engine, which has to be of its own version: the two are installed together.

use crate::folder::ADMIN;
use crate::stream::Socket;
use crate::system::now_ms;
use crate::watch::Own;
use serde_json::{Value as Json, json};
use std::path::Path;
use std::time::Duration;
use youmo_wire::long;

const ANSWER_MS: u64 = 5_000;
const LOOKS: Duration = Duration::from_millis(100);
// for an engine that is leaving to write, and the next one to come
const MOST_MS: u64 = 25_000;
// a start that came to nothing is tried again
const START_MS: u64 = 5_000;
// a process that runs may be opening its sockets, or leaving; past this it is there without an engine
const MUTE_MS: u64 = 3_000;

/// What came of starting the engine's process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    Done,
    /// It runs already.
    Runs,
    Cannot,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Fault {
    /// This program is the old one: the user is to open it again, and the engine is left alone.
    Replaced,
    /// There is none, and it cannot be started.
    Unstarted,
    /// Its process runs, and has none.
    Mute,
    /// No engine of this version came.
    None,
}

/// Connects to the engine of `version` whose sockets are in `run`, or that has the folder `data`: one of another version
/// is asked to leave, and where there is none it is `start`ed.
pub fn connect(run: &Path, data: &Path, version: &str, own: &Own, start: impl Fn() -> Start) -> Result<Socket, Fault> {
    let until = now_ms() + MOST_MS;
    let mut start_at = 0;
    let mut mute = None;
    while now_ms() < until {
        if own.replaced() {
            return Err(Fault::Replaced);
        }
        match Socket::reach(run, data, ADMIN) {
            Ok(mut socket) => match ask(&mut socket, &json!({"do": "hello"})) {
                Some(said) if said["version"] == version => return Ok(socket),
                Some(_) => {
                    mute = None;
                    let _ = ask(&mut socket, &json!({"do": "leave"}));
                }
                None => {}
            },
            Err(_) if now_ms() >= start_at => {
                let now = now_ms();
                match start() {
                    Start::Cannot => return Err(Fault::Unstarted),
                    Start::Runs if now >= *mute.get_or_insert(now) + MUTE_MS => return Err(Fault::Mute),
                    Start::Runs => {}
                    Start::Done => (mute, start_at) = (None, now + START_MS),
                }
            }
            Err(_) => {}
        }
        std::thread::sleep(LOOKS);
    }
    Err(Fault::None)
}

fn ask(socket: &mut Socket, ask: &Json) -> Option<Json> {
    long::send(socket, ask.to_string().as_bytes(), ANSWER_MS)?;
    serde_json::from_slice(&long::receive(socket, ANSWER_MS)?).ok()
}
