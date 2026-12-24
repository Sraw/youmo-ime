//! The engine's process, asked over its management socket. This program opens no engine and writes nothing of the user's.

use serde_json::{Value as Json, json};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use youmo_desk_socket::admin::{self, Fault, Start as Came};
use youmo_desk_socket::stream::Socket;
use youmo_desk_socket::watch::Own;
use youmo_wire::link::FOREVER;
use youmo_wire::long;

const SEND_MS: u64 = 5_000;

/// What starts the engine's process; false: it runs already. Err: why it cannot be, in the engine's way of saying what is
/// wrong.
pub type Start = Box<dyn Fn() -> Result<bool, Json> + Send + Sync>;

pub struct Door {
    data: PathBuf,
    run: PathBuf,
    version: &'static str,
    own: Own,
    start: Start,
    held: Mutex<Option<Socket>>,
}

impl Door {
    /// `data`: the user's folder; `run`: where the sockets are; `version`: the engine's, which is this program's.
    pub fn new(data: PathBuf, run: PathBuf, version: &'static str, own: Own, start: Start) -> Door {
        Door {
            data,
            run,
            version,
            own,
            start,
            held: Mutex::new(None),
        }
    }

    /// The answer to `ask`; `{"error": "no_process"}`, or what [Start] said, where there is no engine to ask, `mute`
    /// where its process runs without one, `lost` where it ended before it answered.
    pub fn ask(&self, ask: &Json) -> Json {
        let message = ask.to_string();
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        // one kept from before may be of an engine that is gone, as the sending tells
        let sent = |s: &mut Socket| long::send(s, message.as_bytes(), SEND_MS);
        if held.as_mut().and_then(sent).is_none() {
            *held = match self.connect() {
                Ok(socket) => Some(socket),
                Err(why) => return why,
            };
            if held.as_mut().and_then(sent).is_none() {
                *held = None;
                return json!({"error": "lost"});
            }
        }
        let answer = held.as_mut().and_then(|s| long::receive(s, FOREVER));
        answer
            .and_then(|a| serde_json::from_slice(&a).ok())
            .unwrap_or_else(|| {
                *held = None;
                json!({"error": "lost"})
            })
    }

    fn connect(&self) -> Result<Socket, Json> {
        let why = Mutex::new(None);
        let start = || match (self.start)() {
            Ok(true) => Came::Done,
            Ok(false) => Came::Runs,
            Err(e) => {
                *why.lock().unwrap_or_else(PoisonError::into_inner) = Some(e);
                Came::Cannot
            }
        };
        let came = admin::connect(&self.run, &self.data, self.version, &self.own, start);
        came.map_err(|fault| {
            let why = why.into_inner().unwrap_or_else(PoisonError::into_inner);
            match fault {
                Fault::Replaced => json!({"error": "replaced"}),
                Fault::Mute => json!({"error": "mute"}),
                Fault::Unstarted | Fault::None => {
                    why.unwrap_or_else(|| json!({"error": "no_process"}))
                }
            }
        })
    }
}
