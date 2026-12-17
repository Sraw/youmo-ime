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
    /// A stroke of one of the five kinds only (a character stroke-order.tsv has no shapes of).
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{lossy, u16s};

    #[test]
    fn shapes_are_read_by_their_codes_and_a_code_that_is_none_is_named() {
        let read = StrokeShape::parse("HZ SZWG  H").expect("shapes");
        assert_eq!((StrokeShape::shown_all(&read), StrokeShape::keys(&read)), ("㇕㇉一".into(), vec![122, 122, 104]));
        assert_eq!(StrokeShape::parse(" "), Ok(vec![]));
        assert!(StrokeShape::parse("P Q").is_err_and(|e| e.ends_with('Q')));
        let word = "D D T H S H";
        assert_eq!(StrokeShape::parse(word).map(|s| lossy(&StrokeShape::keys(&s))), Ok("nnhhsh".into()));
        // a bend of a kind alone is no shape
        assert_eq!((StrokeShape::of("Z"), StrokeShape::of("")), (None, None));
    }

    #[test]
    fn each_kind_alone_is_its_keys_own_shape() {
        let kinds: Vec<_> = u16s("hspnz").into_iter().filter_map(StrokeShape::of_key).collect();
        assert_eq!(
            (StrokeShape::shown_all(&kinds), lossy(&StrokeShape::keys(&kinds))),
            ("一丨丿丶乛".into(), "hspnz".into())
        );
        assert_eq!(StrokeShape::of_key(b'x' as u16), None);
    }

    #[test]
    fn a_shape_is_shown_by_the_stroke_unicode_names_so_and_all_but_the_straight_ones_bend() {
        // U+31C0 and on: CJK STROKE T, WG, ...
        let unicode = "T WG XG BXG SW HZZ HZG HP HZWG SZWG HZT HZZP HPWG HZW HZZZ N H S P SP D HZ HG SZ SWZ ST SG PD PZ TN \
                       SZZ SWG HXWG HZZZG";
        let mut seen = 0;
        for s in StrokeShape::ALL.into_iter().filter(|s| *s != ZHE) {
            assert_eq!(StrokeShape::of(s.code()), Some(s));
            assert_eq!(s.kind() == 5, !["H", "T", "S", "SG", "P", "D", "N"].contains(&s.code()), "{s:?}");
            let shown = s.shown() as usize;
            if (0x31c0..0x31e4).contains(&shown) {
                assert_eq!(unicode.split_whitespace().nth(shown - 0x31c0), Some(s.code()));
                seen += 1;
            } else {
                assert!("一丨丿丶亅乚⺄ㄣ".contains(s.shown()), "{s:?}");
            }
        }
        assert_eq!(seen, 24);
    }
}
