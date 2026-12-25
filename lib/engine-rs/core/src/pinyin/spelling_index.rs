// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::Fuzzy;
use super::corrections::{Shorts, one_short};
use super::flags::{COMPLETION, FIXED, FUZZY, NEIGHBOUR, SWAP_IN, SWAP_OUT, TYPO};
use super::syllables;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, OnceLock};

/// Syllables a spelling reaches, by id ascending, each with its [flags](super::flags).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SyllableMatches {
    pub syllables: Vec<i32>,
    pub flags: Vec<i32>,
}

impl SyllableMatches {
    pub(crate) fn of(m: &BTreeMap<i32, i32>) -> Self {
        SyllableMatches { syllables: m.keys().copied().collect(), flags: m.values().copied().collect() }
    }

    pub fn len(&self) -> usize {
        self.syllables.len()
    }

    pub fn is_empty(&self) -> bool {
        self.syllables.is_empty()
    }

    /// The flags [`goes_on`](super::flags::goes_on) asks of, the same for all of an edge's.
    #[inline]
    pub(crate) fn fixing(&self) -> i32 {
        self.flags.first().map_or(0, |f| f & (FIXED | SWAP_OUT | SWAP_IN))
    }

    /// Not only a typo: a syllable as typed.
    pub fn any_whole(&self) -> bool {
        self.flags.iter().any(|f| f & TYPO == 0)
    }

    /// The index of [syllable], or -1.
    pub fn index_of(&self, syllable: i32) -> i32 {
        self.syllables.binary_search(&syllable).map_or(-1, |i| i as i32)
    }

    /// Every flag with [flag] added.
    pub fn with(&self, flag: i32) -> Self {
        SyllableMatches { syllables: self.syllables.clone(), flags: self.flags.iter().map(|f| f | flag).collect() }
    }

    /// Exact ones first: by flags, ties in syllable order.
    pub fn by_flags(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.len()).collect();
        order.sort_by_key(|&i| self.flags[i]);
        order
    }
}

/// A trie of every spelling (`engine/pinyin/SpellingIndex.kt`): per node the syllables spelt exactly there, an
/// initial's alone (简拼), and what longer spellings below it reach. Built once per setting; nodes
/// breadth-first, children by letter, so the one over edge e is node e + 1. The match sets live in [arena], each once,
/// and are named by index, 0 being none. Some 16,000 nodes whatever the settings, so u16 counts them.
pub struct SpellingIndex {
    child_start: Vec<u16>,
    child_char: Vec<u8>,
    matches: Vec<u16>,
    extensions: Vec<u16>,
    initials: Vec<u16>,
    slips: Vec<u16>,
    /// The match sets, named by index (0 for none); shared with the graphs made from it.
    pub arena: Arc<[SyllableMatches]>,
    short: OnceLock<Shorts>,
}

pub(crate) const INITIALS: [&str; 23] = [
    "b", "p", "m", "f", "d", "t", "n", "l", "g", "k", "h", "j", "q", "x", "r", "z", "c", "s", "y", "w", "zh", "ch",
    "sh",
];
// whose u is ü, so typed v too
pub(crate) const U_IS_V: [&str; 4] = ["j", "q", "x", "y"];

/// Initial (empty for a, ai, er) and final; None if not initial plus final (m, ng, Latin letters).
pub fn split(spelling: &str) -> Option<(&str, &str)> {
    if matches!(spelling, "m" | "n" | "ng" | "r") || spelling.as_bytes()[0].is_ascii_uppercase() {
        return None;
    }
    let init =
        INITIALS.iter().rev().find(|i| spelling.starts_with(**i) && spelling.len() > i.len()).copied().unwrap_or("");
    Some((init, &spelling[init.len()..]))
}

/// [initials], each initial's syllables as one taken off the column reads them: z, c and s read zh, ch and sh too, as a
/// typed one does; s even on a key that types a, which one taken does not.
pub(crate) fn z_reads_zh(initials: &mut HashMap<String, BTreeMap<i32, i32>>) {
    for (z, zh) in [("z", "zh"), ("c", "ch"), ("s", "sh")] {
        let more = initials.get(zh).cloned().unwrap_or_default();
        let own = initials.entry(z.to_string()).or_default();
        more.into_iter().for_each(|(id, flags)| keep_best(own, id, flags));
    }
}

/// Fewer flags win: an exact spelling beats a fuzzy one beats a typo.
pub(crate) fn keep_best(into: &mut BTreeMap<i32, i32>, syllable: i32, flags: i32) {
    match into.get(&syllable) {
        Some(&old) if flags >= old => {}
        _ => {
            into.insert(syllable, flags);
        }
    }
}

// Typo.GN, ON and V, in that order: zhagn for zhang, zhon for zhong, ju for jv
fn typos(init: &str, fin: &str) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(stem) = fin.strip_suffix("ng") {
        out.push(format!("{init}{stem}gn"));
    }
    if fin.ends_with("ong") {
        out.push(format!("{init}{}", &fin[..fin.len() - 1]));
    }
    if U_IS_V.contains(&init) && fin.starts_with('u') {
        out.push(format!("{init}v{}", &fin[1..]));
    }
    out
}

struct BuildNode {
    children: BTreeMap<u8, usize>,
    matches: BTreeMap<i32, i32>,
    slips: BTreeMap<i32, i32>,
}

fn build_node() -> BuildNode {
    BuildNode { children: BTreeMap::new(), matches: BTreeMap::new(), slips: BTreeMap::new() }
}

/// [part] itself, then its partner under each rule, flagged fuzzy (`SpellingIndex.variants`).
pub(crate) fn variants(part: &str, rules: &[Fuzzy]) -> Vec<(String, i32)> {
    let mut out = vec![(part.to_string(), 0)];
    out.extend(rules.iter().filter_map(|r| r.partner(part)).map(|p| (p.to_string(), FUZZY)));
    out
}

/// Also `lue` for `lve`: both standard.
pub(crate) fn finals(fin: &str, rules: &[Fuzzy]) -> Vec<(String, i32)> {
    let mut out = variants(fin, rules);
    if fin == "ve" {
        out.push(("ue".to_string(), 0));
    }
    out
}

/// With no initial the final is the syllable, so a partner that is no syllable (ou's u) spells nothing.
pub(crate) fn finals_after(init: &str, fin: &str, rules: &[Fuzzy]) -> Vec<(String, i32)> {
    let mut out = finals(fin, rules);
    out.retain(|(f, _)| !init.is_empty() || syllables().id(f) >= 0);
    out
}

/// One-letter substitutions of [spelling], two letters or more (`SpellingIndex.slips`).
fn slips_of(spelling: &str) -> Vec<String> {
    let b = spelling.as_bytes();
    if b.len() < 2 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for at in 0..b.len() {
        for c in b'a'..=b'z' {
            if c != b[at] {
                let mut v = b.to_vec();
                v[at] = c;
                out.push(String::from_utf8(v).unwrap());
            }
        }
    }
    out
}

impl SpellingIndex {
    /// How many indexes and nine-key tables are kept, each per settings.
    pub const MEMO: usize = 4;

    pub const ROOT: i32 = 0;

    /// `SpellingIndex(fuzzy, typos, neighbours)`: every syllable's spellings, fuzzy partners, with [typos] common
    /// slips, with [neighbours] one-letter substitutions as [slip](Self::slip)s.
    pub fn new(fuzzy: &[Fuzzy], typos_on: bool, neighbours: bool) -> Self {
        let syl = syllables();
        let mut nodes = vec![build_node()];
        fn node(nodes: &mut Vec<BuildNode>, key: &str) -> usize {
            let mut n = 0;
            for c in key.bytes() {
                n = match nodes[n].children.get(&c) {
                    Some(&x) => x,
                    None => {
                        nodes.push(build_node());
                        let x = nodes.len() - 1;
                        nodes[n].children.insert(c, x);
                        x
                    }
                };
            }
            n
        }
        let on_initial: Vec<Fuzzy> = fuzzy.iter().copied().filter(|f| f.on_initial()).collect();
        let mut by_initial: HashMap<String, BTreeMap<i32, i32>> = HashMap::new();
        for id in 0..syl.count() as i32 {
            let spelling = syl.spelling(id);
            let Some((init, fin)) = split(spelling) else {
                let n = node(&mut nodes, spelling);
                keep_best(&mut nodes[n].matches, id, 0);
                continue;
            };
            let final_rules: Vec<Fuzzy> =
                fuzzy.iter().copied().filter(|f| !f.on_initial() && f.applies_after(init)).collect();
            for (i, i_flags) in variants(init, &on_initial) {
                let key = if i.is_empty() { spelling[..1].to_string() } else { i.clone() };
                keep_best(by_initial.entry(key).or_default(), id, i_flags | COMPLETION);
                // as an initial, z also stands for zh (zg 中国)
                if i.len() == 2 && i.as_bytes()[1] == b'h' {
                    keep_best(by_initial.entry(i[..1].to_string()).or_default(), id, i_flags | COMPLETION);
                }
                // with no initial ou's partner u is none
                for (f, f_flags) in finals(fin, &final_rules) {
                    if i.is_empty() && syl.id(&f) < 0 {
                        continue;
                    }
                    let flags = i_flags | f_flags;
                    let n = node(&mut nodes, &format!("{i}{f}"));
                    keep_best(&mut nodes[n].matches, id, flags);
                    if typos_on {
                        for t in typos(&i, &f) {
                            let n = node(&mut nodes, &t);
                            keep_best(&mut nodes[n].matches, id, flags | TYPO);
                        }
                    }
                }
            }
        }
        if neighbours {
            for id in 0..syl.count() as i32 {
                let Some((init, fin)) = split(syl.spelling(id)) else { continue };
                for (f, _) in finals(fin, &[]) {
                    for key in slips_of(&format!("{init}{f}")) {
                        let n = node(&mut nodes, &key);
                        keep_best(&mut nodes[n].slips, id, NEIGHBOUR);
                    }
                }
            }
        }
        // breadth-first, children by letter
        let mut order = vec![0usize];
        let mut next = 0;
        while next < order.len() {
            let n = order[next];
            next += 1;
            order.extend(nodes[n].children.values().copied());
        }
        let count = |n: usize| u16::try_from(n).expect("a spelling index past 65,535");
        let mut child_start = Vec::with_capacity(order.len() + 1);
        let mut child_char = Vec::with_capacity(order.len());
        for &n in &order {
            child_start.push(count(child_char.len()));
            child_char.extend(nodes[n].children.keys().copied());
        }
        child_start.push(count(child_char.len()));
        // most one-letter slips reach the same few syllables: 16,000 sets, 2,400 of them distinct
        let mut arena = vec![SyllableMatches::default()];
        let mut known: HashMap<SyllableMatches, u16> = HashMap::new();
        let mut put = |m: &BTreeMap<i32, i32>| -> u16 {
            if m.is_empty() {
                return 0;
            }
            *known.entry(SyllableMatches::of(m)).or_insert_with_key(|set| {
                arena.push(set.clone());
                count(arena.len() - 1)
            })
        };
        let matches: Vec<u16> = order.iter().map(|&n| put(&nodes[n].matches)).collect();
        // every syllable spelt at or below a node, as a completion where it is not spelt whole there
        let mut below: Vec<BTreeMap<i32, i32>> = vec![BTreeMap::new(); order.len()];
        for i in (0..order.len()).rev() {
            let mut b = BTreeMap::new();
            for (&s, &f) in &nodes[order[i]].matches {
                keep_best(&mut b, s, f | COMPLETION);
            }
            for e in child_start[i]..child_start[i + 1] {
                for (&s, &f) in &below[e as usize + 1] {
                    keep_best(&mut b, s, f);
                }
            }
            below[i] = b;
        }
        let extensions: Vec<u16> = (0..order.len())
            .map(|i| {
                let mut beyond = BTreeMap::new();
                for e in child_start[i]..child_start[i + 1] {
                    for (&s, &f) in &below[e as usize + 1] {
                        if nodes[order[i]].matches.get(&s) != Some(&0) {
                            keep_best(&mut beyond, s, f);
                        }
                    }
                }
                put(&beyond)
            })
            .collect();
        let mut idx = SpellingIndex {
            child_start,
            child_char,
            matches,
            extensions,
            initials: vec![0; order.len()],
            slips: Vec::new(),
            arena: Arc::from(Vec::new()),
            short: OnceLock::new(),
        };
        let mut initials = vec![0; order.len()];
        // each key is a node of its own, so the map's order does not matter
        for (key, syls) in &by_initial {
            let mut n: i32 = Self::ROOT;
            for c in key.bytes() {
                n = if n < 0 { -1 } else { idx.child(n, c) };
            }
            if n >= 0 {
                initials[n as usize] = put(syls);
            }
        }
        idx.initials = initials;
        idx.slips = order.iter().map(|&n| put(&nodes[n].slips)).collect();
        idx.arena = Arc::from(arena);
        idx
    }

    /// [node]'s child by letter [c], or -1.
    #[inline]
    pub fn child(&self, node: i32, c: u8) -> i32 {
        let n = node as usize;
        for i in self.child_start[n]..self.child_start[n + 1] {
            if self.child_char[i as usize] == c {
                return i as i32 + 1;
            }
        }
        -1
    }

    /// Syllables spelt exactly at [node]: an arena index, 0 for none.
    #[inline]
    pub fn matches(&self, node: i32) -> u32 {
        self.matches[node as usize] as u32
    }

    /// An initial's syllables where [node] spells one alone.
    #[inline]
    pub fn initial(&self, node: i32) -> u32 {
        self.initials[node as usize] as u32
    }

    /// Syllables spelt only further on.
    #[inline]
    pub fn extensions(&self, node: i32) -> u32 {
        self.extensions[node as usize] as u32
    }

    /// Syllables spelt with one letter substituted ([NEIGHBOUR]); may include the key's own (lve/lue), which the
    /// segmenter drops. Never a completion.
    #[inline]
    pub fn slip(&self, node: i32) -> u32 {
        self.slips[node as usize] as u32
    }

    /// Every spelling with a syllable, one letter short.
    pub(super) fn short(&self) -> &Shorts {
        self.short.get_or_init(|| {
            let mut all = Vec::new();
            let mut left = vec![(Self::ROOT, Vec::new())];
            while let Some((node, keys)) = left.pop() {
                let m = self.of(self.matches(node));
                if m.any_whole() {
                    all.push((keys.clone(), m));
                }
                for c in b'a'..=b'z' {
                    let child = self.child(node, c);
                    if child >= 0 {
                        left.push((child, [&keys[..], &[c as u16]].concat()));
                    }
                }
            }
            one_short(all.into_iter())
        })
    }

    pub fn of(&self, matches: u32) -> &SyllableMatches {
        &self.arena[matches as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spelt(index: &SpellingIndex, s: &str) -> Vec<String> {
        let mut n = SpellingIndex::ROOT;
        for c in s.bytes() {
            n = index.child(n, c);
            if n < 0 {
                return vec![];
            }
        }
        let m = index.of(index.matches(n));
        m.syllables
            .iter()
            .zip(&m.flags)
            .map(|(&s, &f)| format!("{}{}", syllables().spelling(s), if f != 0 { "~" } else { "" }))
            .collect()
    }

    #[test]
    fn spells_syllables_and_typos() {
        let on = SpellingIndex::new(&[], true, false);
        assert_eq!(spelt(&on, "zhong"), ["zhong"]);
        assert_eq!(spelt(&on, "zhagn"), ["zhang~"]);
        assert_eq!(spelt(&on, "lue"), ["lve"]);
        assert_eq!(spelt(&on, "lve"), ["lve"]);
        let off = SpellingIndex::new(&[], false, false);
        assert!(spelt(&off, "zhagn").is_empty());
        assert_eq!(split("zhuang"), Some(("zh", "uang")));
        assert_eq!(split("er"), Some(("", "er")));
        assert_eq!(split("ng"), None);
    }

    #[test]
    fn reads_fuzzy_pairs_and_slips() {
        let f = SpellingIndex::new(&[Fuzzy::ZZh, Fuzzy::AnAng, Fuzzy::UOu], true, true);
        assert_eq!(spelt(&f, "zan"), ["zan", "zang~", "zhan~", "zhang~"]);
        assert_eq!(spelt(&f, "jou"), Vec::<String>::new());
        assert_eq!(spelt(&f, "dou"), ["dou", "du~"]);
        let mut n = SpellingIndex::ROOT;
        for c in b"hap" {
            n = f.child(n, *c);
        }
        assert!(f.of(f.slip(n)).syllables.contains(&syllables().id("hao")));
    }

    #[test]
    fn keeps_each_match_set_once() {
        let all = SpellingIndex::new(&Fuzzy::ALL, true, true);
        assert!(all.arena.len() < 4000, "{} sets", all.arena.len());
    }
}
