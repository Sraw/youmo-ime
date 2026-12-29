// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{Cand, holds};
use crate::data::{NO_WORD, PinyinData, WordIndex};
use crate::lattice::{CoarseWords, UserWords};
use crate::pinyin::SyllableGraph;
use crate::text::{Text, u16s};
use crate::user::UserModel;
use std::collections::HashMap;

/// `CoarseCandidates`: candidates with a coarse word the user never typed put past the first page.
pub struct CoarseCandidates<'a, 'd> {
    pub coarse: &'a CoarseWords,
    pub data: &'d PinyinData<'d>,
    pub index: &'d WordIndex<'d, 'd>,
    pub user: Option<&'a UserModel<'d>>,
}

/// What the characters chosen ask for: a coarse one itself, and the coarse words [with] them where nothing else reads
/// all the input.
#[derive(Clone, Copy, Default)]
pub struct Asked<'g> {
    graph: Option<&'g SyllableGraph>,
    with: bool,
}

impl Asked<'_> {
    fn character(&self, from: usize, to: usize) -> bool {
        self.graph.is_some_and(|g| g.chosen_from(from).is_some_and(|(end, _)| end == to))
    }

    fn over(&self, from: usize, to: usize) -> bool {
        self.with && self.graph.is_some_and(|g| g.over_chosen(from, to))
    }
}

impl CoarseCandidates<'_, '_> {
    /// What is asked for in [graph], read as [listed].
    pub fn asked<'g>(&self, graph: &'g SyllableGraph, listed: &[Cand], kept: &dyn Fn(&Cand) -> bool) -> Asked<'g> {
        if !graph.has_chosen() {
            return Asked::default();
        }
        let asked = Asked { graph: Some(graph), with: false };
        let mut typed_once = HashMap::new();
        let mut whole = listed.iter().filter(|c| c.end == graph.end());
        let with = !whole.any(|c| kept(c) || !self.is_coarse(asked, c, &mut typed_once));
        Asked { with, ..asked }
    }

    /// `held`: those a first page of [page_size] would show with an untyped coarse word, except [kept] and [asked].
    pub fn held(&self, asked: Asked, listed: &[Cand], page_size: usize, kept: &dyn Fn(&Cand) -> bool) -> Vec<Cand> {
        let mut typed_once = HashMap::new();
        let mut held = Vec::new();
        let mut shown = 0;
        for c in listed {
            if shown == page_size {
                break;
            }
            if !kept(c) && self.is_coarse(asked, c, &mut typed_once) {
                held.push(c.clone());
            } else {
                shown += 1;
            }
        }
        held
    }

    /// `order`: [listed] paged, [held] right after the first page of the others.
    pub fn order(&self, listed: &[Cand], page_size: usize, held: &[Cand]) -> Vec<Cand> {
        if held.is_empty() {
            return listed.to_vec();
        }
        let kept: Vec<Cand> = listed.iter().filter(|c| !holds(held, c)).cloned().collect();
        let n = page_size.min(kept.len());
        let mut out = kept[..n].to_vec();
        out.extend_from_slice(held);
        out.extend_from_slice(&kept[n..]);
        out
    }

    // one word coarse, or consecutive words spelling one the user never typed (射 then 精)
    fn is_coarse(&self, asked: Asked, c: &Cand, typed_once: &mut HashMap<Text, bool>) -> bool {
        let words = &c.words;
        let start = |i: usize| if i == 0 { asked.graph.map_or(0, |g| g.start) } else { c.ends[i - 1] };
        // a phrase the user wrote has no word
        if self.coarse.any_alone() && !words.contains(&NO_WORD) {
            let text = u16s(&c.text);
            if self.coarse.is_alone(&text) && !asked.over(start(0), c.end) && !self.typed(&text) {
                return true;
            }
        }
        let user = self.user.map(|u| u as &dyn UserWords);
        for i in 0..words.len() {
            if self.coarse.unasked(words[i], user, self.data.vocabulary.size())
                && !asked.character(start(i), c.ends[i])
                && !asked.over(start(i), c.ends[i])
            {
                return true;
            }
            // a run of one word is that word, asked above
            if i == words.len() - 1 || words[i] == NO_WORD {
                continue;
            }
            let mut run = self.text(words[i]);
            for (k, &w) in words.iter().enumerate().skip(i + 1) {
                if w == NO_WORD || run.len() >= self.coarse.longest() {
                    break;
                }
                run.extend(self.text(w));
                if self.coarse.has_text(&run) {
                    let typed = match typed_once.get(&run) {
                        Some(&t) => t,
                        None => {
                            let t = self.typed(&run);
                            typed_once.insert(run.clone(), t);
                            t
                        }
                    };
                    if !typed && !asked.over(start(i), c.ends[k]) {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn text(&self, word: i32) -> Text {
        word_text(self.data, self.user, word)
    }

    // a word of the vocabulary or of the user's own
    fn typed(&self, text: &[u16]) -> bool {
        let Some(user) = self.user else { return false };
        let word = self.index.find(text);
        word >= 0 && user.count(word) > 0.0 || user.typed_text(text)
    }
}

/// `wordText`: the model's text, else the user's own.
pub fn word_text(data: &PinyinData, user: Option<&UserModel>, word: i32) -> Text {
    match user {
        Some(u) if word as i64 >= data.vocabulary.size() as i64 => UserWords::text(u, word),
        _ => data.vocabulary.utf16(word as usize),
    }
}
