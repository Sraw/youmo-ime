// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::flags::{COMPLETION, TYPO};
use super::syllables;
use std::collections::{BTreeMap, HashMap};

/// Syllables a spelling reaches, by id ascending, each with its [flags](super::flags).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyllableMatches {
    pub syllables: Vec<i32>,
    pub flags: Vec<i32>,
}

impl SyllableMatches {
    fn of(m: &BTreeMap<i32, i32>) -> Self {
        SyllableMatches { syllables: m.keys().copied().collect(), flags: m.values().copied().collect() }
    }

    pub fn len(&self) -> usize {
        self.syllables.len()
    }

    pub fn is_empty(&self) -> bool {
        self.syllables.is_empty()
    }

    /// Not only a typo: a syllable as typed.
    pub fn any_whole(&self) -> bool {
        self.flags.iter().any(|f| f & TYPO == 0)
    }
}

/// A trie of every spelling (`engine/pinyin/SpellingIndex.kt`): per node the syllables spelt exactly there, an
/// initial's alone (简拼), and what longer spellings below it reach. Built once per setting; nodes
/// breadth-first, children by letter. The match sets live in [arena] and are named by index, 0 being none.
pub struct SpellingIndex {
    child_start: Vec<u32>,
    child_char: Vec<u8>,
    child_node: Vec<u32>,
    matches: Vec<u32>,
    extensions: Vec<u32>,
    initials: Vec<u32>,
    pub arena: Vec<SyllableMatches>,
}

const INITIALS: [&str; 23] = [
    "b", "p", "m", "f", "d", "t", "n", "l", "g", "k", "h", "j", "q", "x", "r", "z", "c", "s", "y", "w", "zh", "ch",
    "sh",
];
// whose u is ü, so typed v too
const U_IS_V: [&str; 4] = ["j", "q", "x", "y"];

/// Initial (empty for a, ai, er) and final; None if not initial plus final (m, ng, Latin letters).
pub(crate) fn split(spelling: &str) -> Option<(&str, &str)> {
    if matches!(spelling, "m" | "n" | "ng" | "r") || spelling.as_bytes()[0].is_ascii_uppercase() {
        return None;
    }
    let init =
        INITIALS.iter().rev().find(|i| spelling.starts_with(**i) && spelling.len() > i.len()).copied().unwrap_or("");
    Some((init, &spelling[init.len()..]))
}

fn keep_best(into: &mut BTreeMap<i32, i32>, syllable: i32, flags: i32) {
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
}

impl SpellingIndex {
    pub const ROOT: i32 = 0;

    /// No fuzzy pairs, no neighbours: `SpellingIndex.of(emptySet(), typos, false)`.
    pub fn new(typos_on: bool) -> Self {
        let syl = syllables();
        let mut nodes = vec![BuildNode { children: BTreeMap::new(), matches: BTreeMap::new() }];
        fn node(nodes: &mut Vec<BuildNode>, key: &str) -> usize {
            let mut n = 0;
            for c in key.bytes() {
                n = match nodes[n].children.get(&c) {
                    Some(&x) => x,
                    None => {
                        nodes.push(BuildNode { children: BTreeMap::new(), matches: BTreeMap::new() });
                        let x = nodes.len() - 1;
                        nodes[n].children.insert(c, x);
                        x
                    }
                };
            }
            n
        }
        let mut by_initial: HashMap<String, BTreeMap<i32, i32>> = HashMap::new();
        for id in 0..syl.count() as i32 {
            let spelling = syl.spelling(id);
            let Some((init, fin)) = split(spelling) else {
                let n = node(&mut nodes, spelling);
                keep_best(&mut nodes[n].matches, id, 0);
                continue;
            };
            let key = if init.is_empty() { spelling[..1].to_string() } else { init.to_string() };
            keep_best(by_initial.entry(key).or_default(), id, COMPLETION);
            if init.len() == 2 && init.as_bytes()[1] == b'h' {
                keep_best(by_initial.entry(init[..1].to_string()).or_default(), id, COMPLETION);
            }
            // lüe is spelt lve and lue alike
            let mut finals = vec![fin.to_string()];
            if fin == "ve" {
                finals.push("ue".to_string());
            }
            for f in finals {
                if init.is_empty() && syl.id(&f) < 0 {
                    continue;
                }
                let n = node(&mut nodes, &format!("{init}{f}"));
                keep_best(&mut nodes[n].matches, id, 0);
                if typos_on {
                    for t in typos(init, &f) {
                        let n = node(&mut nodes, &t);
                        keep_best(&mut nodes[n].matches, id, TYPO);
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
        let mut index = vec![0u32; nodes.len()];
        for (i, &n) in order.iter().enumerate() {
            index[n] = i as u32;
        }
        let mut child_start = vec![0u32; order.len() + 1];
        let mut child_char = Vec::with_capacity(order.len());
        let mut child_node = Vec::with_capacity(order.len());
        for (i, &n) in order.iter().enumerate() {
            child_start[i] = child_char.len() as u32;
            for (&c, &child) in &nodes[n].children {
                child_char.push(c);
                child_node.push(index[child]);
            }
        }
        child_start[order.len()] = child_char.len() as u32;
        let mut arena = vec![SyllableMatches::default()];
        let mut put = |m: &BTreeMap<i32, i32>| -> u32 {
            arena.push(SyllableMatches::of(m));
            (arena.len() - 1) as u32
        };
        let matches: Vec<u32> =
            order.iter().map(|&n| if nodes[n].matches.is_empty() { 0 } else { put(&nodes[n].matches) }).collect();
        // every syllable spelt at or below a node, as a completion where it is not spelt whole there
        let mut below: Vec<BTreeMap<i32, i32>> = vec![BTreeMap::new(); order.len()];
        for i in (0..order.len()).rev() {
            let mut b = BTreeMap::new();
            for (&s, &f) in &nodes[order[i]].matches {
                keep_best(&mut b, s, f | COMPLETION);
            }
            for e in child_start[i]..child_start[i + 1] {
                for (&s, &f) in &below[child_node[e as usize] as usize] {
                    keep_best(&mut b, s, f);
                }
            }
            below[i] = b;
        }
        let extensions: Vec<u32> = (0..order.len())
            .map(|i| {
                let mut beyond = BTreeMap::new();
                for e in child_start[i]..child_start[i + 1] {
                    for (&s, &f) in &below[child_node[e as usize] as usize] {
                        if nodes[order[i]].matches.get(&s) != Some(&0) {
                            keep_best(&mut beyond, s, f);
                        }
                    }
                }
                if beyond.is_empty() { 0 } else { put(&beyond) }
            })
            .collect();
        let mut idx = SpellingIndex {
            child_start,
            child_char,
            child_node,
            matches,
            extensions,
            initials: vec![0; order.len()],
            arena: Vec::new(),
        };
        let mut initials = vec![0u32; order.len()];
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
        idx.arena = arena;
        idx
    }

    /// [node]'s child by letter [c], or -1.
    #[inline]
    pub fn child(&self, node: i32, c: u8) -> i32 {
        let n = node as usize;
        for i in self.child_start[n]..self.child_start[n + 1] {
            if self.child_char[i as usize] == c {
                return self.child_node[i as usize] as i32;
            }
        }
        -1
    }

    /// Syllables spelt exactly at [node]: an arena index, 0 for none.
    #[inline]
    pub fn matches(&self, node: i32) -> u32 {
        self.matches[node as usize]
    }

    /// An initial's syllables where [node] spells one alone.
    #[inline]
    pub fn initial(&self, node: i32) -> u32 {
        self.initials[node as usize]
    }

    /// Syllables spelt only further on.
    #[inline]
    pub fn extensions(&self, node: i32) -> u32 {
        self.extensions[node as usize]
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
        let on = SpellingIndex::new(true);
        assert_eq!(spelt(&on, "zhong"), ["zhong"]);
        assert_eq!(spelt(&on, "zhagn"), ["zhang~"]);
        assert_eq!(spelt(&on, "lue"), ["lve"]);
        assert_eq!(spelt(&on, "lve"), ["lve"]);
        let off = SpellingIndex::new(false);
        assert!(spelt(&off, "zhagn").is_empty());
        assert_eq!(split("zhuang"), Some(("zh", "uang")));
        assert_eq!(split("er"), Some(("", "er")));
        assert_eq!(split("ng"), None);
    }
}
