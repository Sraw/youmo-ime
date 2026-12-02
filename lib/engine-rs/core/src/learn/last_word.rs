// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 前文, 「光标前最近的那个词」 (`LastWord`): a text's last word, the same whether just committed or read back from
//! the app. For a Han run: the last word of [split]'s reading, or a user word ending it that starts where a word of
//! that reading does; without a split, the longest [is_word] knows, else the last character. A trailing run of
//! letters as typed. None after punctuation, a line break, emoji, digits, a URL or an e-mail address. The text is
//! simplified first.

use crate::text::{Text, code_point_count, is_han, is_letter_or_digit, is_whitespace};

pub const MAX_WORD: usize = 8;
// the run read with a split: enough for the last words and what decides where they begin
const WINDOW: usize = 3 * MAX_WORD;
const ASCII: u32 = 0x80;

type Test<'a> = Box<dyn Fn(&[u16]) -> bool + 'a>;
type Map<'a> = Box<dyn Fn(&[u16]) -> Text + 'a>;
type Split<'a> = Box<dyn Fn(&[u16]) -> Vec<usize> + 'a>;

pub struct LastWord<'a> {
    is_word: Test<'a>,
    simplify: Map<'a>,
    /// Where a Han run splits into words (`TextWords.boundaries`): 0, each end, its length.
    split: Option<Split<'a>>,
    /// A user word the model lacks: one word wherever the split puts its pieces. [is_word] if not set.
    is_mine: Option<Test<'a>>,
}

impl<'a> LastWord<'a> {
    pub fn new(is_word: impl Fn(&[u16]) -> bool + 'a) -> Self {
        LastWord { is_word: Box::new(is_word), simplify: Box::new(|t| t.to_vec()), split: None, is_mine: None }
    }

    pub fn simplify(mut self, simplify: impl Fn(&[u16]) -> Text + 'a) -> Self {
        self.simplify = Box::new(simplify);
        self
    }

    pub fn split(mut self, split: impl Fn(&[u16]) -> Vec<usize> + 'a) -> Self {
        self.split = Some(Box::new(split));
        self
    }

    pub fn is_mine(mut self, is_mine: impl Fn(&[u16]) -> bool + 'a) -> Self {
        self.is_mine = Some(Box::new(is_mine));
        self
    }

    pub fn of(&self, text: &[u16]) -> Text {
        let mut t = (self.simplify)(text);
        while t.last() == Some(&(b' ' as u16)) {
            t.pop();
        }
        if t.is_empty() {
            return Text::new();
        }
        let last = code_point_before(&t, t.len());
        if is_han(last) {
            self.han(&t)
        } else if last < ASCII && is_letter_or_digit(last) {
            letters(&t)
        } else {
            Text::new()
        }
    }

    fn han(&self, t: &[u16]) -> Text {
        let mut start = t.len();
        let mut n = 0;
        let longest = if self.split.is_none() { MAX_WORD } else { WINDOW };
        while start > 0 && n < longest {
            let c = code_point_before(t, start);
            if !is_han(c) {
                break;
            }
            start -= char_count(c);
            n += 1;
        }
        if let Some(split) = &self.split {
            return self.read(&t[start..], split);
        }
        // the longest first: 汪小明 before 小明 before 明
        let mut from = start;
        while from < t.len() {
            let word = &t[from..];
            if (self.is_word)(word) {
                return word.to_vec();
            }
            from += char_count(code_point_at(t, from));
        }
        t[t.len() - char_count(code_point_before(t, t.len()))..].to_vec()
    }

    // [run]'s last word as [split] reads it, or the longest user word ending it at one of its starts
    fn read(&self, run: &[u16], split: &dyn Fn(&[u16]) -> Vec<usize>) -> Text {
        let ends = split(run);
        let is_mine = self.is_mine.as_ref().unwrap_or(&self.is_word);
        for &end in &ends[..ends.len() - 1] {
            let word = &run[end..];
            if code_point_count(word) <= MAX_WORD && is_mine(word) {
                return word.to_vec();
            }
        }
        run[ends[ends.len() - 2]..].to_vec()
    }
}

fn letters(t: &[u16]) -> Text {
    let mut start = t.len();
    while start > 0 && !is_whitespace(t[start - 1]) {
        start -= 1;
    }
    let token = &t[start..];
    if address(token) {
        return Text::new();
    }
    let mut run = token.len();
    while run > 0 && (token[run - 1] as u32) < ASCII && is_letter_or_digit(token[run - 1] as u32) {
        run -= 1;
    }
    let word = &token[run..];
    if word.iter().any(|&c| (c as u8).is_ascii_alphabetic()) { word.to_vec() } else { Text::new() }
}

// a URL, e-mail address or domain: no user word to go on from
fn address(token: &[u16]) -> bool {
    let has = |s: &str| {
        let s: Text = s.encode_utf16().collect();
        token.windows(s.len()).any(|w| w == s.as_slice())
    };
    let www = token.len() >= 4
        && token[..4].iter().zip("www.".bytes()).all(|(&c, w)| c < 0x80 && (c as u8).eq_ignore_ascii_case(&w));
    has("@") || has("://") || www || domain(token)
}

// `[A-Za-z0-9-]+(\.[A-Za-z0-9-]+)+/?\S*` matched whole. The token holds no `\s` (each is whitespace, so no token
// has one), so `\S*` takes any rest: a label, a dot, a label's first character, then anything
fn domain(token: &[u16]) -> bool {
    let label = |c: u16| c < 0x80 && ((c as u8).is_ascii_alphanumeric() || c == b'-' as u16);
    let a = token.iter().take_while(|&&c| label(c)).count();
    a > 0 && token.get(a) == Some(&(b'.' as u16)) && token.get(a + 1).is_some_and(|&c| label(c))
}

fn char_count(c: u32) -> usize {
    if c >= 0x10000 { 2 } else { 1 }
}

// `String.codePointBefore`
fn code_point_before(t: &[u16], at: usize) -> u32 {
    let low = t[at - 1];
    if (0xDC00..0xE000).contains(&low) && at >= 2 && (0xD800..0xDC00).contains(&t[at - 2]) {
        return 0x10000 + (((t[at - 2] as u32) - 0xD800) << 10) + (low as u32 - 0xDC00);
    }
    low as u32
}

// `String.codePointAt`
fn code_point_at(t: &[u16], at: usize) -> u32 {
    let high = t[at];
    if (0xD800..0xDC00).contains(&high)
        && let Some(&low) = t.get(at + 1)
        && (0xDC00..0xE000).contains(&low)
    {
        return 0x10000 + (((high as u32) - 0xD800) << 10) + (low as u32 - 0xDC00);
    }
    high as u32
}
