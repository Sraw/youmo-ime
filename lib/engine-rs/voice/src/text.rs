// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A recognizer's raw text made typeable (`VoiceText`): no spaces in Chinese, an abbreviation in one piece, a cough or
//! a breath taken for speech typed as nothing. Kotlin's regexes, matched by hand with Java's character classes.

use crate::jtext::{
    Text, among, code_point_at, code_point_before, equals_ignore_case, is_han_script, is_latin_script, is_regex_space,
    trim,
};
use crate::marks::{self, restored};

// a cough or a breath taken for speech comes back as one of these
const FILLERS: &str = "嗯呃额啊唔哦噢欸诶呀";
const COUGHS: &str = "咳哼";
// longer is speech, keeping the per-word check small
const LONGEST_SOUND: usize = 64;
const CJK_MARKS: &str = "，。！？、：；“”‘’（）《》…—";

fn is_pause(c: u16) -> bool {
    among(c, marks::PAUSES) || is_regex_space(c)
}

fn is_filler(c: u16) -> bool {
    among(c, FILLERS) || is_pause(c)
}

// Regex's `.`: not a line terminator
fn is_dot(c: u16) -> bool {
    !matches!(c, 0x0A | 0x0D | 0x85 | 0x2028 | 0x2029)
}

fn filler(text: &[u16]) -> bool {
    !text.is_empty() && text.iter().all(|&c| is_filler(c))
}

// two or more 咳/哼 so a dictated 哼。 still types; the look-ahead's `.` stops at a line's end
fn cough(text: &[u16]) -> bool {
    if text.is_empty() || !text.iter().all(|&c| among(c, COUGHS) || is_filler(c)) {
        return false;
    }
    text.iter().take_while(|&&c| is_dot(c)).filter(|&&c| among(c, COUGHS)).count() >= 2
}

// `h+u+h+|h+m+|u+h+|u+m+|m+h*m+|a+h+`, case ignored
fn latin_sound(word: &[u16]) -> bool {
    let mut runs: Vec<(u8, usize)> = Vec::new();
    for &c in word {
        let Some(l) = b"huma".iter().copied().find(|&l| equals_ignore_case(c, u16::from(l))) else {
            return false;
        };
        match runs.last_mut() {
            Some((last, n)) if *last == l => *n += 1,
            _ => runs.push((l, 1)),
        }
    }
    let shape: Vec<u8> = runs.iter().map(|r| r.0).collect();
    match shape.as_slice() {
        b"huh" | b"hm" | b"uh" | b"um" | b"mhm" | b"ah" => true,
        b"m" => runs[0].1 >= 2,
        _ => false,
    }
}

fn is_sounds(word: &[u16]) -> bool {
    if word.len() > LONGEST_SOUND {
        return false;
    }
    let mut ends = vec![false; word.len() + 1];
    ends[0] = true;
    for to in 1..=word.len() {
        ends[to] = (0..to).any(|from| ends[from] && latin_sound(&word[from..to]));
    }
    ends[word.len()]
}

fn is_latin_sound(text: &[u16]) -> bool {
    if is_pause(text[0]) {
        return false;
    }
    let words: Vec<&[u16]> = text.split(|&c| is_pause(c)).filter(|w| !w.is_empty()).collect();
    !words.is_empty() && words.iter().all(|w| is_sounds(w))
}

fn is_cjk(c: u32) -> bool {
    is_han_script(c) || (c < 0x10000 && among(c as u16, CJK_MARKS))
}

// X-ASR spaces Chinese as it does English: "对啊， 大家觉得 AI 有一天"
fn without_space_by_cjk(text: &[u16]) -> Text {
    let mut out = Text::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if !is_regex_space(text[i]) {
            out.push(text[i]);
            i += 1;
            continue;
        }
        let mut j = i;
        while j < text.len() && is_regex_space(text[j]) {
            j += 1;
        }
        let before = code_point_before(text, i).is_some_and(is_cjk);
        let after = j < text.len() && is_cjk(code_point_at(text, j).0);
        if !(before || after) {
            out.extend_from_slice(&text[i..j]);
        }
        i = j;
    }
    out
}

// the Latin letters, digits and _ \b counts as a word's: "éA B" and "x_A B" are not spelled
fn is_latin_word(c: u32) -> bool {
    is_latin_script(c) || (0x30..=0x39).contains(&c) || c == 0x5F
}

fn is_upper_ascii(c: u16) -> bool {
    (0x41..=0x5A).contains(&c)
}

// and spells abbreviations out ("C E P"); not \b: Java's counts 了 as a word char, so 订了C had no boundary
fn joined_spelling(text: &[u16]) -> Text {
    let mut out = Text::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if is_upper_ascii(text[i]) && !code_point_before(text, i).is_some_and(is_latin_word) {
            let mut end = i + 1;
            while end + 1 < text.len()
                && text[end] == 0x20
                && is_upper_ascii(text[end + 1])
                && !(end + 2 < text.len() && is_latin_word(code_point_at(text, end + 2).0))
            {
                end += 2;
            }
            if end > i + 1 {
                out.extend(text[i..end].iter().filter(|&&c| c != 0x20));
                i = end;
                continue;
            }
        }
        out.push(text[i]);
        i += 1;
    }
    out
}

/// No spaces in Chinese, an abbreviation in one piece; none for punctuation or a filler sound alone ("嗯。", "Huh,").
pub fn clean(raw: &[u16]) -> Option<Text> {
    let restored = restored(raw);
    let text = trim(&restored);
    if text.is_empty() || filler(text) || cough(text) || is_latin_sound(text) {
        return None;
    }
    Some(joined_spelling(&without_space_by_cjk(text)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jtext::{lossy, u16s};

    fn c(s: &str) -> Option<String> {
        clean(&u16s(s)).map(|t| lossy(&t))
    }

    #[test]
    fn cleans_as_kotlin_does() {
        assert_eq!(c("嗯。"), None);
        assert_eq!(c("Huh,"), None);
        assert_eq!(c("mmmm… okay"), Some("mmmm…okay".into()));
        assert_eq!(c("咳咳。"), None);
        assert_eq!(c("哼。"), Some("哼。".into()));
        assert_eq!(c("对啊， 大家觉得 AI 有一天"), Some("对啊，大家觉得AI有一天".into()));
        assert_eq!(c("C E P 是"), Some("CEP是".into()));
        assert_eq!(c("éA B"), Some("éA B".into()));
        assert_eq!(c("订了C E"), Some("订了CE".into()));
        assert_eq!(c("Uh-huh"), Some("Uh-huh".into()));
    }
}
