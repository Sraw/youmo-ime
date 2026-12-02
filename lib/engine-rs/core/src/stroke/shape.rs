// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::Strokes;

/// A stroke's shape per GB13000.1 折笔规范, `StrokeShape` of `engine/stroke/StrokeShape.kt`: [code] its
/// abbreviation in Unicode's CJK Strokes names, [kind] the standard's 1 横 2 竖 3 撇 4 点 5 折, [shown] what the
/// card draws. The order is charinfo.data's (each stroke its index).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StrokeShape {
    H,
    T,
    S,
    SG,
    P,
    D,
    N,
    HZ,
    HP,
    HG,
    HZG,
    HZT,
    HZW,
    HZZ,
    HXG,
    HZWG,
    HPWG,
    HZZP,
    HZZZG,
    HZZZ,
    SZ,
    SW,
    ST,
    SZP,
    SZZ,
    SWG,
    SZWG,
    PZ,
    PD,
    WG,
    XG,
    BXG,
    /// A stroke of one of the five kinds only (rime-stroke's order of a character the mainland table lacks).
    ZHE,
}

use StrokeShape::*;

// (code, kind, shown) in the enum's order
const TABLE: [(&str, u8, char); 33] = [
    ("H", 1, '一'),
    ("T", 1, '㇀'),
    ("S", 2, '丨'),
    ("SG", 2, '亅'),
    ("P", 3, '丿'),
    ("D", 4, '丶'),
    ("N", 4, '㇏'),
    ("HZ", 5, '㇕'),
    ("HP", 5, '㇇'),
    ("HG", 5, '㇖'),
    ("HZG", 5, '㇆'),
    ("HZT", 5, '㇊'),
    ("HZW", 5, '㇍'),
    ("HZZ", 5, '㇅'),
    // ㇤ (HXG) and ㇥ (SZP) are not in the phone's fonts yet: ⺄ and ㄣ stand in
    ("HXG", 5, '⺄'),
    ("HZWG", 5, '㇈'),
    ("HPWG", 5, '㇌'),
    ("HZZP", 5, '㇋'),
    ("HZZZG", 5, '㇡'),
    ("HZZZ", 5, '㇎'),
    ("SZ", 5, '㇗'),
    ("SW", 5, '㇄'),
    ("ST", 5, '㇙'),
    ("SZP", 5, 'ㄣ'),
    ("SZZ", 5, '㇞'),
    ("SWG", 5, '乚'),
    ("SZWG", 5, '㇉'),
    ("PZ", 5, '㇜'),
    ("PD", 5, '㇛'),
    ("WG", 5, '㇁'),
    ("XG", 5, '㇂'),
    ("BXG", 5, '㇃'),
    ("", 5, '乛'),
];

impl StrokeShape {
    /// `entries`, in charinfo.data's order.
    pub const ALL: [StrokeShape; 33] = [
        H, T, S, SG, P, D, N, HZ, HP, HG, HZG, HZT, HZW, HZZ, HXG, HZWG, HPWG, HZZP, HZZZG, HZZZ, SZ, SW, ST, SZP, SZZ,
        SWG, SZWG, PZ, PD, WG, XG, BXG, ZHE,
    ];

    // the kinds' own shapes, as [of_key] gives them
    const KINDS: [StrokeShape; 5] = [H, S, P, D, ZHE];

    pub fn code(self) -> &'static str {
        TABLE[self as usize].0
    }

    pub fn kind(self) -> u8 {
        TABLE[self as usize].1
    }

    pub fn shown(self) -> char {
        TABLE[self as usize].2
    }

    /// `of`: the shape written [code] (`HZG`); None for none, as a kind alone is no shape.
    pub fn of(code: &str) -> Option<StrokeShape> {
        if code.is_empty() {
            return None;
        }
        Self::ALL.iter().copied().find(|s| s.code() == code)
    }

    /// `parse`: space-separated codes; Err names the first that is no shape.
    pub fn parse(codes: &str) -> Result<Vec<StrokeShape>, String> {
        codes
            .split(' ')
            .filter(|c| !c.is_empty())
            .map(|c| Self::of(c).ok_or(format!("not a stroke's shape: {c}")))
            .collect()
    }

    /// `ofKey`: a kind's own shape, for [`Strokes::KEYS`]' [key]; None for no stroke.
    pub fn of_key(key: u16) -> Option<StrokeShape> {
        Strokes::KEYS.iter().position(|&k| k == key).map(|i| Self::KINDS[i])
    }

    /// `keys`: the shapes as [`Strokes::KEYS`] letters.
    pub fn keys(shapes: &[StrokeShape]) -> Vec<u16> {
        shapes.iter().map(|s| Strokes::KEYS[s.kind() as usize - 1]).collect()
    }

    pub fn shown_all(shapes: &[StrokeShape]) -> String {
        shapes.iter().map(|s| s.shown()).collect()
    }
}
