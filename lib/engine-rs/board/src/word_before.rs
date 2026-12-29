// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 删除前一个词: how much before the cursor goes. A word as 切词 has it ([crate::clipboard_chunks]): a Chinese one as the
//! pinyin model splits the text, a Latin word or a number whole, a mark or an emoji by itself. Spaces go with the word
//! before them, a line break alone. `user_name` is one word, as the systems' own word delete has it; an address goes by
//! its parts, as there too.

use std::collections::HashMap;

use youmo_engine::text::{Text, is_whitespace};

use crate::clipboard_chunks::{Chunk, chunks, han_runs, is_latin_word_at_ends};
use crate::pieces::cluster_bounds;

/// UTF-16 units read before the cursor: a longer word goes that far.
pub const READ: usize = 256;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WordBefore {
    pub units: usize,
    /// As ⌫'s swipe counts them.
    pub characters: usize,
}

/// The run of 汉字 the model is asked to split; None where the word is no Chinese one.
pub fn asks(before: &[u16]) -> Option<Text> {
    let line = &before[line_start(before)..];
    han_runs(line).into_iter().rfind(|run| trimmed(line).ends_with(run))
}

/// `words`: the model's boundaries of what [asks] gave; with none a 汉字 goes. Nothing before the cursor: nothing.
pub fn word_before(before: &[u16], words: &HashMap<Text, Vec<usize>>) -> WordBefore {
    let bounds = cluster_bounds(before);
    let from = match bounds.iter().rev().nth(1) {
        None => return WordBefore::default(),
        Some(&last) if before[last..].iter().any(|&c| is_break(c)) => last,
        _ => {
            let start = line_start(before);
            // nothing but spaces, or what is not shown, back to the line's start
            start + last_word(&before[start..], &chunks(&before[start..], words))
        }
    };
    WordBefore { units: before.len() - from, characters: bounds.iter().filter(|&&b| b >= from).count() - 1 }
}

// where the last piece begins, or the first of those a `_` ties to it
fn last_word(line: &[u16], pieces: &[Chunk]) -> usize {
    let ties = |a: &Chunk, b: &Chunk| {
        let low = |c: &Chunk| line[c.clone()] == [b'_'.into()];
        let word = |c: &Chunk| low(c) || is_latin_word_at_ends(&line[c.clone()]);
        a.end == b.start && (low(a) || low(b)) && word(a) && word(b)
    };
    let tied = pieces.windows(2).rev().take_while(|p| ties(&p[0], &p[1])).count();
    pieces.iter().rev().nth(tied).map_or(0, |c| c.start)
}

fn is_break(c: u16) -> bool {
    matches!(c, 0x0A | 0x0D | 0x2028 | 0x2029)
}

fn line_start(text: &[u16]) -> usize {
    text.iter().rposition(|&c| is_break(c)).map_or(0, |i| i + 1)
}

fn trimmed(text: &[u16]) -> &[u16] {
    &text[..text.iter().rposition(|&c| !is_whitespace(c)).map_or(0, |i| i + 1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn left(text: &str, words: &[(&str, &[usize])]) -> String {
        let units: Text = text.encode_utf16().collect();
        let words = words.iter().map(|(run, b)| (run.encode_utf16().collect(), b.to_vec())).collect();
        let w = word_before(&units, &words);
        let left = String::from_utf16(&units[..units.len() - w.units]).unwrap();
        let gone = String::from_utf16(&units[units.len() - w.units..]).unwrap();
        assert_eq!(cluster_bounds(&gone.encode_utf16().collect::<Text>()).len() - 1, w.characters, "{text}");
        left
    }

    fn asked(text: &str) -> Option<String> {
        asks(&text.encode_utf16().collect::<Text>()).map(|t| String::from_utf16(&t).unwrap())
    }

    // @Uat("KB-511")
    #[test]
    fn a_chinese_word_goes_as_the_model_has_it_and_a_character_without_one() {
        assert_eq!(asked("今天，天气很好").as_deref(), Some("天气很好"));
        assert_eq!(left("今天，天气很好", &[("天气很好", &[0, 2, 4])]), "今天，天气");
        assert_eq!(left("今天天气", &[]), "今天天");
        // no half of a character of two units
        assert_eq!(left("好𬭚", &[]), "好");
    }

    // @Uat("KB-511")
    #[test]
    fn a_latin_word_a_number_a_mark_and_an_emoji_go_whole() {
        let cases = [
            ("say hello", "say "),
            ("say hello  ", "say "),
            ("I don't", "I "),
            ("共 1,000.50", "共 "),
            ("你好hello", "你好"),
            ("你好，", "你好"),
            ("走吧！！", "走吧！"),
            ("hello.", "hello"),
            ("好👨‍👩‍👧", "好"),
            ("好🇨🇳❤️", "好🇨🇳"),
            ("cafe\u{301}", ""),
            ("a user_name", "a "),
            ("a __init_2__ ", "a "),
            ("你好_", "你好"),
            ("你好_x", "你好"),
            ("me@site.com", "me@"),
            ("me@", "me"),
        ];
        for (text, wants) in cases {
            assert_eq!(left(text, &[]), wants, "{text}");
            assert!(asked(text).is_none_or(|run| text.trim_end().ends_with(&run)), "{text}");
        }
        assert_eq!(asked("你好hello"), None);
    }

    // @Uat("KB-511")
    #[test]
    fn a_line_break_goes_alone_and_the_start_of_the_field_gives_nothing() {
        assert_eq!(left("", &[]), "");
        assert_eq!(left("你好\n", &[]), "你好");
        assert_eq!(left("你好\r\n", &[]), "你好");
        assert_eq!(left("你好\n\n", &[]), "你好\n");
        assert_eq!(left("你好\n  ", &[]), "你好\n");
        assert_eq!(left("   ", &[]), "");
    }
}
