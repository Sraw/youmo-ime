// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What stood first over each syllable before the first correction of the input: once a syllable was changed alone or
//! its reading taken, the candidates shown have it fixed, and say nothing of what the user corrected.

use super::Cand;
use super::nine_keys::NineKeys;
use super::pinyin_session::PinyinSession;
use crate::data::NO_WORD;
use crate::pinyin::{Kind, SEPARATOR, SyllableGraph, syllables};
use crate::text::{Text, u16s};

/// [text] over [at]..[end] of the input.
#[derive(Clone, Debug)]
pub(super) struct Stood {
    at: usize,
    end: usize,
    text: Text,
    // the reading it stood for; None where that is no one syllable's
    read: Option<Text>,
    // its reading was taken since, off the left or for it alone
    taken: bool,
    // and is the one it stood for
    same: bool,
}

impl Stood {
    fn over(&self, other: &Stood) -> bool {
        self.at < other.end && other.at < self.end
    }
}

impl PinyinSession<'_> {
    /// What stands first now, over all that is read.
    pub(super) fn stands(&self) -> Vec<Stood> {
        let read = &self.last_read;
        match (&read.best, &read.decoded) {
            (Some(best), Some(d)) => self.by_syllable(best, &d.graph).concat(),
            _ => Vec::new(),
        }
    }

    /// A correction about to be made where [now] stands first: noted but where an earlier one's note is.
    pub(super) fn note_stood(&mut self, now: Vec<Stood>) {
        if self.fixes.is_empty() && !self.nine_keys.as_ref().is_some_and(|n| n.any_taken()) {
            self.stood.clear();
        }
        let new: Vec<Stood> = now.into_iter().filter(|n| !self.stood.iter().any(|s| s.over(n))).collect();
        self.stood.extend(new);
        self.stood.sort_by_key(|s| s.at);
    }

    /// The words of [c], of the first shown, as they stood before a syllable was changed alone or its reading taken,
    /// one covered by an earlier word's syllable empty; None with none changed.
    pub(super) fn stood_first(&self, c: &Cand) -> Option<Vec<Text>> {
        if self.fixes.is_empty() && !self.stood.iter().any(|s| s.taken) {
            return None;
        }
        let graph = &self.last_read.decoded.as_ref()?.graph;
        let base = self.read_from();
        let mut from = base + graph.start;
        let words = self.by_syllable(c, graph).into_iter().zip(&c.ends).map(|(now, end)| {
            let start = std::mem::replace(&mut from, base + end);
            let mut all: Vec<&Stood> = self.stood.iter().filter(|s| (start..from).contains(&s.at)).collect();
            all.extend(now.iter().filter(|n| !self.stood.iter().any(|s| s.over(n))));
            all.sort_by_key(|s| s.at);
            all.into_iter().flat_map(|s| s.text.iter().copied()).collect()
        });
        Some(words.collect())
    }

    // each word of [c] by its syllables, whole where it has no character for each
    fn by_syllable(&self, c: &Cand, graph: &SyllableGraph) -> Vec<Vec<Stood>> {
        let base = self.read_from();
        let mut from = graph.start;
        let of = |(&word, &to): (&i32, &usize)| {
            let from = std::mem::replace(&mut from, to);
            if word == NO_WORD {
                let text = graph
                    .phrase_over(from, to)
                    .map_or_else(|| self.p.segmenter.typed_or_self(graph.text(from, to)), <[u16]>::to_vec);
                return vec![Stood { at: base + from, end: base + to, text, read: None, taken: false, same: false }];
            }
            let text = self.text(word);
            let characters: Vec<char> = String::from_utf16_lossy(&text).chars().collect();
            match self.reading(graph, from, to, word).filter(|r| r.edges.len() == characters.len()) {
                None => vec![Stood { at: base + from, end: base + to, text, read: None, taken: false, same: false }],
                Some(r) => std::iter::zip(std::iter::zip(&r.edges, &r.syllables), characters)
                    .map(|((&e, &s), c)| {
                        let at = base + graph.from(e);
                        let whole = graph.kind(e) == Kind::Syllable;
                        let read = if whole { u16s(syllables().spelling(s)) } else { self.shown(graph, e, s) };
                        let text = u16s(&c.to_string());
                        Stood {
                            at,
                            end: at + graph.edge_text(e).len(),
                            text,
                            read: Some(read),
                            taken: false,
                            same: false,
                        }
                    })
                    .collect(),
            }
        };
        c.words.iter().zip(&c.ends).map(of).collect()
    }

    /// The [was] places at [at] of the input are [put] now, the same keys read as [taken] or, None, as the keys again:
    /// what stood there still did.
    pub(super) fn stood_replaced(&mut self, at: usize, was: usize, put: usize, taken: Option<&[u16]>) {
        for s in &mut self.stood {
            if s.at >= at + was {
                s.at = s.at + put - was;
                s.end = s.end + put - was;
            } else if s.end > at {
                s.same = taken.map_or(s.same, |t| s.at == at && s.read.as_deref() == Some(t));
                s.at = s.at.min(at);
                s.end = (s.end.max(at + was) + put - was).max(s.at + 1);
                // one given back may leave another taken beside it, run together with it here
                let left = |n: &NineKeys| s.taken && n.taken_in(s.at, s.end);
                s.taken = taken.is_some() || self.nine_keys.as_ref().is_some_and(left);
                // a separator put in after a reading goes without it
                while s.end > s.at + 1 && self.input.get(s.end - 1) == Some(&SEPARATOR) {
                    s.end -= 1;
                }
            }
        }
        self.stood.dedup_by(|next, had| {
            let one = next.at < had.end;
            if one {
                had.text.append(&mut next.text);
                had.end = had.end.max(next.end);
                had.taken |= next.taken;
                (had.read, had.same) = (None, false);
            }
            one
        });
    }

    /// [added] keys typed for the [removed] at [at]: a syllable edited within is another one, but for a reading taken as
    /// long as letters of it are left; and one typed on that was not corrected.
    pub(super) fn stood_edited(&mut self, at: usize, removed: usize, added: usize, separates: bool) {
        // a reading pinned over its keys is let go by an edit
        let letters = self.p.segmenter.bar().is_some_and(|k| !k.pins());
        let chosen = self.chosen_spans().iter().any(|&(_, end)| end == at);
        let ends = removed > 0 || separates || chosen;
        self.let_go_unchanged();
        self.stood.retain_mut(|s| {
            if s.at >= at + removed {
                s.at = s.at + added - removed;
                s.end = s.end + added - removed;
            } else if s.end > at {
                s.end = s.end.max(at + removed) + added - removed;
                return s.taken && letters && s.end > s.at;
            }
            s.end != at || ends || s.taken
        });
    }

    // About to be typed on: a reading taken as it stood, with nothing changed by it, corrected nothing, and what is
    // typed may still change its characters.
    fn let_go_unchanged(&mut self) {
        if !self.stood.iter().any(|s| s.taken && s.same) {
            return;
        }
        let now = self.mark().map_or_else(|| self.stands(), |m| m.stands.clone());
        self.stood.retain(|s| !(s.taken && s.same && now.iter().any(|n| n.at == s.at && n.text == s.text)));
        if !self.stood.iter().any(|s| s.taken) && self.fixes.iter().all(|f| f.chosen.is_none()) {
            self.stood.clear();
        }
    }
}
