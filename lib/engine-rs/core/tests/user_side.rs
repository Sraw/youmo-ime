// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `UserSide` hears a step's records together but counts each against the state it left, as Kotlin's listener
//! counts it as it is written: steps of several records (commits taken back and committed again, as a table's 造词
//! does, pins, forgets) count as if synced after each record.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use youmo_engine::PinyinData;
use youmo_engine::data::WordIndex;
use youmo_engine::learn::clock::LearnClock;
use youmo_engine::learn::record::kinds;
use youmo_engine::learn::{Code, LearnLog, LogOptions, Row, Word, Words};
use youmo_engine::session::UserSide;
use youmo_engine::text::{Text, u16s};
use youmo_engine::user::UserModel;

struct At(i64);

impl LearnClock for At {
    fn now(&self) -> i64 {
        self.0
    }

    fn offset(&self, _: i64) -> i32 {
        0
    }
}

// the fixture's words and readings, as its sessions commit them: few, so sentences recur and become the user's
const WORDS: [(&str, &str); 4] = [("亰", "xi"), ("亳", "xi"), ("丄", "a"), ("义", "hao")];

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % n as u64) as usize
    }
}

enum Op {
    Commit(Vec<Row>),
    Undo(usize),
    Pin(Code, Text, Text, bool),
    Forget(Text),
}

// a commit's rows: words alone or several to a row (a sentence that may become a word), some a table's
fn commit(r: &mut Random) -> Vec<Row> {
    let mut prev = Vec::new();
    (0..1 + r.below(3))
        .map(|_| {
            let table = r.below(4) == 0;
            let list: Vec<Word> = (0..1 + r.below(3))
                .map(|_| {
                    let (text, reading) = WORDS[r.below(WORDS.len())];
                    Word::new(u16s(text), if table { Text::new() } else { u16s(reading) })
                })
                .collect();
            let words = Words::new(list);
            let kind = if table { u16s("tb:wbx") } else { u16s(kinds::FULL) };
            let keys =
                if table { u16s("abc") } else { words.reading.iter().copied().filter(|&c| c != b' ' as u16).collect() };
            Row {
                flags: Row::PICK | Row::WHOLE,
                code: Code::new(kind, keys),
                prev: std::mem::replace(&mut prev, words.text.clone()),
                words,
                how: b'A' as u16,
                origin: Row::DICTIONARY,
                shown: Vec::new(),
            }
        })
        .collect()
}

fn script(seed: u64) -> Vec<Vec<Op>> {
    let mut r = Random(seed);
    let mut commits = 0;
    (0..60)
        .map(|_| {
            (0..1 + r.below(3))
                .map(|_| match r.below(8) {
                    0 | 1 if commits > 0 => Op::Undo(r.below(commits)),
                    2 => {
                        let (text, reading) = WORDS[r.below(WORDS.len())];
                        Op::Pin(Code::new(u16s(kinds::FULL), u16s(reading)), u16s(text), u16s(reading), r.below(3) > 0)
                    }
                    3 if r.below(3) == 0 => Op::Forget(u16s(WORDS[r.below(WORDS.len())].0)),
                    _ => {
                        commits += 1;
                        Op::Commit(commit(&mut r))
                    }
                })
                .collect()
        })
        .collect()
}

// every count after each step
fn run(data: &PinyinData, index: &WordIndex, steps: &[Vec<Op>], synced_each: bool) -> Vec<Vec<String>> {
    let log = Arc::new(Mutex::new(LearnLog::new(None, Arc::new(At(1_765_000_000_000)), LogOptions::default())));
    log.lock().expect("the log").open();
    let model = UserModel::new(&data.dictionary, &data.vocabulary, Some(index), None, false);
    let mut user = UserSide::learning(model, log.clone());
    let mut seqs: Vec<Option<i64>> = Vec::new();
    let mut out = Vec::new();
    for step in steps {
        for op in step {
            {
                let mut l = log.lock().expect("the log");
                match op {
                    Op::Commit(rows) => seqs.push(l.record(rows.clone(), &[], &[]).map(|c| c.seq)),
                    Op::Undo(i) => {
                        if let Some(seq) = seqs[*i].take() {
                            l.undo(seq);
                        }
                    }
                    Op::Pin(code, text, reading, on) => l.pin(code, text, reading, *on),
                    Op::Forget(text) => l.forget(text),
                }
            }
            if synced_each {
                user.sync();
            }
        }
        user.sync();
        out.push(counts(&user));
    }
    out
}

fn counts(user: &UserSide) -> Vec<String> {
    let (mut words, mut pairs) = (Vec::new(), Vec::new());
    user.model.for_each_count(
        &mut |e, c| words.push(format!("{}\t{c}", String::from_utf16_lossy(&e.text))),
        &mut |a, b, c| {
            pairs.push(format!("{}>{}\t{c}", String::from_utf16_lossy(&a.text), String::from_utf16_lossy(&b.text)))
        },
    );
    words.extend(pairs);
    // 联想's counts and the decoder's probabilities between the words' ids
    let ids: Vec<i32> = WORDS.iter().flat_map(|(t, _)| user.model.ids_of_text(&u16s(t))).collect();
    for &prev in &ids {
        user.model.for_each_predicted(prev, &mut |next, c| words.push(format!("{prev}~{next}\t{c}")));
        for &next in &ids {
            words.push(format!("{prev}:{next}\t{}", user.model.probability(prev, next)));
        }
    }
    words.sort();
    words
}

#[test]
fn several_records_count_as_written_one_by_one() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data");
    let buf = std::fs::read(path).expect("fixture.data");
    let data = PinyinData::open(&buf, true).expect("the fixture opens");
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let mut counted = 0;
    for seed in 0..100 {
        let steps = script(seed);
        let (each, once) = (run(&data, &index, &steps, true), run(&data, &index, &steps, false));
        for (i, (e, o)) in each.iter().zip(&once).enumerate() {
            assert_eq!(e, o, "seed {seed} step {i}");
        }
        counted += each.last().map_or(0, Vec::len);
    }
    assert!(counted > 0);
}
