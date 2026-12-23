// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What stood first over each syllable before the first correction of the input: once a syllable was changed alone, the
//! candidates shown have it fixed, and say nothing of what the user corrected.

use super::Cand;
use super::pinyin_session::PinyinSession;
use crate::data::NO_WORD;
use crate::pinyin::{SEPARATOR, SyllableGraph};
use crate::text::{Text, u16s};

/// [text] over [at]..[end] of the input.
#[derive(Clone, Debug)]
pub(super) struct Stood {
    at: usize,
    end: usize,
    text: Text,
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
        let new: Vec<Stood> =
            now.into_iter().filter(|n| !self.stood.iter().any(|s| s.at < n.end && n.at < s.end)).collect();
        self.stood.extend(new);
        self.stood.sort_by_key(|s| s.at);
    }

    pub(super) fn all_stood(&self) -> Text {
        self.stood.iter().flat_map(|s| s.text.iter().copied()).collect()
    }

    /// The words of [c], of the first shown, as they stood before a syllable was changed alone; None with none so.
    pub(super) fn stood_first(&self, c: &Cand) -> Option<Vec<Text>> {
        if self.fixes.is_empty() {
            return None;
        }
        let graph = &self.last_read.decoded.as_ref()?.graph;
        let base = self.read_from();
        let mut from = base + graph.start;
        let words = self.by_syllable(c, graph).into_iter().zip(&c.ends).map(|(now, end)| {
            let start = std::mem::replace(&mut from, base + end);
            let mut all: Vec<&Stood> = self.stood.iter().filter(|s| (start..from).contains(&s.at)).collect();
            all.extend(now.iter().filter(|n| !self.stood.iter().any(|s| (s.at..s.end).contains(&n.at))));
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
                return vec![Stood { at: base + from, end: base + to, text }];
            }
            let text = self.text(word);
            let characters: Vec<char> = String::from_utf16_lossy(&text).chars().collect();
            match self.reading(graph, from, to, word).filter(|r| r.edges.len() == characters.len()) {
                None => vec![Stood { at: base + from, end: base + to, text }],
                Some(r) => std::iter::zip(&r.edges, characters)
                    .map(|(&e, c)| {
                        let at = base + graph.from(e);
                        Stood { at, end: at + graph.edge_text(e).len(), text: u16s(&c.to_string()) }
                    })
                    .collect(),
            }
        };
        c.words.iter().zip(&c.ends).map(of).collect()
    }

    /// The [was] places at [at] of the input are [put] now, the same keys read otherwise: what stood there still did.
    pub(super) fn stood_replaced(&mut self, at: usize, was: usize, put: usize) {
        for s in &mut self.stood {
            if s.at >= at + was {
                s.at = s.at + put - was;
                s.end = s.end + put - was;
            } else if s.end > at {
                s.at = s.at.min(at);
                s.end = s.end.max(at + was) + put - was;
                // a separator put in after a reading goes without it
                while s.end > s.at && self.input.get(s.end - 1) == Some(&SEPARATOR) {
                    s.end -= 1;
                }
            }
        }
        self.stood.dedup_by(|next, had| {
            let one = next.at < had.end;
            if one {
                had.text.append(&mut next.text);
                had.end = had.end.max(next.end);
            }
            one
        });
    }

    /// [added] keys typed for the [removed] at [at]: a syllable edited within is another one, and one typed on that was
    /// not corrected.
    pub(super) fn stood_edited(&mut self, at: usize, removed: usize, added: usize, separates: bool) {
        let corrected = || {
            self.chosen_spans().iter().any(|&(_, end)| end == at)
                || self.nine_keys.as_ref().is_some_and(|n| n.taken_to(at))
        };
        let ends = removed > 0 || separates || corrected();
        self.stood.retain(|s| s.at >= at + removed || s.end < at || s.end == at && ends);
        for s in self.stood.iter_mut().filter(|s| s.at >= at + removed) {
            s.at = s.at + added - removed;
            s.end = s.end + added - removed;
        }
    }
}
