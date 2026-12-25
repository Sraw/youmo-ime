// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The emoji and symbol panels (ime-core's `picker/`): what is recent, which category shows, the emoji search's pinyin.

use crate::shortcut::KeyCommand;

/// The emoji search's pinyin: letters build it; backspace takes a letter, or with none deletes in the field, but not as a
/// repeat of the query's held key. The commands that take away or put back act on the query ([EmojiSearchQuery::command]).
#[derive(Clone, Debug, Default)]
pub struct EmojiSearchQuery {
    typed: String,
    // what the last clear_all took, for one restore
    cleared: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Search again.
    Changed,
    Swallowed,
    /// As with the keyboard.
    Passed,
}

impl EmojiSearchQuery {
    pub fn text(&self) -> &str {
        &self.typed
    }

    /// Nothing typed, nothing to restore.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// With nothing typed, nothing (the field is not the query).
    pub fn clear_all(&mut self) -> Outcome {
        if self.typed.is_empty() {
            return Outcome::Swallowed;
        }
        self.cleared = Some(std::mem::take(&mut self.typed));
        Outcome::Changed
    }

    /// Once, in place of what is typed now.
    pub fn restore(&mut self) -> Outcome {
        let Some(back) = self.cleared.take() else { return Outcome::Swallowed };
        self.typed = back;
        Outcome::Changed
    }

    /// A key's command: 清空, 删除前一个词 (the letters are one word) and 恢复 are the query's; 换行 is
    /// nobody's (a query has no lines, and the field is not what is typed in); any other the field's.
    pub fn command(&mut self, command: KeyCommand) -> Outcome {
        match command {
            KeyCommand::Clear | KeyCommand::DeleteWord => self.clear_all(),
            KeyCommand::Restore => self.restore(),
            KeyCommand::NewLine => Outcome::Swallowed,
            _ => Outcome::Passed,
        }
    }

    pub fn type_letters(&mut self, letters: &str) -> Outcome {
        self.typed.push_str(letters);
        Outcome::Changed
    }

    /// `repeat`: one of a held key's.
    pub fn backspace(&mut self, repeat: bool) -> Outcome {
        match self.typed.pop() {
            Some(_) => Outcome::Changed,
            None if repeat => Outcome::Swallowed,
            None => Outcome::Passed,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PickerRow {
    /// None: the category's header.
    pub text: Option<String>,
    pub category: usize,
}

/// The emoji picker as one list of headed categories; a tab is current while the top row is its category's. The symbol
/// panel shows `only` one, no header.
#[derive(Clone, Debug, Default)]
pub struct PickerSections {
    pub rows: Vec<PickerRow>,
    /// Where each category starts; an empty one where the next one does.
    pub starts: Vec<usize>,
}

impl PickerSections {
    pub fn new(lists: &[Vec<String>], only: Option<usize>) -> Self {
        let mut made = Self::default();
        for (category, list) in lists.iter().enumerate() {
            made.starts.push(made.rows.len());
            if only.is_some_and(|o| o != category) || list.is_empty() {
                continue;
            }
            if only.is_none() {
                made.rows.push(PickerRow { text: None, category });
            }
            made.rows.extend(list.iter().map(|t| PickerRow { text: Some(t.clone()), category }));
        }
        made
    }

    /// The first for an empty list.
    pub fn category_at(&self, position: usize) -> usize {
        self.rows.get(position).map_or(0, |r| r.category)
    }
}

/// 「最近」 of the two panels, each with its time so clearing recent learning clears them too; nothing shown or kept while
/// habits are off. Never words.
#[derive(Clone, Debug)]
pub struct RecentItems {
    limit: usize,
    // oldest first, as the preferences have kept them
    items: Vec<(String, i64)>,
}

impl RecentItems {
    /// Without times (an older build's), all as of time zero: shifted times would clear the wrong items.
    pub fn new(limit: usize, stored: Vec<String>, at: &[i64]) -> Self {
        let timed = at.len() == stored.len();
        let items = stored.into_iter().enumerate().map(|(i, text)| (text, if timed { at[i] } else { 0 })).collect();
        let mut made = Self { limit, items };
        made.drop_oldest();
        made
    }

    /// Each and its time, oldest first.
    pub fn stored(&self) -> &[(String, i64)] {
        &self.items
    }

    /// Newest first; nothing while the habits are off.
    pub fn shown(&self, habits: bool) -> Vec<String> {
        self.items.iter().rev().filter(|_| habits).map(|i| i.0.clone()).collect()
    }

    /// The oldest past the limit gone. Whether anything changed: not while the habits are off.
    pub fn use_item(&mut self, text: &str, at: i64, habits: bool) -> bool {
        if habits {
            self.items.retain(|i| i.0 != text);
            self.items.push((text.into(), at));
            self.drop_oldest();
        }
        habits
    }

    /// `from` 0 forgets all. Whether any went.
    pub fn clear_since(&mut self, from: i64) -> bool {
        let before = self.items.len();
        self.items.retain(|i| i.1 < from);
        self.items.len() < before
    }

    fn drop_oldest(&mut self) {
        self.items.drain(..self.items.len().saturating_sub(self.limit));
    }
}

/// The recently used, the first category.
pub const RECENT: usize = 0;

/// The symbol panel, after Sogou's: categories down the side, one shown at a time, so a symbol stays where it was; a pick
/// returns to the keyboard unless locked. It opens on `first` (the common symbols) with nothing picked or used.
#[derive(Clone, Debug)]
pub struct SymbolPanel {
    categories: usize,
    first: usize,
    selected: usize,
    // a category picked: from then on the panel opens on the one shown last
    picked: bool,
}

impl SymbolPanel {
    /// `categories` counts [RECENT]; `remembered`: the last pick across restarts, None for none (one gone is none too).
    pub fn new(categories: usize, first: usize, remembered: Option<usize>) -> Self {
        let kept = remembered.filter(|r| *r < categories);
        Self { categories, first, selected: kept.unwrap_or(first), picked: kept.is_some() }
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    /// On the category shown last, not the recently used if empty now; till a pick, on the recently used if any, else the
    /// first.
    pub fn open(&mut self, recent_empty: bool) {
        if !self.picked {
            self.selected = RECENT;
        }
        if !self.shows(self.selected, recent_empty) {
            self.selected = self.first;
        }
    }

    /// The recently used only once something was used.
    pub fn shows(&self, category: usize, recent_empty: bool) -> bool {
        category != RECENT || !recent_empty
    }

    /// A reopen is no pick; a category there is not is none.
    pub fn select(&mut self, category: usize) {
        if category < self.categories {
            self.selected = category;
            self.picked = true;
        }
    }
}

/// A symbol's own long press in the symbol panel, committed as shown (not through the punctuation's map), the marks that end
/// a sentence nearest the finger.
pub fn long_press(symbol: &str) -> Option<&'static [&'static str]> {
    LONG_PRESS.iter().find(|l| l.0 == symbol).map(|l| l.1)
}

#[rustfmt::skip]
const LONG_PRESS: [(&str, &[&str]); 27] = [
    ("0", &["∅", "ⁿ", "⁰"]),
    ("1", &["¹", "½", "⅓", "¼", "⅕", "⅙", "⅐", "⅛", "⅑", "⅒"]),
    ("2", &["²", "⅖", "⅔"]),
    ("3", &["³", "⅗", "¾", "⅜"]),
    ("4", &["⁴", "⅘"]),
    ("5", &["⁵", "⅝", "⅚"]),
    ("6", &["⁶"]),
    ("7", &["⁷", "⅞"]),
    ("8", &["⁸"]),
    ("9", &["⁹"]),
    (".", &[",", "?", "!", ":", ";", "_", "%", "$", "^", "&"]),
    (",", &[".", "?", "!", ":", ";", "\"", "'", "(", ")", "~"]),
    ("-", &["—", "–", "·"]),
    ("?", &["¿", "‽"]),
    ("'", &["‘", "’", "‚", "›", "‹"]),
    ("!", &["¡"]),
    ("\"", &["“", "”", "„", "»", "«"]),
    ("/", &["÷"]),
    ("#", &["№"]),
    ("%", &["‰", "℅"]),
    ("^", &["↑", "↓", "←", "→"]),
    ("+", &["±"]),
    ("<", &["≤", "«", "‹", "⟨"]),
    ("=", &["∞", "≠", "≈"]),
    (">", &["≥", "»", "›", "⟩"]),
    ("°", &["′", "″", "‴"]),
    ("$", &["¢", "€", "£", "¥", "₹", "₽", "₺", "₩", "₱", "₿"]),
];
