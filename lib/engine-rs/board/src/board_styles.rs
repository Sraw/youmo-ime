// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 每个键盘单独设置: a letter board's own 普通 or 分体 over 竖屏 or 横屏键盘样式, one text setting (`board_styles`): a line a
//! board and shape, `landscape SPLIT nine`; no line follows the general style. A board goes by its layout's id, the
//! app's or a user's.

use std::collections::BTreeMap;

use crate::im_keyboards::Layout;
use crate::keyboard_style::{KeyboardStyle, StyleState};

pub const KEY: &str = "board_styles";

/// The app's letter boards, in the page's order.
pub const BOARDS: [&str; 8] = ["qwerty", "nine", "k14", "k18", "luan17", "stroke", "zhuyin", "zhuyin-nine"];

const SHAPES: [&str; 2] = ["portrait", "landscape"];
const STYLES: [(&str, bool); 2] = [("NORMAL", false), ("SPLIT", true)];

impl Layout {
    /// The board it is drawn with, one of [BOARDS]; a user's drawn in its place goes by its own id.
    pub fn board(self) -> &'static str {
        match self {
            Self::Text => "qwerty",
            Self::PinyinNine | Self::ShuangpinNine | Self::EnglishNine | Self::TableNine => "nine",
            Self::Pinyin14 | Self::Shuangpin14 | Self::Table14 => "k14",
            Self::Pinyin18 | Self::Shuangpin18 | Self::Table18 => "k18",
            Self::Shuangpin17 => "luan17",
            Self::Stroke => "stroke",
            Self::ZhuyinFull => "zhuyin",
            Self::ZhuyinNine => "zhuyin-nine",
        }
    }
}

/// Whether each board splits, by shape (landscape) and layout id; a line not understood is dropped.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BoardStyles(BTreeMap<(bool, String), bool>);

impl BoardStyles {
    pub fn read(stored: &str) -> Self {
        Self(stored.lines().filter_map(line).collect())
    }

    pub fn write(&self) -> String {
        let line = |((landscape, board), split): (&(bool, String), &bool)| {
            format!("{} {} {board}", SHAPES[usize::from(*landscape)], STYLES[usize::from(*split)].0)
        };
        self.0.iter().map(line).collect::<Vec<_>>().join("\n")
    }

    /// The app's boards' and those of `users`' ids, a line each: a layout deleted keeps its line, for when it is
    /// imported again, but nothing of it is drawn.
    #[must_use]
    pub fn only(mut self, users: &str) -> Self {
        self.0.retain(|(_, board), _| BOARDS.contains(&board.as_str()) || users.lines().any(|u| u == board));
        self
    }

    /// None: follows the general style.
    pub fn own(&self, landscape: bool, board: &str) -> Option<bool> {
        self.0.get(&(landscape, board.to_string())).copied()
    }

    pub fn set(&mut self, landscape: bool, board: &str, own: Option<bool>) {
        let key = (landscape, board.to_string());
        match own {
            Some(split) => self.0.insert(key, split),
            None => self.0.remove(&key),
        };
    }

    pub fn any_splits(&self) -> bool {
        self.0.values().any(|&s| s)
    }

    /// Whether `board` splits under `general`: floating and one-handed hold for every board.
    pub fn splits(&self, general: StyleState, landscape: bool, board: &str) -> bool {
        match general.style() {
            KeyboardStyle::Floating | KeyboardStyle::OneHanded => false,
            KeyboardStyle::Normal | KeyboardStyle::Split => {
                self.own(landscape, board).unwrap_or(general.style() == KeyboardStyle::Split)
            }
        }
    }

    /// What a keyboard was made with: another answer, and a board made splits otherwise.
    pub fn made_with(&self, general: StyleState, landscape: bool) -> String {
        if matches!(general.style(), KeyboardStyle::Floating | KeyboardStyle::OneHanded) {
            return String::new();
        }
        let split = general.style() == KeyboardStyle::Split;
        let mut other = self.clone();
        other.0.retain(|(l, _), s| *l == landscape && *s != split);
        if split { format!("SPLIT\n{}", other.write()) } else { other.write() }
    }
}

fn line(text: &str) -> Option<((bool, String), bool)> {
    let mut parts = text.splitn(3, ' ');
    let shape = parts.next()?;
    let landscape = SHAPES.iter().position(|s| *s == shape)? == 1;
    let style = parts.next()?;
    let split = STYLES.iter().find(|(n, _)| *n == style)?.1;
    let board = parts.next().filter(|b| !b.is_empty())?;
    Some(((landscape, board.to_string()), split))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn general(style: &str) -> StyleState {
        StyleState::stored(style, "", false)
    }

    #[test]
    fn a_board_of_its_own_style_and_the_rest_follow() {
        let s = BoardStyles::read("landscape SPLIT nine\nlandscape NORMAL k14");
        assert!(s.splits(general("NORMAL"), true, "nine"));
        assert!(!s.splits(general("NORMAL"), true, "qwerty"), "the 26 keys stay full");
        assert!(!s.splits(general("NORMAL"), false, "nine"), "竖屏 is its own");
        assert!(!s.splits(general("SPLIT"), true, "k14"));
        assert!(s.splits(general("SPLIT"), true, "k18"));
    }

    #[test]
    fn a_users_layout_never_takes_its_bases() {
        let s = BoardStyles::read("landscape SPLIT nine\nlandscape NORMAL my nine");
        assert!(!s.splits(general("SPLIT"), true, "my nine"));
        assert!(!s.splits(general("NORMAL"), true, "other"), "one that follows, though the nine keys split");
    }

    #[test]
    fn floating_and_one_handed_hold_for_every_board() {
        let s = BoardStyles::read("landscape SPLIT nine");
        for style in ["FLOATING", "ONE_HANDED"] {
            assert!(!s.splits(general(style), true, "nine"));
        }
        assert!(s.splits(general("ONE_HANDED").one_handed_off(), true, "nine"), "its own again");
    }

    #[test]
    fn nothing_stored_is_the_general_style() {
        let s = BoardStyles::read("");
        for b in BOARDS {
            assert!(s.splits(general("SPLIT"), true, b) && !s.splits(general("NORMAL"), true, b));
        }
    }

    #[test]
    fn what_is_stored_reads_back() {
        let mut s = BoardStyles::read("sideways SPLIT nine\nlandscape NEXT nine\nlandscape SPLIT\nportrait NORMAL a b");
        assert_eq!("portrait NORMAL a b", s.write());
        s.set(true, "nine", Some(true));
        assert_eq!(s, BoardStyles::read(&s.write()));
        s.set(true, "nine", None);
        s.set(false, "a b", None);
        assert_eq!("", s.write(), "all following: as never set");
    }

    #[test]
    fn a_layout_gone_counts_for_nothing() {
        let s = BoardStyles::read("landscape SPLIT gone\nlandscape SPLIT nine\nportrait NORMAL a b");
        assert_eq!("portrait NORMAL a b\nlandscape SPLIT nine", s.clone().only("a b\nother").write());
        assert!(!BoardStyles::read("landscape SPLIT gone").only("a b").any_splits());
    }

    #[test]
    fn a_keyboard_is_made_anew_only_where_a_board_changes() {
        let none = BoardStyles::default();
        assert_eq!(none.made_with(general("NORMAL"), true), none.made_with(general("ONE_HANDED"), true));
        assert_ne!(none.made_with(general("NORMAL"), true), none.made_with(general("SPLIT"), true));
        let own = BoardStyles::read("landscape SPLIT qwerty");
        assert_ne!(own.made_with(general("NORMAL"), true), own.made_with(general("ONE_HANDED"), true));
        assert_eq!(own.made_with(general("NORMAL"), false), none.made_with(general("NORMAL"), false));
        assert_eq!(own.made_with(general("SPLIT"), true), none.made_with(general("SPLIT"), true));
    }

    #[test]
    fn every_layout_has_a_board_of_the_page() {
        assert!(Layout::ALL.iter().all(|l| BOARDS.contains(&l.board())));
        assert_eq!("nine", Layout::EnglishNine.board());
    }
}
