// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::merged::Coded;
use crate::text::Text;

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

    /// [words](Self::words) and [longer](Self::longer) by code length, which may put off reading some of the words: those
    /// of a length go before the merged dictionaries' of it either way.
    fn by_length<'a>(&self, prefix: &[u16]) -> (Vec<Coded>, Box<dyn Iterator<Item = Coded> + 'a>)
    where
        Self: 'a,
    {
        (self.words(prefix), self.longer(prefix, true))
    }

    /// Differs once the merged dictionaries are others: loaded, or let go.
    fn held(&self) -> usize {
        0
    }

    fn leads_anywhere(&self, prefix: &[u16]) -> bool;

    /// [leads_anywhere](Self::leads_anywhere) of each of [prefixes], the user's words asked for once for them all: a key of
    /// several letters has hundreds.
    fn each_leads(&self, prefixes: &[Text]) -> Vec<bool> {
        prefixes.iter().map(|p| self.leads_anywhere(p)).collect()
    }

    /// The words under each of [codes] itself, asked for once too.
    fn under(&self, codes: &[Text]) -> Vec<Coded> {
        codes.iter().flat_map(|c| self.words(c).into_iter().filter(move |w| w.0 == *c)).collect()
    }

    /// [mine](Self::mine) of each of [codes], asked for once too.
    fn mine_under(&self, codes: &[Text]) -> Vec<Coded> {
        codes.iter().flat_map(|c| self.mine(c)).collect()
    }

    /// The words under codes longer than each of [prefixes], the shortest first in each, lazily; holding nothing of these
    /// words, as [longer](Self::longer).
    fn going_on<'a>(&self, prefixes: &[Text]) -> Vec<Box<dyn Iterator<Item = Coded> + 'a>>
    where
        Self: 'a,
    {
        prefixes.iter().flat_map(|p| [longer_first(self.words(p), p.len()), self.longer(p, true)]).collect()
    }

    fn blocked(&self, text: &[u16]) -> bool;

    /// `blockable`: whether a 联想 block may reach [text].
    fn blockable(&self, text: &[u16]) -> bool;
}

/// [words] under codes past [length] keys, the shortest first.
pub fn longer_first<'a>(mut words: Vec<Coded>, length: usize) -> Box<dyn Iterator<Item = Coded> + 'a> {
    words.retain(|w| w.0.len() > length);
    words.sort_by_key(|w| w.0.len());
    Box::new(words.into_iter())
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
