// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the engine's door hands the platform (`engine/runtime`): so far the user dictionary page's words.

use crate::text::Text;

/// What a word is to the user's lists (`UserWord.Kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UserWordKind {
    /// Added by hand in the settings.
    Added,
    /// Formed by the user from pieces while typing.
    Learned,
    /// Never offered.
    Blocked,
}

/// A word of the user dictionary page (`UserWord`).
#[derive(Clone, Debug)]
pub struct UserWord {
    pub text: Text,
    pub pinyin: Text,
    pub kind: UserWordKind,
    pub count: f32,
    pub never_corrected: bool,
    /// Local days since the epoch; [UserWord::NEVER] if unknown.
    pub last_used: i32,
    /// Typing days since last use, [UserWord::NEVER] if unknown: what 「很久没用」 counts.
    pub idle: i32,
    /// Larger is later: the page's 「最近学到」 order.
    pub order: i64,
    /// An added word voice puts in wherever it reads alike, the word model not asked (「以后总是换」).
    pub voice_always: bool,
    /// A word a table remembered: that input method, [pinyin](Self::pinyin) its code there; empty for pinyin's.
    pub table: Text,
}

impl UserWord {
    pub const NEVER: i32 = i32::MIN;

    pub fn new(text: Text, pinyin: Text, kind: UserWordKind) -> Self {
        UserWord {
            text,
            pinyin,
            kind,
            count: 0.0,
            never_corrected: false,
            last_used: Self::NEVER,
            idle: Self::NEVER,
            order: 0,
            voice_always: false,
            table: Text::new(),
        }
    }

    // a data class's equality compares a Float by Float.compare: NaNs equal, 0.0 and -0.0 not
    fn count_bits(&self) -> u32 {
        if self.count.is_nan() { f32::NAN.to_bits() } else { self.count.to_bits() }
    }
}

impl PartialEq for UserWord {
    fn eq(&self, o: &Self) -> bool {
        self.text == o.text
            && self.pinyin == o.pinyin
            && self.kind == o.kind
            && self.count_bits() == o.count_bits()
            && self.never_corrected == o.never_corrected
            && self.last_used == o.last_used
            && self.idle == o.idle
            && self.order == o.order
            && self.voice_always == o.voice_always
            && self.table == o.table
    }
}

impl Eq for UserWord {}

impl std::hash::Hash for UserWord {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.text.hash(state);
        self.pinyin.hash(state);
        self.order.hash(state);
    }
}
