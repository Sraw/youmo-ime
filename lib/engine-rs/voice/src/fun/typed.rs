// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the enhanced voice types and shows (`FunClean`, `FunTyped`): blocked phrases written another way or taken
//! out, also across a seam's mark; a closing block's text with the end held before it, up to its last clause if it
//! holds its own end in turn, and the live text, each told only when it changed.

use super::config::FunConfig;
use super::talk::{FunOut, FunWords};
use crate::blocking::{self, Fix};
use crate::jtext::{Text, among, ends_with, is_ws, letter_or_digit, trim_end_by};
use crate::live;
use crate::marks::{self, SEAM, unseamed};
use crate::quiet::VoiceQuiet;

const CLEAN_TRIES: usize = 3;

fn ascii_word(c: u16) -> bool {
    c < 0x80 && letter_or_digit(c)
}

/// A downgrade: the polish marks the pause as it reads it, Fun-ASR took the block's end for a sentence's. Not between
/// two English words or numbers, which the 。 alone keeps apart (100。200).
pub fn joined_at_seam(tail: &[u16], own: &[u16], words: &mut dyn FunWords) -> Text {
    let stop = crate::jtext::ch('。');
    let cut = if tail.last() == Some(&stop) { &tail[..tail.len() - 1] } else { tail };
    let apart = cut.last().is_some_and(|&c| ascii_word(c)) && own.first().is_some_and(|&c| ascii_word(c));
    let before = if cut.len() == tail.len() || apart { tail.to_vec() } else { [cut, &[SEAM][..]].concat() };
    let text = live::join(&before, own);
    across_seam(&text, words)
}

/// [clean], with what a blocked phrase may span a seam's mark in read without it.
pub fn across_seam(text: &[u16], words: &mut dyn FunWords) -> Text {
    // each side first: a phrase on one side alone (a tick's, not cleaned yet) keeps the mark
    let each = clean(text, words);
    if !each.contains(&SEAM) {
        return each;
    }
    let plain = unseamed(&each);
    let cleaned = clean(&plain, words);
    // a phrase across the pause makes the two one stretch: no seam left, so no 。 put back between them
    if cleaned != plain { cleaned } else { each }
}

/// What is never typed: a blocked phrase written another way, else taken out.
pub fn clean(text: &[u16], words: &mut dyn FunWords) -> Text {
    let mut t = text.to_vec();
    for _ in 0..CLEAN_TRIES {
        match words.fix(&t) {
            Fix::Clean(c) => return c,
            Fix::Redecode(phrases, judged) => t = blocking::deleted(&judged, &phrases),
        }
    }
    // what is left with the phrases found taken out, rather than the block lost
    t
}

/// A closed block's untyped end, for the next to be recognized with: [prefix] what is typed of the audio from [from].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FunHeld {
    pub block: usize,
    pub tail: Text,
    pub prefix: Text,
    pub from: i64,
}

/// A resolved block to type: [raw] its text, [clean] already clean of blocked phrases, [hold] the next may take its end.
#[derive(Clone, Debug)]
pub struct FunClosing {
    pub block: usize,
    pub raw: Text,
    pub clean: bool,
    pub hold: bool,
}

/// The block facts a closing reads and writes.
pub struct BlockView<'a> {
    pub from: i64,
    pub to: i64,
    pub seamed: bool,
    pub seamable: &'a mut bool,
}

#[derive(Clone, Debug, Default)]
pub struct FunTyped {
    shown: Text,
    live_raw: Text,
    live_clean: Text,
}

impl FunTyped {
    /// What is not typed, the held end first (judged at its close).
    pub fn live(&mut self, all: &[u16], words: &mut dyn FunWords, out: &mut Vec<FunOut>) {
        if all != self.live_raw.as_slice() {
            self.live_raw = all.to_vec();
            self.live_clean = across_seam(all, words);
        }
        if self.live_clean != self.shown {
            self.shown = self.live_clean.clone();
            out.push(FunOut::Live(self.shown.clone()));
        }
    }

    pub fn closed(&mut self, text: &[u16], held: bool, out: &mut Vec<FunOut>) {
        if !text.is_empty() || !self.shown.is_empty() {
            out.push(FunOut::Closed { text: text.to_vec(), held, more: false });
        }
        self.shown.clear();
    }

    /// [c] typed, with [before]'s end, the block before's held for it if any; what it holds in turn.
    pub fn close(
        &mut self,
        c: &FunClosing,
        b: BlockView,
        before: Option<&FunHeld>,
        config: &FunConfig,
        quiet: &mut VoiceQuiet,
        words: &mut dyn FunWords,
        out: &mut Vec<FunOut>,
    ) -> Option<FunHeld> {
        let cleaned = if c.clean { c.raw.clone() } else { clean(&c.raw, words) };
        let own = if quiet.keeps(&cleaned, b.from, b.to) { cleaned } else { Text::new() };
        // held for: a seam or, too long or not fitting, a downgrade
        *b.seamable = before.is_some();
        let text = match before {
            None => own.clone(),
            Some(h) if own.is_empty() => h.tail.clone(),
            Some(_) if b.seamed => own.clone(),
            Some(h) => joined_at_seam(&h.tail, &own, words),
        };
        if !c.hold || text.is_empty() {
            self.closed(&text, false, out);
            return None;
        }
        // where its own text starts: not known once a blocked phrase across the seam was cleaned
        let own_from: isize =
            if !own.is_empty() && ends_with(&text, &own) { (text.len() - own.len()) as isize } else { -1 };
        let end = typed_end(&b, before, &text, own_from, config);
        let head = text[..end].to_vec();
        if !head.is_empty() {
            self.closed(&head, true, out);
        }
        let tail = text[end..].to_vec();
        // what is typed of the audio a seam of the next would start from
        Some(match before {
            None => FunHeld { block: c.block, tail, prefix: head, from: b.from },
            Some(_) if !b.seamed && own_from >= 0 && own_from as usize <= end => {
                FunHeld { block: c.block, tail, prefix: text[own_from as usize..end].to_vec(), from: b.from }
            }
            Some(h) => FunHeld { block: c.block, tail, prefix: live::join(&h.prefix, &head), from: h.from },
        })
    }
}

// up to its last clause; after a join no seam of the next can reach back past, the held end is final and typed too
fn typed_end(b: &BlockView, before: Option<&FunHeld>, text: &[u16], own_from: isize, config: &FunConfig) -> usize {
    let settled = live::settled_end(trim_end_by(text, |c| among(c, marks::JOINING) || is_ws(c)));
    let alone = before.is_some_and(|h| {
        !b.seamed && own_from >= 0 && b.to - h.from > config.seam_max_ms * i64::from(config.sample_rate) / 1000
    });
    if alone { settled.max(own_from as usize) } else { settled }
}
