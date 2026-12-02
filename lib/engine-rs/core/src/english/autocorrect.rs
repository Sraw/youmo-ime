// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::chars::{equals_ignore_case, is_upper, lowercase};
use super::data::{EnglishData, key};
use super::decoder::Suggestion;
use crate::data::NO_WORD;
use std::collections::HashMap;

/// `EnglishSession.MAX_CORRECTION`: the slip space corrects by default.
pub const MAX_CORRECTION: f32 = 3.0;
/// `EnglishSession.MIN_CORRECTED`: fewer keys are never corrected for a slip.
pub const MIN_CORRECTED: usize = 2;
/// `EnglishSession.NAME_CORRECTION`: the slip a name is corrected for.
pub const NAME_CORRECTION: f32 = 1.0;
/// `EnglishSession.KNOWN_MARGIN`: how much likelier a word must be than a known word typed.
pub const KNOWN_MARGIN: f32 = 2.0;

const APOSTROPHE: u16 = b'\'' as u16;

/// Which word space puts in place of the one typed (`Autocorrect`): a slip within [max_correction] or a known
/// misspelling.
pub struct Autocorrect<'m> {
    max_correction: f32,
    misspellings: &'m HashMap<String, String>,
}

// `substringAfterLast('\'')`, the whole text where there is none
fn after_apostrophe(text: &[u16]) -> &[u16] {
    text.iter().rposition(|&c| c == APOSTROPHE).map_or(text, |i| &text[i + 1..])
}

impl<'m> Autocorrect<'m> {
    pub fn new(max_correction: f32, misspellings: &'m HashMap<String, String>) -> Self {
        Autocorrect { max_correction, misspellings }
    }

    /// `of`: what [typed] was meant to be. With no word typed, the likeliest respelling (dont as don't) else a
    /// slip within the limit (teh as the); a typed word only if [KNOWN_MARGIN] likelier, never by case or a longer
    /// word. A typed apostrophe is never removed; None for keys likelier a word's start.
    pub fn of(
        &self,
        data: &EnglishData,
        typed: &[u16],
        keys: &[u16],
        found: &[Suggestion],
        context: i64,
        name: bool,
    ) -> Option<String> {
        if let Some(meant) = self.misspellings.get(&String::from_utf16_lossy(&lowercase(typed))) {
            return Some(meant.clone());
        }
        let id = match data.id(typed) {
            NO_WORD => data.id(&lowercase(typed)),
            id => id,
        };
        let own = (id != NO_WORD).then(|| data.model.score_after_context(context, id));
        let allowed = |s: &Suggestion| allowed_for(data, typed, id, own.is_some(), s);
        let written = found.iter().find(|s| !s.completes && key(&data.word_utf16(s.word)) == keys && allowed(s));
        let slip = self.slip_of(data, keys, found, name, &allowed);
        let best = if own.is_none() { written.or(slip) } else { slip.or(written) }?;
        if starts_instead(data, best, keys, own.is_some()) {
            return None;
        }
        if own.is_some_and(|own| best.score() - own < KNOWN_MARGIN) {
            return None;
        }
        Some(data.word(best.word))
    }

    fn slip_of<'f>(
        &self,
        data: &EnglishData,
        keys: &[u16],
        found: &'f [Suggestion],
        name: bool,
        allowed: &impl Fn(&Suggestion) -> bool,
    ) -> Option<&'f Suggestion> {
        if keys.len() < MIN_CORRECTED {
            return None;
        }
        let most = if name { NAME_CORRECTION } else { self.max_correction };
        found.iter().find(|s| s.cost <= most && allowed(s) && (!name || is_upper(data.word_utf16(s.word)[0])))
    }
}

// candidates for [typed]: not itself, its apostrophe kept, and a known word only differing in case is out
fn allowed_for(data: &EnglishData, typed: &[u16], id: i32, known: bool, s: &Suggestion) -> bool {
    let text = data.word_utf16(s.word);
    let kept = !typed.contains(&APOSTROPHE)
        || text.contains(&APOSTROPHE) && lowercase(after_apostrophe(&text)) == lowercase(after_apostrophe(typed));
    s.word != id && kept && !(known && equals_ignore_case(&text, typed))
}

// typed so far, not wrong: a likelier word start beats a slip (hel for hello); a letter short with a slip too is
// still wrong (softwae)
fn starts_instead(data: &EnglishData, best: &Suggestion, keys: &[u16], known: bool) -> bool {
    if !best.completes || known {
        return best.completes;
    }
    best.cost == 0.0 || key(&data.word_utf16(best.word)).len() > keys.len() + 1
}
