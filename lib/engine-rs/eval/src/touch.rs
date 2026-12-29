// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Taps by a simulated hand: their place across the 14 and 18 keys (`--taps`), or where on a keyboard each lands, read
//! as the app reads a tap that may be its neighbour's (`--touch`).

use crate::random::Random;
use crate::sets::{Sample, pick};
use crate::typed::{letters, press};
use crate::{Result, ensure, fail, usage};
use std::collections::HashMap;
use youmo_engine::pinyin::{Near, NineKeyLetters, Touch, ZhuyinKeys, place};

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
    /// A layout's own groups: each letter's key and the middle of its own part of that key.
    letters: HashMap<char, (char, (f32, f32))>,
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
        Board { keys, near, middle, letters: HashMap::new() }
    }

    /// A layout's own keyboard, `qw,er*1.5/*1.5,asd,…`: rows by `/`, keys by `,`, each its letters (rows of them apart by
    /// a space) and its width in QWERTY keys, those without one sharing what is left of ten; no letters, a gap.
    fn own(spec: &str) -> Option<Board> {
        const ROW: f32 = 10.0;
        let row = |row: &'_ str| -> Option<Vec<(String, Option<f32>)>> {
            let key = |k: &str| match k.split_once('*') {
                None => Some((k.to_string(), None)),
                Some((letters, width)) => Some((letters.to_string(), Some(width.parse().ok()?))),
            };
            row.split(',').map(key).collect()
        };
        let rows: Vec<Vec<(String, Option<f32>)>> = spec.split('/').map(row).collect::<Option<_>>()?;
        let groups: Vec<&str> = rows.iter().flatten().map(|k| k.0.as_str()).filter(|g| !g.is_empty()).collect();
        let letters: Vec<String> = groups.iter().map(|g| g.replace(' ', "")).collect();
        if groups.len() < 2 || !NineKeyLetters::fits(&letters.iter().map(String::as_str).collect::<Vec<_>>()) {
            return None;
        }
        let made = match groups.join(",").as_str() {
            "abc,def,ghi,jkl,mno,pqrs,tuv,wxyz" => NineKeyLetters::standard().clone(),
            "abc,def,ghi,jkl;,mno,pqrs,tuv,wxyz" => NineKeyLetters::nine_sp().clone(),
            _ => NineKeyLetters::custom(&groups),
        };
        let built_in = !made.is_own();
        let (mut keys, mut letters, mut n) = (Vec::new(), HashMap::new(), 0);
        for (r, row) in rows.iter().enumerate() {
            let left = ROW - row.iter().filter_map(|k| k.1).sum::<f32>();
            let each = left / row.iter().filter(|k| k.1.is_none()).count().max(1) as f32;
            let mut x = 0.0;
            for (group, width) in row {
                let w = width.unwrap_or(each) * KEY_W;
                let cell = Cell { left: x, top: r as f32 * KEY_H, right: x + w, bottom: (r + 1) as f32 * KEY_H };
                x += w;
                if group.is_empty() {
                    continue;
                }
                let first = group.chars().next()? as u32 as u16;
                let code = char::from_u32(if built_in { made.key(first) } else { made.codes[n] } as u32)?;
                n += 1;
                let lines: Vec<&str> = group.split(' ').collect();
                for (j, line) in lines.iter().enumerate() {
                    let count = line.chars().count() as f32;
                    for (i, c) in line.chars().enumerate() {
                        let at = (
                            cell.left + (i as f32 + 0.5) / count * w,
                            cell.top + (j as f32 + 0.5) / lines.len() as f32 * KEY_H,
                        );
                        letters.entry(c).or_insert((code, at));
                    }
                }
                keys.push((code, cell));
            }
        }
        Some(Board { letters, ..Board::of(keys) })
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
            _ => match Board::own(name) {
                Some(own) => own,
                None => {
                    return fail(format!(
                        "no keyboard {name}: qwerty, qwerty-ms, nine, k14, k18, luan17, nine-sp, zy9, zy, or a layout's own (qw,er*1.5/…)"
                    ));
                }
            },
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
        Some(Touch {
            dx: (x - k.cx()) / k.w(),
            dy: (y - k.cy()) / k.h(),
            width_dp: k.w(),
            height_dp: k.h(),
            stacked: false,
            near,
        })
    }

    /// A tap of [hand] aimed at [c], landing in one of [onto]: the key hit and the tap; None if none lands so.
    pub fn tap(&self, c: char, onto: &[char], hand: &Hand, random: &mut Random) -> Option<(char, Touch)> {
        let cell = self.keys[&c];
        self.aimed(c, (cell.cx(), cell.cy()), onto, hand, random)
    }

    fn aimed(
        &self,
        c: char,
        aim: (f32, f32),
        onto: &[char],
        hand: &Hand,
        random: &mut Random,
    ) -> Option<(char, Touch)> {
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
            let x = aim.0 + (shift + random.gaussian() as f32 * hand.sigma) * KEY_W;
            let y = aim.1 + (hand.dy + random.gaussian() as f32 * hand.sigma) * KEY_W;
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
/// others that far left (two thumbs reaching in); [side]: aimed at the letter's own part of a key of several, not the key's
/// middle.
pub struct Hand {
    pub sigma: f32,
    dx: f32,
    dy: f32,
    halves: f32,
    side: bool,
}

impl Hand {
    /// `s<σ>` or `s<σ>/<dx>/<dy>/<halves>`; `s0.2down`: σ 0.2, 0.15 down; `side` last: aimed at the letter's side.
    pub fn parse(name: &str) -> Result<Hand> {
        let side = name.ends_with("side");
        let name = name.strip_suffix("side").unwrap_or(name);
        let name = if name == "s0.2down" { "s0.2/0/0.15" } else { name };
        let parts: std::result::Result<Vec<f32>, _> =
            name.strip_prefix('s').unwrap_or(name).split('/').map(str::parse).collect();
        let Ok(p) = parts else { return fail(format!("no hand {name}")) };
        let of = |i: usize| p.get(i).copied().unwrap_or(0.0);
        Ok(Hand { sigma: p[0], dx: of(1), dy: of(2), halves: of(3), side })
    }
}

/// What goes wrong with one key of a sample: nothing, tapped onto a neighbour, left out, tapped twice, or before the one
/// it follows.
#[derive(Clone, Copy, PartialEq)]
enum Wrong {
    Clean,
    Slip,
    Miss,
    Twice,
    Swap,
}

const WRONGS: [(&str, Wrong); 5] = [
    ("clean", Wrong::Clean),
    ("slip", Wrong::Slip),
    ("miss", Wrong::Miss),
    ("twice", Wrong::Twice),
    ("swap", Wrong::Swap),
];

/// `--touch <keyboard>:<hand>:<clean|slip|miss|twice|swap>[:<seed>]`: a hand tapping, one key of a sample wrong so.
pub struct TouchSim {
    board: Board,
    hand: Hand,
    wrong: Wrong,
    seed: i64,
}

impl TouchSim {
    pub fn parse(spec: &str) -> Result<TouchSim> {
        let p: Vec<&str> = spec.split(':').collect();
        let wrong = p.get(2).and_then(|w| WRONGS.iter().find(|x| x.0 == *w)).map(|x| x.1);
        let Some(wrong) = wrong.filter(|_| p.len() <= 4) else {
            return usage(format!("--touch <keyboard>:<hand>:<clean|slip|miss|twice|swap>[:<seed>], not {spec}"));
        };
        let Ok(seed) = p.get(3).copied().unwrap_or("1").parse() else { return fail(format!("no seed: {}", p[3])) };
        Ok(TouchSim { board: Board::named(p[0])?, hand: Hand::parse(p[1])?, wrong, seed })
    }

    /// [samples] tapped so; a sample none of whose keys is on the keyboard left out, and a slip with nowhere to land.
    pub fn convert(&self, samples: &[Sample]) -> Vec<Sample> {
        samples.iter().enumerate().filter_map(|(i, s)| self.tapped(i, s)).collect()
    }

    fn tapped(&self, index: usize, s: &Sample) -> Option<Sample> {
        let mut random = Random::new(self.seed * SEED_STEP + index as i64);
        // on a layout's own groups the set is typed in letters, which say what part of a key is meant
        let mut aims: Vec<(char, Option<(f32, f32)>)> = s
            .input
            .chars()
            .map(|c| match self.board.letters.get(&c) {
                Some(&(code, at)) => (code, self.hand.side.then_some(at)),
                None => (c, None),
            })
            .collect();
        let keyed: Vec<usize> = (0..aims.len()).filter(|&i| self.board.has(aims[i].0)).collect();
        if keyed.is_empty() {
            return None;
        }
        let one = |of: usize| pick(&format!("{}touch", s.expected), of);
        let at = (self.wrong == Wrong::Slip).then(|| keyed[one(keyed.len())]);
        match self.wrong {
            Wrong::Clean | Wrong::Slip => {}
            Wrong::Miss => drop(aims.remove(keyed[one(keyed.len())])),
            Wrong::Twice => {
                let i = keyed[one(keyed.len())];
                aims.insert(i, aims[i]);
            }
            Wrong::Swap => {
                let i = one(aims.len().checked_sub(1).filter(|&n| n > 0)?);
                if aims[i].0 == aims[i + 1].0 {
                    return None;
                }
                aims.swap(i, i + 1);
            }
        }
        let mut input: Vec<char> = aims.iter().map(|a| a.0).collect();
        let mut touches = vec![None; input.len()];
        for i in (0..input.len()).filter(|&i| self.board.has(aims[i].0)) {
            let c = input[i];
            let onto = if at == Some(i) { self.board.around(c) } else { vec![c] };
            let cell = self.board.keys[&c];
            let aim = aims[i].1.unwrap_or((cell.cx(), cell.cy()));
            let (hit, touch) = self.board.aimed(c, aim, &onto, &self.hand, &mut random)?;
            input[i] = hit;
            touches[i] = Some(touch);
        }
        let tag = match WRONGS.iter().find(|w| w.1 == self.wrong) {
            Some(&(name, wrong)) if wrong != Wrong::Clean => name.into(),
            _ => s.tag.clone(),
        };
        Some(Sample { touches: Some(touches), tag, ..s.typed(input.iter().collect::<String>()) })
    }
}

/// [samples] with each tap's place across its key where the app sends one on [letters]' keyboard; NaN elsewhere.
pub fn with_places(samples: Vec<Sample>, letters: &NineKeyLetters) -> Vec<Sample> {
    let built_in = [NineKeyLetters::g14(), NineKeyLetters::g18(), NineKeyLetters::nine_sp()].contains(&letters);
    if !built_in && !letters.is_own() {
        return samples;
    }
    let of = |t: &Touch| {
        let at = |d: f32, steps: f32| (f64::from((d + 0.5).clamp(0.0, 1.0) * steps) + 0.5).floor() as f32 / steps;
        if built_in { at(t.dx, 16.0) } else { place(at(t.dx, 16.0), at(t.dy, 8.0)) }
    };
    let places = |s: Sample| {
        let Some(touches) = &s.touches else { return s };
        let place = |(i, c): (usize, char)| match touches.get(i) {
            Some(Some(t)) if letters.is_code(c as u32 as u16) => of(t),
            _ => f32::NAN,
        };
        Sample { taps: Some(s.input.chars().enumerate().map(place).collect()), ..s }
    };
    samples.into_iter().map(places).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn sample(input: &str, expected: &str) -> Sample {
        Sample { input: input.into(), expected: expected.into(), tag: "t".into(), ..Sample::default() }
    }

    fn samples() -> Vec<Sample> {
        [("nihao", "你好"), ("tama", "他吗"), ("yama", "呀吗"), ("nikanwanle", "你看完了")]
            .map(|s| sample(s.0, s.1))
            .into()
    }

    fn tapped(spec: &str) -> Vec<Sample> {
        TouchSim::parse(spec).unwrap().convert(&samples())
    }

    fn on(keys: &NineKeyLetters, letters: &str) -> String {
        press(letters, false, keys).unwrap()
    }

    #[test]
    fn a_layouts_own_keys_are_tapped_by_the_middle_or_by_the_letters_side() {
        let spec = "qw,er,ty,ui,op/as,df,gh,jkl/*1.5,zx*2,cv,bn,m,*1.5";
        let board = Board::named(spec).unwrap();
        let x = |c: char| board.letters[&c].1.0;
        assert!((x('n') - x('b') - board.keys[&board.letters[&'b'].0].w() / 2.0).abs() < 0.01);
        assert!(board.keys[&board.letters[&'z'].0].left == 1.5 * KEY_W);
        // u and i on one key: aimed at its middle alike, at their sides apart
        let dx = |hand: &str, typed: &str| -> f32 {
            let taps = (1..40).map(|seed| {
                let sim = TouchSim::parse(&format!("{spec}:{hand}:clean:{seed}")).unwrap();
                sim.convert(&[sample(typed, "x")])[0].touches.as_ref().unwrap()[0].as_ref().unwrap().dx
            });
            taps.sum::<f32>() / 39.0
        };
        assert!(dx("s0.1", "u").abs() < 0.05 && dx("s0.1", "i").abs() < 0.05);
        assert!(dx("s0.1side", "u") < -0.2 && dx("s0.1side", "i") > 0.2);
        assert!(Board::named("qw,er*x").is_err() && Board::named("qwertyu,as").is_err());
    }

    #[test]
    fn one_key_left_out_doubled_or_swapped() {
        for (wrong, longer) in [("miss", -1), ("twice", 1), ("swap", 0)] {
            for (s, was) in tapped(&format!("qwerty:s0.1:{wrong}")).iter().zip(samples()) {
                assert_eq!(s.input.len() as i32 - was.input.len() as i32, longer, "{wrong} {}", s.input);
                assert_eq!((s.tag.as_str(), s.touches.as_ref().unwrap().len()), (wrong, s.input.len()));
                assert_ne!(s.input, was.input);
            }
        }
    }

    #[test]
    fn clean_taps_keep_the_input_each_in_its_own_key() {
        let clean = tapped("qwerty:s0.25:clean");
        assert_eq!(clean.len(), 4);
        for (s, t) in samples().iter().zip(&clean) {
            assert_eq!((&s.input, &s.tag), (&t.input, &t.tag));
            let touches = t.touches.as_ref().unwrap();
            assert_eq!(touches.len(), t.input.len());
            assert!(touches.iter().flatten().all(|t| t.dx.abs() <= 0.5 && t.dy.abs() <= 0.5));
            assert!(touches.iter().all(Option::is_some));
        }
        let beside: BTreeSet<char> = Board::named("qwerty").unwrap().around('n').into_iter().collect();
        assert_eq!(beside, BTreeSet::from(['b', 'm', 'j']));
    }

    #[test]
    fn a_slip_lands_one_key_on_one_beside_it() {
        let (board, slipped) = (Board::named("qwerty").unwrap(), tapped("qwerty:s0.25:slip"));
        assert_eq!(slipped.len(), 4);
        for (s, t) in samples().iter().zip(&slipped) {
            let off: Vec<_> = s.input.chars().zip(t.input.chars()).filter(|(a, b)| a != b).collect();
            let [(meant, hit)] = off[..] else { panic!("{} as {}", s.input, t.input) };
            assert!(board.around(meant).contains(&hit), "{meant} as {hit}");
            assert_eq!(t.tag, "slip");
        }
        // the same again by the same seed, another by another
        assert_eq!(slipped, tapped("qwerty:s0.25:slip:1"));
        assert_ne!(slipped, tapped("qwerty:s0.25:slip:2"));
    }

    #[test]
    fn the_boards_keys_are_where_the_apps_are() {
        let board = |name| Board::named(name).unwrap().keys;
        let near = |a: f32, b: f32| assert!((a - b).abs() < 1e-3, "{a} not {b}");
        let sizes = ["qwerty", "qwerty-ms", "nine", "k14", "k18", "luan17", "nine-sp", "zy9"].map(|n| board(n).len());
        assert_eq!(sizes, [26, 27, 8, 14, 18, 17, 8, 11]);
        // the 18 keys: a row's keys as wide as each other, the rows not, each row centred
        let k18 = board("k18");
        let key = |c: char| k18[&on(NineKeyLetters::g18(), &c.to_string()).chars().next().unwrap()];
        let (q, w, a, m) = (key('q'), key('w'), key('a'), key('m'));
        near(q.w(), w.w());
        near(q.w(), KEY_W * 10.0 / 7.0);
        near(a.w(), KEY_W * 10.0 / 6.0);
        near(m.right + (m.right - 5.0 * m.w()), KEY_W * 10.0);
        // 乱序17: its letters as its layout, six a row
        let luan17 = board("luan17");
        near(luan17[&'q'].w(), KEY_W * 10.0 / 6.0);
        near(luan17[&'h'].left, luan17[&'c'].left);
        assert!(Board::named("k26").is_err());
    }

    #[test]
    fn a_tap_is_told_from_its_keys_middle_in_the_keys_own_size() {
        // a: 20 to 60 across, 56 to 112 down
        let t = Board::named("qwerty").unwrap().touch('a', 50.0, 70.0).unwrap();
        assert_eq!((t.dx, t.dy, t.width_dp, t.height_dp), (0.25, -0.25, KEY_W, KEY_H));
        let s = t.near.iter().find(|n| n.char == b's' as u16).unwrap();
        assert_eq!((s.nx, s.ny, s.nw, s.nh), (1.0, 0.0, 1.0, 1.0));
        let w = t.near.iter().find(|n| n.char == b'w' as u16).unwrap();
        assert_eq!((w.nx, w.ny), (0.5, -1.0));
    }

    #[test]
    fn the_hands_are_those_named() {
        let hand = |name| Hand::parse(name).map(|h| [h.sigma, h.dx, h.dy, h.halves]);
        assert_eq!(hand("s0.2down").unwrap(), [0.2, 0.0, 0.15, 0.0]);
        assert_eq!(hand("s0.3/0.1/0/0.05").unwrap(), [0.3, 0.1, 0.0, 0.05]);
        assert!(hand("big").is_err());
        // with no spread a hand lands where it is shifted to; two thumbs inward on either side
        let board = Board::named("qwerty").unwrap();
        let at = |name: &str, c: char| {
            let (hit, t) = board.tap(c, &[c], &Hand::parse(name).unwrap(), &mut Random::new(1)).unwrap();
            assert_eq!(hit, c);
            (t.dx, t.dy * KEY_H / KEY_W)
        };
        let near =
            |a: (f32, f32), b: (f32, f32)| assert!((a.0 - b.0).abs() + (a.1 - b.1).abs() < 1e-4, "{a:?} not {b:?}");
        near(at("s0/0.1/0.2", 'q'), (0.1, 0.2));
        near(at("s0/0/0/0.3", 'q'), (0.3, 0.0));
        near(at("s0/0/0/0.3", 'p'), (-0.3, 0.0));
    }

    #[test]
    fn the_eighteen_keys_taps_go_with_their_place_and_another_keyboards_not() {
        let g18 = NineKeyLetters::g18();
        let tapped = TouchSim::parse("k18:s0.2:clean").unwrap().convert(&[sample(&on(g18, "nihao"), "你好")]);
        let with = with_places(tapped.clone(), g18);
        let (taps, touches) = (with[0].taps.as_ref().unwrap(), with[0].touches.as_ref().unwrap());
        assert_eq!(taps.len(), 5);
        for (tap, touch) in taps.iter().zip(touches.iter().flatten()) {
            // dx from the middle, to a sixteenth
            assert!((tap - (touch.dx + 0.5)).abs() <= 1.0 / 32.0 + 1e-6 && (tap * 16.0).fract() == 0.0);
        }
        assert_eq!(with_places(tapped.clone(), NineKeyLetters::standard()), tapped);
    }

    fn taps(spec: &str) -> Vec<Sample> {
        let samples = [("nihao", "你好"), ("bugao", "不高"), ("lama", "拉马")].map(|s| sample(s.0, s.1));
        Taps::parse(spec).unwrap().convert(&samples, NineKeyLetters::g14())
    }

    #[test]
    fn a_perfect_hand_taps_each_letters_centre() {
        let typed = taps("perfect:1");
        assert_eq!(typed[0].input, on(NineKeyLetters::g14(), "nihao"));
        // n i h a o: right, right, right, left, left; one-letter keys at their middle
        assert_eq!(typed[0].taps.as_deref().unwrap(), [0.75, 0.75, 0.75, 0.25, 0.25]);
        assert_eq!(typed[2].taps.as_deref().unwrap(), [0.5, 0.25, 0.5, 0.25]);
        assert_eq!(taps("sigma0.2:1"), taps("sigma0.2:1:1"));
        assert_ne!(taps("sigma0.2:1"), taps("sigma0.2:1:2"));
    }

    #[test]
    fn the_hands_draw_as_they_are_defined() {
        let many = sample(&"ni".repeat(200), &"你".repeat(200));
        let places = |hand: &str| {
            let typed =
                Taps::parse(&format!("{hand}:1")).unwrap().convert(std::slice::from_ref(&many), NineKeyLetters::g14());
            typed.into_iter().next().unwrap().taps.unwrap()
        };
        // 0.9 cut at the right edge: some 0.86
        let rows = [
            ("sigma0.2", 0.75, 0.03),
            ("right0.15", 0.86, 0.03),
            ("left0.15", 0.6, 0.03),
            ("middle", 0.5, 0.02),
            ("uniform", 0.5, 0.04),
        ];
        let wrong: Vec<String> = rows
            .into_iter()
            .filter_map(|(hand, mean, off)| {
                let at = places(hand);
                let of = at.iter().sum::<f32>() / at.len() as f32;
                let on_the_key = at.iter().all(|p| (0.0..=1.0).contains(p) && (p * 16.0).fract() == 0.0);
                ((of - mean).abs() >= off || !on_the_key)
                    .then(|| format!("{hand}: {of}, not {mean}; on the key in sixteenths: {on_the_key}"))
            })
            .collect();
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn a_spec_is_a_named_hand_a_cost_and_a_seed() {
        let t = Taps::parse("sigma0.3:1.5:7").unwrap();
        assert_eq!((t.alpha, t.seed), (1.5, 7));
        assert_eq!(Taps::parse("middle:1").unwrap().seed, 1);
        for wrong in ["0.2:1", "perfect", "perfect:-1", "perfect:NaN", "perfect:1:x"] {
            assert!(Taps::parse(wrong).is_err(), "{wrong}");
        }
        for wrong in ["qwerty:s0.2", "qwerty:s0.2:wild", "k26:s0.2:clean", "qwerty:big:clean", "qwerty:s0.2:slip:x"] {
            assert!(TouchSim::parse(wrong).is_err(), "{wrong}");
        }
    }
}
