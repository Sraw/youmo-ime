// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A key's swipes and its bubble while a finger is on it (ime-core's `KeySwipeTouch`); what the swipes run and show goes
//! to [Port] and the key's [Target].

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use youmo_engine::phrase::{Now, TextVariables};
use youmo_scene::keys::KeyId;

use crate::glide::Ways;
use crate::key_gesture::{Event, GestureType};
use crate::key_swipe::{self, Lift, Outcome, Preview, SwipedKey};
use crate::recognizer::Settings;
use crate::shortcut::{KeyCommand, KeyShortcut, typed};
use crate::space_cursor::Line;
use crate::steps::{CrossSteps, SwipeSteps};
use crate::swipe_editor;
use crate::swipe_slots::{SwipeSlot, SwipeSlots, Way, types_a_char};

/// A key of the scene drawn, across its remakes, by the number the platform gave it (a split row's second G has its own).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyRef(pub u32);

/// A key made, whose swipe state is kept across its touches: a key remade has another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HeldKey(pub u32);

/// What a key's swipes read of it, as the scene's key gives it. One per key: a touch's reach is kept while its key is
/// this same one.
#[derive(Debug)]
pub struct SwipeKey {
    pub shortcut: Option<String>,
    /// It has a `swipe` action of its own.
    pub own_swipe: bool,
    pub both_ways: bool,
}

/// What a swipe toward a long press's first types; the platform keeps the rest of it ([Target::first]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirstKind {
    /// The key's own swipe.
    BuiltIn,
    None,
    Output,
}

/// What a move does to the bubble over its key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bubble {
    /// Gone already, and stays so.
    StaysGone,
    Dismiss,
    /// The lift's: the key's own, its long press's first or a shortcut.
    Shows(Preview),
}

/// The keyboard's side. Its settings are each read when a decision needs it, never kept. One that runs something has
/// `touch`, which may be told another touch from inside it.
pub trait Port {
    fn now(&self) -> Now;
    fn in_password_field(&self) -> bool;
    fn slots(&self) -> Arc<SwipeSlots>;
    fn ways(&self) -> Ways;

    fn lines(&self, steps: i32) -> Vec<Line>;
    fn swipe_select(&mut self, touch: &mut KeySwipeTouch, steps: i32, lines: &[Line]);
    fn begin_swipe_select(&mut self, touch: &mut KeySwipeTouch);
    fn end_swipe_select(&mut self, touch: &mut KeySwipeTouch);

    /// `way`: the way it was swiped.
    fn run_shortcut(&mut self, touch: &mut KeySwipeTouch, shortcut: &KeyShortcut, way: Way);

    fn dismiss(&mut self, key: KeyRef);
    fn popup_change_focus(&mut self, key: KeyRef, x: f32, y: f32);
    fn popup_trigger(&mut self, touch: &mut KeySwipeTouch, key: KeyRef, cancelled: bool) -> bool;

    /// The key is one a stroke starts on and something is typed or just was ([crate::typing::TypingClock::guarded]),
    /// the guard on: its swipes that edit do nothing ([key_swipe::guard]). Asked at the key's down only, and kept to
    /// its lift: a grace that ends mid-swipe would let the lift edit after all.
    fn guarded(&self) -> bool {
        false
    }

    /// A swipe the guard took: the platform may say why.
    fn swallowed(&mut self) {}
}

/// The key's side; `touch` as [Port]'s.
pub trait Target {
    fn key_ref(&self) -> KeyRef;
    fn held(&self) -> HeldKey;
    fn key(&self) -> Arc<SwipeKey>;

    /// What its long press's first makes of a swipe, asked once a touch: the platform keeps it, by [Target::key_ref], for
    /// the bubble and [Target::type_first].
    fn first(&mut self) -> FirstKind;
    fn buzz(&mut self);
    fn click(&mut self, touch: &mut KeySwipeTouch);

    /// Its bubble shown again over it; nothing where it is nowhere.
    fn show_bubble(&mut self);

    /// Whether the menu opened: false with no room, or a key the scene drawn last has not.
    fn show_edit_menu(&mut self, touch: &mut KeySwipeTouch, password: bool, down: bool) -> bool;
    fn show_input_method_menu(&mut self, touch: &mut KeySwipeTouch, down: bool) -> bool;

    /// A key the scene drawn last has not has no place for a menu.
    fn placed(&self) -> bool;

    /// Its long press's first typed, or the key's own swipe where it is [FirstKind::BuiltIn].
    fn type_first(&mut self, touch: &mut KeySwipeTouch);
}

#[derive(Clone, Copy, Debug)]
pub struct Thresholds {
    pub swipe: f32,
    /// Sideways, for a key that swipes only up and down.
    pub disabled: f32,
    /// 滑选's: a character there as far as one it deletes.
    pub select: f32,
    pub line: f32,
}

/// What a swipe holds from its first step to the lift.
enum Held {
    Menu,
    Select(SwipeSteps, CrossSteps),
}

// worked out once a touch: its preview is asked on every move. Shift can change under it from another finger: the swipe
// types the case its touch began in, as its preview showed it
struct Reach {
    def: Arc<SwipeKey>,
    key: SwipedKey,
}

pub struct KeySwipeTouch {
    thresholds: Thresholds,
    /// Its bubble names 滑选 till the lift, wherever the finger drifts up or down.
    selecting: Option<KeyRef>,
    reaches: HashMap<KeyRef, Reach>,
    /// The keys whose bubble went with their tap ([Event::tap_gone]): a finger on each.
    bubble_gone: HashSet<KeyRef>,
    held: HashMap<HeldKey, Held>,
    /// The keys whose touch came down guarded ([Port::guarded]).
    guarded: HashSet<KeyRef>,
}

// a key away: taps rolled toward the next key were logged at 0.72 at most
const TAP_REACH_KEYS: f32 = 1.0;

impl KeySwipeTouch {
    pub fn new(thresholds: Thresholds) -> Self {
        Self {
            thresholds,
            selecting: None,
            reaches: HashMap::new(),
            bubble_gone: HashSet::new(),
            held: HashMap::new(),
            guarded: HashSet::new(),
        }
    }

    /// Some key's swipe holds its touch (滑选, a menu it opened) till the lift.
    pub fn holds(&self) -> bool {
        !self.held.is_empty()
    }

    pub fn began(&mut self, key: KeyRef) {
        self.reaches.remove(&key);
        self.bubble_gone.remove(&key);
    }

    /// A move's, for the bubble over `key`: gone while its lift would type nothing, back with a swipe step reached after.
    /// Not under a long press's popup (`long_popup`), which the finger roams and the dismiss would take too. Dismissed
    /// at the lift of the last finger on the key ([Event::last_finger]): another still down types from it.
    pub fn bubble(
        &mut self,
        port: &dyn Port,
        key: &mut dyn Target,
        total: (i32, i32),
        tap_gone: bool,
        long_popup: bool,
    ) -> Bubble {
        let key_ref = key.key_ref();
        let gone = self.bubble_gone.contains(&key_ref);
        if gone && (long_popup || tap_gone) {
            return Bubble::StaysGone;
        }
        if tap_gone && !long_popup {
            self.bubble_gone.insert(key_ref);
            return Bubble::Dismiss;
        }
        if gone {
            self.bubble_gone.remove(&key_ref);
            key.show_bubble();
        }
        Bubble::Shows(if self.selecting == Some(key_ref) {
            Preview::Shortcut(KeyShortcut::Command(KeyCommand::SwipeSelect))
        } else {
            self.reached(port, key, total)
        })
    }

    /// The way [key_swipe::decide] read `key`'s `lift` by, down where none: the slot a shortcut run or shown is of.
    pub fn way(&self, key: KeyRef, ways: Ways, lift: Lift) -> Way {
        self.reaches
            .get(&key)
            .map_or_else(|| lift.way(ways.sideways()).0.unwrap_or(Way::Down), |r| lift_way(&r.key, ways, lift))
    }

    /// `key`'s swipe `way` as this touch has it; none before anything asked what it reaches.
    pub fn slot(&self, key: KeyRef, way: Way) -> Option<&SwipeSlot> {
        self.reaches.get(&key).map(|r| r.key.slot(way))
    }

    fn reached(&mut self, port: &dyn Port, key: &mut dyn Target, total: (i32, i32)) -> Preview {
        let guarded = self.guarded.contains(&key.key_ref());
        let swiped = &self.reach(port, key).key;
        let preview = key_swipe::preview(swiped, port.ways(), total, port.in_password_field(), &|| port.now());
        key_swipe::guard_preview(preview, guarded)
    }

    fn reach(&mut self, port: &dyn Port, key: &mut dyn Target) -> &Reach {
        let (key_ref, def) = (key.key_ref(), key.key());
        if !self.reaches.get(&key_ref).is_some_and(|r| Arc::ptr_eq(&r.def, &def)) {
            let first = key.first();
            self.reaches.insert(key_ref, Reach { key: swiped_key(&port.slots(), &def, first), def });
        }
        &self.reaches[&key_ref]
    }

    /// Sets `settings`, a key's gesture's, up for `def`'s swipes; whether it has any to take its touch
    /// ([KeySwipeTouch::touched]). Its [swipes_off](crate::key_gesture::Key::swipes_off) is [KeySwipeTouch::swipes_off],
    /// with or without them.
    pub fn attach(&self, settings: &mut Settings, def: &SwipeKey) -> bool {
        // with or without its swipes: a tap rolled off toward the next key still types
        let types = def.shortcut.as_ref().is_some_and(|name| types_a_char(KeyId::of(name).name()));
        settings.cancel_distance_keys = if types { TAP_REACH_KEYS } else { 0.0 };
        if !def.own_swipe && def.shortcut.is_none() {
            return false;
        }
        settings.swipe = true;
        settings.swipe_threshold_y = self.thresholds.swipe;
        if !def.both_ways {
            settings.swipe_threshold_x = self.thresholds.disabled;
        }
        settings.axis_lock = def.both_ways;
        true
    }

    /// An attached key's threshold across while `ways` are on, set at each down ([crate::key_gesture::Key::swipe_across]):
    /// a character key's swipe step where left or right is on, else none; None for a key whose own swipe goes across.
    pub fn across(&self, def: &SwipeKey, ways: Ways) -> Option<f32> {
        if def.both_ways || !def.own_swipe && def.shortcut.is_none() {
            return None;
        }
        Some(if Self::sideways(def) && ways.sideways() { self.thresholds.swipe } else { self.thresholds.disabled })
    }

    /// Whether `def`'s key has a left and a right swipe ([swipe_editor::sideways]).
    pub fn sideways(def: &SwipeKey) -> bool {
        def.shortcut.as_ref().is_some_and(|name| swipe_editor::sideways(KeyId::of(name).name()))
    }

    /// Whether `def`'s key has no swipe with `ways` on ([crate::key_gesture::Key::swipes_off]): a character key's are
    /// off with all four, a function key's (0.5's 禁用, its tap kept) with up and down.
    pub fn swipes_off(def: &SwipeKey, ways: Ways) -> bool {
        if Self::sideways(def) { ways.chars_off() } else { ways.all_off() }
    }

    /// An attached key's gesture; true where the swipe took it. None after its long press showed a popup (`long_popup`,
    /// set by the popup's listener).
    pub fn touched(&mut self, port: &mut dyn Port, key: &mut dyn Target, event: &Event, long_popup: &mut bool) -> bool {
        let (key_ref, held) = (key.key_ref(), key.held());
        match (event.kind, self.held.get_mut(&held)) {
            (GestureType::Down, _) => {
                self.began(key_ref);
                if port.guarded() {
                    self.guarded.insert(key_ref);
                } else {
                    self.guarded.remove(&key_ref);
                }
                // a touch taken without an Up (the keyboard's cancel) may have left 滑选 on
                self.select_lifted(port, key_ref, held);
                *long_popup = false;
                false
            }
            // no cursor moved under the menu either
            (GestureType::Move, Some(Held::Menu)) => {
                port.popup_change_focus(key_ref, event.x, event.y);
                true
            }
            (GestureType::Move, Some(Held::Select(steps, cross))) => {
                let n = steps.step(event.x, self.thresholds.select);
                // once a sideways step was taken, so the swipe that reached 滑选 moves no line
                let lines = port.lines(cross.step(event.y, n, self.thresholds.line));
                if n != 0 || !lines.is_empty() {
                    port.swipe_select(self, n, &lines);
                }
                true
            }
            (GestureType::Move, None) => {
                // the first step of the axis the finger is furthest along, a step that way: drifting across while going
                // up opens no left's menu
                let across = !key.key().both_ways && event.total_x.abs() > event.total_y.abs();
                let first_step = if across {
                    event.count_x != 0 && event.total_x == event.count_x
                } else {
                    event.count_y != 0 && event.total_y == event.count_y
                };
                !*long_popup && first_step && self.swipe_reached(port, key, event)
            }
            (GestureType::Up, Some(Held::Menu)) => {
                // let go over nothing (a greyed cell, back down on the key): the menu gone, no tap
                self.held.remove(&held);
                if !port.popup_trigger(self, key_ref, event.cancelled) {
                    port.dismiss(key_ref);
                }
                true
            }
            (GestureType::Up, Some(Held::Select(..))) => {
                self.select_lifted(port, key_ref, held);
                true
            }
            (GestureType::Up, None) => self.lifted(port, key, event, *long_popup),
        }
    }

    /// The key's touch taken with no lift told (the keyboard's cancel, a field's end): 滑选 ended, a menu's hold gone,
    /// nothing run.
    pub fn let_go(&mut self, port: &mut dyn Port, key: &mut dyn Target) {
        self.select_lifted(port, key.key_ref(), key.held());
    }

    // cancelled or not: nothing run, no tap
    fn select_lifted(&mut self, port: &mut dyn Port, key: KeyRef, held: HeldKey) {
        if matches!(self.held.get(&held), Some(Held::Select(..))) {
            port.end_swipe_select(self);
        }
        self.held.remove(&held);
        if self.selecting == Some(key) {
            self.selecting = None;
        }
    }

    // a buzz where it reaches anything
    fn swipe_reached(&mut self, port: &mut dyn Port, key: &mut dyn Target, event: &Event) -> bool {
        let preview = self.reached(port, key, (event.total_x, event.total_y));
        if preview == Preview::Own {
            return false;
        }
        let edit = preview.is(KeyCommand::EditMenu);
        if !edit && !preview.is(KeyCommand::ChooseInputMethod) {
            key.buzz();
            if !preview.is(KeyCommand::SwipeSelect) {
                return false;
            }
            let mut steps = SwipeSteps::default();
            steps.start(event.x);
            self.held.insert(key.held(), Held::Select(steps, CrossSteps::default()));
            self.selecting = Some(key.key_ref());
            port.begin_swipe_select(self);
            return true;
        }
        // a key the scene drawn last has not: nothing opens, so nothing felt
        if !key.placed() {
            return false;
        }
        // one opened by a swipe across is placed as one opened up
        let down = event.total_y > 0 && event.total_y.abs() >= event.total_x.abs();
        let shown = if edit {
            key.show_edit_menu(self, port.in_password_field(), down)
        } else {
            key.show_input_method_menu(self, down)
        };
        // no room nor scene for it: as with no bounds, the lift runs the swipe's command (the input methods' picker)
        if !shown {
            return false;
        }
        // a menu's once it opened
        key.buzz();
        // where it opened is where back up is measured from: a flick back onto the key is the first move after
        if down {
            port.popup_change_focus(key.key_ref(), event.x, event.y);
        }
        self.held.insert(key.held(), Held::Menu);
        true
    }

    fn lifted(&mut self, port: &mut dyn Port, key: &mut dyn Target, event: &Event, long_popup: bool) -> bool {
        let lift = Lift {
            total_x: event.total_x,
            total_y: event.total_y,
            swiped: event.swiped_y,
            swiped_x: event.swiped_x,
            consumed: event.consumed || long_popup,
            cancelled: event.cancelled,
        };
        let guarded = self.guarded.contains(&key.key_ref());
        let reach = self.reach(port, key);
        let ways = port.ways();
        let outcome = key_swipe::decide(&reach.key, ways, lift, port.in_password_field(), &|| port.now());
        let way = lift_way(&reach.key, ways, lift);
        match key_swipe::guard(outcome, guarded) {
            // consumed when it types nothing too, or a swipe that stayed on the key would type it as a tap
            Outcome::Symbol => key.type_first(self),
            // one that left the key is no click to its touch; consumed, so one on it clicks once
            Outcome::Tap => key.click(self),
            Outcome::Cancel => {}
            Outcome::Swallowed => port.swallowed(),
            Outcome::Shortcut(shortcut) => port.run_shortcut(self, &shortcut, way),
            Outcome::None => return false,
        }
        true
    }
}

/// [key_swipe::own_ways] of `def`'s key: the ways a stroke drawn on it gives way to; `guarded`, not those [Port::guarded]
/// would take.
pub fn own_ways(port: &dyn Port, def: Option<&SwipeKey>, guarded: bool) -> Ways {
    let name = def.and_then(|d| d.shortcut.as_deref());
    name.map_or_else(Ways::default, |name| {
        let (slots, key) = (port.slots(), KeyId::of(name));
        let ways = if guarded { key_swipe::unguarded_ways(&slots, key.name(), port.ways()) } else { port.ways() };
        key_swipe::own_ways(&slots, key.name(), ways)
    })
}

/// What a screen reader offers on `def`'s key besides its tap: each way whose swipe would now run a command or type a
/// text, in [Way::ALL]'s order, with that way's slot (its label as the key shows it). 长按首选 is the long press's own; [Port::guarded] is not asked:
/// an action is picked on purpose, never drawn by a slip.
pub fn actions(port: &dyn Port, def: &SwipeKey) -> Vec<(Way, SwipeSlot)> {
    let key = swiped_key(&port.slots(), def, FirstKind::None);
    let (ways, password) = (port.ways(), port.in_password_field());
    let runs = |way: Way| {
        let (total_x, total_y) = match way {
            Way::Up => (0, -1),
            Way::Down => (0, 1),
            Way::Left => (-1, 0),
            Way::Right => (1, 0),
        };
        let lift = Lift { total_x, total_y, swiped: total_y != 0, swiped_x: total_x != 0, ..Lift::default() };
        matches!(key_swipe::decide(&key, ways, lift, password, &|| port.now()), Outcome::Shortcut(_))
    };
    // 滑选 is a drag's alone: picked as an action it would do nothing
    let selects = |way| matches!(key.slot(way), SwipeSlot::Command { command: KeyCommand::SwipeSelect, .. });
    Way::ALL.into_iter().filter(|&way| runs(way) && !selects(way)).map(|way| (way, said(key.slot(way), port))).collect()
}

// a text's variables filled in where the key draws them so (slot_marks::of), its shown words the label; what it runs is
// left as it is, filled when run
fn said(slot: &SwipeSlot, port: &dyn Port) -> SwipeSlot {
    match slot {
        SwipeSlot::Text { text, variables: true, label } => {
            let shown = label.as_deref().unwrap_or(text);
            let label =
                TextVariables::fills_in(shown).then(|| typed(shown, true, &port.now())).or_else(|| label.clone());
            SwipeSlot::Text { text: text.clone(), variables: true, label }
        }
        _ => slot.clone(),
    }
}

// as [key_swipe::decide] reads a lift: a key with no left nor right (，。, a function key's) is never swiped across
fn lift_way(key: &SwipedKey, ways: Ways, lift: Lift) -> Way {
    lift.way(key.ways(ways).sideways()).0.unwrap_or(Way::Down)
}

/// A key of no name (注音九键's ˉ): its built-in swipe the way the slots' orientation puts a long press's first.
fn swiped_key(slots: &SwipeSlots, def: &SwipeKey, first: FirstKind) -> SwipedKey {
    let has_first = match first {
        FirstKind::BuiltIn => def.own_swipe,
        FirstKind::None => false,
        FirstKind::Output => true,
    };
    let Some(name) = &def.shortcut else { return SwipedKey::unnamed(slots.orientation(), has_first) };
    let id = KeyId::of(name);
    let key = id.name();
    SwipedKey {
        // one that types a character, ，。 too, on every keyboard
        char: types_a_char(key),
        sideways: swipe_editor::sideways(key),
        up: slots.resolve(key, true),
        down: slots.resolve(key, false),
        left: slots.resolve_way(key, Way::Left),
        right: slots.resolve_way(key, Way::Right),
        has_first,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::swipe_slots::SwipeOrientation;

    // ，。: a character key with no left nor right, read up or down as decide reads it whatever the ways on
    #[test]
    fn a_lift_across_a_key_with_no_sides_is_up_or_down() {
        let comma = SwipedKey { sideways: false, ..SwipedKey::unnamed(SwipeOrientation::FirstUp, true) };
        let ways = Ways { up: true, down: true, left: true, right: true };
        let lift = Lift { total_x: 30, total_y: -10, swiped: true, swiped_x: true, ..Lift::default() };
        assert_eq!(lift_way(&comma, ways, lift), Way::Up);
        let letter = SwipedKey { sideways: true, ..comma };
        assert_eq!(lift_way(&letter, ways, lift), Way::Right);
    }
}
