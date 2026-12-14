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

// [prev]: the character before text[i], the text given out before it at i = 0
fn separator_at(text: &[u16], i: usize, prev: Option<&u16>) -> bool {
    if among(text[i], JOINERS) { joiner_apart(text[i], prev, text.get(i + 1)) } else { among(text[i], SEPARATORS) }
}

fn joiner_apart(c: u16, prev: Option<&u16>, next: Option<&u16>) -> bool {
    if !among(c, JOINERS) {
        return false;
    }
    let flanked = ascii_word(prev) && ascii_word(next);
    // an address's scheme: https://
    let scheme = c == u16::from(b':') && next == Some(&u16::from(b'/'));
    !flanked && !scheme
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
    // a piece cut right after 1, of 1,000 held the mark back as a gap: it goes in after all
    if let [.., p, j] = before
        && !joiner_apart(*j, Some(p), text.first())
        && among(*j, JOINERS)
    {
        out.push(*j);
        gap = false;
    }
    for (i, &c) in text.iter().enumerate() {
        let prev = if i == 0 { before.last() } else { text.get(i - 1) };
        if is_ws(c) || separator_at(text, i, prev) {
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
        // cut at the mark as a talk typed as it goes is: the next piece puts it back
        assert_eq!(s("我有1,", ""), "我有1");
        assert_eq!(s("000元", "我有1,"), ",000元");
        assert_eq!(s(",000元", "我有1"), ",000元");
        assert_eq!(s("//a.cn", "打开https:"), "://a.cn");
        assert_eq!(s("好的", "我有1,"), " 好的");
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
