// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Handwriting as lines, the format ime-eval's `HandwritingDump` writes for the Kotlin engine: the two outputs
//! compare byte for byte (`parity/handwriting/`, specs/rust-engine.md).
//!
//! A script's line is echoed as `#line`; a line starting with `@` sets what follows, and is echoed. One decoder
//! lives from one setting to the next, so a line builds on the searches of those before it.
//!
//! - A decode: positions separated by spaces, then optionally a tab and `prev2,prev` (word ids, -1 for none). A
//!   position is `text/score,text/score…` (a new one), `=k` (the very position `k` of the decode before) or `_`
//!   (one with no readings). Written: `K<TAB>kept to`, each ending `E<TAB>i<TAB>text<TAB>score bits<TAB>words`
//!   and each top sentence `T` likewise; words are `-` (a word with no reading) or `text:s's:sure`, sure 0 or 1.
//! - `?<text>`: [`HandwritingDecoder::alone`], `A<TAB>text<TAB>s's or -<TAB>sure or -`.
//! - `~ink <stroke>;<stroke>…`, each stroke `x,y,x,y…`: the rasters at 128 and 40 (`R<TAB>size<TAB>pixels set<TAB>
//!   hash`), the image (`I<TAB>hash`) and the path (`P<TAB>length<TAB>hash`), or `!<TAB>why` for ink that is none.
//!   `~thin <w> <h> <0/1…>` (`H<TAB>0/1…`), `~planes <size> <out> <0/1…>` (`L<TAB>hash`), `~resample <step>
//!   <x,y…>` (`S<TAB>bits…`), `~atan2 <y> <x>` and `~hypot <x> <y>` (`M<TAB>bits`). Hashes are FNV-1a over the
//!   values' bits, little-endian.
//!
//! Settings: `@user <text> <s's> <count> <flags>` adds a user word (flags of `r` read so by the user, `b`
//! blocked, `s` imported only, `m` merged, or `-`), `@user -` drops them, `@user off` leaves the decoder none
//! (`on` an empty list); `@reading <text> <s's>` and `@count <text> <count>` are a dictionary word's (`-` drops
//! them); `@coarse a,b` and `@held a,b` (`-` none); `@ink`, `@alternatives`, `@beam`; `@new` a fresh decoder. Two
//! act on the live one: `@block <text>` blocks every word of that text, `-` none, and `@forget` is
//! [`HandwritingDecoder::forget_search`].

use super::{Entry, HandwritingDecoder, InkReading, char_readings_of, fdlibm, features};
use crate::data::{ModelScorer, NO_WORD, PinyinData, WordIndex};
use crate::dump::ListTrie;
use crate::lattice::{CoarseWords, StartWords, UserWords};
use crate::text::{Text, lossy, u16s};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::rc::Rc;

struct UserEntry {
    text: Text,
    syllables: Vec<i32>,
    count: f32,
    flags: String,
}

#[derive(Clone)]
struct Config {
    user_on: bool,
    readings: HashMap<i32, Vec<i32>>,
    counts: HashMap<i32, f32>,
    coarse: Vec<String>,
    held: HashSet<Text>,
    ink: f64,
    alternatives: usize,
    beam: usize,
}

/// The user's words as a list, ids from the vocabulary's size on, blocks read live.
struct ListUser<'u> {
    entries: &'u [UserEntry],
    first: i32,
    config: &'u Config,
    blocked: &'u RefCell<HashSet<Text>>,
    vocabulary: &'u crate::data::Vocabulary<'u>,
    own: ListTrie,
    merged: Option<ListTrie>,
}

impl<'u> ListUser<'u> {
    fn new(
        entries: &'u [UserEntry],
        first: i32,
        config: &'u Config,
        blocked: &'u RefCell<HashSet<Text>>,
        vocabulary: &'u crate::data::Vocabulary<'u>,
    ) -> Self {
        let with = |merged: bool| -> Vec<(&[i32], i32)> {
            entries
                .iter()
                .enumerate()
                .filter(|(_, e)| e.flags.contains('m') == merged)
                .map(|(i, e)| (&e.syllables[..], first + i as i32))
                .collect()
        };
        let merged = with(true);
        ListUser {
            entries,
            first,
            config,
            blocked,
            vocabulary,
            own: ListTrie::of(&with(false)),
            merged: if merged.is_empty() { None } else { Some(ListTrie::of(&merged)) },
        }
    }

    fn entry(&self, word: i32) -> Option<&UserEntry> {
        if word < self.first { None } else { self.entries.get((word - self.first) as usize) }
    }

    fn flagged(&self, word: i32, flag: char) -> bool {
        self.entry(word).is_some_and(|e| e.flags.contains(flag))
    }

    fn text_of(&self, word: i32) -> Text {
        match self.entry(word) {
            Some(e) => e.text.clone(),
            None if word >= 0 && (word as usize) < self.vocabulary.size() => self.vocabulary.utf16(word as usize),
            None => Text::new(),
        }
    }
}

impl UserWords for ListUser<'_> {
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

    fn start_only(&self, word: i32) -> bool {
        self.flagged(word, 's')
    }

    fn merged_words(&self) -> Option<&dyn StartWords> {
        self.merged.as_ref().map(|t| t as &dyn StartWords)
    }

    fn is_merged(&self, word: i32) -> bool {
        self.flagged(word, 'm')
    }

    fn for_each_merged_of_text(&self, text: &[u16], visit: &mut dyn FnMut(i32)) {
        for (i, e) in self.entries.iter().enumerate() {
            if e.flags.contains('m') && e.text == text {
                visit(self.first + i as i32);
            }
        }
    }

    fn blocked_anyhow(&self, word: i32) -> bool {
        self.flagged(word, 'b') || self.blocked.borrow().contains(&self.text_of(word))
    }

    fn reading(&self, word: i32) -> Option<Vec<i32>> {
        match self.entry(word) {
            Some(e) => e.flags.contains('r').then(|| e.syllables.clone()),
            None => self.config.readings.get(&word).cloned(),
        }
    }

    fn count(&self, word: i32) -> f32 {
        match self.entry(word) {
            Some(e) => e.count,
            None => self.config.counts.get(&word).copied().unwrap_or(0.0),
        }
    }
}

fn syllables(s: &str) -> Vec<i32> {
    s.split('\'').map(|p| p.parse().unwrap_or_else(|_| panic!("syllable {p}"))).collect()
}

fn syllables_text(s: &[i32]) -> String {
    s.iter().map(|v| v.to_string()).collect::<Vec<_>>().join("'")
}

fn list(arg: &str) -> Vec<String> {
    if arg == "-" { Vec::new() } else { arg.split(',').map(String::from).collect() }
}

/// Runs [script] over [data], the dump's lines into [out].
pub fn run(data: &PinyinData, script: &[&str], out: &mut String) {
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let readings = char_readings_of(&data.dictionary, &data.vocabulary);
    let scorer = ModelScorer(&data.model);
    let mut config = Config {
        user_on: false,
        readings: HashMap::new(),
        counts: HashMap::new(),
        coarse: Vec::new(),
        held: HashSet::new(),
        ink: super::INK_WEIGHT,
        alternatives: super::ALTERNATIVES,
        beam: super::BEAM,
    };
    let mut users: Vec<UserEntry> = Vec::new();
    let blocked = RefCell::new(HashSet::new());
    let mut previous: Vec<Rc<InkReading>> = Vec::new();
    let lines: Vec<&str> = script.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    let mut at = 0;
    while at < lines.len() {
        let user = config
            .user_on
            .then(|| ListUser::new(&users, data.vocabulary.size() as i32, &config, &blocked, &data.vocabulary));
        let coarse = CoarseWords::of(&config.coarse, |w| index.find(&u16s(w)));
        let held = config.held.clone();
        let mut decoder = HandwritingDecoder::new(
            &data.dictionary,
            &data.vocabulary,
            &index,
            &scorer,
            &readings,
            user.as_ref().map(|u| u as &dyn UserWords),
            &coarse,
            Box::new(move |t: &[u16]| held.contains(t)),
        )
        .with(config.ink, config.alternatives, config.beam)
        .expect("settings the decoder takes");
        // the lines up to the next setting that makes a decoder anew
        let mut change: Option<&str> = None;
        while at < lines.len() {
            let line = lines[at];
            at += 1;
            if let Some(directive) = line.strip_prefix('@') {
                out.push_str(line);
                out.push('\n');
                let (name, arg) = directive.split_once(' ').unwrap_or((directive, ""));
                match name {
                    "block" => {
                        let mut b = blocked.borrow_mut();
                        if arg == "-" {
                            b.clear();
                        } else {
                            b.insert(u16s(arg));
                        }
                    }
                    "forget" => decoder.forget_search(),
                    _ => {
                        change = Some(directive);
                        break;
                    }
                }
                continue;
            }
            out.push('#');
            out.push_str(line);
            out.push('\n');
            if let Some(ask) = line.strip_prefix('?') {
                alone(&mut decoder, &u16s(ask), out);
            } else if let Some(features) = line.strip_prefix('~') {
                ink(features, out);
            } else {
                previous = decode(&mut decoder, line, &previous, out);
            }
        }
        drop(decoder);
        drop(user);
        if let Some(directive) = change {
            set(directive, &mut config, &mut users, &index);
        }
    }
}

fn set(directive: &str, config: &mut Config, users: &mut Vec<UserEntry>, index: &WordIndex) {
    let (name, arg) = directive.split_once(' ').unwrap_or((directive, ""));
    let id = |text: &str| index.find(&u16s(text));
    match name {
        "user" => match arg {
            "-" => users.clear(),
            "off" => config.user_on = false,
            "on" => config.user_on = true,
            _ => {
                let p: Vec<&str> = arg.split(' ').collect();
                users.push(UserEntry {
                    text: u16s(p[0]),
                    syllables: syllables(p[1]),
                    count: p[2].parse().expect("a count"),
                    flags: if p[3] == "-" { String::new() } else { p[3].to_string() },
                });
                config.user_on = true;
            }
        },
        "reading" => {
            if arg == "-" {
                config.readings.clear();
            } else {
                let (t, s) = arg.split_once(' ').expect("text and syllables");
                config.readings.insert(id(t), syllables(s));
            }
        }
        "count" => {
            if arg == "-" {
                config.counts.clear();
            } else {
                let (t, c) = arg.split_once(' ').expect("text and count");
                config.counts.insert(id(t), c.parse().expect("a count"));
            }
        }
        "coarse" => config.coarse = list(arg),
        "held" => config.held = list(arg).iter().map(|t| u16s(t)).collect(),
        "ink" => config.ink = arg.parse().expect("a weight"),
        "alternatives" => config.alternatives = arg.parse().expect("a count"),
        "beam" => config.beam = arg.parse().expect("a count"),
        "new" => {}
        _ => panic!("no setting @{name}"),
    }
}

fn alone(decoder: &mut HandwritingDecoder, c: &[u16], out: &mut String) {
    match decoder.alone(c) {
        Some(e) => {
            let sure = if decoder.sure(&e) { 1 } else { 0 };
            writeln!(out, "A\t{}\t{}\t{sure}", lossy(c), syllables_text(&e.syllables)).unwrap();
        }
        None => writeln!(out, "A\t{}\t-\t-", lossy(c)).unwrap(),
    }
}

fn position(token: &str, previous: &[Rc<InkReading>]) -> Rc<InkReading> {
    if token == "_" {
        return Rc::new(InkReading::NONE);
    }
    if let Some(k) = token.strip_prefix('=') {
        return Rc::clone(&previous[k.parse::<usize>().expect("a position")]);
    }
    let (texts, scores) = token
        .split(',')
        .map(|r| {
            let (t, s) = r.rsplit_once('/').expect("text/score");
            (u16s(t), s.parse::<f64>().expect("a score"))
        })
        .unzip();
    Rc::new(InkReading::new(texts, scores))
}

fn decode(
    decoder: &mut HandwritingDecoder,
    line: &str,
    previous: &[Rc<InkReading>],
    out: &mut String,
) -> Vec<Rc<InkReading>> {
    let (positions, context) = line.split_once('\t').unwrap_or((line, ""));
    let positions: Vec<Rc<InkReading>> = positions.split(' ').map(|t| position(t, previous)).collect();
    let (prev2, prev) = match context.split_once(',') {
        Some((a, b)) => (a.parse().expect("prev2"), b.parse().expect("prev")),
        None => (NO_WORD, NO_WORD),
    };
    let decoding = decoder.decode(&positions, prev2, prev);
    writeln!(out, "K\t{}", decoder.kept_to()).unwrap();
    for (tag, sentences) in [('E', &decoding.endings), ('T', &decoding.top)] {
        for (i, s) in sentences.iter().enumerate() {
            let words = match &s.words {
                None => "-".to_string(),
                Some(words) => words.iter().map(|w| word(decoder, w)).collect::<Vec<_>>().join(" "),
            };
            writeln!(out, "{tag}\t{i}\t{}\t{:08x}\t{words}", lossy(&s.text), s.score.to_bits()).unwrap();
        }
    }
    positions
}

fn word(decoder: &HandwritingDecoder, w: &Entry) -> String {
    format!("{}:{}:{}", lossy(&w.text), syllables_text(&w.syllables), if decoder.sure(w) { 1 } else { 0 })
}

/// FNV-1a, 64 bits.
struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Fnv(0xcbf2_9ce4_8422_2325)
    }

    fn bytes(&mut self, b: &[u8]) {
        for &x in b {
            self.0 = (self.0 ^ x as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    fn floats(mut self, v: &[f32]) -> u64 {
        for f in v {
            self.bytes(&f.to_bits().to_le_bytes());
        }
        self.0
    }

    fn flags(mut self, v: &[bool]) -> u64 {
        for &b in v {
            self.bytes(&[b as u8]);
        }
        self.0
    }
}

fn floats(s: &str) -> Vec<f32> {
    if s.is_empty() { Vec::new() } else { s.split(',').map(|v| v.parse().expect("a float")).collect() }
}

fn flags(s: &str) -> Vec<bool> {
    s.bytes().map(|b| b == b'1').collect()
}

fn bits(v: &[bool]) -> String {
    v.iter().map(|&b| if b { '1' } else { '0' }).collect()
}

fn ink(line: &str, out: &mut String) {
    let (name, arg) = line.split_once(' ').unwrap_or((line, ""));
    let a: Vec<&str> = arg.split(' ').collect();
    match name {
        "ink" => {
            let strokes: Vec<Vec<f32>> = arg.split(';').map(floats).collect();
            for size in [features::RASTER, 40] {
                match features::rasterize(&strokes, size) {
                    Ok(r) => {
                        let set = r.iter().filter(|&&b| b).count();
                        writeln!(out, "R\t{size}\t{set}\t{:016x}", Fnv::new().flags(&r)).unwrap()
                    }
                    Err(e) => writeln!(out, "!\t{e}").unwrap(),
                }
            }
            match features::char_image(&strokes) {
                Ok(image) => writeln!(out, "I\t{:016x}", Fnv::new().floats(&image)).unwrap(),
                Err(e) => writeln!(out, "!\t{e}").unwrap(),
            }
            match features::char_path(&strokes) {
                Ok(path) => writeln!(out, "P\t{}\t{:016x}", path.len(), Fnv::new().floats(&path)).unwrap(),
                Err(e) => writeln!(out, "!\t{e}").unwrap(),
            }
        }
        "thin" => {
            let (w, h) = (a[0].parse().expect("w"), a[1].parse().expect("h"));
            writeln!(out, "H\t{}", bits(&features::thin(&flags(a[2]), w, h))).unwrap();
        }
        "planes" => {
            let (size, o) = (a[0].parse().expect("size"), a[1].parse().expect("out"));
            writeln!(out, "L\t{:016x}", Fnv::new().floats(&features::planes(&flags(a[2]), size, o))).unwrap();
        }
        "resample" => {
            let v = features::resample(&floats(a.get(1).copied().unwrap_or("")), a[0].parse().expect("a step"));
            let b: Vec<String> = v.iter().map(|f| format!("{:08x}", f.to_bits())).collect();
            writeln!(out, "S\t{}", b.join(" ")).unwrap();
        }
        "atan2" | "hypot" => {
            let (x, y): (f64, f64) = (a[0].parse().expect("a value"), a[1].parse().expect("a value"));
            let v = if name == "atan2" { fdlibm::atan2(x, y) } else { fdlibm::hypot(x, y) };
            writeln!(out, "M\t{:016x}", v.to_bits()).unwrap();
        }
        _ => panic!("no ~{name}"),
    }
}
