// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Candidates as lines, the format ime-eval's `decode-dump` writes for the Kotlin decoder: the two engines'
//! outputs compare byte for byte (`parity/`, specs/rust-engine.md).
//!
//! An input list is a script. A line is an input to decode: `input`, then optionally a tab and the words
//! before (`prev2,prev` as ids), a tab and a touch per key (`Touch` text, `-` for none, space-separated), a tab
//! and further asks of the same decode (`w<n>` more words, `m<n>` more sentences, `a<from>,<to>` words between,
//! `s<to>` start words), a tab and a tap place per key (comma-separated, `n` for none). A line starting with
//! `@` sets how what follows is decoded, and is echoed: `@typos`, `@neighbours`, `@latin`, `@incremental`,
//! `@whole`, `@tones` (1 to 5 as tone codes, not on pinyin keys), `@abbreviations` with `on` or `off`; `@fuzzy`
//! and `@coarse` with a comma-separated list or `-`; `@shuangpin` with a scheme's name or `-` for full pinyin;
//! `@keys` with `nine`, `g14`, `g18`, `ninesp`, `zhuyin`, `dachen`, `nine:<8 groups>` or `custom:<groups>`
//! (comma-separated, `_` for a space) or `-`, and with `@shuangpin`, 双拼 on those keys; `@prior` with
//! `name=value,...` over the data's word layers or `-`; `@user <text> <syllables joined by '> <count> <flags>` (flags
//! `c` chosen, `b` blocked, `s` start only, `m` merged, `-` none), `@count <id> <count>`, `@chosen <id>`,
//! `@block <id>` and `@user -` to clear them all.

use crate::data::{ModelScorer, NO_WORD, PinyinData, Trigrams, Vocabulary, java_min0};
use crate::lattice::{CoarseWords, Decoder, DecoderParts, Decoding, LayerPrior, StartWords, UserWords, WordScorer};
use crate::pinyin::{
    Fuzzy, GroupedShuangpinSegmenter, LatinSource, LatinWords, NineKeyLetters, PinyinSegmenter, Segmenter,
    ShuangpinScheme, ShuangpinSegmenter, T9Segmenter, Touch, ZhuyinKeys, syllables,
};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

fn joined<T: ToString>(values: &[T]) -> String {
    values.iter().map(T::to_string).collect::<Vec<_>>().join(",")
}

/// `#input`, then a line per sentence (`S`) and per first word (`W`); scores as their float bits.
pub fn write(out: &mut String, input: &str, decoding: &Decoding) {
    // writing to a String does not fail
    let _ = writeln!(out, "#{input}");
    for (i, c) in decoding.sentences.iter().enumerate() {
        let _ =
            writeln!(out, "S\t{i}\t{}\t{:08x}\t{}\t{}", c.text, c.score.to_bits(), joined(&c.words), joined(&c.ends));
    }
    write_words(out, 'W', &decoding.words);
}

fn write_words(out: &mut String, tag: char, words: &[crate::Candidate]) {
    for (i, c) in words.iter().enumerate() {
        let _ = writeln!(out, "{tag}\t{i}\t{}\t{}\t{:08x}\t{}", c.text, c.end, c.score.to_bits(), joined(&c.words));
    }
}

/// ime-eval's `DecodeDump.run`: the script's inputs decoded as its settings say, typos [typos] until one sets it.
pub fn run(data: &PinyinData, script: &[&str], typos: bool, out: &mut String) {
    let mut config = Config { typos, ..Config::default() };
    let mut inputs: Vec<&str> = Vec::new();
    for line in script.iter().map(|l| l.trim()) {
        if let Some(directive) = line.strip_prefix('@') {
            decode(data, &config, &inputs, out);
            inputs.clear();
            config.set(directive);
            let _ = writeln!(out, "{line}");
        } else if !line.is_empty() {
            inputs.push(line);
        }
    }
    decode(data, &config, &inputs, out);
}

#[derive(Clone, Default)]
struct Config {
    typos: bool,
    neighbours: bool,
    latin: bool,
    incremental: bool,
    whole: bool,
    tones: bool,
    // 双拼's lone keys read as initials mid-input: on unless set off
    no_abbreviations: bool,
    // 双拼's 简拼 off: no lone key reads mid-input, and the unpaired slips may be on
    no_initials_alone: bool,
    unpaired_slips: bool,
    shuangpin: Option<String>,
    keys: Option<String>,
    prior: Option<String>,
    fuzzy: Vec<Fuzzy>,
    coarse: Vec<String>,
    users: Vec<Entry>,
    counts: HashMap<i32, f32>,
    chosen: HashSet<i32>,
    blocked: HashSet<i32>,
}

#[derive(Clone)]
struct Entry {
    text: Vec<u16>,
    syllables: Vec<i32>,
    count: f32,
    flags: String,
}

impl Config {
    fn set(&mut self, directive: &str) {
        let mut parts = directive.split(' ');
        let name = parts.next().unwrap_or("");
        let args: Vec<&str> = parts.collect();
        let on = args.first() == Some(&"on");
        let list = |a: Option<&&str>| -> Vec<String> {
            match a {
                Some(&"-") | None => Vec::new(),
                Some(l) => l.split(',').map(String::from).collect(),
            }
        };
        match name {
            "typos" => self.typos = on,
            "neighbours" => self.neighbours = on,
            "latin" => self.latin = on,
            "incremental" => self.incremental = on,
            "whole" => self.whole = on,
            "tones" => self.tones = on,
            "abbreviations" => self.no_abbreviations = !on,
            "initialsalone" => self.no_initials_alone = !on,
            "unpairedslips" => self.unpaired_slips = on,
            "shuangpin" => self.shuangpin = args.first().filter(|s| **s != "-").map(|s| s.to_string()),
            "keys" => self.keys = args.first().filter(|s| **s != "-").map(|s| s.to_string()),
            "prior" => self.prior = args.first().filter(|s| **s != "-").map(|s| s.to_string()),
            "fuzzy" => {
                self.fuzzy = list(args.first()).iter().map(|f| Fuzzy::of_name(f).expect("a fuzzy pair")).collect()
            }
            "coarse" => self.coarse = list(args.first()),
            "user" if args.first() == Some(&"-") => {
                self.users.clear();
                self.counts.clear();
                self.chosen.clear();
                self.blocked.clear();
            }
            "user" => self.users.push(Entry {
                text: args[0].encode_utf16().collect(),
                syllables: args[1].split('\'').map(|s| syllables().id(s)).collect(),
                count: args[2].parse().expect("a count"),
                flags: args[3].to_string(),
            }),
            "count" => {
                self.counts.insert(args[0].parse().expect("an id"), args[1].parse().expect("a count"));
            }
            "chosen" => {
                self.chosen.insert(args[0].parse().expect("an id"));
            }
            "block" => {
                self.blocked.insert(args[0].parse().expect("an id"));
            }
            _ => panic!("no setting @{name}"),
        }
    }
}

/// [score] made lower by [by]: a stand-in for the whole-input and uncounted scorers, which score without user counts.
struct Shifted<'s> {
    base: &'s dyn WordScorer,
    by: f32,
}

impl WordScorer for Shifted<'_> {
    fn context(&self, prev2: i32, prev: i32) -> i64 {
        self.base.context(prev2, prev)
    }

    fn trigrams(&self, context: i64) -> Trigrams {
        self.base.trigrams(context)
    }

    fn score_after(&self, context: i64, trigrams: Trigrams, word: i32) -> f32 {
        java_min0(self.base.score_after(context, trigrams, word) + self.by)
    }
}

pub(crate) fn keyboard(name: &str) -> NineKeyLetters {
    let groups = |list: &str| -> Vec<String> { list.split(',').map(|g| g.replace('_', " ")).collect() };
    match name {
        "nine" => NineKeyLetters::standard().clone(),
        "g14" => NineKeyLetters::g14().clone(),
        "g18" => NineKeyLetters::g18().clone(),
        "ninesp" => NineKeyLetters::nine_sp().clone(),
        "zhuyin" => ZhuyinKeys::nine().clone(),
        "dachen" => ZhuyinKeys::dachen().clone(),
        _ => {
            if let Some(list) = name.strip_prefix("nine:") {
                let g = groups(list);
                NineKeyLetters::of(&g.iter().map(String::as_str).collect::<Vec<_>>())
            } else if let Some(list) = name.strip_prefix("custom:") {
                let g = groups(list);
                NineKeyLetters::custom(&g.iter().map(String::as_str).collect::<Vec<_>>())
            } else {
                panic!("no keyboard {name}")
            }
        }
    }
}

// a made-up rule both engines' dumps share, as the zhuyin keyboards' readings would answer
fn tone_allows(code_point: u32, syllable: i32, tone: i32) -> bool {
    (code_point as i64 + syllable as i64 + tone as i64) % 3 != 0
}

fn find(vocabulary: &Vocabulary, text: &str) -> i32 {
    (0..vocabulary.size()).find(|&i| vocabulary.word(i) == text).map_or(-1, |i| i as i32)
}

fn decode(data: &PinyinData, config: &Config, inputs: &[&str], out: &mut String) {
    if inputs.is_empty() {
        return;
    }
    let latin_words = LatinWords::of(&data.dictionary);
    let latin: Vec<&dyn LatinSource> = if config.latin { vec![&latin_words] } else { Vec::new() };
    let keys = config.keys.as_deref().map(keyboard);
    let segmenter: Box<dyn Segmenter> = match &config.shuangpin {
        None if keys.is_some() => Box::new(
            T9Segmenter::new(&config.fuzzy, !config.no_abbreviations, keys.as_ref().unwrap(), config.neighbours)
                .with_latin(latin),
        ),
        Some(name) if keys.is_some() => Box::new(
            GroupedShuangpinSegmenter::new(
                ShuangpinScheme::named(name).expect("a 双拼 scheme"),
                keys.as_ref().unwrap(),
                &config.fuzzy,
                !config.no_abbreviations,
            )
            .with_initials_alone(!config.no_initials_alone, config.unpaired_slips)
            .with_neighbours(config.neighbours)
            .with_latin(latin),
        ),
        Some(name) => Box::new(
            ShuangpinSegmenter::new(
                ShuangpinScheme::named(name).expect("a 双拼 scheme"),
                &config.fuzzy,
                config.typos,
                !config.no_abbreviations,
            )
            .with_initials_alone(!config.no_initials_alone, config.unpaired_slips)
            .with_neighbours(config.neighbours)
            .with_latin(latin),
        ),
        None => Box::new(PinyinSegmenter::with(&config.fuzzy, config.typos, config.neighbours).with_latin(latin)),
    };
    let model = ModelScorer(&data.model);
    let prior = config.prior.as_ref().map(|spec| LayerPrior::parse(&data.layers, spec, &[], None).expect("a prior"));
    let priored = prior.as_ref().map(|p| p.scorer(&model));
    let scorer: &dyn WordScorer = match &priored {
        Some(p) => p,
        None => &model,
    };
    let whole = Shifted { base: scorer, by: -0.25 };
    let uncounted = Shifted { base: scorer, by: -0.5 };
    let user = ListUserWords::new(config, data.vocabulary.size() as i32);
    let coarse = CoarseWords::of(&config.coarse, |w| find(&data.vocabulary, w));
    let mut parts = DecoderParts::new(&data.dictionary, &data.vocabulary, scorer);
    let has_user = !config.users.is_empty() || !config.counts.is_empty() || !config.chosen.is_empty();
    if has_user || !config.blocked.is_empty() {
        parts.user = Some(&user);
    }
    if !config.coarse.is_empty() {
        parts.coarse = Some(&coarse);
    }
    if config.whole {
        parts.whole = Some(&whole);
        parts.uncounted = Some(&uncounted);
    }
    if config.tones {
        parts.tone_allows = Some(&tone_allows);
    }
    parts.whole_first = segmenter.types_letters();
    let as_typed = |t: &[u16]| segmenter.as_typed(t);
    parts.as_typed = Some(&as_typed);
    let mut decoder = Decoder::new(parts);
    // tone codes on the keyboards that type them: on nine keys 2 to 5 are letters
    let tone_keys = config.tones && keys.as_ref().is_none_or(NineKeyLetters::is_zhuyin);
    for line in inputs {
        let fields: Vec<&str> = line.split('\t').collect();
        let input = fields[0];
        let (prev2, prev) = match fields.get(1).filter(|f| !f.is_empty()) {
            Some(c) => {
                let (a, b) = c.split_once(',').expect("prev2,prev");
                (a.parse().expect("an id"), b.parse().expect("an id"))
            }
            None => (NO_WORD, NO_WORD),
        };
        let typed: Vec<u16> = input
            .encode_utf16()
            .map(|c| if tone_keys && (b'1' as u16..=b'5' as u16).contains(&c) { 0xF8B0 + c - b'1' as u16 } else { c })
            .collect();
        let touches: Option<Vec<Option<Touch>>> = fields.get(2).filter(|f| !f.is_empty()).map(|t| {
            t.split(' ').map(|k| if k == "-" { None } else { Some(Touch::parse(k).expect("a touch")) }).collect()
        });
        let taps: Option<Vec<f32>> = fields
            .get(4)
            .filter(|f| !f.is_empty())
            .map(|t| t.split(',').map(|p| if p == "n" { f32::NAN } else { p.parse().expect("a place") }).collect());
        if !config.incremental {
            decoder.reset();
        }
        let graph = segmenter.segment_touched(&typed, taps.as_deref(), touches.as_deref());
        let decoding = decoder.decode(&graph, prev2, prev);
        write(out, line, &decoding);
        if config.incremental {
            let w = decoder.work();
            let _ = writeln!(out, "K\t{}\t{}\t{}\t{}", w.arcs, w.steps, w.scored, w.first_scored);
        }
        for ask in fields.get(3).into_iter().flat_map(|f| f.split(' ')).filter(|a| !a.is_empty()) {
            let (kind, arg) = ask.split_at(1);
            match kind {
                "w" => write_words(out, 'X', &decoder.words(&graph, prev2, prev, arg.parse().expect("a count"))),
                "m" => write_words(out, 'M', &decoder.more_sentences(&graph, arg.parse().expect("a count"))),
                "a" => {
                    let (f, t) = arg.split_once(',').expect("from,to");
                    let words = decoder.arcs_between(&graph, f.parse().unwrap(), t.parse().unwrap(), false, false);
                    write_words(out, 'A', &words);
                }
                "s" => {
                    let words = decoder.start_words(&graph, arg.parse().expect("an end"), &|w| w % 2 == 0, false);
                    write_words(out, 'T', &words);
                }
                _ => panic!("no ask {ask}"),
            }
        }
    }
}

/// A trie laid out breadth first, children in syllable order and together, as the app's tries are.
#[derive(Default)]
pub(crate) struct ListTrie {
    pub(crate) syllable: Vec<i32>,
    pub(crate) first_child: Vec<i32>,
    pub(crate) child_count: Vec<i32>,
    pub(crate) words: Vec<Vec<i32>>,
}

impl ListTrie {
    pub(crate) fn of(entries: &[(&[i32], i32)]) -> Self {
        // the paths each node stands for, built level by level
        let mut t = ListTrie::default();
        let mut level: Vec<Vec<i32>> = vec![Vec::new()];
        t.syllable.push(-1);
        t.first_child.push(0);
        t.child_count.push(0);
        t.words.push(Vec::new());
        let mut first = 0;
        while !level.is_empty() {
            let mut next: Vec<Vec<i32>> = Vec::new();
            for (k, path) in level.iter().enumerate() {
                let node = first + k;
                for (s, w) in entries {
                    if *s == &path[..] {
                        t.words[node].push(*w);
                    }
                }
                let mut children: Vec<i32> = entries
                    .iter()
                    .filter(|(s, _)| s.len() > path.len() && s.starts_with(path))
                    .map(|(s, _)| s[path.len()])
                    .collect();
                children.sort_unstable();
                children.dedup();
                t.first_child[node] = (first + level.len() + next.len()) as i32;
                t.child_count[node] = children.len() as i32;
                for c in children {
                    let mut p = path.clone();
                    p.push(c);
                    next.push(p);
                }
            }
            first += level.len();
            for p in &next {
                t.syllable.push(*p.last().unwrap());
                t.first_child.push(0);
                t.child_count.push(0);
                t.words.push(Vec::new());
            }
            level = next;
        }
        t
    }

    pub(crate) fn child(&self, node: i32, syllable: i32) -> i32 {
        let first = self.first_child[node as usize];
        (first..first + self.child_count[node as usize]).find(|&c| self.syllable[c as usize] == syllable).unwrap_or(-1)
    }
}

impl StartWords for ListTrie {
    fn child(&self, node: i32, syllable: i32) -> i32 {
        ListTrie::child(self, node, syllable)
    }

    fn first_child(&self, node: i32) -> i32 {
        self.first_child[node as usize]
    }

    fn child_count(&self, node: i32) -> i32 {
        self.child_count[node as usize]
    }

    fn syllable(&self, node: i32) -> i32 {
        self.syllable[node as usize]
    }

    fn word_count(&self, node: i32) -> i32 {
        self.words[node as usize].len() as i32
    }

    fn word(&self, node: i32, index: i32) -> i32 {
        self.words[node as usize][index as usize]
    }
}

/// The user's words as a list (`@user`), ids from the vocabulary's size on: the dumps' stand-in for the
/// learned store, the same in both engines'.
struct ListUserWords<'c> {
    config: &'c Config,
    first: i32,
    own: ListTrie,
    start: Option<ListTrie>,
    merged: Option<ListTrie>,
}

impl<'c> ListUserWords<'c> {
    fn new(config: &'c Config, first: i32) -> Self {
        let with = |flag: Option<char>| -> Vec<(&[i32], i32)> {
            let flagged = |e: &Entry| match flag {
                Some(f) => e.flags.contains(f),
                None => !e.flags.contains('s') && !e.flags.contains('m'),
            };
            config
                .users
                .iter()
                .enumerate()
                .filter(|(_, e)| flagged(e))
                .map(|(i, e)| (&e.syllables[..], first + i as i32))
                .collect()
        };
        let trie = |words: Vec<(&[i32], i32)>| if words.is_empty() { None } else { Some(ListTrie::of(&words)) };
        ListUserWords {
            config,
            first,
            own: ListTrie::of(&with(None)),
            start: trie(with(Some('s'))),
            merged: trie(with(Some('m'))),
        }
    }

    fn entry(&self, word: i32) -> Option<&Entry> {
        if word < self.first { None } else { self.config.users.get((word - self.first) as usize) }
    }

    fn flagged(&self, word: i32, flag: char) -> bool {
        self.entry(word).is_some_and(|e| e.flags.contains(flag))
    }
}

impl UserWords for ListUserWords<'_> {
    fn child(&self, node: i32, syllable: i32) -> i32 {
        self.own.child(node, syllable)
    }

    fn child_count(&self, node: i32) -> i32 {
        self.own.child_count[node as usize]
    }

    fn word_count(&self, node: i32) -> i32 {
        self.own.words[node as usize].len() as i32
    }

    fn word(&self, node: i32, index: i32) -> i32 {
        self.own.words[node as usize][index as usize]
    }

    fn text(&self, word: i32) -> Vec<u16> {
        self.entry(word).map(|e| e.text.clone()).unwrap_or_default()
    }

    fn blocked(&self, word: i32, _node: i32) -> bool {
        self.config.blocked.contains(&word) || self.flagged(word, 'b')
    }

    fn start_only(&self, word: i32) -> bool {
        self.flagged(word, 's')
    }

    fn start_words(&self) -> Option<&dyn StartWords> {
        self.start.as_ref().map(|t| t as &dyn StartWords)
    }

    fn merged_words(&self) -> Option<&dyn StartWords> {
        self.merged.as_ref().map(|t| t as &dyn StartWords)
    }

    fn is_merged(&self, word: i32) -> bool {
        self.flagged(word, 'm')
    }

    fn any_merged_chosen(&self) -> bool {
        self.config.users.iter().any(|e| e.flags.contains('m') && e.flags.contains('c'))
    }

    fn chosen(&self, word: i32) -> bool {
        self.config.chosen.contains(&word) || self.flagged(word, 'c')
    }

    fn count(&self, word: i32) -> f32 {
        match self.entry(word) {
            Some(e) => e.count,
            None => self.config.counts.get(&word).copied().unwrap_or(0.0),
        }
    }
}
