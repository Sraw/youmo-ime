// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 语音输入 → 标点换成空格: the marks between what is said become one space; quotes and brackets stay.

use crate::jtext::{Text, among, is_ws, letter_or_digit};

// always a separator, wherever it is
const SEPARATORS: &str = "，。、；：？！…‥．,;?!";
// ASCII marks inside a number, an address or an abbreviation (3.5, 10:30, 1,000, example.com) when flanked so
const JOINERS: &str = ".,:";

fn ascii_word(c: Option<&u16>) -> bool {
    c.is_some_and(|&c| c < 0x80 && letter_or_digit(c))
}

// a mark before these goes with no space: 「好的。”」 is 「好的”」
const CLOSING: &str = "”’」』）》〉】)]";

fn separator_at(text: &[u16], i: usize) -> bool {
    let c = text[i];
    if among(c, JOINERS) {
        let flanked = i > 0 && ascii_word(text.get(i - 1)) && ascii_word(text.get(i + 1));
        // an address's scheme: https://
        let scheme = c == u16::from(b':') && text.get(i + 1) == Some(&u16::from(b'/'));
        return !flanked && !scheme;
    }
    among(c, SEPARATORS)
}

/// Whether [c] ends a piece apart from the next: a separator or a space, given out as the next piece's leading space.
pub fn ends_apart(c: u16) -> bool {
    is_ws(c) || among(c, SEPARATORS) || among(c, JOINERS)
}

/// [text] with each run of separators and spaces one space, none at its end: a talk typed as it goes holds a piece's
/// last space back till the next piece goes in, so a cancel or a dropped filler leaves none. [before]: the heard text
/// already given out, unspaced; one ending apart starts [text] with the space it held back.
pub fn spaced(text: &[u16], before: &[u16]) -> Text {
    let mut out = Text::with_capacity(text.len() + 1);
    let mut gap = before.last().is_some_and(|&c| ends_apart(c));
    for (i, &c) in text.iter().enumerate() {
        if is_ws(c) || separator_at(text, i) {
            gap = true;
            continue;
        }
        if gap && !among(c, CLOSING) && (!out.is_empty() || !before.is_empty()) {
            out.push(u16::from(b' '));
        }
        gap = false;
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jtext::{lossy, u16s};

    fn s(text: &str, before: &str) -> String {
        lossy(&spaced(&u16s(text), &u16s(before)))
    }

    #[test]
    fn separators_become_one_space() {
        assert_eq!(s("今天天气很好，我们去公园吧。", ""), "今天天气很好 我们去公园吧");
        assert_eq!(s("好吗？好！", ""), "好吗 好");
        assert_eq!(s("苹果、香蕉；还有：梨……", ""), "苹果 香蕉 还有 梨");
        // runs, and spaces beside them, one space
        assert_eq!(s("好，。 走", ""), "好 走");
        assert_eq!(s("Hello, world. OK?", ""), "Hello world OK");
    }

    #[test]
    fn quotes_brackets_numbers_and_addresses_stay() {
        assert_eq!(s("他说“好的。”（见上。）《书》，好", ""), "他说“好的”（见上）《书》 好");
        assert_eq!(s("3.5公斤，10:30到，1,000元", ""), "3.5公斤 10:30到 1,000元");
        assert_eq!(s("发到example.com。", ""), "发到example.com");
        assert_eq!(s("打开https://a.cn/x", ""), "打开https://a.cn/x");
        assert_eq!(s("50%的人～", ""), "50%的人～");
    }

    #[test]
    fn the_space_a_piece_held_back_starts_the_next() {
        assert_eq!(s("世界", "你好，"), " 世界");
        assert_eq!(s("世界", "你好"), "世界");
        assert_eq!(s("，世界", "你好"), " 世界");
        assert_eq!(s("，世界", ""), "世界");
        assert_eq!(s("”然后", "好的。"), "”然后");
        assert_eq!(s("。", "好"), "");
    }

    #[test]
    fn what_ends_apart() {
        assert!(ends_apart(u16s("，")[0]) && ends_apart(u16::from(b' ')) && ends_apart(u16::from(b'.')));
        assert!(!ends_apart(u16s("好")[0]) && !ends_apart(u16s("”")[0]));
    }
}
