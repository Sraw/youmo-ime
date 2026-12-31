//! A talk into the field typed in: what the voice key means, which words go in and when, and what becomes of them where
//! the field, the cursor or the connection goes meanwhile (dev/design/082-desktop-voice.md). The listening itself is
//! another process's, which closes its microphone by itself.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::Duration;

use serde_json::Value;
use youmo_desk_voice::ask::Ask;
use youmo_desk_voice::line::{Manner, Order, Said};
use youmo_host::key::{KeyStates, KeySyms};
use youmo_typist::voice::Language;
use youmo_wire::message::{Key, Piece, Shown, VoiceAsk};

use crate::run::Heard;
use crate::system::Computer;

mod language;
mod process;
pub(crate) use language::Alike;
pub use process::{Limits, Process, run_once};

// as the talk's own status line has it
const PREPARES: &str = "准备中…";

/// Held this long it is no tap, and only then is the microphone opened.
const HOLD_MS: u64 = 250;
/// Between two askings of the text service while there is a talk.
const AGAIN_MS: u32 = 100;
/// Words not yet in the field wait this long for a text service that asks no more.
const FORGET_MS: u64 = 10_000;
/// Characters of one talk; the ten minutes it may last have fewer than half as many.
const MOST: usize = 20_000;
/// Characters of a line above the candidates.
const LINE: usize = 200;

/// The voice key by `desk_voice_key`, a keysym; 0: none. The defaults are written here alone.
pub fn key(computer: Computer, set: &str) -> i32 {
    const CTRL_R: i32 = 0xffe4;
    const ALT_R: i32 = 0xffea;
    let mac = computer == Computer::Mac;
    match set {
        "None" => 0,
        "RightCtrl" => CTRL_R,
        // in Windows' programs an Alt alone opens the menu, and no talk began with it
        "RightAlt" if computer != Computer::Windows => ALT_R,
        // no Mac has a right Control; this is its right Option
        _ if mac => ALT_R,
        _ => CTRL_R,
    }
}

/// Who listens.
pub trait Speech {
    fn order(&mut self, order: Order, now_ms: u64);

    /// What it said since, each with its talk's number.
    fn said(&mut self, now_ms: u64) -> Vec<(u32, Said)>;

    /// What it asked since is answered.
    fn answer(&mut self, _with: &mut dyn FnMut(&Ask) -> Value) {}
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
    // characters of the sentence being said that are in the field already
    skip: usize,
    // characters it may still bring for good
    room: usize,
    status: String,
    numbered: u32,
    asked: u64,
}

/// Words for good not known to be in the field, which may be of a talk before.
struct Waiting {
    field: Field,
    piece: Piece,
    // when that field was asked for last
    asked: u64,
}

impl Talk {
    // the words of one piece more; None: there are none
    fn piece(&mut self, text: String) -> Option<Waiting> {
        if text.is_empty() {
            return None;
        }
        self.numbered += 1;
        let piece = Piece { talk: self.number, number: self.numbered, text };
        Some(Waiting { field: self.field, piece, asked: self.asked })
    }

    fn shows(&self) -> String {
        format!("{}{}", self.kept, self.tail)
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
    // The system's word for whether a key, a keysym, is down. With it neither the key nor the field is taken on the text
    // service's word alone, which a program without leave to listen could give: the microphone is open only for the
    // program the user is in.
    holds: Option<fn(i32) -> bool>,
    front: bool,
    // Its word is good for the key: any program that is not kept from listening could have opened the microphone itself. In
    // front of one raised above the engine the system says of no key that it is down.
    vouched: bool,
    manner: Manner,
    speech: Box<dyn Speech>,
    pressed: Option<Pressed>,
    talk: Option<Talk>,
    talks: u32,
    // the first of a field's is given with every answer there
    pieces: VecDeque<Waiting>,
    // the text service has just told of one
    put: bool,
    // what was said last of the characters left in each field
    left: HashMap<Field, u32>,
    alike: Alike,
}

// What a model wrote is not to act on the field: a line's end is Enter in a terminal, and a mark that turns the text
// shows it as another. One for one, as the characters in the field are counted.
fn plain(text: &str, most: usize) -> String {
    let acts = |c: char| c.is_control() || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    text.chars().take(most).map(|c| if acts(c) { ' ' } else { c }).collect()
}

// The first `n` characters of `text` are gone, and that many fewer are still to go.
fn cut(text: &mut String, n: &mut usize) {
    let gone = text.chars().count().min(*n);
    *text = text.chars().skip(gone).collect();
    *n -= gone;
}

impl Voice {
    /// `now_ms`: talks are numbered on from it, as a text service may remember those of an engine before.
    pub fn new(key: i32, speech: Box<dyn Speech>, now_ms: u64) -> Voice {
        Voice {
            key,
            taps: true,
            holds: None,
            front: false,
            vouched: false,
            manner: Manner::default(),
            speech,
            pressed: None,
            talk: None,
            talks: now_ms as u32,
            pieces: VecDeque::new(),
            put: false,
            left: HashMap::new(),
            alike: Alike::default(),
        }
    }

    /// `language`: the engine's of now, which another may have taken the place of since the last talk.
    pub(crate) fn answer(&mut self, language: &Language) {
        self.speech.answer(&mut |ask| self.alike.answer(language, ask));
    }

    pub fn set_key(&mut self, key: i32) {
        if self.key != key {
            (self.key, self.pressed) = (key, None);
        }
    }

    pub fn set_taps(&mut self, taps: bool) {
        self.taps = taps;
    }

    pub fn set_holds(&mut self, holds: Option<fn(i32) -> bool>) {
        self.holds = holds;
    }

    pub fn set_manner(&mut self, manner: Manner) {
        self.manner = Manner { line: self.manner.line, ..manner };
    }

    /// `front`: whether the program that asks or has the key is the one the user is in; `vouched`: it may
    /// listen itself; `line`: whether its field is a search's, an address's or a number's.
    pub(crate) fn set_there(&mut self, front: bool, vouched: bool, line: bool) {
        (self.front, self.vouched, self.manner.line) = (front, vouched, line);
    }

    fn is_held(&self) -> bool {
        self.holds.is_none_or(|holds| self.front && (self.vouched || holds(self.key)))
    }

    fn is_there(&self) -> bool {
        self.holds.is_none() || self.front
    }

    /// Whether it is listened to, or words are on their way into a field.
    pub(crate) fn talks(&self) -> bool {
        self.pressed.is_some() || self.talk.as_ref().is_some_and(|t| !t.over) || !self.pieces.is_empty()
    }

    // Whether [Voice::key] is to have `key` before the program does, as words go in ahead of it.
    pub(crate) fn wants(&self, field: Field, key: &Key) -> bool {
        self.key != 0 && key.sym == self.key
            || !key.up
                && !key.repeat
                && (self.talk.as_ref().is_some_and(|t| t.field == field && !t.over)
                    || self.pieces.iter().any(|w| w.field == field))
    }

    // The program has `key`, which was not wanted: with the voice key down it is a shortcut, and no talk begins.
    pub(crate) fn passed(&mut self, key: &Key) {
        if !(key.up || key.repeat) {
            self.pressed = None;
        }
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
        if key.sym == KeySyms::ESCAPE {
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
            // Ctrl+Shift, whichever is first, is the system's own switch or a program's
            let alone = self.is_held()
                && key.states & (KeyStates::SHIFT | KeyStates::CTRL | KeyStates::ALT | KeyStates::SUPER) == 0;
            let pressed = alone.then_some(Pressed { field, key_ms: key.time_ms, since: now_ms });
            match self.talk.as_mut().filter(|t| t.field == field && !t.over) {
                Some(talk) if !talk.closed => {
                    talk.closed = true;
                    self.speech.order(Order::Lift, now_ms);
                }
                // no waiting for the last words, and another talk after them
                Some(_) => {
                    self.settle(now_ms);
                    self.pressed = pressed;
                }
                None => self.pressed = pressed,
            }
            return Went::On;
        }
        if let Some(pressed) = self.pressed.take() {
            let tap = key.time_ms.saturating_sub(pressed.key_ms) < HOLD_MS as i64 && pressed.field == field;
            if tap && self.taps && self.is_there() {
                self.begin(field, false, now_ms);
                return Went::Began;
            }
        } else {
            self.lift(field, now_ms);
        }
        Went::On
    }

    fn lift(&mut self, field: Field, now_ms: u64) {
        if self.talk.as_ref().is_some_and(|t| t.held) {
            self.close(field, now_ms);
        }
    }

    // nothing more is listened to, and the last words come
    fn close(&mut self, field: Field, now_ms: u64) {
        if let Some(talk) = self.talk.as_mut().filter(|t| t.field == field && !t.closed && !t.over) {
            talk.closed = true;
            self.speech.order(Order::Lift, now_ms);
        }
    }

    fn begin(&mut self, field: Field, held: bool, now_ms: u64) {
        self.talks = self.talks.wrapping_add(1);
        self.speech.order(Order::Begin(self.talks, self.manner), now_ms);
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
            room: MOST,
            // its process, till it says so itself: the user is not to speak yet, for as long as it takes to start
            status: PREPARES.into(),
            numbered: 0,
            asked: now_ms,
        });
    }

    // what shows goes in as it is, and the talk is over
    fn settle(&mut self, now_ms: u64) {
        let Some(talk) = self.talk.as_mut().filter(|t| !t.over) else { return };
        let shows = talk.shows();
        self.pieces.extend(talk.piece(shows));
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
            if self.is_held() {
                self.begin(field, true, now_ms);
                return (true, None);
            }
        }
        if ask.end {
            self.close(field, now_ms);
        }
        self.pieces.iter_mut().filter(|w| w.field == field).for_each(|w| w.asked = now_ms);
        let first = self.pieces.iter().position(|w| w.field == field);
        let first = first.filter(|at| ask.put == Some((self.pieces[*at].piece.talk, self.pieces[*at].piece.number)));
        let put = first.and_then(|at| self.pieces.remove(at)).map(|w| w.piece.text);
        self.put = put.is_some();
        let left = ask.left.wrapping_sub(self.left.insert(field, ask.left).unwrap_or(ask.left));
        self.trim(field, left as usize);
        let there = self.is_there();
        let Some(talk) = self.talk.as_mut().filter(|t| t.field == field) else { return (false, put) };
        talk.asked = now_ms;
        if !talk.over {
            if there {
                self.speech.order(Order::Asked, now_ms);
            }
            if ask.clicked && talk.held {
                self.settle(now_ms);
            }
        }
        if ask.down == Some(false) {
            self.lift(field, now_ms);
        }
        (false, put)
    }

    // The first `n` characters not known to be in the field are, by another hand.
    fn trim(&mut self, field: Field, mut n: usize) {
        self.pieces.iter_mut().filter(|w| w.field == field).for_each(|w| cut(&mut w.piece.text, &mut n));
        self.pieces.retain(|w| !w.piece.text.is_empty());
        if let Some(talk) = self.talk.as_mut().filter(|t| t.field == field && !t.over) {
            cut(&mut talk.kept, &mut n);
            // of a sentence still being said more may be there than is known of here
            talk.skip += n;
            cut(&mut talk.tail, &mut n);
        }
    }

    // what was said since; a talk nobody asks after is forgotten
    pub(crate) fn turn(&mut self, now_ms: u64) {
        if self.pressed.as_ref().is_some_and(|p| now_ms.saturating_sub(p.since) >= FORGET_MS) {
            self.pressed = None;
        }
        self.hears(now_ms);
        self.pieces.retain(|w| now_ms.saturating_sub(w.asked) < FORGET_MS);
    }

    fn hears(&mut self, now_ms: u64) {
        let said = self.speech.said(now_ms);
        let Some(talk) = &mut self.talk else { return };
        for (number, said) in said {
            if number != talk.number || talk.over {
                continue;
            }
            match said {
                Said::Here | Said::Mic(true) => {}
                Said::Mic(false) => talk.closed = true,
                Said::Status(status) => talk.status = plain(&status, LINE),
                Said::Tail(tail) => {
                    talk.tail = plain(&tail, talk.room);
                    let mut there = talk.skip;
                    cut(&mut talk.tail, &mut there);
                }
                Said::Piece(text) => {
                    let mut text = plain(&text, talk.room);
                    talk.room -= text.chars().count();
                    cut(&mut text, &mut std::mem::take(&mut talk.skip));
                    talk.tail.clear();
                    if talk.held {
                        talk.kept += &text;
                    } else {
                        self.pieces.extend(talk.piece(text));
                    }
                }
                Said::Over(notice) => {
                    let kept = std::mem::take(&mut talk.kept);
                    self.pieces.extend(talk.piece(kept));
                    talk.tail.clear();
                    (talk.over, talk.notice) = (true, plain(&notice, LINE));
                }
            }
        }
        if now_ms.saturating_sub(talk.asked) >= FORGET_MS {
            self.quit(now_ms);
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
        self.pieces.retain(|w| w.field != field);
        if self.talk.as_ref().is_some_and(|t| t.field == field)
            || self.pressed.as_ref().is_some_and(|p| p.field == field)
        {
            self.quit(now_ms);
        }
    }

    // nothing more of the talk goes anywhere
    fn quit(&mut self, now_ms: u64) {
        self.pressed = None;
        if self.talk.take().is_some_and(|t| !t.over) {
            self.speech.order(Order::Stop, now_ms);
        }
    }

    // `shown` in `field` with the talk's part
    pub(crate) fn told(&mut self, field: Field, shown: &mut Shown, now_ms: u64) {
        if let Some(pressed) = self.pressed.as_ref().filter(|p| p.field == field) {
            let left = HOLD_MS.saturating_sub(now_ms.saturating_sub(pressed.since));
            let voice = shown.voice.get_or_insert_default();
            (voice.again_ms, voice.key) = ((left as u32).max(1), self.key);
        }
        let acknowledged = std::mem::take(&mut self.put);
        let mut lasts = false;
        if let Some(talk) = self.talk.as_mut().filter(|t| t.field == field) {
            lasts = !talk.over;
            if lasts {
                shown.preedit = talk.shows();
                shown.preedit_cursor = shown.preedit.encode_utf16().count() as u32;
                shown.aux.clone_from(&talk.status);
                shown.tip.clear();
            } else {
                if !talk.notice.is_empty() {
                    shown.tip = std::mem::take(&mut talk.notice);
                }
                self.talk = None;
            }
        }
        let piece = self.pieces.iter().find(|w| w.field == field).map(|w| w.piece.clone());
        if !lasts && piece.is_none() {
            return;
        }
        let voice = shown.voice.get_or_insert_default();
        voice.key = self.key;
        (voice.spoken, voice.lasts) = (lasts && !shown.preedit.is_empty(), lasts);
        // one after another without a wait, but not to a program that takes none
        voice.again_ms = if piece.is_some() && acknowledged { 1 } else { AGAIN_MS };
        voice.piece = piece;
    }
}

/// Where the process that listens is, and how it is run.
#[derive(Clone, Debug)]
pub struct Listener {
    pub program: PathBuf,
    pub args: Vec<String>,
    /// Told of it once it runs, for a system that has it end with the engine by itself.
    pub runs: fn(&std::process::Child),
    /// [run_once], or the system's own where the standard library's start holds up this process's others.
    pub runs_once: fn(&Listener, Duration),
    /// To the engine, which may be waiting for a key as something is asked of it.
    pub wakes: Sender<Heard>,
}

impl Listener {
    pub fn new(program: PathBuf, args: Vec<String>, wakes: Sender<Heard>) -> Listener {
        Listener { program, args, runs: |_| {}, runs_once: run_once, wakes }
    }
}

#[cfg(test)]
mod tests;
