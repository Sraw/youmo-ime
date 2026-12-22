// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 笔画: what 筛选 costs and finds over typed pinyin (`strokes`), and typing by strokes alone (`stroke-input`).

use crate::args::Options;
use crate::engine::{self, Data, Family, Models, family, segmenter, text_words};
use crate::metrics::{percent, percentile};
use crate::sets::{self, Sample, exact_reading};
use crate::typed::{grouped_scheme, in_shuangpin, in_zhuyin, on_nine_keys, shuangpin, t9_letters, zhuyin_keys};
use crate::{Result, read};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;
use youmo_engine::data::{NO_WORD, WordIndex};
use youmo_engine::learn::habits::Off;
use youmo_engine::pinyin::syllables;
use youmo_engine::rerank::Reranker;
use youmo_engine::session::{Action, Clock, Context, PinyinSession, Session, Snapshot};
use youmo_engine::stroke::{
    FILTER_LOOK_AHEAD, FILTER_SINGLES, FilterAct, StrokeFilter, StrokeFilterSession, StrokeIndex, StrokeKeys,
    StrokeOptions, StrokeParts, StrokeSession, StrokeWords, Strokes,
};
use youmo_engine::text::{Text, u16s};

pub fn ms(sorted: &[i64], p: usize) -> f64 {
    percentile(sorted, p).unwrap_or(0) as f64 / 1000.0
}

pub fn micros(from: Instant) -> i64 {
    from.elapsed().as_micros() as i64
}

/// Each sample's first character alone, typed by its exact reading in [scheme]'s keys.
fn first_chars(samples: &[Sample], scheme: Option<&str>) -> Vec<Sample> {
    let one = |s: &Sample| {
        let syllable = exact_reading(s, |_| true)?.first()?.syllable;
        let expected = s.expected.chars().next()?.to_string();
        let one = [Sample {
            input: syllables().spelling(syllable).into(),
            expected,
            tag: s.tag.clone(),
            ..Sample::default()
        }];
        let name = scheme.unwrap_or_default();
        let typed = match family(scheme)? {
            Family::Pinyin | Family::NoLatin => one.to_vec(),
            Family::Keys => on_nine_keys(&one, false, t9_letters(name)),
            Family::Grouped => grouped_scheme(name).map(|(s, keys)| in_shuangpin(&one, s, Some(keys)))?,
            Family::Shuangpin => in_shuangpin(&one, shuangpin(name)?, None),
            Family::Zhuyin => in_zhuyin(&one, zhuyin_keys(name)?, None),
        };
        typed.into_iter().next()
    };
    samples.iter().filter_map(one).collect()
}

/// `strokes <pinyin.data> <stroke.data> <set.tsv>`: each sample typed, then up to four strokes of its first character
/// drawn and timed.
pub fn filter(operands: &[String], o: &Options) -> Result<i32> {
    const STROKES: usize = 4;
    let look_ahead = o.count("look-ahead", FILTER_LOOK_AHEAD)?;
    let data = engine::data(&operands[0])?;
    let index = engine::index(data);
    let strokes = engine::strokes(&operands[1], data, index)?;
    let mut samples = sets::parse(&read(&operands[2])?)?;
    if o.has("first-char") {
        samples = first_chars(&samples, o.get("scheme"));
    }
    let models = Models::new(o);
    models.check()?;
    let keys = segmenter(o, data);
    let nine_keys = crate::pinyin::nine_keys(&keys);
    let mut parts = engine::pinyin_parts(data, index, keys);
    parts.prediction = false;
    parts.reranker = models.picker(nine_keys).map(|p| Box::new(p) as _);
    let page = parts.page_size;
    let found = StrokeFilter::new(Some(&strokes), look_ahead, FILTER_SINGLES);
    let mut session = StrokeFilterSession::new(PinyinSession::new(parts, None), Some(found), page);

    let (mut skipped, mut times, mut scans, mut first_after) = (0, Vec::new(), Vec::new(), Vec::new());
    for sample in &samples {
        let c = sample.expected.chars().next();
        let Some((c, order)) = c.and_then(|c| Some((c, strokes.orders_of(c as i32).into_iter().next()?))) else {
            skipped += 1;
            continue;
        };
        let is =
            |text: Option<&Text>| text.is_some_and(|t| char::decode_utf16(t.iter().copied()).next() == Some(Ok(c)));
        session.apply(&Action::Reset);
        u16s(&sample.input).into_iter().for_each(|k| drop(session.apply(&Action::key(k))));
        let mut after = is(session.candidates(0, 1).first().map(|c| &c.text)).then_some(0);
        for (k, &stroke) in order.iter().take(STROKES).enumerate() {
            let from = Instant::now();
            let shown = session.filter_act(FilterAct::Stroke(stroke));
            times.push(micros(from));
            if after.is_none() && is(shown.candidates.first()) {
                after = Some(k + 1);
            }
            // after the first, the most left to look through: those kept of all to the end
            if k == 0 {
                let from = Instant::now();
                session.candidates(0, look_ahead as i32);
                scans.push(micros(from));
            }
        }
        first_after.push(after);
    }
    println!("samples {} (left out: {skipped}, a first character with no strokes)", first_after.len());
    for (label, mut each) in [("a stroke", times), ("to the look-ahead", scans)] {
        each.sort_unstable();
        let (p50, p95, most) = (ms(&each, 50), ms(&each, 95), ms(&each, 100));
        println!("{label:<18} n {:>5}  p50 {p50:>6.2} ms  p95 {p95:>6.2} ms  max {most:>6.2} ms", each.len());
    }
    for k in 0..=STROKES {
        let n = first_after.iter().filter(|a| a.is_some_and(|a| a <= k)).count();
        println!("first after {k} strokes: {:>6}", percent(n, first_after.len().max(1), 1));
    }
    Ok(0)
}

/// What a key costs where the index is least help: a first stroke, `*` (leading only a word's later character: idle it types
/// itself), a word, and 分词 right after a whole character (我 phshzpn, 天 hhpn): the word walk with the most to look
/// through.
const PROBES: [&str; 16] = [
    "h",
    "n",
    "h*",
    "h*z",
    "h**zz",
    "h****z",
    "hs*pn",
    "h'h",
    "hs'hs",
    "h'*z",
    "h'**zz",
    "h'*'p",
    "phshzpn'",
    "hhpn'",
    "nzpszhhhphsn'",
    "hsspzszhphpnnhhhszh'",
];
const WORD_STROKES: usize = 3;

/// 笔画 typed into, every key timed.
struct Typist<'s> {
    session: StrokeSession<'s>,
    strokes: &'s Strokes<'static>,
    micros: Vec<i64>,
}

/// A character's strokes, and after how many it was first, or on the first page.
struct Char {
    strokes: usize,
    first: Option<usize>,
    page: Option<usize>,
}

/// A word's: the strokes of each character after which it was first by 分词, and its characters' keys one by one.
struct Word {
    length: usize,
    first: Option<usize>,
    char_keys: Option<usize>,
}

impl Typist<'_> {
    fn key(&mut self, c: u16) -> Snapshot {
        let from = Instant::now();
        let shown = self.session.apply(&Action::key(c));
        self.micros.push(micros(from));
        shown
    }

    fn begin(&mut self, before: &str) {
        self.session.apply(&Action::Reset);
        self.session.apply(&Action::Context(Context { host: true, ..Context::of(u16s(before)) }));
    }

    fn order(&self, c: char) -> Option<Text> {
        self.strokes.orders_of(c as i32).into_iter().next()
    }

    /// [c] typed after [before]; None for one with no strokes.
    fn char(&mut self, c: char, before: &str) -> Option<Char> {
        let order = self.order(c)?;
        let text = u16s(&c.to_string());
        self.begin(before);
        let mut typed = Char { strokes: order.len(), first: None, page: None };
        for (k, &stroke) in order.iter().enumerate() {
            let shown = self.key(on_screen(stroke)).candidates;
            if typed.page.is_none() && shown.contains(&text) {
                typed.page = Some(k + 1);
            }
            if shown.first() == Some(&text) {
                typed.first = Some(k + 1);
                break;
            }
        }
        Some(typed)
    }

    /// [word] by 分词, one to [WORD_STROKES] strokes of each character.
    fn word(&mut self, word: &str, before: &str, char_keys: Option<usize>) -> Option<Word> {
        let orders: Vec<Text> = word.chars().map(|c| self.order(c)).collect::<Option<_>>()?;
        let first = (1..=WORD_STROKES).find(|&k| {
            self.begin(before);
            let keys: Vec<Text> = orders.iter().map(|o| o.iter().take(k).map(|&s| on_screen(s)).collect()).collect();
            let shown = keys.join(&StrokeKeys::SPLIT).into_iter().map(|c| self.key(c)).last();
            shown.is_some_and(|s| s.candidates.first() == Some(&u16s(word)))
        });
        Some(Word { length: orders.len(), first, char_keys })
    }
}

/// The keyboard's key of a stroke (h s p n z), `*` or `'`.
pub fn on_screen(stroke: u16) -> u16 {
    match Strokes::KEYS.iter().position(|&k| k == stroke) {
        Some(i) => StrokeKeys::HENG + i as u16,
        None if stroke == b'*' as u16 => StrokeKeys::ANY,
        None => StrokeKeys::SPLIT,
    }
}

/// [text]'s words of 2 to 4 characters by longest match from the left: where each starts and ends.
pub fn dictionary_words(text: &[char], known: impl Fn(&[char]) -> bool) -> Vec<(usize, usize)> {
    let mut words = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let n = (2..=4.min(text.len() - i)).rev().find(|&n| known(&text[i..i + n]));
        words.extend(n.map(|n| (i, i + n)));
        i += n.unwrap_or(1);
    }
    words
}

/// `stroke-input <pinyin.data> <stroke.data> <set.tsv>`: each sample's characters stroke by stroke in their one order, the
/// text before as context; with `--split` its words by 分词 too.
pub fn input(operands: &[String], o: &Options) -> Result<i32> {
    let data = engine::data(&operands[0])?;
    let index = engine::index(data);
    let strokes = engine::strokes(&operands[1], data, index)?;
    let samples = sets::parse(&read(&operands[2])?)?;
    let samples = &samples[..samples.len().min(o.count("limit", usize::MAX)?)];
    let words = text_words(data, index);
    let buckets = Rc::new(StrokeWords::of(&strokes, data, index));
    // made by the warm-up in the app, before the first key: timed alone, then out of every key's
    let from = Instant::now();
    buckets.build();
    println!("word buckets: {} places in {} ms", buckets.places(), from.elapsed().as_millis());
    let session = session(data, index, &words, Rc::new(StrokeIndex::new(&strokes)), buckets, None);
    let mut typist = Typist { session, strokes: &strokes, micros: Vec::new() };
    for keys in PROBES {
        // each afresh, after once untimed
        for n in 0..=20 {
            typist.begin("");
            u16s(keys).into_iter().for_each(|k| drop(typist.key(on_screen(k))));
            if n == 0 {
                typist.micros.clear();
            }
        }
        let mut each = std::mem::take(&mut typist.micros);
        each.sort_unstable();
        println!("probe {keys:<6} p50 {:.2} ms  p95 {:.2} ms", ms(&each, 50), ms(&each, 95));
    }

    let (mut chars, mut found, mut skipped) = (Vec::new(), Vec::new(), 0);
    for sample in samples {
        let text: Vec<char> = sample.expected.chars().collect();
        let before = |i: usize| sample.context.clone() + &text[..i].iter().collect::<String>();
        let typed: Vec<Option<Char>> = (0..text.len()).map(|i| typist.char(text[i], &before(i))).collect();
        if o.has("split") {
            let known = |w: &[char]| index.find(&u16s(&w.iter().collect::<String>())) != NO_WORD;
            for (from, to) in dictionary_words(&text, known) {
                let keys = typed[from..to].iter().map(|c| c.as_ref()?.first.map(|k| k + 1)).sum();
                found.extend(typist.word(&text[from..to].iter().collect::<String>(), &before(from), keys));
            }
        }
        skipped += typed.iter().filter(|c| c.is_none()).count();
        chars.extend(typed.into_iter().flatten());
    }
    let mut each = std::mem::take(&mut typist.micros);
    each.sort_unstable();
    report(&chars, &found, &each, skipped);
    Ok(0)
}

fn report(chars: &[Char], words: &[Word], micros: &[i64], skipped: usize) {
    let mean = |of: Vec<f64>| of.iter().sum::<f64>() / of.len() as f64;
    let n = chars.len().max(1);
    println!("characters {} (left out: {skipped}, no strokes)", chars.len());
    let (p50, p95, most) = (ms(micros, 50), ms(micros, 95), ms(micros, 100));
    println!("a key: n {}  p50 {p50:.2} ms  p95 {p95:.2} ms  max {most:.2} ms", micros.len());
    let first: Vec<f64> = chars.iter().filter_map(|c| c.first).map(|k| k as f64 + 1.0).collect();
    println!(
        "first at last: {}; keys a character to first (strokes + space) {:.2}, its strokes {:.2}",
        percent(first.len(), n, 1),
        mean(first),
        mean(chars.iter().map(|c| c.strokes as f64).collect())
    );
    let page = mean(chars.iter().filter_map(|c| c.page).map(|k| k as f64 + 1.0).collect());
    println!("keys a character to the first page (strokes + tap) {page:.2}");
    for k in 1..=6 {
        let within = chars.iter().filter(|c| c.first.is_some_and(|f| f <= k)).count();
        println!("first within {k} strokes: {:>6}", percent(within, n, 1));
    }
    if words.is_empty() {
        return;
    }
    println!("words {} (2–4 characters)", words.len());
    for k in 1..=WORD_STROKES {
        let within = words.iter().filter(|w| w.first.is_some_and(|f| f <= k)).count();
        println!("word first by 分词, {k} stroke(s) a character: {:>6}", percent(within, words.len(), 1));
    }
    // k strokes a character, a 分词 between, the pick
    let both = words.iter().filter_map(|w| Some(((w.first? * w.length + w.length) as f64, w.char_keys? as f64)));
    let (by_word, by_char): (Vec<f64>, Vec<f64>) = both.unzip();
    let n = by_word.len();
    println!(
        "keys a word found both ways: by 分词 {:.2}, a character at a time {:.2} (n {n})",
        mean(by_word),
        mean(by_char)
    );
}

/// 笔画 as the app makes it, learning nothing.
pub fn session<'s>(
    data: Data,
    index: &'static WordIndex<'static, 'static>,
    words: &'s engine::Words,
    by: Rc<StrokeIndex<'s, 'static>>,
    buckets: Rc<StrokeWords<'s, 'static>>,
    reranker: Option<Reranker<'s, 'static>>,
) -> StrokeSession<'s> {
    let parts = StrokeParts {
        data,
        index,
        words,
        scored_by_user: false,
        strokes: Some((by, buckets)),
        options: StrokeOptions::default(),
        prediction: true,
        coarse: engine::coarse(index),
        reranker: reranker.map(|r| RefCell::new(Box::new(r) as _)),
        habits: Arc::new(Off),
        kind: Text::new(),
        block: None,
        forgotten: Box::new(|_: &[u16]| {}),
        blocked_under: Some(Box::new(|_| HashSet::new())),
        held: Box::new(|_: &[u16]| false),
        simplify: Box::new(<[u16]>::to_vec),
        reading_of: Box::new(|_: &[u16]| None),
        clock: Clock::shared(),
        added_texts: Box::new(Vec::new),
        added_changes: Box::new(|| 0),
        emoji: Box::new(|_| Vec::new()),
        symbols: Box::new(|_| Vec::new()),
        phrases: Box::new(|_| Vec::new()),
    };
    StrokeSession::new(parts, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_cut_into_its_longest_words() {
        let text: Vec<char> = "我们中国人民好".chars().collect();
        let words = ["我们", "中国", "中国人民", "人民"];
        let cut = dictionary_words(&text, |w| words.contains(&w.iter().collect::<String>().as_str()));
        assert_eq!(cut, [(0, 2), (2, 6)]);
    }

    #[test]
    fn a_first_character_is_typed_in_the_schemes_keys() {
        let set =
            [Sample { input: "zhongguo".into(), expected: "中国".into(), tag: "t".into(), ..Sample::default() }];
        let typed = |scheme| first_chars(&set, scheme).pop().map(|s| (s.input, s.expected)).unwrap();
        assert_eq!(typed(None), ("zhong".into(), "中".into()));
        assert_eq!(typed(Some("t9")).0, "94664");
        assert_eq!(typed(Some("xiaohe")).0, "vs");
    }
}
