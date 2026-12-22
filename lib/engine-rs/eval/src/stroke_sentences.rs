// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Sentences typed in 笔画 with 分词, the first strokes of each character (`stroke-sentences`).

use crate::args::Options;
use crate::engine::{self, Models, text_words};
use crate::metrics::percent;
use crate::strokes::{micros, ms, on_screen, session};
use crate::{Result, ensure, fail, read, sets};
use std::fmt::Write;
use std::rc::Rc;
use std::time::Instant;
use youmo_engine::session::{Action, Context, Session, Snapshot};
use youmo_engine::stroke::{StrokeIndex, StrokeKeys, StrokeWords};
use youmo_engine::text::{Text, lossy, u16s};

/// The parts typed at which keys are timed.
const TIMED: [usize; 2] = [6, 12];
const FIRST_FEW: i32 = 5;

#[derive(Default)]
struct Tally {
    typed: usize,
    first: usize,
    few: usize,
    // its first word on the first page; and of those whose first word is two characters or more
    word: usize,
    long_word: usize,
    long_words: usize,
}

impl Tally {
    fn line(&self) -> String {
        let of = |n| percent(n, self.typed, 1);
        format!(
            "n {:>5}  sentence first {:>6}  in five {:>6}  first word on the page {:>6}  (of two or more characters {:>6}, n {})",
            self.typed,
            of(self.first),
            of(self.few),
            of(self.word),
            percent(self.long_word, self.long_words, 1),
            self.long_words
        )
    }
}

/// `stroke-sentences <pinyin.data> <stroke.data> <set.tsv>...`: each sample's text, 分词 between its characters.
pub fn command(operands: &[String], o: &Options) -> Result<i32> {
    let data = engine::data(&operands[0])?;
    let index = engine::index(data);
    let strokes = engine::strokes(&operands[1], data, index)?;
    let words = text_words(data, index);
    let models = Models::new(o);
    models.check()?;
    let page = o.count("page", 7)? as i32;
    let counts: Vec<usize> = o
        .get("strokes")
        .unwrap_or("2,3,4,all")
        .split(',')
        .map(|n| if n == "all" { Ok(usize::MAX) } else { n.parse().or_else(|_| fail(format!("--strokes {n}"))) })
        .collect::<Result<_>>()?;
    ensure!(!counts.contains(&0), "--strokes 0");
    let buckets = Rc::new(StrokeWords::of(&strokes, data, index));
    buckets.build();
    let by = Rc::new(StrokeIndex::new(&strokes));
    let mut missed = String::new();
    for set in &operands[2..] {
        let samples = sets::parse(&read(set)?)?;
        let samples = &samples[..samples.len().min(o.count("limit", usize::MAX)?)];
        println!("{set}");
        for &count in &counts {
            let label = if count == usize::MAX { "all".into() } else { count.to_string() };
            let mut session = session(data, index, &words, by.clone(), buckets.clone(), models.small_picker());
            let mut tally = Tally::default();
            let mut times: [Vec<i64>; TIMED.len()] = Default::default();
            // its first character picked at the most parts: all after it are read anew
            let mut picks = Vec::new();
            for sample in samples {
                let orders: Option<Vec<Text>> = sample
                    .expected
                    .chars()
                    .map(|c| {
                        let order = strokes.orders_of(c as i32).into_iter().next()?;
                        Some(order.into_iter().take(count).map(on_screen).collect())
                    })
                    .collect();
                let Some(orders) = orders.filter(|p| p.len() > 1) else { continue };
                session.apply(&Action::Reset);
                session.apply(&Action::Context(Context { host: true, ..Context::of(u16s(&sample.context)) }));
                let mut key = |c: u16, part: usize| -> Snapshot {
                    let from = Instant::now();
                    let shown = session.apply(&Action::key(c));
                    if let Some(at) = TIMED.iter().position(|&t| t == part) {
                        times[at].push(micros(from));
                    }
                    shown
                };
                for (i, order) in orders.iter().enumerate() {
                    if i > 0 {
                        key(StrokeKeys::SPLIT, i + 1);
                    }
                    order.iter().for_each(|&s| drop(key(s, i + 1)));
                }
                let text = u16s(&sample.expected);
                let first_word = &text[..words.boundaries(&text)[1]];
                let shown: Vec<Text> = session.candidates(0, page.max(FIRST_FEW)).into_iter().map(|c| c.text).collect();
                let on_page = shown.iter().take(page as usize).any(|t| t == first_word);
                tally.typed += 1;
                tally.first += (shown.first() == Some(&text)) as usize;
                tally.few += shown.iter().take(FIRST_FEW as usize).any(|t| *t == text) as usize;
                tally.word += on_page as usize;
                tally.long_words += (first_word.len() > 1) as usize;
                tally.long_word += (on_page && first_word.len() > 1) as usize;
                if orders.len() == TIMED[TIMED.len() - 1]
                    && let Some(at) = session.candidates(0, 100).iter().position(|c| c.text == text[..1])
                {
                    let from = Instant::now();
                    session.apply(&Action::Pick(at as i32));
                    picks.push(micros(from));
                }
                if shown.first() != Some(&text) {
                    let list = shown.iter().map(|t| lossy(t)).collect::<Vec<_>>().join(" ");
                    let _ = writeln!(missed, "{label}\t{}\t{}\t{list}", sample.expected, lossy(first_word));
                }
            }
            println!("  {label:>3} strokes  {}", tally.line());
            let keys = TIMED.iter().zip(times).map(|(at, each)| (format!("a key at {at:>2} parts"), each));
            for (what, mut each) in keys.chain([("a pick that leaves 11".into(), picks)]) {
                each.sort_unstable();
                let (p50, p95, most) = (ms(&each, 50), ms(&each, 95), ms(&each, 100));
                println!("      {what}: n {:>6}  p50 {p50:.2} ms  p95 {p95:.2} ms  max {most:.2} ms", each.len());
            }
        }
    }
    if let Some(path) = o.get("misses") {
        std::fs::write(path, missed).or_else(|e| fail(format!("{path}: {e}")))?;
    }
    Ok(0)
}
