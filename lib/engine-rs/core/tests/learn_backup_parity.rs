// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Learning's backups and the controls around them against the Kotlin engine (`parity/learn-backup`, recorded by
//! ime-eval's LearnBackupParityTest): long-press menus' rows, ops and reasons; sessions of typing on a log with
//! automatic backups, copies, every backup op, restores of this install's and other installs' backups (an older
//! build's, a later build's, a bare log, an export, garbled and torn ones), 退回恢复前, clears, restore stashes taken
//! (one resumed), install ids and the lexicon page's lists; held to the file, state, lists and files after each act.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use youmo_engine::learn::LearnLog;
use youmo_engine::learn::LearnRecord;
use youmo_engine::learn::backup::{
    AddressData, BackupControl, BackupHead, Backups, LearningBackups, ListedWord, StashLists, WordListText, backups,
    restore_stash,
};
use youmo_engine::learn::clock::LearnClock;
use youmo_engine::learn::control::learning_control::SharedLog;
use youmo_engine::learn::control::learning_menu::{self, Row};
use youmo_engine::learn::control::learning_op::{BlockScope, CandidateAct, Menu, MenuItem, OnCandidate, Why, WordKind};
use youmo_engine::learn::control::{BackupOp, BackupResult, LearningControl, LearningOp, Span, lexicon_view};
use youmo_engine::learn::habit_ranker::Tier;
use youmo_engine::learn::log::LogOptions;
use youmo_engine::learn::records::{Reader, SnapshotWriter};
use youmo_engine::learn::{Code, LearnState};
use youmo_engine::platform::{LogFile, StdFile, StdFiles, UserFiles};
use youmo_engine::runtime::{UserWord, UserWordKind};
use youmo_engine::store::crc32;
use youmo_engine::text::{Text, is_whitespace, lossy, u16s};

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

fn same(expected: &str, actual: &str, name: &str) {
    for (at, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
        assert_eq!(e, a, "{name} line {}", at + 1);
    }
    assert_eq!(expected.lines().count(), actual.lines().count(), "{name}: lines");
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

const ROWS: [(Row, &str); 9] = [
    (Row::Delete, "DELETE"),
    (Row::Forget, "FORGET"),
    (Row::Block, "BLOCK"),
    (Row::Pin, "PIN"),
    (Row::Unpin, "UNPIN"),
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
fn menus_as_kotlin() {
    let script = std::fs::read_to_string(parity("menu.txt")).expect("parity/learn-backup menu");
    let expected = std::fs::read_to_string(parity("menu.tsv")).expect("parity/learn-backup menu tsv");
    let lines: Vec<&str> = script.lines().filter(|l| !l.is_empty()).collect();
    same(&expected, &menus(&lines), "menu");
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

// Kotlin's lineSequence: \r\n, \n or \r ends a line
fn lines(s: &str) -> Vec<Text> {
    s.split("\r\n").flat_map(|l| l.split(['\n', '\r'])).map(u16s).collect()
}

/// The word list text the harness's files hold: UTF-8 (`WordLists.decode`'s other charsets are not written here).
struct Words;

const EXPORT_MARK: &str = "# youmo-words 1";
const OLD_HEADERS: [&str; 3] = [
    "# Youmo IME user dictionary: a word a line, its pinyin after it; a ! before a word blocks it",
    "# 幽默输入法用户词库：一行一个词，词后面是拼音；! 开头的是屏蔽的词",
    "# 幽默輸入法使用者詞庫：一行一個詞，詞後面是拼音；! 開頭的是封鎖的詞",
];

impl WordListText for Words {
    fn is_user_export(&self, head: &[u8]) -> bool {
        let end = head.iter().rposition(|&b| b == b'\n').map_or(0, |e| e + 1);
        let all = lines(&String::from_utf8_lossy(if end > 0 { &head[..end] } else { head }));
        let unmarked = |l: &Text| -> Text { l.strip_prefix(&[0xFEFF][..]).unwrap_or(l).to_vec() };
        let header = all.iter().find_map(|l| {
            let t = trim(&unmarked(l)).to_vec();
            (!t.is_empty()).then_some(t)
        });
        let own = header.is_some_and(|h| {
            let h = lossy(&h);
            h == EXPORT_MARK || OLD_HEADERS.contains(&h.as_str())
        });
        own || all.iter().any(|l| {
            let u = unmarked(l);
            let start = u.iter().position(|&c| !is_whitespace(c)).unwrap_or(u.len());
            u[start..].starts_with(&[u16::from(b'!')])
        })
    }

    fn decode_lines(&self, bytes: &[u8]) -> Vec<Text> {
        lines(&String::from_utf8_lossy(bytes))
    }
}

/// The stash's word lists as `WordLists` and `EnglishBlocks` read the harness's files: `text pin'yin` lines.
struct Stashed;

fn read_lines(dir: &dyn UserFiles, name: &str) -> Vec<Text> {
    let file = dir.file(name);
    if !file.exists() {
        return Vec::new();
    }
    lines(&String::from_utf8_lossy(&file.read().unwrap()))
}

fn entries(dir: &dyn UserFiles, name: &str) -> Vec<ListedWord> {
    let mut out: Vec<ListedWord> = Vec::new();
    for line in read_lines(dir, name) {
        let fields: Vec<&[u16]> = line.split(|&c| is_whitespace(c)).filter(|f| !f.is_empty()).collect();
        if fields.len() == 2 {
            let w = ListedWord::new(fields[0].to_vec(), fields[1].to_vec());
            if !out.contains(&w) {
                out.push(w);
            }
        }
    }
    out
}

fn texts(dir: &dyn UserFiles, name: &str) -> Vec<Text> {
    let mut out: Vec<Text> = Vec::new();
    for line in read_lines(dir, name) {
        let t = trim(&line).to_vec();
        if !t.is_empty() && !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

impl StashLists for Stashed {
    fn word_lists(&self, dir: &dyn UserFiles, _: &dyn Fn(io::Error)) -> (Vec<ListedWord>, Vec<ListedWord>, Vec<Text>) {
        let added = entries(dir, "words.added");
        let blocked = entries(dir, "words.blocked");
        let marked = texts(dir, "words.voice-always");
        let kept: Vec<Text> = marked.iter().filter(|t| added.iter().any(|w| &w.text == *t)).cloned().collect();
        // WordLists writes back a voice list it pruned
        if kept.len() != marked.len() {
            let body: String = kept.iter().map(|t| format!("{}\n", lossy(t))).collect();
            std::fs::write(Path::new(&dir.path()).join("words.voice-always"), body).unwrap();
        }
        (added, blocked, kept)
    }

    fn english_blocked(&self, dir: &dyn UserFiles, _: &dyn Fn(io::Error)) -> Vec<Text> {
        texts(dir, "words.en.blocked")
    }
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

// every file under [dir] but the log, with its length and CRC
fn tree(dir: &Path) -> String {
    let Ok(read) = std::fs::read_dir(dir) else { return String::new() };
    let mut names: Vec<String> = read.map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    let shown: Vec<String> = names
        .into_iter()
        .filter(|n| n != "learn.log")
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
    backups: BackupControl,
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
        let (s1, s2) = (log.clone(), log.clone());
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
            move |lines| import(&l4, lines),
            Words,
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
        }
    }

    fn run(mut self, script: &[&str]) -> String {
        for line in script {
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
        self.out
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
            let backup = match restore_stash::read(&*dir, &Stashed, &on_error) {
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
                let a = lexicon_view::arrange(&dated, recent, unused);
                a.iter().map(|w| lossy(&w.text)).collect::<Vec<_>>().join(",")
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

fn import(lists: &Mutex<Lists>, lines: Vec<Text>) -> io::Result<()> {
    for raw in lines {
        let line = trim(&raw);
        if line.is_empty() || line[0] == u16::from(b'#') {
            continue;
        }
        if lossy(line) == "FAIL" {
            return Err(io::Error::other("import failed"));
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
fn backs_up_its_learning_as_kotlin() {
    for n in 0..3 {
        let script = std::fs::read_to_string(parity(&format!("session-{n}.txt"))).expect("parity/learn-backup script");
        let expected = std::fs::read_to_string(parity(&format!("session-{n}.tsv"))).expect("parity/learn-backup tsv");
        let dir = std::env::temp_dir().join(format!("youmo-learn-backup-parity-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let lines: Vec<&str> = script.lines().filter(|l| !l.is_empty()).collect();
        let actual = Runner::new(dir.clone(), n).run(&lines);
        let _ = std::fs::remove_dir_all(&dir);
        same(&expected, &actual, &format!("session-{n}"));
    }
}
