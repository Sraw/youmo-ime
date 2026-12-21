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
    use crate::table::session_tests::agree;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    // each run's words, ^ before one that starts a sentence
    fn all_runs(text: &str) -> Vec<String> {
        let mut out = Vec::new();
        runs(&u(text), |w, s| out.push(format!("{}{}", if s { "^" } else { "" }, w.join(" "))));
        out
    }

    // contract: the rows of EnglishTextTest (lib/ime-dict-tool), whose copy of this split counts the model's data
    #[test]
    fn text_is_read_as_runs_of_words() {
        let long = format!("a {} b", "x".repeat(MAX_WORD + 1));
        let rows: [(&str, &str, &[&str]); 11] = [
            (
                "sentences are runs that start one",
                "Hello there. How are you?\nFine",
                &["^Hello there", "^How are you", "^Fine"],
            ),
            (
                "any Unicode space separates words, U+2028 and U+2029 break lines as \\n does",
                "Hi\u{A0}there.\u{2003}Fine\u{2028}Ok\u{2029}Yes",
                &["^Hi there", "^Fine", "^Ok", "^Yes"],
            ),
            ("a vertical tab and a form feed break lines too", "Hi\u{B}Yes\u{C}Ok", &["^Hi", "^Yes", "^Ok"]),
            (
                "commas, quotes and dashes keep a run going",
                "Well, I said \"yes\" - and (no)",
                &["^Well I said yes and no"],
            ),
            (
                "an apostrophe between letters, curly or not, is the word's; quotes round a word are not",
                "I don’t know 'it's' John's",
                &["^I don't know it's John's"],
            ),
            (
                "a number, a symbol or a letter past ASCII breaks the run, starting no sentence",
                "I have 3 cats and & dogs café is here",
                &["^I have", "cats and", "dogs", "is here"],
            ),
            (
                "an abbreviation or an initial ends no sentence",
                "Mr. Smith met J. Doe. Then",
                &["^Mr Smith met J Doe", "^Then"],
            ),
            (
                "no, etc. and I end one",
                "I said no. Then so do I. Pens etc. Last",
                &["^I said no", "^Then so do I", "^Pens etc", "^Last"],
            ),
            ("the No. of a number too: what follows the number starts none", "No. 5 is here", &["^No", "is here"]),
            ("a full stop inside a word spoils it", "see example.com for more", &["^see", "for more"]),
            ("a word too long is none", &long, &["^a", "b"]),
        ];
        agree(
            rows.map(|(why, text, expected)| (why, all_runs(text), expected.iter().map(|r| r.to_string()).collect())),
        );
    }

    #[test]
    fn context_is_the_last_two_words_with_the_sentence_start() {
        let rows: [(&str, &str, bool, &[&str]); 23] = [
            ("an empty field starts a sentence", "", true, &[START]),
            ("nothing read, but not known to be the field's start", "", false, &[]),
            ("the field's first word starts one", "Hello ", true, &[START, "Hello"]),
            ("cut off before it, a word may be inside one", "Hello ", false, &["Hello"]),
            ("a full stop ends a sentence wherever the text was cut", "hello. ", false, &[START]),
            ("two words are enough, the sentence's start further back", "Hi. How are you ", true, &["are", "you"]),
            ("the last two, not the first", "I fed the ", true, &["fed", "the"]),
            ("a word being typed has no context read before it", "I fed th", true, &[]),
            ("nor has the field's first word being typed", "Hello", true, &[]),
            ("after a full stop and a space a sentence starts", "Done. ", true, &[START]),
            ("a no-break space after the full stop is a space", "Hi.\u{A0}", true, &[START]),
            ("I is no initial: its full stop ends the sentence", "So do I. ", true, &[START]),
            ("an abbreviation's full stop does not", "Mr. Smith ", true, &["Mr", "Smith"]),
            ("the curly apostrophe is read as the straight one", "it’s ok ", true, &["it's", "ok"]),
            ("a number is no word and hides those before it", "call 911 ", true, &[]),
            ("only what follows the number counts, a comma ending nothing", "I have 3 you, ", true, &["you"]),
            ("right after a number there is none", "I have 3 ", true, &[]),
            ("an initial at the end goes on", "J. ", false, &["J"]),
            ("with a no-break space after it too", "J.\u{A0}", false, &["J"]),
            ("an abbreviation at the end goes on", "Mr. ", false, &["Mr"]),
            ("a word being typed right after a sentence", "Hi. Hello", false, &[]),
            ("several spaces are one", "c   ", false, &["c"]),
            ("a no-break space ends a word", "c\u{A0}", false, &["c"]),
        ];
        agree(rows.map(|(why, before, start, expected)| {
            (why, context(&u(before), start), expected.iter().map(|w| w.to_string()).collect())
        }));
        let ends = [
            ("a full stop with no space yet", "Hi."),
            ("an ellipsis", "Wait… "),
            ("a question mark", "Why? "),
            ("a line break", "Hi\n"),
            ("a Windows line break among spaces", "Hi \r\n "),
            ("a full stop and an em space", "Hi.\u{2003}"),
            ("U+2028, a line separator", "Hi\u{2028}"),
            ("U+2029, a paragraph separator", "Hi\u{2029} "),
            ("U+0085, a next line", "Hi\u{85}"),
            ("a vertical tab", "Hi\u{B}"),
            ("a form feed", "Hi\u{C}"),
        ];
        agree(ends.map(|(why, before)| (why, context(&u(before), false), vec![START.to_string()])));
    }

    // only the end is looked at: where it is cut, no sentence is known to start
    #[test]
    fn a_long_text_is_read_from_its_end() {
        assert_eq!(context(&u(&"word ".repeat(CONTEXT_CHARS)), true), ["word", "word"]);
        let cut = format!("{}x 3 word ", "word ".repeat(CONTEXT_CHARS / 5 - 1));
        assert_eq!(context(&u(&cut), true), ["word"]);
    }

    #[test]
    fn a_word_is_letters_with_an_apostrophe_or_hyphen_among_them() {
        assert!(is_word(&u("don't")) && !is_word(&u("'s")) && !is_word(&u(&"a".repeat(MAX_WORD + 1))));
    }
}
