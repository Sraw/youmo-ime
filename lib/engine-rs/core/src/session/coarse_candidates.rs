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

impl CoarseCandidates<'_, '_> {
    /// `held`: those a first page of [page_size] would show with an untyped coarse word, except [kept]. A character
    /// chosen in [graph] was asked for, and so was a word with it.
    pub fn held(
        &self,
        graph: Option<&SyllableGraph>,
        listed: &[Cand],
        page_size: usize,
        kept: &dyn Fn(&Cand) -> bool,
    ) -> Vec<Cand> {
        let mut typed_once = HashMap::new();
        let mut held = Vec::new();
        let mut shown = 0;
        for c in listed {
            if shown == page_size {
                break;
            }
            if !kept(c) && self.is_coarse(graph, c, &mut typed_once) {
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
    fn is_coarse(&self, graph: Option<&SyllableGraph>, c: &Cand, typed_once: &mut HashMap<Text, bool>) -> bool {
        let words = &c.words;
        let chosen = |i: usize, k: usize| {
            graph.is_some_and(|g| g.over_chosen(if i == 0 { g.start } else { c.ends[i - 1] }, c.ends[k]))
        };
        // a phrase the user wrote has no word
        if self.coarse.any_alone() && !words.contains(&NO_WORD) {
            let text = u16s(&c.text);
            if self.coarse.is_alone(&text) && !chosen(0, words.len() - 1) && !self.typed(&text) {
                return true;
            }
        }
        let user = self.user.map(|u| u as &dyn UserWords);
        for i in 0..words.len() {
            if self.coarse.unasked(words[i], user, self.data.vocabulary.size()) && !chosen(i, i) {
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
                    if !typed && !chosen(i, k) {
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
