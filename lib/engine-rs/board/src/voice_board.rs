// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 悬浮语音键盘: when it shows, what a finger on its 说话 key and the keys pressed beside a talk do, the mark put over the
//! talk's own, 撤销 of what was said, its four slots, and its place. The platforms draw it and do what is answered.

use std::collections::VecDeque;

use youmo_scene::keys::scroll_defaults::ScrollItem;

use crate::field::EditorTraits;
use crate::floating::{self, Spot};
use crate::shortcut::{Group, KeyCommand, MAX_TEXT, clip, escape, unescape};

/// Lifted sooner, the press was a tap: the talk goes on with no finger.
pub const TAP_MS: i64 = 300;
/// Up or down off where it was pressed, the finger cancels. Not a share of the board: a quarter of so low a one is a
/// hand's tremble. Down too: at the top of the screen there is nowhere up.
pub const CANCEL_DP: f32 = 72.0;

/// What the board is asked to show over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Situation {
    /// The user has it open.
    pub on: bool,
    /// The ordinary keyboard stands in for it while a panel is open.
    pub aside: bool,
    pub voice_pack: bool,
    pub text_pack: bool,
    /// Typed on with the screen's keyboard.
    pub on_screen: bool,
}

pub fn shown(s: Situation, field: &EditorTraits) -> bool {
    s.on && !s.aside
        && s.voice_pack
        && s.text_pack
        && s.on_screen
        && !field.is_password
        && !field.is_number
        && field.number.is_none()
}

/// What the platform does, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// The microphone, at once: whether it is held or tapped is not known yet.
    Start,
    /// A tap: what is settled is typed as it is said from here (`VoiceEvent::GoesOn`).
    GoesOn,
    /// The finger went to where a lift cancels (true), or came back.
    Zone(bool),
    /// The tail heard out, what was said typed once recognized.
    Finish,
    /// What shows is typed at once, nothing more recognized.
    TypeShown,
    /// Another app took the sound: no tail, what was said still typed.
    StopNow,
    /// The tail ends now, what was said is still typed.
    Cut,
    /// Nothing typed.
    Drop,
    /// The key pressed, by the number the platform gave it.
    Key(i32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Idle,
    /// Held or tapped, not known yet.
    Pressed,
    Held,
    /// Held, where a lift cancels.
    Cancel,
    Tapped,
    /// 识别中: what was said is still to be typed.
    Ending,
}

#[derive(Debug, Default)]
pub struct Talk {
    state: State,
    since: i64,
    /// Pressed while what was said is still to come: done after it, or ⌫ would delete what stood before.
    queued: VecDeque<i32>,
}

impl Talk {
    pub fn state(&self) -> State {
        self.state
    }

    pub fn down(&mut self, now: i64) -> Option<Act> {
        match self.state {
            State::Idle => {
                self.state = State::Pressed;
                self.since = now;
                Some(Act::Start)
            }
            State::Tapped => {
                self.state = State::Ending;
                Some(Act::TypeShown)
            }
            State::Ending => Some(Act::Cut),
            State::Pressed | State::Held | State::Cancel => None,
        }
    }

    /// The clock at [TAP_MS] after the press, for the key's words.
    pub fn tick(&mut self, now: i64) {
        if self.state == State::Pressed && now - self.since >= TAP_MS {
            self.state = State::Held;
        }
    }

    /// `dy` dp from where it was pressed. Sideways counts for nothing.
    pub fn moved(&mut self, dy: f32, now: i64) -> Option<Act> {
        self.tick(now);
        let away = dy.abs() >= CANCEL_DP;
        match self.state {
            State::Pressed | State::Held if away => {
                self.state = State::Cancel;
                Some(Act::Zone(true))
            }
            State::Cancel if !away => {
                self.state = State::Held;
                Some(Act::Zone(false))
            }
            _ => None,
        }
    }

    pub fn up(&mut self, now: i64) -> Option<Act> {
        self.tick(now);
        if self.state == State::Pressed {
            self.state = State::Tapped;
            return Some(Act::GoesOn);
        }
        self.let_go()
    }

    /// The touch taken by the system: as a lift, never as a tap, or the microphone would stay on with nobody's finger.
    pub fn let_go(&mut self) -> Option<Act> {
        match self.state {
            State::Pressed | State::Held => {
                self.state = State::Ending;
                Some(Act::Finish)
            }
            State::Cancel => {
                self.state = State::Ending;
                Some(Act::Drop)
            }
            State::Idle | State::Tapped | State::Ending => None,
        }
    }

    /// Nothing heard for long, or no finger to hold for (a screen reader's double tap is [Talk::tapped]).
    pub fn quiet(&mut self) -> Option<Act> {
        (self.state == State::Tapped).then(|| {
            self.state = State::Ending;
            Act::Finish
        })
    }

    /// A screen reader's double tap: starts it, and ends it.
    pub fn tapped(&mut self, now: i64) -> Vec<Act> {
        self.down(now).into_iter().chain(self.up(now)).collect()
    }

    pub fn interrupted(&mut self) -> Option<Act> {
        match self.state {
            State::Pressed | State::Held | State::Tapped => {
                self.state = State::Ending;
                Some(Act::StopNow)
            }
            State::Cancel => self.let_go(),
            // the tail would record what took the sound
            State::Ending => Some(Act::Cut),
            State::Idle => None,
        }
    }

    /// Another key of the board.
    pub fn key(&mut self, key: i32) -> Option<Act> {
        match self.state {
            State::Idle => Some(Act::Key(key)),
            State::Tapped => {
                self.state = State::Ending;
                self.queued.push_back(key);
                Some(Act::TypeShown)
            }
            State::Ending => {
                self.queued.push_back(key);
                Some(Act::Cut)
            }
            // a second finger while one holds
            State::Pressed | State::Held | State::Cancel => None,
        }
    }

    /// The talk is over, what was said in the field: the keys that waited for it.
    pub fn ended(&mut self) -> Vec<Act> {
        self.state = State::Idle;
        self.queued.drain(..).map(Act::Key).collect()
    }

    /// The field left or the keyboard put away: the keys that waited were for it. What was heard is the platform's to
    /// type, but where a lift would cancel (true).
    pub fn left(&mut self) -> bool {
        self.queued.clear();
        self.state == State::Cancel
    }
}

const ENDS: &str = "。？！…，.?!,";
const REPLACED: &str = "。.，";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Undone {
    /// UTF-16 units before the cursor.
    pub delete: usize,
    /// The text the talk was said over.
    pub put: String,
}

/// What the last talk put into the field. In memory only, a private field's too: 撤销 shows how much, never what.
#[derive(Debug, Default)]
pub struct Said {
    text: String,
    /// What was selected as its first words went in.
    over: String,
    /// Past [crate::last_commit::MAX_CHARS]: no taking back.
    long: bool,
}

impl Said {
    /// A talk begins, `selected` in the field.
    pub fn began(&mut self, selected: &str) {
        *self = Self { over: selected.into(), ..Self::default() };
    }

    /// A stretch of it went in.
    pub fn told(&mut self, text: &str) {
        self.long |= self.text.chars().count() + text.chars().count() > crate::last_commit::MAX_CHARS;
        if self.long {
            self.text.clear();
        } else {
            self.text.push_str(text);
        }
    }

    /// Anything else done to the field, or another field.
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// The characters to say were typed, marks and spaces not counted; none where there is nothing to take back.
    pub fn count(&self) -> Option<usize> {
        (!self.text.is_empty()).then(|| self.text.chars().filter(|c| c.is_alphanumeric()).count())
    }

    /// How much is to be read before the cursor for [Said::undo] and [Said::mark], in UTF-16 units.
    pub fn units(&self) -> usize {
        self.text.encode_utf16().count()
    }

    /// None where the text before the cursor is no longer what was said.
    pub fn undo(&mut self, before: &str) -> Option<Undone> {
        let whole = !self.text.is_empty() && before.ends_with(&self.text);
        let put = std::mem::take(&mut self.over);
        let delete = self.units();
        self.forget();
        whole.then_some(Undone { delete, put })
    }

    /// Whether `slot`, tapped right after the talk, goes in place of the mark it ended with: 「明天见。」 and ？ are
    /// 「明天见？」.
    pub fn mark(&self, slot: &str, before: &str) -> bool {
        let mut chars = slot.chars();
        let mark = matches!((chars.next(), chars.next()), (Some(c), None) if ENDS.contains(c));
        mark && !self.text.is_empty() && self.text.ends_with(|c| REPLACED.contains(c)) && before.ends_with(&self.text)
    }
}

pub const SLOTS: usize = 4;
const HEADER: &str = "@1";

fn defaults() -> [ScrollItem; SLOTS] {
    let text = |t: &str| ScrollItem::Text { text: t.into(), as_is: true };
    [text("，"), text("。"), text("？"), ScrollItem::Command(KeyCommand::Clipboard.key().into())]
}

/// The four slots as stored: a line each, `t|` a text or `c|` a command's key, one this version does not know kept.
/// Not of this version's writing, or not four: the defaults.
pub fn slots(raw: &str) -> [ScrollItem; SLOTS] {
    let mut lines = raw.lines();
    if lines.next() != Some(HEADER) {
        return defaults();
    }
    let items: Vec<ScrollItem> = lines
        .filter_map(|l| match l.split_once('|')? {
            ("t", text) => Some(ScrollItem::Text { text: unescape(text), as_is: true }),
            ("v", text) => Some(ScrollItem::Variables(unescape(text))),
            ("c", key) => Some(ScrollItem::Command(key.into())),
            _ => None,
        })
        .filter(|i| !matches!(i, ScrollItem::Text { text, .. } | ScrollItem::Variables(text) if text.is_empty()))
        .collect();
    items.try_into().unwrap_or_else(|_| defaults())
}

/// `raw` with slot `at` set; empty where the four are the defaults again.
pub fn with_slot(raw: &str, at: usize, item: ScrollItem) -> String {
    let mut items = slots(raw);
    let Some(slot) = items.get_mut(at) else { return raw.into() };
    *slot = match item {
        // typed as it is, never by the punctuation in use
        ScrollItem::Text { text, .. } => ScrollItem::Text { text: clip(&text, MAX_TEXT).into(), as_is: true },
        ScrollItem::Variables(text) => ScrollItem::Variables(clip(&text, MAX_TEXT).into()),
        command => command,
    };
    if items == defaults() {
        return String::new();
    }
    let line = |i: &ScrollItem| match i {
        ScrollItem::Variables(text) => format!("v|{}", escape(text)),
        ScrollItem::Text { text, .. } => format!("t|{}", escape(text)),
        ScrollItem::Command(key) => format!("c|{key}"),
    };
    items.iter().fold(HEADER.to_owned(), |all, i| all + "\n" + &line(i))
}

/// The commands a slot is offered: none of the board's own doing, nor those that need the letters' keys or candidates.
pub fn offered(command: KeyCommand) -> bool {
    command.group() != Group::Stroke
        && command.candidate().is_none()
        && !matches!(
            command,
            KeyCommand::Voice
                | KeyCommand::VoiceBoard
                | KeyCommand::SwipeSelect
                | KeyCommand::Toolbar
                | KeyCommand::Handwriting
                | KeyCommand::Chaizi
        )
}

/// What opens in the keys' place, too large for the board: the ordinary keyboard comes for it, and goes with it.
pub fn stands_aside(command: KeyCommand) -> bool {
    command.group() == Group::Panel || matches!(command, KeyCommand::ChooseKeyboard | KeyCommand::EditMenu)
}

pub const HEIGHT_DP: i32 = 104;
const SHARE: f32 = 0.8;
const MIN_DP: i32 = 300;
const MAX_DP: i32 = 360;
/// Above its lowest place, clear of a chat's own box.
const FIRST_UP_DP: f32 = 72.0;
const CARET_GAP_DP: f32 = 8.0;
/// A screen reader's move, a share of the room.
const STEP: f32 = 0.1;

pub fn width_dp(screen_width_dp: i32) -> i32 {
    ((screen_width_dp as f32 * SHARE) as i32).clamp(MIN_DP, MAX_DP).min(screen_width_dp)
}

/// Never dragged yet. `size` and `room` px, `caret` the cursor's top and bottom in the room, where the system tells it.
pub fn first_spot(size: (f32, f32), room: (f32, f32), density: f32, caret: Option<(f32, f32)>) -> Spot {
    let left = (room.0 - size.0) / 2.0;
    let top = (room.1 - size.1 - FIRST_UP_DP * density).max(0.0);
    let over = |(from, to): (f32, f32)| {
        let above = from - CARET_GAP_DP * density - size.1;
        (to > top && from < top + size.1 && above >= 0.0).then_some(above)
    };
    floating::spot(left, caret.and_then(over).unwrap_or(top), size, room)
}

/// A screen reader's 往左挪 and the rest: a step each way, -1, 0 or 1.
pub fn stepped(spot: Spot, x: i32, y: i32) -> Spot {
    let at = |v: f32, by: i32| (v + by as f32 * STEP).clamp(0.0, 1.0);
    Spot { x: at(spot.x, x), y: at(spot.y, y) }
}

/// The two halves the platforms keep, an event by its number in and what to do out: both doors are only this.
#[derive(Debug, Default)]
pub struct Board {
    pub talk: Talk,
    pub said: Said,
}

impl Board {
    /// What the finger, the clock and the other keys tell, and the talk's end. `key`: [Act::Key]'s, 0 to 99.
    pub fn told(&mut self, event: i32, now: i64, dy: f32, key: i32) -> Vec<Act> {
        let one = |a: Option<Act>| a.into_iter().collect();
        let t = &mut self.talk;
        match event {
            0 => one(t.down(now)),
            1 => {
                t.tick(now);
                vec![]
            }
            2 => one(t.moved(dy, now)),
            3 => one(t.up(now)),
            4 => one(t.let_go()),
            5 => t.tapped(now),
            6 => one(t.quiet()),
            7 => one(t.interrupted()),
            8 => one(t.key(key)),
            9 => t.ended(),
            10 => {
                if t.left() {
                    vec![Act::Drop]
                } else {
                    vec![]
                }
            }
            _ => vec![],
        }
    }
}

impl Act {
    /// By number for the doors, a key's from [KEYS_FROM] on.
    pub fn code(self) -> u8 {
        match self {
            Act::Start => 1,
            Act::GoesOn => 2,
            Act::Zone(true) => 3,
            Act::Zone(false) => 4,
            Act::Finish => 5,
            Act::TypeShown => 6,
            Act::StopNow => 7,
            Act::Cut => 8,
            Act::Drop => 9,
            Act::Key(k) => KEYS_FROM + k.clamp(0, 99) as u8,
        }
    }
}

pub const KEYS_FROM: u8 = 100;

/// A slot as the doors pass it: its kind (`t`, `v`, `c`), then its text or command.
pub fn slot_text(item: &ScrollItem) -> String {
    match item {
        ScrollItem::Text { text, .. } => format!("t{text}"),
        ScrollItem::Variables(text) => format!("v{text}"),
        ScrollItem::Command(key) => format!("c{key}"),
    }
}

/// [slot_text] read; None for no text.
pub fn slot_of(text: &str) -> Option<ScrollItem> {
    let mut chars = text.chars();
    let kind = chars.next()?;
    let rest = chars.as_str();
    match kind {
        _ if rest.is_empty() => None,
        't' => Some(ScrollItem::Text { text: rest.into(), as_is: true }),
        'v' => Some(ScrollItem::Variables(rest.into())),
        'c' => Some(ScrollItem::Command(rest.into())),
        _ => None,
    }
}
