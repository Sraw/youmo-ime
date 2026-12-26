// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The keys' fingers, as Android's `BaseKeyboard` hands them to the board crate's gestures: each finger has the key it
//! came down on till it lifts. What a touch does is written down for the keyboard to do once the call returned.

use std::sync::Arc;

use crate::backspace_swipe::{BackspaceSwipe, Release};
use crate::board_touch::{self, BoardTouch, Cell, Ink, Out as Route, Pointer};
use crate::filter_kind::FilterKind;
use crate::finger_menu;
use crate::glide::{DOWN, NINE_KEYS_DOWN, Ways};
use crate::key_gesture::{Action, Event, GestureType, Key, KeyGesture};
use crate::key_slots::{now_of, resolve_way};
use crate::key_swipe::{Preview, has_stroke_command, own_ways, unguarded_ways};
use crate::key_swipe_touch::{
    self, Bubble, FirstKind, HeldKey, KeyRef, KeySwipeTouch, Port, SwipeKey, Target, Thresholds,
};
use crate::posted::NEVER;
use crate::shortcut::{KeyCommand, KeyShortcut, typed};
use crate::space_cursor::{Line, vertical};
use crate::stroke_lift::StrokeLift;
use crate::swipe_slots::{SwipeSlot, SwipeSlots, Way};
use crate::typing::TypingClock;
use youmo_engine::phrase::Now;
use youmo_engine::stroke::FilterAct;
use youmo_scene::keys::KeyId;

#[cfg(test)]
mod tests;

// BaseKeyboard's, in dp
const SWIPE: f32 = 36.0;
const STEP: f32 = 10.0;
const OFF: f32 = 800.0;
const LINE: f32 = 28.0;
// ViewConfiguration's touch slop
const SLOP: f32 = 8.0;
// GlideInput's: a stroke's keys cancelled before their swipe or long press
const STROKE_START: f32 = 12.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Plain,
    Space,
    Backspace,
}

/// A key as the scene has it now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeySpec {
    /// Its id and what it does: a key that does something else is another key, the finger on the old one keeps the old.
    pub def: String,
    /// In px: where a finger lands on it, and the cell it leaves.
    pub hit: [f32; 4],
    pub cell: [f32; 4],
    pub kind: Kind,
    pub shortcut: Option<String>,
    /// A swipe toward the long press's first types something.
    pub first: bool,
    /// A long press does something.
    pub long: bool,
    /// The long press's popup is picked from by the finger.
    pub picks: bool,
    pub double_tap: bool,
    pub bubble: bool,
    /// What it types where a glide reads it, the nine keys' several.
    pub letters: String,
    /// Handwriting writes on it: a letter's, Shift's, the nine keys' 1.
    pub writes: bool,
    /// 九键's 1: a stroke starts on it too.
    pub stroked: bool,
    pub disabled: bool,
}

/// The settings and the field, as each call finds them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Live {
    /// Uptime ms.
    pub now: i64,
    /// yyyyMMddHHmmss.
    pub clock: i64,
    pub long_press_ms: i64,
    pub up: bool,
    pub down: bool,
    /// 左滑, 右滑: a character key's.
    pub left: bool,
    pub right: bool,
    pub space_moves: bool,
    /// 滑行输入, in a field and an input method that read one.
    pub glide: bool,
    /// 按键绘制 is 滑行输入, whatever this keyboard reads: no left nor right swipe on any.
    pub glide_setting: bool,
    /// 笔画筛选 in a field and an input method that filter, typed or not: [Touches::typed] tells when it is drawn.
    pub strokes: bool,
    /// 筛选灵敏度.
    pub stroke_lift: StrokeLift,
    /// 筛选方式 is tones and the input method has them: a line drawn is read as a tone.
    pub tones: bool,
    /// 两指手势's commands by [crate::swipe_slots::Way]'s order ([crate::two_finger::Gestures::commands]); all none: off,
    /// as with a screen reader on.
    pub two_fingers: [Option<KeyCommand>; 4],
    /// 只从没有下滑命令的键起笔.
    pub plain_keys: bool,
    /// 打字时不触发编辑类滑动.
    pub guard: bool,
    /// The nine keys, where a glide starts sooner down.
    pub nine: bool,
    /// 手写 is on, and what is written would be read.
    pub writes: bool,
    /// ⌫ would take a stroke back.
    pub written: bool,
    pub composing: bool,
    /// What is typed is in the field already (English's word): the space's slide goes on over lines.
    pub in_field: bool,
    pub multi_line: bool,
    pub password: bool,
}

impl Default for Live {
    /// Android's settings.
    fn default() -> Self {
        Self {
            now: 0,
            clock: 0,
            long_press_ms: 300,
            up: true,
            down: true,
            left: false,
            right: false,
            space_moves: true,
            glide: false,
            glide_setting: false,
            strokes: false,
            stroke_lift: StrokeLift::Medium,
            tones: false,
            two_fingers: [None; 4],
            plain_keys: false,
            guard: true,
            nine: false,
            writes: false,
            written: false,
            composing: false,
            in_field: false,
            multi_line: false,
            password: false,
        }
    }
}

impl Live {
    /// The ways on, as every key's swipe reads them.
    pub fn ways(&self) -> Ways {
        Ways::effective(self.up, self.down, self.left, self.right, self.glide_setting)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Pressed(bool),
    Feel {
        long_press: bool,
    },
    /// A swipe reached what it does: felt, not heard.
    Reached,
    /// Where its finger came down, in the keyboard's px.
    Click(f32, f32),
    DoubleTap,
    Repeat,
    /// The key's own.
    Bubble,
    BubbleFirst,
    /// A command's key.
    BubbleCommand(&'static str),
    BubbleText(String),
    /// Of variables: [text] what it says now.
    BubbleVariables {
        text: String,
        template: String,
    },
    BubbleGone,
    Long,
    PopupMove(f32, f32),
    /// Also, cancelled, at every finger's release, a popup up or not, as Android's `DismissAction`: none up, nothing.
    PopupUp {
        cancelled: bool,
    },
    First,
    Command(&'static str),
    /// 按键: the key of this character tapped.
    Press(char),
    Text(String),
    /// Characters right (left negative), the arrow keys'.
    Cursor(i32),
    Lines(i32),
    /// A menu under the finger, its command; then [Act::PopupMove] and [Act::PopupUp].
    Menu {
        command: &'static str,
        /// 编辑菜单's cells not to be picked, of [edit_cells].
        disabled: Vec<i32>,
        /// A swipe down opened it.
        down: bool,
    },
    /// Before a touch's first [Act::Select] and [Act::SelectLines]; [Act::SelectEnd] once it lifted.
    SelectBegin,
    /// 滑选's free end characters right (left negative).
    Select(i32),
    SelectLines(i32),
    SelectEnd,
    /// Before a touch's first [Act::DeleteMove].
    DeleteBegin,
    /// A step longer (right shorter) the selection [Act::DeleteEnd] deletes.
    DeleteMove(i32),
    /// Its free end lines down (up negative), as [Act::SelectLines]; never past where it began.
    DeleteLines(i32),
    DeleteEnd,
    /// What is typed dropped.
    Reset,
    /// 笔画筛选's, one of `hspnz`; no key's.
    Stroke(char),
    /// 声调筛选's, 1–4; no key's.
    Tone(i32),
    /// A two-finger swipe's command; no key's.
    TwoFinger(&'static str),
    /// A glide's or a stroke's line so far, x and y in turn; empty once it is over. No key's, as [Act::Glided].
    Trail(Vec<f32>),
    /// Handwriting's, no key's either.
    Ink(Ink),
    Glided {
        path: Vec<f32>,
        /// Every key a letter has and its centre.
        centres: Vec<(u16, (f32, f32))>,
    },
}

/// 编辑菜单, of it what is `done`.
pub fn edit_cells(done: &[KeyCommand]) -> impl Iterator<Item = KeyCommand> {
    finger_menu::CELLS.into_iter().filter(|c| done.contains(c))
}

fn empty_lacking(set: &mut Arc<SwipeSlots>, name: &str, done: &[KeyCommand]) {
    let id = KeyId::of(name);
    for way in Way::ALL {
        let slot = resolve_way(set, id.name(), way, done);
        if slot != set.resolve_way(id.name(), way) {
            Arc::make_mut(set).set_way(id.name(), way, slot);
        }
    }
}

struct Slot {
    number: u32,
    spec: KeySpec,
    swipe: Arc<SwipeKey>,
    gesture: KeyGesture,
    /// It has a swipe of its own.
    swipes: bool,
    wake: i64,
    here: bool,
    long: bool,
    bubble: Option<Act>,
}

impl Slot {
    fn at(&self, x: f32, y: f32) -> bool {
        let [left, top, right, bottom] = self.spec.hit;
        self.here && x >= left && x < right && y >= top && y < bottom
    }
}

struct Finger {
    id: i32,
    slot: u32,
    cell: [f32; 4],
    down: (f32, f32),
    /// Its down's event time.
    at: i64,
}

pub struct Touches {
    density: f32,
    done: &'static [KeyCommand],
    slots: Vec<Slot>,
    made: u32,
    fingers: Vec<Finger>,
    swipes: KeySwipeTouch,
    back: BackspaceSwipe,
    selecting: bool,
    set: Arc<SwipeSlots>,
    acts: Vec<(u32, Act)>,
    board: BoardTouch,
    // every finger down, one on no key too
    pointers: Vec<Pointer>,
    nine: bool,
    trail: bool,
    typing: TypingClock,
    // the guard as the first finger came down: a gesture is guarded or not from its down to its lift
    typing_down: bool,
}

/// [Act::Trail]'s, [Act::Ink]'s and [Act::Glided]'s.
pub const NO_KEY: u32 = 0;

impl Touches {
    /// `density`: px a dp; `done`: what the platform has a way to do, a swipe of any other command doing nothing.
    pub fn new(density: f32, done: &'static [KeyCommand]) -> Self {
        let thresholds = Thresholds {
            swipe: SWIPE * density,
            disabled: OFF * density,
            select: STEP * density,
            line: LINE * density,
        };
        Self {
            density,
            done,
            slots: Vec::new(),
            made: 0,
            fingers: Vec::new(),
            swipes: KeySwipeTouch::new(thresholds),
            back: BackspaceSwipe::default(),
            selecting: false,
            set: Arc::default(),
            acts: Vec::new(),
            board: BoardTouch::new(DOWN, STROKE_START * density, false),
            pointers: Vec::new(),
            nine: false,
            trail: false,
            typing: TypingClock::default(),
            typing_down: false,
        }
    }

    /// The engine's report: something in the code area or not.
    pub fn typed(&mut self, composing: bool) {
        self.typing.typed(composing);
    }

    /// No field, or another: nothing typed.
    pub fn reset_typing(&mut self) {
        self.typing.reset();
    }

    // a key a stroke starts on tapped: typing till its report says otherwise
    fn out(&mut self, now: i64) -> Vec<(u32, Act)> {
        let slots = &self.slots;
        let letter = |n: u32| slots.iter().any(|s| s.number == n && stroke_key(&s.spec));
        if self.acts.iter().any(|(n, act)| matches!(act, Act::Click(..)) && letter(*n)) {
            self.typing.letter(now);
        }
        std::mem::take(&mut self.acts)
    }

    /// The user's `key_swipes`.
    pub fn set_swipes(&mut self, text: &str) {
        self.set = Arc::new(SwipeSlots::parse(text));
        for slot in &self.slots {
            if let Some(name) = &slot.spec.shortcut {
                empty_lacking(&mut self.set, name, self.done);
            }
        }
    }

    /// The scene drawn now; each key's number, the same one while the key does the same.
    pub fn keys(&mut self, keys: Vec<KeySpec>) -> Vec<u32> {
        self.slots.iter_mut().for_each(|s| s.here = false);
        let mut numbers = Vec::with_capacity(keys.len());
        for spec in keys {
            // a split row's two copies have one def: each its own slot; `first` too decides its swipe (made once)
            let kept = self.slots.iter_mut().find(|s| {
                !s.here
                    && s.spec.def == spec.def
                    && s.spec.shortcut == spec.shortcut
                    && s.spec.kind == spec.kind
                    && s.spec.first == spec.first
            });
            if let Some(slot) = kept {
                slot.here = true;
                slot.spec = spec;
                numbers.push(slot.number);
                continue;
            }
            self.made += 1;
            numbers.push(self.made);
            let slot = self.slot(self.made, spec);
            self.slots.push(slot);
        }
        let fingers = &self.fingers;
        self.slots.retain(|s| s.here || fingers.iter().any(|f| f.slot == s.number));
        numbers
    }

    fn slot(&mut self, number: u32, spec: KeySpec) -> Slot {
        if let Some(name) = &spec.shortcut {
            empty_lacking(&mut self.set, name, self.done);
        }
        let px = |dp: f32| dp * self.density;
        let sideways = spec.kind != Kind::Plain;
        let swipe = SwipeKey {
            shortcut: spec.shortcut.clone(),
            own_swipe: spec.shortcut.is_none() && spec.first,
            both_ways: sideways,
        };
        let mut gesture = KeyGesture::new(px(SLOP));
        let s = gesture.settings();
        if sideways {
            s.swipe = true;
            s.swipe_repeat = true;
            s.swipe_threshold_x = px(STEP);
            s.swipe_threshold_y = px(OFF);
            s.repeat = spec.kind == Kind::Backspace;
        }
        if matches!(spec.kind, Kind::Space | Kind::Backspace) {
            s.cross_step_y = px(LINE);
        }
        self.swipes.attach(s, &swipe);
        let swipes = s.swipe;
        Slot {
            number,
            spec,
            swipe: Arc::new(swipe),
            gesture,
            swipes,
            wake: NEVER,
            here: true,
            long: false,
            bubble: None,
        }
    }

    /// A screen reader's actions on the key [Touches::keys] numbered `key` ([key_swipe_touch::actions]).
    pub fn actions(&self, key: u32, live: &Live) -> Vec<(Way, SwipeSlot)> {
        let Some(slot) = self.slots.iter().find(|s| s.here && s.number == key) else { return Vec::new() };
        let mut acts = Vec::new();
        let out =
            Out { number: slot.number, origin: (0.0, 0.0), set: &self.set, live, guarded: false, acts: &mut acts };
        key_swipe_touch::actions(&out, &slot.swipe)
    }

    /// One of [Touches::actions] picked: what its swipe's lift does.
    pub fn run_action(&mut self, key: u32, way: Way, live: &Live) -> Vec<(u32, Act)> {
        let Some(slot) = self.slots.iter().find(|s| s.here && s.number == key) else { return Vec::new() };
        let mut acts = Vec::new();
        let mut out =
            Out { number: slot.number, origin: (0.0, 0.0), set: &self.set, live, guarded: false, acts: &mut acts };
        if let Some((_, picked)) = key_swipe_touch::actions(&out, &slot.swipe).into_iter().find(|(w, _)| *w == way) {
            out.run_shortcut(&mut self.swipes, &picked.shortcut(), way);
        }
        acts
    }

    /// `down`: every finger down now, this one too; one not among them lifted unseen.
    pub fn down(&mut self, id: i32, x: f32, y: f32, time: i64, down: &[i32], live: &Live) -> Vec<(u32, Act)> {
        let gone: Vec<i32> =
            self.fingers.iter().map(|f| f.id).filter(|&held| held == id || !down.contains(&held)).collect();
        gone.into_iter().for_each(|id| self.release(id, live));
        self.pointers.retain(|p| p.id != id && down.contains(&p.id));
        self.pointers.push(Pointer { id, x, y });
        let first = self.pointers.len() == 1;
        if first {
            self.typing_down = live.guard && self.typing.typing(live.now);
        }
        if first && self.nine != live.nine {
            self.nine = live.nine;
            // a stroke the old one held is sent, not lost
            self.board_flush(live);
            self.board =
                BoardTouch::new(if live.nine { NINE_KEYS_DOWN } else { DOWN }, STROKE_START * self.density, false);
        }
        let action = if first { board_touch::Action::Down } else { board_touch::Action::PointerDown };
        if self.keys_take(action, id, time, &[], live) {
            self.down_on_key(id, x, y, time, live);
        }
        self.out(live.now)
    }

    fn down_on_key(&mut self, id: i32, x: f32, y: f32, time: i64, live: &Live) {
        if let Some(slot) = slot_at(&self.slots, x, y) {
            self.fingers.push(Finger { id, slot: slot.number, cell: slot.spec.cell, down: (x, y), at: time });
            self.send(id, Action::Down, x, y, time, live);
        }
    }

    /// One event: `fingers` where it has them, `past` the places since the last event, the older first.
    pub fn moved(&mut self, fingers: &[Pointer], past: &[Pointer], time: i64, live: &Live) -> Vec<(u32, Act)> {
        let history = self.history(past);
        let mut first = None;
        for f in fingers {
            if self.at(f.id, f.x, f.y) {
                first = first.or(Some(f.id));
            }
        }
        if let Some(first) = first
            && self.keys_take(board_touch::Action::Move, first, time, &history, live)
        {
            fingers.iter().for_each(|f| self.send(f.id, Action::Move, f.x, f.y, time, live));
        }
        self.out(live.now)
    }

    // ArkUI gives each finger's places by themselves: a finger with fewer stays at its last
    fn history(&self, past: &[Pointer]) -> Vec<(f32, f32)> {
        let of = |id: i32| past.iter().filter(move |p| p.id == id);
        let steps = self.pointers.iter().map(|p| of(p.id).count()).max().unwrap_or(0);
        let at = |i: usize, p: &Pointer| of(p.id).take(i + 1).last().map_or((p.x, p.y), |at| (at.x, at.y));
        (0..steps).flat_map(|i| self.pointers.iter().map(move |p| at(i, p))).collect()
    }

    pub fn up(&mut self, id: i32, x: f32, y: f32, time: i64, live: &Live) -> Vec<(u32, Act)> {
        if self.at(id, x, y) {
            let last = self.pointers.len() == 1;
            let action = if last { board_touch::Action::Up } else { board_touch::Action::PointerUp };
            if self.keys_take(action, id, time, &[], live) {
                self.untimely(id, time, live);
                self.send(id, Action::Up, x, y, time, live);
            }
        }
        self.pointers.retain(|p| p.id != id);
        self.fingers.retain(|f| f.id != id);
        self.out(live.now)
    }

    // a long press the timer brought up while the lift waited behind a stalled main thread: by the touch's own times a tap
    fn untimely(&mut self, id: i32, time: i64, live: &Live) {
        let Some(f) = self.fingers.iter().find(|f| f.id == id && time - f.at < live.long_press_ms) else { return };
        let Some(slot) = self.slots.iter_mut().find(|s| s.number == f.slot && s.long) else { return };
        slot.long = false;
        self.acts.push((slot.number, Act::PopupUp { cancelled: true }));
    }

    fn at(&mut self, id: i32, x: f32, y: f32) -> bool {
        let Some(p) = self.pointers.iter_mut().find(|p| p.id == id) else { return false };
        (p.x, p.y) = (x, y);
        true
    }

    /// The glide asked first, as Android's `dispatchTouchEvent`: whether the event is the keys'.
    fn keys_take(
        &mut self,
        action: board_touch::Action,
        id: i32,
        time: i64,
        history: &[(f32, f32)],
        live: &Live,
    ) -> bool {
        let index = self.pointers.iter().position(|p| p.id == id).unwrap_or(0);
        let event = board_touch::Event { action, index, time, pointers: &self.pointers, history };
        let mut port =
            letters_of(&self.slots, &self.set, self.density, &self.swipes, (&self.typing, self.typing_down), live);
        let route = self.board.dispatch(&event, &mut port);
        let made = port.acts;
        if route == Route::CancelKeys {
            self.release_all(live);
        }
        if self.board.trail_drawn() && matches!(route, Route::CancelKeys | Route::Redraw) {
            self.trail = true;
            self.acts.push((NO_KEY, Act::Trail(self.board.points().to_vec())));
        } else if self.trail && !self.board.trail_drawn() {
            self.trail = false;
            self.acts.push((NO_KEY, Act::Trail(Vec::new())));
        }
        self.acts.extend(made);
        matches!(route, Route::Keys | Route::KeysKept)
    }

    fn board_wake(&mut self, now: i64, live: &Live) {
        let mut port =
            letters_of(&self.slots, &self.set, self.density, &self.swipes, (&self.typing, self.typing_down), live);
        self.board.wake(now, &mut port);
        let made = port.acts;
        self.acts.extend(made);
    }

    fn board_flush(&mut self, live: &Live) {
        let mut port =
            letters_of(&self.slots, &self.set, self.density, &self.swipes, (&self.typing, self.typing_down), live);
        self.board.flush(&mut port);
        let made = port.acts;
        self.acts.extend(made);
    }

    fn release_all(&mut self, live: &Live) {
        while let Some(id) = self.fingers.first().map(|f| f.id) {
            self.release(id, live);
        }
    }

    /// Every finger let go, nothing typed: the system's cancel, a field's end.
    pub fn cancel(&mut self, live: &Live) -> Vec<(u32, Act)> {
        if !self.pointers.is_empty() {
            self.keys_take(board_touch::Action::Cancel, self.pointers[0].id, live.now, &[], live);
            self.pointers.clear();
        }
        // a stroke held after its lift too: typed into no field
        self.board.forget();
        self.release_all(live);
        self.out(live.now)
    }

    /// The window changed size under the fingers ([crate::resized]): every touch ends as the system's cancel does.
    pub fn resized(&mut self, live: &Live) -> Vec<(u32, Act)> {
        self.cancel(live)
    }

    /// One finger the system took, the others still down: nothing typed by it. A glide goes only with its own finger.
    pub fn lost(&mut self, id: i32, live: &Live) -> Vec<(u32, Act)> {
        if (self.trail && self.board.traced() == id) || self.pointers.iter().all(|p| p.id == id) {
            return self.cancel(live);
        }
        self.pointers.retain(|p| p.id != id);
        self.release(id, live);
        self.out(live.now)
    }

    /// Uptime ms to call [Touches::wake] at; [NEVER] for none.
    pub fn wake_at(&self) -> i64 {
        self.slots.iter().map(|s| s.wake).min().unwrap_or(NEVER).min(self.board.wake_at())
    }

    pub fn wake(&mut self, live: &Live) -> Vec<(u32, Act)> {
        self.board_wake(live.now, live);
        for i in 0..self.slots.len() {
            if self.slots[i].wake <= live.now {
                let held = self.fingers.iter().rfind(|f| f.slot == self.slots[i].number);
                let (cell, down) = held.map_or((self.slots[i].spec.cell, (0.0, 0.0)), |f| (f.cell, f.down));
                let next = self.with(i, cell, down, live, |g, key| g.wake(key, live.now));
                self.slots[i].wake = next;
            }
        }
        self.out(live.now)
    }

    // as Android's TouchTarget.cancel and the popup's dismiss
    fn release(&mut self, id: i32, live: &Live) {
        let Some(at) = self.fingers.iter().position(|f| f.id == id) else { return };
        let f = self.fingers.remove(at);
        let Some(i) = self.slots.iter().position(|s| s.number == f.slot) else { return };
        self.with(i, f.cell, f.down, live, |g, key| {
            g.cancel_gestures(key);
            // else 滑选 stays on, and its hold keeps every glide off, till the key's next touch
            key.swiped(|s, port, target| s.let_go(port, target));
            // a menu's too
            *key.long = false;
            key.act(Act::PopupUp { cancelled: true });
            key.show(None);
        });
    }

    fn send(&mut self, id: i32, action: Action, x: f32, y: f32, time: i64, live: &Live) {
        let Some(f) = self.fingers.iter().find(|f| f.id == id) else { return };
        let Some(i) = self.slots.iter().position(|s| s.number == f.slot) else { return };
        let (cell, down) = (f.cell, f.down);
        self.with(i, cell, down, live, |g, key| g.on_touch(key, action, x - cell[0], y - cell[1], id, time));
    }

    fn with<R>(
        &mut self,
        i: usize,
        cell: [f32; 4],
        down: (f32, f32),
        live: &Live,
        f: impl FnOnce(&mut KeyGesture, &mut Held) -> R,
    ) -> R {
        // one popup shows at a time
        let long_elsewhere = self.slots.iter().enumerate().any(|(at, s)| at != i && s.long);
        let guarded = self.typing_down && stroke_key(&self.slots[i].spec);
        let slot = &mut self.slots[i];
        let s = slot.gesture.settings();
        s.long_press = slot.spec.long;
        s.double_tap = slot.spec.double_tap;
        // a key of no swipe (.com) is told the finger's moves for its popup alone
        if !slot.swipes {
            s.swipe = slot.spec.picks;
            (s.swipe_threshold_x, s.swipe_threshold_y) = (OFF * self.density, OFF * self.density);
        }
        if slot.spec.kind == Kind::Space {
            s.swipe_repeat = live.space_moves;
            s.swipe_threshold_x = if live.space_moves { STEP } else { OFF } * self.density;
        }
        let mut key = Held {
            done: self.done,
            out: Out {
                number: slot.number,
                origin: (cell[0], cell[1]),
                set: &self.set,
                live,
                guarded,
                acts: &mut self.acts,
            },
            swipes: &mut self.swipes,
            back: &mut self.back,
            selecting: &mut self.selecting,
            spec: &slot.spec,
            swipe: &slot.swipe,
            wake: &mut slot.wake,
            long: &mut slot.long,
            bubble: &mut slot.bubble,
            long_elsewhere,
            cell,
            down,
        };
        f(&mut slot.gesture, &mut key)
    }
}

/// The letters a glide or a stroke is drawn over, or handwriting written on.
struct Letters<'a> {
    slots: &'a [Slot],
    set: &'a SwipeSlots,
    density: f32,
    live: &'a Live,
    // a key's swipe holds its touch: read before the event
    holds: bool,
    // the guard on and something typed: a stroke gives way to no swipe that edits
    typing: bool,
    // 笔画筛选 here and now
    strokes: bool,
    acts: Vec<(u32, Act)>,
}

fn letters_of<'a>(
    slots: &'a [Slot],
    set: &'a SwipeSlots,
    density: f32,
    swipes: &KeySwipeTouch,
    (clock, typing): (&TypingClock, bool),
    live: &'a Live,
) -> Letters<'a> {
    let (holds, strokes) = (swipes.holds(), live.strokes && clock.typing(live.now));
    Letters { slots, set, density, live, holds, typing, strokes, acts: Vec::new() }
}

// a letter, the nine keys' digits and 1: what a stroke starts on, typed or not
fn stroke_key(spec: &KeySpec) -> bool {
    !spec.letters.is_empty() || spec.stroked
}

fn cell_of(slot: &Slot) -> Cell {
    let [left, top, right, bottom] = slot.spec.cell.map(|v| v.round() as i32);
    Cell { left, top, right, bottom }
}

fn slot_at(slots: &[Slot], x: f32, y: f32) -> Option<&Slot> {
    slots.iter().find(|s| s.at(x, y)).filter(|s| !s.spec.disabled)
}

impl board_touch::Port for Letters<'_> {
    fn enabled(&self) -> bool {
        self.live.glide
    }
    fn letters(&self) -> Vec<(u16, Cell)> {
        let here = self.slots.iter().filter(|s| s.here);
        here.flat_map(|s| {
            let cell = cell_of(s);
            s.spec.letters.encode_utf16().map(move |c| (c, cell))
        })
        .collect()
    }
    fn long_press_ms(&self) -> i64 {
        self.live.long_press_ms
    }
    fn strokes(&self) -> bool {
        self.strokes
    }
    fn stroked(&mut self, path: &[f32]) {
        let kind = if self.live.tones { FilterKind::Tones } else { FilterKind::Strokes };
        let act = match kind.read(path) {
            Some(FilterAct::Stroke(c)) => Act::Stroke(char::from(c as u8)),
            Some(FilterAct::Tone(t)) => Act::Tone(t),
            _ => return,
        };
        self.acts.push((NO_KEY, act));
    }
    fn stroke_lift(&self, key_height: f32) -> f32 {
        self.live.stroke_lift.px(key_height, self.density)
    }
    fn two_fingers(&self) -> bool {
        self.live.two_fingers.iter().any(Option::is_some)
    }
    fn two_finger(&mut self, way: Way) {
        if let Some(command) = self.live.two_fingers[way as usize] {
            self.acts.push((NO_KEY, Act::TwoFinger(command.key())));
        }
    }
    fn key_only(&mut self, x: f32, y: f32) -> bool {
        let name = slot_at(self.slots, x, y).and_then(|s| s.spec.shortcut.as_deref());
        self.live.plain_keys
            && name.is_some_and(|name| has_stroke_command(self.set, KeyId::of(name).name(), self.live.ways()))
    }
    fn key_at(&self, x: f32, y: f32) -> Option<u32> {
        slot_at(self.slots, x, y).map(|s| s.number)
    }
    fn tap_key(&mut self, x: f32, y: f32) {
        if let Some(slot) = slot_at(self.slots, x, y) {
            self.acts.push((slot.number, Act::Click(x, y)));
        }
    }
    fn stroke_keys(&self) -> Vec<Cell> {
        self.slots.iter().filter(|s| s.here && s.spec.stroked).map(cell_of).collect()
    }
    fn own_ways(&mut self, x: f32, y: f32) -> Ways {
        let name = slot_at(self.slots, x, y).and_then(|s| s.spec.shortcut.as_deref());
        let ways = self.live.ways();
        name.map_or_else(Ways::default, |name| {
            let key = KeyId::of(name);
            let ways = if self.typing { unguarded_ways(self.set, key.name(), ways) } else { ways };
            own_ways(self.set, key.name(), ways)
        })
    }
    fn key_holds(&self) -> bool {
        self.holds
    }
    fn writes(&self) -> bool {
        self.live.writes
    }
    // asked as `writes` was worked out
    fn ink_loadable(&mut self) -> bool {
        true
    }
    fn ink(&mut self, ink: Ink) {
        self.acts.push((NO_KEY, Act::Ink(ink)));
    }
    fn writing_area(&self, x: f32, y: f32) -> bool {
        self.slots.iter().any(|s| s.at(x, y) && s.spec.writes)
    }
    fn glided(&mut self, path: &[f32], centres: &[(u16, (f32, f32))]) {
        self.acts.push((NO_KEY, Act::Glided { path: path.to_vec(), centres: centres.to_vec() }));
    }
}

/// What a key's touch writes to, the swipes' [Port] and [Target] both.
struct Out<'a> {
    number: u32,
    /// The key's cell in the keyboard.
    origin: (f32, f32),
    set: &'a Arc<SwipeSlots>,
    live: &'a Live,
    guarded: bool,
    acts: &'a mut Vec<(u32, Act)>,
}

impl Out<'_> {
    fn act(&mut self, act: Act) {
        self.acts.push((self.number, act));
    }
}

struct Held<'a> {
    done: &'static [KeyCommand],
    out: Out<'a>,
    swipes: &'a mut KeySwipeTouch,
    back: &'a mut BackspaceSwipe,
    selecting: &'a mut bool,
    spec: &'a KeySpec,
    swipe: &'a Arc<SwipeKey>,
    wake: &'a mut i64,
    long: &'a mut bool,
    bubble: &'a mut Option<Act>,
    long_elsewhere: bool,
    cell: [f32; 4],
    down: (f32, f32),
}

impl Port for Out<'_> {
    fn now(&self) -> Now {
        now_of(self.live.clock)
    }
    fn in_password_field(&self) -> bool {
        self.live.password
    }
    fn slots(&self) -> Arc<SwipeSlots> {
        self.set.clone()
    }
    fn ways(&self) -> Ways {
        self.live.ways()
    }
    fn lines(&self, steps: i32) -> Vec<Line> {
        vertical(steps, self.live.multi_line, self.live.composing && !self.live.in_field)
    }
    fn swipe_select(&mut self, _: &mut KeySwipeTouch, steps: i32, lines: &[Line]) {
        if steps != 0 {
            self.act(Act::Select(steps));
        }
        let lines = lines_moved(lines);
        if lines != 0 {
            self.act(Act::SelectLines(lines));
        }
    }
    fn begin_swipe_select(&mut self, _: &mut KeySwipeTouch) {
        self.act(Act::SelectBegin);
    }
    fn end_swipe_select(&mut self, _: &mut KeySwipeTouch) {
        self.act(Act::SelectEnd);
    }
    fn run_shortcut(&mut self, _: &mut KeySwipeTouch, shortcut: &KeyShortcut, _: Way) {
        match shortcut {
            KeyShortcut::Command(command) => self.act(Act::Command(command.key())),
            KeyShortcut::Text { text, variables } => self.act(Act::Text(typed(text, *variables, &self.now()))),
            KeyShortcut::Press(c) => self.act(Act::Press(*c)),
            KeyShortcut::None => {}
        }
    }
    fn dismiss(&mut self, _: KeyRef) {}
    fn popup_change_focus(&mut self, _: KeyRef, x: f32, y: f32) {
        self.act(Act::PopupMove(x + self.origin.0, y + self.origin.1));
    }
    fn popup_trigger(&mut self, _: &mut KeySwipeTouch, _: KeyRef, cancelled: bool) -> bool {
        self.act(Act::PopupUp { cancelled });
        true
    }
    fn guarded(&self) -> bool {
        self.guarded
    }
}

fn lines_moved(lines: &[Line]) -> i32 {
    lines.iter().map(|&l| if l == Line::Up { -1 } else { 1 }).sum()
}

/// The swiped key; what it does is the port's to write down, so it is collected here and written with
/// that.
struct Swiped<'a> {
    done: &'static [KeyCommand],
    number: u32,
    spec: &'a KeySpec,
    swipe: &'a Arc<SwipeKey>,
    acts: Vec<Act>,
    down: (f32, f32),
}

impl Target for Swiped<'_> {
    fn key_ref(&self) -> KeyRef {
        KeyRef(self.number)
    }
    fn held(&self) -> HeldKey {
        HeldKey(self.number)
    }
    fn key(&self) -> Arc<SwipeKey> {
        self.swipe.clone()
    }
    fn first(&mut self) -> FirstKind {
        match (&self.spec.shortcut, self.spec.first) {
            (_, false) => FirstKind::None,
            (None, true) => FirstKind::BuiltIn,
            (Some(_), true) => FirstKind::Output,
        }
    }
    fn buzz(&mut self) {
        self.acts.push(Act::Reached);
    }
    fn click(&mut self, _: &mut KeySwipeTouch) {
        self.acts.push(Act::Click(self.down.0, self.down.1));
    }
    fn show_bubble(&mut self) {}
    fn show_edit_menu(&mut self, _: &mut KeySwipeTouch, password: bool, down: bool) -> bool {
        let greyed = |(i, c)| finger_menu::disabled(c, password).then_some(i);
        let disabled = (0..).zip(edit_cells(self.done)).filter_map(greyed).collect();
        self.acts.push(Act::Menu { command: KeyCommand::EditMenu.key(), disabled, down });
        true
    }
    fn show_input_method_menu(&mut self, _: &mut KeySwipeTouch, down: bool) -> bool {
        self.acts.push(Act::Menu { command: KeyCommand::ChooseInputMethod.key(), disabled: Vec::new(), down });
        true
    }
    fn placed(&self) -> bool {
        true
    }
    fn type_first(&mut self, _: &mut KeySwipeTouch) {
        self.acts.push(Act::First);
    }
}

impl Held<'_> {
    fn act(&mut self, act: Act) {
        self.out.act(act);
    }

    // a held ⌫ stops short of the field for strokes too
    fn typed(&self) -> bool {
        self.out.live.composing || self.out.live.written
    }

    // told once: a move asks at every step
    fn show(&mut self, bubble: Option<Act>) {
        if *self.bubble != bubble {
            self.bubble.clone_from(&bubble);
            self.act(bubble.unwrap_or(Act::BubbleGone));
        }
    }

    // what the key's swipe makes of [f], its acts before the port's: a menu opens before the finger moves in it
    fn swiped<R>(&mut self, f: impl FnOnce(&mut KeySwipeTouch, &mut Out, &mut Swiped) -> R) -> R {
        let mut target = Swiped {
            done: self.done,
            number: self.out.number,
            spec: self.spec,
            swipe: self.swipe,
            acts: Vec::new(),
            down: self.down,
        };
        let from = self.out.acts.len();
        let r = f(self.swipes, &mut self.out, &mut target);
        let number = self.out.number;
        self.out.acts.splice(from..from, target.acts.into_iter().map(|act| (number, act)));
        r
    }

    fn preview(&mut self, e: &Event) {
        match e.kind {
            GestureType::Down => self.show(Some(Act::Bubble)),
            GestureType::Move => {
                match self.swiped(|s, port, key| s.bubble(port, key, (e.total_x, e.total_y), e.tap_gone, false)) {
                    Bubble::StaysGone => {}
                    Bubble::Dismiss => self.show(None),
                    Bubble::Shows(preview) => self.show(Some(match preview {
                        Preview::Own | Preview::Shortcut(KeyShortcut::None) => Act::Bubble,
                        Preview::Symbol => Act::BubbleFirst,
                        Preview::Shortcut(KeyShortcut::Command(command)) => Act::BubbleCommand(command.key()),
                        Preview::Shortcut(KeyShortcut::Press(c)) => Act::BubbleText(c.into()),
                        Preview::Shortcut(KeyShortcut::Text { text, variables: false }) => Act::BubbleText(text),
                        Preview::Shortcut(KeyShortcut::Text { text, .. }) => {
                            Act::BubbleVariables { text: typed(&text, true, &self.out.now()), template: text }
                        }
                    })),
                }
            }
            GestureType::Up if e.last_finger => self.show(None),
            GestureType::Up => {}
        }
    }

    fn slid(&mut self, e: &Event) -> bool {
        match (self.spec.kind, e.kind) {
            (Kind::Space, GestureType::Move) => {
                if e.count_x != 0 {
                    self.act(Act::Cursor(e.count_x));
                }
                let lines = lines_moved(&self.out.lines(e.count_cross_y));
                if lines != 0 {
                    self.act(Act::Lines(lines));
                }
                e.count_x != 0 || lines != 0
            }
            (Kind::Backspace, GestureType::Down) => {
                self.back.on_touch_down();
                *self.selecting = false;
                false
            }
            (Kind::Backspace, GestureType::Move) if e.count_x != 0 || e.count_cross_y != 0 => {
                if self.back.on_move(self.out.live.composing) {
                    if !std::mem::replace(self.selecting, true) {
                        self.act(Act::DeleteBegin);
                    }
                    if e.count_x != 0 {
                        self.act(Act::DeleteMove(e.count_x));
                    }
                    let lines = lines_moved(&self.out.lines(e.count_cross_y));
                    if lines != 0 {
                        self.act(Act::DeleteLines(lines));
                    }
                }
                true
            }
            (Kind::Backspace, GestureType::Up) if !e.cancelled => {
                match self.back.on_release(e.total_x) {
                    Release::DeleteSelection => self.act(Act::DeleteEnd),
                    Release::ResetComposition => self.act(Act::Reset),
                    Release::None => {}
                }
                false
            }
            _ => false,
        }
    }
}

impl Key for Held<'_> {
    fn size(&self) -> (i32, i32) {
        let [left, top, right, bottom] = self.cell;
        ((right - left).round() as i32, (bottom - top).round() as i32)
    }
    fn enabled(&self) -> bool {
        true
    }
    fn uptime_ms(&self) -> i64 {
        self.out.live.now
    }
    fn long_press_delay_ms(&self) -> i64 {
        self.out.live.long_press_ms
    }
    fn wake_at(&mut self, at_ms: i64) {
        *self.wake = at_ms;
    }
    fn buzz(&mut self, long_press: bool) {
        self.act(Act::Feel { long_press });
    }
    // the keyboard's feedback is the buzz and the sound together
    fn sound(&mut self) {}
    fn show_pressed(&mut self, pressed: bool) {
        self.act(Act::Pressed(pressed));
    }
    fn click(&mut self, _: &mut KeyGesture) {
        self.act(Act::Click(self.down.0, self.down.1));
    }
    fn long_click(&mut self, _: &mut KeyGesture) -> bool {
        *self.long = true;
        // the popup takes the bubble's place
        *self.bubble = None;
        self.act(Act::Long);
        false
    }
    fn double_tap(&mut self, _: &mut KeyGesture) {
        self.act(Act::DoubleTap);
    }
    fn repeat(&mut self, gesture: &mut KeyGesture) {
        if gesture.hold().repeat(self.typed()) {
            self.act(Act::Repeat);
        }
    }
    fn long_press_now(&self) -> bool {
        !self.long_elsewhere
    }
    fn swipes_off(&self) -> bool {
        KeySwipeTouch::swipes_off(self.swipe, self.out.ways())
    }
    fn swipe_across(&self) -> Option<f32> {
        if self.spec.kind != Kind::Plain {
            return None;
        }
        self.swipes.across(self.swipe, self.out.ways())
    }
    fn hold_began(&mut self, gesture: &mut KeyGesture) {
        gesture.hold().press(self.typed());
    }
    fn on_gesture(&mut self, _: &mut KeyGesture, e: &Event) -> bool {
        if *self.long && e.kind == GestureType::Move {
            self.act(Act::PopupMove(e.x + self.cell[0], e.y + self.cell[1]));
            return true;
        }
        if *self.long && e.kind == GestureType::Up {
            *self.long = false;
            self.act(Act::PopupUp { cancelled: e.cancelled });
            return true;
        }
        if self.spec.bubble {
            self.preview(e);
        }
        let swipes = self.spec.shortcut.is_some() || self.swipe.own_swipe;
        swipes && self.swiped(|s, port, key| s.touched(port, key, e, &mut false)) || self.slid(e)
    }
}
