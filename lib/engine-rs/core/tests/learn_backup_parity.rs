// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Learning's backups and the controls around them (`parity/learn-backup`): long-press menus' rows, ops and reasons;
//! sessions of typing on a log with automatic backups, copies, every backup op, restores of this install's and other
//! installs' backups (an older build's, a later build's, a bare log, an export, garbled and torn ones), 退回恢复前,
//! clears, restore stashes taken (one resumed), install ids and the lexicon page's lists; held to the file, state,
//! lists and files after each act.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use youmo_engine::learn::LearnLog;
use youmo_engine::learn::LearnRecord;
use youmo_engine::learn::backup::{
    AddressData, BackupControl, BackupHead, Backups, LearningBackups, ListedWord, backups, learn_backup, restore_stash,
};
use youmo_engine::learn::clock::LearnClock;
use youmo_engine::learn::control::learning_control::SharedLog;
use youmo_engine::learn::control::learning_menu::{self, Row};
use youmo_engine::learn::control::learning_op::{BlockScope, CandidateAct, Menu, MenuItem, OnCandidate, Why, WordKind};
use youmo_engine::learn::control::lexicon_view::{Ask, WordPlaces};
use youmo_engine::learn::control::{BackupOp, BackupResult, LearningControl, LearningOp, Span, lexicon_view};
use youmo_engine::learn::habit_ranker::Tier;
use youmo_engine::learn::log::LogOptions;
use youmo_engine::learn::records::{Reader, SnapshotWriter};
use youmo_engine::learn::{Code, LearnState};
use youmo_engine::platform::{LogFile, StdFile, StdFiles, UserFiles};
use youmo_engine::runtime::{UserWord, UserWordKind};
use youmo_engine::store::crc32;
use youmo_engine::text::{Text, is_whitespace, lossy, u16s};
use youmo_engine::user::backup_lists::BackupLists;

const COMPACT_AT: u64 = 4000;
const INSTALL: i64 = 4_242_424_242;
const START: i64 = 1_765_000_000_000;

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/learn-backup").join(name)
}

fn unhex(hex: &str) -> Vec<u8> {
    (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap()).collect()
}

fn record(hex: &str) -> LearnRecord {
    let bytes = unhex(hex);
    Reader::new().decode(bytes[4] as i8, &bytes[5..bytes.len() - 4]).unwrap()
}

// --- the menus

fn tier(name: &str) -> Option<Tier> {
    Some(match name {
        "PINNED" => Tier::Pinned,
        "FIRST_HERE" => Tier::FirstHere,
        "ACROSS" => Tier::Across,
        "ALONE" => Tier::Alone,
        "USED" => Tier::Used,
        "FLOORED" => Tier::Floored,
        "LIFTED" => Tier::Lifted,
        "MINE" => Tier::Mine,
        "DICTIONARY" => Tier::Dictionary,
        "IMPORTED" => Tier::Imported,
        "-" => return None,
        _ => panic!("no tier {name}"),
    })
}

const ROWS: [(Row, &str); 11] = [
    (Row::Delete, "DELETE"),
    (Row::Forget, "FORGET"),
    (Row::Block, "BLOCK"),
    (Row::Pin, "PIN"),
    (Row::Unpin, "UNPIN"),
    (Row::Demote, "DEMOTE"),
    (Row::Undemote, "UNDEMOTE"),
    (Row::DeletePhrase, "DELETE_PHRASE"),
    (Row::DeleteCommonWord, "DELETE_COMMON_WORD"),
    (Row::NoPredict, "NO_PREDICT"),
    (Row::Why, "WHY"),
];

fn row_name(row: Row) -> &'static str {
    ROWS.iter().find(|(r, _)| *r == row).unwrap().1
}

fn item(name: &str) -> MenuItem {
    match name {
        "DELETE" => MenuItem::Delete,
        "BLOCK" => MenuItem::Block,
        "PIN" => MenuItem::Pin,
        "UNPIN" => MenuItem::Unpin,
        "DEMOTE" => MenuItem::Demote,
        "UNDEMOTE" => MenuItem::Undemote,
        "DELETE_PHRASE" => MenuItem::DeletePhrase,
        "DELETE_COMMON_WORD" => MenuItem::DeleteCommonWord,
        "NO_PREDICT" => MenuItem::NoPredict,
        "WHY" => MenuItem::Why,
        _ => panic!("no item {name}"),
    }
}

fn word_kind(name: &str) -> WordKind {
    match name {
        "DICTIONARY" => WordKind::Dictionary,
        "MINE" => WordKind::Mine,
        "ADDED" => WordKind::Added,
        "IMPORTED" => WordKind::Imported,
        _ => panic!("no kind {name}"),
    }
}

fn act(name: &str) -> CandidateAct {
    match name {
        "Menu" => CandidateAct::Menu,
        "Delete" => CandidateAct::Delete,
        "Block" => CandidateAct::Block,
        "Pin" => CandidateAct::Pin,
        "Unpin" => CandidateAct::Unpin,
        "NoPredict" => CandidateAct::NoPredict,
        "Report" => CandidateAct::Report,
        _ => panic!("no act {name}"),
    }
}

fn shown_op(op: &LearningOp) -> String {
    let on = |o: &OnCandidate| format!("{}:{}:{}", o.act.name(), o.index, lossy(&o.text));
    match op {
        LearningOp::OnPage(o) => format!("OnPage({})", on(o)),
        LearningOp::OnCandidate(o) => on(o),
        _ => panic!("not a candidate's op: {op:?}"),
    }
}

fn menus(script: &[&str]) -> String {
    let mut out = String::new();
    for line in script {
        let p: Vec<&str> = line.split(' ').collect();
        let answer = match p[0] {
            "menu" => {
                let items = if p[2] == "-" { Vec::new() } else { p[2].split(',').map(item).collect() };
                let menu =
                    Menu { text: u16s("字"), kind: word_kind(p[1]), items, why: None, scope: BlockScope::Everywhere };
                let rows: Vec<String> = learning_menu::rows(&menu)
                    .into_iter()
                    .map(|r| format!("{}/{}", row_name(r), learning_menu::confirms(r)))
                    .collect();
                rows.join(",")
            }
            "op" => {
                let row = ROWS.iter().find(|(_, n)| *n == p[1]).unwrap().0;
                learning_menu::op(row, p[2].parse().unwrap(), u16s(p[3]), p[4] == "true")
                    .map_or("null".into(), |o| shown_op(&o))
            }
            "at" => {
                let op = OnCandidate::new(act(p[1]), p[2].parse().unwrap(), u16s(p[3]));
                let moved = op.at(p[4].parse().unwrap(), if p[5] == "-" { None } else { Some(u16s(p[5])) });
                let paged = learning_menu::on_candidate(moved.clone(), true);
                format!("{} {}", shown_op(&LearningOp::OnCandidate(moved)), shown_op(&paged))
            }
            "why" => {
                let why = (p[3] != "none").then(|| Why {
                    tier: tier(p[1]),
                    uses: p[2].parse().unwrap(),
                    code: (p[3] != "-").then(|| Code { kind: u16s(p[3]), keys: u16s("ab") }),
                    whole: if p[4] == "-" { Text::new() } else { u16s(p[4]) },
                    remembered: p[5] == "true",
                    long: p[6] == "true",
                    demoted: p[7] == "true",
                });
                learning_menu::reason(why.as_ref()).name().into()
            }
            _ => panic!("no menu line {}", p[0]),
        };
        writeln!(out, "{line}\t{answer}").unwrap();
    }
    out
}

#[test]
fn menus_as_recorded() {
    let script = std::fs::read_to_string(parity("menu.txt")).expect("parity/learn-backup menu");
    let lines: Vec<&str> = script.lines().filter(|l| !l.is_empty()).collect();
    youmo_golden::hold(parity("menu.tsv"), &menus(&lines));
}

// --- the sessions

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

/// What the app keeps beside the learning: the word lists, voice's marks and the address book.
#[derive(Default)]
struct Lists {
    added: Vec<ListedWord>,
    blocked: Vec<ListedWord>,
    voice: Vec<Text>,
    book: Option<AddressData>,
}

fn trim(s: &[u16]) -> &[u16] {
    let start = s.iter().position(|&c| !is_whitespace(c)).unwrap_or(s.len());
    let end = s.iter().rposition(|&c| !is_whitespace(c)).map_or(start, |e| e + 1);
    &s[start..end]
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

fn counter(errors: &Arc<AtomicUsize>) -> impl Fn(io::Error) + Send + Sync + 'static {
    let e = errors.clone();
    move |_| {
        e.fetch_add(1, Ordering::SeqCst);
    }
}

fn head(h: Option<&BackupHead>) -> String {
    h.map_or("-".into(), |h| format!("{}/{}/{}/{}/{}", h.time, h.day, h.install_id, h.kind, lossy(&h.version)))
}

fn shown(r: &BackupResult) -> String {
    let kept: Vec<String> =
        r.backups.iter().map(|b| format!("{},{},{},{}", b.name, head(Some(&b.head)), b.own, b.size)).collect();
    let bytes = r.bytes.as_ref().map_or("-".into(), |b| format!("{}/{:08x}", b.len(), crc32(b)));
    format!(
        "ok={} kept=[{}] revert={} head={} own={} bytes={bytes} error={}",
        r.ok,
        kept.join(";"),
        r.can_revert,
        head(r.head.as_ref()),
        r.own,
        r.error.as_deref().unwrap_or("null")
    )
}

fn crc(bytes: &[u8]) -> String {
    format!("{:08x}", crc32(bytes))
}

// every file under [dir] but the log and the list the goldens were recorded without, with its length and CRC
fn tree(dir: &Path) -> String {
    let Ok(read) = std::fs::read_dir(dir) else { return String::new() };
    let mut names: Vec<String> = read.map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    let shown: Vec<String> = names
        .into_iter()
        .filter(|n| n != "learn.log" && n != "learn.log.kept" && n != backups::BEFORE_RESTORE_STASHES)
        .map(|n| {
            let f = dir.join(&n);
            if f.is_dir() {
                format!("{n}/[{}]", tree(&f))
            } else {
                let b = std::fs::read(&f).unwrap();
                format!("{n}:{}:{}", b.len(), crc(&b))
            }
        })
        .collect();
    shown.join(";")
}

fn typed(shared: &SharedLog, seqs: &mut Vec<i64>, line: &str) -> String {
    use LearnRecord as R;
    let parts: Vec<&str> = line.split(' ').collect();
    let records: Vec<LearnRecord> = parts[1..].iter().map(|h| record(h)).collect();
    let mut log = shared.lock().unwrap();
    let opt = |v: Option<i64>| v.map_or("-".into(), |v| v.to_string());
    match (parts[0], records[0].clone()) {
        ("commit", R::Commit(c)) => {
            let seq = log.record(c.rows, &c.takes, &c.continued).map(|c| c.seq);
            seqs.extend(seq);
            opt(seq)
        }
        ("en", R::EnCommit(c)) => {
            let seq = log.record_english(&c.prev, &c.word, &c.typed, c.how).map(|c| c.seq);
            seqs.extend(seq);
            opt(seq)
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
        ("forget", R::ForgetUnsaid { text, .. }) => {
            log.delete(&text);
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

struct Runner {
    root: PathBuf,
    user: PathBuf,
    clock: Arc<Clock>,
    errors: Arc<AtomicUsize>,
    files: Arc<dyn UserFiles>,
    seqs: Vec<i64>,
    out: String,
    slots: Vec<Vec<u8>>,
    lists: Arc<Mutex<Lists>>,
    installs: usize,
    log: Arc<Mutex<SharedLog>>,
    control: LearningControl,
    backups: BackupControl<'static>,
    // what the control's on_disk says of the lists and the record: all on the disk, for the goldens
    saved: Arc<AtomicBool>,
}

fn held(log: &Arc<Mutex<SharedLog>>) -> SharedLog {
    log.lock().unwrap().clone()
}

impl Runner {
    fn new(root: PathBuf, session: usize) -> Runner {
        let clock = Arc::new(Clock { at: AtomicI64::new(START), zone: AtomicI32::new(8 * 3_600_000) });
        let user = root.join("user");
        std::fs::create_dir_all(&user).unwrap();
        let files: Arc<dyn UserFiles> = Arc::new(StdFiles::new(&user));
        let errors = Arc::new(AtomicUsize::new(0));
        let lists = Arc::new(Mutex::new(Lists::default()));
        let log = Arc::new(Mutex::new(open(&user.join("learn.log"), &clock, &errors)));
        let at = log.clone();
        let control = LearningControl::new(move || held(&at), clock.clone()).on_error(counter(&errors));
        control.attach(&mut held(&log).lock().unwrap());
        let made =
            Backups::new(Some(files.dir(backups::DIR)), INSTALL, Arc::new(counter(&errors)), None, clock.clone());
        let (l1, l2, l3, l4, l5) = (lists.clone(), lists.clone(), lists.clone(), lists.clone(), lists.clone());
        let (s1, s2, s3) = (log.clone(), log.clone(), log.clone());
        let mut control_b = BackupControl::new(
            made,
            clock.clone(),
            u16s("0.7.0"),
            move |f| f(held(&s1).lock().unwrap().state()),
            move || {
                let l = l1.lock().unwrap();
                (l.added.clone(), l.blocked.clone())
            },
            move |t| held(&s2).lock().unwrap().rewrite(t),
            move |a, b| {
                let mut l = l2.lock().unwrap();
                for w in a {
                    if !l.added.contains(w) {
                        l.added.push(w.clone());
                    }
                }
                for w in b {
                    if !l.blocked.contains(w) {
                        l.blocked.push(w.clone());
                    }
                }
            },
            move |a, b| {
                let mut l = l3.lock().unwrap();
                l.added.retain(|w| !a.contains(w));
                l.blocked.retain(|w| !b.contains(w));
            },
            move |lines| import(&l4, &held(&s3), lines),
            BackupLists,
        );
        if session % 2 == 0 {
            let path = user.join("learn.log");
            control_b = control_b.log_bytes(move || Ok(std::fs::read(&path).ok()));
        }
        let (b1, b2, v1) = (l5.clone(), l5.clone(), l5);
        let v2 = v1.clone();
        let control_b = control_b
            .addresses(
                move || b1.lock().unwrap().book.clone(),
                move |data, merge| {
                    let mut l = b2.lock().unwrap();
                    l.book = Some(match (&l.book, merge) {
                        (Some(it), true) => AddressData {
                            counts: plus(&it.counts, &data.counts),
                            addresses: plus(&it.addresses, &data.addresses),
                        },
                        _ => data.clone(),
                    });
                },
            )
            .voice_always(
                move || {
                    let l = v1.lock().unwrap();
                    l.voice.iter().filter(|t| l.added.iter().any(|w| &w.text == *t)).cloned().collect()
                },
                move |texts, merge| {
                    let mut l = v2.lock().unwrap();
                    let mut next: Vec<Text> = if merge { l.voice.clone() } else { Vec::new() };
                    for t in texts {
                        if l.added.iter().any(|w| &w.text == t) && !next.contains(t) {
                            next.push(t.clone());
                        }
                    }
                    l.voice = next;
                },
            );
        let saved = Arc::new(AtomicBool::new(true));
        let on_disk = saved.clone();
        let control_b = control_b.on_disk(|| true, move || on_disk.load(Ordering::SeqCst));
        control_b.claim(&mut held(&log).lock().unwrap()).unwrap();
        Runner {
            root,
            user,
            clock,
            errors,
            files,
            seqs: Vec::new(),
            out: String::new(),
            slots: Vec::new(),
            lists,
            installs: 0,
            log,
            control,
            backups: control_b,
            saved,
        }
    }

    fn run(mut self, script: &[&str]) -> String {
        for line in script {
            self.step(line);
        }
        self.out
    }

    fn step(&mut self, line: &str) {
        let parts: Vec<&str> = line.split(' ').collect();
        let result = match self.plain(&parts) {
            Some(r) => r,
            None => {
                let r = typed(&held(&self.log), &mut self.seqs, line);
                if parts[0] == "commit" && r != "-" {
                    self.backups.after_commit().unwrap();
                }
                r
            }
        };
        self.state(parts[0], &result);
    }

    fn state(&mut self, name: &str, result: &str) {
        let shared = held(&self.log);
        let log = shared.lock().unwrap();
        let s: &LearnState = log.state();
        let mut snapshot = Vec::new();
        {
            let mut sink = |b: Vec<u8>| snapshot.extend_from_slice(&b);
            let mut w = SnapshotWriter::new(&mut sink, &HashMap::new());
            for row in s.snapshot(s.cut) {
                w.write(&row);
            }
        }
        let bytes = std::fs::read(self.user.join("learn.log")).unwrap_or_default();
        let l = self.lists.lock().unwrap();
        let joined =
            |ws: &[ListedWord], blocked: bool| ws.iter().map(|w| lossy(&w.line(blocked))).collect::<Vec<_>>().join(",");
        let lists = [
            joined(&l.added, false),
            joined(&l.blocked, true),
            l.voice.iter().map(|t| lossy(t)).collect::<Vec<_>>().join(","),
            l.book.as_ref().map_or("-".into(), |b| format!("{}/{}", lossy(&b.counts), lossy(&b.addresses))),
        ];
        writeln!(
            self.out,
            "{}\t{name}\t{result}\t{}\t{}\t{}\t{},{},{},{},{},{},{},{},{}\t{}\t{}\t{}",
            self.seqs.len(),
            bytes.len(),
            crc(&bytes),
            crc(&snapshot),
            s.version,
            s.english_version,
            s.table_blocks_version,
            s.table_words_version,
            s.day,
            s.cut,
            s.restored_minute,
            s.last_minute,
            s.next_seq,
            lists.join("|"),
            tree(&self.user),
            self.errors.load(Ordering::SeqCst),
        )
        .unwrap();
    }

    fn kept(&self, i: i32) -> String {
        match i {
            -1 => backups::BEFORE_RESTORE.into(),
            -2 => "a/b.fxlb".into(),
            -3 => "nope.fxlb".into(),
            _ => {
                let list = self.backups.backups.list();
                if list.is_empty() { "none.fxlb".into() } else { list[i as usize % list.len()].name.clone() }
            }
        }
    }

    fn op(&self, op: BackupOp) -> String {
        shown(&self.backups.run(&op))
    }

    fn write(&self, path: &str, bytes: &[u8]) {
        let f = self.user.join(path);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, bytes).unwrap();
    }

    fn plain(&mut self, p: &[&str]) -> Option<String> {
        let nulled = |v: Option<i32>| v.map_or("null".to_string(), |v| v.to_string());
        let held_lists = self.lists.clone();
        let lists = || held_lists.lock().unwrap();
        Some(match p[0] {
            "clock" => {
                self.clock.at.fetch_add(p[1].parse().unwrap(), Ordering::SeqCst);
                "-".into()
            }
            "zone" => {
                self.clock.zone.store(p[1].parse::<i64>().unwrap() as i32, Ordering::SeqCst);
                "-".into()
            }
            "slot" => {
                self.slots.push(unhex(p[1]));
                (self.slots.len() - 1).to_string()
            }
            "copy" => {
                let r = self.backups.run(&BackupOp::Copy);
                self.slots.push(r.bytes.clone().unwrap_or_default());
                shown(&r)
            }
            "torn" => {
                let b = &self.slots[p[1].parse::<usize>().unwrap()];
                let cut: i64 = p[2].parse().unwrap();
                let size = b.len() as i64;
                let keep = (size - 1 - cut * (size / 40).max(1)).max(0) as usize;
                let torn = b[..keep.min(b.len())].to_vec();
                self.slots.push(torn);
                self.slots.last().unwrap().len().to_string()
            }
            "garbled" => {
                let mut b = self.slots[p[1].parse::<usize>().unwrap()].clone();
                if b.len() > 8 {
                    let at = 8 + p[2].parse::<usize>().unwrap() % (b.len() - 8);
                    b[at] ^= p[3].parse::<u8>().unwrap();
                }
                let n = b.len();
                self.slots.push(b);
                n.to_string()
            }
            "peek" => self.op(BackupOp::Peek(self.slots[p[1].parse::<usize>().unwrap()].clone())),
            "restore" => self.op(BackupOp::Restore(self.slots[p[1].parse::<usize>().unwrap()].clone())),
            "kept" => self.op(BackupOp::Kept),
            "restore_kept" => self.op(BackupOp::RestoreKept(self.kept(p[1].parse().unwrap()))),
            "delete" => self.op(BackupOp::Delete(self.kept(p[1].parse().unwrap()))),
            "revert" => self.op(BackupOp::Revert),
            "auto" => self.op(BackupOp::SetAuto(p[1] == "true")),
            "clear_recent" => {
                let span = match p[1] {
                    "TEN_MINUTES" => Span::TenMinutes,
                    "HOUR" => Span::Hour,
                    "TODAY" => Span::Today,
                    _ => panic!("no span {}", p[1]),
                };
                let mut told = None;
                let backups = &self.backups;
                let cut = match self.control.clear_recent(span, &mut |m| {
                    told = Some(m);
                    backups.invalidate(m);
                }) {
                    Ok(c) => nulled(c),
                    Err(_) => {
                        self.errors.fetch_add(1, Ordering::SeqCst);
                        "failed".into()
                    }
                };
                if cut != "null" {
                    self.backups.save_if_on();
                }
                format!("{cut}/{}", nulled(told))
            }
            "clear_learned" => {
                let all = p[1] == "true";
                let mut told = None;
                let backups = &self.backups;
                let done = match self.control.clear_learned(all, &mut |m| {
                    told = Some(m);
                    backups.invalidate(m);
                }) {
                    Ok(d) => d.to_string(),
                    Err(_) => {
                        self.errors.fetch_add(1, Ordering::SeqCst);
                        "failed".into()
                    }
                };
                if done == "true" && all {
                    let mut l = lists();
                    l.added.clear();
                    l.blocked.clear();
                    l.voice.clear();
                }
                if done != "false" {
                    self.backups.save_if_on();
                }
                format!("{done}/{}", nulled(told))
            }
            "claim" => {
                self.backups.claim(&mut held(&self.log).lock().unwrap()).unwrap();
                "-".into()
            }
            "reopen" => {
                held(&self.log).lock().unwrap().close();
                let log = open(&self.user.join("learn.log"), &self.clock, &self.errors);
                self.control.attach(&mut log.lock().unwrap());
                *self.log.lock().unwrap() = log.clone();
                self.backups.claim(&mut log.lock().unwrap()).unwrap();
                "-".into()
            }
            "list_add" | "list_block" => {
                let w = ListedWord::new(u16s(p[1]), u16s(p[2]));
                let mut l = lists();
                let list = if p[0] == "list_add" { &mut l.added } else { &mut l.blocked };
                let new = !list.contains(&w);
                if new {
                    list.push(w);
                }
                new.to_string()
            }
            "list_drop" => {
                let mut l = lists();
                if l.added.is_empty() {
                    "-".into()
                } else {
                    let i = p[1].parse::<usize>().unwrap() % l.added.len();
                    lossy(&l.added.remove(i).line(false))
                }
            }
            "voice" => {
                let mut l = lists();
                if l.added.is_empty() {
                    "-".into()
                } else {
                    let t = l.added[p[1].parse::<usize>().unwrap() % l.added.len()].text.clone();
                    if let Some(i) = l.voice.iter().position(|v| *v == t) {
                        l.voice.remove(i);
                        "off".into()
                    } else {
                        l.voice.push(t);
                        "on".into()
                    }
                }
            }
            "book" => {
                lists().book = Some(AddressData { counts: u16s(p[1]), addresses: u16s(p[2]) });
                "-".into()
            }
            "put_kept" => {
                self.write(&format!("{}/{}", backups::DIR, p[2]), &self.slots[p[1].parse::<usize>().unwrap()]);
                "-".into()
            }
            "stash_backup" => {
                let at = format!("{}/{}/{}", restore_stash::DIR, p[1], restore_stash::BACKUP);
                self.write(&at, &self.slots[p[2].parse::<usize>().unwrap()]);
                "-".into()
            }
            "stash_file" => {
                self.write(&format!("{}/{}/{}", restore_stash::DIR, p[1], p[2]), &unhex(p[3]));
                "-".into()
            }
            "take_stashes" => self.take_stashes(),
            "half_restore" => {
                // a restore killed once its copy for 退回恢复前 was saved
                match self
                    .backups
                    .bytes(BackupHead::BEFORE_RESTORE)
                    .and_then(|b| self.backups.backups.save_before_restore(&b))
                {
                    Ok(()) => "-".into(),
                    Err(_) => "failed".into(),
                }
            }
            "lexicon" => self.lexicon(),
            "install" => self.install(p[1]),
            _ => return None,
        })
    }

    // StashIntake.takeAll, as the engine's start runs it
    fn take_stashes(&mut self) -> String {
        let root = self.files.dir(restore_stash::DIR);
        if !root.exists() {
            return "none".into();
        }
        let mut done = Vec::new();
        let on_error = counter(&self.errors);
        for (dir, time) in restore_stash::pending(&*root) {
            let backup = match restore_stash::read(&*dir, &BackupLists, &on_error) {
                Ok(b) => b,
                Err(_) => {
                    self.errors.fetch_add(1, Ordering::SeqCst);
                    restore_stash::set_aside(&*self.files, &*dir);
                    done.push(format!("{time}:aside"));
                    continue;
                }
            };
            if self.backups.restore(backup, Some(time)).is_err() {
                // it and later ones wait for the next start, in order
                self.errors.fetch_add(1, Ordering::SeqCst);
                done.push(format!("{time}:wait"));
                return done.join(",");
            }
            dir.delete_all();
            done.push(format!("{time}:merged"));
        }
        if root.files().is_empty() && root.dirs().is_empty() {
            root.delete();
        }
        if done.is_empty() { "-".into() } else { done.join(",") }
    }

    fn lexicon(&self) -> String {
        let shared = held(&self.log);
        let log = shared.lock().unwrap();
        let state = log.state();
        let l = self.lists.lock().unwrap();
        let mut words: Vec<UserWord> = Vec::new();
        words.extend(l.added.iter().map(|w| UserWord::new(w.text.clone(), w.code.clone(), UserWordKind::Added)));
        words.extend(l.blocked.iter().map(|w| UserWord::new(w.text.clone(), w.code.clone(), UserWordKind::Blocked)));
        let mut mine: Vec<&Text> = state.mine.keys().collect();
        mine.sort();
        words.extend(
            mine.into_iter().map(|t| UserWord::new(t.clone(), state.mine[t].reading.clone(), UserWordKind::Learned)),
        );
        words.extend(state.table_words.keys().map(|(im, code, text)| {
            let mut w = UserWord::new(text.clone(), code.clone(), UserWordKind::Learned);
            w.table = im.clone();
            w
        }));
        words.push(UserWord::new(u16s("无名"), u16s("wu ming"), UserWordKind::Learned));
        let dated = lexicon_view::dated(state, &words);
        let kind = |k: UserWordKind| match k {
            UserWordKind::Added => "ADDED",
            UserWordKind::Learned => "LEARNED",
            UserWordKind::Blocked => "BLOCKED",
        };
        let shown: Vec<String> = dated
            .iter()
            .map(|w| format!("{}:{}:{}:{}:{}", lossy(&w.text), kind(w.kind), w.last_used, w.idle, w.order))
            .collect();
        let arranged: Vec<String> = [(false, false), (true, false), (false, true), (true, true)]
            .iter()
            .map(|&(recent, unused)| {
                let page = WordPlaces::new(dated.iter().map(|w| (lossy(&w.text), lossy(&w.pinyin), w.order, w.idle)));
                let a = page.listed(Ask { query: "", recent_first: recent, unused_only: unused });
                a.places.iter().map(|&i| lossy(&dated[i as usize].text)).collect::<Vec<_>>().join(",")
            })
            .collect();
        format!("{};;{}", shown.join(","), arranged.join(";"))
    }

    fn install(&mut self, variant: &str) -> String {
        let f = self.root.join(format!("install-{}", self.installs));
        self.installs += 1;
        match variant {
            "valid" => std::fs::write(&f, "1234567890123").unwrap(),
            "padded" => std::fs::write(&f, "  -42\n").unwrap(),
            "garbled" => std::fs::write(&f, "12ab").unwrap(),
            _ => {}
        }
        let file = StdFile::new(&f);
        let id = backups::install_id(Some(&file as &dyn LogFile), &counter(&self.errors));
        if variant == "valid" || variant == "padded" {
            return id.to_string();
        }
        let kept = std::fs::read_to_string(&f).unwrap();
        format!("new:{}:{}", id != 0, kept.trim().parse::<i64>().ok() == Some(id))
    }
}

fn import(lists: &Mutex<Lists>, log: &SharedLog, lines: Vec<Text>) -> io::Result<()> {
    for raw in lines {
        let line = trim(&raw);
        if line.is_empty() || line[0] == u16::from(b'#') {
            continue;
        }
        if lossy(line) == "FAIL" {
            return Err(io::Error::other("import failed"));
        }
        if lossy(line) == "LEARN" {
            log.lock().unwrap().pin(&learned_code(), &u16s("拟"), &u16s("ni"), true);
            continue;
        }
        let blocks = line[0] == u16::from(b'!');
        let rest = if blocks { &line[1..] } else { line };
        let fields: Vec<&[u16]> = rest.split(|&c| c == u16::from(b' ')).collect();
        if fields.len() != 2 {
            return Err(io::Error::other("an unreadable line"));
        }
        let w = ListedWord::new(fields[0].to_vec(), fields[1].to_vec());
        let mut l = lists.lock().unwrap();
        let list = if blocks { &mut l.blocked } else { &mut l.added };
        if !list.contains(&w) {
            list.push(w);
        }
    }
    Ok(())
}

fn plus(a: &[u16], b: &[u16]) -> Text {
    let mut out = a.to_vec();
    out.push(u16::from(b'+'));
    out.extend_from_slice(b);
    out
}

#[test]
fn backs_up_its_learning_as_recorded() {
    youmo_golden::each(0..3, |n| {
        let script = std::fs::read_to_string(parity(&format!("session-{n}.txt"))).expect("parity/learn-backup script");
        let dir = std::env::temp_dir().join(format!("youmo-learn-backup-parity-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let lines: Vec<&str> = script.lines().filter(|l| !l.is_empty()).collect();
        let actual = Runner::new(dir.clone(), n).run(&lines);
        let _ = std::fs::remove_dir_all(&dir);
        youmo_golden::hold(parity(&format!("session-{n}.tsv")), &actual);
    });
    youmo_golden::no_more(parity("session-3.txt"));
}

/// No golden has before-restore.unsaved: a restore the disk took only part of is tried again
/// from the copy its first try made while nothing was typed and the rest did not reach the disk, else from a copy made
/// anew, so 退回恢复前 never drops what was typed since; and the page is told when the copy is from.
// @Uat("WD-46")
#[test]
fn a_restore_not_all_saved_keeps_its_first_copy_only_till_typed_or_saved() {
    let script = std::fs::read_to_string(parity("session-0.txt")).unwrap();
    let commit = script.lines().find(|l| l.starts_with("commit ")).unwrap();
    // (typed, saved) between the two tries
    for (typed, saved) in [(false, false), (true, false), (true, true), (false, true)] {
        let dir = std::env::temp_dir().join(format!("youmo-unsaved-restore-{}-{typed}-{saved}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut r = Runner::new(dir.clone(), 1);
        for line in ["clock 86400000", commit, "copy", "clock 60000"] {
            r.step(line);
        }
        let backup = BackupOp::Restore(r.slots[0].clone());
        let copy_time = |r: &Runner| r.backups.run(&BackupOp::Kept).revert_time;
        r.saved.store(false, Ordering::SeqCst);
        let first = r.backups.run(&backup);
        assert!(first.ok && first.pending, "{first:?}");
        let made = copy_time(&r).unwrap();
        assert!(made >= START, "{made}");
        r.step("clock 3600000");
        r.saved.store(saved, Ordering::SeqCst);
        if typed {
            r.step(commit);
        }
        // written since by a commit: done
        assert_eq!(r.backups.backups.unsaved_restore().is_some(), !(typed && saved), "{typed} {saved}");
        r.saved.store(true, Ordering::SeqCst);
        let again = r.backups.run(&backup);
        assert!(again.ok && !again.pending, "{again:?}");
        assert_eq!(copy_time(&r) == Some(made), !typed, "{typed} {saved}: the first try's copy");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Another backup restored after one not all saved, nothing typed: 退回恢复前 goes back to before that one alone, from a
/// copy made anew.
// @Uat("WD-46")
#[test]
fn another_restore_after_one_not_all_saved_copies_anew() {
    let script = std::fs::read_to_string(parity("session-0.txt")).unwrap();
    let commit = script.lines().find(|l| l.starts_with("commit ")).unwrap();
    let dir = std::env::temp_dir().join(format!("youmo-unsaved-other-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut r = Runner::new(dir.clone(), 1);
    for line in ["clock 86400000", commit, "copy", "clock 60000", "copy", "clock 60000"] {
        r.step(line);
    }
    assert_ne!(r.slots[0], r.slots[1]);
    let copy_time = |r: &Runner| r.backups.run(&BackupOp::Kept).revert_time;
    r.saved.store(false, Ordering::SeqCst);
    let first = r.backups.run(&BackupOp::Restore(r.slots[0].clone()));
    assert!(first.ok && first.pending, "{first:?}");
    let made = copy_time(&r).unwrap();
    r.step("clock 3600000");
    r.saved.store(true, Ordering::SeqCst);
    let other = r.backups.run(&BackupOp::Restore(r.slots[1].clone()));
    assert!(other.ok && !other.pending, "{other:?}");
    assert_ne!(copy_time(&r), Some(made), "the first restore's copy");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A runner whose restore of its own copy went in: all saved, or (unsaved) the restore's mark left.
fn restored(name: &str, unsaved: bool) -> (Runner, PathBuf, String) {
    let script = std::fs::read_to_string(parity("session-0.txt")).unwrap();
    let commit = script.lines().find(|l| l.starts_with("commit ")).unwrap().to_string();
    let dir = std::env::temp_dir().join(format!("youmo-revert-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut r = Runner::new(dir.clone(), 1);
    for line in ["clock 86400000", &commit, "copy", "clock 60000"] {
        r.step(line);
    }
    r.saved.store(!unsaved, Ordering::SeqCst);
    let first = r.backups.run(&BackupOp::Restore(r.slots[0].clone()));
    assert!(first.ok && first.pending == unsaved, "{first:?}");
    r.saved.store(true, Ordering::SeqCst);
    (r, dir, commit)
}

fn kept(r: &Runner, name: &str) -> PathBuf {
    r.user.join(backups::DIR).join(name)
}

// a write of [name] the disk refuses: its replacement's place taken
fn refuse(r: &Runner, name: &str) -> PathBuf {
    let at = kept(r, &format!("{name}.new"));
    std::fs::create_dir_all(at.join("x")).unwrap();
    at
}

/// 退回恢复前 that the disk refuses before its record went back changes nothing and leaves nothing of itself: its mark
/// (where no restore's was), its plan, the record. Only deletions undo it, so the disk being full never stops that.
#[test]
fn a_revert_refused_before_its_record_went_back_changes_nothing() {
    use backups::{BEFORE_RESTORE_PLAN, BEFORE_RESTORE_UNSAVED};
    // (the restore's mark left, what is refused)
    for (unsaved, refused) in [(false, "mark"), (false, "plan"), (true, "plan"), (false, "record"), (true, "record")] {
        let (r, dir, _) = restored(&format!("refused-{refused}-{unsaved}"), unsaved);
        let of = r.backups.backups.unsaved_restore();
        assert_eq!(of.is_some(), unsaved);
        let at = match refused {
            "mark" => refuse(&r, BEFORE_RESTORE_UNSAVED),
            "plan" => refuse(&r, BEFORE_RESTORE_PLAN),
            _ => {
                let at = r.user.join("learn.log.compacting");
                std::fs::create_dir_all(at.join("x")).unwrap();
                at
            }
        };
        let phone = r.backups.run(&BackupOp::Copy).bytes;
        let reverted = r.backups.run(&BackupOp::Revert);
        let case = format!("{refused} {unsaved}");
        assert!(!reverted.ok, "{case}: {reverted:?}");
        assert!(r.backups.run(&BackupOp::Copy).bytes == phone, "{case}: nothing changed");
        assert_eq!(r.backups.backups.unsaved_restore(), of, "{case}");
        assert!(!kept(&r, BEFORE_RESTORE_PLAN).exists(), "{case}");
        assert_eq!(kept(&r, BEFORE_RESTORE_UNSAVED).exists(), unsaved, "{case}");
        assert!(r.backups.run(&BackupOp::Kept).can_revert, "{case}: still to go back to");
        std::fs::remove_dir_all(&at).unwrap();
        let again = r.backups.run(&BackupOp::Revert);
        assert!(again.ok && !again.pending && !r.backups.run(&BackupOp::Kept).can_revert, "{case}: {again:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// The mark that says a 退回's record went back is a deletion; where even that is refused the engine that did it never
/// puts the record back again, so what is typed after stays; and a restore's mark that does not read keeps its copy.
/// macOS alone: a file whose deletion is refused while its directory takes writes is `chflags uchg`'s.
#[cfg(target_os = "macos")]
#[test]
fn a_revert_whose_record_step_is_not_marked_never_goes_back_over_what_is_typed_after() {
    use backups::{BEFORE_RESTORE_PLAN, BEFORE_RESTORE_UNSAVED};
    use std::os::unix::fs::PermissionsExt;
    let (mut r, dir, commit) = restored("unmarked", true);
    let mark = kept(&r, BEFORE_RESTORE_UNSAVED);
    let of = r.backups.backups.unsaved_restore();
    std::fs::set_permissions(&mark, std::fs::Permissions::from_mode(0o000)).unwrap();
    assert_eq!(r.backups.backups.unsaved_restore().as_deref(), Some(""), "a restore's, its name unread");
    std::fs::set_permissions(&mark, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(r.backups.backups.unsaved_restore(), of);
    let flags = |f: &str| assert!(std::process::Command::new("chflags").arg(f).arg(&mark).status().unwrap().success());
    flags("uchg");
    let errors = r.errors.load(Ordering::SeqCst);
    r.saved.store(false, Ordering::SeqCst);
    let first = r.backups.run(&BackupOp::Revert);
    assert!(first.ok && first.pending, "{first:?}");
    assert!(r.errors.load(Ordering::SeqCst) > errors, "told");
    assert_eq!(r.backups.backups.unsaved_restore().as_deref(), Some(backups::REVERTING));
    r.step("clock 60000");
    r.step(&commit);
    let typed = r.backups.run(&BackupOp::Copy).bytes;
    let again = r.backups.run(&BackupOp::Revert);
    assert!(again.ok && again.pending, "{again:?}");
    assert!(r.backups.run(&BackupOp::Copy).bytes == typed, "not gone back over");
    r.saved.store(true, Ordering::SeqCst);
    let done = r.backups.run(&BackupOp::Revert);
    assert!(done.ok && !done.pending, "{done:?}");
    assert!(r.backups.run(&BackupOp::Copy).bytes == typed);
    assert!(!r.backups.run(&BackupOp::Kept).can_revert && !kept(&r, BEFORE_RESTORE_PLAN).exists());
    flags("nouchg");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A 退回 done again from its plan (the next engine's start) changes only what the plan and the copy differ by: a voice
/// mark taken off since stays off, and addresses learned since stay, while its first doing put the copy's back.
#[test]
fn a_revert_done_again_from_its_plan_keeps_the_voice_marks_and_addresses_as_they_became() {
    let script = std::fs::read_to_string(parity("session-0.txt")).unwrap();
    let commit = script.lines().find(|l| l.starts_with("commit ")).unwrap().to_string();
    let dir = std::env::temp_dir().join(format!("youmo-revert-again-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut r = Runner::new(dir.clone(), 1);
    for line in ["clock 86400000", &commit, "list_add 甲 jia", "voice 0", "book 1 a", "copy", "clock 60000"] {
        r.step(line);
    }
    assert!(r.backups.run(&BackupOp::Restore(r.slots[0].clone())).ok);
    r.step("book 3 c");
    r.saved.store(false, Ordering::SeqCst);
    let first = r.backups.run(&BackupOp::Revert);
    assert!(first.ok && first.pending, "{first:?}");
    let book = |r: &Runner| r.lists.lock().unwrap().book.clone().map(|b| (lossy(&b.counts), lossy(&b.addresses)));
    assert_eq!(book(&r), Some(("1".into(), "a".into())), "the copy's");
    r.step("voice 0");
    r.step("book 2 b");
    assert!(r.backups.finish_left_revert().unwrap());
    let l = r.lists.lock().unwrap();
    assert!(l.voice.is_empty(), "{:?}", l.voice);
    assert_eq!(l.added.len(), 1);
    drop(l);
    assert_eq!(book(&r), Some(("2".into(), "b".into())));
    let _ = std::fs::remove_dir_all(&dir);
}

// what an import of "LEARN" pins under
fn learned_code() -> Code {
    Code { kind: u16s("qp"), keys: u16s("ni") }
}

fn export(lines: &str) -> BackupOp {
    BackupOp::Restore(format!("# youmo-words 1\n{lines}\n").into_bytes())
}

/// A restore the record refused, or an export whose import failed before it changed anything, restores nothing: what
/// 退回恢复前 goes back to is the copy before it, or none where there was none.
#[test]
fn a_restore_that_failed_leaves_what_the_last_one_goes_back_to() {
    for (failed, had) in [("record", true), ("record", false), ("import", true), ("import", false)] {
        let (mut r, dir, commit) = restored(&format!("failed-{failed}-{had}"), false);
        if !had {
            r.backups.backups.drop_before_restore().unwrap();
        }
        let before = r.backups.backups.before_restore().unwrap();
        assert_eq!(before.is_some(), had);
        r.step("clock 300000");
        r.step(&commit);
        let phone = r.backups.run(&BackupOp::Copy).bytes;
        let op = if failed == "record" {
            std::fs::create_dir_all(r.user.join("learn.log.compacting/x")).unwrap();
            BackupOp::Restore(r.slots[0].clone())
        } else {
            export("FAIL")
        };
        let done = r.backups.run(&op);
        assert!(!done.ok, "{failed} {had}: {done:?}");
        assert!(r.backups.backups.before_restore().unwrap() == before, "{failed} {had}: the copy before");
        assert!(r.backups.run(&BackupOp::Copy).bytes == phone, "{failed} {had}: nothing changed");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// An import that failed after adding words, or after learning alone, is taken back by 退回恢复前.
#[test]
fn an_import_that_failed_part_way_can_be_taken_back() {
    for lines in ["幽默 you'mo\nFAIL", "LEARN\nFAIL"] {
        let (mut r, dir, commit) = restored(&format!("part-way-{}", lines.len()), false);
        let before = r.backups.backups.before_restore().unwrap();
        r.step("clock 300000");
        r.step(&commit);
        assert!(!r.backups.run(&export(lines)).ok, "{lines}");
        let added = |r: &Runner| r.lists.lock().unwrap().added.len();
        let pinned = |r: &Runner| held(&r.log).lock().unwrap().state().pins.len();
        assert_eq!((added(&r), pinned(&r)), if lines.starts_with("LEARN") { (0, 1) } else { (1, 0) });
        assert!(r.backups.backups.before_restore().unwrap() != before, "{lines}: a copy of the phone as it was");
        assert!(r.backups.run(&BackupOp::Revert).ok, "{lines}");
        assert_eq!((added(&r), pinned(&r)), (0, 0), "{lines}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// A backup's block of a word the phone added is left out, and with it what it would take of the word.
#[test]
fn a_restored_block_of_a_word_the_phone_added_leaves_its_pin() {
    let (mut r, dir, _) = restored("blocked-there", false);
    r.step("list_block 拟 ni");
    let backup = r.backups.run(&BackupOp::Copy).bytes.unwrap();
    r.lists.lock().unwrap().blocked.clear();
    r.step("list_add 拟 ni");
    held(&r.log).lock().unwrap().pin(&learned_code(), &u16s("拟"), &u16s("ni"), true);
    assert!(r.backups.run(&BackupOp::Restore(backup)).ok);
    let pin = held(&r.log).lock().unwrap().state().pins.get(&learned_code()).cloned();
    assert_eq!(pin.map(|w| lossy(&w.text)), Some("拟".into()));
    let l = r.lists.lock().unwrap();
    assert!(l.blocked.is_empty() && l.added.contains(&ListedWord::new(u16s("拟"), u16s("ni"))));
    drop(l);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Nowhere to keep the phone's copy: nothing is restored. And an install whose id could not be kept makes no backup,
/// nor takes one of no known install for its own.
#[test]
fn no_restore_without_a_copy_and_no_backups_without_an_install() {
    let (mut r, dir, commit) = restored("nowhere", false);
    let made = |dir: Option<Arc<dyn UserFiles>>, r: &Runner, id: i64| {
        Backups::new(dir, id, Arc::new(counter(&r.errors)), None, r.clock.clone())
    };
    r.backups.backups = made(None, &r, INSTALL);
    let phone = r.backups.run(&BackupOp::Copy).bytes;
    assert!(!r.backups.run(&BackupOp::Restore(r.slots[0].clone())).ok);
    assert!(r.backups.run(&BackupOp::Copy).bytes == phone);

    r.backups.backups = made(Some(r.files.dir("no-install")), &r, 0);
    r.step(&commit);
    r.backups.save_if_on();
    assert!(r.backups.backups.list().is_empty());
    let copy = r.backups.run(&BackupOp::Copy).bytes.unwrap();
    let peeked = r.backups.run(&BackupOp::Peek(copy));
    assert!(peeked.ok && !peeked.own, "{peeked:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A settings restore's learning taken in again: the copy an earlier try made is kept, unless the phone learned since.
#[test]
fn a_stash_taken_in_again_keeps_the_copy_of_its_first_try_only_till_typed() {
    let (mut r, dir, commit) = restored("stash-again", false);
    let stashed = r.clock.now();
    let take = |r: &mut Runner| {
        r.step("clock 60000");
        r.backups.restore(learn_backup::read(&r.slots[0]).unwrap(), Some(stashed)).unwrap();
        r.backups.backups.before_restore().unwrap().unwrap()
    };
    let first = take(&mut r);
    assert!(take(&mut r) == first);
    r.step("clock 600000");
    r.step(&commit);
    assert!(take(&mut r) != first);
    let _ = std::fs::remove_dir_all(&dir);
}
