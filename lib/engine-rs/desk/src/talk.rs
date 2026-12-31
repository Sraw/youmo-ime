//! One connection's say, from its first message to its last, over whatever pipe the platform has.

use crate::manage::Answered;
use crate::run::Heard;
use serde_json::Value as Json;
use std::sync::mpsc::{Sender, channel};
use youmo_wire::link::{FOREVER, Pipe};
use youmo_wire::long;
use youmo_wire::message::{Answer, Envelope, Request};

/// For the greeting, which a caller sends at once.
pub const GREETING_MS: u64 = 5_000;
// for an answer to be read
const ANSWER_MS: u64 = 1_000;
const LONG_ANSWER_MS: u64 = 5_000;

/// Who is at the other end of a typing connection.
#[derive(Clone, Copy, Debug)]
pub struct Caller {
    pub connection: u32,
    pub process: u32,
    /// In a sandbox, or not known to be an ordinary program ([Desk::hear](crate::Desk::hear)).
    pub sandboxed: bool,
    /// Known to be neither, by the system's own word: its keys are taken as it tells of them.
    pub vouched: bool,
}

/// Until the caller ends it or says what it may not. Each message is dealt with before the next is read, answered or
/// not, so a caller has no more than one waiting. `heard`: told of each as it comes.
pub fn typing(
    pipe: &mut impl Pipe,
    caller: Caller,
    to_engine: &Sender<Heard>,
    now_ms: fn() -> u64,
    heard: impl Fn(),
) -> Option<()> {
    let Caller { connection, process, sandboxed, vouched } = caller;
    let until = now_ms() + GREETING_MS;
    let mut greeted = false;
    loop {
        let wait = if greeted { FOREVER } else { until.checked_sub(now_ms())? };
        let envelope = Envelope::read(&pipe.receive(wait)?)?;
        heard();
        if matches!(envelope.request, Request::Hello { .. }) == greeted {
            return None;
        }
        let (reply, answered) = channel();
        to_engine.send(Heard::Said { connection, process, sandboxed, vouched, envelope, reply }).ok()?;
        if let Ok(reply) = answered.recv() {
            greeted = true;
            pipe.send(&reply.frame(), ANSWER_MS)?;
            if matches!(reply.answer, Answer::Refused { .. }) {
                return None;
            }
        }
    }
}

/// The settings program's: one request after another, each answered before the next is read.
pub fn managing(pipe: &mut impl Pipe, to_engine: &Sender<Heard>) -> Option<()> {
    loop {
        let ask: Json = serde_json::from_slice(&long::receive(pipe, FOREVER)?).ok()?;
        let (reply, answered) = channel();
        to_engine.send(Heard::Asked { ask, reply }).ok()?;
        let answer = match answered.recv().ok()? {
            Answered::Now(answer) => answer,
            Answered::Later(work) => work(),
        };
        long::send(pipe, answer.to_string().as_bytes(), LONG_ANSWER_MS)?;
    }
}
