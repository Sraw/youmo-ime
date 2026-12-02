// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Sessions of user acts on the Kotlin `LearnLog` under a made-up clock (`parity/learn-log`, recorded by ime-eval's
//! LearnLogParityTest), held to the Rust log's: the file's bytes after each act, the state, and folds of the last
//! file.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, AtomicI64, AtomicUsize, Ordering};
use youmo_engine::learn::clock::{DAY_MINUTES, LearnClock};
use youmo_engine::learn::log::{self, LearnLog, LogOptions};
use youmo_engine::learn::records::{Reader, SnapshotWriter};
use youmo_engine::learn::{Code, LearnRecord, Row, Words};
use youmo_engine::platform::StdFile;
use youmo_engine::store::crc32;
use youmo_engine::text::u16s;

const COMPACT_AT: u64 = 1500;

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/learn-log").join(name)
}

struct Clock {
    at: AtomicI64,
    zone: AtomicI32,
}

impl LearnClock for Clock {
    fn now(&self) -> i64 {
        self.at.load(Ordering::SeqCst)
    }

    fn offset(&self, _: i64) -> i32 {
        self.zone.load(Ordering::SeqCst)
    }
}

fn record(hex: &str) -> LearnRecord {
    let bytes: Vec<u8> = (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap()).collect();
    Reader::new().decode(bytes[4] as i8, &bytes[5..bytes.len() - 4]).unwrap()
}

fn stamped(r: LearnRecord, at: i32) -> LearnRecord {
    match r {
        LearnRecord::TableBlock { im, code, text, on, .. } => {
            LearnRecord::TableBlock { minute: at, im, code, text, on }
        }
        LearnRecord::TableOrderReset { im, .. } => LearnRecord::TableOrderReset { minute: at, im },
        LearnRecord::TableForget { im, code, text, .. } => LearnRecord::TableForget { minute: at, im, code, text },
        other => panic!("no event {other:?}"),
    }
}

fn long() -> Vec<Row> {
    (0..3)
        .map(|_| Row {
            flags: Row::WORD,
            code: Code::new(u16s("qp"), u16s("x")),
            prev: Vec::new(),
            words: Words::of(u16s(&"字".repeat(10_000)), Vec::new()),
            how: Row::HOW_FIRST,
            origin: Row::NONE,
            shown: Vec::new(),
        })
        .collect()
}

struct Runner {
    path: PathBuf,
    clock: Arc<Clock>,
    errors: Arc<AtomicUsize>,
    unkept: Arc<AtomicUsize>,
    seqs: Vec<i64>,
    out: String,
    log: LearnLog,
}

fn open(path: &Path, clock: &Arc<Clock>, errors: &Arc<AtomicUsize>, unkept: &Arc<AtomicUsize>) -> LearnLog {
    let (e, u) = (errors.clone(), unkept.clone());
    let mut log = LearnLog::new(
        Some(Arc::new(StdFile::new(path))),
        clock.clone(),
        LogOptions {
            on_error: Arc::new(move |_| {
                e.fetch_add(1, Ordering::SeqCst);
            }),
            compact_at: COMPACT_AT,
            unkept: Box::new(move || {
                u.fetch_add(1, Ordering::SeqCst);
            }),
            ..Default::default()
        },
    );
    log.open();
    log
}

fn shown<T: ToString>(v: Option<T>) -> String {
    v.map_or("-".into(), |v| v.to_string())
}

impl Runner {
    fn new(path: PathBuf) -> Runner {
        let clock = Arc::new(Clock { at: AtomicI64::new(1_765_000_000_000), zone: AtomicI32::new(8 * 3_600_000) });
        let errors = Arc::new(AtomicUsize::new(0));
        let unkept = Arc::new(AtomicUsize::new(0));
        let log = open(&path, &clock, &errors, &unkept);
        Runner { path, clock, errors, unkept, seqs: Vec::new(), out: String::new(), log }
    }

    fn last(&self, n: &str) -> i64 {
        let n: usize = n.parse().unwrap();
        self.seqs.len().checked_sub(n).map_or(-1, |i| self.seqs[i])
    }

    fn act(&mut self, line: &str) {
        let parts: Vec<&str> = line.split(' ').collect();
        let (name, args) = (parts[0], &parts[1..]);
        let result = match self.plain(name, args) {
            Some(r) => r,
            None => {
                let records: Vec<LearnRecord> = args.iter().map(|h| record(h)).collect();
                self.recorded(name, records)
            }
        };
        let mut snapshot = Vec::new();
        {
            let mut sink = |b: Vec<u8>| snapshot.extend_from_slice(&b);
            let mut w = SnapshotWriter::new(&mut sink, &HashMap::new());
            let state = self.log.state();
            for row in state.snapshot(state.cut) {
                w.write(&row);
            }
        }
        let bytes = std::fs::read(&self.path).unwrap_or_default();
        let s = self.log.state();
        writeln!(
            self.out,
            "{}\t{name}\t{result}\t{}\t{:08x}\t{:08x}\t{},{},{},{},{},{},{}\t{},{}",
            self.seqs.len(),
            bytes.len(),
            crc32(&bytes),
            crc32(&snapshot),
            s.version,
            s.english_version,
            s.table_blocks_version,
            s.table_words_version,
            s.day,
            s.local_day,
            s.last_minute,
            self.errors.load(Ordering::SeqCst),
            self.unkept.load(Ordering::SeqCst),
        )
        .unwrap();
    }

    fn plain(&mut self, name: &str, args: &[&str]) -> Option<String> {
        let header = youmo_engine::learn::records::FORMAT.header();
        Some(match name {
            "clock" => {
                self.clock.at.fetch_add(args[0].parse().unwrap(), Ordering::SeqCst);
                "-".into()
            }
            "zone" => {
                self.clock.zone.store(args[0].parse::<i64>().unwrap() as i32, Ordering::SeqCst);
                "-".into()
            }
            "undo" => self.log.undo(self.last(args[0])).to_string(),
            "undo_recent" => self.log.undo_recent(self.last(args[0]), None).to_string(),
            "reopen" => {
                self.log.close();
                self.log = open(&self.path, &self.clock, &self.errors, &self.unkept);
                "-".into()
            }
            "clear" => self
                .log
                .rewrite(&mut |_, to| {
                    to.extend_from_slice(&header);
                    true
                })
                .unwrap()
                .to_string(),
            "rewrite_same" => self
                .log
                .rewrite(&mut |bytes, to| {
                    to.extend_from_slice(bytes);
                    true
                })
                .unwrap()
                .to_string(),
            "drop_unwritten" => self.log.drop_unwritten().unwrap().to_string(),
            "forget_long" => {
                self.log.forget(&u16s(&"长".repeat(21_843)));
                "-".into()
            }
            _ => return None,
        })
    }

    fn recorded(&mut self, name: &str, records: Vec<LearnRecord>) -> String {
        use LearnRecord as R;
        let log = &mut self.log;
        let first = records[0].clone();
        match (name, first) {
            ("commit" | "commit_long", R::Commit(c)) => {
                let mut rows = c.rows;
                if name == "commit_long" {
                    rows.extend(long());
                }
                let seq = log.record(rows, &c.takes, &c.continued).map(|c| c.seq);
                self.seqs.extend(seq);
                shown(seq)
            }
            ("pin", R::Pin { code, text, reading, on, .. }) => {
                log.pin(&code, &text, &reading, on);
                "-".into()
            }
            ("forget", R::Forget { text, .. }) => {
                log.forget(&text);
                "-".into()
            }
            ("forget_phrase", R::PhraseForget { text, .. }) => {
                log.forget_phrase(&text);
                "-".into()
            }
            ("no_predict", R::NoPredict { prev, text, on, .. }) => {
                log.no_predict(&prev, &text, on);
                "-".into()
            }
            ("event", r) => log.event(|minute, _| stamped(r, minute)).to_string(),
            ("table_word", R::TableWordRow { im, code, text, .. }) => {
                log.remember_table_word(&im, &code, &text);
                "-".into()
            }
            ("drop_table_words", _) => {
                log.drop_table_words(&records);
                "-".into()
            }
            ("en", R::EnCommit(c)) => {
                let seq = log.record_english(&c.prev, &c.word, &c.typed, c.how).map(|c| c.seq);
                self.seqs.extend(seq);
                shown(seq)
            }
            ("en_add", R::EnAdd { word, on, .. }) => {
                log.add_english(&word, on);
                "-".into()
            }
            ("en_correct", R::EnCorrect { word, .. }) => {
                log.correct_english(&word);
                "-".into()
            }
            ("en_forget", R::EnForget { word, .. }) => {
                log.forget_english(&word);
                "-".into()
            }
            ("imports", _) => {
                log.imports(records);
                "-".into()
            }
            ("absorb", _) => log.absorb(&records).to_string(),
            (name, r) => panic!("no act {name} of {r:?}"),
        }
    }

    fn finish(mut self) -> String {
        self.log.close();
        let bytes = std::fs::read(&self.path).unwrap();
        let last = log::replay(&bytes).last_minute;
        let mut cut = last - 2 * DAY_MINUTES;
        while cut <= last + 1 {
            let mut folded = Vec::new();
            let did = log::fold(&bytes, cut, &mut folded).unwrap();
            writeln!(self.out, "fold\t{cut}\t{did}\t{:08x}", crc32(&folded)).unwrap();
            cut += 37;
        }
        self.out
    }
}

#[test]
fn keeps_its_log_as_kotlin() {
    for n in 0..4 {
        let script = std::fs::read_to_string(parity(&format!("session-{n}.txt"))).expect("parity/learn-log script");
        let expected = std::fs::read_to_string(parity(&format!("session-{n}.tsv"))).expect("parity/learn-log tsv");
        let dir = std::env::temp_dir().join(format!("youmo-learn-log-parity-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut runner = Runner::new(dir.join("learn.log"));
        for line in script.lines().filter(|l| !l.is_empty()) {
            runner.act(line);
        }
        let actual = runner.finish();
        let _ = std::fs::remove_dir_all(&dir);
        for (at, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
            assert_eq!(e, a, "session-{n} line {}", at + 1);
        }
        assert_eq!(expected.lines().count(), actual.lines().count(), "session-{n}: lines");
    }
}
