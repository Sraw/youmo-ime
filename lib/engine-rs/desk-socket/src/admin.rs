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

#[derive(Debug, PartialEq, Eq)]
pub enum Fault {
    /// This program is the old one: the user is to open it again, and the engine is left alone.
    Replaced,
    /// There is none, and it cannot be started.
    Unstarted,
    /// No engine of this version came.
    None,
}

/// Connects to the engine of `version` whose sockets are in `run`, or that has the folder `data`: one of another version
/// is asked to leave, and where there is none it is `start`ed, which says whether it could be.
pub fn connect(run: &Path, data: &Path, version: &str, own: &Own, start: impl Fn() -> bool) -> Result<Socket, Fault> {
    let until = now_ms() + MOST_MS;
    let mut start_at = 0;
    while now_ms() < until {
        if own.replaced() {
            return Err(Fault::Replaced);
        }
        match Socket::reach(run, data, ADMIN) {
            Ok(mut socket) => match ask(&mut socket, &json!({"do": "hello"})) {
                Some(said) if said["version"] == version => return Ok(socket),
                Some(_) => {
                    let _ = ask(&mut socket, &json!({"do": "leave"}));
                }
                None => {}
            },
            Err(_) if now_ms() >= start_at => {
                if !start() {
                    return Err(Fault::Unstarted);
                }
                start_at = now_ms() + START_MS;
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
