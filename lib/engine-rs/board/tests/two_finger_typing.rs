// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Fast two-thumb typing of ime-eval's English sentences and pinyin chat lines, made up as touches on a phone's full
//! keyboard, through [BoardTouch] with 两指手势 on: no two-finger swipe may be read in it. Each thumb takes its half's
//! keys, comes down off the key's centre, drifts and rolls toward its next key while down, and the two overlap as
//! fast typing does.

use youmo_board::board_touch::{Action, BoardTouch, Cell, Event, Ink, Pointer, Port};
use youmo_board::glide::{DOWN, Ways};
use youmo_board::stroke_lift::StrokeLift;
use youmo_board::swipe_slots::Way;

const DENSITY: f32 = 2.75;
const W: f32 = 108.0;
const H: f32 = 175.0;
const ROWS: [(&str, f32); 3] = [("qwertyuiop", 0.0), ("asdfghjkl", 0.5), ("zxcvbnm", 1.5)];
const SPACE: (f32, f32) = (540.0, 3.5 * H);

struct Phone {
    glide: bool,
    strokes: bool,
    read: Vec<Way>,
}

impl Port for Phone {
    fn enabled(&self) -> bool {
        self.glide
    }
    fn letters(&self) -> Vec<(u16, Cell)> {
        let mut all = Vec::new();
        for (r, (letters, indent)) in ROWS.iter().enumerate() {
            for (i, c) in letters.encode_utf16().enumerate() {
                let left = ((i as f32 + indent) * W) as i32;
                let top = r as i32 * H as i32;
                all.push((c, Cell { left, top, right: left + W as i32, bottom: top + H as i32 }));
            }
        }
        all
    }
    fn long_press_ms(&self) -> i64 {
        300
    }
    fn strokes(&self) -> bool {
        self.strokes
    }
    fn stroked(&mut self, _path: &[f32]) {}
    fn stroke_lift(&self, key_height: f32) -> f32 {
        StrokeLift::Medium.px(key_height, DENSITY)
    }
    fn tap_key(&mut self, _x: f32, _y: f32) {}
    fn stroke_keys(&self) -> Vec<Cell> {
        Vec::new()
    }
    fn own_ways(&mut self, _x: f32, _y: f32) -> Ways {
        Ways::default()
    }
    fn key_holds(&self) -> bool {
        false
    }
    fn writes(&self) -> bool {
        false
    }
    fn ink_loadable(&mut self) -> bool {
        false
    }
    fn ink(&mut self, _ink: Ink) {}
    fn writing_area(&self, _x: f32, _y: f32) -> bool {
        false
    }
    fn glided(&mut self, _path: &[f32], _centres: &[(u16, (f32, f32))]) {}
    fn two_fingers(&self) -> bool {
        true
    }
    fn two_finger(&mut self, way: Way) {
        self.read.push(way);
    }
}

/// A seeded generator: the same touches every run.
struct Rng(u64);

impl Rng {
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    fn between(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
    // roughly normal, by twelve uniforms
    fn normal(&mut self, sd: f32) -> f32 {
        ((0..12).map(|_| self.unit()).sum::<f32>() - 6.0) * sd
    }
}

fn centre(c: char) -> Option<(f32, f32)> {
    ROWS.iter().enumerate().find_map(|(r, (letters, indent))| {
        letters.find(c).map(|i| ((i as f32 + indent + 0.5) * W, (r as f32 + 0.5) * H))
    })
}

/// How sloppy the thumbs are: the drift while down and the roll toward the next key, in key widths; time down, ms.
#[derive(Clone, Copy)]
struct Hands {
    drift: f32,
    roll: f32,
    down: (f32, f32),
    // from one key's down to the next's, ms
    gap: (f32, f32),
}

const FAST: Hands = Hands { drift: 0.2, roll: 0.25, down: (60.0, 130.0), gap: (45.0, 170.0) };
const SLOPPY: Hands = Hands { drift: 0.4, roll: 0.5, down: (60.0, 220.0), gap: (30.0, 150.0) };

/// One key's touch: down at `t0` at `from`, moved straight to `to`, up at `t1`.
struct Tap {
    thumb: usize,
    t0: i64,
    t1: i64,
    from: (f32, f32),
    to: (f32, f32),
}

fn taps(text: &str, hands: Hands, rng: &mut Rng) -> Vec<Tap> {
    let keys: Vec<(f32, f32)> =
        text.chars().filter_map(|c| if c == ' ' { Some(SPACE) } else { centre(c.to_ascii_lowercase()) }).collect();
    let mut taps: Vec<Tap> = Vec::new();
    let mut free = [0i64; 2];
    let mut t = 0i64;
    let mut last_thumb = 0;
    for (i, &(x, y)) in keys.iter().enumerate() {
        // space by the thumb that did not type the last letter
        let thumb = if (x, y) == SPACE { 1 - last_thumb } else { usize::from(x >= 540.0) };
        last_thumb = thumb;
        t = (t + rng.between(hands.gap.0, hands.gap.1) as i64).max(free[thumb] + 25);
        let from = (x + rng.normal(0.18 * W), y + rng.normal(0.15 * H));
        let angle = rng.between(0.0, std::f32::consts::TAU);
        let drift = rng.between(0.0, hands.drift) * W;
        let mut to = (from.0 + drift * angle.cos(), from.1 + drift * angle.sin());
        // the thumb's next key pulls it as it lifts
        if let Some(&(nx, ny)) = keys[i + 1..].iter().find(|k| usize::from(k.0 >= 540.0) == thumb) {
            let (dx, dy) = (nx - from.0, ny - from.1);
            let far = dx.hypot(dy).max(1.0);
            let roll = rng.between(0.0, hands.roll) * W;
            to = (to.0 + dx / far * roll, to.1 + dy / far * roll);
        }
        let t1 = t + rng.between(hands.down.0, hands.down.1) as i64;
        free[thumb] = t1;
        taps.push(Tap { thumb, t0: t, t1, from, to });
    }
    taps
}

/// The taps as a phone reports them, every 8 ms while a finger is down; the gestures read.
fn typed(taps: &[Tap], glide: bool, strokes: bool) -> (usize, usize) {
    let mut phone = Phone { glide, strokes, read: Vec::new() };
    let mut touch = BoardTouch::new(DOWN, 12.0 * DENSITY, false);
    // each thumb's touch now: its tap and pointer id
    let mut down: [Option<(usize, i32)>; 2] = [None, None];
    let mut overlaps = 0;
    let end = taps.iter().map(|t| t.t1).max().unwrap_or(0);
    let mut next = 0;
    let place = |tap: &Tap, now: i64| {
        let part = ((now - tap.t0) as f32 / (tap.t1 - tap.t0).max(1) as f32).clamp(0.0, 1.0);
        (tap.from.0 + (tap.to.0 - tap.from.0) * part, tap.from.1 + (tap.to.1 - tap.from.1) * part)
    };
    let pointers = |down: &[Option<(usize, i32)>; 2], now: i64| -> Vec<Pointer> {
        let mut all: Vec<Pointer> = down
            .iter()
            .flatten()
            .map(|&(i, id)| {
                let (x, y) = place(&taps[i], now);
                Pointer { id, x, y }
            })
            .collect();
        all.sort_by_key(|p| p.id);
        all
    };
    let mut send = |action: Action, id: i32, now: i64, all: &[Pointer], phone: &mut Phone| {
        let index = all.iter().position(|p| p.id == id).unwrap_or(0);
        touch.dispatch(&Event { action, index, time: now, pointers: all, history: &[] }, phone);
    };
    let mut now = 0;
    while now <= end + 8 {
        // lifts first, then downs, then the move of whoever is still down
        for thumb in 0..2 {
            if let Some((i, id)) = down[thumb].filter(|&(i, _)| taps[i].t1 <= now) {
                let all = pointers(&down, taps[i].t1);
                let last = down.iter().flatten().count() == 1;
                send(if last { Action::Up } else { Action::PointerUp }, id, taps[i].t1, &all, &mut phone);
                down[thumb] = None;
            }
        }
        while next < taps.len() && taps[next].t0 <= now {
            let tap = &taps[next];
            let others = down.iter().flatten().count();
            let id = (0..).find(|id| down.iter().flatten().all(|d| d.1 != *id)).unwrap();
            if down[tap.thumb].is_none() {
                down[tap.thumb] = Some((next, id));
                overlaps += usize::from(others > 0);
                let all = pointers(&down, tap.t0);
                send(if others == 0 { Action::Down } else { Action::PointerDown }, id, tap.t0, &all, &mut phone);
            }
            next += 1;
        }
        if down.iter().any(Option::is_some) {
            let all = pointers(&down, now);
            send(Action::Move, all[0].id, now, &all, &mut phone);
        }
        now += 8;
    }
    (overlaps, phone.read.len())
}

fn sentences() -> Vec<String> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ime-eval/data/");
    let read = |name: &str| std::fs::read_to_string(format!("{root}{name}")).unwrap();
    let english = read("english.txt");
    let english = english
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .map(|l| l.chars().filter(|c| c.is_ascii_alphabetic() || *c == ' ').collect::<String>());
    let pinyin = read("pinyin-chat.tsv");
    let pinyin =
        pinyin.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split('\t').next().map(str::to_string));
    english.chain(pinyin).collect()
}

// @Uat("KB-453")
#[test]
fn fast_two_thumb_typing_is_never_a_two_finger_swipe() {
    let text = sentences();
    assert!(text.len() > 2000, "{}", text.len());
    for (name, hands) in [("fast", FAST), ("sloppy", SLOPPY)] {
        for (glide, strokes) in [(false, false), (false, true), (true, false)] {
            let mut rng = Rng(42);
            let (mut keys, mut overlaps, mut read) = (0, 0, 0);
            for line in &text {
                let taps = taps(line, hands, &mut rng);
                keys += taps.len();
                let (o, r) = typed(&taps, glide, strokes);
                overlaps += o;
                read += r;
            }
            eprintln!(
                "{name} thumbs, glide {glide}, strokes {strokes}: {keys} keys, {overlaps} with the other thumb still down, \
                 {read} read as a two-finger swipe"
            );
            assert!(overlaps > keys / 5, "{name}: {overlaps} of {keys} keys overlap, too few to tell");
            assert_eq!(read, 0);
        }
    }
}

#[test]
fn a_two_finger_swipe_made_the_same_way_is_read() {
    // the same touches, the two thumbs going a key and a half left together
    let swipe = [
        Tap { thumb: 0, t0: 0, t1: 200, from: (270.0, 260.0), to: (110.0, 270.0) },
        Tap { thumb: 1, t0: 20, t1: 210, from: (810.0, 250.0), to: (650.0, 255.0) },
    ];
    for (glide, strokes) in [(false, false), (false, true), (true, false)] {
        assert_eq!(typed(&swipe, glide, strokes), (1, 1), "glide {glide}, strokes {strokes}");
    }
}
