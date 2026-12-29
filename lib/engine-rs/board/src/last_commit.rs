// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 重复上屏: what last went into a field, to be typed again by a key. In memory only, and forgotten as the keyboard is put
//! away. Nothing of a password, a private field, a terminal or a clip shown as dots is told here as kept.

/// In characters. More is not kept, and what was kept before goes too: repeated, it would be taken for the last.
pub const MAX_CHARS: usize = 10_000;

#[derive(Default)]
pub struct LastCommit {
    text: String,
    /// The talk `text` is of, what it says next to be added to it.
    talk: Option<i32>,
    /// That talk's text went past [MAX_CHARS]: the rest of it is not the last commit.
    over: bool,
}

impl LastCommit {
    /// `text` went in: a word, a sentence, a symbol, a clip or, of the voice talk `talk`, a stretch. `hidden`: a
    /// password's, a private field's, a terminal's, or a clip's shown as dots. Space and Return are no commit to repeat.
    pub fn told(&mut self, text: &str, talk: Option<i32>, hidden: bool) {
        let goes_on = talk.is_some() && talk == self.talk;
        if hidden || text.trim().is_empty() && !goes_on {
            return;
        }
        if !goes_on {
            self.forget();
            self.talk = talk;
        }
        if self.over || self.text.chars().count() + text.chars().count() > MAX_CHARS {
            self.over = true;
            self.text.clear();
            return;
        }
        self.text.push_str(text);
    }

    /// None where the key does nothing: in a password, or while something is typed. Empty: nothing to repeat, to be said.
    /// It goes in as a key's text does, so a pair has the cursor inside.
    pub fn repeat(&self, password: bool, typing: bool) -> Option<&str> {
        (!password && !typing).then_some(&self.text)
    }

    pub fn forget(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(told: &[(&str, Option<i32>, bool)]) -> String {
        let mut last = LastCommit::default();
        for (text, talk, hidden) in told {
            last.told(text, *talk, *hidden);
        }
        last.repeat(false, false).unwrap().into()
    }

    #[test]
    fn the_last_thing_typed_is_repeated_but_not_a_space_or_a_return() {
        assert_eq!(after(&[]), "");
        assert_eq!(after(&[("你好", None, false), ("世界", None, false)]), "世界");
        assert_eq!(after(&[("你好", None, false), ("a", None, false)]), "a", "a letter typed directly");
        assert_eq!(
            after(&[("你好", None, false), (" ", None, false), ("\n", None, false), ("　", None, false)]),
            "你好"
        );
        assert_eq!(after(&[("（）", None, false)]), "（）");
        assert_eq!(after(&[("hello ", None, false)]), "hello ");
    }

    #[test]
    fn what_is_hidden_is_not_kept_and_leaves_what_was() {
        assert_eq!(after(&[("secret", None, true)]), "");
        assert_eq!(after(&[("你好", None, false), ("secret", None, true)]), "你好");
        assert_eq!(
            after(&[("一段", Some(1), false), ("secret", None, true), ("再一段", Some(1), false)]),
            "一段再一段"
        );
    }

    #[test]
    fn a_talk_is_one_and_the_next_talk_another() {
        assert_eq!(after(&[("今天", Some(1), false), ("天气好", Some(1), false)]), "今天天气好");
        assert_eq!(after(&[("on", Some(1), false), (" ", Some(1), false), ("time", Some(1), false)]), "on time");
        assert_eq!(after(&[("今天", Some(1), false), ("明天", Some(2), false)]), "明天");
        assert_eq!(after(&[("今天", Some(1), false), ("，", None, false), ("很好", Some(1), false)]), "很好");
    }

    #[test]
    fn too_long_a_text_is_not_kept_nor_what_was_before_it() {
        let long = "字".repeat(MAX_CHARS + 1);
        assert_eq!(after(&[("你好", None, false), (&long, None, false)]), "");
        assert_eq!(after(&[(&long[3..], None, false)]), &long[3..]);
        assert_eq!(after(&[(&long[3..], Some(1), false), ("完", Some(1), false), ("了", Some(1), false)]), "");
        assert_eq!(after(&[(&long, None, false), ("了", None, false)]), "了");
    }

    #[test]
    fn nothing_in_a_password_nor_while_typing_and_forgotten_once_put_away() {
        let mut last = LastCommit::default();
        assert_eq!((last.repeat(true, false), last.repeat(false, true)), (None, None));
        last.told("你好", None, false);
        assert_eq!((last.repeat(true, false), last.repeat(false, true)), (None, None));
        assert_eq!(last.repeat(false, false), Some("你好"));
        last.forget();
        assert_eq!(last.repeat(false, false), Some(""));
    }
}
