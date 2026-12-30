//! The engine's process, asked over its management door.

use serde_json::{Value as Json, json};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PIPE_BUSY};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::core::{Error, Result};
use youmo_win_common::engine::{ENGINE, file, refused, whose};
use youmo_win_common::installed;
use youmo_win_common::now_ms;
use youmo_win_common::pipe::{self, End, FOREVER};
use youmo_win_common::place::{Door, Place};
use youmo_win_common::task::start;
use youmo_win_common::who::{self, Token};
use youmo_wire::long;

// an engine that is to open first takes a few seconds on a slow disk
const START_MS: u64 = 15_000;
const RESTART_MS: u64 = 2_000;
const SEND_MS: u64 = 5_000;

#[derive(Default)]
pub struct Engine(Mutex<Option<End>>);

impl Engine {
    /// The answer to `ask`; `{"error": "no_process"}` where there is no engine to ask, `lost` where it ended before it
    /// answered.
    pub fn ask(&self, ask: &Json) -> Json {
        let message = ask.to_string();
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        // an end kept from before may be of an engine that is gone, as the sending tells
        let sent = |end: &mut End| long::send(end, message.as_bytes(), SEND_MS);
        if held.as_mut().and_then(sent).is_none() {
            *held = match connect() {
                Ok(end) => Some(end),
                Err(e) => return json!({"error": "no_process", "why": e.to_string()}),
            };
            if held.as_mut().and_then(sent).is_none() {
                *held = None;
                return json!({"error": "lost"});
            }
        }
        let answer = held.as_mut().and_then(|end| long::receive(end, FOREVER));
        answer
            .and_then(|a| serde_json::from_slice(&a).ok())
            .unwrap_or_else(|| {
                *held = None;
                json!({"error": "lost"})
            })
    }
}

fn connect() -> Result<End> {
    let token = Token::own()?;
    let user = token.user()?;
    // SAFETY: no arguments.
    let ours = file(&who::process(unsafe { GetCurrentProcessId() })?)?;
    let until = now_ms() + START_MS;
    let mut start_at = 0;
    loop {
        // read anew each time: another engine has another name
        let place = Place::read(Door::Managing);
        let opened = place
            .as_ref()
            .map_or(Err(ERROR_FILE_NOT_FOUND.into()), |p| pipe::open(&p.pipe));
        match (opened, place) {
            (Ok(end), Some(place)) => return whose(&end, &place, &user, Some(&ours)).map(|()| end),
            (Err(e), _) if e.code() == ERROR_PIPE_BUSY.to_hresult() && now_ms() < until => {}
            (Err(e), _) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() && now_ms() < until => {
                if now_ms() >= start_at {
                    if start(&user).is_err() {
                        // with no task to start it, as a child: this program has no more rights than the engine is to
                        installed::command("engine", ENGINE)
                            .ok_or_else(refused)?
                            .spawn()
                            .map_err(Error::from)?;
                    }
                    start_at = now_ms() + RESTART_MS;
                }
            }
            (Err(e), _) => return Err(e),
            (Ok(_), None) => return Err(refused()),
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
