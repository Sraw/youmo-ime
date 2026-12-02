// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! English text as the model reads it (`EnglishText`): runs of words, a sentence starting after . ? ! a line
//! break or the start; a number, symbol or non-ASCII letter breaks the run. The data is counted with this split.

use super::chars::{is_digit, is_whitespace};

/// `EnglishText.START`, the model's `<s>`: before a sentence's first word.
pub const START: &str = "<s>";

/// `EnglishText.MAX_WORD`: anything longer is no word.
pub const MAX_WORD: usize = 24;

/// `EnglishText.CONTEXT_CHARS`.
pub const CONTEXT_CHARS: usize = 160;

// a full stop after these ends no sentence (Mr. Smith); not no or etc, which end one more often than not
const ABBREVIATIONS: [&str; 14] =
    ["mr", "mrs", "ms", "dr", "st", "jr", "sr", "vs", "prof", "inc", "ltd", "co", "vol", "fig"];

const ENDS: [u16; 10] = [0x21, 0x3F, 0x2026, 0x0A, 0x0D, 0x0B, 0x0C, 0x2028, 0x2029, 0x85];
const SEPARATORS: &str = " \t,;:\"“”()[]-–— /*";
const APOSTROPHE: u16 = b'\'' as u16;
const RIGHT_QUOTE: u16 = 0x2019;
const LEFT_QUOTE: u16 = 0x2018;

fn is_ascii_letter(c: u16) -> bool {
    (b'a' as u16..=b'z' as u16).contains(&c) || (b'A' as u16..=b'Z' as u16).contains(&c)
}

fn is_separator(c: u16) -> bool {
    SEPARATORS.encode_utf16().any(|s| s == c)
}

/// `EnglishText.runs`: [run] per run of words in order, with whether it starts a sentence.
pub fn runs(text: &[u16], mut run: impl FnMut(&[String], bool)) {
    let mut splitter = Splitter::new(true);
    for i in 0..text.len() {
        splitter.char(text, i, &mut run);
    }
    splitter.break_run(false, &mut run);
}

/// `EnglishText.context`: the words the next word follows, nearest last, at most two: [START] at a sentence
/// start, none after a run break or inside a word.
pub fn context(before: &[u16], start: bool) -> Vec<String> {
    let from = before.len().saturating_sub(CONTEXT_CHARS);
    if before.len() > from && before.last().is_some_and(|&c| is_ascii_letter(c) || c == APOSTROPHE) {
        return Vec::new();
    }
    let mut splitter = Splitter::new(start && from == 0);
    let mut ignore = |_: &[String], _: bool| {};
    for i in from..before.len() {
        splitter.char(before, i, &mut ignore);
    }
    splitter.end_word(&mut ignore);
    let mut words = Vec::with_capacity(splitter.current.len() + 1);
    if splitter.sentence {
        words.push(START.to_string());
    }
    words.append(&mut splitter.current);
    let drop = words.len().saturating_sub(2);
    words.split_off(drop)
}

/// `EnglishText.isWord`: letters, with an apostrophe or hyphen between them, at most [MAX_WORD].
pub fn is_word(text: &[u16]) -> bool {
    (1..=MAX_WORD).contains(&text.len())
        && is_ascii_letter(text[0])
        && text.iter().all(|&c| is_ascii_letter(c) || c == APOSTROPHE || c == b'-' as u16)
}

/// `EnglishText.Splitter`.
struct Splitter {
    sentence: bool,
    current: Vec<String>,
    word: String,
    spoiled: bool,
}

type Run<'r> = dyn FnMut(&[String], bool) + 'r;

impl Splitter {
    fn new(sentence: bool) -> Self {
        Splitter { sentence, current: Vec::new(), word: String::new(), spoiled: false }
    }

    fn char(&mut self, text: &[u16], i: usize, run: &mut Run) {
        let c = text[i];
        let next_letter = text.get(i + 1).is_some_and(|&n| is_ascii_letter(n));
        if is_ascii_letter(c) {
            self.word.push(c as u8 as char);
        } else if (c == APOSTROPHE || c == RIGHT_QUOTE) && !self.word.is_empty() && next_letter {
            self.word.push('\'');
        } else if c == b'.' as u16 {
            self.full_stop(text, i, run);
        } else if ENDS.contains(&c) {
            self.break_run(true, run);
        } else if is_separator(c) || c == APOSTROPHE || c == RIGHT_QUOTE || c == LEFT_QUOTE || is_whitespace(c) {
            // any other Unicode space separates too (U+00A0 after a full stop); line breaks are ENDS
            self.end_word(run);
        } else {
            self.spoiled = true;
        }
    }

    fn full_stop(&mut self, text: &[u16], i: usize, run: &mut Run) {
        match text.get(i + 1) {
            Some(&n) if is_ascii_letter(n) || is_digit(n) => self.spoiled = true,
            // an initial (J. Smith; not I) or an abbreviation: the sentence goes on
            _ if !self.spoiled && self.abbreviated() => self.end_word(run),
            _ => self.break_run(true, run),
        }
    }

    fn abbreviated(&self) -> bool {
        self.word.len() == 1 && self.word != "I" || ABBREVIATIONS.contains(&self.word.to_lowercase().as_str())
    }

    fn end_word(&mut self, run: &mut Run) {
        if self.spoiled || self.word.len() > MAX_WORD {
            self.word.clear();
            self.spoiled = false;
            self.break_run(false, run);
            return;
        }
        if self.word.is_empty() {
            return;
        }
        self.current.push(std::mem::take(&mut self.word));
    }

    fn break_run(&mut self, sentence: bool, run: &mut Run) {
        self.end_word(run);
        if !self.current.is_empty() {
            run(&self.current, self.sentence);
            self.current.clear();
        }
        self.sentence = sentence;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn all_runs(text: &str) -> Vec<(Vec<String>, bool)> {
        let mut out = Vec::new();
        runs(&u(text), |w, s| out.push((w.to_vec(), s)));
        out
    }

    #[test]
    fn context_is_the_last_two_words_with_the_sentence_start() {
        assert_eq!(context(&u(""), true), vec![START]);
        assert!(context(&u(""), false).is_empty());
        assert_eq!(context(&u("Hello "), true), vec![START, "Hello"]);
        assert_eq!(context(&u("I fed the "), true), vec!["fed", "the"]);
        assert!(context(&u("I fed th"), true).is_empty());
        assert_eq!(context(&u("Done. "), true), vec![START]);
        assert_eq!(context(&u("Mr. Smith "), true), vec!["Mr", "Smith"]);
        assert_eq!(context(&u("it’s ok "), true), vec!["it's", "ok"]);
        assert!(context(&u("call 911 "), true).is_empty());
    }

    #[test]
    fn runs_break_at_numbers_and_sentences() {
        let r = all_runs("Hi there. It is 5 pm now");
        assert_eq!(r[0], (vec!["Hi".to_string(), "there".to_string()], true));
        assert_eq!(r[1], (vec!["It".to_string(), "is".to_string()], true));
        assert_eq!(r[2], (vec!["pm".to_string(), "now".to_string()], false));
        assert!(is_word(&u("don't")) && !is_word(&u("'s")) && !is_word(&u(&"a".repeat(25))));
    }
}
