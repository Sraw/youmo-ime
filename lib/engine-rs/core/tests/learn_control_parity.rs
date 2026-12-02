// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Sessions of typing on the Kotlin `LearnLog` with a `LearningControl` attached, under a made-up clock
//! (`parity/learn-control`, recorded by ime-eval's LearnControlParityTest): acts taken back, 清掉最近, 清空学到的,
//! the older builds' files set aside and dropped; held to the Rust control's file, state and files after each act.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use youmo_engine::learn::LearnLog;
use youmo_engine::learn::LearnRecord;
use youmo_engine::learn::clock::LearnClock;
use youmo_engine::learn::control::learning_control::{self, SharedLog};
use youmo_engine::learn::control::{LearningControl, Span};
use youmo_engine::learn::log::LogOptions;
use youmo_engine::learn::records::{Reader, SnapshotWriter};
use youmo_engine::platform::{LogFile, StdFile, StdFiles, UserFiles};
use youmo_engine::store::crc32;

const COMPACT_AT: u64 = 1500;
const COPIES: [&str; 2] = ["learn.log.unreadable", "learn.log.unreadable.1"];
const NAMES: [&str; 6] = ["pinyin.user", "english.user", "wbx.log", "wbx.log.told", COPIES[0], COPIES[1]];

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/learn-control").join(name)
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

fn open(path: &Path, clock: &Arc<Clock>, errors: &Arc<AtomicUsize>) -> SharedLog {
    let e = errors.clone();
    let mut log = LearnLog::new(
        Some(Arc::new(StdFile::new(path))),
        clock.clone(),
        LogOptions {
            on_error: Arc::new(move |_| {
                e.fetch_add(1, Ordering::SeqCst);
            }),
            compact_at: COMPACT_AT,
            ..Default::default()
        },
    );
    log.open();
    Arc::new(Mutex::new(log))
}

fn lock(log: &SharedLog) -> std::sync::MutexGuard<'_, LearnLog> {
    log.lock().unwrap()
}

fn shown<T: ToString>(v: Option<T>) -> String {
    v.map_or("-".into(), |v| v.to_string())
}

struct Runner {
    dir: PathBuf,
    clock: Arc<Clock>,
    errors: Arc<AtomicUsize>,
    inverses: Arc<AtomicUsize>,
    seqs: Arc<Mutex<Vec<i64>>>,
    tokens: Vec<i64>,
    out: String,
    log: Arc<Mutex<SharedLog>>,
    control: LearningControl,
}

impl Runner {
    fn new(dir: PathBuf) -> Runner {
        let clock = Arc::new(Clock { at: AtomicI64::new(1_765_000_000_000), zone: AtomicI32::new(8 * 3_600_000) });
        let errors = Arc::new(AtomicUsize::new(0));
        let log = Arc::new(Mutex::new(open(&dir.join("learn.log"), &clock, &errors)));
        let files: Arc<dyn UserFiles> = Arc::new(StdFiles::new(&dir));
        let tables: Vec<Arc<dyn LogFile>> = vec![files.file("wbx.log")];
        let (held, f1, f2, e) = (log.clone(), files.clone(), files.clone(), errors.clone());
        let control = LearningControl::new(move || held.lock().unwrap().clone(), clock.clone())
            .legacy(move |all| learning_control::retired(&*f1, if all { &tables } else { &[] }))
            .copies(move || COPIES.iter().map(|n| f2.file(n)).collect())
            .on_error(move |_| {
                e.fetch_add(1, Ordering::SeqCst);
            });
        control.attach(&mut lock(&log.lock().unwrap()));
        Runner {
            dir,
            clock,
            errors,
            inverses: Arc::new(AtomicUsize::new(0)),
            seqs: Arc::new(Mutex::new(Vec::new())),
            tokens: Vec::new(),
            out: String::new(),
            log,
            control,
        }
    }

    fn shared(&self) -> SharedLog {
        self.log.lock().unwrap().clone()
    }

    fn run(mut self, script: &[&str]) -> String {
        let mut at = 0;
        while at < script.len() {
            let parts: Vec<&str> = script[at].split(' ').collect();
            at += 1;
            let result = if parts[0] == "act" {
                let n: usize = parts[1].parse().unwrap();
                let acts = &script[at..at + n];
                at += n;
                let (shared, seqs, inverses) = (self.shared(), self.seqs.clone(), self.inverses.clone());
                let token = self.control.undoable(
                    move || {
                        inverses.fetch_add(1, Ordering::SeqCst);
                    },
                    || {
                        for a in acts {
                            typed(&shared, &seqs, a);
                        }
                    },
                );
                self.tokens.push(token);
                token.to_string()
            } else {
                match self.plain(parts[0], parts.get(1).copied().unwrap_or("")) {
                    Some(r) => r,
                    None => typed(&self.shared(), &self.seqs, script[at - 1]),
                }
            };
            self.state(parts[0], &result);
        }
        self.out
    }

    fn state(&mut self, name: &str, result: &str) {
        let shared = self.shared();
        let log = lock(&shared);
        let mut snapshot = Vec::new();
        {
            let mut sink = |b: Vec<u8>| snapshot.extend_from_slice(&b);
            let mut w = SnapshotWriter::new(&mut sink, &HashMap::new());
            let state = log.state();
            for row in state.snapshot(state.cut) {
                w.write(&row);
            }
        }
        let bytes = std::fs::read(self.dir.join("learn.log")).unwrap_or_default();
        let there: String = NAMES
            .iter()
            .map(|n| {
                if self.dir.join(n).exists() {
                    '1'
                } else if self.dir.join(format!("{n}.cleared")).exists() {
                    'c'
                } else {
                    '0'
                }
            })
            .collect();
        let s = log.state();
        writeln!(
            self.out,
            "{}\t{name}\t{result}\t{}\t{:08x}\t{:08x}\t{},{},{},{},{},{},{}\t{},{},{there}",
            self.seqs.lock().unwrap().len(),
            bytes.len(),
            crc32(&bytes),
            crc32(&snapshot),
            s.version,
            s.english_version,
            s.table_blocks_version,
            s.table_words_version,
            s.day,
            s.cut,
            s.restored_minute,
            self.errors.load(Ordering::SeqCst),
            self.inverses.load(Ordering::SeqCst),
        )
        .unwrap();
    }

    fn named(&self, arg: &str) -> Vec<&'static str> {
        let mask: u32 = arg.parse().unwrap();
        NAMES.iter().enumerate().filter(|(i, _)| mask >> i & 1 == 1).map(|(_, n)| *n).collect()
    }

    fn plain(&mut self, name: &str, arg: &str) -> Option<String> {
        let nulled = |v: Option<i32>| v.map_or("null".to_string(), |v| v.to_string());
        Some(match name {
            "clock" => {
                self.clock.at.fetch_add(arg.parse().unwrap(), Ordering::SeqCst);
                "-".into()
            }
            "zone" => {
                self.clock.zone.store(arg.parse::<i64>().unwrap() as i32, Ordering::SeqCst);
                "-".into()
            }
            "undo" => {
                let seqs = self.seqs.lock().unwrap().clone();
                let n: usize = arg.parse().unwrap();
                let seq = seqs.len().checked_sub(n).map_or(-1, |i| seqs[i]);
                lock(&self.shared()).undo(seq).to_string()
            }
            "take_back" => {
                let n: usize = arg.parse().unwrap();
                let token = self.tokens.len().checked_sub(n).map_or(-1, |i| self.tokens[i]);
                self.control.take_back(token).name().into()
            }
            "clear_recent" => {
                let span = match arg {
                    "TEN_MINUTES" => Span::TenMinutes,
                    "HOUR" => Span::Hour,
                    "TODAY" => Span::Today,
                    _ => panic!("no span {arg}"),
                };
                let mut told = None;
                let cut = self.control.clear_recent(span, &mut |c| told = Some(c)).unwrap();
                format!("{}/{}", nulled(cut), nulled(told))
            }
            "clear_learned" => {
                let mut told = None;
                let done = self.control.clear_learned(arg == "true", &mut |c| told = Some(c)).unwrap();
                format!("{done}/{}", nulled(told))
            }
            "files" => {
                let made = self.named(arg).into_iter().filter(|n| {
                    std::fs::OpenOptions::new().write(true).create_new(true).open(self.dir.join(n)).is_ok()
                });
                made.count().to_string()
            }
            "aside" => {
                let moved = self.named(arg).into_iter().filter(|n| {
                    let from = self.dir.join(n);
                    from.exists() && std::fs::rename(&from, self.dir.join(format!("{n}.cleared"))).is_ok()
                });
                moved.count().to_string()
            }
            "resume" => {
                let resumed = self.control.resume_drop();
                self.control.finish_drop();
                resumed.to_string()
            }
            "reopen" => {
                lock(&self.shared()).close();
                let log = open(&self.dir.join("learn.log"), &self.clock, &self.errors);
                self.control.attach(&mut lock(&log));
                *self.log.lock().unwrap() = log;
                "-".into()
            }
            "restored" => lock(&self.shared()).event(|minute, _| LearnRecord::Restored { minute }).to_string(),
            _ => return None,
        })
    }
}

fn typed(shared: &SharedLog, seqs: &Mutex<Vec<i64>>, line: &str) -> String {
    use LearnRecord as R;
    let parts: Vec<&str> = line.split(' ').collect();
    let records: Vec<LearnRecord> = parts[1..].iter().map(|h| record(h)).collect();
    let mut log = lock(shared);
    match (parts[0], records[0].clone()) {
        ("commit", R::Commit(c)) => {
            let seq = log.record(c.rows, &c.takes, &c.continued).map(|c| c.seq);
            seqs.lock().unwrap().extend(seq);
            shown(seq)
        }
        ("en", R::EnCommit(c)) => {
            let seq = log.record_english(&c.prev, &c.word, &c.typed, c.how).map(|c| c.seq);
            seqs.lock().unwrap().extend(seq);
            shown(seq)
        }
        ("pin", R::Pin { code, text, reading, on, .. }) => {
            log.pin(&code, &text, &reading, on);
            "-".into()
        }
        ("no_predict", R::NoPredict { prev, text, on, .. }) => {
            log.no_predict(&prev, &text, on);
            "-".into()
        }
        ("block", R::TableBlock { im, code, text, on, .. }) => {
            log.event(|minute, _| R::TableBlock { minute, im, code, text, on }).to_string()
        }
        ("forget", R::Forget { text, .. }) => {
            log.forget(&text);
            "-".into()
        }
        ("table_word", R::TableWordRow { im, code, text, .. }) => {
            log.remember_table_word(&im, &code, &text);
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

#[test]
fn controls_its_log_as_kotlin() {
    for n in 0..3 {
        let script = std::fs::read_to_string(parity(&format!("session-{n}.txt"))).expect("parity/learn-control script");
        let expected = std::fs::read_to_string(parity(&format!("session-{n}.tsv"))).expect("parity/learn-control tsv");
        let dir = std::env::temp_dir().join(format!("youmo-learn-control-parity-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let lines: Vec<&str> = script.lines().filter(|l| !l.is_empty()).collect();
        let actual = Runner::new(dir.clone()).run(&lines);
        let _ = std::fs::remove_dir_all(&dir);
        for (at, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
            assert_eq!(e, a, "session-{n} line {}", at + 1);
        }
        assert_eq!(expected.lines().count(), actual.lines().count(), "session-{n}: lines");
    }
}
