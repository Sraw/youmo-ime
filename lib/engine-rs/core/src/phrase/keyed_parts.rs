// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{Chaizi, distinct};
use crate::data::{PinyinData, PinyinDictionary};
use crate::pinyin::split;
use crate::pinyin::{NineKeyLetters, SEPARATOR, ShuangpinScheme, syllables};
use crate::util::{java_compare, java_max};
use std::cmp::Ordering;
use std::collections::HashSet;
use std::ops::Range;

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
    // its spellings in their order
    chaizi: Chaizi,
    // sorted key strings and each one's hits: spelling << 4 | place << 1 | kind (1 full pinyin)
    keys: Lists<u16>,
    hits: Lists<i32>,
    longest: usize,
    /// Spellings with more 双拼 ways of typing them than are kept.
    pub truncated: usize,
}

/// Lists end to end in one, with where each ends.
struct Lists<T> {
    items: Vec<T>,
    ends: Vec<u32>,
}

impl<T> Default for Lists<T> {
    fn default() -> Self {
        Lists { items: Vec::new(), ends: Vec::new() }
    }
}

impl<T> Lists<T> {
    fn push(&mut self, list: impl Iterator<Item = T>) {
        self.items.extend(list);
        self.ends.push(self.items.len() as u32);
    }

    fn len(&self) -> usize {
        self.ends.len()
    }

    fn at(&self, i: usize) -> &[T] {
        let start = if i == 0 { 0 } else { self.ends[i - 1] };
        &self.items[start as usize..self.ends[i] as usize]
    }

    fn shrink(&mut self) {
        self.items.shrink_to_fit();
        self.ends.shrink_to_fit();
    }
}

/// [KeyedParts::weights]: by UTF-16 unit, -∞ for a character that is no word.
pub struct CharWeights(Vec<f32>);

impl CharWeights {
    /// [c]'s weight; -∞ for what is not one character of one unit.
    pub fn of(&self, c: &str) -> f32 {
        let mut units = c.encode_utf16();
        match (units.next(), units.next()) {
            (Some(u), None) => self.0[u as usize],
            _ => f32::NEG_INFINITY,
        }
    }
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

fn char_in(chaizi: &Chaizi, hit: i32) -> &str {
    chaizi.at(spelling_of(hit)).and_then(|(_, mut chars)| chars.nth(place_of(hit) as usize)).unwrap_or_default()
}

// 双拼's readings first, then by place in the spelling
fn hit_order(a: i32, b: i32) -> Ordering {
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
        // each way of typing a spelling, in the order found: where its keys lie in [typed], and its first hit. Flat, as
        // maps of these are megabytes a keyboard short of memory has not got
        let mut typed: Vec<u16> = Vec::new();
        let mut found: Vec<(Range<usize>, i32, usize)> = Vec::new();
        let mut truncated = 0;
        for (s, (spelling, chars)) in chaizi.spellings().enumerate() {
            let places = chars.count().min(PLACE_MASK as usize + 1);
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
                    let at = typed.len();
                    typed.extend_from_slice(k);
                    found.push((at..typed.len(), hit(s, 0, full_pinyin), places));
                }
            }
        }
        // stable: hits of the same keys stay in the order found
        found.sort_by(|a, b| typed[a.0.clone()].cmp(&typed[b.0.clone()]));
        let mut keys = Lists::default();
        let mut hits = Lists::default();
        let mut ordered: Vec<i32> = Vec::new();
        let mut seen: HashSet<&str> = HashSet::new();
        for same in found.chunk_by(|a, b| typed[a.0.clone()] == typed[b.0.clone()]) {
            ordered.clear();
            for &(_, first, places) in same {
                ordered.extend((0..places).map(|place| first | hit(0, place, false)));
            }
            ordered.sort_by(|&a, &b| {
                hit_order(a, b).then_with(|| java_compare(weight(char_in(chaizi, b)), weight(char_in(chaizi, a))))
            });
            seen.clear();
            keys.push(typed[same[0].0.clone()].iter().copied());
            hits.push(ordered.iter().copied().filter(|&h| seen.insert(char_in(chaizi, h))));
        }
        let longest = (0..keys.len()).map(|i| keys.at(i).len()).max().unwrap_or(0);
        keys.shrink();
        hits.shrink();
        KeyedParts { letters: letters.clone(), scheme, chaizi: chaizi.clone(), keys, hits, longest, truncated }
    }

    /// `weights`: a single character's best weight in [data]'s dictionary, as [of](Self::of) is ordered in the
    /// app; -∞ for others.
    pub fn weights(data: &PinyinData) -> CharWeights {
        let (dictionary, vocabulary) = (&data.dictionary, &data.vocabulary);
        let mut weights = vec![f32::NEG_INFINITY; 1 << 16];
        let first = dictionary.first_child(PinyinDictionary::ROOT);
        for node in first..first + dictionary.child_count(PinyinDictionary::ROOT) {
            for i in 0..dictionary.word_count(node) {
                let word = dictionary.word(node, i);
                if vocabulary.length(word as usize) != 1 {
                    continue;
                }
                let best = &mut weights[vocabulary.char_at(word as usize, 0) as usize];
                *best = java_max(*best, dictionary.weight(node, i));
            }
        }
        CharWeights(weights)
    }

    /// Characters of the parts [typed] spells, best first; [typed] is the input after the marker: codes, fixed
    /// letters, bar-taken syllables.
    pub fn of_typed(&self, typed: &[u16]) -> Vec<String> {
        distinct(self.found(typed).into_iter().map(|h| char_in(&self.chaizi, h).to_string()))
    }

    /// `spelling`: [text]'s spelling where [typed] finds it: its full-pinyin syllables, each with where it ends in
    /// [typed]; None if not found.
    pub fn spelling(&self, typed: &[u16], text: &str) -> Option<Vec<(String, usize)>> {
        let tokens = self.tokens(typed)?;
        let hit = self.found(typed).into_iter().find(|&h| char_in(&self.chaizi, h) == text)?;
        self.matching(&tokens, self.spelling_in(hit), is_full(hit))
    }

    fn spelling_in(&self, hit: i32) -> &str {
        self.chaizi.at(spelling_of(hit)).map_or("", |(spelling, _)| spelling)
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
                if !out.contains(&h) && self.matching(&tokens, self.spelling_in(h), is_full(h)).is_some() {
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
        let (mut from, mut to) = (0, self.keys.len());
        while from < to {
            let i = (from + to) / 2;
            match self.keys.at(i).cmp(keys) {
                Ordering::Less => from = i + 1,
                Ordering::Greater => to = i,
                Ordering::Equal => return self.hits.at(i),
            }
        }
        &[]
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pinyin::{split_spelling, syllables};
    use std::collections::BTreeMap;

    fn parts(
        rows: &[(&str, &[&str])],
        letters: &NineKeyLetters,
        scheme: Option<&'static ShuangpinScheme>,
    ) -> KeyedParts<'static> {
        let chars: BTreeMap<String, Vec<String>> =
            rows.iter().map(|(k, v)| (k.to_string(), v.iter().map(|c| c.to_string()).collect())).collect();
        KeyedParts::of(&Chaizi::read(&Chaizi::format(&chars, "")), letters, scheme, &|_| 0.0)
    }

    fn keys(letters: &NineKeyLetters, spelling: &str) -> Vec<u16> {
        letters.typings(&u16s(spelling)).remove(0)
    }

    // @Uat("PY-176")
    #[test]
    fn full_pinyin_on_the_nine_keys_finds_each_spelling_by_its_digits() {
        let nine = NineKeyLetters::standard();
        let rows: [(&str, &[&str]); 3] = [("niuniuniu", &["犇"]), ("shuishuishui", &["淼"]), ("jinjinjin", &["鑫"])];
        let p = parts(&rows, nine, None);
        for (spelling, chars) in rows {
            assert_eq!(p.of_typed(&keys(nine, spelling)), chars);
        }
        assert!(p.of_typed(&keys(nine, "niuniu")).is_empty());
    }

    // @Uat("PY-177")
    #[test]
    fn same_keys_offer_each_character_once_by_its_place_in_its_spelling() {
        // 64 64 is mi mi and ni ni both: each spelling's first before either's second, 拟 once
        let nine = NineKeyLetters::standard();
        let p = parts(&[("mimi", &["甲", "拟"]), ("nini", &["乙", "拟"])], nine, None);
        assert_eq!(p.of_typed(&keys(nine, "mimi")), ["甲", "乙", "拟"]);
    }

    // @Uat("PY-178")
    #[test]
    fn a_letter_typed_as_itself_keeps_only_spellings_with_it_there() {
        let nine = NineKeyLetters::standard();
        let p = parts(&[("mumu", &["甲"]), ("nunu", &["乙"])], nine, None);
        let typed = keys(nine, "nunu");
        assert_eq!(p.of_typed(&typed).len(), 2);
        let with = |at: usize, c: u8| {
            let mut typed = typed.clone();
            typed[at] = c as u16;
            p.of_typed(&typed)
        };
        assert_eq!(with(0, b'N'), ["乙"]);
        assert_eq!(with(2, b'M'), ["甲"]);
    }

    // @Uat("SP-87")
    #[test]
    fn shuangpin_reads_every_cut_and_zero_initial_way_first_then_full_pinyin() {
        let scheme = ShuangpinScheme::named("ZIRANMA").unwrap();
        let g18 = NineKeyLetters::g18();
        let p = parts(&[("xianxian", &["甲"]), ("anan", &["乙"])], g18, Some(scheme));
        let sp = |of: &[&str]| {
            let code: String = of.iter().map(|s| scheme.encode(syllables().id(s)).unwrap()).collect();
            p.of_typed(&keys(g18, &code))
        };
        // xian alone and xi an both
        assert_eq!(sp(&["xian", "xian"]), ["甲"]);
        assert_eq!(sp(&["xi", "an", "xian"]), ["甲"]);
        // each of an's zero-initial codes
        let (init, fin) = split_spelling("an").unwrap();
        let codes = scheme.codes(init, fin);
        assert!(codes.len() > 1, "{codes:?}");
        for a in &codes {
            for b in &codes {
                assert_eq!(p.of_typed(&keys(g18, &format!("{a}{b}"))), ["乙"], "{a}{b}");
            }
        }
        // and the full pinyin
        assert_eq!(p.of_typed(&keys(g18, "xianxian")), ["甲"]);
    }

    // @Uat("SP-87")
    #[test]
    fn a_shuangpin_reading_comes_before_a_full_pinyin_one_of_the_same_keys() {
        let g18 = NineKeyLetters::g18();
        // 自然码's hk hk (hao hao) is full pinyin's hkhk too: no spelling, so a made-up one keyed the same
        let p = parts(&[("haohao", &["甲"]), ("hkhk", &["乙"])], g18, ShuangpinScheme::named("ZIRANMA"));
        assert_eq!(p.of_typed(&keys(g18, "hkhk"))[0], "甲");
    }

    // @Uat("PY-177")
    #[test]
    fn the_weight_orders_characters_otherwise_alike() {
        let nine = NineKeyLetters::standard();
        let chars = [("mimi", "甲"), ("nini", "乙")].map(|(k, c)| (k.to_string(), vec![c.to_string()]));
        let chaizi = Chaizi::read(&Chaizi::format(&BTreeMap::from(chars), ""));
        let p = KeyedParts::of(&chaizi, nine, None, &|c| if c == "乙" { 1.0 } else { 0.0 });
        assert_eq!(p.of_typed(&keys(nine, "mimi")), ["乙", "甲"]);
    }

    // @Uat("PY-178")
    #[test]
    fn a_syllable_taken_off_the_bar_keeps_only_spellings_with_it_there() {
        let nine = NineKeyLetters::standard();
        let p = parts(&[("niuniu", &["甲"]), ("miuniu", &["乙"])], nine, None);
        let typed = keys(nine, "niuniu");
        assert_eq!(p.of_typed(&typed).len(), 2);
        let first = |taken: &str| p.of_typed(&[u16s(taken), typed[3..].to_vec()].concat());
        assert_eq!(first("miu'"), ["乙"]);
        assert_eq!(first("niu'"), ["甲"]);
        // an initial taken, the rest keyed after it
        assert_eq!(p.of_typed(&[u16s("m'"), typed[1..].to_vec()].concat()), ["乙"]);
        // and later in the input
        let later = |taken: &str| p.of_typed(&[typed[..3].to_vec(), u16s(taken)].concat());
        assert_eq!(later("niu'").len(), 2);
        assert!(later("miu'").is_empty());
    }

    // @Uat("PY-178")
    #[test]
    fn a_spellings_syllables_show_where_each_ends_in_the_input() {
        let nine = NineKeyLetters::standard();
        let p = parts(&[("niuniuniu", &["犇"])], nine, None);
        let typed = keys(nine, "niuniuniu");
        let ends = |p: &KeyedParts, typed: &[u16], c: &str| {
            p.spelling(typed, c)
                .map(|s| s.into_iter().map(|(s, to)| (s == "niu").then_some(to).unwrap()).collect::<Vec<_>>())
        };
        assert_eq!(ends(&p, &typed, "犇"), Some(vec![3, 6, 9]));
        assert_eq!(ends(&p, &[u16s("niu'"), typed[3..].to_vec()].concat(), "犇"), Some(vec![4, 7, 10]));
        assert_eq!(ends(&p, &typed, "鑫"), None);
        let scheme = ShuangpinScheme::named("ZIRANMA").unwrap();
        let g18 = NineKeyLetters::g18();
        let code = scheme.encode(syllables().id("niu")).unwrap().to_string();
        let p = parts(&[("niuniuniu", &["犇"])], g18, Some(scheme));
        assert_eq!(ends(&p, &keys(g18, &code.repeat(3)), "犇"), Some(vec![2, 4, 6]));
    }

    // @Uat("PY-177")
    #[test]
    fn input_longer_than_any_spelling_or_of_no_key_finds_nothing() {
        let p = parts(&[("niuniu", &["甲"])], NineKeyLetters::standard(), None);
        for typed in ["6".repeat(1000), "64#".to_string(), String::new()] {
            assert!(p.of_typed(&u16s(&typed)).is_empty());
        }
    }

    // @Uat("PY-177")
    #[test]
    fn a_custom_grouping_is_keyed_by_its_own_groups() {
        let own = NineKeyLetters::custom(&["abcd", "efgh", "ijkl", "mnop", "qrst", "uvwx", "yz"]);
        let p = parts(&[("niuniu", &["甲"]), ("aiai", &["乙"])], &own, None);
        assert_eq!(p.of_typed(&keys(&own, "niuniu")), ["甲"]);
        assert_eq!(p.of_typed(&keys(&own, "aiai")), ["乙"]);
    }

    // @Uat("PY-177")
    #[test]
    fn cuts_are_whole_syllables_two_to_four() {
        let of = |spelling: &str| cuts(spelling).iter().map(|c| c.join(" ")).collect::<Vec<_>>();
        assert_eq!(of("xianxian"), ["xian xian", "xian xi an", "xi an xian", "xi an xi an"]);
        assert!(of("niu").is_empty());
        assert!(of("niuniuniuniuniu").is_empty());
    }
}
