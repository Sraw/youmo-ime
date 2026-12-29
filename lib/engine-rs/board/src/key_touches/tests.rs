use super::{Act, KeySpec, Kind, Live, NO_KEY, Touches};
use crate::board_touch::Pointer;
use crate::posted::NEVER;
use crate::shortcut::KeyCommand;
use crate::stroke_lift::StrokeLift;
use crate::swipe_slots::Way;
use crate::two_finger::Gestures;

// as a platform that undoes nothing
const DONE: [KeyCommand; 11] = [
    KeyCommand::SelectAll,
    KeyCommand::Copy,
    KeyCommand::Cut,
    KeyCommand::Paste,
    KeyCommand::Clear,
    KeyCommand::Restore,
    KeyCommand::EditMenu,
    KeyCommand::SwipeSelect,
    KeyCommand::ChooseInputMethod,
    KeyCommand::StrokeHeng,
    KeyCommand::SwitchInputMethod,
];

const W: f32 = 100.0;

fn key(def: &str, at: usize) -> KeySpec {
    let cell = [at as f32 * W, 0.0, (at + 1) as f32 * W, 150.0];
    let letter = def.len() == 1;
    KeySpec {
        def: def.into(),
        hit: cell,
        cell,
        kind: match def {
            "space" => Kind::Space,
            "backspace" => Kind::Backspace,
            _ => Kind::Plain,
        },
        shortcut: Some(if letter { format!("full/{def}") } else { format!("fn/{def}") }),
        first: letter,
        long: letter,
        picks: letter,
        double_tap: def == "shift",
        bubble: letter,
        letters: if letter { def.into() } else { String::new() },
        writes: letter,
        stroked: false,
        disabled: false,
    }
}

struct Board {
    touches: Touches,
    keys: Vec<String>,
    live: Live,
    typed: Vec<String>,
    trail: usize,
}

impl Board {
    fn new(defs: &[&str]) -> Self {
        Self::at_density(defs, 2.5)
    }

    fn at_density(defs: &[&str], density: f32) -> Self {
        let mut touches = Touches::new(density, &DONE);
        let numbers = touches.keys(defs.iter().enumerate().map(|(i, d)| key(d, i)).collect());
        assert_eq!(numbers, (1..=defs.len() as u32).collect::<Vec<_>>());
        Self {
            touches,
            keys: defs.iter().map(|d| d.to_string()).collect(),
            live: Live { now: 1000, ..Live::default() },
            typed: Vec::new(),
            trail: 0,
        }
    }

    // the looks aside
    fn told(&mut self, acts: Vec<(u32, Act)>) {
        for (n, act) in acts {
            if let Act::Glided { path, centres } = &act {
                self.typed.push(format!("glided {} over {}", path.len() / 2, centres.len()));
                continue;
            }
            if let Act::Stroke(stroke) = &act {
                self.typed.push(format!("stroke {stroke}"));
                continue;
            }
            if let Act::Tone(tone) = &act {
                self.typed.push(format!("tone {tone}"));
                continue;
            }
            if let Act::TwoFinger(command) = &act {
                self.typed.push(format!("two {command}"));
                continue;
            }
            if let Act::Trail(line) = &act {
                self.trail = line.len() / 2;
                continue;
            }
            let key = &self.keys[n as usize - 1];
            match act {
                Act::Click(..) => self.typed.push(key.clone()),
                Act::Pressed(_) | Act::Feel { .. } | Act::Reached | Act::Bubble | Act::BubbleGone => {}
                act => self.typed.push(format!("{key} {act:?}")),
            }
        }
    }

    fn pass(&mut self, ms: i64) {
        let end = self.live.now + ms;
        while self.touches.wake_at() <= end {
            self.live.now = self.touches.wake_at();
            let acts = self.touches.wake(&self.live);
            self.told(acts);
        }
        self.live.now = end;
    }

    fn down(&mut self, id: i32, at: f32, down: &[i32]) {
        let acts = self.touches.down(id, at * W, 75.0, self.live.now, down, &self.live);
        self.told(acts);
    }

    fn moved(&mut self, id: i32, at: f32, y: f32) {
        self.event(&[(id, at, y)], &[]);
    }

    fn event(&mut self, fingers: &[(i32, f32, f32)], past: &[(i32, f32, f32)]) {
        let at = |points: &[(i32, f32, f32)]| -> Vec<Pointer> {
            points.iter().map(|&(id, at, y)| Pointer { id, x: at * W, y }).collect()
        };
        let acts = self.touches.moved(&at(fingers), &at(past), self.live.now, &self.live);
        self.told(acts);
    }

    fn up(&mut self, id: i32, at: f32, y: f32) {
        self.up_at(id, at, y, self.live.now);
    }

    fn up_at(&mut self, id: i32, at: f32, y: f32, time: i64) {
        let acts = self.touches.up(id, at * W, y, time, &self.live);
        self.told(acts);
    }

    fn took(&mut self) -> String {
        std::mem::take(&mut self.typed).join("; ")
    }
}

#[test]
fn each_thumb_types_its_key() {
    two_thumbs(false, false);
    two_thumbs(true, false);
    // two fingers that never go far together are no gesture
    two_thumbs(false, true);
    two_thumbs(true, true);
}

fn two_thumbs(glide: bool, gestures: bool) {
    let mut b = Board::new(&["a", "b", "c", "d", "e", "f", "g", "h"]);
    b.live.glide = glide;
    if gestures {
        b.live.two_fingers = Gestures::default().commands();
    }
    let mut expected = Vec::new();
    let mut seed = 7u64;
    let mut next = |n: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };
    // two down at once, some on the same key, rolled a little before they lift, in either order: each types as it lifts
    let mut held: Vec<(i32, usize, f32)> = Vec::new();
    for i in 0..4000 {
        if held.len() < 2 && (held.is_empty() || next(3) > 0) {
            let k = next(8) as usize;
            let at = k as f32 + 0.1 + next(80) as f32 / 100.0;
            let id = if held.iter().any(|h| h.0 == 0) { 1 } else { 0 };
            held.push((id, k, at));
            b.down(id, at, &held.iter().map(|h| h.0).collect::<Vec<_>>());
        } else {
            let (id, k, at) = held.remove(next(held.len() as u64) as usize);
            if i % 2 == 0 {
                b.moved(id, at + 0.2, 80.0);
            }
            b.up(id, at + 0.2, 80.0);
            expected.push(b.keys[k].clone());
        }
        b.pass(next(30) as i64);
    }
    while let Some((id, k, at)) = held.pop() {
        b.up(id, at, 75.0);
        expected.push(b.keys[k].clone());
    }
    assert_eq!(b.typed, expected);
    assert_eq!(b.touches.wake_at(), NEVER);
}

// @Uat("KB-451")
#[test]
fn two_fingers_swiped_together_run_their_command_and_type_nothing() {
    for (gestures, took) in [(true, "two filter_kind"), (false, "")] {
        let mut b = Board::new(&["a", "b", "c", "d", "e", "f", "g", "h"]);
        if gestures {
            b.live.two_fingers = Gestures::default().commands();
        }
        b.down(0, 2.5, &[0]);
        b.live.now += 40;
        b.down(1, 6.5, &[0, 1]);
        for i in 1..=6 {
            b.live.now += 16;
            let left = 0.25 * i as f32;
            b.event(&[(0, 2.5 - left, 75.0), (1, 6.5 - left, 75.0)], &[]);
        }
        b.up(1, 5.0, 75.0);
        b.up(0, 1.0, 75.0);
        let all = b.took();
        let told: Vec<_> =
            all.split("; ").filter(|t| !t.is_empty() && !t.contains("Popup") && !t.contains("Bubble")).collect();
        // off, each key went off its own: nothing typed either
        assert_eq!(told.join("; "), took, "{all}");
    }
}

#[test]
fn a_down_after_a_gesture_no_lift_ended_types_as_ever() {
    let mut b = Board::new(&["a", "b", "c", "d", "e", "f", "g", "h"]);
    b.live.two_fingers = Gestures::default().commands();
    b.down(0, 2.5, &[0]);
    b.live.now += 40;
    b.down(1, 6.5, &[0, 1]);
    for i in 1..=6 {
        b.live.now += 16;
        let left = 0.25 * i as f32;
        b.event(&[(0, 2.5 - left, 75.0), (1, 6.5 - left, 75.0)], &[]);
    }
    assert!(b.took().contains("two filter_kind"));
    // no lift told (the keyboard hidden by the command, a platform's cleanup missed): the next down is a new touch
    b.live.now += 500;
    b.down(2, 4.5, &[2]);
    b.live.now += 60;
    b.up(2, 4.5, 75.0);
    assert!(b.typed.contains(&"e".to_string()), "{:?}", b.typed);
}

// 14 键's UI for "ui", 左滑 and 右滑 on: each finger's steps are its own, not the way from one thumb to the other
// @Uat("PY-119")
#[test]
fn two_thumbs_on_one_wide_key_both_type_with_the_swipes_across_on() {
    // Android and HarmonyOS tell every finger at each move, the iPhone those that moved
    for told in [&[(0, 0.27, 75.0), (1, 0.75, 75.0)][..], &[(0, 0.27, 75.0)]] {
        let mut b = Board::at_density(&["u"], 1.0);
        b.live = Live { left: true, right: true, up: true, down: true, long_press_ms: 300, ..b.live };
        b.down(0, 0.25, &[0]);
        b.pass(40);
        b.down(1, 0.75, &[0, 1]);
        b.event(told, &[]);
        b.pass(20);
        b.event(told, &[]);
        b.up(0, 0.27, 75.0);
        b.pass(30);
        b.up(1, 0.75, 75.0);
        assert_eq!("u; u", b.took());
    }
}

#[test]
fn a_thumb_that_swipes_leaves_the_others_tap_on_that_key() {
    let mut b = Board::at_density(&["u"], 1.0);
    b.live = Live { left: true, right: true, long_press_ms: 300, ..b.live };
    b.touches.set_swipes("@1\tfirst-up\nfull/u.left\tcopy");
    b.down(0, 0.25, &[0]);
    b.down(1, 0.75, &[0, 1]);
    b.event(&[(0, 0.25, 75.0), (1, 0.3, 75.0)], &[]);
    assert_eq!("u BubbleCommand(\"copy\")", b.took());
    b.up(0, 0.25, 75.0);
    assert_eq!("u", b.took());
    b.up(1, 0.3, 75.0);
    assert!(b.took().contains("copy"));
}

// 14 键's two letters: one swiped for its mark, the other tapped, whichever lifts first
// @Uat("PY-119")
#[test]
fn a_swipe_that_lifts_first_leaves_the_others_tap_on_that_key() {
    for swiped_first in [true, false] {
        let mut b = Board::new(&["u"]);
        b.down(0, 0.25, &[0]);
        b.pass(40);
        b.down(1, 0.75, &[0, 1]);
        b.event(&[(0, 0.25, -20.0), (1, 0.75, 75.0)], &[]);
        let lift = |b: &mut Board, swiped: bool| if swiped { b.up(0, 0.25, -20.0) } else { b.up(1, 0.75, 75.0) };
        lift(&mut b, swiped_first);
        lift(&mut b, !swiped_first);
        assert_eq!(b.typed.iter().filter(|t| *t == "u").count(), 1, "{:?}", b.typed);
        assert_eq!(b.typed.iter().filter(|t| *t == "u First").count(), 1, "{:?}", b.typed);
    }
}

// a key whose swipe repeats: one thumb slides on it, the other taps it before the first lifts, or lifts after it
#[test]
fn a_slide_on_space_or_backspace_leaves_the_others_tap_on_that_key() {
    for (key, slid) in [("space", "space Cursor("), ("backspace", "backspace DeleteMove(")] {
        for tap_first in [true, false] {
            let mut b = Board::new(&["a", key]);
            b.down(1, 1.9, &[1]);
            b.pass(40);
            for i in 1..=4 {
                b.moved(1, 1.9 - 0.2 * i as f32, 75.0);
            }
            b.down(0, 1.5, &[0, 1]);
            b.pass(40);
            let lift = |b: &mut Board, tap: bool| if tap { b.up(0, 1.5, 75.0) } else { b.up(1, 1.1, 75.0) };
            lift(&mut b, tap_first);
            lift(&mut b, !tap_first);
            assert!(b.typed.iter().any(|t| t.starts_with(slid)), "{tap_first} {:?}", b.typed);
            // the selection's own too: a slide's deletes at its lift no more once another finger is on the key
            assert_eq!(b.typed.iter().filter(|t| *t == key).count(), 1, "{tap_first} {:?}", b.typed);
            assert_eq!(b.typed.last().map(String::as_str), Some(key), "{tap_first} {:?}", b.typed);
        }
    }
}

// one that comes down while another picks from the popup
#[test]
fn a_finger_down_under_a_popup_is_no_tap() {
    let mut b = Board::new(&["a"]);
    b.down(0, 0.25, &[0]);
    b.pass(400);
    b.moved(0, 0.3, 40.0);
    b.down(1, 0.75, &[0, 1]);
    b.pass(20);
    b.up(1, 0.75, 75.0);
    b.up(0, 0.3, 40.0);
    assert!(b.typed.iter().any(|t| t.starts_with("a PopupUp")), "{:?}", b.typed);
    assert!(!b.typed.contains(&"a".to_string()), "{:?}", b.typed);
}

// the popup is the key's: the finger that lifts after it picked types no tap
#[test]
fn a_popup_picked_by_one_finger_is_no_tap_of_the_others() {
    for picks in [0, 1] {
        let mut b = Board::new(&["a"]);
        b.down(0, 0.25, &[0]);
        b.pass(40);
        b.down(1, 0.75, &[0, 1]);
        b.pass(300);
        b.up(picks, 0.5, 75.0);
        b.up(1 - picks, 0.5, 75.0);
        assert!(b.typed.iter().any(|t| t == "a PopupUp { cancelled: false }"), "{:?}", b.typed);
        assert!(!b.typed.contains(&"a".to_string()), "{:?}", b.typed);
    }
}

#[test]
fn a_key_redrawn_under_the_finger_still_types() {
    let mut b = Board::new(&["a", "shift"]);
    b.down(0, 1.5, &[0]);
    // 分词 in Shift's place
    b.keys.push("separator".into());
    assert_eq!(b.touches.keys(vec![key("a", 0), key("separator", 1)]), [1, 3]);
    b.up(0, 1.5, 75.0);
    assert_eq!(b.took(), "shift");
    b.down(0, 1.5, &[0]);
    b.up(0, 1.5, 75.0);
    assert_eq!(b.took(), "separator");
}

#[test]
fn swipes_and_holds() {
    let mut b = Board::new(&["a", "space", "backspace", "shift"]);
    b.down(0, 0.5, &[0]);
    b.moved(0, 0.5, -20.0);
    b.up(0, 0.5, -20.0);
    assert_eq!(b.took(), "a BubbleFirst; a First");
    b.down(0, 0.5, &[0]);
    b.moved(0, 0.5, 170.0);
    b.up(0, 0.5, 170.0);
    assert_eq!(b.took(), "a BubbleCommand(\"select_all\"); a Command(\"select_all\")");
    b.down(0, 0.5, &[0]);
    b.pass(299);
    assert_eq!(b.took(), "");
    b.pass(1);
    b.moved(0, 0.8, 70.0);
    b.up(0, 0.8, 70.0);
    assert_eq!(b.took(), "a Long; a PopupMove(80.0, 70.0); a PopupUp { cancelled: false }");
    // a cursor moved, then no space typed
    b.down(0, 1.5, &[0]);
    b.moved(0, 2.1, 75.0);
    b.up(0, 2.1, 75.0);
    assert_eq!(b.took(), "space Cursor(2)");
    // up: the editing menu
    b.down(0, 1.5, &[0]);
    b.moved(0, 1.5, -20.0);
    b.moved(0, 2.0, -20.0);
    b.up(0, 2.0, -20.0);
    assert_eq!(
        b.took(),
        "space Menu { command: \"edit_menu\", disabled: [], down: false }; space PopupMove(200.0, -20.0); space PopupUp { cancelled: false }"
    );
    for _ in 0..2 {
        b.down(0, 3.5, &[0]);
        b.up(0, 3.5, 75.0);
        b.pass(100);
    }
    assert_eq!(b.took(), "shift; shift DoubleTap");
}

#[test]
fn backspace() {
    let mut b = Board::new(&["a", "space", "backspace"]);
    b.down(0, 2.5, &[0]);
    b.up(0, 2.5, 75.0);
    assert_eq!(b.took(), "backspace");
    b.down(0, 2.5, &[0]);
    b.pass(400);
    b.up(0, 2.5, 75.0);
    assert_eq!(b.took(), ["backspace Repeat"; 3].join("; "));
    // a hold begun while typing stops once that is gone
    b.live.composing = true;
    b.down(0, 2.5, &[0]);
    b.pass(300);
    b.live.composing = false;
    b.pass(300);
    b.up(0, 2.5, 75.0);
    assert_eq!(b.took(), "backspace Repeat");
    // one begun over strokes too
    b.live.written = true;
    b.down(0, 2.5, &[0]);
    b.pass(300);
    b.live.written = false;
    b.pass(300);
    b.up(0, 2.5, 75.0);
    assert_eq!(b.took(), "backspace Repeat");
    b.down(0, 2.5, &[0]);
    b.moved(0, 2.0, 75.0);
    b.up(0, 2.0, 75.0);
    assert_eq!(b.took(), "backspace DeleteBegin; backspace DeleteMove(-2); backspace DeleteEnd");
    // then up or down, lines as 滑选's; only where the field has lines
    for multi_line in [true, false] {
        b.live.multi_line = multi_line;
        b.down(0, 2.5, &[0]);
        b.moved(0, 2.0, 75.0);
        b.moved(0, 2.0, -5.0);
        b.up(0, 2.0, -5.0);
        let lines = if multi_line { "backspace DeleteLines(-1); " } else { "" };
        assert_eq!(b.took(), format!("backspace DeleteBegin; backspace DeleteMove(-2); {lines}backspace DeleteEnd"));
    }
    b.live.multi_line = false;
    b.live.composing = true;
    b.down(0, 2.5, &[0]);
    b.moved(0, 2.0, 75.0);
    b.up(0, 2.0, 75.0);
    assert_eq!(b.took(), "backspace Reset");
    b.down(0, 2.5, &[0]);
    b.moved(0, 2.5, -20.0);
    b.up(0, 2.5, -20.0);
    assert_eq!(b.took(), "backspace Command(\"clear\")");
    b.down(0, 2.5, &[0]);
    b.moved(0, 2.5, 170.0);
    b.up(0, 2.5, 170.0);
    assert_eq!(b.took(), "backspace Command(\"restore\")");
}

// an address field's .com: no shortcut, so no swipe of its own
#[test]
fn a_key_of_no_swipe_picks_from_its_popup() {
    let mut b = Board::new(&["a", "com"]);
    let com = KeySpec { shortcut: None, long: true, picks: true, ..key("com", 1) };
    b.touches.keys(vec![key("a", 0), com]);
    b.keys = vec!["a".into(), "com".into(), "com".into()];
    b.down(0, 1.5, &[0]);
    b.pass(400);
    b.moved(0, 1.6, 40.0);
    b.up(0, 1.6, 40.0);
    let took = b.took();
    assert!(took.contains("com Long; com PopupMove(") && took.ends_with("com PopupUp { cancelled: false }"), "{took}");
    b.down(0, 1.5, &[0]);
    b.moved(0, 1.6, 40.0);
    b.up(0, 1.6, 40.0);
    assert_eq!(b.took(), "com");
}

#[test]
fn a_passwords_edit_menu_copies_and_cuts_nothing() {
    for (password, greyed) in [(false, "[]"), (true, "[1, 2]")] {
        let mut b = Board::new(&["a", "space"]);
        b.live.password = password;
        b.down(0, 1.5, &[0]);
        b.moved(0, 1.5, -60.0);
        b.up(0, 1.5, -60.0);
        let took = b.took();
        assert!(
            took.contains(&format!("Menu {{ command: \"edit_menu\", disabled: {greyed}, down: false }}")),
            "{took}"
        );
    }
}

#[test]
fn the_users_own_swipes() {
    let mut b = Board::new(&["a", "s", "d"]);
    let own = "@1\tfirst-up\nfull/a.down\tswipe_select\nfull/s.down\tchoose_input_method\nfull/d.down\tvtext:$year";
    b.touches.set_swipes(own);
    b.live.multi_line = true;
    b.live.clock = 20261208091500;
    b.down(0, 0.5, &[0]);
    b.moved(0, 0.5, 180.0);
    b.moved(0, 1.2, 180.0);
    b.moved(0, 1.2, 280.0);
    b.up(0, 1.2, 280.0);
    assert_eq!(
        b.took(),
        "a BubbleCommand(\"swipe_select\"); a SelectBegin; a Select(2); a SelectLines(1); a SelectEnd"
    );
    // the menu is there before the finger moves in it
    b.down(0, 1.5, &[0]);
    b.moved(0, 1.5, 180.0);
    b.moved(0, 1.6, 180.0);
    b.up(0, 1.6, 180.0);
    let took = b.took();
    let at = |act: &str| took.find(act).unwrap_or_else(|| panic!("{act}: {took}"));
    assert!(at("Menu { command: \"choose_input_method\", disabled: [], down: true }") < at("PopupMove"), "{took}");
    assert!(at("PopupMove") < at("PopupUp"), "{took}");
    b.down(0, 2.5, &[0]);
    b.moved(0, 2.5, 180.0);
    b.up(0, 2.5, 180.0);
    assert!(b.took().ends_with("d Text(\"2026\")"));
}

#[test]
fn strokes_drawn_while_typing() {
    let mut b = Board::new(&["a", "s", "d", "space"]);
    b.touches.set_swipes("@1\tfirst-up\nfull/d.down\tselect_all");
    b.live = Live { strokes: true, stroke_lift: StrokeLift::High, guard: false, ..b.live };
    b.touches.typed(true);
    let mut draw = |from: f32, to: f32, y: f32| {
        b.down(0, from, &[0]);
        for i in 1..=8 {
            b.live.now += 12;
            let part = i as f32 / 8.0;
            b.moved(0, from + (to - from) * part, 75.0 + (y - 75.0) * part);
        }
        b.up(0, to, y);
        assert_eq!(b.trail, 0);
        b.live.now += 500;
        // the key let go as the stroke began
        b.took().replace("a PopupUp { cancelled: true }; ", "").replace("s PopupUp { cancelled: true }; ", "")
    };
    assert_eq!(draw(0.3, 1.5, 75.0), "stroke h");
    assert_eq!(draw(1.5, 1.5, 200.0), "stroke s");
    // short of 0.75 of the key it is the key's tap
    assert_eq!(draw(1.2, 1.6, 75.0), "s");
    // the user's own swipe goes first, the preset's does not
    assert_eq!(draw(2.5, 2.5, 200.0), "d BubbleCommand(\"select_all\"); d Command(\"select_all\")");
}

// @Uat("KB-450")
#[test]
fn a_line_drawn_is_a_tone_where_the_filter_is_by_tones() {
    let mut b = Board::new(&["a", "s", "d", "space"]);
    b.live = Live { strokes: true, tones: true, stroke_lift: StrokeLift::High, guard: false, ..b.live };
    b.touches.typed(true);
    let mut draw = |from: (f32, f32), to: (f32, f32)| {
        b.down(0, from.0, &[0]);
        for i in 1..=8 {
            b.live.now += 12;
            let part = i as f32 / 8.0;
            b.moved(0, from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part);
        }
        b.up(0, to.0, to.1);
        b.live.now += 500;
        let took = b.took();
        took.split("; ").filter(|t| !t.contains("PopupUp")).collect::<Vec<_>>().join("; ")
    };
    assert_eq!(draw((0.3, 75.0), (1.5, 75.0)), "tone 1");
    assert_eq!(draw((0.3, 130.0), (1.5, 20.0)), "tone 2");
    assert_eq!(draw((0.3, 20.0), (1.5, 130.0)), "tone 4");
    // each from its other end, begun where a down is: 75 down the keys
    assert_eq!(draw((1.5, 75.0), (0.3, 75.0)), "tone 1");
    assert_eq!(draw((1.5, 75.0), (0.3, 185.0)), "tone 2");
    assert_eq!(draw((1.5, 75.0), (0.3, -35.0)), "tone 4");
    // straight down is no tone: nothing typed, the key let go
    assert_eq!(draw((1.5, 20.0), (1.5, 200.0)), "");
}

#[test]
fn over_lines_with_a_word_in_the_field() {
    for (in_field, lines) in [(false, false), (true, true)] {
        let mut b = Board::new(&["a", "space", "backspace"]);
        b.live = Live { composing: true, multi_line: true, in_field, ..b.live };
        b.down(0, 1.5, &[0]);
        b.moved(0, 1.1, 75.0);
        b.moved(0, 1.1, -75.0);
        b.up(0, 1.1, -75.0);
        assert_eq!(b.took().contains("Lines(-"), lines);
    }
}

#[test]
fn a_cancel_types_nothing() {
    let mut b = Board::new(&["a", "b"]);
    b.down(0, 0.5, &[0]);
    b.down(1, 1.5, &[0, 1]);
    b.pass(300);
    let acts = b.touches.cancel(&b.live);
    b.told(acts);
    assert_eq!(b.took(), "a Long; a PopupUp { cancelled: true }; b PopupUp { cancelled: true }");
    assert_eq!(b.touches.wake_at(), NEVER);
    b.up(0, 0.5, 75.0);
    // the lift of 0 was never seen: its key goes untyped, as at Android's next touch
    b.down(0, 0.5, &[0]);
    b.down(1, 1.5, &[1]);
    b.up(1, 1.5, 75.0);
    assert_eq!(b.took(), "a PopupUp { cancelled: true }; b");
}

#[test]
fn a_glide_takes_the_touch_from_the_keys() {
    let mut b = Board::new(&["a", "b", "c", "d", "e", "f"]);
    for glide in [false, true] {
        b.live.glide = glide;
        b.down(0, 0.5, &[0]);
        for i in 1..=40 {
            b.pass(8);
            b.moved(0, 0.5 + i as f32 / 10.0, 75.0);
        }
        assert_eq!(b.trail > 20, glide, "{}", b.trail);
        b.up(0, 4.5, 75.0);
        assert_eq!(b.trail, 0);
    }
    let took = b.took();
    assert!(took.starts_with("a PopupUp { cancelled: true }; glided ") && took.ends_with(" over 6"), "{took}");
    // and the next touch is the keys' again
    b.down(0, 1.5, &[0]);
    b.up(0, 1.5, 75.0);
    assert_eq!(b.took(), "b");
}

#[test]
fn a_glide_has_the_places_between_events() {
    let mut b = Board::new(&["a", "b", "c", "d", "e", "f"]);
    b.live.glide = true;
    let glided = |b: &mut Board, between: bool| {
        b.down(0, 0.5, &[0]);
        for i in 0..10 {
            b.pass(16);
            let at = |step: f32| 0.5 + (i as f32 + step) * 0.4;
            let past: Vec<_> = [0.25, 0.5, 0.75].iter().map(|&s| (0, at(s), 75.0)).collect();
            b.event(&[(0, at(1.0), 75.0)], if between { &past } else { &[] });
        }
        let drawn = b.trail;
        b.up(0, 4.5, 75.0);
        drawn
    };
    let (few, all) = (glided(&mut b, false), glided(&mut b, true));
    // the ones before the glide began too
    assert!(all >= few + 28, "{few} {all}");
}

#[test]
fn both_thumbs_move_in_one_event() {
    let mut b = Board::new(&["a", "space", "backspace"]);
    b.down(0, 1.5, &[0]);
    b.down(1, 0.5, &[0, 1]);
    b.event(&[(0, 2.1, 75.0), (1, 0.5, -20.0)], &[(1, 0.5, 20.0)]);
    b.up(0, 2.1, 75.0);
    b.up(1, 0.5, -20.0);
    assert_eq!(b.took(), "space Cursor(2); a BubbleFirst; a First");
}

// parity/touch's touches recorded on Android, through the keys here: the same presses, buzzes, taps, holds and repeats,
// up to a case's first swipe step, whose meaning the golden's bare key leaves out
#[test]
fn recorded_touches_as_android() {
    const DENSITY: f32 = 2.75;
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/touch/key-gesture-recorded");
    let input = std::fs::read_to_string(format!("{dir}-in.txt")).unwrap();
    let golden = std::fs::read_to_string(format!("{dir}.tsv")).unwrap();
    let (mut board, mut size, mut compared, mut clicks) = (None::<Board>, (0.0, 0.0), 0, 0);
    for (line, expected) in input.lines().zip(golden.lines()) {
        let f: Vec<&str> = line.split(' ').collect();
        let number = |i: usize| f[i].parse::<f32>().unwrap();
        match f[0] {
            "new" => size = (number(2), number(3)),
            "set" => {
                let def = match line {
                    "set 1 0 1 0 0 0 2200.0 99.0 0.0 1.0 1" => "a",
                    "set 0 1 1 1 0 0 27.5 2200.0 0.0 0.0 1" => "backspace",
                    "set 1 0 0 0 1 0 24.0 24.0 0.0 0.0 1" => "shift",
                    // the space's, whose long press does nothing here, and a 14-key one's
                    _ => "",
                };
                board = (!def.is_empty()).then(|| {
                    let mut b = Board::new(&[]);
                    b.touches = Touches::new(DENSITY, &DONE);
                    b.keys.push(def.into());
                    let cell = [0.0, 0.0, size.0, size.1];
                    let shortcut = (def == "a").then(|| "full/a".into());
                    b.touches.keys(vec![KeySpec {
                        cell,
                        hit: cell,
                        shortcut,
                        long: def != "backspace",
                        ..key(def, 0)
                    }]);
                    b
                });
            }
            word => {
                let Some(b) = &mut board else { continue };
                let wanted: Vec<&str> = expected
                    .split("; ")
                    .filter_map(|t| match t.split(' ').next().unwrap() {
                        "pressed" | "buzz" => Some(t),
                        w @ ("click" | "long" | "double" | "repeat") => Some(w),
                        _ => None,
                    })
                    .collect();
                let stepped = expected.split("; ").any(|t| {
                    let e: Vec<&str> = t.split(' ').collect();
                    ["Move", "Up"].contains(&e[0]) && (e[3] != "0,0,0" || e[4] != "0,0")
                });
                if stepped {
                    board = None;
                    continue;
                }
                let end = b.live.now + f[f.len() - 1].parse::<i64>().unwrap();
                let mut acts = Vec::new();
                while b.touches.wake_at() <= end {
                    b.live.now = b.touches.wake_at();
                    acts.extend(b.touches.wake(&b.live));
                }
                b.live.now = end;
                if word != "wake" {
                    let (x, y, id) = (number(1), number(2), f[3].parse().unwrap());
                    acts.extend(match word {
                        "down" => b.touches.down(id, x, y, end, &[0, 1], &b.live),
                        "move" => b.touches.moved(&[Pointer { id, x, y }], &[], end, &b.live),
                        _ => b.touches.up(id, x, y, end, &b.live),
                    });
                }
                let got: Vec<&str> = acts
                    .iter()
                    .filter_map(|(_, act)| match act {
                        Act::Pressed(true) => Some("pressed 1"),
                        Act::Pressed(false) => Some("pressed 0"),
                        Act::Feel { long_press: true } => Some("buzz 1"),
                        Act::Feel { long_press: false } => Some("buzz 0"),
                        Act::Click(..) => Some("click"),
                        Act::Long => Some("long"),
                        Act::DoubleTap => Some("double"),
                        Act::Repeat => Some("repeat"),
                        _ => None,
                    })
                    .collect();
                assert_eq!(got, wanted, "{line}: {expected}");
                compared += 1;
                clicks += got.iter().filter(|g| **g == "click").count();
            }
        }
    }
    assert!(compared > 900 && clicks > 200, "{compared} {clicks}");
}

#[test]
fn handwriting_takes_the_letters_touches_and_no_others() {
    use crate::board_touch::Ink;
    let at = Pointer { id: 1, x: 250.0, y: 30.0 };
    let mut t = Touches::new(2.5, &DONE);
    t.keys(["a", "b", "space"].iter().enumerate().map(|(i, d)| key(d, i)).collect());
    let live = Live { now: 1000, writes: true, ..Live::default() };
    let ink = |acts: Vec<(u32, Act)>| -> Vec<Ink> {
        acts.into_iter().map(|(_, a)| if let Act::Ink(i) = a { i } else { panic!("{a:?}") }).collect()
    };
    assert_eq!(ink(t.down(1, 10.0, 20.0, 1000, &[1], &live)), [Ink::Down(10.0, 20.0)]);
    assert_eq!(
        ink(t.moved(&[at], &[Pointer { x: 100.0, ..at }], 1010, &live)),
        [Ink::Move(100.0, 30.0), Ink::Move(250.0, 30.0)]
    );
    let up = ink(t.up(1, 250.0, 30.0, 1020, &live));
    assert_eq!(up.last(), Some(&Ink::Up(1020)));
    assert!(t.down(1, 250.0, 30.0, 1100, &[1], &live).iter().all(|(n, a)| *n == 3 && !matches!(a, Act::Ink(_))));
    assert!(t.up(1, 250.0, 30.0, 1120, &live).contains(&(3, Act::Click(250.0, 30.0))));
    // off: a letter again
    let acts = t.down(1, 10.0, 20.0, 1200, &[1], &Live { writes: false, ..live });
    assert!(acts.contains(&(1, Act::Pressed(true))), "{acts:?}");
}

// Shift is written on and no letter; a finger beside the pen presses nothing
#[test]
fn handwriting_starts_on_shift_and_hears_no_second_finger() {
    use crate::board_touch::Ink;
    let mut t = Touches::new(2.5, &DONE);
    let shift = KeySpec { writes: true, ..key("shift", 0) };
    t.keys(vec![shift, key("a", 1), key("space", 2)]);
    let live = Live { now: 1000, writes: true, ..Live::default() };
    let down = t.down(1, 10.0, 20.0, 1000, &[1], &live);
    assert_eq!(down, [(NO_KEY, Act::Ink(Ink::Down(10.0, 20.0)))]);
    for x in [150.0, 250.0] {
        assert_eq!(t.down(2, x, 20.0, 1010, &[1, 2], &live), []);
        assert_eq!(t.up(2, x, 20.0, 1020, &live), []);
    }
    assert_eq!(
        t.moved(&[Pointer { id: 1, x: 150.0, y: 20.0 }], &[], 1030, &live),
        [(NO_KEY, Act::Ink(Ink::Move(150.0, 20.0)))]
    );
    assert_eq!(t.up(1, 150.0, 20.0, 1040, &live).last(), Some(&(NO_KEY, Act::Ink(Ink::Up(1040)))));
}

#[test]
fn a_tap_whose_lift_came_late_is_a_tap() {
    let mut b = Board::new(&["a", "b"]);
    // the main thread held up 160 ms: the long press's timer ran before the lift, which was 250 ms after the down
    b.down(0, 0.5, &[0]);
    let down = b.live.now;
    b.pass(310);
    b.up_at(0, 0.5, 75.0, down + 250);
    assert_eq!(b.took(), "a Long; a PopupUp { cancelled: true }; a");
    // a long press held as long is one
    b.down(0, 0.5, &[0]);
    let down = b.live.now;
    b.pass(310);
    b.up_at(0, 0.5, 75.0, down + 300);
    assert_eq!(b.took(), "a Long; a PopupUp { cancelled: false }");
    assert_eq!(b.touches.wake_at(), NEVER);
}

// @Uat("KB-42", "KB-101")
#[test]
fn a_stroke_starts_12_dp_on_whatever_the_keys_width() {
    let mut b = Board::new(&["a", "s"]);
    // the nine keys' width: 120 dp
    let wide =
        |def, at: f32| KeySpec { hit: [at, 0.0, at + 300.0, 150.0], cell: [at, 0.0, at + 300.0, 150.0], ..key(def, 0) };
    b.touches.keys(vec![wide("a", 0.0), wide("s", 300.0)]);
    b.live = Live { strokes: true, stroke_lift: StrokeLift::High, ..b.live };
    b.touches.typed(true);
    b.down(0, 1.0, &[0]);
    for i in 1..=5 {
        b.live.now += 10;
        // 28 dp across: past 高's 0.32 of the key, short of a quick stroke's 0.75
        b.moved(0, 1.0 + 0.14 * i as f32, 75.0);
    }
    b.up(0, 1.7, 75.0);
    // quick and short: sent once no letter came down after it
    assert_eq!(b.took(), "a PopupUp { cancelled: true }");
    b.pass(150);
    assert_eq!(b.took(), "stroke h");
}

// 九键 at 2.5 px a dp: 2, 5 and 8 down one column, 120 by 68 dp each, ⌫ beside 2; 笔画筛选 on, 灵敏度 中 (0.48 of the key,
// 82 px), short of a quick stroke's 0.75 key (127 px): the window a held stroke is told in.
fn column() -> Board {
    let mut b = Board::new(&["2", "5", "8", "backspace"]);
    let at = |def, row: f32, letters: &str| {
        let cell = [0.0, row * 170.0, 300.0, (row + 1.0) * 170.0];
        KeySpec { hit: cell, cell, letters: letters.into(), ..key(def, 0) }
    };
    let back = KeySpec { hit: [300.0, 0.0, 450.0, 170.0], cell: [300.0, 0.0, 450.0, 170.0], ..key("backspace", 3) };
    b.touches.keys(vec![at("2", 0.0, "abc"), at("5", 1.0, "jkl"), at("8", 2.0, "tuv"), back]);
    b.live = Live { strokes: true, stroke_lift: StrokeLift::Medium, ..b.live };
    b.touches.typed(true);
    b
}

impl Board {
    fn down_xy(&mut self, id: i32, x: f32, y: f32, down: &[i32]) {
        let acts = self.touches.down(id, x, y, self.live.now, down, &self.live);
        self.told(acts);
    }

    /// One finger from its down at `x`, `y` going `dy` px down in `ms`, a move each 16 ms, not lifted.
    fn drift(&mut self, id: i32, x: f32, y: f32, dy: f32, ms: i64) {
        self.down_xy(id, x, y, &[id]);
        let steps = (ms / 16).max(1);
        for i in 1..=steps {
            self.live.now += ms / steps;
            let acts = self.touches.moved(
                &[Pointer { id, x, y: y + dy * i as f32 / steps as f32 }],
                &[],
                self.live.now,
                &self.live,
            );
            self.told(acts);
        }
    }

    fn lift(&mut self, id: i32, x: f32, y: f32) {
        let acts = self.touches.up(id, x, y, self.live.now, &self.live);
        self.told(acts);
    }

    // a key's touch cancelled as a stroke starts says so; what was typed is the rest
    fn typed_now(&mut self) -> String {
        let all = self.took();
        all.split("; ").filter(|t| !t.contains("PopupUp")).collect::<Vec<_>>().join("; ")
    }
}

const DP: f32 = 2.5;

#[test]
fn fast_taps_down_the_column_drifting_toward_the_next_key_stay_taps() {
    // 2 then 8 as in 好不好用 typed fast: the finger on 2 slides toward 8 before it lifts, 8 comes down soon after
    for drift in [10.0, 25.0, 30.0, 40.0, 48.0] {
        for (press, gap) in [(80, 10), (100, 40), (130, 42), (120, 100), (90, 140)] {
            let mut b = column();
            b.drift(0, 150.0, 85.0, drift * DP, press);
            b.lift(0, 150.0, 85.0 + drift * DP);
            b.live.now += gap;
            b.down_xy(0, 150.0, 425.0, &[0]);
            b.live.now += 60;
            b.lift(0, 150.0, 425.0);
            b.pass(1000);
            assert_eq!(b.typed_now(), "2; 8", "{drift} dp in {press} ms, 8 down {gap} ms after");
            assert_eq!(b.touches.wake_at(), NEVER);
        }
    }
}

// @Uat("KB-101")
#[test]
fn a_fast_short_stroke_waits_for_what_comes_next() {
    // nothing after it: sent once its wait is over, not before
    let mut b = column();
    b.drift(0, 150.0, 85.0, 40.0 * DP, 100);
    b.lift(0, 150.0, 185.0);
    assert_eq!(b.typed_now(), "");
    assert_eq!(b.touches.wake_at(), b.live.now + 150);
    b.pass(149);
    assert_eq!(b.typed_now(), "");
    b.pass(1);
    assert_eq!(b.typed_now(), "stroke s");
    // a letter down only after the wait: the stroke first, then the letter, the wake not yet run
    b.drift(0, 150.0, 85.0, 40.0 * DP, 100);
    b.lift(0, 150.0, 185.0);
    b.live.now += 150;
    b.down_xy(0, 150.0, 425.0, &[0]);
    b.live.now += 60;
    b.lift(0, 150.0, 425.0);
    assert_eq!(b.typed_now(), "stroke s; 8");
    // ⌫ down in time is no letter: the stroke goes before it, for ⌫ to take back
    b.drift(0, 150.0, 85.0, 40.0 * DP, 100);
    b.lift(0, 150.0, 185.0);
    b.live.now += 30;
    b.down_xy(0, 375.0, 85.0, &[0]);
    b.live.now += 60;
    b.lift(0, 375.0, 85.0);
    assert_eq!(b.typed_now(), "stroke s; backspace");
}

// @Uat("T9-101")
#[test]
fn on_low_a_quick_stroke_past_its_lift_is_sent_at_once() {
    // 低 is 0.8 of the key, past a quick stroke's 0.75: a drift that short is a tap already, so nothing is held
    let mut b = column();
    b.live = Live { stroke_lift: StrokeLift::Low, ..b.live };
    b.drift(0, 150.0, 85.0, 60.0 * DP, 100);
    b.lift(0, 150.0, 85.0 + 60.0 * DP);
    assert_eq!(b.typed_now(), "stroke s");
    assert_eq!(b.touches.wake_at(), NEVER);
    b.live.now += 40;
    b.down_xy(0, 150.0, 425.0, &[0]);
    b.live.now += 60;
    b.lift(0, 150.0, 425.0);
    assert_eq!(b.typed_now(), "8");
    // and a drift short of it is the key's tap
    b.drift(0, 150.0, 85.0, 50.0 * DP, 100);
    b.lift(0, 150.0, 85.0 + 50.0 * DP);
    assert_eq!(b.typed_now(), "2");
}

#[test]
fn a_stroke_drawn_slower_or_longer_is_read_at_its_lift() {
    for (drift, ms) in [(40.0, 250), (40.0, 400), (60.0, 100), (90.0, 150)] {
        let mut b = column();
        b.drift(0, 150.0, 85.0, drift * DP, ms);
        b.lift(0, 150.0, 85.0 + drift * DP);
        assert_eq!(b.typed_now(), "stroke s", "{drift} dp in {ms} ms");
        // and the next letter after it as fast as a tap's
        b.live.now += 30;
        b.down_xy(0, 150.0, 425.0, &[0]);
        b.live.now += 60;
        b.lift(0, 150.0, 425.0);
        assert_eq!(b.typed_now(), "8");
    }
    // short of 筛选灵敏度 a tap whatever its pace, past it one
    let mut b = column();
    b.drift(0, 150.0, 85.0, 30.0 * DP, 400);
    b.lift(0, 150.0, 160.0);
    assert_eq!(b.typed_now(), "2");
    b.drift(0, 150.0, 85.0, 40.0 * DP, 400);
    b.lift(0, 150.0, 185.0);
    assert_eq!(b.typed_now(), "stroke s");
}

#[test]
fn a_fast_short_stroke_as_another_finger_lands_is_its_tap() {
    // two thumbs: 8 down while 2's finger, 40 dp on, is still down
    let mut b = column();
    b.drift(0, 150.0, 85.0, 40.0 * DP, 80);
    b.down_xy(1, 150.0, 425.0, &[0, 1]);
    b.lift(0, 150.0, 185.0);
    b.live.now += 40;
    b.lift(1, 150.0, 425.0);
    assert_eq!(b.typed_now(), "2; 8");
    // a long one goes on as a stroke, the other finger's touch swallowed
    let mut b = column();
    b.drift(0, 150.0, 85.0, 60.0 * DP, 80);
    b.down_xy(1, 150.0, 425.0, &[0, 1]);
    b.lift(0, 150.0, 235.0);
    b.live.now += 40;
    b.lift(1, 150.0, 425.0);
    assert_eq!(b.typed_now(), "stroke s");
}

#[test]
fn a_fast_short_stroke_as_another_finger_lands_off_the_letters_goes_on() {
    // the other thumb on ⌫: the stroke as drawn, ⌫ swallowed as by any stroke
    let mut b = column();
    b.drift(0, 150.0, 85.0, 40.0 * DP, 80);
    b.down_xy(1, 375.0, 85.0, &[0, 1]);
    b.lift(0, 150.0, 185.0);
    b.live.now += 40;
    b.lift(1, 375.0, 85.0);
    b.pass(1000);
    assert_eq!(b.typed_now(), "stroke s");
}

// @Uat("T9-101")
#[test]
fn fast_short_strokes_one_after_another_stay_strokes() {
    // 笔画筛选 drawn at speed: each 40 dp in 100 ms, the next down on a letter soon after the last lift
    for gap in [60, 100, 120, 140] {
        let mut b = column();
        for y in [85.0, 255.0, 85.0] {
            b.drift(0, 150.0, y, 40.0 * DP, 100);
            b.lift(0, 150.0, y + 40.0 * DP);
            b.live.now += gap;
        }
        b.pass(1000);
        assert_eq!(b.typed_now(), "stroke s; stroke s; stroke s", "{gap} ms apart");
        assert_eq!(b.touches.wake_at(), NEVER);
    }
}

// @Uat("T9-101")
#[test]
fn what_the_next_touch_turns_out_to_be_tells_a_held_stroke() {
    // taps alone, 60 ms down, 40 ms apart
    let mut b = column();
    for y in [85.0, 425.0, 255.0, 85.0] {
        b.down_xy(0, 150.0, y, &[0]);
        b.live.now += 60;
        b.lift(0, 150.0, y);
        b.live.now += 40;
    }
    b.pass(1000);
    assert_eq!(b.typed_now(), "2; 8; 5; 2");
    // the next touch still down past the wait: nothing sent meanwhile, both taps at its lift, in order
    let mut b = column();
    b.drift(0, 150.0, 85.0, 40.0 * DP, 100);
    b.lift(0, 150.0, 185.0);
    b.live.now += 50;
    b.down_xy(0, 150.0, 425.0, &[0]);
    b.pass(200);
    assert_eq!(b.typed_now(), "");
    b.lift(0, 150.0, 425.0);
    assert_eq!(b.typed_now(), "2; 8");
    // the next one starts as a stroke but lifts short of 灵敏度: a tap, so both are
    b.drift(0, 150.0, 85.0, 40.0 * DP, 100);
    b.lift(0, 150.0, 185.0);
    b.live.now += 50;
    b.drift(0, 150.0, 425.0, 20.0 * DP, 100);
    b.lift(0, 150.0, 475.0);
    b.pass(1000);
    assert_eq!(b.typed_now(), "2; 8");
    // the next one a stroke drawn slowly: the held one is a stroke, sent first
    b.drift(0, 150.0, 85.0, 40.0 * DP, 100);
    b.lift(0, 150.0, 185.0);
    b.live.now += 50;
    b.drift(0, 150.0, 255.0, 40.0 * DP, 300);
    assert_eq!(b.typed_now(), "");
    b.lift(0, 150.0, 355.0);
    assert_eq!(b.typed_now(), "stroke s; stroke s");
}

#[test]
fn a_resize_under_a_held_popup_types_nothing() {
    let mut b = Board::new(&["a", "b"]);
    b.down(0, 0.5, &[0]);
    b.pass(300);
    let acts = b.touches.resized(&b.live);
    b.told(acts);
    assert_eq!(b.took(), "a Long; a PopupUp { cancelled: true }");
    assert_eq!(b.touches.wake_at(), NEVER);
    b.up(0, 0.5, 75.0);
    assert_eq!(b.typed_now(), "");
}

// @Uat("T9-101")
#[test]
fn a_cancel_drops_a_held_stroke() {
    let mut b = column();
    b.drift(0, 150.0, 85.0, 40.0 * DP, 100);
    b.lift(0, 150.0, 185.0);
    let acts = b.touches.cancel(&b.live);
    b.told(acts);
    assert_eq!(b.touches.wake_at(), NEVER);
    b.live.now += 30;
    b.down_xy(0, 150.0, 425.0, &[0]);
    b.live.now += 60;
    b.lift(0, 150.0, 425.0);
    b.pass(1000);
    assert_eq!(b.typed_now(), "8");
    // cancelled while the touch after it is down: neither typed
    b.drift(0, 150.0, 85.0, 40.0 * DP, 100);
    b.lift(0, 150.0, 185.0);
    b.live.now += 30;
    b.down_xy(0, 150.0, 425.0, &[0]);
    let acts = b.touches.cancel(&b.live);
    b.told(acts);
    b.pass(1000);
    assert_eq!(b.typed_now(), "");
    assert_eq!(b.touches.wake_at(), NEVER);
}

#[test]
fn a_fast_short_stroke_from_the_split_gap_is_sent_though_a_letter_follows() {
    // two letters of one row 60 dp apart, the split's gap between them: no key there to tap
    let mut b = Board::new(&["2", "3"]);
    let at = |def, left: f32, letters: &str| {
        let cell = [left, 0.0, left + 300.0, 170.0];
        KeySpec { hit: cell, cell, letters: letters.into(), ..key(def, 0) }
    };
    b.touches.keys(vec![at("2", 0.0, "abc"), at("3", 450.0, "def")]);
    b.live = Live { strokes: true, stroke_lift: StrokeLift::Medium, ..b.live };
    b.touches.typed(true);
    b.drift(0, 375.0, 85.0, 40.0 * DP, 100);
    b.lift(0, 375.0, 185.0);
    b.live.now += 50;
    b.down_xy(0, 600.0, 85.0, &[0]);
    b.live.now += 60;
    b.lift(0, 600.0, 85.0);
    assert_eq!(b.typed_now(), "stroke s; 3");
    assert_eq!(b.touches.wake_at(), NEVER);
}

#[test]
fn a_swipe_that_holds_the_touch_is_no_glide() {
    let mut b = Board::new(&["a", "s", "d", "f", "g", "h"]);
    b.touches.set_swipes("@1\tfirst-up\nfull/a.down\tswipe_select\nfull/s.down\tchoose_input_method");
    b.live.glide = true;
    // fast down to 滑选 or the menu, then across as far as a glide starts
    for at in [0.5, 1.5] {
        b.down(0, at, &[0]);
        b.pass(10);
        b.moved(0, at, 180.0);
        for i in 1..=6 {
            b.pass(10);
            b.moved(0, at + i as f32 * 0.2, 180.0);
        }
        assert_eq!(b.trail, 0);
        b.up(0, at + 1.2, 180.0);
    }
    let took = b.took();
    assert!(
        took.starts_with("a BubbleCommand(\"swipe_select\"); a SelectBegin; a Select(") && took.contains("a SelectEnd"),
        "{took}"
    );
    assert!(took.contains("s Menu { command: \"choose_input_method\""), "{took}");
    assert!(took.ends_with("s PopupUp { cancelled: false }") && !took.contains("glided"), "{took}");
}

#[test]
fn two_keys_of_one_def_each_their_own_press() {
    // a split row's G on both halves
    let mut b = Board::new(&["g", "h", "g"]);
    for second_first in [false, true] {
        let mut acts = b.touches.down(0, 50.0, 75.0, b.live.now, &[0], &b.live);
        acts.extend(b.touches.down(1, 250.0, 75.0, b.live.now, &[0, 1], &b.live));
        let ups = if second_first { [(1, 250.0), (0, 50.0)] } else { [(0, 50.0), (1, 250.0)] };
        let mut each = Vec::new();
        for (id, x) in ups {
            let lifted = b.touches.up(id, x, 75.0, b.live.now, &b.live);
            each.push(lifted.iter().filter(|(_, a)| matches!(a, Act::Click(..))).map(|(n, _)| *n).collect::<Vec<_>>());
            acts.extend(lifted);
        }
        // each lift types its own key once
        let want: Vec<Vec<u32>> = if second_first { vec![vec![3], vec![1]] } else { vec![vec![1], vec![3]] };
        assert_eq!(each, want, "{acts:?}");
        let pressed = |n: u32, on: bool| acts.iter().filter(|(k, a)| *k == n && *a == Act::Pressed(on)).count();
        assert_eq!(
            (pressed(1, true), pressed(1, false), pressed(3, true), pressed(3, false)),
            (1, 1, 1, 1),
            "{acts:?}"
        );
        b.pass(500);
    }
}

#[test]
fn a_cancel_ends_the_hold_of_a_swipe() {
    let mut b = Board::new(&["a", "s", "d", "f", "g", "h"]);
    b.touches.set_swipes("@1\tfirst-up\nfull/a.down\tswipe_select");
    b.live.glide = true;
    b.down(0, 0.5, &[0]);
    b.pass(10);
    b.moved(0, 0.5, 180.0);
    let acts = b.touches.cancel(&b.live);
    b.told(acts);
    assert_eq!(
        b.took(),
        "a BubbleCommand(\"swipe_select\"); a SelectBegin; a SelectEnd; a PopupUp { cancelled: true }"
    );
    // nothing holds the next touch: it glides
    b.down(0, 1.5, &[0]);
    for i in 1..=6 {
        b.pass(10);
        b.moved(0, 1.5 + i as f32 * 0.2, 75.0);
    }
    assert!(b.trail > 0);
}

#[test]
fn a_key_whose_first_changes_gets_a_new_slot_and_swipe() {
    let mut t = Touches::new(2.5, &DONE);
    // no shortcut: `first` alone decides whether the key swipes, and the swipe is made with its slot
    let own = |first| KeySpec { shortcut: None, first, ..key("a", 0) };
    let swipes = |t: &Touches, n: u32| t.slots.iter().find(|s| s.number == n).unwrap().swipe.own_swipe;
    assert_eq!(t.keys(vec![own(false), key("shift", 1)]), [1, 2]);
    assert!(!swipes(&t, 1));
    assert_eq!(t.keys(vec![own(true), key("shift", 1)]), [3, 2], "the unchanged key keeps its number");
    assert!(swipes(&t, 3));
    assert_eq!(t.keys(vec![own(true), key("shift", 1)]), [3, 2], "the same again: kept");
}

#[test]
fn a_space_held_long_follows_the_finger_till_it_is_let_go() {
    let mut b = Board::new(&["a", "space"]);
    b.touches.keys(vec![key("a", 0), KeySpec { long: true, ..key("space", 1) }]);
    b.down(0, 1.5, &[0]);
    b.pass(300);
    b.moved(0, 1.5, 40.0);
    b.moved(0, 1.5, -200.0);
    b.up(0, 1.5, -200.0);
    assert_eq!(
        b.took(),
        "space Long; space PopupMove(150.0, 40.0); space PopupMove(150.0, -200.0); space PopupUp { cancelled: false }"
    );
}

impl Board {
    // a swipe down on the key at `at`, 42 dp
    fn swipe_down(&mut self, at: f32) -> String {
        self.down(0, at, &[0]);
        self.pass(10);
        self.moved(0, at, 180.0);
        self.up(0, at, 180.0);
        self.pass(500);
        let took = self.took();
        took.split("; ").filter(|t| !t.contains("Bubble") && !t.contains("PopupUp")).collect::<Vec<_>>().join("; ")
    }
}

const GUARDED_SWIPES: &str = "@1\tfirst-up\nfull/a.down\tselect_all\nfull/s.down\tedit_menu\nfull/d.down\tswitch_input_method\nspace.up\tedit_menu";

#[test]
fn a_swipe_that_edits_does_nothing_while_typing() {
    let mut b = Board::new(&["a", "s", "d", "space"]);
    b.touches.set_swipes(GUARDED_SWIPES);
    b.touches.typed(true);
    // guarded: nothing said or done, the code left as it is
    assert_eq!(b.swipe_down(0.5), "");
    // 编辑菜单 on a letter is guarded, 切换输入法 is not
    assert_eq!(b.swipe_down(1.5), "");
    assert_eq!(b.swipe_down(2.5), "d Command(\"switch_input_method\")");
    // the guard off: as before
    b.live.guard = false;
    assert_eq!(b.swipe_down(0.5), "a Command(\"select_all\")");
}

#[test]
fn space_keeps_its_swipes_while_typing() {
    let mut b = Board::new(&["a", "s", "d", "space"]);
    b.touches.set_swipes(GUARDED_SWIPES);
    b.touches.typed(true);
    b.down(0, 3.5, &[0]);
    b.pass(10);
    b.moved(0, 3.5, -30.0);
    assert!(b.took().contains("space Menu { command: \"edit_menu\""));
}

// @Uat("KB-350")
#[test]
fn right_after_a_pick_a_swipe_runs() {
    let mut b = Board::new(&["a", "s", "d", "space"]);
    b.touches.set_swipes(GUARDED_SWIPES);
    b.touches.typed(true);
    assert_eq!(b.swipe_down(0.5), "");
    b.touches.typed(false);
    assert_eq!(b.swipe_down(0.5), "a Command(\"select_all\")");
}

#[test]
fn a_letter_typed_counts_before_its_report() {
    let mut b = Board::new(&["a", "s", "d", "space"]);
    b.touches.set_swipes(GUARDED_SWIPES);
    b.down(0, 1.5, &[0]);
    b.up(0, 1.5, 75.0);
    assert_eq!(b.took(), "s");
    b.live.now += 30;
    assert_eq!(b.swipe_down(0.5), "");
    // English: the report says nothing is in a code area
    b.touches.typed(false);
    assert_eq!(b.swipe_down(0.5), "a Command(\"select_all\")");
}

#[test]
fn a_letter_never_reported_guards_only_a_while() {
    let mut b = Board::new(&["a", "s", "d", "space"]);
    b.touches.set_swipes(GUARDED_SWIPES);
    b.down(0, 1.5, &[0]);
    b.up(0, 1.5, 75.0);
    assert_eq!(b.took(), "s");
    // English as is: no report ever comes
    b.live.now += 500;
    assert_eq!(b.swipe_down(0.5), "a Command(\"select_all\")");
}

#[test]
fn a_swipe_down_in_a_letters_wait_stays_guarded_to_its_lift() {
    let mut b = Board::new(&["a", "s", "d", "space"]);
    b.touches.set_swipes(GUARDED_SWIPES);
    b.down(0, 1.5, &[0]);
    b.up(0, 1.5, 75.0);
    assert_eq!(b.took(), "s");
    b.live.now += 350;
    b.down(0, 0.5, &[0]);
    b.pass(10);
    b.moved(0, 0.5, 180.0);
    // past the letter's wait by the lift
    b.live.now += 200;
    b.moved(0, 0.5, 190.0);
    b.up(0, 0.5, 190.0);
    let took = b.took();
    assert!(!took.contains("select_all"), "{took}");
}

#[test]
fn with_strokes_a_guarded_swipe_is_a_stroke() {
    let mut b = Board::new(&["a", "s", "d", "space"]);
    b.touches.set_swipes(GUARDED_SWIPES);
    b.live = Live { strokes: true, stroke_lift: StrokeLift::High, ..b.live };
    b.touches.typed(true);
    let stroke = |b: &mut Board, at: f32| {
        b.down(0, at, &[0]);
        for i in 1..=8 {
            b.live.now += 12;
            b.moved(0, at, 75.0 + 15.0 * i as f32);
        }
        b.up(0, at, 195.0);
        b.live.now += 500;
        let took = b.took();
        took.split("; ").filter(|t| !t.contains("Bubble") && !t.contains("PopupUp")).collect::<Vec<_>>().join("; ")
    };
    // the user's own 全选 gives way while typing, 切换输入法 does not
    assert_eq!(stroke(&mut b, 0.5), "stroke s");
    assert_eq!(stroke(&mut b, 2.5), "d Command(\"switch_input_method\")");
    // just picked: nothing typed, the key's own swipe at once
    b.touches.typed(false);
    assert_eq!(b.swipe_down(0.5), "a Command(\"select_all\")");
}

#[test]
fn plain_keys_start_no_stroke_on_a_key_with_a_swipe_down() {
    let mut b = Board::new(&["a", "s", "d", "f"]);
    b.touches.set_swipes("@1\tfirst-up\nfull/a.down\tselect_all\nfull/d.down\tswitch_input_method");
    b.live = Live { strokes: true, stroke_lift: StrokeLift::High, plain_keys: true, ..b.live };
    b.touches.typed(true);
    // 全选's key: its own swipe, guarded while typing; 切换输入法's runs; f has none and strokes
    // guarded: nothing said or done, not even a stroke
    assert_eq!(b.swipe_down(0.5), "");
    assert_eq!(b.swipe_down(2.5), "d Command(\"switch_input_method\")");
    b.down(0, 3.5, &[0]);
    b.pass(10);
    b.moved(0, 3.5, 200.0);
    b.up(0, 3.5, 200.0);
    assert!(b.took().ends_with("stroke s"));
    // 下滑 off: no key has a swipe down, a strokes too
    b.live.down = false;
    b.down(0, 0.5, &[0]);
    b.pass(10);
    b.moved(0, 0.5, 200.0);
    b.up(0, 0.5, 200.0);
    assert!(b.took().ends_with("stroke s"));
}

#[test]
fn a_nine_key_drift_toward_the_next_is_a_tap_at_every_lift() {
    // 68 dp keys at 2.5 px a dp, a 20 dp drift: 高 is 22 dp of such a key
    for lift in [StrokeLift::High, StrokeLift::Medium, StrokeLift::Low] {
        let mut b = Board::new(&["2", "5", "8", "backspace"]);
        let at = |def, row: f32, letters: &str| {
            let cell = [0.0, row * 170.0, 300.0, (row + 1.0) * 170.0];
            KeySpec { hit: cell, cell, letters: letters.into(), ..key(def, 0) }
        };
        b.touches.keys(vec![at("2", 0.0, "abc"), at("5", 1.0, "jkl"), at("8", 2.0, "tuv")]);
        b.live = Live { strokes: true, stroke_lift: lift, ..b.live };
        b.touches.typed(true);
        b.drift(0, 150.0, 85.0, 20.0 * DP, 300);
        b.lift(0, 150.0, 85.0 + 20.0 * DP);
        b.pass(1000);
        assert_eq!(b.typed_now(), "2", "{lift:?}");
    }
}

#[test]
fn a_slow_start_while_typing_is_the_keys_long_press() {
    let mut b = Board::new(&["a", "s"]);
    b.live = Live { strokes: true, stroke_lift: StrokeLift::High, ..b.live };
    b.touches.typed(true);
    b.down(0, 0.5, &[0]);
    b.pass(350);
    b.moved(0, 0.5, -100.0);
    assert!(b.took().contains("a Long"));
    assert_eq!(b.trail, 0);
}

// [column]'s 2 with 5 where it was, as another keyboard's keys or the same kind's re-laid
fn relaid(b: &mut Board) {
    let at = |def, row: f32, letters: &str| {
        let cell = [0.0, row * 170.0, 300.0, (row + 1.0) * 170.0];
        KeySpec { hit: cell, cell, letters: letters.into(), ..key(def, 0) }
    };
    b.touches.keys(vec![at("5", 0.0, "jkl"), at("2", 1.0, "abc"), at("8", 2.0, "tuv")]);
}

// a quick stroke held on 2, then 8 down in time, its lift never told: the held tap is 2's only where 2 still is
#[test]
fn a_held_stroke_taps_only_the_key_it_went_down_on() {
    // why, ms to the next touch, the keys re-laid, another kind of keyboard (no flush where not), the next touch: 5
    // down and up, 5 down, or 8's lift at last; what is typed
    let rows = [
        ("tapped at the next down", 300, false, false, "5", "2; 5"),
        ("the same kind of keyboard, 5 where 2 was: no tap of 5", 300, true, false, "5", "stroke s; 2"),
        ("another keyboard with another key there", 300, true, true, "5 down", "stroke s"),
        ("the same kind, other keys, no flush: 8's lift tells", 60, true, false, "8 up", "stroke s; 8"),
        ("another keyboard, 2 where it was", 300, false, true, "5 down", "2"),
    ];
    for (why, ms, relays, flips, next, typed) in rows {
        let mut b = column();
        b.drift(0, 150.0, 85.0, 40.0 * DP, 100);
        b.lift(0, 150.0, 85.0 + 40.0 * DP);
        b.live.now += 40;
        b.down_xy(0, 150.0, 425.0, &[0]);
        b.live.now += ms;
        if relays {
            relaid(&mut b);
        }
        if flips {
            b.live.nine = !b.live.nine;
        }
        match next {
            "8 up" => b.lift(0, 150.0, 425.0),
            _ => b.down_xy(1, 150.0, 255.0, &[1]),
        }
        if next == "5" {
            b.lift(1, 150.0, 255.0);
            b.pass(1000);
            assert_eq!(b.touches.wake_at(), NEVER, "{why}");
        }
        assert_eq!(b.typed_now(), typed, "{why}");
    }
}

fn sideways(right: bool) -> Board {
    let mut b = Board::new(&["a", "b"]);
    b.touches.set_swipes("@1\tfirst-up\nfull/a.right\ttext:hi");
    b.live.right = right;
    // the taps between would guard the text's swipe
    b.live.guard = false;
    b
}

// 95 px across at 2.5 px a dp: past the 36 dp step, short of a key's width
fn swipe(b: &mut Board, to: (f32, f32)) -> String {
    b.down(0, 0.5, &[0]);
    b.moved(0, to.0, to.1);
    b.up(0, to.0, to.1);
    b.took()
}

#[test]
fn a_bubble_of_variables_says_what_it_is_filled_in_from() {
    let mut b = sideways(true);
    b.touches.set_swipes("@1\tfirst-up\nfull/a.right\tvtext:$$1");
    let took = swipe(&mut b, (1.45, 75.0));
    assert_eq!(took, "a BubbleVariables { text: \"$1\", template: \"$$1\" }; a Text(\"$1\")");
}

#[test]
fn a_right_swipe_types_its_text_while_right_is_on() {
    let mut b = sideways(true);
    assert_eq!(swipe(&mut b, (1.45, 75.0)), "a BubbleText(\"hi\"); a Text(\"hi\")");
    // left is off: the key's tap
    b.live.left = false;
    assert_eq!(swipe(&mut b, (-0.45, 75.0)), "a");
    // turned off with no new keys: read at the next down
    b.live.right = false;
    assert_eq!(swipe(&mut b, (1.45, 75.0)), "a");
    b.live.right = true;
    assert_eq!(swipe(&mut b, (1.45, 75.0)), "a BubbleText(\"hi\"); a Text(\"hi\")");
}

#[test]
fn with_glide_typing_set_a_right_swipe_is_the_keys_tap() {
    let mut b = sideways(true);
    b.live.glide_setting = true;
    assert_eq!(swipe(&mut b, (1.45, 75.0)), "a");
}

#[test]
fn up_with_as_much_drift_across_stays_up() {
    let mut b = sideways(true);
    // 40 dp up, 37 dp across: a step each, a tie, so up
    assert_eq!(swipe(&mut b, (1.425, -25.0)), "a BubbleFirst; a First");
}

#[test]
fn swiped_right_and_back_is_cancelled() {
    let mut b = sideways(true);
    b.down(0, 0.5, &[0]);
    b.moved(0, 1.45, 75.0);
    b.moved(0, 0.5, 75.0);
    b.up(0, 0.5, 75.0);
    assert_eq!(b.took(), "a BubbleText(\"hi\")");
}

#[test]
fn a_drifting_tap_types_once_with_right_on() {
    let mut b = sideways(true);
    assert_eq!(swipe(&mut b, (0.8, 80.0)), "a");
    // the slot empty: swiped across, the key's own tap
    b.touches.set_swipes("");
    assert_eq!(swipe(&mut b, (1.45, 75.0)), "a");
}

#[test]
fn across_under_a_long_press_popup_is_the_popups() {
    let mut b = sideways(true);
    b.down(0, 0.5, &[0]);
    b.pass(300);
    b.moved(0, 1.45, 75.0);
    b.up(0, 1.45, 75.0);
    assert_eq!(b.took(), "a Long; a PopupMove(145.0, 75.0); a PopupUp { cancelled: false }");
}

// @Uat("KB-375")
#[test]
fn right_alone_on_keeps_the_bubble_past_a_keys_width() {
    let mut b = sideways(true);
    (b.live.up, b.live.down) = (false, false);
    b.down(0, 0.5, &[0]);
    // 1.2 keys across: past the tap's reach, the swipe still there to type
    let acts = b.touches.moved(&[Pointer { id: 0, x: 1.7 * W, y: 75.0 }], &[], b.live.now, &b.live);
    assert!(!acts.iter().any(|(_, a)| matches!(a, Act::BubbleGone | Act::Pressed(false))), "{acts:?}");
    b.told(acts);
    b.up(0, 1.7, 75.0);
    assert_eq!(b.took(), "a BubbleText(\"hi\"); a Text(\"hi\")");
}

#[test]
fn the_comma_swiped_across_is_as_with_left_and_right_off() {
    let across = |on: bool, to: f32| {
        let mut b = Board::new(&["comma", "a", "b"]);
        (b.live.left, b.live.right) = (on, on);
        swipe(&mut b, (to, 75.0))
    };
    for to in [1.2, 1.7, -0.7] {
        assert_eq!(across(true, to), across(false, to), "to {to}");
    }
    // past the tap's reach: no comma
    assert_eq!(across(true, 1.7), "");
}

// a screen reader's actions: each way on whose swipe runs something, the long press's first and empty ways not
#[test]
fn a_keys_actions_are_its_swipes_that_run_something() {
    let mut b = sideways(true);
    let said = |b: &Board, key: u32| -> Vec<String> {
        b.touches.actions(key, &b.live).iter().map(|(w, s)| crate::a11y_words::swipe_action(*w, s)).collect()
    };
    // a's down is 全选 by the preset, up the long press's first
    assert_eq!(said(&b, 1), ["下滑：全选", "右滑：hi"]);
    b.live.right = false;
    assert_eq!(said(&b, 1), ["下滑：全选"]);
    b.live.glide_setting = true;
    b.live.right = true;
    assert_eq!(said(&b, 1), ["下滑：全选"]);
    b.live.glide_setting = false;
    // picked: what the swipe's lift does, the key's number on it
    let acts = b.touches.run_action(1, Way::Right, &b.live);
    assert_eq!(acts, [(1, Act::Text("hi".into()))]);
    assert!(b.touches.run_action(1, Way::Left, &b.live).is_empty());
    // a password field: a command reading the field is none
    b.touches.set_swipes("@1\tfirst-up\nfull/a.right\tcopy");
    b.live.password = true;
    assert_eq!(said(&b, 1), ["下滑：全选"]);
    // 滑选 is a drag's alone, no action; a text's variables said filled in, as the key draws them
    b.live.password = false;
    b.touches.set_swipes("@1\tfirst-up\nfull/a.right\tswipe_select\nfull/a.down\tvtext:$$1");
    assert_eq!(said(&b, 1), ["下滑：$1"]);
    b.touches.set_swipes("@1\tfirst-up\nfull/a.down\tvtext:$$1\nfull/a.down.label\t$$元");
    assert_eq!(said(&b, 1), ["下滑：$元"]);
    assert_eq!(b.touches.run_action(1, Way::Down, &b.live), [(1, Act::Text("$1".into()))]);
}
