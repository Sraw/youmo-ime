// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The head of a held candidate's menu and the size of its cards (ime-core's `CardNav` and `CharCardLayout`).

use youmo_engine::reading::CandidateCard;

/// Compact line, char or word card, a word's char card, a plain line, or a title; the lines under it stay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    Title,
    Looked,
    Compact,
    Line,
    Char,
    Word,
    /// The word's character at this row.
    WordChar(usize),
}

/// The screen reader's focus after a change: the new content's first node.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Focus {
    #[default]
    None,
    Card,
    Word,
    Back,
}

/// The [CandidateCard] the menu came with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    Nothing,
    Looked,
    Line,
    Char,
    Word,
}

#[derive(Clone, Copy, Debug)]
pub struct CardNav {
    word: bool,
    head: Head,
    focus: Focus,
    regrows: bool,
}

impl CardNav {
    pub fn new(card: Option<&CandidateCard>) -> Self {
        Self::of(match card {
            None => Shows::Nothing,
            Some(CandidateCard::Looked(_)) => Shows::Looked,
            Some(CandidateCard::Line { .. }) => Shows::Line,
            Some(CandidateCard::Char { .. }) => Shows::Char,
            Some(CandidateCard::Word { .. }) => Shows::Word,
        })
    }

    pub fn of(shows: Shows) -> Self {
        let head = match shows {
            Shows::Nothing => Head::Title,
            Shows::Looked => Head::Looked,
            Shows::Line => Head::Line,
            Shows::Char | Shows::Word => Head::Compact,
        };
        Self { word: shows == Shows::Word, head, focus: Focus::None, regrows: false }
    }

    pub fn head(&self) -> Head {
        self.head
    }

    pub fn focus(&self) -> Focus {
        self.focus
    }

    /// The line opened to a card, a wider window, grown anew; or it changed sides of the candidate (`was_above` None:
    /// side kept). A step within the card keeps it: grown anew it blanked two frames per tap.
    pub fn grows_anew(&self, was_above: Option<bool>, above: bool) -> bool {
        self.regrows || was_above.is_some_and(|was| was != above)
    }

    /// As wide as a card ([width]); else as the lines need.
    pub fn expanded(&self) -> bool {
        matches!(self.head, Head::Looked | Head::Char | Head::Word | Head::WordChar(_))
    }

    pub fn two_columns(&self, landscape: bool, floating: bool, paged: bool) -> bool {
        self.expanded() && two_columns(landscape, floating, paged)
    }

    /// False where there is none to open.
    pub fn open(&mut self) -> bool {
        let (head, focus) = if self.word { (Head::Word, Focus::Word) } else { (Head::Char, Focus::Card) };
        self.step(self.head == Head::Compact, head, focus, true)
    }

    pub fn pick(&mut self, row: usize) -> bool {
        self.step(self.head == Head::Word, Head::WordChar(row), Focus::Back, false)
    }

    pub fn back(&mut self) -> bool {
        self.step(matches!(self.head, Head::WordChar(_)), Head::Word, Focus::Word, false)
    }

    fn step(&mut self, can: bool, head: Head, focus: Focus, regrows: bool) -> bool {
        if can {
            *self = Self { head, focus, regrows, ..*self };
        }
        can
    }
}

/// Of the candidates' text.
pub const CHAR_SCALE: f32 = 3.0;

/// Of the candidates' text.
pub const WORD_SCALE: f32 = 2.0;

/// For a row or button tapped.
pub const MIN_ROW_DP: i32 = 48;

/// Two in landscape, about half the height; not in the `paged` window: by the cursor with room upright, two columns would
/// cover the text.
pub fn two_columns(landscape: bool, floating: bool, paged: bool) -> bool {
    landscape && !floating && !paged
}

/// Fewer in landscape, where the screen is low.
pub fn reading_rows(two_columns: bool) -> usize {
    if two_columns { 3 } else { 4 }
}

/// Two in landscape, where a menu over the docked keyboard has some 190 dp.
pub fn word_rows(two_columns: bool) -> usize {
    if two_columns { 2 } else { 4 }
}

/// Half the screen or `least`; `two_columns` two thirds, else parts and stroke order wrap.
pub fn width(screen: i32, least: i32, two_columns: bool) -> i32 {
    least.max(if two_columns { screen * 2 / 3 } else { screen / 2 })
}
