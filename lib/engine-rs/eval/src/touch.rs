// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Taps by a simulated hand: their place across the 14 and 18 keys (`--taps`), or where on a keyboard each lands, read
//! as the app reads a tap that may be its neighbour's (`--touch`).

use crate::random::Random;
use crate::sets::{Sample, pick};
use crate::typed::{letters, press};
use crate::{Result, ensure, fail};
use std::collections::HashMap;
use youmo_engine::pinyin::{Near, NineKeyLetters, Touch, ZhuyinKeys};

/// One sample's draws stand apart from the next's, whatever each takes.
const SEED_STEP: i64 = 1_000_003;

/// How a hand taps a letter whose centre on its key is given, as a place 0..1 across the key.
type Tap = fn(f64, &mut Random) -> f64;

const HANDS: [(&str, Tap); 8] = [
    // on the letter's centre: the most there is to gain
    ("perfect", |centre, _| centre),
    // around it, σ 0.2 of the key (some 10.6% on the other half) or 0.3 (some 20%)
    ("sigma0.2", |centre, r| centre + r.gaussian() * 0.2),
    ("sigma0.3", |centre, r| centre + r.gaussian() * 0.3),
    // σ 0.2, every tap to one side: a thumb reaching across
    ("right0.15", |centre, r| centre + 0.15 + r.gaussian() * 0.2),
    ("left0.15", |centre, r| centre - 0.15 + r.gaussian() * 0.2),
    ("right0.1", |centre, r| centre + 0.1 + r.gaussian() * 0.2),
    // around the key's centre whatever the letter: one who does not know of this, noise and no signal
    ("middle", |_, r| 0.5 + r.gaussian() * 0.15),
    // anywhere on the key: one who never looks
    ("uniform", |_, r| r.double()),
];

/// A hand tapping, its letters weighed by [alpha], drawn from [seed].
pub struct Taps {
    hand: Tap,
    pub alpha: f32,
    seed: i64,
}

impl Taps {
    /// `<hand>:<α>[:<seed>]`.
    pub fn parse(text: &str) -> Result<Taps> {
        let parts: Vec<&str> = text.split(':').collect();
        ensure!((2..=3).contains(&parts.len()), "--taps <hand>:<alpha>[:<seed>], not {text}");
        let alpha = parts[1].parse::<f32>().ok().filter(|a| a.is_finite() && *a >= 0.0);
        let Some(alpha) = alpha else {
            return fail(format!("--taps: α a cost, finite and not negative, not {}", parts[1]));
        };
        let Some(hand) = HANDS.iter().find(|h| h.0 == parts[0]) else {
            return fail(format!("no hand {}: {}", parts[0], HANDS.map(|h| h.0).join(", ")));
        };
        let Ok(seed) = parts.get(2).copied().unwrap_or("1").parse() else {
            return fail(format!("no seed: {}", parts[2]));
        };
        Ok(Taps { hand: hand.1, alpha, seed })
    }

    /// [samples] as typed on [keys]; those with no exact reading or a letter on no key dropped.
    pub fn convert(&self, samples: &[Sample], keys: &NineKeyLetters) -> Vec<Sample> {
        let typed = |(index, s): (usize, &Sample)| {
            let letters = letters(s)?;
            // as `t9` presses them, so a weighted and an unweighted run type the same keys
            let codes = press(&letters, false, keys)?;
            let mut random = Random::new(self.seed * SEED_STEP + index as i64);
            let taps = letters.chars().zip(codes.chars()).map(|(c, code)| {
                let code = code as u32 as u16;
                // a key of one letter aimed at its centre: its place weighs nothing, only a slip's from it
                let centre = match keys.letters(code).iter().position(|&l| l as u32 == c as u32) {
                    _ if !keys.weighs(code) => 0.5,
                    Some(0) => 0.25,
                    _ => 0.75,
                };
                placed((self.hand)(centre, &mut random).clamp(0.0, 1.0))
            });
            Some(Sample { taps: Some(taps.collect()), ..s.typed(codes.as_str()) })
        };
        samples.iter().enumerate().filter_map(typed).collect()
    }
}

/// To the nearest of the places the keyboard sends (its 17 steps).
fn placed(at: f64) -> f32 {
    (at * 16.0 + 0.5).floor() as f32 / 16.0
}

#[derive(Clone, Copy)]
pub struct Cell {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl Cell {
    fn cx(&self) -> f32 {
        (self.left + self.right) / 2.0
    }

    fn cy(&self) -> f32 {
        (self.top + self.bottom) / 2.0
    }

    fn w(&self) -> f32 {
        self.right - self.left
    }

    fn h(&self) -> f32 {
        self.bottom - self.top
    }

    fn has(&self, x: f32, y: f32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

pub const KEY_W: f32 = 40.0;
pub const KEY_H: f32 = 56.0;

/// A keyboard's typing keys in dp, each what it types and where, with the keys around each.
pub struct Board {
    keys: HashMap<char, Cell>,
    near: HashMap<char, Vec<Near>>,
    middle: f32,
}

// keys above or below overlapping by less than this share of the width are no neighbours (a corner)
const OVERLAP: f32 = 0.01;
// a key is of a row whose line passes at least this share of the line key's height inside it
const SAME_ROW: f32 = 0.25;

impl Board {
    /// Rows of keys [height] high: each its characters (a space a place, no key), its start and its key width in QWERTY keys.
    fn rows(rows: &[(String, f32, f32)], height: f32) -> Board {
        let mut keys = Vec::new();
        for (r, (chars, offset, width)) in rows.iter().enumerate() {
            for (i, c) in chars.chars().enumerate().filter(|k| k.1 != ' ') {
                let left = (offset + i as f32 * width) * KEY_W;
                let cell =
                    Cell { left, top: r as f32 * height, right: left + width * KEY_W, bottom: (r + 1) as f32 * height };
                keys.push((c, cell));
            }
        }
        Board::of(keys)
    }

    pub fn of(keys: Vec<(char, Cell)>) -> Board {
        let middle = keys.iter().map(|k| k.1.right).fold(f32::NEG_INFINITY, f32::max) / 2.0;
        let rows = rows_of(&keys);
        let keys: HashMap<char, Cell> = keys.into_iter().collect();
        let near = keys.keys().map(|&c| (c, around(&keys, &rows, c))).collect();
        Board { keys, near, middle }
    }

    /// `qwerty`, `qwerty-ms`, `nine`, `k14`, `k18`, `luan17` (3 rows of 6, ⌫ last), `nine-sp`, `zy9`, `zy` (zhuyin's
    /// five rows each 0.8 as high).
    pub fn named(name: &str) -> Result<Board> {
        // a row's width in QWERTY keys, and the 18 keys' last row's
        const ROW: f32 = 10.0;
        const K18_LAST: f32 = 1.4;
        const ZHUYIN_ROW: f32 = KEY_H * 0.8;
        let row = |chars: &str, offset, width| (chars.to_string(), offset, width);
        let grouped = |keys: &NineKeyLetters, groups: &str| -> String {
            groups.chars().filter_map(|c| char::from_u32(keys.key(c as u32 as u16) as u32)).collect()
        };
        Ok(match name {
            "qwerty" | "qwerty-ms" => {
                let second = if name == "qwerty" { row("asdfghjkl", 0.5, 1.0) } else { row("asdfghjkl;", 0.0, 1.0) };
                Board::rows(&[row("qwertyuiop", 0.0, 1.0), second, row("zxcvbnm", 1.5, 1.0)], KEY_H)
            }
            "nine" => Board::rows(&[row("23", 1.6 + 2.2, 2.2), row("456", 1.6, 2.2), row("789", 1.6, 2.2)], KEY_H),
            "nine-sp" => {
                let of = |groups| grouped(NineKeyLetters::nine_sp(), groups);
                Board::rows(&[(of("ad"), 1.6 + 2.2, 2.2), (of("gjm"), 1.6, 2.2), (of("ptw"), 1.6, 2.2)], KEY_H)
            }
            "zy9" => {
                let codes: Vec<char> = (0..ZhuyinKeys::nine().codes.len())
                    .filter_map(|g| char::from_u32(ZhuyinKeys::group_code(g) as u32))
                    .collect();
                let rows: Vec<_> = codes.chunks(3).map(|r| (r.iter().collect(), 1.4, 2.4)).collect();
                Board::rows(&rows, ZHUYIN_ROW)
            }
            "zy" => {
                // 大千's rows, a tone's key (no symbol) left a place
                let codes = |symbols: &str| -> String {
                    let code =
                        |c: char| ZhuyinKeys::symbol_code(c as u32 as u16).and_then(|c| char::from_u32(c as u32));
                    symbols.chars().map(|c| code(c).unwrap_or(' ')).collect()
                };
                let rows = [
                    (codes("ㄅㄉ  ㄓ  ㄚㄞㄢㄦ"), 0.0, ROW / 11.0),
                    (codes("ㄆㄊㄍㄐㄔㄗㄧㄛㄟㄣ"), 0.0, 1.0),
                    (codes("ㄇㄋㄎㄑㄕㄘㄨㄜㄠㄤ"), 0.0, 1.0),
                    (codes("ㄈㄌㄏㄒㄖㄙㄩㄝㄡㄥ"), 0.0, 0.85),
                ];
                Board::rows(&rows, ZHUYIN_ROW)
            }
            "k14" => {
                let of = |groups| grouped(NineKeyLetters::g14(), groups);
                Board::rows(&[(of("qetuo"), 0.0, 2.0), (of("adgjl"), 0.0, 2.0), (of("zcbm"), 1.0, 2.0)], KEY_H)
            }
            "k18" => {
                let of = |groups| grouped(NineKeyLetters::g18(), groups);
                let last = (of("zxvbm"), (ROW - 5.0 * K18_LAST) / 2.0, K18_LAST);
                Board::rows(&[(of("qwryuip"), 0.0, ROW / 7.0), (of("asfhjl"), 0.0, ROW / 6.0), last], KEY_H)
            }
            "luan17" => {
                let rows = ["hszbxm", "ldywjn", "cqgft"].map(|r| row(r, 0.0, ROW / 6.0));
                Board::rows(&rows, KEY_H)
            }
            _ => {
                return fail(format!(
                    "no keyboard {name}: qwerty, qwerty-ms, nine, k14, k18, luan17, nine-sp, zy9, zy"
                ));
            }
        })
    }

    pub fn has(&self, c: char) -> bool {
        self.keys.contains_key(&c)
    }

    /// The keys beside [c].
    pub fn around(&self, c: char) -> Vec<char> {
        self.near[&c].iter().filter_map(|n| char::from_u32(n.char as u32)).collect()
    }

    pub fn touch(&self, hit: char, x: f32, y: f32) -> Option<Touch> {
        let k = self.keys.get(&hit)?;
        let near = self.near[&hit].clone();
        Some(Touch { dx: (x - k.cx()) / k.w(), dy: (y - k.cy()) / k.h(), width_dp: k.w(), height_dp: k.h(), near })
    }

    /// A tap of [hand] aimed at [c], landing in one of [onto]: the key hit and the tap; None if none lands so.
    pub fn tap(&self, c: char, onto: &[char], hand: &Hand, random: &mut Random) -> Option<(char, Touch)> {
        const TRIES: usize = 3_000_000;
        let cell = self.keys[&c];
        let onto: Vec<(char, Cell)> = onto.iter().filter_map(|d| Some((*d, *self.keys.get(d)?))).collect();
        if onto.is_empty() {
            return None;
        }
        let shift = if hand.halves == 0.0 {
            hand.dx
        } else if cell.cx() < self.middle {
            hand.halves
        } else {
            -hand.halves
        };
        (0..TRIES).find_map(|_| {
            let x = cell.cx() + (shift + random.gaussian() as f32 * hand.sigma) * KEY_W;
            let y = cell.cy() + (hand.dy + random.gaussian() as f32 * hand.sigma) * KEY_W;
            let hit = onto.iter().find(|o| o.1.has(x, y))?.0;
            Some((hit, self.touch(hit, x, y)?))
        })
    }
}

/// Keys in rows, top to bottom, left to right. A row is a line through the middle of the key that drew it, drawn lowest
/// keys first, so a two-row-high key meets both rows' lines.
fn rows_of(keys: &[(char, Cell)]) -> Vec<Vec<(char, Cell)>> {
    let mut sorted = keys.to_vec();
    sorted.sort_by(|a, b| a.1.h().total_cmp(&b.1.h()).then(a.1.cy().total_cmp(&b.1.cy())));
    // where a line is, and the height of the key that drew it
    type Row = ((f32, f32), Vec<(char, Cell)>);
    let mut rows: Vec<Row> = Vec::new();
    for key in sorted {
        let b = key.1;
        let mut met = false;
        for ((y, h), row) in &mut rows {
            if *y > b.top + SAME_ROW * *h && *y < b.bottom - SAME_ROW * *h {
                row.push(key);
                met = true;
            }
        }
        if !met {
            rows.push(((b.cy(), b.h()), vec![key]));
        }
    }
    rows.sort_by(|a, b| a.0.0.total_cmp(&b.0.0));
    let in_order = |(_, mut row): ((f32, f32), Vec<(char, Cell)>)| {
        row.sort_by(|a, b| a.1.cx().total_cmp(&b.1.cx()));
        row
    };
    rows.into_iter().map(in_order).collect()
}

fn around(keys: &HashMap<char, Cell>, rows: &[Vec<(char, Cell)>], c: char) -> Vec<Near> {
    let k = keys[&c];
    // a key spanning two rows is in both
    let in_rows: Vec<usize> = (0..rows.len()).filter(|&r| rows[r].iter().any(|o| o.0 == c)).collect();
    let mut out: Vec<(char, Cell)> = Vec::new();
    let mut add = |key: Option<&(char, Cell)>| {
        if let Some(key) = key.filter(|key| !out.iter().any(|o| o.0 == key.0)) {
            out.push(*key);
        }
    };
    for &r in &in_rows {
        add(rows[r].iter().rev().find(|o| o.1.cx() < k.cx()));
        add(rows[r].iter().find(|o| o.1.cx() > k.cx()));
    }
    let (above, below) = (in_rows[0].checked_sub(1), in_rows[in_rows.len() - 1] + 1);
    for row in above.into_iter().chain([below]).filter_map(|r| rows.get(r)) {
        for o in row.iter().filter(|o| o.0 != c && o.1.right.min(k.right) - o.1.left.max(k.left) > OVERLAP * k.w()) {
            add(Some(o));
        }
    }
    let near = |(d, o): (char, Cell)| Near {
        char: d as u32 as u16,
        nx: (o.cx() - k.cx()) / k.w(),
        ny: (o.cy() - k.cy()) / k.h(),
        nw: o.w() / k.w(),
        nh: o.h() / k.h(),
        stacked: false,
    };
    out.into_iter().map(near).collect()
}

/// σ and a shift across ([dx]) and down ([dy]), in key widths; [halves]: keys left of the middle tapped that far right, the
/// others that far left (two thumbs reaching in).
pub struct Hand {
    pub sigma: f32,
    dx: f32,
    dy: f32,
    halves: f32,
}

impl Hand {
    /// `s<σ>` or `s<σ>/<dx>/<dy>/<halves>`; `s0.2down`: σ 0.2, 0.15 down.
    pub fn parse(name: &str) -> Result<Hand> {
        let name = if name == "s0.2down" { "s0.2/0/0.15" } else { name };
        let parts: std::result::Result<Vec<f32>, _> =
            name.strip_prefix('s').unwrap_or(name).split('/').map(str::parse).collect();
        let Ok(p) = parts else { return fail(format!("no hand {name}")) };
        let of = |i: usize| p.get(i).copied().unwrap_or(0.0);
        Ok(Hand { sigma: p[0], dx: of(1), dy: of(2), halves: of(3) })
    }
}

/// `--touch <keyboard>:<hand>:<clean|slip>[:<seed>]`: a hand tapping; slip moves one key of a sample into a neighbour.
pub struct TouchSim {
    board: Board,
    hand: Hand,
    slip: bool,
    seed: i64,
}

impl TouchSim {
    pub fn parse(spec: &str) -> Result<TouchSim> {
        let p: Vec<&str> = spec.split(':').collect();
        ensure!(
            (3..=4).contains(&p.len()) && matches!(p[2], "clean" | "slip"),
            "--touch <keyboard>:<hand>:<clean|slip>[:<seed>], not {spec}"
        );
        let Ok(seed) = p.get(3).copied().unwrap_or("1").parse() else { return fail(format!("no seed: {}", p[3])) };
        Ok(TouchSim { board: Board::named(p[0])?, hand: Hand::parse(p[1])?, slip: p[2] == "slip", seed })
    }

    /// [samples] tapped so; a sample none of whose keys is on the keyboard left out, and a slip with nowhere to land.
    pub fn convert(&self, samples: &[Sample]) -> Vec<Sample> {
        samples.iter().enumerate().filter_map(|(i, s)| self.tapped(i, s)).collect()
    }

    fn tapped(&self, index: usize, s: &Sample) -> Option<Sample> {
        let mut random = Random::new(self.seed * SEED_STEP + index as i64);
        let mut input: Vec<char> = s.input.chars().collect();
        let keyed: Vec<usize> = (0..input.len()).filter(|&i| self.board.has(input[i])).collect();
        if keyed.is_empty() {
            return None;
        }
        let at = self.slip.then(|| keyed[pick(&format!("{}touch", s.expected), keyed.len())]);
        let mut touches = vec![None; input.len()];
        for i in keyed {
            let c = input[i];
            let onto = if at == Some(i) { self.board.around(c) } else { vec![c] };
            let (hit, touch) = self.board.tap(c, &onto, &self.hand, &mut random)?;
            input[i] = hit;
            touches[i] = Some(touch);
        }
        let tag = if self.slip { "slip".into() } else { s.tag.clone() };
        Some(Sample { touches: Some(touches), tag, ..s.typed(input.iter().collect::<String>()) })
    }
}

/// [samples] with each tap's place across its key where the app sends one on [letters]' keyboard; NaN elsewhere.
pub fn with_places(samples: Vec<Sample>, letters: &NineKeyLetters) -> Vec<Sample> {
    if letters != NineKeyLetters::g14() && letters != NineKeyLetters::g18() {
        return samples;
    }
    let places = |s: Sample| {
        let Some(touches) = &s.touches else { return s };
        let place = |(i, c): (usize, char)| match touches.get(i) {
            Some(Some(t)) if letters.is_code(c as u32 as u16) => placed(((t.dx + 0.5) as f64).clamp(0.0, 1.0)),
            _ => f32::NAN,
        };
        Sample { taps: Some(s.input.chars().enumerate().map(place).collect()), ..s }
    };
    samples.into_iter().map(places).collect()
}
