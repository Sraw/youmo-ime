// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::english::chars::lower;
use crate::english::java_min;
use crate::pinyin::NineKeyLetters;

/// `GlideLayout.LETTERS`.
pub const LETTERS: usize = 26;

/// `GlideLayout.ROW_HEIGHT`: row height in key widths (keys 1.4 times as tall as wide), [GlidePath]'s radii unit.
pub const ROW_HEIGHT: f32 = 1.4;

/// Letter key centres (`GlideLayout`): x in key widths, y in [ROW_HEIGHT]s, as the app measures the shown keys;
/// a letter may have two keys (split keyboard).
#[derive(Clone, Debug)]
pub struct GlideLayout {
    x: Vec<Vec<f32>>,
    y: Vec<Vec<f32>>,
    // letters on the same keys share an id: the nine keys' a, b and c all on 2
    key: Vec<usize>,
    /// Letters share keys, as on the nine keys.
    pub shares_keys: bool,
}

// Arrays.equals of float arrays: by bits, NaN equal to NaN
fn same(a: &[f32], b: &[f32]) -> bool {
    let bits = |v: f32| if v.is_nan() { 0x7fc0_0000 } else { v.to_bits() };
    a.len() == b.len() && a.iter().zip(b).all(|(p, q)| bits(*p) == bits(*q))
}

impl GlideLayout {
    /// Keys as (letter, (x, y)), UTF-16 letters; anything but a–z (either case) is no letter key.
    pub fn new(keys: &[(u16, (f32, f32))]) -> Self {
        let mut x = vec![Vec::new(); LETTERS];
        let mut y = vec![Vec::new(); LETTERS];
        for &(c, at) in keys {
            if let Some(i) = index(c) {
                x[i].push(at.0);
                y[i].push(at.1);
            }
        }
        let key: Vec<usize> =
            (0..LETTERS).map(|i| (0..=i).find(|&j| same(&x[j], &x[i]) && same(&y[j], &y[i])).unwrap_or(i)).collect();
        let shares_keys = (0..LETTERS).any(|i| !x[i].is_empty() && key[i] != i);
        GlideLayout { x, y, key, shares_keys }
    }

    /// `GlideLayout.rows`: rows of letters, each indented, a key a width.
    pub fn rows(rows: &[&str], indents: &[f32]) -> Self {
        let mut keys = Vec::new();
        for (r, row) in rows.iter().enumerate() {
            for (i, c) in row.encode_utf16().enumerate() {
                keys.push((c, (indents[r] + i as f32 + 0.5, ROW_HEIGHT * (r as f32 + 0.5))));
            }
        }
        GlideLayout::new(&keys)
    }

    /// `GlideLayout.QWERTY`.
    pub fn qwerty() -> Self {
        Self::rows(&["qwertyuiop", "asdfghjkl", "zxcvbnm"], &[0.0, 0.5, 1.5])
    }

    /// `GlideLayout.nineKeys`.
    pub fn nine_keys(letters: &NineKeyLetters) -> Self {
        let mut keys = Vec::new();
        for d in b'2'..=b'9' {
            let k = (d - b'1') as i32;
            for &c in letters.letters(d as u16) {
                keys.push((c, ((k % 3) as f32 + 0.5, ROW_HEIGHT * ((k / 3) as f32 + 0.5))));
            }
        }
        GlideLayout::new(&keys)
    }

    pub fn same_key(&self, a: u16, b: u16) -> bool {
        self.contains(a) && self.contains(b) && self.key[index(a).unwrap()] == self.key[index(b).unwrap()]
    }

    pub fn centre(&self, c: u16) -> (f32, f32) {
        assert!(self.contains(c), "no key for '{c}' in the layout");
        let i = index(c).unwrap();
        (self.x[i][0], self.y[i][0])
    }

    pub fn contains(&self, c: u16) -> bool {
        index(c).is_some_and(|i| !self.x[i].is_empty())
    }

    pub fn distance(&self, c: u16, px: f32, py: f32) -> f32 {
        let Some(i) = index(c) else { return f32::INFINITY };
        let mut best = f32::INFINITY;
        for k in 0..self.x[i].len() {
            let dx = px - self.x[i][k];
            let dy = py - self.y[i][k];
            best = java_min(best, dx * dx + dy * dy);
        }
        best.sqrt()
    }

    /// The nearest key of [c] to (px, py) into out[at], out[at + 1].
    pub fn nearest(&self, c: u16, px: f32, py: f32, out: &mut [f32], at: usize) {
        let i = index(c).expect("a letter");
        let mut best = f32::INFINITY;
        for k in 0..self.x[i].len() {
            let dx = px - self.x[i][k];
            let dy = py - self.y[i][k];
            let d = dx * dx + dy * dy;
            if d < best {
                best = d;
                out[at] = self.x[i][k];
                out[at + 1] = self.y[i][k];
            }
        }
    }
}

fn index(c: u16) -> Option<usize> {
    let i = lower(c) as i32 - b'a' as i32;
    (0..LETTERS as i32).contains(&i).then_some(i as usize)
}
