// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::PartsLookup;
use crate::pinyin::{
    CAPITAL_U, Kind, Pin, Segmenter, ShuangpinScheme, ShuangpinSegmenter, SyllableGraph, split_spelling, syllables,
    taken_letter,
};
use crate::text::u16s;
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
// around what was taken off the bar, after its keys: no 双拼 key
const TAKEN: [char; 2] = ['<', '>'];

/// [typed] with what was taken off the bar for its keys said after them, as [`ShuangpinParts`] reads it: `nf<niu>nf`.
pub fn with_taken(typed: &str, pins: &[Pin]) -> String {
    let mut out = String::new();
    for (i, c) in typed.chars().enumerate() {
        out.push(c);
        if let Some(p) = pins.iter().find(|p| p.at + p.keys == i + 1) {
            out.push(TAKEN[0]);
            out.push_str(&String::from_utf16_lossy(&p.spelling));
            out.push(TAKEN[1]);
        }
    }
    out
}

fn taken_in(said: &str) -> (String, Vec<Pin>) {
    let mut keys = String::new();
    let mut pins = Vec::new();
    for (i, part) in said.split(TAKEN[0]).enumerate() {
        let typed = match part.split_once(TAKEN[1]).filter(|_| i > 0) {
            Some((spelling, rest)) => {
                // an initial for its own key, a syllable for two
                let n = if split_spelling(spelling).is_some() { 2 } else { 1 };
                pins.push(Pin { at: keys.len().saturating_sub(n), keys: n, spelling: u16s(spelling) });
                rest
            }
            None => part,
        };
        keys.push_str(typed);
    }
    (keys, pins)
}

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
        let (keys, pins) = taken_in(keys);
        let graph = segmenter.segment(&keys);
        let reads = |edge: usize, i: usize| {
            let m = graph.matches(edge);
            let spelling = syllables().spelling(m.syllables[i]);
            m.flags[i] == 0
                && pins.iter().filter(|p| p.at == graph.from(edge)).all(|p| {
                    let whole =
                        if p.keys > 1 { Some(spelling) } else { split_spelling(spelling).map(|(init, _)| init) };
                    whole.is_some_and(|s| u16s(s) == p.spelling)
                })
        };
        let exact =
            |edge: usize| graph.kind(edge) == Kind::Syllable && (0..graph.matches(edge).len()).any(|i| reads(edge, i));
        // only ways on to the end are walked: a last key that ends no syllable (half the time while typing) costs
        // nothing
        let end = graph.end();
        let mut reaches = vec![false; end + 1];
        reaches[end] = true;
        for at in (0..end).rev() {
            reaches[at] = graph.edges(at).any(|e| exact(e) && reaches[graph.to(e)]);
        }
        let mut out = Vec::new();
        type Reads<'a> = &'a dyn Fn(usize, usize) -> bool;
        fn walk(graph: &SyllableGraph, reads: Reads, reaches: &[bool], at: usize, spelt: &str, out: &mut Vec<String>) {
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
                for (i, &syllable) in m.syllables.iter().enumerate() {
                    if reads(edge, i) {
                        walk(
                            graph,
                            reads,
                            reaches,
                            graph.to(edge),
                            &format!("{spelt}{}", syllables().spelling(syllable)),
                            out,
                        );
                    }
                }
            }
        }
        if reaches[0] {
            walk(&graph, &reads, &reaches, 0, "", &mut out);
        }
        out
    }

    // each syllable as long as it goes (xian, not xi an); a place that leads nowhere is tried once, or the cuts
    // multiply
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

    fn read(&self, typed: &str) -> String {
        // a key fixed as a letter is no part, and the keys after it alone would spell other characters
        if typed.encode_utf16().any(|c| taken_letter(c).is_some()) {
            return String::new();
        }
        typed.chars().filter(|&c| c.is_ascii_lowercase() || c == ';' || TAKEN.contains(&c)).collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    // the table's keys are full pinyin; the colliding ones as the real table has them
    const TABLE: [(&str, &[&str]); 12] = [
        ("niuniuniu", &["犇"]),
        ("shuishuishui", &["淼"]),
        ("dingding", &["玎"]),
        ("yiee", &["艹"]),
        ("yie", &["十"]),
        ("yuee", &["用"]),
        ("yue", &["鳄"]),
        ("yieeyi", &["卝"]),
        ("ejue", &["𠜱"]),
        ("shane", &["𢁒"]),
        ("haha", &["甲", "乙"]),
        ("papa", &["丙", "丁"]),
    ];

    struct Base;

    impl PartsLookup for Base {
        fn of(&self, letters: &str) -> Vec<(String, String)> {
            let chars = TABLE.iter().find(|(k, _)| *k == letters).map_or(&[][..], |(_, chars)| chars);
            chars.iter().map(|c| (c.to_string(), letters.to_string())).collect()
        }
    }

    fn scheme(name: &str) -> &'static ShuangpinScheme {
        ShuangpinScheme::named(name).unwrap()
    }

    fn parts(name: &str) -> ShuangpinParts<'static, Base> {
        ShuangpinParts::new(scheme(name), Base)
    }

    fn keys(name: &str, of: &[&str]) -> String {
        of.iter().map(|s| scheme(name).encode(syllables().id(s)).unwrap()).collect()
    }

    fn chars(p: &ShuangpinParts<Base>, typed: &str) -> Vec<String> {
        p.of(typed).into_iter().map(|(c, _)| c).collect()
    }

    // @Uat("SP-80")
    #[test]
    fn only_parts_full_pinyin_alone_reads_are_spelt_out() {
        let p = parts("ZIRANMA");
        assert_eq!(p.spelling("niuniuniu").unwrap(), ["niu", "niu", "niu"]);
        assert_eq!(p.spelling("dingding").unwrap(), ["ding", "ding"]);
        // the scheme's keys read them, or read parts too: shown as the scheme reads
        for typed in ["nqnqnq", "yiee", "nihao", ""] {
            assert_eq!(p.spelling(typed), None, "{typed}");
        }
        assert_eq!(Base.spelling("niuniuniu"), None);
    }

    // @Uat("SP-106")
    #[test]
    fn keys_with_a_letter_taken_off_the_bar_spell_no_parts() {
        let p = parts("LUAN17");
        let typed = keys("LUAN17", &["ha", "ha"]);
        assert!(!p.of(&p.read(&typed)).is_empty());
        assert!(p.of(&p.read(&format!("ＧＤ{typed}"))).is_empty());
        assert!(p.of(&p.read(&format!("{typed}Ｈ"))).is_empty());
    }

    // @Uat("SP-83")
    #[test]
    fn a_code_read_both_ways_puts_the_schemes_reading_first() {
        for name in ["ZIRANMA", "XIAOHE"] {
            let p = parts(name);
            assert_eq!(chars(&p, "yiee"), ["十", "艹"], "{name}");
            assert_eq!(chars(&p, "yuee"), ["鳄", "用"], "{name}");
            // yi e yi spells nothing: full pinyin's alone
            assert_eq!(chars(&p, "yieeyi"), ["卝"], "{name}");
        }
        // 首道's sh is e, its e alone ue
        assert_eq!(chars(&parts("SHOUDAO"), "ejue"), ["𢁒", "𠜱"]);
        // the hint is the character's own
        let hinted = [("十", "yie"), ("艹", "yiee")].map(|(c, h)| (c.to_string(), h.to_string()));
        assert_eq!(parts("ZIRANMA").of("yiee"), hinted);
    }

    // @Uat("SP-84")
    #[test]
    fn every_full_keyboard_scheme_reads_its_own_keys_and_full_pinyin() {
        for name in ["ZIRANMA", "XIAOHE", "MICROSOFT", "SHOUDAO"] {
            let p = parts(name);
            assert_eq!(chars(&p, &keys(name, &["niu"; 3])), ["犇"], "{name}");
            assert_eq!(chars(&p, &keys(name, &["shui"; 3])), ["淼"], "{name}");
            assert_eq!(chars(&p, "shuishuishui"), ["淼"], "{name}");
        }
        assert_eq!(keys("ZIRANMA", &["niu"; 3]), "nqnqnq");
        // 微软's ing is ;
        assert_eq!(chars(&parts("MICROSOFT"), "d;d;"), ["玎"]);
    }

    // each lo reads two ways: walking all 2^30 that end nowhere would never finish
    // @Uat("SP-84")
    #[test]
    fn a_long_input_whose_last_key_reads_nothing_is_no_work() {
        let p = parts("ZIRANMA");
        let long = "lo".repeat(30);
        assert!(p.readings(&format!("{long}n")).is_empty());
        assert!(p.of(&format!("{long}n")).is_empty());
        assert_eq!(p.readings(&long).len(), MAX_READINGS);
    }

    #[test]
    fn only_whole_keys_read_as_the_scheme_spells_them() {
        let p = parts("ZIRANMA");
        assert_eq!(p.readings("nqnqnq"), ["niuniuniu"]);
        // a key alone at the end is no syllable
        for typed in ["nqn", ""] {
            assert!(p.readings(typed).is_empty(), "{typed}");
        }
        // 小鹤's jv is ju mistyped: no reading here
        assert!(parts("XIAOHE").readings("jv").is_empty());
    }

    // xian is xian or xi an: the 2^25 cuts of a spelling that ends in no syllable would never finish
    #[test]
    fn a_spelling_that_ends_in_no_syllable_is_no_work() {
        struct Any;
        impl PartsLookup for Any {
            fn of(&self, letters: &str) -> Vec<(String, String)> {
                vec![("口".into(), letters.into())]
            }
        }
        let p = ShuangpinParts::new(scheme("ZIRANMA"), Any);
        assert_eq!(p.spelling("niuniu").unwrap(), ["niu", "niu"]);
        assert_eq!(p.spelling(&("xian".repeat(25) + "q")), None);
    }

    // 乱序17's H is h and p both: haha and papa are one key string
    // @Uat("SP-89")
    #[test]
    fn luan17s_two_initial_keys_offer_each_spellings_commonest_before_any_rarer() {
        let typed = keys("LUAN17", &["ha", "ha"]);
        assert_eq!(typed, keys("LUAN17", &["pa", "pa"]));
        let mut got = chars(&parts("LUAN17"), &typed);
        assert_eq!(got.len(), 4);
        got[..2].sort();
        got[2..].sort();
        assert_eq!(got, ["丙", "甲", "丁", "乙"]);
    }
}
