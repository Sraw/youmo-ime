//! A talk into the field typed in: what the voice key means, which words go in and when, and what becomes of them where
//! the field, the cursor or the connection goes meanwhile (dev/design/082-desktop-voice.md). The listening itself is
//! another process's, which closes its microphone by itself.

use std::collections::VecDeque;
use std::path::PathBuf;

use youmo_desk_voice::line::{Order, Said};
use youmo_wire::message::{Key, Piece, Shown, VoiceAsk};

use crate::system::Computer;

mod process;
pub use process::Process;

/// Held this long it is no tap, and only then is the microphone opened.
const HOLD_MS: u64 = 250;
/// Between two askings of the text service while there is a talk.
const AGAIN_MS: u32 = 100;
/// Words not yet in the field wait this long for a text service that asks no more.
const FORGET_MS: u64 = 10_000;

/// The voice key where the user set no other: the only place it is written.
pub fn default_key(computer: Computer) -> i32 {
    const CTRL_R: i32 = 0xffe4;
    const ALT_R: i32 = 0xffea;
    match computer {
        Computer::Windows | Computer::Linux => CTRL_R,
        // no Mac has a right Control; this is its right Option
        Computer::Mac => ALT_R,
    }
}

/// Who listens.
pub trait Speech {
    fn order(&mut self, order: Order, now_ms: u64);

    /// What it said since, each with its talk's number.
    fn said(&mut self, now_ms: u64) -> Vec<(u32, Said)>;
}

type Field = (u64, u32);

/// What a key was to the talk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Went {
    /// The key is as any.
    On,
    /// A talk began: what was being typed goes in as at a switch of the mode.
    Began,
    /// Esc put the talk away, and is the program's no more.
    Dropped,
}

struct Pressed {
    field: Field,
    // by the key's clock and by this one
    key_ms: i64,
    since: u64,
}

struct Talk {
    number: u32,
    field: Field,
    // the key is down, and nothing goes in before it is up; else sentences go in as they are said
    held: bool,
    // nothing more is listened to
    closed: bool,
    over: bool,
    notice: String,
    // said for good while held
    kept: String,
    tail: String,
    // characters of the sentence being said that are in the field already, and what the text service last said of such
    skip: usize,
    left: Option<u32>,
    status: String,
    // not known to be in the field, the first one given with every answer
    pieces: VecDeque<Piece>,
    numbered: u32,
    asked: u64,
}

impl Talk {
    fn put(&mut self, text: String) {
        if !text.is_empty() {
            self.numbered += 1;
            self.pieces.push_back(Piece { talk: self.number, number: self.numbered, text });
        }
    }

    fn shows(&self) -> String {
        format!("{}{}", self.kept, self.tail)
    }

    // The first `n` characters not known to be in the field are, by another hand.
    fn trim(&mut self, mut n: usize) {
        let mut cut = |text: &mut String| {
            let all = text.chars().count();
            let gone = n.min(all);
            *text = text.chars().skip(gone).collect();
            n -= gone;
        };
        self.pieces.iter_mut().for_each(|p| cut(&mut p.text));
        cut(&mut self.kept);
        let before = self.tail.chars().count();
        cut(&mut self.tail);
        // of a sentence still being said more may be there than is known of here
        self.skip += before - self.tail.chars().count() + n;
        self.pieces.retain(|p| !p.text.is_empty());
    }

    fn forget_shown(&mut self) {
        self.kept.clear();
        self.tail.clear();
    }
}

pub struct Voice {
    // a keysym; 0: none
    key: i32,
    // a tap begins a talk: not with a screen reader, whose users tap Ctrl to silence it
    taps: bool,
    speech: Box<dyn Speech>,
    pressed: Option<Pressed>,
    talk: Option<Talk>,
    talks: u32,
}

impl Voice {
    /// `now_ms`: talks are numbered on from it, as a text service may remember those of an engine before.
    pub fn new(key: i32, speech: Box<dyn Speech>, now_ms: u64) -> Voice {
        Voice { key, taps: true, speech, pressed: None, talk: None, talks: now_ms as u32 }
    }

    pub fn set_taps(&mut self, taps: bool) {
        self.taps = taps;
    }

    // `key` was pressed or let go in `field`, whoever has it
    pub(crate) fn key(&mut self, field: Field, key: &Key, now_ms: u64) -> Went {
        if self.key != 0 && key.sym == self.key {
            return self.own_key(field, key, now_ms);
        }
        if key.up || key.repeat {
            return Went::On;
        }
        // with another it is that one's
        self.pressed = None;
        let Some(talk) = self.talk.as_mut().filter(|t| t.field == field && !t.over) else { return Went::On };
        if key.sym == youmo_host::key::KeySyms::ESCAPE {
            talk.forget_shown();
            self.settle(now_ms);
            return Went::Dropped;
        }
        self.settle(now_ms);
        Went::On
    }

    fn own_key(&mut self, field: Field, key: &Key, now_ms: u64) -> Went {
        if key.repeat {
            return Went::On;
        }
        if !key.up {
            match self.talk.as_mut().filter(|t| t.field == field && !t.over) {
                Some(talk) if !talk.closed => {
                    talk.closed = true;
                    self.speech.order(Order::Lift, now_ms);
                }
                // no waiting for the last words, and another talk after them
                Some(_) => {
                    self.settle(now_ms);
                    self.pressed = Some(Pressed { field, key_ms: key.time_ms, since: now_ms });
                }
                None => self.pressed = Some(Pressed { field, key_ms: key.time_ms, since: now_ms }),
            }
            return Went::On;
        }
        if let Some(pressed) = self.pressed.take() {
            let tap = key.time_ms.saturating_sub(pressed.key_ms) < HOLD_MS as i64 && pressed.field == field;
            if tap && self.taps {
                self.begin(field, false, now_ms);
                return Went::Began;
            }
        } else {
            self.lift(field, now_ms);
        }
        Went::On
    }

    fn lift(&mut self, field: Field, now_ms: u64) {
        if let Some(talk) = self.talk.as_mut().filter(|t| t.field == field && t.held && !t.closed && !t.over) {
            talk.closed = true;
            self.speech.order(Order::Lift, now_ms);
        }
    }

    fn begin(&mut self, field: Field, held: bool, now_ms: u64) {
        self.talks = self.talks.wrapping_add(1);
        self.speech.order(Order::Begin(self.talks), now_ms);
        self.talk = Some(Talk {
            number: self.talks,
            field,
            held,
            closed: false,
            over: false,
            notice: String::new(),
            kept: String::new(),
            tail: String::new(),
            skip: 0,
            left: None,
            status: String::new(),
            pieces: VecDeque::new(),
            numbered: 0,
            asked: now_ms,
        });
    }

    // what shows goes in as it is, and the talk is over
    fn settle(&mut self, now_ms: u64) {
        let Some(talk) = self.talk.as_mut().filter(|t| !t.over) else { return };
        let shows = talk.shows();
        talk.put(shows);
        talk.forget_shown();
        talk.over = true;
        self.speech.order(Order::Stop, now_ms);
    }

    /// The text service asks for `field`. The first is whether a talk began, the second the piece now known to be in the
    /// field.
    pub(crate) fn asked(&mut self, field: Field, ask: &VoiceAsk, now_ms: u64) -> (bool, Option<String>) {
        if ask.clicked || ask.down == Some(false) {
            // with a click it is the click's, and one that is up without a word was let go and not tapped
            self.pressed = None;
        }
        if self.pressed.as_ref().is_some_and(|p| p.field == field && now_ms.saturating_sub(p.since) >= HOLD_MS) {
            self.pressed = None;
            self.begin(field, true, now_ms);
            return (true, None);
        }
        let Some(talk) = self.talk.as_mut().filter(|t| t.field == field) else { return (false, None) };
        talk.asked = now_ms;
        let first = talk.pieces.front().map(|p| (p.talk, p.number));
        let put = if first.is_some() && first == ask.put { talk.pieces.pop_front().map(|p| p.text) } else { None };
        let left = ask.left.wrapping_sub(talk.left.replace(ask.left).unwrap_or(ask.left));
        talk.trim(left as usize);
        if !talk.over {
            self.speech.order(Order::Asked, now_ms);
            if ask.clicked && talk.held {
                self.settle(now_ms);
            }
        }
        if ask.down == Some(false) {
            self.lift(field, now_ms);
        }
        (false, put)
    }

    // what was said since; a talk nobody asks after is forgotten
    pub(crate) fn turn(&mut self, now_ms: u64) {
        if self.pressed.as_ref().is_some_and(|p| now_ms.saturating_sub(p.since) >= FORGET_MS) {
            self.pressed = None;
        }
        let said = self.speech.said(now_ms);
        let Some(talk) = &mut self.talk else { return };
        for (number, said) in said {
            if number != talk.number || talk.over {
                continue;
            }
            match said {
                Said::Here | Said::Mic(true) => {}
                Said::Mic(false) => talk.closed = true,
                Said::Status(status) => talk.status = status,
                Said::Tail(tail) => talk.tail = tail.chars().skip(talk.skip).collect(),
                Said::Piece(text) => {
                    let text: String = text.chars().skip(std::mem::take(&mut talk.skip)).collect();
                    talk.tail.clear();
                    if talk.held {
                        talk.kept += &text;
                    } else {
                        talk.put(text);
                    }
                }
                Said::Over(notice) => {
                    let kept = std::mem::take(&mut talk.kept);
                    talk.put(kept);
                    talk.tail.clear();
                    (talk.over, talk.notice) = (true, notice);
                }
            }
        }
        if now_ms.saturating_sub(talk.asked) >= FORGET_MS {
            self.drop(now_ms);
        }
    }

    /// The user is in no field, or another than `to`: what was underlined is the text service's to leave there and to tell
    /// of, and what it never had waits a while for that field alone.
    pub(crate) fn left(&mut self, to: Option<Field>, now_ms: u64) {
        if self.pressed.as_ref().is_some_and(|p| Some(p.field) != to) {
            self.pressed = None;
        }
        if let Some(talk) = self.talk.as_mut().filter(|t| Some(t.field) != to) {
            talk.notice.clear();
            self.settle(now_ms);
        }
    }

    /// `field` is a password's now: nothing goes into it.
    pub(crate) fn drop_in(&mut self, field: Field, now_ms: u64) {
        if self.talk.as_ref().is_some_and(|t| t.field == field)
            || self.pressed.as_ref().is_some_and(|p| p.field == field)
        {
            self.drop(now_ms);
        }
    }

    // nothing of it goes anywhere
    fn drop(&mut self, now_ms: u64) {
        self.pressed = None;
        if self.talk.take().is_some_and(|t| !t.over) {
            self.speech.order(Order::Stop, now_ms);
        }
    }

    // `shown` in `field` with the talk's part
    pub(crate) fn told(&mut self, field: Field, shown: &mut Shown, now_ms: u64) {
        if let Some(pressed) = self.pressed.as_ref().filter(|p| p.field == field) {
            let left = HOLD_MS.saturating_sub(now_ms.saturating_sub(pressed.since));
            shown.voice.get_or_insert_default().again_ms = (left as u32).max(1);
        }
        let Some(talk) = self.talk.as_mut().filter(|t| t.field == field) else { return };
        if !talk.over {
            shown.preedit = talk.shows();
            shown.preedit_cursor = shown.preedit.encode_utf16().count() as u32;
            shown.aux.clone_from(&talk.status);
        } else if !talk.notice.is_empty() && shown.tip.is_empty() {
            shown.tip = std::mem::take(&mut talk.notice);
        }
        if talk.over && talk.pieces.is_empty() {
            self.talk = None;
            return;
        }
        let voice = shown.voice.get_or_insert_default();
        voice.spoken = !talk.over && !shown.preedit.is_empty();
        voice.piece = talk.pieces.front().cloned();
        // those after it wait for nothing but its being there
        voice.again_ms = if talk.pieces.is_empty() { AGAIN_MS } else { 1 };
    }
}

/// Where the process that listens is, and how it is run.
#[derive(Clone, Debug)]
pub struct Listener {
    pub program: PathBuf,
    pub args: Vec<String>,
}

#[cfg(test)]
mod tests;
