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

    /// The key is one a stroke starts on and something is typed ([crate::typing::TypingClock::typing]), the guard on:
    /// its swipes that edit do nothing ([key_swipe::guard]). Asked once a touch of the key, at its down, or at its first
    /// move where its down never came here; kept to its lift: a letter's wait that ends mid-swipe would let the lift edit
    /// after all.
    fn guarded(&self) -> bool {
        false
    }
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

/// How far a finger goes, in px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thresholds {
    pub swipe: f32,
    /// Sideways, for a key that swipes only up and down: farther than any finger goes.
    pub disabled: f32,
    /// 滑选's: a character there as far as one it deletes.
    pub select: f32,
    /// Well over a sideways step, so a slide's drift moves no line.
    pub line: f32,
}

impl Thresholds {
    /// `density`: px a dp.
    pub fn of(density: f32) -> Self {
        Self { swipe: 36.0 * density, disabled: 800.0 * density, select: 10.0 * density, line: 28.0 * density }
    }

    /// Sets `settings`, a key's gesture's, up for `def`'s swipes; whether it has any to take its touch
    /// ([KeySwipeTouch::touched]). Its [swipes_off](crate::key_gesture::Key::swipes_off) is [KeySwipeTouch::swipes_off],
    /// with or without them. The thresholds alone: a key made while a touch is inside a platform's door (its typing
    /// guard looks over the keys shown) is attached as any other.
    pub fn attach(&self, settings: &mut Settings, def: &SwipeKey) -> bool {
        // with or without its swipes: a tap rolled off toward the next key still types
        let types = def.shortcut.as_ref().is_some_and(|name| types_a_char(KeyId::of(name).name()));
        settings.cancel_distance_keys = if types { TAP_REACH_KEYS } else { 0.0 };
        if !def.own_swipe && def.shortcut.is_none() {
            return false;
        }
        settings.swipe = true;
        settings.swipe_threshold_y = self.swipe;
        if !def.both_ways {
            settings.swipe_threshold_x = self.disabled;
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
        Some(if KeySwipeTouch::sideways(def) && ways.sideways() { self.swipe } else { self.disabled })
    }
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
    /// Each key's [Port::guarded] for its touch now: what its bubble shows and its lift runs both read it.
    guarded: HashMap<KeyRef, bool>,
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
            guarded: HashMap::new(),
        }
    }

    /// Some key's swipe holds its touch (滑选, a menu it opened) till the lift.
    pub fn holds(&self) -> bool {
        !self.held.is_empty()
    }

    pub fn began(&mut self, key: KeyRef) {
        self.reaches.remove(&key);
        self.bubble_gone.remove(&key);
        self.guarded.remove(&key);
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
        let guarded = self.guarded(port, key.key_ref());
        let swiped = &self.reach(port, key).key;
        let preview = key_swipe::preview(swiped, port.ways(), total, port.in_password_field(), &|| port.now());
        key_swipe::guard_preview(preview, guarded)
    }

    // a move whose down this touch never saw (a key not yet attached at it) asks now: never a preview the lift would not run
    fn guarded(&mut self, port: &dyn Port, key: KeyRef) -> bool {
        *self.guarded.entry(key).or_insert_with(|| port.guarded())
    }

    fn reach(&mut self, port: &dyn Port, key: &mut dyn Target) -> &Reach {
        let (key_ref, def) = (key.key_ref(), key.key());
        if !self.reaches.get(&key_ref).is_some_and(|r| Arc::ptr_eq(&r.def, &def)) {
            let first = key.first();
            self.reaches.insert(key_ref, Reach { key: swiped_key(&port.slots(), &def, first), def });
        }
        &self.reaches[&key_ref]
    }

    /// [Thresholds::attach] with this touch's.
    pub fn attach(&self, settings: &mut Settings, def: &SwipeKey) -> bool {
        self.thresholds.attach(settings, def)
    }

    /// [Thresholds::across] with this touch's.
    pub fn across(&self, def: &SwipeKey, ways: Ways) -> Option<f32> {
        self.thresholds.across(def, ways)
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
                self.guarded(port, key_ref);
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
        let guarded = self.guarded(port, key.key_ref());
        let reach = self.reach(port, key);
        let ways = port.ways();
        let outcome = key_swipe::decide(&reach.key, ways, lift, port.in_password_field(), &|| port.now());
        let way = lift_way(&reach.key, ways, lift);
        match key_swipe::guard(outcome, guarded) {
            // consumed when it types nothing too, or a swipe that stayed on the key would type it as a tap
            Outcome::Symbol => key.type_first(self),
            // one that left the key is no click to its touch; consumed, so one on it clicks once
            Outcome::Tap => key.click(self),
            // the guard's: nothing, said or done
            Outcome::Cancel | Outcome::Swallowed => {}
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

    // the guard flips after its first answer: asked once a touch, the bubble and the lift both read that one
    struct Guarding {
        slots: Arc<SwipeSlots>,
        asked: std::cell::Cell<u32>,
        ran: Vec<KeyShortcut>,
    }

    impl Port for Guarding {
        fn now(&self) -> Now {
            Now::new(2026, 12, 15, 9, 0, 0)
        }
        fn in_password_field(&self) -> bool {
            false
        }
        fn slots(&self) -> Arc<SwipeSlots> {
            self.slots.clone()
        }
        fn ways(&self) -> Ways {
            Ways { up: true, down: true, left: true, right: true }
        }
        fn lines(&self, _: i32) -> Vec<Line> {
            Vec::new()
        }
        fn swipe_select(&mut self, _: &mut KeySwipeTouch, _: i32, _: &[Line]) {}
        fn begin_swipe_select(&mut self, _: &mut KeySwipeTouch) {}
        fn end_swipe_select(&mut self, _: &mut KeySwipeTouch) {}
        fn run_shortcut(&mut self, _: &mut KeySwipeTouch, shortcut: &KeyShortcut, _: Way) {
            self.ran.push(shortcut.clone());
        }
        fn dismiss(&mut self, _: KeyRef) {}
        fn popup_change_focus(&mut self, _: KeyRef, _: f32, _: f32) {}
        fn popup_trigger(&mut self, _: &mut KeySwipeTouch, _: KeyRef, _: bool) -> bool {
            false
        }
        fn guarded(&self) -> bool {
            self.asked.set(self.asked.get() + 1);
            self.asked.get() == 1
        }
    }

    struct V(Arc<SwipeKey>);

    impl Target for V {
        fn key_ref(&self) -> KeyRef {
            KeyRef(1)
        }
        fn held(&self) -> HeldKey {
            HeldKey(1)
        }
        fn key(&self) -> Arc<SwipeKey> {
            self.0.clone()
        }
        fn first(&mut self) -> FirstKind {
            FirstKind::Output
        }
        fn buzz(&mut self) {}
        fn click(&mut self, _: &mut KeySwipeTouch) {}
        fn show_bubble(&mut self) {}
        fn show_edit_menu(&mut self, _: &mut KeySwipeTouch, _: bool, _: bool) -> bool {
            false
        }
        fn show_input_method_menu(&mut self, _: &mut KeySwipeTouch, _: bool) -> bool {
            false
        }
        fn placed(&self) -> bool {
            false
        }
        fn type_first(&mut self, _: &mut KeySwipeTouch) {}
    }

    // a key made while the touch was in the door: its down never came, the bubbles ask first
    #[test]
    fn a_touch_whose_down_never_came_asks_the_guard_once_for_its_bubbles_and_lift() {
        let mut slots = SwipeSlots::default();
        slots.set_way("full/v", Way::Down, SwipeSlot::from(KeyShortcut::Command(KeyCommand::Paste)));
        let mut port = Guarding { slots: Arc::new(slots), asked: Default::default(), ran: Vec::new() };
        let mut v = V(Arc::new(SwipeKey { shortcut: Some("full/v".into()), own_swipe: false, both_ways: false }));
        let mut touch = KeySwipeTouch::new(Thresholds { swipe: 24.0, disabled: 800.0, select: 10.0, line: 28.0 });
        touch.began(KeyRef(1));
        for _ in 0..2 {
            assert_eq!(
                touch.bubble(&port, &mut v, (0, 1), false, false),
                Bubble::Shows(Preview::Own),
                "guarded: v, no 粘贴"
            );
        }
        let up = Event {
            kind: GestureType::Up,
            consumed: false,
            x: 0.0,
            y: 60.0,
            count_x: 0,
            count_y: 1,
            total_x: 0,
            total_y: 1,
            cancelled: false,
            swiped_y: true,
            swiped_x: false,
            count_cross_y: 0,
            tap_gone: false,
            last_finger: true,
        };
        assert!(touch.touched(&mut port, &mut v, &up, &mut false));
        assert_eq!(port.asked.get(), 1, "the guard asked once");
        assert!(port.ran.is_empty(), "no paste: {:?}", port.ran);
        // the next touch asks anew, unguarded now: the same move shows the paste, so the one above was the guard's
        touch.began(KeyRef(1));
        let paste = Preview::Shortcut(KeyShortcut::Command(KeyCommand::Paste));
        assert_eq!(touch.bubble(&port, &mut v, (0, 1), false, false), Bubble::Shows(paste));
        assert_eq!(port.asked.get(), 2);
    }
}
