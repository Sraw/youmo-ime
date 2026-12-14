//! The `touch` door's script (`youmo_replay::doors`) on the core's own parts, put together as Android's BaseKeyboard has
//! them: what the app's recordings did comes from these rules, so any platform's door over them can answer it.

use std::path::Path;
use youmo_board::backspace_swipe::{BackspaceSwipe, Release};
use youmo_board::glide::Ways;
use youmo_board::key_gesture::{Action, Event, GestureType, Key, KeyGesture};
use youmo_board::key_swipe::{Lift, Outcome, SwipedKey, decide};
use youmo_board::posted::NEVER;
use youmo_board::swipe_slots::{SwipeSlot, SwipeSlots};
use youmo_engine::phrase::Now;

struct Board {
    density: f32,
    /// Its name and cell.
    keys: Vec<(String, [f32; 4])>,
    held: usize,
    now: i64,
    timer: i64,
    composing: bool,
    back: BackspaceSwipe,
    long: bool,
    lifted: bool,
    did: Vec<String>,
    cursor: i32,
    select: i32,
}

impl Board {
    fn new() -> Self {
        Board {
            density: 0.0,
            keys: Vec::new(),
            held: 0,
            now: 0,
            timer: NEVER,
            composing: false,
            back: BackspaceSwipe::default(),
            long: false,
            lifted: false,
            did: Vec::new(),
            cursor: 0,
            select: 0,
        }
    }

    fn name(&self) -> &str {
        &self.keys[self.held].0
    }

    fn does(&mut self, what: &str) {
        let did = format!("{what} {}", self.name());
        self.did.push(did);
    }

    fn gesture(&self) -> KeyGesture {
        let px = |dp: f32| dp * self.density;
        let mut g = KeyGesture::new(px(8.0));
        let s = g.settings();
        (s.long_press, s.repeat) = (self.name().len() == 1, self.name() == "backspace");
        (s.swipe, s.swipe_threshold_x, s.swipe_threshold_y) = (self.name() != "enter", px(800.0), px(36.0));
        if matches!(self.name(), "space" | "backspace") {
            (s.swipe_repeat, s.axis_lock, s.swipe_threshold_x) = (true, true, px(10.0));
        }
        g
    }

    fn pass(&mut self, g: &mut KeyGesture, to: i64) {
        while self.timer <= to {
            let at = self.timer;
            self.now = at;
            self.timer = g.wake(self, at);
        }
        self.now = to;
    }

    fn answers(&mut self) -> String {
        if !self.lifted {
            return self.did.drain(..).map(|d| format!("= {d}\n")).collect();
        }
        let moved = [("cursor", std::mem::take(&mut self.cursor)), ("select", std::mem::take(&mut self.select))];
        self.did.extend(moved.iter().filter(|m| m.1 != 0).map(|(what, n)| format!("{what} {n}")));
        self.did.drain(..).map(|d| format!("= {d}\n")).collect()
    }
}

impl Key for Board {
    fn size(&self) -> (i32, i32) {
        let [left, top, right, bottom] = self.keys[self.held].1;
        ((right - left) as i32, (bottom - top) as i32)
    }
    fn enabled(&self) -> bool {
        true
    }
    fn uptime_ms(&self) -> i64 {
        self.now
    }
    fn long_press_delay_ms(&self) -> i64 {
        300
    }
    fn wake_at(&mut self, at_ms: i64) {
        self.timer = at_ms;
    }
    fn buzz(&mut self, _: bool) {}
    fn sound(&mut self) {}
    fn show_pressed(&mut self, _: bool) {}
    fn click(&mut self, _: &mut KeyGesture) {
        self.does("click");
    }
    fn long_click(&mut self, _: &mut KeyGesture) -> bool {
        self.long = true;
        false
    }
    fn double_tap(&mut self, _: &mut KeyGesture) {
        self.does("double tap");
    }
    fn repeat(&mut self, g: &mut KeyGesture) {
        if g.hold().repeat(self.composing) {
            self.does("repeat");
        }
    }
    fn hold_began(&mut self, g: &mut KeyGesture) {
        g.hold().press(self.composing);
    }
    fn on_gesture(&mut self, _: &mut KeyGesture, e: &Event) -> bool {
        match (e.kind, self.name()) {
            (GestureType::Down, _) => {
                self.long = false;
                self.back.on_touch_down();
                false
            }
            (GestureType::Up, _) if self.long => {
                self.does("other");
                true
            }
            (GestureType::Move, "space") => {
                self.cursor += e.count_x;
                e.count_x != 0
            }
            (GestureType::Move, "backspace") if e.count_x != 0 => {
                if self.back.on_move(self.composing) {
                    self.select += e.count_x;
                }
                true
            }
            (GestureType::Up, "backspace") => {
                match self.back.on_release(e.total_x) {
                    Release::DeleteSelection => self.did.push("delete".into()),
                    Release::ResetComposition => self.did.push("drop".into()),
                    Release::None => {}
                }
                false
            }
            (GestureType::Up, name) if name.len() == 1 => {
                let (id, slots) = (format!("full/{name}"), SwipeSlots::default());
                let (up, down) = (slots.resolve(&id, true), slots.resolve(&id, false));
                let (left, right) = (SwipeSlot::Empty, SwipeSlot::Empty);
                let key = SwipedKey { char: true, sideways: true, up, down, left, right, has_first: true };
                let lift = Lift {
                    total_y: e.total_y,
                    swiped: e.swiped_y,
                    consumed: e.consumed,
                    cancelled: e.cancelled,
                    ..Lift::default()
                };
                let now = || Now::new(2026, 12, 8, 9, 0, 0);
                match decide(&key, Ways::BOTH, lift, false, &now) {
                    Outcome::Symbol => self.does("other"),
                    Outcome::Tap => self.does("click"),
                    _ => return false,
                }
                true
            }
            _ => false,
        }
    }
}

fn played(script: &str) -> String {
    let (mut board, mut gesture) = (Board::new(), KeyGesture::new(0.0));
    let mut out = String::new();
    for line in script.lines() {
        let f: Vec<&str> = line.split(' ').collect();
        let n = |i: usize| f[i].parse::<f32>().unwrap();
        if let Ok(t) = f[0].parse() {
            board.pass(&mut gesture, t);
        }
        // the next touch, or another recording
        if f[0] == "#" || f.len() == 4 {
            out += &board.answers();
        }
        match f[..] {
            ["#", _] => board = Board::new(),
            ["density", _] => board.density = n(1),
            ["key", name, ..] => board.keys.push((name.into(), [n(2), n(3), n(4), n(5)])),
            [_, "composing", on] => board.composing = on == "1",
            [_, action, ..] => {
                let (x, y) = (n(2), n(3));
                let action = match action {
                    "down" => Action::Down,
                    "move" => Action::Move,
                    _ => Action::Up,
                };
                if action == Action::Down {
                    let on = |k: &(String, [f32; 4])| x >= k.1[0] && y >= k.1[1] && x < k.1[2] && y < k.1[3];
                    board.held = board.keys.iter().position(on).expect("a key there");
                    gesture = board.gesture();
                }
                board.lifted = action == Action::Up;
                let [left, top, ..] = board.keys[board.held].1;
                let now = board.now;
                gesture.on_touch(&mut board, action, x - left, y - top, 0, now);
            }
            _ => panic!("{line}"),
        }
        out += line;
        out.push('\n');
    }
    out + &board.answers()
}

#[test]
fn the_rules_do_what_the_apps_recordings_did() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let (_, script, expected) = youmo_replay::doors::cases(&root).into_iter().find(|c| c.0 == "touch").unwrap();
    let got = played(&script);
    for (i, (g, e)) in got.lines().zip(expected.lines()).enumerate() {
        assert_eq!(
            g,
            e,
            "line {} after\n{}",
            i + 1,
            got.lines().skip(i.saturating_sub(6)).take(6).collect::<Vec<_>>().join("\n")
        );
    }
    assert_eq!(got, expected);
}
