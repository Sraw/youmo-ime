// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::merged::Coded;

/// What one user lexicon shares with a table (`table/SharedWords.kt`): the user's words coded by its rules, the
/// merged dictionaries' longer-code words, and the blocked words.
pub trait SharedWords {
    /// `words`: the user's words under codes starting with [prefix].
    fn words(&self, prefix: &[u16]) -> Vec<Coded>;

    /// `mine`: of [words](Self::words), those under [code] itself that are the user's own.
    fn mine(&self, _code: &[u16]) -> Vec<Coded> {
        Vec::new()
    }

    /// [text]'s place among the words added by hand, the table's own among them.
    fn added_at(&self, _text: &[u16]) -> Option<usize> {
        None
    }

    /// `longer`: the merged dictionaries' words under codes longer than [prefix], lazily; holding nothing of
    /// these words, so a ranking may keep it.
    fn longer<'a>(&self, _prefix: &[u16], _by_length: bool) -> Box<dyn Iterator<Item = Coded> + 'a>
    where
        Self: 'a,
    {
        Box::new(std::iter::empty())
    }

    fn leads_anywhere(&self, prefix: &[u16]) -> bool;

    fn blocked(&self, text: &[u16]) -> bool;

    /// `blockable`: whether a 联想 block may reach [text].
    fn blockable(&self, text: &[u16]) -> bool;

    fn forget(&self, _text: &[u16]) {}
}

/// `SharedWords.NONE`.
pub struct NoShared;

impl SharedWords for NoShared {
    fn words(&self, _prefix: &[u16]) -> Vec<Coded> {
        Vec::new()
    }

    fn leads_anywhere(&self, _prefix: &[u16]) -> bool {
        false
    }

    fn blocked(&self, _text: &[u16]) -> bool {
        false
    }

    fn blockable(&self, _text: &[u16]) -> bool {
        false
    }
}
