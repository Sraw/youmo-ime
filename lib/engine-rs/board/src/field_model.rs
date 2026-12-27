// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A field as an input method's writes leave it: the text, the cursor or selection and the composing region, by the
//! rules of AOSP's `BaseInputConnection` over an `Editable`. iOS's field is kept by it, as the proxy tells of a write
//! only later, and the tests' [crate::fake::FakeEditor].

use std::ops::Range;

use crate::text::{is_high_surrogate, is_low_surrogate};

#[derive(Clone, Debug)]
pub struct FieldModel {
    /// A commit or composing text clamps the cursor into the old text and carries it; API 35 (not 29) then puts it back
    /// before the new text for a `new_cursor_position` of 0 at a collapsed cursor.
    reselects_zero_after_insert: bool,
    text: Vec<u16>,
    start: i32,
    end: i32,
    composing_start: i32,
    composing_end: i32,
}

impl FieldModel {
    pub fn new(text: &[u16], cursor: i32, reselects_zero_after_insert: bool) -> Self {
        FieldModel {
            reselects_zero_after_insert,
            text: text.to_vec(),
            start: cursor,
            end: cursor,
            composing_start: -1,
            composing_end: -1,
        }
    }

    pub fn text(&self) -> &[u16] {
        &self.text
    }

    pub fn len(&self) -> i32 {
        self.text.len() as i32
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Anchor and focus, as set; `start > end` is possible.
    pub fn selection(&self) -> (i32, i32) {
        (self.start, self.end)
    }

    /// `(-1, -1)` when there is none; always `start <= end`.
    pub fn composing(&self) -> (i32, i32) {
        (self.composing_start, self.composing_end)
    }

    pub fn has_composing(&self) -> bool {
        self.composing_start >= 0 && self.composing_end >= 0
    }

    pub fn finish_composing(&mut self) {
        self.composing_start = -1;
        self.composing_end = -1;
    }

    /// The app sets the whole text (as `TextView.setText`), cursor at its end, no composing span.
    pub fn set_text(&mut self, text: &[u16]) {
        self.text = text.to_vec();
        self.start = self.len();
        self.end = self.len();
        self.finish_composing();
    }

    /// The user or the app moves the selection.
    pub fn select(&mut self, start: i32, end: i32) {
        self.start = start;
        self.end = end;
    }

    /// The input method does: out-of-range positions are ignored, not clamped, as `BaseInputConnection` does.
    pub fn set_selection(&mut self, start: i32, end: i32) {
        let within = 0..=self.len();
        if within.contains(&start) && within.contains(&end) {
            self.select(start, end);
        }
    }

    /// Clamped into the text and ordered; an empty region means none.
    pub fn set_composing_region(&mut self, start: i32, end: i32) {
        let a = start.min(end).clamp(0, self.len());
        let b = start.max(end).clamp(0, self.len());
        self.finish_composing();
        if a != b {
            self.composing_start = a;
            self.composing_end = b;
        }
    }

    pub fn before_cursor(&self, length: i32) -> &[u16] {
        let a = self.start.min(self.end).max(0);
        &self.text[(a - length.min(a)) as usize..a as usize]
    }

    pub fn after_cursor(&self, length: i32) -> &[u16] {
        let b = self.start.max(self.end);
        &self.text[b as usize..(b + length.min(self.len() - b).max(0)) as usize]
    }

    /// `BaseInputConnection.replaceText`, shared by commit and composing text. Gives what it was written over.
    pub fn put(&mut self, text: &[u16], new_cursor_position: i32, composing: bool) -> Range<usize> {
        let (a, b) = if self.has_composing() {
            let r = self.composing();
            self.finish_composing();
            r
        } else {
            let (a, b) = (self.start.max(0), self.end.max(0));
            if b < a { (b, a) } else { (a, b) }
        };
        let c = (if new_cursor_position > 0 { new_cursor_position + b - 1 } else { new_cursor_position + a })
            .clamp(0, self.len());
        let length = text.len() as i32;
        let mut cursor = shift(c, a, b, length);
        self.text.splice(a as usize..b as usize, text.iter().copied());
        if self.reselects_zero_after_insert && new_cursor_position == 0 && a == b {
            cursor = c;
        }
        self.select(cursor, cursor);
        if composing && !text.is_empty() {
            self.composing_start = a;
            self.composing_end = a + length;
        }
        a as usize..b as usize
    }

    /// Deletes around the selection widened to the composing region, so composing text is never deleted. Gives the text
    /// that went before and after it, by the places it had.
    pub fn delete_around(&mut self, before: i32, after: i32, in_code_points: bool) -> Option<[Range<usize>; 2]> {
        let mut a = self.start.min(self.end);
        let mut b = self.start.max(self.end);
        if self.has_composing() {
            a = a.min(self.composing_start);
            b = b.max(self.composing_end);
        }
        let (start, end) = if in_code_points {
            // an unpaired surrogate in the way makes the real call delete nothing at all
            (self.code_points_backward(a, before)?, self.code_points_forward(b, after)?)
        } else {
            (if before > 0 { (a - before).max(0) } else { a }, if after > 0 { (b + after).min(self.len()) } else { b })
        };
        let gone = [start as usize..a as usize, b as usize..end as usize];
        self.text.drain(gone[1].clone());
        self.text.drain(gone[0].clone());
        let removed = a - start;
        let moved = |p: i32| if p >= a { p - removed } else { p };
        self.select(moved(self.start), moved(self.end));
        if self.has_composing() {
            self.composing_start = moved(self.composing_start);
            self.composing_end = moved(self.composing_end);
        }
        Some(gone)
    }

    /// The app's own edit of `from..to`, moving spans as an `Editable`'s `replace` does.
    pub fn app_replace(&mut self, from: i32, to: i32, text: &[u16]) {
        let length = text.len() as i32;
        self.text.splice(from as usize..to as usize, text.iter().copied());
        let moved = |p: i32| {
            if (from + 1..to).contains(&p) {
                from + (p - from) * length / (to - from)
            } else {
                shift(p, from, to, length)
            }
        };
        self.select(moved(self.start), moved(self.end));
        if !self.has_composing() {
            return;
        }
        let a = if self.composing_start < from {
            self.composing_start
        } else if self.composing_start <= to {
            from + length
        } else {
            self.composing_start - (to - from) + length
        };
        let b = if self.composing_end <= from {
            self.composing_end
        } else if self.composing_end < to {
            from
        } else {
            self.composing_end - (to - from) + length
        };
        if a < b {
            self.composing_start = a;
            self.composing_end = b;
        } else {
            self.finish_composing();
        }
    }

    /// The text becomes `text`, spans kept, cut to its length.
    pub fn rewrite(&mut self, text: Vec<u16>) {
        let n = text.len() as i32;
        self.text = text;
        self.select(self.start.min(n), self.end.min(n));
        if self.has_composing() {
            self.composing_end = self.composing_end.min(n);
            if self.composing_start >= self.composing_end {
                self.finish_composing();
            }
        }
    }

    fn code_points_backward(&self, from: i32, count: i32) -> Option<i32> {
        let mut i = from as usize;
        for _ in 0..count.max(0) {
            if i == 0 {
                return Some(0);
            }
            let c = self.text[i - 1];
            i -= if is_low_surrogate(c) {
                if i < 2 || !is_high_surrogate(self.text[i - 2]) {
                    return None;
                }
                2
            } else {
                if is_high_surrogate(c) {
                    return None;
                }
                1
            };
        }
        Some(i as i32)
    }

    fn code_points_forward(&self, from: i32, count: i32) -> Option<i32> {
        let mut i = from as usize;
        for _ in 0..count.max(0) {
            if i == self.text.len() {
                return Some(i as i32);
            }
            let c = self.text[i];
            i += if is_high_surrogate(c) {
                if i + 1 >= self.text.len() || !is_low_surrogate(self.text[i + 1]) {
                    return None;
                }
                2
            } else {
                if is_low_surrogate(c) {
                    return None;
                }
                1
            };
        }
        Some(i as i32)
    }
}

/// Where a cursor at `p` lands after `from..to` is replaced by `length` units, as `Editable` spans move.
fn shift(p: i32, from: i32, to: i32, length: i32) -> i32 {
    if p < from {
        p
    } else if p > to {
        p - (to - from) + length
    } else if p == from && from != to {
        // a point at the very start of a replaced range stays put
        p
    } else {
        from + length
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn field(text: &str, start: i32, end: i32) -> FieldModel {
        let mut f = FieldModel::new(&u(text), 0, true);
        f.select(start, end);
        f
    }

    fn state(f: &FieldModel) -> (String, (i32, i32), (i32, i32)) {
        (String::from_utf16(f.text()).unwrap(), f.selection(), f.composing())
    }

    #[test]
    fn a_commit_goes_over_the_composing_region_before_the_selection() {
        let mut f = field("abcd", 1, 3);
        assert_eq!(1..3, f.put(&u("中"), 1, false));
        assert_eq!(("a中d".into(), (2, 2), (-1, -1)), state(&f));
        f.set_composing_region(3, 1);
        assert_eq!(1..3, f.put(&u("xyz"), 1, true));
        assert_eq!(("axyz".into(), (4, 4), (1, 4)), state(&f));
        assert_eq!(1..4, f.put(&[], 1, true));
        assert_eq!(("a".into(), (1, 1), (-1, -1)), state(&f));
    }

    #[test]
    fn a_cursor_put_before_an_insertion_stays_there_since_api_35() {
        for (reselects, cursor) in [(true, 1), (false, 2)] {
            let mut f = FieldModel::new(&u("ab"), 1, reselects);
            f.put(&u("x"), 0, false);
            assert_eq!((cursor, cursor), f.selection(), "{reselects}");
        }
    }

    #[test]
    fn a_deletion_spares_the_selection_and_the_composing_text() {
        let mut f = field("abcdef", 2, 4);
        assert_eq!(Some([1..2, 4..5]), f.delete_around(1, 1, false));
        assert_eq!(("acdf".into(), (1, 3), (-1, -1)), state(&f));
        let mut f = field("abcdef", 3, 3);
        f.set_composing_region(2, 5);
        assert_eq!(Some([0..2, 5..6]), f.delete_around(9, 9, true));
        assert_eq!(("cde".into(), (1, 1), (0, 3)), state(&f));
    }

    #[test]
    fn half_an_emoji_in_the_way_stops_a_deletion_by_characters() {
        let mut f = FieldModel::new(&u("a👍b")[..2], 2, true);
        assert_eq!(None, f.delete_around(1, 0, true));
        assert_eq!(Some([1..2, 2..2]), f.delete_around(1, 0, false));
    }

    #[test]
    fn what_is_shown_around_a_selection() {
        let f = field("abcdef", 4, 2);
        assert_eq!((&u("b")[..], &u("ef")[..]), (f.before_cursor(1), f.after_cursor(i32::MAX)));
        assert_eq!((&u("ab")[..], &u("e")[..]), (f.before_cursor(i32::MAX), f.after_cursor(1)));
    }
}
