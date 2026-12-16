//! One engine typing for the fields of many programs: a desktop has one engine process, and a text service in every
//! program asks it. Only one field is typed in at a time, so there is one [Typist]; a field that takes over starts
//! clean. What each request means is in [youmo_wire::message].

use std::collections::HashMap;
use youmo_board::hardware_keys::{HardwareKeys, Switching};
use youmo_board::hardware_shortcuts::{self as shortcuts, Action, Press};
use youmo_engine::runtime::im;
use youmo_host::key::{KeyStates, KeySyms};
use youmo_typist::typist::{Level, Reply, Typist, to_sink};
use youmo_wire::message::{Answer, Candidate, Envelope, Key, Request, Shown};
use youmo_wire::{PROTO, speaks};

const SHIFTS: [i32; 2] = [0xffe1, 0xffe2];
const CTRLS: [i32; 2] = [0xffe3, 0xffe4];

// what is typed teaches the engine nothing: no message says yet that a field is private
const LEARNS: bool = false;

/// The keys that switch input methods here; the rest of Android's are the system's on this desktop.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Shortcuts {
    /// Shift tapped, Ctrl+Space, Ctrl+Shift.
    All,
    /// Shift tapped alone.
    Shift,
}

// as long as a code gets: each letter past it costs every program more time
const CODE_MOST: usize = 256;

/// A program's field: its text service's number and the field's own there.
type Field = (u64, u32);

struct Client {
    id: u64,
    // the highest number heard
    last: u64,
}

pub struct Desk {
    typist: Typist,
    version: String,
    notes: bool,
    which: Shortcuts,
    keys: HardwareKeys,
    switching: Switching,
    methods: Vec<String>,
    // by connection; a client has one, its last
    clients: HashMap<u32, Client>,
    focus: Option<Field>,
    // a program may ask about one key several times, and each time it is told of again
    seen: Option<Key>,
}

impl Desk {
    /// `version` and `notes` go into the greeting.
    pub fn new(mut typist: Typist, version: &str, notes: bool, which: Shortcuts) -> Result<Desk, String> {
        typist.hardware_paging(true)?;
        typist.set_word_hints(false);
        let keys = HardwareKeys::default();
        let mut switching = keys.switching();
        let methods = vec![im::PINYIN.to_owned(), im::ENGLISH.to_owned()];
        switching.input_method_changed(typist.method(), typist.method(), &methods);
        let (version, clients) = (version.to_owned(), HashMap::new());
        Ok(Desk { typist, version, notes, which, keys, switching, methods, clients, focus: None, seen: None })
    }

    /// The answer to `e`, where it has one. None too for what comes too late or twice, or before a greeting: nobody
    /// waits for that, and the key in it was the program's. `in_front`: whether a connection's program is the one the
    /// user is in, which another cannot take the field from.
    pub fn hear(
        &mut self,
        connection: u32,
        e: &Envelope,
        now_ms: u64,
        in_front: impl Fn(u32) -> bool,
    ) -> Option<Answer> {
        if let Request::Hello { proto, client, .. } = e.request {
            if !speaks(proto) {
                return Some(Answer::Refused { proto: PROTO });
            }
            self.greeted(connection, client, e.seq);
            let (version, chinese) = (self.version.clone(), self.chinese());
            return Some(Answer::Welcome { proto: PROTO, version, chinese, notes: self.notes });
        }
        let client = self.clients.get_mut(&connection)?;
        if e.seq <= client.last || now_ms > e.expires_ms {
            return None;
        }
        client.last = e.seq;
        let id = client.id;
        if let Request::WouldTake { context, .. }
        | Request::Key { context, .. }
        | Request::Seen { context, .. }
        | Request::Focus { context: Some(context), .. }
        | Request::Mode { context: Some(context), .. } = e.request
        {
            let field = (id, context);
            if self.focus.is_none_or(|f| f.0 != id) && !self.yields(connection, &in_front) {
                return match e.request {
                    Request::WouldTake { .. } => Some(Answer::Would(false)),
                    Request::Seen { .. } => None,
                    _ => Some(Answer::Shown(Shown { chinese: self.chinese(), ..Shown::default() })),
                };
            }
            self.take_focus(field);
        }
        let shown = match &e.request {
            Request::WouldTake { key, .. } => return Some(Answer::Would(self.would_take(key))),
            Request::Key { key, .. } => self.key(key),
            Request::Seen { key, .. } => {
                self.note(key);
                return None;
            }
            Request::Pick { context, index, text } if self.focus == Some((id, *context)) => {
                let index = i32::try_from(*index).unwrap_or(i32::MAX);
                self.typist.pick(index, text, LEARNS).map(|r| shown(r, true))
            }
            Request::Focus { context: Some(_), .. } => Ok(self.now()),
            Request::Focus { context: None, .. } if self.focus.is_some_and(|f| f.0 == id) => {
                self.leave();
                Ok(Shown::default())
            }
            Request::Mode { context, .. } if context.is_none() && !self.yields(connection, &in_front) => Ok(self.now()),
            Request::Mode { chinese, .. } if *chinese != self.chinese() => {
                self.switch(Action::Toggle).map(|r| r.map_or_else(|| self.now(), |r| shown(r, false)))
            }
            Request::Mode { .. } => Ok(self.now()),
            Request::Reset { context } if self.focus == Some((id, *context)) => {
                self.typist.reset().map(|r| shown(r, false))
            }
            Request::Pick { .. } | Request::Focus { .. } | Request::Reset { .. } => Ok(Shown::default()),
            Request::Hello { .. } | Request::Note(_) => return None,
        };
        let shown = shown.unwrap_or_else(|failure| {
            // an engine that failed takes nothing, and the next key starts clean
            to_sink(Level::Error, "desk", &failure);
            let _ = self.typist.reset();
            Shown::default()
        });
        Some(Answer::Shown(Shown { chinese: self.chinese(), ..shown }))
    }

    /// The connection ended.
    pub fn gone(&mut self, connection: u32) {
        if let Some(c) = self.clients.remove(&connection)
            && self.focus.is_some_and(|f| f.0 == c.id)
        {
            self.leave();
        }
    }

    pub fn chinese(&self) -> bool {
        self.typist.method() != im::ENGLISH
    }

    /// Whether the connection has greeted.
    pub fn knows(&self, connection: u32) -> bool {
        self.clients.contains_key(&connection)
    }

    /// The time zone's offset now, for the words of dates.
    pub fn set_offset(&self, offset_ms: i32) {
        self.typist.set_offset(offset_ms);
    }

    /// Lets the engine go.
    pub fn close(mut self) {
        let _ = self.typist.close(1_000);
    }

    // a client greeting anew has given up the keys it had out, and what they typed
    fn greeted(&mut self, connection: u32, id: u64, seq: u64) {
        self.clients.retain(|_, c| c.id != id);
        self.clients.insert(connection, Client { id, last: seq });
        if self.focus.is_some_and(|f| f.0 == id) {
            self.leave();
        }
    }

    // Whether the field typed in now goes to `to`, another program: not while its own is in front and `to` is behind.
    fn yields(&self, to: u32, in_front: impl Fn(u32) -> bool) -> bool {
        let held = self.focus.and_then(|f| self.clients.iter().find(|(_, c)| c.id == f.0));
        held.is_none_or(|(&holder, _)| in_front(to) || !in_front(holder))
    }

    fn take_focus(&mut self, field: Field) {
        if self.focus != Some(field) {
            self.leave();
            self.focus = Some(field);
        }
    }

    fn leave(&mut self) {
        self.focus = None;
        self.seen = None;
        // a Shift held from one field to the next is no tap
        self.keys.down(Press { key: shortcuts::Key::Other, repeat: false, ..NO_PRESS }, true);
        let _ = self.typist.reset();
        let _ = self.typist.field("", true, LEARNS);
    }

    fn would_take(&self, key: &Key) -> bool {
        let decision = self.decide(&mut self.keys.clone(), key);
        decision.consumed
            || decision.action.is_some()
            || self.typist.would_take(key.sym, key.states, key.up).unwrap_or(false)
    }

    // past the program already: only the taps and the engine's own note of what went by
    fn note(&mut self, key: &Key) {
        if self.seen != Some(*key) {
            let did = self.press(key);
            self.seen = Some(*key);
            if did.is_ok_and(|s| s.taken || !s.commit.is_empty()) {
                // the answer was wrong: the program has the key, so nothing of it may stay here to be typed again
                to_sink(Level::Error, "desk", "a key it was told is its own was taken");
                let _ = self.typist.reset();
            }
        }
    }

    fn key(&mut self, key: &Key) -> Result<Shown, String> {
        // a program that was told no and gives the key all the same
        if self.seen.take_if(|s| s == key).is_some() {
            return Ok(self.now());
        }
        self.seen = None;
        if self.full(key) {
            return Ok(Shown { taken: true, ..self.now() });
        }
        let would = self.would_take(key);
        let out = self.press(key)?;
        Ok(if would { typed_after(out, key) } else { out })
    }

    // Whether the key would make a code as long as it gets longer. A mark ends one in pinyin, and may be part of a table's.
    fn full(&self, key: &Key) -> bool {
        let now = self.typist.shown_now();
        let codes = |c: char| {
            c.is_ascii_alphabetic()
                || c == '\''
                || im::is_table(self.typist.method()) && !" 0123456789-=".contains(c)
                || !now.aux.is_empty()
        };
        let text = key.states & COMMANDS == 0 && typed(key.sym).is_some_and(codes);
        !key.up && text && now.preedit.chars().count() >= CODE_MOST
    }

    fn press(&mut self, key: &Key) -> Result<Shown, String> {
        let mut keys = self.keys.clone();
        let decision = self.decide(&mut keys, key);
        self.keys = keys;
        let switched = decision.action.map_or(Ok(None), |a| self.switch(a))?;
        if decision.consumed {
            return Ok(Shown { taken: true, ..switched.map_or_else(|| self.now(), |r| shown(r, true)) });
        }
        let (reply, taken) = self.typist.hardware_key(key.sym, key.states, key.up, LEARNS)?;
        let mut out = shown(reply, taken);
        if let Some(before) = switched {
            out.commit.insert_str(0, &before.commit);
        }
        Ok(out)
    }

    fn now(&self) -> Shown {
        shown(self.typist.shown_now(), false)
    }

    fn decide(&self, keys: &mut HardwareKeys, key: &Key) -> shortcuts::Decision {
        let held = |state: i32| key.states & state != 0;
        let which = match key.sym {
            s if SHIFTS.contains(&s) => shortcuts::Key::Shift,
            s if self.which == Shortcuts::All && CTRLS.contains(&s) => shortcuts::Key::Ctrl,
            KeySyms::SPACE if self.which == Shortcuts::All => shortcuts::Key::Space,
            _ => shortcuts::Key::Other,
        };
        if key.up {
            return keys.up(which, key.time_ms, true);
        }
        let (ctrl, shift) = (held(KeyStates::CTRL), held(KeyStates::SHIFT));
        let others = held(KeyStates::ALT | KeyStates::SUPER | KeyStates::SUPER2 | KeyStates::META);
        keys.down(Press { key: which, ctrl, shift, others, repeat: key.repeat, time_ms: key.time_ms }, true)
    }

    // what was typed goes in, as Android's switch puts it
    fn switch(&mut self, action: Action) -> Result<Option<Reply>, String> {
        let Some(to) = self.switching.switch(action, self.typist.method(), &self.methods).map(str::to_owned) else {
            return Ok(None);
        };
        let reply = self.typist.set_method(&to, LEARNS)?;
        self.switching.input_method_changed(&to, &to, &self.methods);
        self.typist.field("", false, LEARNS)?;
        Ok(reply)
    }
}

// what makes a key a command and not a character
const COMMANDS: i32 = KeyStates::CTRL | KeyStates::ALT | KeyStates::SUPER | KeyStates::SUPER2;

const NO_PRESS: Press =
    Press { key: shortcuts::Key::Other, ctrl: false, shift: false, others: false, repeat: false, time_ms: 0 };

fn shown(r: Reply, taken: bool) -> Shown {
    let hint = |i: usize| r.hints.get(i).cloned().unwrap_or_default();
    let candidates = r.candidates.iter().enumerate();
    Shown {
        taken,
        candidates: candidates
            .map(|(i, t)| Candidate { label: ((i + 1) % 10).to_string(), text: t.clone(), comment: hint(i) })
            .collect(),
        commit: r.commit,
        cursor_back: r.cursor_back.max(0) as u32,
        preedit: r.preedit,
        preedit_cursor: r.preedit_cursor.max(0) as u32,
        aux: r.aux,
        highlighted: u32::try_from(r.page_cursor).ok().filter(|_| !r.candidates.is_empty()),
        has_previous: r.has_previous_page,
        has_next: r.has_next_page,
        chinese: false,
        tip: r.tip,
    }
}

// A key the program was told is taken, but that the engine leaves it. Not every program types it then, nor after what
// the engine put in because of it, so its character goes in here.
fn typed_after(mut out: Shown, key: &Key) -> Shown {
    if !out.taken
        && !key.up
        && key.states & COMMANDS == 0
        && let Some(c) = typed(key.sym)
    {
        out.commit.push(c);
        out.taken = true;
    }
    out
}

// the character a key types, the keypad's too
fn typed(sym: i32) -> Option<char> {
    u8::try_from(KeySyms::to_unicode(sym)).ok().filter(|c| (b' '..=b'~').contains(c)).map(char::from)
}

#[cfg(test)]
mod tests;
