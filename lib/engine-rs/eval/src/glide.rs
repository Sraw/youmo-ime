// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `english-glide` and `pinyin-glide`: words glided through their keys' centres, off by some key widths, scored.

use crate::args::Options;
use crate::engine::{self, Data, dealt, text_words};
use crate::english::{self, SEED, word_of};
use crate::metrics::percent;
use crate::random::XorWow;
use crate::sets;
use crate::{Result, fail, read, usage, write_lines};
use std::rc::Rc;
use std::time::Instant;
use youmo_engine::english::{EnglishData, EnglishDecoder, GlideDecoder, text::START};
use youmo_engine::glide::pinyin_glide::{SEPARATOR, WEIGHTS};
use youmo_engine::glide::{GlideLayout, GlideUser, PinyinGlide, Spelling, TableGlide, TableGlideUser, Weights};
use youmo_engine::lattice::Penalties;
use youmo_engine::pinyin::{Fuzzy, NineKeyLetters, ShuangpinScheme, T9Segmenter, syllables};
use youmo_engine::runtime::settings::SCHEMES;
use youmo_engine::session::{Action, GlideReading, Keys, PinyinSession, Session};
use youmo_engine::table::TableDictionary;
use youmo_engine::text::{lossy, u16s};

#[derive(Default)]
struct Tally {
    words: usize,
    right: usize,
    top3: usize,
    /// First in a nine-key session, too.
    in_session: usize,
    nanos: u128,
    /// Words left out: a key the layout lacks (微软's ; for ing), or all on one key.
    skipped: usize,
    /// Samples left out whole: their syllables are not one a character.
    samples_skipped: usize,
    /// The search steps each word took: what `glide::MAX_STEPS` is set by.
    steps: Vec<u32>,
    misses: Vec<String>,
}

impl Tally {
    fn add(&mut self, o: Tally) {
        self.words += o.words;
        self.right += o.right;
        self.top3 += o.top3;
        self.nanos += o.nanos;
        self.skipped += o.skipped;
        self.steps.extend(o.steps);
        self.misses.extend(o.misses);
    }

    fn report(mut self, o: &Options) -> Result<()> {
        let n = self.words.max(1);
        let of = |c: usize| percent(c, n, 1);
        println!("glide     words   right    top3   ms/word");
        println!(
            "{:<8} {:>6} {:>8} {:>8} {:>8.1}",
            "wobble",
            self.words,
            of(self.right),
            of(self.top3),
            self.nanos as f64 / 1e6 / n as f64
        );
        if let Some(fuzzy) = o.get("fuzzy") {
            let share = percent(self.in_session, n, 2);
            println!("first in a nine-key session, fuzzy {fuzzy}: {share} ({})", self.in_session);
        }
        if self.skipped > 0 {
            println!("{} words left out: a key the layout lacks, or all on one key", self.skipped);
        }
        if self.samples_skipped > 0 {
            println!("{} samples left out: their syllables are not one a character", self.samples_skipped);
        }
        self.steps.sort_unstable();
        let p99 = self.steps.get((self.steps.len().saturating_sub(1) as f64 * 0.99) as usize).unwrap_or(&0);
        println!("steps: most {}, 99th percentile {p99}", self.steps.last().unwrap_or(&0));
        o.get("misses").map_or(Ok(()), |path| write_lines(path, self.misses))
    }
}

fn weights(o: &Options, d: Weights) -> Result<Weights> {
    Ok(Weights {
        near: o.float("near", d.near)?,
        ends: o.float("ends", d.ends)?,
        shape: o.float("shape", d.shape)?,
        proximity: o.float("proximity", d.proximity)?,
        edges: o.float("edges", d.edges)?,
        corner: o.float("corner", d.corner)?,
        turn: o.float("turn", d.turn)?,
    })
}

const WOBBLE: f32 = 0.3;

/// [keys]' centres on [layout], each wobbled, a doubled key once, joined as a finger's touch points every 0.05 key widths.
fn path(keys: &[u16], wobble: f32, random: &mut XorWow, layout: &GlideLayout) -> Vec<f32> {
    let mut corners: Vec<(f32, f32)> = Vec::new();
    let mut last = b' ' as u16;
    for &c in keys {
        if c == last || layout.same_key(c, last) {
            continue;
        }
        last = c;
        let (x, y) = layout.centre(c);
        let x = x + gauss(random) * wobble;
        corners.push((x, y + gauss(random) * wobble));
    }
    let mut out = vec![corners[0].0, corners[0].1];
    for pair in corners.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let steps = (((b.0 - a.0).hypot(b.1 - a.1) / 0.05) as i32).max(1);
        for k in 1..=steps {
            let jitter = if k == steps { 0.0 } else { 0.03 };
            out.push(a.0 + (b.0 - a.0) * k as f32 / steps as f32 + gauss(random) * jitter);
            out.push(a.1 + (b.1 - a.1) * k as f32 / steps as f32 + gauss(random) * jitter);
        }
    }
    out
}

fn gauss(random: &mut XorWow) -> f32 {
    let u = random.double().max(1e-12);
    let v = random.double();
    ((-2.0 * u.ln()).sqrt() * (2.0 * std::f64::consts::PI * v).cos()) as f32
}

/// `english-glide <english.data> <sentences.txt>`.
pub fn english(operands: &[String], o: &Options) -> Result<i32> {
    let (wobble, weights) = (o.float("wobble", WOBBLE)?, weights(o, Weights::default())?);
    let sentences = english::lines(&operands[1])?;
    let numbered: Vec<(usize, &String)> = sentences.iter().enumerate().collect();
    let each = dealt(&numbered, o.threads()?, |hand| {
        let data = english::data(&operands[0])?;
        let glided = |(i, s): &(usize, &String)| {
            let mut tally = Tally::default();
            english_sentence(data, &weights, s, wobble, XorWow::new(SEED + *i as i64), &mut tally);
            tally
        };
        Ok(hand.into_iter().map(glided).collect())
    })?;
    let mut all = Tally::default();
    each.into_iter().for_each(|t| all.add(t));
    all.report(o)?;
    Ok(0)
}

fn english_sentence(
    data: &'static EnglishData<'static>,
    weights: &Weights,
    sentence: &str,
    wobble: f32,
    mut random: XorWow,
    tally: &mut Tally,
) {
    let layout = GlideLayout::qwerty();
    let mut decoder = GlideDecoder::new(data, &data.model, *weights);
    let context = EnglishDecoder::plain(data);
    let mut before = vec![START.to_string()];
    for token in sentence.split(' ') {
        let (word, _) = word_of(token);
        let keys = u16s(&lossy(&youmo_engine::english::key(&u16s(word))).to_lowercase());
        if keys.len() >= 2 && keys.iter().all(|&c| layout.contains(c)) && keys.iter().any(|&c| c != keys[0]) {
            let path = path(&keys, wobble, &mut random, &layout);
            let started = Instant::now();
            let same = |w: &str| w.to_lowercase() == word.to_lowercase();
            let got = decoder.decode(&path, &layout, context.context(&before), 3);
            let got: Vec<String> = got.iter().map(|g| data.word(g.word)).collect();
            tally.nanos += started.elapsed().as_nanos();
            tally.steps.push(decoder.last_steps);
            tally.words += 1;
            if got.first().is_some_and(|w| same(w)) {
                tally.right += 1;
            } else {
                // found at all, and where: past the first, outranked; none, the path was held to miss it
                let all = decoder.decode(&path, &layout, context.context(&before), usize::MAX);
                let rank = all.iter().position(|g| same(&data.word(g.word)));
                let rank = rank.map_or("missing".into(), |r| format!("rank {r}"));
                let points: Vec<String> = path.chunks(2).map(|p| format!("{:.1},{:.1}", p[0], p[1])).collect();
                tally.misses.push(format!("{word}\t{}\t{rank}\t{}", got.join(" "), points.join(" ")));
            }
            tally.top3 += got.iter().any(|w| same(w)) as usize;
        } else if !word.is_empty() {
            tally.skipped += 1;
        }
        before.push(word.into());
        if token != word {
            before.push(START.into());
        }
    }
}

// the word model alone, as a table no text was learned for
struct Weighed(crate::engine::Words);

impl TableGlideUser for Weighed {
    fn score(&self, text: &[u16]) -> f32 {
        self.0.log_prob(text, youmo_engine::data::NO_WORD, youmo_engine::data::NO_WORD)
    }
}

/// `pinyin-glide <pinyin.data> <set.tsv>`: each word of a sample, or every [syllables](Options), glided in the keys of full
/// pinyin, a 双拼 scheme or a table; with `--fuzzy` the first reading's letters also typed into a nine-key session.
pub fn pinyin(operands: &[String], o: &Options) -> Result<i32> {
    let nine = o.one_of("keys", &["nine"])?.is_some();
    let in_session = o.has("fuzzy");
    if in_session && (!nine || o.has("shuangpin") || o.has("table")) {
        return usage("--fuzzy types pinyin into the nine keys' session: with --keys nine alone".into());
    }
    let (wobble, weights) = (o.float("wobble", WOBBLE)?, weights(o, WEIGHTS)?);
    let data = engine::data(&operands[0])?;
    let index = engine::index(data);
    let layout = if nine { GlideLayout::nine_keys(NineKeyLetters::standard()) } else { GlideLayout::qwerty() };
    let mut glide = PinyinGlide::new(data, index, weights, Penalties::default());
    if let Some(word) = o.get("word") {
        let path: Vec<f32> = u16s(word).iter().flat_map(|&c| [layout.centre(c).0, layout.centre(c).1]).collect();
        for g in glide.decode(&path, &layout, 10, &Spelling::full(), &GlideUser::none()) {
            println!("{:<16} {:<8} {:>7.2}", lossy(&g.keys), lossy(&g.word), g.score);
        }
        return Ok(0);
    }
    let spelling = match o.get("shuangpin") {
        None => Spelling::full(),
        Some(name) => match SCHEMES.iter().find(|s| s.0 == name).and_then(|s| ShuangpinScheme::named(s.1)) {
            Some(scheme) => Spelling::shuangpin(scheme),
            None => return usage(format!("no scheme {name}")),
        },
    };
    let table = match o.get("table") {
        None => None,
        Some(path) => {
            Some(Rc::new(TableDictionary::new(engine::table(path)?).or_else(|e| fail(format!("{path}: {e}")))?))
        }
    };
    let mut by_table = table.as_ref().map(|t| (TableGlide::new(t.clone(), weights), Weighed(text_words(data, index))));
    let fuzzy = o.get("fuzzy").and_then(engine::fuzzy_pairs);
    let mut session = fuzzy.map(|f| nine_key_session(data, &f));
    let syllable_count = o.of("syllables", |_: &usize| true)?.unwrap_or(0);
    let mut tally = Tally::default();
    for (i, sample) in sets::parse(&read(&operands[1])?)?.iter().enumerate() {
        let mut random = XorWow::new(SEED + i as i64);
        let expected = u16s(&sample.expected);
        // a syllable a character, or the text looked up for a chunk is another's
        let Some(split) = split(&sample.input).filter(|s| s.len() == expected.len()) else {
            tally.samples_skipped += 1;
            continue;
        };
        let chunks = match syllable_count {
            0 => words(data, &split, &expected).unwrap_or_default(),
            n => split.chunks(n).map(<[i32]>::len).collect(),
        };
        let mut at = 0;
        for n in chunks {
            let (text, ids) = (&expected[at..at + n], &split[at..at + n]);
            at += n;
            // the reading as decoded: its syllables apart where the spelling types them so (xi'an is not xian)
            let reading = match &table {
                Some(t) => t.code_of(text).filter(|code| t.index_of(code, text).is_some()),
                None => {
                    let each: Option<Vec<&[u16]>> = ids.iter().map(|&s| spelling.of(s)).collect();
                    let between: &[u16] = if spelling.separated { &[SEPARATOR] } else { &[] };
                    each.map(|e| e.join(between))
                }
            };
            let Some(reading) = reading else { continue };
            // a table's code is its keys as they are: 二笔's ' is a key, not a syllable mark
            let keys: Vec<u16> = reading.iter().copied().filter(|&c| table.is_some() || c != SEPARATOR).collect();
            let centres: Vec<_> = keys.iter().filter(|&&c| layout.contains(c)).map(|&c| layout.centre(c)).collect();
            if centres.len() < keys.len() || centres.iter().all(|c| *c == centres[0]) {
                tally.skipped += 1;
                continue;
            }
            let path = path(&keys, wobble, &mut random, &layout);
            let started = Instant::now();
            let got = match &mut by_table {
                Some((t, words)) => t.decode(&path, &layout, 3, words),
                None => glide.decode(&path, &layout, 3, &spelling, &GlideUser::none()),
            };
            tally.nanos += started.elapsed().as_nanos();
            tally.steps.push(by_table.as_ref().map_or(glide.last_steps, |t| t.0.last_steps));
            tally.words += 1;
            if got.first().is_some_and(|g| g.keys == reading) {
                tally.right += 1;
            } else {
                let got: Vec<String> = got.iter().map(|g| format!("{}:{}", lossy(&g.keys), lossy(&g.word))).collect();
                tally.misses.push(format!("{}\t{}\t{}", lossy(&reading), lossy(text), got.join(" ")));
            }
            tally.top3 += got.iter().any(|g| g.keys == reading) as usize;
            if let Some(session) = &mut session {
                tally.in_session += first_in(session, &got, text) as usize;
            }
        }
    }
    tally.report(o)?;
    Ok(0)
}

fn nine_key_session(data: Data, fuzzy: &[Fuzzy]) -> PinyinSession<'static> {
    let keys = Keys::Keyed(Box::new(T9Segmenter::new(fuzzy, false, NineKeyLetters::standard(), false)));
    let mut parts = engine::pinyin_parts(data, engine::index(data), keys);
    parts.spell = true;
    parts.prediction = false;
    PinyinSession::new(parts, None)
}

// whether the first reading typed into [session] as a glide types it shows [text] first
fn first_in(session: &mut PinyinSession, got: &[GlideReading], text: &[u16]) -> bool {
    let Some(first) = got.first() else { return false };
    session.apply(&Action::Reset);
    let typed = first.keys.iter().map(|&c| match c {
        SEPARATOR => Action::Key { char: c, glided: true, at: f32::NAN, touch: None, caps_lock: false },
        _ => Action::Letter { letter: c, again: false, glided: true },
    });
    let shown = typed.map(|a| session.apply(&a)).last();
    shown.is_some_and(|s| s.candidates.first().is_some_and(|c| c == text))
}

// how many of [split]'s syllables each dictionary word that [text] is takes, the longest first; None where none fits
fn words(data: Data, split: &[i32], text: &[u16]) -> Option<Vec<usize>> {
    let d = &data.dictionary;
    let is = |at: usize, k: usize| {
        let node = split[at..at + k]
            .iter()
            .try_fold(youmo_engine::data::PinyinDictionary::ROOT, |n, &s| Some(d.child(n, s)).filter(|&n| n >= 0));
        node.is_some_and(|node| {
            (0..d.word_count(node)).any(|i| data.vocabulary.utf16(d.word(node, i) as usize) == text[at..at + k])
        })
    };
    let mut out = Vec::new();
    let mut at = 0;
    while at < split.len() {
        let k = (1..=(split.len() - at).min(6)).rev().find(|&k| is(at, k))?;
        out.push(k);
        at += k;
    }
    Some(out)
}

// [input]'s syllables, the longest that spells on first; None if it is not all pinyin
fn split(input: &str) -> Option<Vec<i32>> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < input.len() {
        let ends = (at + 1..=input.len().min(at + 6)).rev();
        let (end, id) = ends.filter_map(|e| Some((e, syllables().id(input.get(at..e)?)))).find(|s| s.1 >= 0)?;
        out.push(id);
        at = end;
    }
    Some(out)
}
