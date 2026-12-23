// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Where a finger falls on keyboards laid out as the app's: each key's neighbours, sizes in key widths and heights.

use crate::typist::Typist;
use youmo_engine::pinyin::{Near, NineKeyLetters, Touch, ZhuyinKeys};
use youmo_engine::session::{Action, Snapshot};

/// Rows of keys: each row's keys (a space: no key), its start and its keys' width, a QWERTY key being 1.
pub struct Board(Vec<(Vec<u16>, f32, f32)>);

struct Place {
    key: u16,
    x: f32,
    width: f32,
    row: usize,
}

impl Board {
    fn of(rows: &[(&str, f32, f32)], code: impl Fn(char) -> u16) -> Board {
        let key = |c| if c == ' ' { c as u16 } else { code(c) };
        Board(rows.iter().map(|(keys, start, width)| (keys.chars().map(key).collect(), *start, *width)).collect())
    }

    pub fn letters() -> Board {
        Self::of(&[("qwertyuiop", 0.0, 1.0), ("asdfghjkl", 0.5, 1.0), ("zxcvbnm", 1.5, 1.0)], |c| c as u16)
    }

    pub fn nine() -> Board {
        Self::of(&[("23", 3.8, 2.2), ("456", 1.6, 2.2), ("789", 1.6, 2.2)], |c| c as u16)
    }

    pub fn g14() -> Board {
        let code = |c| NineKeyLetters::g14().key(c as u16);
        Self::of(&[("qetuo", 0.0, 2.0), ("adgjl", 0.0, 2.0), ("zcbm", 1.0, 2.0)], code)
    }

    pub fn g18() -> Board {
        let code = |c| NineKeyLetters::g18().key(c as u16);
        let (w, wider) = (10.0 / 7.0, 10.0 / 6.0);
        Self::of(&[("qwryuip", 0.0, w), ("asfhjl", 0.0, wider), ("zxvbm", (10.0 - 5.0 * w) / 2.0, w)], code)
    }

    pub fn dachen() -> Board {
        let rows = [
            ("ㄅㄉ  ㄓ  ㄚㄞㄢㄦ", 0.0, 10.0 / 11.0),
            ("ㄆㄊㄍㄐㄔㄗㄧㄛㄟㄣ", 0.0, 1.0),
            ("ㄇㄋㄎㄑㄕㄘㄨㄜㄠㄤ", 0.0, 1.0),
            ("ㄈㄌㄏㄒㄖㄙㄩㄝㄡㄥ", 0.0, 0.85),
        ];
        Self::of(&rows, |c| ZhuyinKeys::symbol_code(c as u16).unwrap())
    }

    fn places(&self) -> impl Iterator<Item = Place> {
        self.0.iter().enumerate().flat_map(|(row, (keys, start, width))| {
            let at = move |i: usize| start + (i as f32 + 0.5) * width;
            let all = keys.iter().enumerate().map(move |(i, &key)| Place { key, x: at(i), width: *width, row });
            all.filter(|k| k.key != b' ' as u16)
        })
    }

    /// A tap ([dx], [dy]) from the centre of [key], in its width and height.
    pub fn tap(&self, key: u16, dx: f32, dy: f32) -> Touch {
        let here = self.places().find(|k| k.key == key).expect("a key");
        let row: Vec<Place> = self.places().filter(|k| k.row == here.row && k.key != key).collect();
        let mut near: Vec<Place> = Vec::new();
        let (left, right): (Vec<Place>, Vec<Place>) = row.into_iter().partition(|k| k.x < here.x);
        near.extend(left.into_iter().next_back());
        near.extend(right.into_iter().next());
        near.extend(self.places().filter(|k| {
            let overlap = (k.x + k.width / 2.0).min(here.x + here.width / 2.0)
                - (k.x - k.width / 2.0).max(here.x - here.width / 2.0);
            k.row.abs_diff(here.row) == 1 && overlap > 0.01 * here.width
        }));
        let near = near.iter().map(|k| Near {
            char: k.key,
            nx: (k.x - here.x) / here.width,
            ny: k.row as f32 - here.row as f32,
            nw: k.width / here.width,
            nh: 1.0,
            stacked: false,
        });
        Touch { dx, dy, width_dp: here.width * 40.0, height_dp: 56.0, stacked: false, near: near.collect() }
    }

    /// Types [keys], each tapped at its centre but the one at [slip].0, [slip].1 across and [slip].2 down.
    pub fn type_slipped(&self, s: &mut Typist, keys: &[u16], slip: (usize, f32, f32)) -> Snapshot {
        let touch =
            |i: usize| if i == slip.0 { self.tap(keys[i], slip.1, slip.2) } else { self.tap(keys[i], 0.0, 0.0) };
        let mut last = None;
        for (i, &char) in keys.iter().enumerate() {
            last =
                Some(s.act(Action::Key { char, glided: false, at: f32::NAN, touch: Some(touch(i)), caps_lock: false }));
        }
        last.expect("a key")
    }
}
