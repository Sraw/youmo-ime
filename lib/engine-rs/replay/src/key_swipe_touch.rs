//! A key's whole touch, swipes and all the keyboard was told, as Kotlin's ime-core has it (parity/keys/key-swipe-touch).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use youmo_board::glide::Ways;
use youmo_board::key_gesture::{Event, GestureType, KeyGesture};
use youmo_board::key_swipe::Preview;
use youmo_board::key_swipe_touch::{
    self, Bubble, FirstKind, HeldKey, KeyRef, KeySwipeTouch, Port, SwipeKey, Target, Thresholds,
};
use youmo_board::shortcut::{KeyShortcut, press_key, typed};
use youmo_board::space_cursor::{Line, vertical};
use youmo_board::swipe_slots::{SwipeSlots, Way};
use youmo_engine::phrase::Now;

use crate::golden::fields;

fn now(minute: i32) -> Now {
    Now::new(2026, 12, 8, 9 + minute / 60, minute % 60, 7)
}

fn ways(bits: i32) -> Ways {
    Ways { up: bits & 1 != 0, down: bits & 2 != 0, left: bits & 4 != 0, right: bits & 8 != 0 }
}

fn shortcut(s: &KeyShortcut) -> String {
    match s {
        KeyShortcut::Command(command) => command.key().into(),
        KeyShortcut::Text { text, variables } => format!("text {variables} {text}"),
        KeyShortcut::Press(c) => press_key(*c),
        KeyShortcut::None => "none".into(),
    }
}

type Told = Rc<RefCell<Vec<String>>>;

/// `set`: the ways, a password field, then whether a menu opens, the key is placed and a popup triggers.
#[derive(Default)]
struct Board {
    told: Told,
    slots: Arc<SwipeSlots>,
    set: Vec<i32>,
}

impl Board {
    fn tell(&self, what: String) {
        self.told.borrow_mut().push(what);
    }
}

impl Port for Board {
    fn now(&self) -> Now {
        now(5)
    }

    fn in_password_field(&self) -> bool {
        self.set[1] == 1
    }

    fn slots(&self) -> Arc<SwipeSlots> {
        self.slots.clone()
    }

    fn ways(&self) -> Ways {
        ways(self.set[0])
    }

    fn lines(&self, steps: i32) -> Vec<Line> {
        vertical(steps, true, false)
    }

    fn swipe_select(&mut self, _: &mut KeySwipeTouch, steps: i32, lines: &[Line]) {
        self.tell(format!("select {steps} {lines:?}"));
    }

    fn begin_swipe_select(&mut self, _: &mut KeySwipeTouch) {
        self.tell("begin".into());
    }

    fn end_swipe_select(&mut self, _: &mut KeySwipeTouch) {
        self.tell("end".into());
    }

    fn run_shortcut(&mut self, touch: &mut KeySwipeTouch, s: &KeyShortcut, way: Way) {
        let slot = (0..6).any(|k| touch.slot(KeyRef(k), way).is_some_and(|slot| slot.shortcut() == *s));
        assert!(slot, "a slot's of its touch");
        self.tell(format!("run {}", shortcut(s)));
    }

    fn dismiss(&mut self, key: KeyRef) {
        self.tell(format!("dismiss k{}", key.0));
    }

    fn popup_change_focus(&mut self, key: KeyRef, x: f32, y: f32) {
        self.tell(format!("focus k{} {x} {y}", key.0));
    }

    fn popup_trigger(&mut self, _: &mut KeySwipeTouch, key: KeyRef, cancelled: bool) -> bool {
        self.tell(format!("trigger k{} {cancelled}", key.0));
        self.set[4] == 1
    }
}

struct Key {
    told: Told,
    key_ref: KeyRef,
    key: Arc<SwipeKey>,
    kind: FirstKind,
    // as it was asked for last
    first: (i32, FirstKind),
    opens: bool,
    placed: bool,
}

impl Key {
    fn preview(&self, shows: &Preview) {
        let (text, words, shown) = match shows {
            Preview::Own => ("own".into(), false, false),
            Preview::Symbol => (format!("first{} alt", self.first.0), false, self.first.1 == FirstKind::Output),
            Preview::Shortcut(KeyShortcut::Command(command)) => (format!("<{}>", command.key()), true, false),
            Preview::Shortcut(KeyShortcut::Text { text, variables }) => (typed(text, *variables, &now(5)), true, false),
            Preview::Shortcut(KeyShortcut::Press(c)) => (c.to_string(), true, false),
            Preview::Shortcut(KeyShortcut::None) => (String::new(), true, false),
        };
        self.tell(format!("preview k{} {} {text} {words} {shown}", self.key_ref.0, self.key_ref.0 == 1));
    }

    fn tell(&self, what: String) {
        self.told.borrow_mut().push(what);
    }
}

impl Target for Key {
    fn key_ref(&self) -> KeyRef {
        self.key_ref
    }

    fn held(&self) -> HeldKey {
        HeldKey(self.key_ref.0)
    }

    fn key(&self) -> Arc<SwipeKey> {
        self.key.clone()
    }

    fn first(&mut self) -> FirstKind {
        self.first = (self.first.0 + 1, self.kind);
        self.tell("first".into());
        self.kind
    }

    fn buzz(&mut self) {
        self.tell("buzz".into());
    }

    fn click(&mut self, _: &mut KeySwipeTouch) {
        self.tell("click".into());
    }

    fn show_bubble(&mut self) {
        self.tell("bubble own".into());
    }

    fn show_edit_menu(&mut self, _: &mut KeySwipeTouch, password: bool, down: bool) -> bool {
        self.tell(format!("edit menu {password} {down}"));
        self.opens
    }

    fn show_input_method_menu(&mut self, _: &mut KeySwipeTouch, down: bool) -> bool {
        self.tell(format!("method menu {down}"));
        self.opens
    }

    fn placed(&self) -> bool {
        self.placed
    }

    fn type_first(&mut self, _: &mut KeySwipeTouch) {
        self.tell(format!("type first{} {:?}", self.first.0, self.first.1));
    }
}

/// KeyTouchParityTest's.
fn keys(told: &Told) -> Vec<(Key, bool)> {
    let keys = [
        (Some("full/a"), false, false),
        (Some("space"), false, true),
        (Some("comma"), true, false),
        (None, true, false),
        (None, false, false),
        (Some("fn/backspace"), false, true),
    ];
    let key = |(i, (name, own_swipe, both_ways)): (usize, (Option<&str>, bool, bool))| {
        let key = Key {
            told: told.clone(),
            key_ref: KeyRef(i as u32),
            key: Arc::new(SwipeKey { shortcut: name.map(Into::into), own_swipe, both_ways }),
            kind: FirstKind::Output,
            first: (0, FirstKind::Output),
            opens: false,
            placed: false,
        };
        (key, false)
    };
    keys.into_iter().enumerate().map(key).collect()
}

pub(crate) fn key_swipe_touch(lines: &[&str]) -> Vec<String> {
    let fresh = || KeySwipeTouch::new(Thresholds { swipe: 24.0, disabled: 800.0, select: 10.0, line: 28.0 });
    let (mut touch, mut board, mut all) = (fresh(), Board::default(), Vec::new());
    fields(lines, |f| {
        let op: Vec<&str> = f[0].split(' ').collect();
        let numbers = |from: usize| -> Vec<i32> { op[from..].iter().map(|n| n.parse().unwrap()).collect() };
        match op[0] {
            "new" => {
                touch = fresh();
                all = keys(&board.told);
                board.slots = Arc::new(SwipeSlots::parse(f[1]));
                board.set = numbers(1);
            }
            "slots" => board.slots = Arc::new(SwipeSlots::parse(f[1])),
            "set" => board.set = numbers(1),
            kind => {
                let (key, popup) = &mut all[op[1].parse::<usize>().unwrap()];
                (key.opens, key.placed) = (board.set[2] == 1, board.set[3] == 1);
                match kind {
                    "remake" => {
                        let SwipeKey { shortcut, own_swipe, both_ways } = &*key.key;
                        let (shortcut, own_swipe, both_ways) = (shortcut.clone(), *own_swipe, *both_ways);
                        key.key = Arc::new(SwipeKey { shortcut, own_swipe, both_ways });
                    }
                    "long" => *popup = true,
                    "ways" => {
                        let ways = [Some(&*key.key), None].map(|k| key_swipe_touch::own_ways(&board, k, false));
                        // left and right said only once on: the golden text from before them stays
                        let said = |w: Ways| {
                            let side = if w.sideways() {
                                format!(", left={}, right={}", w.left, w.right)
                            } else {
                                String::new()
                            };
                            format!("Ways(up={}, down={}{side})", w.up, w.down)
                        };
                        key.tell(ways.map(said).join(" "));
                    }
                    "attach" => {
                        let mut g = KeyGesture::new(20.0);
                        let taken = touch.attach(g.settings(), &key.key);
                        let s = g.settings();
                        key.tell(format!(
                            "{taken} {} {} {} {} {} {}",
                            s.cancel_distance_keys,
                            s.swipe,
                            s.swipe_threshold_x,
                            s.swipe_threshold_y,
                            s.axis_lock,
                            board.ways().all_off()
                        ));
                    }
                    "first" => {
                        let kinds = [FirstKind::BuiltIn, FirstKind::None, FirstKind::Output];
                        key.kind = kinds.into_iter().find(|k| format!("{k:?}") == op[2]).unwrap();
                    }
                    _ => {
                        let n = numbers(2);
                        let event = Event {
                            kind: match kind {
                                "down" => GestureType::Down,
                                "move" => GestureType::Move,
                                _ => GestureType::Up,
                            },
                            consumed: n.get(8) == Some(&1),
                            x: n[0] as f32,
                            y: n[1] as f32,
                            count_x: 0,
                            count_y: n[2],
                            total_x: 0,
                            total_y: n[3],
                            cancelled: n[5] == 1,
                            swiped_y: n[4] == 1,
                            swiped_x: false,
                            count_cross_y: 0,
                            tap_gone: n[6] == 1,
                            last_finger: n[7] == 1,
                        };
                        let taken = touch.touched(&mut board, key, &event, popup);
                        key.tell(taken.to_string());
                        match event.kind {
                            GestureType::Down => {}
                            GestureType::Move => {
                                match touch.bubble(&board, key, (0, event.total_y), event.tap_gone, *popup) {
                                    Bubble::StaysGone => {}
                                    Bubble::Dismiss => board.dismiss(key.key_ref),
                                    Bubble::Shows(shows) => key.preview(&shows),
                                }
                            }
                            GestureType::Up if event.last_finger => board.dismiss(key.key_ref),
                            GestureType::Up => {}
                        }
                    }
                }
            }
        }
        let told = board.told.take();
        if told.is_empty() { vec![String::new()] } else { told }
    })
}
