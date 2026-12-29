// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Keys tapped off their middle, with the neighbours the keyboard says.

use youmo_engine::pinyin::{Near, NineKeyLetters, Touch};

/// Rows of keys one high: where each row starts and how wide its keys are, in keys of 26.
pub struct Keyboard {
    rows: Vec<(Vec<u16>, f32, f32)>,
    height_dp: f32,
}

pub fn letters() -> Keyboard {
    let rows = [("qwertyuiop", 0.0), ("asdfghjkl", 0.5), ("zxcvbnm", 1.5)];
    Keyboard::rows(rows.map(|(keys, from)| (keys.encode_utf16().collect(), from, 1.0)).into())
}

/// The 18 keys.
pub fn eighteen() -> Keyboard {
    let (seven, six) = (10.0 / 7.0, 10.0 / 6.0);
    let rows = [("qwryuip", 0.0, seven), ("asfhjl", 0.0, six), ("zxvbm", seven, seven)];
    let key = |c: u16| NineKeyLetters::g18().key(c);
    Keyboard::rows(rows.map(|(keys, from, width)| (keys.encode_utf16().map(key).collect(), from, width)).into())
}

impl Keyboard {
    pub fn rows(rows: Vec<(Vec<u16>, f32, f32)>) -> Self {
        Keyboard { rows, height_dp: 56.0 }
    }

    /// Zhuyin's: five rows in the height of the others' four.
    pub fn lower(rows: Vec<(Vec<u16>, f32, f32)>) -> Self {
        Keyboard { rows, height_dp: 56.0 * 0.8 }
    }

    /// Key [c] tapped [dx], [dy] of its size off its middle.
    pub fn tap(&self, c: u16, dx: f32, dy: f32) -> Touch {
        let place = |row: usize, at: usize| {
            let (_, from, width) = &self.rows[row];
            (from + (at as f32 + 0.5) * width, *width)
        };
        let find = |row: usize| self.rows[row].0.iter().position(|&k| k == c);
        let (row, at) = (0..self.rows.len()).find_map(|r| find(r).map(|at| (r, at))).expect("a key");
        let (x, width) = place(row, at);
        let mut near = Vec::new();
        for (r, (keys, ..)) in self.rows.iter().enumerate().filter(|(r, _)| r.abs_diff(row) <= 1) {
            // a space is a gap: no key
            for (i, &k) in keys.iter().enumerate().filter(|(_, k)| **k != b' ' as u16) {
                let (other, w) = place(r, i);
                let beside = if r == row { i.abs_diff(at) == 1 } else { (other - x).abs() < (w + width) / 2.0 - 0.01 };
                if beside {
                    let ny = r as f32 - row as f32;
                    near.push(Near { char: k, nx: (other - x) / width, ny, nw: w / width, nh: 1.0, stacked: false });
                }
            }
        }
        Touch { dx, dy, width_dp: 40.0 * width, height_dp: self.height_dp, stacked: false, near }
    }

    /// [keys] tapped in their middles but for the [slipped]th, [dx], [dy] off its.
    pub fn taps(&self, keys: &str, slipped: usize, dx: f32, dy: f32) -> Vec<Touch> {
        let off = |i: usize| if i == slipped { (dx, dy) } else { (0.0, 0.0) };
        keys.encode_utf16().enumerate().map(|(i, c)| self.tap(c, off(i).0, off(i).1)).collect()
    }

    pub fn middles(&self, keys: &str) -> Vec<Touch> {
        self.taps(keys, usize::MAX, 0.0, 0.0)
    }
}
