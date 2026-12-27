// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Grouped keys' letters (`NineKeyLetters.kt`): each key a code in the input, standing for its letters.

use super::zhuyin::ZhuyinKeys;
use std::sync::OnceLock;

/// The letters each grouped key types (ü as v), each key a code in [codes](Self::codes). Nine keys: 2–9 as on a
/// phone unless set otherwise; a letter may be on several keys or none. The 14 and 18 keys and 双拼 on nine keys
/// are fixed, with private-use codes no other key types. Letters and codes are UTF-16 units.
#[derive(Clone, Debug)]
pub struct NineKeyLetters {
    keys: Vec<Vec<u16>>,
    pub codes: Vec<u16>,
    /// What splits syllables; None where a key of its own does (apostrophe).
    pub separator: Option<u16>,
    // the record's tag where it is not the letters (双拼 on nine keys)
    filed_as: Option<String>,
    // each key's code in a record where it is not [codes]' (a table's)
    filed_codes: Option<Vec<u16>>,
    // each key's letters as rows, where a tap falls; None: one row each
    rows: Option<Vec<Vec<Vec<u16>>>>,
    /// Private-use codes, not nine-key digits: shown as letters.
    pub is_grouped: bool,
}

/// As Kotlin's `equals`: the same letters on the same codes.
impl PartialEq for NineKeyLetters {
    fn eq(&self, other: &Self) -> bool {
        self.keys == other.keys && self.codes == other.codes
    }
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

const DIGITS: &str = "23456789";
const STANDARD_KEYS: [&str; 8] = ["abc", "def", "ghi", "jkl", "mno", "pqrs", "tuv", "wxyz"];
const HALF: f32 = 0.5;
const TYPINGS: usize = 64;
// 2-D place: x + 2·(1 + row of PLACE_ROWS); 1-D: x alone
const PLACE_ROWS: i32 = 9;
const PLACE_SPAN: f32 = 2.0;

// how a tap on a layout's own groups weighs a key's letters: nothing until this much farther (dp) from a letter's part of
// the key than the key's middle is, so one who aims at the middle is not misread; then so much (log10) a dp, up to
// [LEAN]
const DEAD_DP: f32 = 21.0;
const LEAN_PER_DP: f32 = 0.3;
const LEAN: f32 = 3.0;
/// A key of a tap told without its size
pub const KEY_DP: (f32, f32) = (60.0, 56.0);

const FIRST_PRIVATE_CODE: u16 = 0xF8C0;
const FIRST_G14_CODE: u16 = 0xF8DA;
const FIRST_NINE_SP_CODE: u16 = 0xF8F4;
const FIRST_CUSTOM_CODE: u16 = 0xF840;

/// Starts a grouped session's input in 拆字: no key, shown and committed as U.
pub const CHAIZI: u16 = 0xF8FD;
const CHAIZI_SHOWN: u16 = b'U' as u16;

/// Java's `Math.round(float)`: half up, exactly.
fn round(a: f32) -> i32 {
    let f = a.floor();
    (if a - f >= 0.5 { f + 1.0 } else { f }) as i32
}

/// Java's `Math.max(0f, x)`: NaN stays NaN, -0 is 0.
fn max0(x: f32) -> f32 {
    if x.is_nan() || x > 0.0 { x } else { 0.0 }
}

/// Kotlin's `coerceIn(0f, 1f)`: NaN stays NaN.
pub(crate) fn unit(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

/// A tap's place on its key (x across, y down, each 0 to 1; y to the nearest of nine) as one value.
pub fn place(x: f32, y: f32) -> f32 {
    PLACE_SPAN * (1 + round(unit(y) * (PLACE_ROWS - 1) as f32)) as f32 + unit(x)
}

pub fn place_x(place: f32) -> f32 {
    if place < PLACE_SPAN { place } else { place - PLACE_SPAN * ((place / PLACE_SPAN) as i32) as f32 }
}

/// NaN for a 1-D place.
pub fn place_y(place: f32) -> f32 {
    if place.is_nan() || place < PLACE_SPAN {
        f32::NAN
    } else {
        ((place / PLACE_SPAN) as i32 - 1) as f32 / (PLACE_ROWS - 1) as f32
    }
}

fn distance(cell: [f32; 4], x: f32, y: f32) -> f32 {
    let [left, right, top, bottom] = cell;
    let dx = if x < left {
        left - x
    } else if x > right {
        x - right
    } else {
        0.0
    };
    let dy = if y < top {
        top - y
    } else if y > bottom {
        y - bottom
    } else {
        0.0
    };
    if dx == 0.0 {
        dy
    } else if dy == 0.0 {
        dx
    } else {
        (dx * dx + dy * dy).sqrt()
    }
}

/// How far a tap at ([x], [y]) is from letter [index] laid out in [rows]: distance to its cell over the cell's
/// distance to the farthest corner, 0 to 1.
pub fn against_rows(index: usize, x: f32, y: f32, rows: &[Vec<u16>]) -> f32 {
    let mut r = 0;
    let mut i = index;
    while r < rows.len() && i >= rows[r].len() {
        i -= rows[r].len();
        r += 1;
    }
    if r == rows.len() {
        return 0.0;
    }
    let n = rows[r].len() as f32;
    let m = rows.len() as f32;
    let cell = [i as f32 / n, (i + 1) as f32 / n, r as f32 / m, (r + 1) as f32 / m];
    let far = distance(cell, 0.0, 0.0)
        .max(distance(cell, 1.0, 0.0))
        .max(distance(cell, 0.0, 1.0).max(distance(cell, 1.0, 1.0)));
    if far == 0.0 {
        return 0.0;
    }
    unit(distance(cell, x, y) / far)
}

impl NineKeyLetters {
    fn new(keys: Vec<Vec<u16>>, codes: Vec<u16>, separator: Option<u16>) -> Self {
        let is_grouped = codes != utf16(DIGITS);
        NineKeyLetters { keys, codes, separator, filed_as: None, filed_codes: None, rows: None, is_grouped }
    }

    fn grouped(first: u16, keys: &[&str]) -> Self {
        let codes = keys.iter().map(|k| first + (k.as_bytes()[0] - b'a') as u16).collect();
        Self::new(keys.iter().map(|k| utf16(k)).collect(), codes, None)
    }

    pub fn standard() -> &'static Self {
        static S: OnceLock<NineKeyLetters> = OnceLock::new();
        S.get_or_init(|| Self::new(STANDARD_KEYS.iter().map(|k| utf16(k)).collect(), utf16(DIGITS), Some(b'1' as u16)))
    }

    /// The 14 keys (拼音双键).
    pub fn g14() -> &'static Self {
        static S: OnceLock<NineKeyLetters> = OnceLock::new();
        S.get_or_init(|| {
            Self::grouped(
                FIRST_G14_CODE,
                &["qw", "er", "ty", "ui", "op", "as", "df", "gh", "jk", "l", "zx", "cv", "bn", "m"],
            )
        })
    }

    /// 双拼's 18 keys (`;` on L, 微软's ing).
    pub fn g18() -> &'static Self {
        static S: OnceLock<NineKeyLetters> = OnceLock::new();
        S.get_or_init(|| {
            Self::grouped(
                FIRST_PRIVATE_CODE,
                &["q", "we", "rt", "y", "u", "io", "p", "a", "sd", "fg", "h", "jk", "l;", "z", "xc", "v", "bn", "m"],
            )
        })
    }

    /// 双拼 on nine keys: phone letters plus `;` typed by 1 where a final goes.
    pub fn nine_sp() -> &'static Self {
        static S: OnceLock<NineKeyLetters> = OnceLock::new();
        S.get_or_init(|| {
            let mut keys: Vec<Vec<u16>> = STANDARD_KEYS.iter().map(|k| utf16(k)).collect();
            keys.push(utf16(";"));
            let mut l = Self::new(keys, (0..9).map(|i| FIRST_NINE_SP_CODE + i).collect(), None);
            l.filed_as = Some("abc,def,ghi,jkl;,mno,pqrs,tuv,wxyz".to_string());
            l
        })
    }

    /// 乱序17's keys, each its own letter (the input stays letters), by the letters of the initials printed on it in
    /// their order; none for zh, ch and sh.
    pub fn luan17() -> &'static Self {
        const KEYS: [(char, &str); 17] = [
            ('h', "hp"),
            ('s', ""),
            ('z', ""),
            ('b', "b"),
            ('x', "x"),
            ('m', "ms"),
            ('l', "l"),
            ('d', "d"),
            ('y', "y"),
            ('w', "wz"),
            ('j', "jk"),
            ('n', "nr"),
            ('c', ""),
            ('q', "q"),
            ('g', "g"),
            ('f', "cf"),
            ('t', "t"),
        ];
        static S: OnceLock<NineKeyLetters> = OnceLock::new();
        S.get_or_init(|| {
            let mut l =
                Self::new(KEYS.iter().map(|k| utf16(k.1)).collect(), KEYS.iter().map(|k| k.0 as u16).collect(), None);
            l.filed_as = Some("17".to_string());
            l
        })
    }

    /// `t9_letters` as Android stores it: 2–9's letters, comma-separated; anything else as on a phone (Kotlin's
    /// `parse`).
    pub fn parse(text: &str) -> Self {
        let keys: Vec<&str> = text.split(',').collect();
        if keys.len() == STANDARD_KEYS.len() { Self::of(&keys) } else { Self::standard().clone() }
    }

    /// Its letters of 2–9.
    pub fn phone_keys(&self) -> Vec<String> {
        (b'2'..=b'9').map(|d| String::from_utf16_lossy(self.letters(u16::from(d)))).collect()
    }

    /// `t9_letters` [text] with key [digit]'s (its character code) letters [typed]: a–z, each once, at most five; none
    /// typed, a phone's (the field's hint), not a key typing nothing. None where every key is a phone's.
    pub fn edited(text: &str, digit: u32, typed: &str) -> String {
        let mut all = Self::parse(text).phone_keys();
        if let Some(k) = digit.checked_sub(u32::from(b'2')).map(|k| k as usize).filter(|k| *k < all.len()) {
            let mine = Self::of(&[typed]).phone_keys().swap_remove(0);
            all[k] = if mine.is_empty() { STANDARD_KEYS[k].into() } else { mine };
        }
        let made = Self::of(&all.iter().map(String::as_str).collect::<Vec<_>>());
        if &made == Self::standard() { String::new() } else { made.phone_keys().join(",") }
    }

    /// The letters a–z on no key of [text]'s: a pinyin with one cannot be typed.
    pub fn missing(text: &str) -> String {
        let all = Self::parse(text).phone_keys().concat();
        ('a'..='z').filter(|c| !all.contains(*c)).collect()
    }

    /// From [keys], 2's first, each normalized (a–z, lower case, each once, at most five); missing keys as on a
    /// phone.
    pub fn of(keys: &[&str]) -> Self {
        let all: Vec<Vec<u16>> = (0..STANDARD_KEYS.len())
            .map(|k| match keys.get(k) {
                Some(typed) => {
                    let mut seen = Vec::new();
                    for c in typed.to_lowercase().chars().filter(char::is_ascii_lowercase) {
                        if !seen.contains(&(c as u16)) && seen.len() < 5 {
                            seen.push(c as u16);
                        }
                    }
                    seen
                }
                None => utf16(STANDARD_KEYS[k]),
            })
            .collect();
        Self::new(all, utf16(DIGITS), Some(b'1' as u16))
    }

    /// The grouped keyboard of [groups] (each a key's letters, rows apart by a space; must pass the layout's
    /// shape check, which this does not repeat): the 14 or 18 keys when the groups are theirs in any order, else
    /// one of its own on the custom codes.
    pub fn custom(groups: &[&str]) -> Self {
        let keys: Vec<Vec<u16>> = groups.iter().map(|g| utf16(&g.replace(' ', ""))).collect();
        let split: Vec<Vec<Vec<u16>>> = groups.iter().map(|g| g.split(' ').map(utf16).collect()).collect();
        let rows = split.iter().any(|r| r.len() > 1).then_some(split);
        for k in [Self::g14(), Self::g18()] {
            let mut a = k.keys.clone();
            let mut b = keys.clone();
            a.sort();
            b.sort();
            a.dedup();
            b.dedup();
            if k.keys.len() == keys.len() && a == b {
                let mut out = k.clone();
                out.rows = rows.map(|r| {
                    k.keys.iter().map(|g| r[keys.iter().position(|x| x == g).expect("a group")].clone()).collect()
                });
                return out;
            }
        }
        let codes = (0..keys.len()).map(|i| FIRST_CUSTOM_CODE + i as u16).collect();
        let mut out = Self::new(keys, codes, None);
        out.rows = rows;
        out
    }

    /// These keys as a table types on them. 双拼's 18 keys have 微软's `;` beside L, which to a table is a key of its own
    /// if any; those and a layout's own 18 without it are the same keys, so one record's.
    pub fn for_table(&self) -> Self {
        let shared = Self::g18();
        let semicolon = u16::from(b';');
        let plain: Vec<Vec<u16>> =
            shared.keys.iter().map(|k| k.iter().copied().filter(|&c| c != semicolon).collect()).collect();
        let mut out = self.clone();
        if self == shared {
            out.keys = plain;
            out.rows = None;
            out.filed_as = Some(shared.tag());
        } else if self.keys.len() == plain.len() {
            let at: Option<Vec<u16>> =
                self.keys.iter().map(|k| plain.iter().position(|p| p == k).map(|i| shared.codes[i])).collect();
            // each of them once
            let whole = |codes: &Vec<u16>| shared.codes.iter().all(|c| codes.contains(c));
            if let Some(codes) = at.filter(whole) {
                out.filed_as = Some(shared.tag());
                out.filed_codes = Some(codes);
            }
        }
        out
    }

    /// Whether [groups] make a keyboard of their own (`Groups.problem` finds none).
    pub fn fits(groups: &[&str]) -> bool {
        shape_fits(&groups.iter().map(|g| utf16(g)).collect::<Vec<_>>())
    }

    /// Whether these are a layout's own groups ([custom](Self::custom)), not the app's.
    pub fn is_own(&self) -> bool {
        self.codes.first() == Some(&FIRST_CUSTOM_CODE)
    }

    /// Zhuyin keys with their own codes: no separator.
    pub(crate) fn zhuyin(keys: Vec<Vec<u16>>, codes: Vec<u16>) -> Self {
        Self::new(keys, codes, None)
    }

    pub fn is_zhuyin(&self) -> bool {
        self == ZhuyinKeys::nine() || self == ZhuyinKeys::dachen()
    }

    pub fn letters(&self, code: u16) -> &[u16] {
        self.codes.iter().position(|&c| c == code).map_or(&[], |k| self.keys[k].as_slice())
    }

    /// Whether tap place weighs [code]'s letters: two or more a–z.
    pub fn weighs(&self, code: u16) -> bool {
        self.letters(code).iter().filter(|&&c| (b'a' as u16..=b'z' as u16).contains(&c)).count() > 1
    }

    /// How far a tap at [at] (0 left edge, 1 right) is from letter [index]: 0 on its half to 1 at the far edge.
    pub fn against_halves(index: usize, at: f32) -> f32 {
        let lean = 2.0 * (at - HALF);
        if index == 0 { max0(lean) } else { max0(-lean) }
    }

    /// Top to bottom; one row for a built-in keyboard's.
    pub fn rows_of(&self, code: u16) -> Vec<Vec<u16>> {
        match self.codes.iter().position(|&c| c == code) {
            None => Vec::new(),
            Some(k) => self.rows.as_ref().map_or_else(|| vec![self.keys[k].clone()], |r| r[k].clone()),
        }
    }

    /// Over [code]'s rows for a [place]; a 1-D place takes y as the middle. A one-row two-letter key keeps the halves.
    pub fn against(&self, code: u16, index: usize, place: f32) -> f32 {
        let cells = self.rows_of(code);
        let x = place_x(place);
        if cells.len() == 1 && cells[0].len() == 2 {
            return Self::against_halves(index, x);
        }
        let y = place_y(place);
        against_rows(index, x, if y.is_nan() { HALF } else { y }, &cells)
    }

    /// How far a tap at [place] on [code], [size] dp, is from each letter's part of the key, in dp.
    pub fn away(&self, code: u16, place: f32, (w, h): (f32, f32)) -> Vec<f32> {
        let (x, y) = (place_x(place), place_y(place));
        let y = if y.is_nan() { HALF } else { y };
        let rows = self.rows_of(code);
        // from a part [i] of [n] along a side
        let from = |at: f32, i: usize, n: usize| max0((at * n as f32 - i as f32 - HALF).abs() - HALF) / n as f32;
        let each = |(r, row): (usize, &Vec<u16>)| {
            let dy = from(y, r, rows.len()) * h;
            (0..row.len()).map(|i| (from(x, i, row.len()) * w).hypot(dy)).collect::<Vec<_>>()
        };
        rows.iter().enumerate().flat_map(each).collect()
    }

    /// How far a tap at [place] on [key], (width, height) dp in size, goes against each of its letters (log10); empty where
    /// no place weighs them. [stacked]: a layout puts the letters one over another.
    pub fn weighed(&self, key: u16, place: f32, (w, h): (f32, f32), stacked: bool) -> Vec<f32> {
        if place.is_nan() || !self.weighs(key) {
            return Vec::new();
        }
        // a place of one number runs along the letters: down a key a layout stacks
        let size = if stacked && place_y(place).is_nan() { (h, w) } else { (w, h) };
        let middle = self.away(key, self::place(HALF, HALF), size);
        let tapped = self.away(key, place, size);
        tapped.iter().zip(&middle).map(|(t, m)| (LEAN_PER_DP * (t - m - DEAD_DP)).clamp(0.0, LEAN)).collect()
    }

    /// `sameKey`: whether [c] is on the key [key] stands for: a code's letters, or the group of a letter typed as
    /// itself.
    pub fn same_key(&self, key: u16, c: u16) -> bool {
        if self.is_code(key) {
            return self.letters(key).contains(&c);
        }
        let lower = if (b'A' as u16..=b'Z' as u16).contains(&key) { key + 32 } else { key };
        self.keys.iter().any(|k| k.contains(&c) && k.contains(&lower))
    }

    pub fn is_code(&self, c: u16) -> bool {
        self.codes.contains(&c)
    }

    /// Whether every letter is on a key, and `;` where asked: what a 双拼 scheme types.
    pub fn types_all(&self, semicolon: bool) -> bool {
        let on = |c: u8| self.keys.iter().any(|k| k.contains(&u16::from(c)));
        (b'a'..=b'z').all(on) && (!semicolon || on(b';'))
    }

    pub fn keys_of(&self, c: u16) -> Vec<u16> {
        self.keys.iter().zip(&self.codes).filter(|(k, _)| k.contains(&c)).map(|(_, &code)| code).collect()
    }

    /// The first key typing [c], to stand for it in the input; [c] itself if none.
    pub fn key(&self, c: u16) -> u16 {
        if !(b'a' as u16..=b'z' as u16).contains(&c) && c != b';' as u16 {
            return c;
        }
        self.keys.iter().position(|k| k.contains(&c)).map_or(c, |k| self.codes[k])
    }

    /// [code] in a record by [tag](Self::tag): the nine keys' digits as the same groups' of a layout's own.
    pub fn filed_code(&self, code: u16) -> u16 {
        let Some(at) = self.codes.iter().position(|&c| c == code) else { return code };
        match &self.filed_codes {
            Some(filed) => filed[at],
            None if self.is_grouped => code,
            None => FIRST_CUSTOM_CODE + at as u16,
        }
    }

    /// Codes as their key's first letter, 拆字 as U, the rest lower case. Nine-key digits stay digits.
    pub fn as_typed(&self, text: &[u16]) -> Vec<u16> {
        let mut out = Vec::with_capacity(text.len());
        for &c in text {
            let k = if self.is_grouped { self.codes.iter().position(|&x| x == c) } else { None };
            match k {
                Some(k) => out.push(self.keys[k][0]),
                None if c == CHAIZI => out.push(CHAIZI_SHOWN),
                None => lower(c, &mut out),
            }
        }
        out
    }

    /// Each way [spelling] is typed, at most 64; none if a letter is on no key.
    pub fn typings(&self, spelling: &[u16]) -> Vec<Vec<u16>> {
        let mut out: Vec<Vec<u16>> = vec![Vec::with_capacity(spelling.len())];
        for &c in spelling {
            let mut keys = self.keys.iter().zip(&self.codes).filter(|(k, _)| k.contains(&c)).map(|(_, &code)| code);
            let Some(first) = keys.next() else { return Vec::new() };
            let Some(second) = keys.next() else {
                // the usual keyboards have a letter on one key: in place, as every part's spelling is typed
                out.iter_mut().for_each(|t| t.push(first));
                continue;
            };
            let on: Vec<u16> = [first, second].into_iter().chain(keys).collect();
            let mut next = Vec::new();
            'all: for typed in &out {
                for &k in &on {
                    if next.len() == TYPINGS {
                        break 'all;
                    }
                    let mut t = typed.clone();
                    t.push(k);
                    next.push(t);
                }
            }
            out = next;
        }
        out
    }

    /// The tag the learning record files these keys' codes under.
    pub fn tag(&self) -> String {
        self.filed_as
            .clone()
            .unwrap_or_else(|| self.keys.iter().map(|k| String::from_utf16_lossy(k)).collect::<Vec<_>>().join(","))
    }

    /// The grouped keyboard a `qk:` record [tag] was typed on (`filedAs`): the 14 or 18 keys, or one of its own on
    /// the custom codes, groups as written; None for none. Reordered 14 or 18 keys are their own too.
    pub fn filed_as(tag: &[u16]) -> Option<NineKeyLetters> {
        if let Some(k) = [Self::g14(), Self::g18()].into_iter().find(|k| utf16(&k.tag()) == tag) {
            return Some(k.clone());
        }
        let groups: Vec<Vec<u16>> = tag.split(|&c| c == b',' as u16).map(<[u16]>::to_vec).collect();
        if !shape_fits(&groups) {
            return None;
        }
        let codes = (0..groups.len()).map(|i| FIRST_CUSTOM_CODE + i as u16).collect();
        Some(Self::new(groups, codes, None))
    }
}

/// Whether [groups] make a keyboard of their own (`Groups.shape` finds nothing): 1 to 30 keys, each 1 to 5 of a–z
/// and `;`, rows apart by one space, no letter twice.
fn shape_fits(groups: &[Vec<u16>]) -> bool {
    const MAX: usize = 5;
    const CUSTOM_MAX: usize = 30;
    let space = b' ' as u16;
    if groups.is_empty() || groups.len() > CUSTOM_MAX {
        return false;
    }
    groups.iter().all(|g| {
        let letters: Vec<u16> = g.iter().copied().filter(|&c| c != space).collect();
        let mut seen = letters.clone();
        seen.sort_unstable();
        seen.dedup();
        !letters.is_empty()
            && letters.len() <= MAX
            && letters.iter().all(|&c| (b'a' as u16..=b'z' as u16).contains(&c) || c == b';' as u16)
            && !g.split(|&c| c == space).any(<[u16]>::is_empty)
            && seen.len() == letters.len()
    })
}

/// Kotlin's `c.toString().lowercase()` of one unit.
pub(crate) fn lower(c: u16, out: &mut Vec<u16>) {
    match char::from_u32(c as u32) {
        Some(ch) if !ch.is_ascii() => {
            let mut buf = [0u16; 2];
            for l in ch.to_lowercase() {
                out.extend_from_slice(l.encode_utf16(&mut buf));
            }
        }
        Some(ch) => out.push(ch.to_ascii_lowercase() as u16),
        None => out.push(c),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_typings() {
        let n = NineKeyLetters::standard();
        assert_eq!(n.key(b'h' as u16), b'4' as u16);
        assert_eq!(n.typings(&utf16("ni")), vec![utf16("64")]);
        assert!(!n.is_grouped);
        let g = NineKeyLetters::g14();
        assert!(g.is_grouped && g.weighs(FIRST_G14_CODE + (b'q' - b'a') as u16));
        assert_eq!(g.as_typed(&[FIRST_G14_CODE + (b'b' - b'a') as u16, b'A' as u16]), utf16("ba"));
        let c =
            NineKeyLetters::custom(&["m", "bn", "cv", "zx", "l", "jk", "gh", "df", "as", "op", "ui", "ty", "er", "qw"]);
        assert_eq!(&c, g);
        let own = NineKeyLetters::custom(&["ab c", "de"]);
        assert_eq!(own.codes, vec![FIRST_CUSTOM_CODE, FIRST_CUSTOM_CODE + 1]);
        assert_eq!(own.rows_of(FIRST_CUSTOM_CODE).len(), 2);
    }

    #[test]
    fn places_round_trip() {
        let p = place(0.25, 0.5);
        assert_eq!(place_x(p), 0.25);
        assert_eq!(place_y(p), 0.5);
        assert!(place_y(0.3).is_nan());
        assert_eq!(NineKeyLetters::against_halves(0, 0.75), 0.5);
        assert_eq!(NineKeyLetters::against_halves(1, 0.75), 0.0);
    }
}
