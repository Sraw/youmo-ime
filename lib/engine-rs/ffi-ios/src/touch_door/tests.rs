use super::*;
use std::collections::BTreeMap;

const W: f32 = 100.0;

fn key(def: &str, at: usize) -> TouchKey {
    let cell = TouchBox { left: at as f32 * W, top: 0.0, right: (at + 1) as f32 * W, bottom: 150.0 };
    let letter = def.len() == 1;
    TouchKey {
        def: def.into(),
        hit: cell,
        cell,
        kind: match def {
            "space" => TouchKind::Space,
            "backspace" => TouchKind::Backspace,
            _ => TouchKind::Plain,
        },
        shortcut: Some(format!("{}/{def}", if letter { "full" } else { "fn" })),
        first: letter,
        long: letter,
        picks: letter,
        double_tap: false,
        bubble: letter,
        letters: if letter { def.into() } else { String::new() },
        stroked: false,
        disabled: false,
    }
}

struct Board {
    touches: Arc<KeyTouches>,
    keys: Vec<&'static str>,
    now: i64,
    wake: i64,
    typed: Vec<String>,
    trail: Vec<f32>,
    pressed: BTreeMap<u32, bool>,
}

impl Board {
    fn new(keys: &[&'static str], glide: bool) -> Self {
        let touches = KeyTouches::new(2.5);
        touches.keys(keys.iter().enumerate().map(|(i, d)| key(d, i)).collect());
        touches.set_live(TouchLive {
            clock: 0,
            long_press_ms: 300,
            up: true,
            down: true,
            space_moves: true,
            glide,
            stroke_lift: None,
            tones: false,
            gestures: None,
            plain_keys: false,
            left: false,
            right: false,
            glide_setting: glide,
            guard: true,
            nine: false,
            composing: false,
            password: false,
            multi_line: true,
            in_field: false,
        });
        let (typed, trail, pressed) = Default::default();
        Board { touches, keys: keys.into(), now: 1000, wake: -1, typed, trail, pressed }
    }

    fn told(&mut self, answer: i64) {
        if answer != ACTS {
            self.wake = answer;
            return;
        }
        let told = self.touches.acts();
        self.wake = told.wake_at;
        for Touched { key, act } in told.acts {
            let name = if key == 0 { "" } else { self.keys[key as usize - 1] };
            match act {
                TouchAct::Click { .. } => self.typed.push(name.into()),
                TouchAct::Repeat => self.typed.push(format!("{name} again")),
                TouchAct::Cursor { steps } => self.typed.push(format!("cursor {steps}")),
                TouchAct::Lines { .. } | TouchAct::DeleteLines { .. } => self.typed.push(format!("{name} {act:?}")),
                TouchAct::Glided { path, centres } => {
                    self.typed.push(format!("glided {} over {}", path.len() / 2, centres.len()));
                }
                TouchAct::Trail { from, points } => {
                    assert!(self.trail.len() >= from as usize);
                    self.trail.truncate(from as usize);
                    self.trail.extend(points);
                }
                TouchAct::TrailGone => self.trail.clear(),
                TouchAct::Pressed { on } => {
                    self.pressed.insert(key, on);
                }
                TouchAct::Long | TouchAct::First | TouchAct::Command { .. } => {
                    self.typed.push(format!("{name} {act:?}"));
                }
                _ => {}
            }
        }
    }

    fn pass(&mut self, ms: i64) {
        let end = self.now + ms;
        while (0..=end).contains(&self.wake) {
            self.now = self.wake;
            let answer = self.touches.wake(self.now);
            self.told(answer);
        }
        self.now = end;
    }

    fn down(&mut self, id: i32, at: f32, fingers: &[i32]) {
        let answer = self.touches.down(id, at * W, 75.0, fingers.to_vec(), self.now, self.now);
        self.told(answer);
    }

    fn moved(&mut self, id: i32, at: f32, y: f32) {
        let answer = self.touches.moved(id, at * W, y, self.now, self.now);
        self.told(answer);
    }

    fn up(&mut self, id: i32, at: f32) {
        let answer = self.touches.up(id, at * W, 75.0, self.now, self.now);
        self.told(answer);
    }

    fn lost(&mut self, id: i32) {
        let answer = self.touches.lost(id, self.now);
        self.told(answer);
    }

    fn cancel(&mut self) {
        let answer = self.touches.cancel(self.now);
        self.told(answer);
    }
}

// up to four fingers over each other, lifted in any order, some taken by the system: each lift types its own key then and
// there; one taken types nothing and stops none of the others
#[test]
fn fingers_over_each_other_type_in_the_order_they_lift() {
    for glide in [false, true] {
        let mut b = Board::new(&["a", "b", "c", "d", "e", "f", "g", "h"], glide);
        let mut seed = 11u64;
        let mut next = |n: u64| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) % n
        };
        let mut held: Vec<(i32, usize, f32)> = Vec::new();
        let mut expected: Vec<String> = Vec::new();
        for _ in 0..6000 {
            if held.len() < 4 && (held.is_empty() || next(2) > 0) {
                let k = next(8) as usize;
                let at = k as f32 + 0.1 + next(80) as f32 / 100.0;
                let id = (0..).find(|id| held.iter().all(|h| h.0 != *id)).unwrap();
                held.push((id, k, at));
                b.down(id, at, &held.iter().map(|h| h.0).collect::<Vec<_>>());
            } else {
                let (id, k, at) = held.remove(next(held.len() as u64) as usize);
                if next(8) == 0 {
                    b.lost(id);
                } else {
                    b.moved(id, at + 0.03, 78.0);
                    b.up(id, at + 0.03);
                    expected.push(b.keys[k].into());
                }
            }
            assert_eq!(b.typed, expected);
            b.pass(next(12) as i64);
            // a long press, not tried here
            if b.typed.len() != expected.len() {
                b.typed.clone_from(&expected);
                b.cancel();
                held.clear();
            }
        }
        assert!(expected.len() > 1500, "{}", expected.len());
        b.cancel();
        assert_eq!((b.wake, b.typed.len()), (-1, expected.len()));
        assert!(b.pressed.values().all(|on| !on), "{:?}", b.pressed);
    }
}

#[test]
fn a_held_backspace_stops_when_its_finger_is_taken() {
    for all in [false, true] {
        let mut b = Board::new(&["a", "backspace"], false);
        b.down(0, 1.5, &[0]);
        b.pass(420);
        let again = b.typed.len();
        assert!(again >= 2, "{:?}", b.typed);
        if all {
            b.cancel();
        } else {
            b.down(1, 0.5, &[0, 1]);
            b.lost(0);
            b.up(1, 0.5);
            assert_eq!(b.typed.pop().as_deref(), Some("a"));
        }
        b.pass(5000);
        assert_eq!((b.typed.len(), b.wake), (again, -1));
    }
}

// @Uat("TB-07", "TB-28")
#[test]
fn a_slide_up_goes_by_lines() {
    let mut b = Board::new(&["space", "backspace"], false);
    b.down(1, 0.5, &[1]);
    b.moved(1, 0.1, 75.0);
    b.moved(1, 0.1, -5.0);
    b.up(1, 0.1);
    assert_eq!(b.typed.last().unwrap(), "space Lines { lines: -1 }");
    b.typed.clear();
    b.down(1, 1.5, &[1]);
    b.moved(1, 1.0, 75.0);
    b.moved(1, 1.0, -5.0);
    b.up(1, 1.0);
    assert_eq!(b.typed, ["backspace DeleteLines { lines: -1 }"]);
}

#[test]
fn a_move_that_does_nothing_leaves_nothing_to_fetch() {
    let mut b = Board::new(&["a", "space"], false);
    b.down(0, 0.5, &[0]);
    for i in 0..20 {
        assert_ne!(b.touches.moved(0, 50.0 + i as f32 / 4.0, 75.0, b.now, b.now), ACTS);
    }
    b.up(0, 0.5);
    b.down(0, 1.5, &[0]);
    b.moved(0, 2.1, 75.0);
    b.moved(0, 1.7, 75.0);
    b.up(0, 1.7);
    assert_eq!(b.typed, ["a", "cursor 2", "cursor -1"]);
}

#[test]
fn a_glides_line_is_told_as_it_grows() {
    let mut b = Board::new(&["a", "b", "c", "d", "e", "f"], true);
    for lost in [false, true] {
        b.down(0, 0.5, &[0]);
        for i in 1..=40 {
            b.pass(8);
            b.moved(0, 0.5 + i as f32 / 10.0, 75.0);
        }
        assert!(b.trail.len() > 40, "{}", b.trail.len());
        assert_eq!(b.trail[b.trail.len() - 2..], [450.0, 75.0]);
        if lost {
            b.lost(0);
        } else {
            b.up(0, 4.5);
        }
        assert!(b.trail.is_empty());
    }
    assert!(b.typed.len() == 1 && b.typed[0].ends_with("over 6"), "{:?}", b.typed);
}

#[test]
fn a_finger_taken_beside_a_glide_leaves_it() {
    let mut b = Board::new(&["a", "b", "c", "d", "e", "f"], true);
    b.down(0, 0.5, &[0]);
    for i in 1..=40 {
        b.pass(8);
        b.moved(0, 0.5 + i as f32 / 10.0, 75.0);
    }
    b.down(1, 5.5, &[0, 1]);
    b.lost(1);
    assert!(!b.trail.is_empty());
    b.up(0, 4.5);
    assert!(b.typed.len() == 1 && b.typed[0].ends_with("over 6"), "{:?}", b.typed);
}

#[test]
fn what_a_proxy_cannot_do_is_not_offered() {
    let menu = edit_menu();
    assert_eq!((menu.commands.join(" "), menu.start), ("cut copy paste".into(), 2));
    let mut b = Board::new(&["a", "x"], false);
    for at in [0.5, 1.5] {
        b.down(0, at, &[0]);
        b.moved(0, at, 190.0);
        let answer = b.touches.up(0, at * W, 190.0, b.now, b.now);
        b.told(answer);
        // the report of a letter typed with no code area: nothing guarded after it
        b.touches.typed(false);
    }
    assert!(b.typed[0] == "a" && b.typed[1].contains("cut"), "{:?}", b.typed);
}

#[test]
fn the_users_swipes_open_the_input_methods_and_select_nothing() {
    let touches = KeyTouches::new(2.5);
    touches.set_swipes("full/a.up\tchoose_input_method\nfull/b.up\tswipe_select".into());
    touches.keys(vec![key("a", 0), key("b", 1)]);
    let swiped = |x: f32| {
        touches.down(1, x, 100.0, vec![1], 1000, 1000);
        touches.moved(1, x, -20.0, 1050, 1050);
        touches.up(1, x, -20.0, 1100, 1100);
        let acts = touches.acts().acts;
        let does = |a: &TouchAct| matches!(a, TouchAct::Menu { .. } | TouchAct::Command { .. } | TouchAct::First);
        acts.into_iter().map(|t| t.act).filter(does).collect::<Vec<_>>()
    };
    let menu = TouchAct::Menu { command: "choose_input_method".into(), disabled: Vec::new(), down: false };
    assert_eq!(swiped(50.0), [menu]);
    assert_eq!(swiped(150.0), []);
}

// VoiceOver's actions on a key: its swipes that run something, picked as a swipe's lift
#[test]
fn a_keys_swipes_that_run_something_are_its_actions() {
    let b = Board::new(&["a", "b"], false);
    b.touches.set_swipes("@1\tfirst-up\nfull/b.up\ttext:hi".into());
    let said = |key| b.touches.actions(key).into_iter().map(|a| format!("{} {}", a.way, a.words)).collect::<Vec<_>>();
    // a's 全选 is no command a proxy does: none
    assert!(said(1).is_empty());
    assert_eq!(said(2), ["0 上滑：hi"]);
    assert_eq!(b.touches.run_action(2, 0, 5), ACTS);
    let acts = b.touches.acts().acts;
    assert!(matches!(&acts[..], [Touched { key: 2, act: TouchAct::Text { text } }] if text == "hi"));
    // a way it does not have: nothing
    assert_eq!(b.touches.run_action(2, 2, 5), -1);
}

#[test]
fn two_finger_commands_are_offered_under_the_key_swipes_groups_without_what_ios_cannot_do() {
    let groups = two_finger_offered();
    let keys: Vec<&str> = groups.iter().map(|g| g.group.as_str()).collect();
    assert_eq!(keys, ["edit", "cursor", "panel", "keyboard", "switch", "stroke"]);
    let all: Vec<&String> = groups.iter().flat_map(|g| &g.commands).collect();
    assert!(all.iter().all(|k| DONE.iter().any(|c| c.key() == k.as_str())), "{all:?}");
    assert!(!all.iter().any(|k| *k == "handwriting" || *k == "swipe_select"));
    assert!(groups[5].commands.contains(&"tone_4".to_string()));
}
