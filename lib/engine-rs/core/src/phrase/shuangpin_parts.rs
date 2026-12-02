// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::PartsLookup;
use crate::pinyin::{CAPITAL_U, Kind, Segmenter, ShuangpinScheme, ShuangpinSegmenter, SyllableGraph, syllables};
use crate::util::LinkedMap;
use std::cell::{OnceCell, RefCell};

/// 拆字 for 双拼 (`ShuangpinParts.kt`), after [`CAPITAL_U`]: the parts typed in the scheme's keys and as full pinyin
/// both read, the scheme's characters first ([base] looks up full pinyin). Only exact readings: a fuzzy or slipped
/// one would offer rare characters nobody spelled.
pub struct ShuangpinParts<'s, B: PartsLookup> {
    scheme: &'s ShuangpinScheme,
    base: B,
    // built at the first U, not with every 双拼 session
    segmenter: OnceCell<ShuangpinSegmenter<'s>>,
    // of() and spelling() ask at the same key: segmented once
    read: RefCell<Option<(String, Vec<String>)>>,
}

// a, e, o alone and two-way keys (lo, 首道's dk) double the ways at each: past this many the parts were mistyped anyway
const MAX_READINGS: usize = 16;
// zhuang, shuang
const LONGEST: usize = 6;

impl<'s, B: PartsLookup> ShuangpinParts<'s, B> {
    pub fn new(scheme: &'s ShuangpinScheme, base: B) -> Self {
        ShuangpinParts { scheme, base, segmenter: OnceCell::new(), read: RefCell::new(None) }
    }

    fn readings_once(&self, letters: &str) -> Vec<String> {
        let mut read = self.read.borrow_mut();
        match &*read {
            Some((of, r)) if of == letters => r.clone(),
            _ => {
                let r = self.readings(letters);
                *read = Some((letters.to_string(), r.clone()));
                r
            }
        }
    }

    fn as_pinyin(letters: &str) -> bool {
        !letters.is_empty() && letters.bytes().all(|c| c.is_ascii_lowercase())
    }

    /// `readings`: [keys] as the full pinyin of whole syllables, each way they cut.
    pub fn readings(&self, keys: &str) -> Vec<String> {
        if keys.is_empty() {
            return Vec::new();
        }
        let segmenter = self.segmenter.get_or_init(|| ShuangpinSegmenter::new(self.scheme, &[], false, false));
        let graph = segmenter.segment(keys);
        let exact = |edge: usize| graph.kind(edge) == Kind::Syllable && graph.matches(edge).flags.contains(&0);
        // only ways on to the end are walked: a last key that ends no syllable (half the time while typing) costs nothing
        let end = graph.end();
        let mut reaches = vec![false; end + 1];
        reaches[end] = true;
        for at in (0..end).rev() {
            reaches[at] = graph.edges(at).any(|e| exact(e) && reaches[graph.to(e)]);
        }
        let mut out = Vec::new();
        fn walk(graph: &SyllableGraph, reaches: &[bool], at: usize, spelt: &str, out: &mut Vec<String>) {
            if out.len() >= MAX_READINGS {
                return;
            }
            if at == graph.end() {
                out.push(spelt.to_string());
                return;
            }
            for edge in graph.edges(at) {
                if graph.kind(edge) != Kind::Syllable || !reaches[graph.to(edge)] {
                    continue;
                }
                let m = graph.matches(edge);
                for i in 0..m.len() {
                    if m.flags[i] == 0 {
                        walk(
                            graph,
                            reaches,
                            graph.to(edge),
                            &format!("{spelt}{}", syllables().spelling(m.syllables[i])),
                            out,
                        );
                    }
                }
            }
        }
        if reaches[0] {
            walk(&graph, &reaches, 0, "", &mut out);
        }
        out
    }

    // each syllable as long as it goes (xian, not xi an); a place that leads nowhere is tried once, or the cuts multiply
    fn syllables_of(letters: &str) -> Option<Vec<String>> {
        fn from(letters: &str, at: usize, nowhere: &mut [bool]) -> Option<Vec<String>> {
            if at == letters.len() {
                return Some(Vec::new());
            }
            if nowhere[at] {
                return None;
            }
            for to in (at + 1..=letters.len().min(at + LONGEST)).rev() {
                let s = &letters[at..to];
                if syllables().id(s) < 0 {
                    continue;
                }
                if let Some(rest) = from(letters, to, nowhere) {
                    let mut out = vec![s.to_string()];
                    out.extend(rest);
                    return Some(out);
                }
            }
            nowhere[at] = true;
            None
        }
        from(letters, 0, &mut vec![false; letters.len()])
    }
}

impl<B: PartsLookup> PartsLookup for ShuangpinParts<'_, B> {
    fn key(&self) -> u16 {
        CAPITAL_U
    }

    fn of(&self, letters: &str) -> Vec<(String, String)> {
        let mut found: LinkedMap<String, (String, String)> = LinkedMap::new();
        // a key of two initials (乱序17) reads several spellings: each one's commonest before any one's rarer
        let read: Vec<Vec<(String, String)>> = self.readings_once(letters).iter().map(|r| self.base.of(r)).collect();
        for place in 0..read.iter().map(Vec::len).max().unwrap_or(0) {
            for r in &read {
                if let Some(it) = r.get(place)
                    && !found.contains_key(&it.0)
                {
                    found.insert(it.0.clone(), it.clone());
                }
            }
        }
        if Self::as_pinyin(letters) {
            for it in self.base.of(letters) {
                if !found.contains_key(&it.0) {
                    found.insert(it.0.clone(), it);
                }
            }
        }
        found.values().cloned().collect()
    }

    fn shown_in(&self, text: &str, before: &str, hint: Option<&str>) -> Option<String> {
        self.base.shown_in(text, before, hint)
    }

    fn spelling(&self, letters: &str) -> Option<Vec<String>> {
        if !Self::as_pinyin(letters)
            || self.base.of(letters).is_empty()
            || self.readings_once(letters).iter().any(|r| !self.base.of(r).is_empty())
        {
            return None;
        }
        Self::syllables_of(letters)
    }
}
