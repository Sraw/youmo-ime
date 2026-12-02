// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{Chaizi, distinct, java_compare};
use crate::data::{PinyinData, PinyinDictionary, java_max};
use crate::pinyin::split;
use crate::pinyin::{NineKeyLetters, SEPARATOR, ShuangpinScheme, syllables};
use std::collections::{HashMap, HashSet};

/// 拆字 on grouped keys (`KeyedParts.kt`), after [`CHAIZI`](crate::pinyin::CHAIZI): each part spelling of
/// [`Chaizi`] by every key string it is typed with, its cuts into two to four whole syllables in the scheme's keys
/// first (双拼), then as full pinyin. Same keys: 双拼 readings first, then by place in the spelling (commonest
/// first), then by weight; a character once.
///
/// Capped: a spelling's characters at [`Chaizi::MAX`] (8), its first 16 双拼 ways of typing it
/// ([truncated](Self::truncated) counts the spellings with more), and 64 ways through fixed letters and bar-taken
/// syllables a lookup tries.
pub struct KeyedParts<'s> {
    letters: NineKeyLetters,
    scheme: Option<&'s ShuangpinScheme>,
    spellings: Vec<String>,
    chars: Vec<Vec<String>>,
    // sorted key strings and each one's hits: spelling << 4 | place << 1 | kind (1 full pinyin)
    keys: Vec<Vec<u16>>,
    hits: Vec<Vec<i32>>,
    longest: usize,
    /// Spellings with more 双拼 ways of typing them than are kept.
    pub truncated: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Key,
    Fixed,
    Taken,
}

struct Token {
    kind: Kind,
    text: Vec<u16>,
    end: usize,
}

const SPELLING_SHIFT: i32 = 4;
const PLACE_MASK: i32 = 7;
// per spelling: 双拼's ways (a, e, o alone and 首道's two-way keys multiply them), ways through bar-taken syllables
const TYPINGS: usize = 16;
const WAYS: usize = 64;
const LONGEST_SYLLABLE: usize = 6;
const MOST_SYLLABLES: usize = 4;

fn hit(spelling: usize, place: usize, full: bool) -> i32 {
    ((spelling as i32) << SPELLING_SHIFT) | ((place as i32) << 1) | full as i32
}

fn spelling_of(hit: i32) -> usize {
    (hit as u32 >> SPELLING_SHIFT) as usize
}

fn place_of(hit: i32) -> i32 {
    (hit >> 1) & PLACE_MASK
}

fn is_full(hit: i32) -> bool {
    hit & 1 == 1
}

fn char_in(chars: &[Vec<String>], hit: i32) -> &str {
    &chars[spelling_of(hit)][place_of(hit) as usize]
}

// 双拼's readings first, then by place in the spelling
fn hit_order(a: i32, b: i32) -> std::cmp::Ordering {
    is_full(a).cmp(&is_full(b)).then(place_of(a).cmp(&place_of(b)))
}

fn u16s(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn is_lower(c: u16) -> bool {
    (b'a' as u16..=b'z' as u16).contains(&c)
}

fn as_string(s: &[u16]) -> String {
    String::from_utf16_lossy(s)
}

impl<'s> KeyedParts<'s> {
    /// The most characters a lookup offers.
    pub const MAX: usize = 16;

    /// `of`: [chaizi]'s spellings keyed on [letters], in [scheme]'s keys too unless None; [weight] orders characters
    /// otherwise alike.
    pub fn of(
        chaizi: &Chaizi,
        letters: &NineKeyLetters,
        scheme: Option<&'s ShuangpinScheme>,
        weight: &dyn Fn(&str) -> f32,
    ) -> Self {
        let mut spellings: Vec<String> = chaizi.spellings().keys().cloned().collect();
        spellings.sort();
        let chars: Vec<Vec<String>> = spellings.iter().map(|s| chaizi.spellings()[s].clone()).collect();
        let mut by_keys: HashMap<Vec<u16>, Vec<i32>> = HashMap::new();
        let mut truncated = 0;
        for (s, spelling) in spellings.iter().enumerate() {
            let (sp, cut) = match scheme {
                None => (Vec::new(), false),
                Some(scheme) => sp_keys(scheme, letters, spelling),
            };
            if cut {
                truncated += 1;
            }
            let full: Vec<Vec<u16>> =
                letters.typings(&u16s(spelling)).into_iter().filter(|t| !sp.contains(t)).collect();
            for (full_pinyin, keys) in [(false, &sp), (true, &full)] {
                for k in keys {
                    let list = by_keys.entry(k.clone()).or_default();
                    for place in 0..chars[s].len().min(PLACE_MASK as usize + 1) {
                        list.push(hit(s, place, full_pinyin));
                    }
                }
            }
        }
        let mut sorted: Vec<Vec<u16>> = by_keys.keys().cloned().collect();
        sorted.sort();
        let mut hits = Vec::with_capacity(sorted.len());
        for k in &sorted {
            let mut ordered = by_keys[k].clone();
            ordered.sort_by(|&a, &b| {
                hit_order(a, b).then_with(|| java_compare(weight(char_in(&chars, b)), weight(char_in(&chars, a))))
            });
            let mut seen = HashSet::new();
            hits.push(ordered.into_iter().filter(|&h| seen.insert(char_in(&chars, h).to_string())).collect());
        }
        let longest = sorted.iter().map(Vec::len).max().unwrap_or(0);
        KeyedParts { letters: letters.clone(), scheme, spellings, chars, keys: sorted, hits, longest, truncated }
    }

    /// `weights`: a single character's best weight in [data]'s dictionary, as [of](Self::of) is ordered in the
    /// app; -∞ for others.
    pub fn weights(data: &PinyinData) -> HashMap<String, f32> {
        let (dictionary, vocabulary) = (&data.dictionary, &data.vocabulary);
        let mut weights: HashMap<String, f32> = HashMap::new();
        let first = dictionary.first_child(PinyinDictionary::ROOT);
        for node in first..first + dictionary.child_count(PinyinDictionary::ROOT) {
            for i in 0..dictionary.word_count(node) {
                let word = dictionary.word(node, i);
                if vocabulary.length(word as usize) != 1 {
                    continue;
                }
                let w = dictionary.weight(node, i);
                weights.entry(vocabulary.word(word as usize)).and_modify(|a| *a = java_max(*a, w)).or_insert(w);
            }
        }
        weights
    }

    /// Characters of the parts [typed] spells, best first; [typed] is the input after the marker: codes, fixed
    /// letters, bar-taken syllables.
    pub fn of_typed(&self, typed: &[u16]) -> Vec<String> {
        distinct(self.found(typed).into_iter().map(|h| char_in(&self.chars, h).to_string()))
    }

    /// `spelling`: [text]'s spelling where [typed] finds it: its full-pinyin syllables, each with where it ends in
    /// [typed]; None if not found.
    pub fn spelling(&self, typed: &[u16], text: &str) -> Option<Vec<(String, usize)>> {
        let tokens = self.tokens(typed)?;
        let hit = self.found(typed).into_iter().find(|&h| char_in(&self.chars, h) == text)?;
        self.matching(&tokens, &self.spellings[spelling_of(hit)], is_full(hit))
    }

    pub fn size(&self) -> usize {
        self.keys.len()
    }

    fn found(&self, typed: &[u16]) -> Vec<i32> {
        let Some(tokens) = self.tokens(typed) else { return Vec::new() };
        if tokens.is_empty() || tokens.len() > self.longest {
            return Vec::new();
        }
        if tokens.iter().all(|t| t.kind == Kind::Key) {
            return self.hits_of(&tokens.iter().flat_map(|t| t.text.iter().copied()).collect::<Vec<_>>()).to_vec();
        }
        // fixed letters and bar-taken syllables: each way they are keyed looked up, then each hit checked against them
        let mut ways: Vec<Vec<u16>> = vec![Vec::new()];
        for t in &tokens {
            let options = self.keys_of(t);
            if options.is_empty() {
                return Vec::new();
            }
            let all = ways.iter().flat_map(|w| {
                options.iter().map(move |o| {
                    let mut x = w.clone();
                    x.extend_from_slice(o);
                    x
                })
            });
            ways = distinct(all).into_iter().take(WAYS).collect();
        }
        let mut out: Vec<i32> = Vec::new();
        for w in &ways {
            for &h in self.hits_of(w) {
                if !out.contains(&h) && self.matching(&tokens, &self.spellings[spelling_of(h)], is_full(h)).is_some() {
                    out.push(h);
                }
            }
        }
        out.sort_by(|&a, &b| hit_order(a, b));
        out
    }

    fn keys_of(&self, t: &Token) -> Vec<Vec<u16>> {
        match t.kind {
            Kind::Key => vec![t.text.clone()],
            Kind::Fixed => self.letters.keys_of(t.text[0]).into_iter().map(|c| vec![c]).collect(),
            Kind::Taken => {
                let text = as_string(&t.text);
                let id = syllables().id(&text);
                let sp: Vec<String> = match (self.scheme, split(&text)) {
                    (None, _) => Vec::new(),
                    (Some(scheme), Some((init, fin))) if id >= 0 => {
                        let mut codes = scheme.codes(init, fin);
                        codes.extend(scheme.encode(id));
                        codes
                    }
                    (Some(scheme), _) => scheme.initial_keys(&text).chars().map(String::from).collect(),
                };
                let all = sp.iter().map(|s| u16s(s)).chain(std::iter::once(t.text.clone()));
                distinct(all.flat_map(|s| self.letters.typings(&s)))
            }
        }
    }

    fn hits_of(&self, keys: &[u16]) -> &[i32] {
        match self.keys.binary_search_by(|k| k.as_slice().cmp(keys)) {
            Ok(i) => &self.hits[i],
            Err(_) => &[],
        }
    }

    // [spelling]'s syllables as [tokens] type it, each with its end in the input; None if they do not
    fn matching(&self, tokens: &[Token], spelling: &str, full: bool) -> Option<Vec<(String, usize)>> {
        let mut cuts = cuts(spelling);
        if cuts.is_empty() {
            cuts.push(vec![spelling.to_string()]);
        }
        for cut in &cuts {
            let typings = match self.scheme {
                Some(scheme) if !full => sp_typings(scheme, cut, TYPINGS),
                _ => vec![cut.clone()],
            };
            for typing in &typings {
                if let Some(found) = self.walk(tokens, 0, cut, typing, 0, full) {
                    return Some(found);
                }
            }
        }
        None
    }

    fn walk(
        &self,
        tokens: &[Token],
        at: usize,
        cut: &[String],
        typing: &[String],
        syllable: usize,
        full: bool,
    ) -> Option<Vec<(String, usize)>> {
        if syllable == cut.len() {
            return (at == tokens.len()).then(Vec::new);
        }
        if at == tokens.len() {
            return None;
        }
        let typed = typing[syllable].as_bytes();
        let t = &tokens[at];
        // a bar-taken syllable is a whole one; a taken initial its keys, the rest keyed after it
        let mut next = at;
        let mut letter = 0;
        if t.kind == Kind::Taken {
            let text = as_string(&t.text);
            if text == cut[syllable] {
                letter = typed.len();
            } else if split(&cut[syllable]).map(|(i, _)| i) == Some(text.as_str()) {
                letter = if full { t.text.len() } else { 1 };
            } else {
                return None;
            }
            next += 1;
        }
        while letter < typed.len() {
            let k = tokens.get(next)?;
            let c = typed[letter] as u16;
            let fits = match k.kind {
                Kind::Key => self.letters.letters(k.text[0]).contains(&c),
                Kind::Fixed => c == k.text[0],
                Kind::Taken => false,
            };
            if !fits {
                return None;
            }
            letter += 1;
            next += 1;
        }
        let rest = self.walk(tokens, next, cut, typing, syllable + 1, full)?;
        let mut out = vec![(cut[syllable].clone(), tokens[next - 1].end)];
        out.extend(rest);
        Some(out)
    }

    // codes, fixed letters (upper case) and bar-taken syllables (lower case, then a separator); None for anything else
    fn tokens(&self, typed: &[u16]) -> Option<Vec<Token>> {
        let mut out = Vec::new();
        let mut at = 0;
        while at < typed.len() {
            let c = typed[at];
            if c == SEPARATOR || Some(c) == self.letters.separator && !self.letters.is_code(c) {
                at += 1;
            } else if is_lower(c) {
                let mut end = at;
                while end < typed.len() && is_lower(typed[end]) {
                    end += 1;
                }
                let text = typed[at..end].to_vec();
                if typed.get(end) == Some(&SEPARATOR) {
                    end += 1;
                }
                out.push(Token { kind: Kind::Taken, text, end });
                at = end;
            } else if (b'A' as u16..=b'Z' as u16).contains(&c) {
                at += 1;
                out.push(Token { kind: Kind::Fixed, text: vec![c + 32], end: at });
            } else if self.letters.is_code(c) {
                at += 1;
                out.push(Token { kind: Kind::Key, text: vec![c], end: at });
            } else {
                return None;
            }
        }
        Some(out)
    }

    /// `cuts`: each way [spelling] cuts into two to four whole syllables (m, n, ng and Latin letters none), longer
    /// syllables first.
    pub fn cuts(spelling: &str) -> Vec<Vec<String>> {
        cuts(spelling)
    }
}

fn cuts(spelling: &str) -> Vec<Vec<String>> {
    fn cut(spelling: &str, at: usize, so: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
        if at == spelling.len() {
            if so.len() >= 2 {
                out.push(so.clone());
            }
            return;
        }
        if so.len() >= MOST_SYLLABLES {
            return;
        }
        for to in (at + 1..=spelling.len().min(at + LONGEST_SYLLABLE)).rev() {
            let Some(s) = spelling.get(at..to) else { continue };
            if syllables().id(s) >= 0 && split(s).is_some() {
                so.push(s.to_string());
                cut(spelling, to, so, out);
                so.pop();
            }
        }
    }
    let mut out = Vec::new();
    cut(spelling, 0, &mut Vec::new(), &mut out);
    out
}

// [spelling]'s 双拼 ways on [letters], at most [TYPINGS]; whether there were more
fn sp_keys(scheme: &ShuangpinScheme, letters: &NineKeyLetters, spelling: &str) -> (Vec<Vec<u16>>, bool) {
    let mut sp: Vec<Vec<u16>> = Vec::new();
    let mut cut = false;
    for c in cuts(spelling) {
        let ways = sp_typings(scheme, &c, TYPINGS + 1);
        cut = cut || ways.len() > TYPINGS;
        for t in ways.iter().take(TYPINGS) {
            let keys = letters.typings(&u16s(&t.concat()));
            if sp.len() < TYPINGS {
                for k in keys {
                    if !sp.contains(&k) {
                        sp.push(k);
                    }
                }
            } else if keys.iter().any(|k| !sp.contains(k)) {
                cut = true;
            }
        }
    }
    (sp, cut)
}

// each syllable in each of its codes (零声母's several, an spelt as is), at most [most]
fn sp_typings(scheme: &ShuangpinScheme, cut: &[String], most: usize) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = vec![Vec::new()];
    for syllable in cut {
        let Some((init, fin)) = split(syllable) else { return Vec::new() };
        let mut codes = scheme.codes(init, fin);
        codes.extend(scheme.encode(syllables().id(syllable)));
        let codes = distinct(codes);
        if codes.is_empty() {
            return Vec::new();
        }
        out = out
            .iter()
            .flat_map(|t| {
                codes.iter().map(move |c| {
                    let mut x = t.clone();
                    x.push(c.clone());
                    x
                })
            })
            .take(most)
            .collect();
    }
    out
}
