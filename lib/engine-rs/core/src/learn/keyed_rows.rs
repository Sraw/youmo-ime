// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The rows a table or handwriting commit learns (`KeyedRows`): each pick under its keys alone, no word before it,
//! corrected where another was shown first; and the whole text after the word before, under no keys, for 联想 and
//! pair counts.

use super::{Code, Row, Word, Words};
use crate::text::{Text, code_points};
use std::cmp::Ordering;

/// [text] put in for [keys], [how] (A first, B another), [shown] the first shown there; [own] the table's own first
/// there; [prev] the word before it.
#[derive(Clone, Debug)]
pub struct Pick {
    pub keys: Text,
    pub text: Text,
    pub how: u16,
    pub shown: Text,
    pub own: bool,
    pub prev: Text,
}

pub const HANDWRITING_KEYS: usize = 3;

pub fn of(kind: &[u16], picks: &[Pick], whole: &[Word], prev: &[u16], origin: i32) -> Vec<Row> {
    // no kind (an ime-eval table, no input method's): nothing to file it under
    if kind.is_empty() {
        return Vec::new();
    }
    let mut rows: Vec<Row> = picks
        .iter()
        .map(|p| {
            let corrected = if !p.shown.is_empty() && p.shown != p.text { Row::CORRECTED } else { 0 };
            let own = if corrected != 0 && p.own { Row::OWN_FIRST } else { 0 };
            Row {
                flags: Row::PICK | corrected | own,
                code: Code::new(kind.to_vec(), p.keys.clone()),
                prev: p.prev.clone(),
                words: Words::of(p.text.clone(), Text::new()),
                how: p.how,
                origin: Row::DICTIONARY,
                shown: p.shown.clone(),
            }
        })
        .collect();
    if !whole.is_empty() {
        rows.push(Row {
            flags: Row::WHOLE,
            code: Code::new(kind.to_vec(), Text::new()),
            prev: prev.to_vec(),
            words: Words::new(whole.to_vec()),
            how: picks.last().map_or(Row::HOW_FIRST, |p| p.how),
            origin,
            shown: Text::new(),
        });
    }
    rows
}

/// Handwriting's keys for a written character: the recognizer's first [n] readings sorted by code point and joined,
/// so the same characters in any order are the same input.
pub fn handwriting(texts: &[Text], n: usize) -> Text {
    let mut first: Vec<&Text> = texts.iter().take(n).collect();
    first.sort_by(|a, b| by_code_point(a, b));
    first.into_iter().flat_map(|t| t.iter().copied()).collect()
}

fn by_code_point(a: &[u16], b: &[u16]) -> Ordering {
    let (mut x, mut y) = (code_points(a), code_points(b));
    loop {
        match (x.next(), y.next()) {
            (Some(p), Some(q)) if p != q => return p.cmp(&q),
            (Some(_), Some(_)) => {}
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::learn::record::kinds;
    use crate::text::u16s;

    #[test]
    fn a_table_of_no_keyboards_learns_nothing() {
        let picks = [Pick {
            keys: u16s("a"),
            text: u16s("工"),
            how: Row::HOW_FIRST,
            shown: u16s("工"),
            own: false,
            prev: Text::new(),
        }];
        let whole = [Word::new(u16s("工"), Text::new())];
        let rows = |kind: &[u16]| of(kind, &picks, &whole, &[], Row::DICTIONARY).len();
        assert_eq!((rows(&[]), rows(&u16s(kinds::HANDWRITING))), (0, 2));
    }
}
