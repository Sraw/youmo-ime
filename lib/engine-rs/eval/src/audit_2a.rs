// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `audit-2a`: what each speed finding of 0.8.1's audit costs, counted (allocations, bytes) and timed, on the app's own
//! data through the typist HarmonyOS and the iPhone run; tools/audit-2a.sh runs them all. One thread's work is counted: the
//! one that types.

use crate::args::Options;
use crate::engine;
use crate::learner::likeliest;
use crate::sets;
use crate::typist::{As, Files, Order, TABLES, World};
use crate::{Result, ensure, fail, read, usage};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use youmo_engine::lattice::{TextWords, WordScorer, char_readings_of};
use youmo_engine::learn::clock::DAY;
use youmo_engine::pinyin::{Fuzzy, GroupedShuangpinSegmenter, NineKeyLetters, ShuangpinScheme, ShuangpinSegmenter};
use youmo_engine::platform::{StdFiles, UserFiles};
use youmo_engine::runtime::im;
use youmo_engine::runtime::keyboard::NINE_DIGITS;
use youmo_engine::runtime::settings::{EngineSettings, ModelLevel};
use youmo_engine::stroke::StrokeWords;
use youmo_engine::text::{Text, lossy, u16s};
use youmo_engine::user::{BitSet, Entry, WordLists};
use youmo_engine_ffi::{RsUserWord, Time, Utf16};
use youmo_typist::base_dictionaries::{Base, Dictionaries, Merged, prepare};
use youmo_typist::typist::{Key, Typist, nine_key, stroke_key};

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static ALLOCS: Cell<u64> = const { Cell::new(0) };
    static BYTES: Cell<u64> = const { Cell::new(0) };
    static HELD: Cell<i64> = const { Cell::new(0) };
    static PEAK: Cell<i64> = const { Cell::new(0) };
    static TRACED: Cell<bool> = const { Cell::new(false) };
    static NAMES: RefCell<Vec<(&'static str, u64)>> = const { RefCell::new(Vec::new()) };
}
/// Every thread's, for what a thread of its own builds.
static LIVE: AtomicI64 = AtomicI64::new(0);

pub struct Counted;

fn told(size: i64) {
    LIVE.fetch_add(size, Ordering::Relaxed);
    if !ON.get() {
        return;
    }
    HELD.set(HELD.get() + size);
    if size > 0 {
        ALLOCS.set(ALLOCS.get() + 1);
        BYTES.set(BYTES.get() + size as u64);
        PEAK.set(PEAK.get().max(HELD.get()));
        if TRACED.get() {
            traced();
        }
    }
}

// whose allocation it is, by the functions on the stack, inlined ones too
fn traced() {
    ON.set(false);
    let stack = std::backtrace::Backtrace::force_capture().to_string();
    NAMES.with_borrow_mut(|n| n.iter_mut().filter(|(name, _)| stack.contains(name)).for_each(|(_, n)| *n += 1));
    ON.set(true);
}

// SAFETY: the system's allocator, its sizes noted
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        told(l.size() as i64);
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        told(l.size() as i64);
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        told(-(l.size() as i64));
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        told(-(l.size() as i64));
        told(n as i64);
        unsafe { System.realloc(p, l, n) }
    }
}

#[derive(Clone, Copy, Default)]
struct Took {
    ns: u64,
    allocs: u64,
    bytes: u64,
    peak: i64,
    kept: i64,
}

fn took<T>(f: impl FnOnce() -> T) -> (T, Took) {
    ALLOCS.set(0);
    BYTES.set(0);
    HELD.set(0);
    PEAK.set(0);
    ON.set(true);
    let from = Instant::now();
    let out = f();
    let ns = from.elapsed().as_nanos() as u64;
    ON.set(false);
    (out, Took { ns, allocs: ALLOCS.get(), bytes: BYTES.get(), peak: PEAK.get(), kept: HELD.get() })
}

/// The rows of a probe, a case each: every time it was done.
#[derive(Default)]
struct Sheet(Vec<(String, Vec<Took>)>);

impl Sheet {
    fn put(&mut self, case: impl Into<String>, t: Took) {
        let case = case.into();
        match self.0.iter_mut().find(|(c, _)| *c == case) {
            Some((_, all)) => all.push(t),
            None => self.0.push((case, vec![t])),
        }
    }

    fn of<T>(&mut self, case: impl Into<String>, f: impl FnOnce() -> T) -> T {
        let (out, t) = took(f);
        self.put(case, t);
        out
    }

    fn print(&self, probe: &str) {
        for (case, all) in &self.0 {
            let at = |of: fn(&Took) -> i64, p: usize| {
                let mut v: Vec<i64> = all.iter().map(of).collect();
                v.sort_unstable();
                v[((v.len() * p).div_ceil(100)).max(1) - 1]
            };
            let us = |p| at(|t| t.ns as i64, p) as f64 / 1000.0;
            let kb = |of: fn(&Took) -> i64| at(of, 50) as f64 / 1024.0;
            println!(
                "{probe}\t{case}\t{}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{}\t{:.1}\t{:.1}\t{:.1}",
                all.len(),
                all[0].ns as f64 / 1000.0,
                us(50),
                us(95),
                us(100),
                at(|t| t.allocs as i64, 50),
                kb(|t| t.bytes as i64),
                kb(|t| t.peak),
                kb(|t| t.kept),
            );
        }
    }
}

const HEAD: &str = "probe\tcase\tn\tfirst µs\tmedian µs\tp95 µs\tmax µs\tallocs\tKB asked\tKB peak\tKB kept";

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

fn time() -> Time {
    Time { now: now_ms(), uptime: 0, offset: 0 }
}

fn said<T, E: std::fmt::Debug>(r: std::result::Result<T, E>) -> T {
    r.expect("a call of the typist's")
}

struct Bench {
    data: PathBuf,
    // the user directories made by `seed`, and copies of them
    work: PathBuf,
    rounds: usize,
    level: String,
    sheet: Sheet,
}

fn copy_dir(from: &Path, to: &Path) {
    let _ = std::fs::remove_dir_all(to);
    said(std::fs::create_dir_all(to));
    for e in std::fs::read_dir(from).into_iter().flatten().flatten() {
        let at = to.join(e.file_name());
        if e.path().is_dir() { copy_dir(&e.path(), &at) } else { _ = said(std::fs::copy(e.path(), at)) }
    }
}

impl Bench {
    fn pinyin(&self) -> String {
        self.data.join("engine/pinyin.data").to_string_lossy().into_owned()
    }

    /// A copy of the user directory [seed] ("" for a new user's), so each run starts from the same one.
    fn user(&self, seed: &str) -> PathBuf {
        let to = self.work.join(format!("run-{}", std::process::id()));
        if seed.is_empty() {
            let _ = std::fs::remove_dir_all(&to);
            said(std::fs::create_dir_all(&to));
        } else {
            copy_dir(&self.work.join(seed), &to);
        }
        to
    }

    fn open(&self, dir: &Path) -> Typist {
        said(Typist::open(&self.data, Some(dir), 0, Duration::from_secs(5)))
    }

    fn typist(&self, seed: &str, options: &[(&str, &str)]) -> Typist {
        let mut t = self.open(&self.user(seed));
        self.set(&mut t, options);
        t
    }

    fn set(&self, t: &mut Typist, options: &[(&str, &str)]) {
        let options: Vec<(String, String)> = options.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        said(t.set_options(&self.level, &options));
        said(t.show_whole_list());
        said(t.field("", None, false, true, true));
    }

    /// Two-character words and how they are typed, likeliest first.
    fn words(&self, n: usize) -> Result<Vec<(String, String)>> {
        let all = likeliest(engine::data(&self.pinyin())?, 40_000);
        let two = all.iter().filter_map(|l| l.split_once('\t')).filter(|(t, r)| {
            t.chars().count() == 2 && t.chars().all(|c| ('\u{4e00}'..'\u{9fff}').contains(&c)) && r.contains(' ')
        });
        Ok(two.map(|(t, r)| (t.to_string(), r.replace(' ', ""))).take(n).collect())
    }
}

fn keys(t: &mut Typist, text: &str) -> Vec<String> {
    text.chars().map(|c| said(t.key(Key::Char(c), true))).last().map(|r| r.candidates).unwrap_or_default()
}

fn warm(t: &Typist) {
    while said(t.engine_probed().warm_up()) {}
}

const RECORDS: [&str; 3] = ["", "rec5k", "rec10k"];

/// Records of 5,000 and 10,000 lines and of what else a user has: typed sentences over 30 days, English among them.
fn seed(b: &mut Bench, sets_dir: &str) -> Result<()> {
    let files = Files::read(&b.data.to_string_lossy(), &[ModelLevel::Low])?;
    let world = World::new(&files)?;
    let mut samples = Vec::new();
    for name in ["chat", "web", "dialog", "new", "long", "long-docs", "collide", "mixed", "near-vulgar"] {
        samples.extend(sets::parse(&read(&format!("{sets_dir}/pinyin-{name}.tsv"))?)?);
    }
    let english: Vec<String> = read(&format!("{sets_dir}/english.txt"))?
        .lines()
        .filter(|l| !l.starts_with('#'))
        .flat_map(|l| l.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_ascii_alphabetic()).to_string()))
        .filter(|w| w.len() > 1)
        .collect();
    let dir = b.work.join("typing");
    let _ = std::fs::remove_dir_all(&dir);
    said(std::fs::create_dir_all(&dir));
    let start = now_ms() - 29 * DAY;
    let store: Arc<dyn UserFiles> = Arc::new(StdFiles::new(&dir));
    let set = As { level: ModelLevel::Low, as_typed: true };
    let mut k = world.keyboard_kept(im::PINYIN, im::PINYIN, &set, Some(store.clone()), start);
    let rows_of = |k: &crate::typist::Keyboard| {
        let log = k.engines.learner().borrow_mut().log();
        let log = log.lock().unwrap_or_else(|e| e.into_inner());
        log.state().snapshot(i32::MIN).len()
    };
    let (mut at, mut targets) = (0, vec![(5_000, "rec5k"), (10_000, "rec10k")]);
    let mut words = english.chunks(12).cycle();
    for (i, s) in samples.iter().enumerate() {
        // 30 days over the sentences 10,000 lines take, some 4,000
        k.at_time(start + (i as i64 * 30 / 4_500).min(29) * DAY + i as i64 * 1000);
        if i % 5 == 0 {
            k.context(true);
        }
        for c in u16s(&s.input) {
            k.key(c);
        }
        let mut rest = u16s(&s.expected);
        while !rest.is_empty() {
            let shown: Vec<Text> = k.engines.candidates(im::PINYIN, 0, 50).into_iter().map(|c| c.text).collect();
            let Some(n) = crate::learner::choose(&shown, &rest) else {
                k.drop_code();
                break;
            };
            k.pick(n as i32);
            rest.drain(..shown[n].len());
        }
        if i % 4 == 0 {
            let log = k.engines.learner().borrow_mut().log();
            let mut log = log.lock().unwrap_or_else(|e| e.into_inner());
            let mut prev = Text::new();
            for w in words.next().expect("words") {
                let w = u16s(w);
                log.record_english(&prev, &w, &w, 0);
                prev = w;
            }
        }
        at += 1;
        if at % 50 == 0 {
            let rows = rows_of(&k);
            if rows >= targets[0].0 {
                let (_, name) = targets.remove(0);
                let log = k.engines.learner().borrow_mut().log();
                log.lock().unwrap_or_else(|e| e.into_inner()).settle(Duration::from_secs(20));
                copy_dir(&dir, &b.work.join(name));
                println!("{name}\t{rows} rows once folded, {at} sentences");
                if targets.is_empty() {
                    break;
                }
            }
        }
    }
    ensure!(targets.is_empty(), "too few sentences: {} rows", rows_of(&k));
    // words of 2 to 4 characters, and one in five of five or more, as a word list has names and phrases
    let made = world.made_up(140_000, 7);
    let mut list: Vec<(Text, String)> = Vec::new();
    let mut seen = HashSet::new();
    let mut from = made.iter();
    while list.len() < 100_000 {
        let Some(a) = from.next() else { return fail("too few words".into()) };
        let mut w = a.clone();
        if list.len() % 5 == 0 {
            while w.0.len() < 5 {
                let b = from.next().expect("words");
                w = ([w.0.as_slice(), &b.0].concat(), format!("{} {}", w.1, b.1));
            }
        }
        if seen.insert(w.0.clone()) {
            list.push(w);
        }
    }
    for (name, n) in [("imp10k", 10_000), ("imp100k", 100_000)] {
        let dir = b.work.join(name);
        copy_dir(&b.work.join("rec5k"), &dir);
        let mut t = b.open(&dir);
        let lines: Vec<String> =
            list[..n].iter().map(|(t, r)| format!("{}\t{}", lossy(t), r.replace(' ', "'"))).collect();
        let got = said(t.engine_probed().import_words(time(), lines, "words.txt".into()));
        println!("{name}\t{} words imported", got.imported);
        said(t.close(60_000));
    }
    // English words no dictionary has, used once each, every one after the one before
    for n in [200usize, 2_000, 10_000] {
        let dir = b.work.join(format!("en{n}"));
        copy_dir(&b.work.join("rec5k"), &dir);
        let set = As { level: ModelLevel::Low, as_typed: true };
        let k = world.keyboard_kept(im::PINYIN, im::PINYIN, &set, Some(Arc::new(StdFiles::new(&dir))), now_ms());
        let log = k.engines.learner().borrow_mut().log();
        let mut log = log.lock().unwrap_or_else(|e| e.into_inner());
        log.open();
        let mut prev = Text::new();
        for w in made_english(n) {
            log.record_english(&prev, &w, &w, 0);
            prev = w;
        }
        log.settle(Duration::from_secs(20));
        println!("en{n}\t{} English words", log.state().en_words.len());
    }
    Ok(())
}

// pronounceable words of 6 letters or more, no two the same, in no dictionary: each with a q or x between
fn made_english(n: usize) -> Vec<Text> {
    let (c, v) = (b"bcdfghjklmnprstvwz", b"aeiou");
    (0..n)
        .map(|i| {
            let mut w = String::new();
            let mut x = i * 7919 % 1_000_003;
            for _ in 0..3 {
                w.push(c[x % c.len()] as char);
                x /= c.len();
                w.push(v[x % v.len()] as char);
                x /= v.len();
            }
            w.push(if i % 2 == 0 { 'q' } else { 'x' });
            let mut j = i;
            while j > 0 {
                w.push(c[j % c.len()] as char);
                j /= c.len();
            }
            u16s(&w)
        })
        .collect()
}

/// The app's text before the cursor, told to the engine after each change, as the hosts do: what is rubbed out is then
/// known to be the engine's own.
struct Doc(String);

impl Doc {
    fn new(t: &mut Typist) -> Doc {
        said(t.field("", None, false, true, true));
        Doc(String::new())
    }

    fn told(&self, t: &mut Typist) {
        said(t.field(&self.0, None, false, false, true));
    }

    fn word(&mut self, t: &mut Typist, w: &(String, String)) -> usize {
        let shown = keys(t, &w.1);
        let put = match shown.iter().position(|c| *c == w.0) {
            Some(i) => said(t.pick(i as i32, &w.0, true)),
            None => said(t.key(Key::Space, true)),
        };
        self.0.push_str(&put.commit);
        self.told(t);
        put.commit.chars().count()
    }

    fn rub(&mut self, t: &mut Typist) {
        said(t.key(Key::Backspace, true));
        self.0.pop();
        self.told(t);
    }
}

/// A-core-07-well-02, A-core-05-well-01, A-core-02-well-06: a word typed and rubbed out, then the next key.
fn undo(b: &mut Bench) -> Result<()> {
    let words = b.words(b.rounds.max(40))?;
    let next = |b: &mut Bench, t: &mut Typist, case: String| {
        b.sheet.of(case, || said(t.key(Key::Char('j'), true)));
        said(t.key(Key::Backspace, true));
    };
    for rec in RECORDS {
        let name = if rec.is_empty() { "rec0" } else { rec };
        let mut t = b.typist(rec, &[("Prediction", "False")]);
        warm(&t);
        let mut doc = Doc::new(&mut t);
        for w in words.iter().take(b.rounds) {
            doc.word(&mut t, w);
            next(b, &mut t, format!("{name}: the key after a word"));
            next(b, &mut t, format!("{name}: a key with nothing new"));
            let n = doc.word(&mut t, w);
            for _ in 0..n {
                b.sheet.of(format!("{name}: a backspace on it, the app's text told"), || doc.rub(&mut t));
            }
            next(b, &mut t, format!("{name}: the key after it is rubbed out"));
        }
        for round in 0..b.rounds.div_ceil(10) {
            let n: usize = words.iter().skip(round).take(16).map(|w| doc.word(&mut t, w)).sum();
            let (mut sum, mut worst) = (Took::default(), 0);
            for _ in 0..n {
                let (_, one) = took(|| doc.rub(&mut t));
                sum.ns += one.ns;
                sum.allocs += one.allocs;
                worst = worst.max(one.ns);
            }
            b.sheet.put(format!("{name}: backspace held over 16 words, all"), sum);
            b.sheet.put(format!("{name}: backspace held over 16 words, the worst"), Took { ns: worst, ..sum });
            next(b, &mut t, format!("{name}: the key after 16 rubbed out"));
        }
        for round in 0..b.rounds.div_ceil(10) {
            let mut doc = Doc::new(&mut t);
            words.iter().skip(round).take(16).for_each(|w| _ = doc.word(&mut t, w));
            doc.0.clear();
            doc.0.push('。');
            b.sheet.of(format!("{name}: 16 words cut at once, the app's text told"), || doc.told(&mut t));
            next(b, &mut t, format!("{name}: the key after the cut"));
        }
    }
    Ok(())
}

/// A-core-02-well-01: 五笔 typed a character at a time, the key that ends the run, and the next.
fn run(b: &mut Bench) -> Result<()> {
    let files = Files::read(&b.data.to_string_lossy(), &[ModelLevel::Low])?;
    let order = Order::new(&files, TABLES[0])?;
    let lines = [
        "他们已经开始研究这个问题的解决办法和具体措施",
        "我们学校明天下午组织同学参加社会实践活动项目",
        "这家公司最近推出新型产品受到广大用户欢迎支持",
        "昨天晚上朋友告诉我们城市交通情况已经改善很多",
        "政府部门应当加强环境保护工作提高人民生活水平",
        "孩子们喜欢在公园里面观察各种植物动物生长变化",
    ];
    for rec in RECORDS {
        let name = if rec.is_empty() { "rec0" } else { rec };
        for round in 0..b.rounds.div_ceil(20) {
            let mut t = b.typist(rec, &[("Prediction", "False")]);
            said(t.set_method(im::WUBI, true));
            said(t.field("", None, false, true, true));
            for line in lines.iter().cycle().skip(round).take(lines.len()) {
                for c in line.chars() {
                    let c = c.to_string();
                    let Some(known) = order.known(&u16s(&c)) else { continue };
                    let mut shown = Vec::new();
                    let mut went = false;
                    for &k in &known.code {
                        let r = said(t.key(Key::Char(char::from_u32(k as u32).expect("a key")), true));
                        went = !r.commit.is_empty();
                        shown = r.candidates;
                    }
                    if !went && let Some(i) = shown.iter().position(|s| *s == c) {
                        said(t.pick(i as i32, &c, true));
                    }
                }
                b.sheet.of(format!("{name}: the mark ending 21 characters"), || said(t.key(Key::Char(','), true)));
                b.sheet.of(format!("{name}: the first key after it"), || said(t.key(Key::Char('w'), true)));
                b.sheet.of(format!("{name}: the second"), || said(t.key(Key::Char('q'), true)));
                said(t.reset());
            }
        }
    }
    Ok(())
}

/// A-core-04-well-01, A-core-01-well-02: an English word put in, and the next pinyin key.
fn latin(b: &mut Bench) -> Result<()> {
    for rec in ["rec5k", "rec10k", "en200", "en2000", "en10000"] {
        let mut t = b.typist(rec, &[]);
        warm(&t);
        for round in 0..b.rounds {
            said(t.set_method(im::ENGLISH, true));
            keys(&mut t, if round % 2 == 0 { "hello" } else { "world" });
            b.sheet.of(format!("{rec}: English's space"), || said(t.key(Key::Space, true)));
            b.sheet.of(format!("{rec}: English's key after it"), || said(t.key(Key::Char('t'), true)));
            b.sheet.of(format!("{rec}: English's second key"), || said(t.key(Key::Char('h'), true)));
            said(t.reset());
            b.sheet.of(format!("{rec}: back to pinyin after it"), || said(t.set_method(im::PINYIN, true)));
            b.sheet.of(format!("{rec}: pinyin's first key after it"), || said(t.key(Key::Char('n'), true)));
            b.sheet.of(format!("{rec}: pinyin's second key"), || said(t.key(Key::Char('i'), true)));
            said(t.reset());
            // again with no English between
            said(t.set_method(im::ENGLISH, true));
            b.sheet.of(format!("{rec}: back to pinyin, no English put in"), || said(t.set_method(im::PINYIN, true)));
            b.sheet.of(format!("{rec}: pinyin's first key, no English put in"), || said(t.key(Key::Char('n'), true)));
            said(t.reset());
        }
    }
    Ok(())
}

/// A-core-03-well-01, A-core-07-well-01: the engine opened as an iPhone's keyboard is each time it comes up.
fn open(b: &mut Bench, seeds: &[&str]) -> Result<()> {
    let level = b.level.clone();
    for rec in seeds {
        let name = format!("{level} {}", if rec.is_empty() { "rec0" } else { rec });
        let dir = b.user(rec);
        for warmed in [false, true] {
            let name = format!("{name}{}", if warmed { ", warmed up" } else { "" });
            for _ in 0..b.rounds.div_ceil(4) {
                let (mut t, took_open) = took(|| b.open(&dir));
                b.sheet.put(format!("{name}: open"), took_open);
                let (_, one) = took(|| b.set(&mut t, &[]));
                b.sheet.put(format!("{name}: settings and field"), one);
                if warmed {
                    let e = t.engine_probed().clone();
                    let mut pieces = Took::default();
                    loop {
                        let (left, one) = took(|| said(e.warm_up()));
                        pieces.ns += one.ns;
                        pieces.kept += one.kept;
                        b.sheet.put(format!("{name}: a piece of warming up"), one);
                        if !left {
                            break;
                        }
                    }
                    b.sheet.put(format!("{name}: warming up, all"), pieces);
                }
                for (i, c) in "jintianwanshang".chars().enumerate() {
                    let case = match i {
                        0 => "key 1",
                        1 => "key 2",
                        2 => "key 3",
                        3 => "key 4",
                        _ => "keys 5 on",
                    };
                    b.sheet.of(format!("{name}: {case}"), || said(t.key(Key::Char(c), true)));
                }
                b.sheet.of(format!("{name}: space puts it in"), || said(t.key(Key::Space, true)));
                b.sheet.of(format!("{name}: key 1 of the next"), || said(t.key(Key::Char('w'), true)));
                b.sheet.of(format!("{name}: close"), || said(t.close(10_000)));
            }
        }
    }
    Ok(())
}

/// A-core-03-well-02: a grouped keyboard's first key and first U, the engine warmed up.
fn grouped(b: &mut Bench) -> Result<()> {
    use youmo_engine::runtime::keyboard::{CHAIZI_U, PINYIN_18, PINYIN_NINE};
    for (name, first, u) in [("9 keys", PINYIN_NINE.0 + 5, CHAIZI_U.0), ("18 keys", PINYIN_18.0 + 3, CHAIZI_U.0 + 2)] {
        let nine = first == PINYIN_NINE.0 + 5;
        for round in 0..b.rounds.div_ceil(4) * 2 {
            // the keyboard idle between its last key and the first U, or not
            let idle = round % 2 == 1;
            let mut t = b.typist("rec5k", &[]);
            warm(&t);
            if nine {
                said(t.set_nine(true));
                said(t.field("", None, false, true, true));
            }
            let c = |code: i32| Key::Char(char::from_u32(code as u32).expect("a code"));
            // letters first, so the models and the index are no part of it
            if !nine {
                keys(&mut t, "nihao");
                said(t.reset());
            }
            b.sheet.of(format!("{name}: key 1"), || said(t.key(c(first), true)));
            b.sheet.of(format!("{name}: key 2"), || said(t.key(c(first - 1), true)));
            b.sheet.of(format!("{name}: key 3"), || said(t.key(c(first + 1), true)));
            said(t.reset());
            b.sheet.of(format!("{name}: key 1 again"), || said(t.key(c(first), true)));
            said(t.reset());
            let after = if idle { ", idle before it" } else { "" };
            if idle {
                warm(&t);
            }
            b.sheet.of(format!("{name}: U{after}"), || said(t.key(c(u), true)));
            b.sheet.of(format!("{name}: the first key after U"), || said(t.key(c(first), true)));
            b.sheet.of(format!("{name}: the second after U"), || said(t.key(c(first), true)));
            said(t.reset());
        }
    }
    Ok(())
}

/// A-core-06-well-03, A-core-06-right-01, X-design-3-01: 笔画's keys after it is come back to, and its words' buckets.
fn stroke(b: &mut Bench) -> Result<()> {
    let k = |n: &str| Key::Char(stroke_key(n).expect("a stroke key"));
    let mut t = b.typist("rec5k", &[]);
    warm(&t);
    keys(&mut t, "nihao");
    said(t.reset());
    for _ in 0..b.rounds.div_ceil(4) {
        b.sheet.of("to 笔画", || said(t.set_method(im::STROKE, true)));
        said(t.field("", None, false, true, true));
        b.sheet.of("stroke 1", || said(t.key(k("h"), true)));
        b.sheet.of("stroke 2", || said(t.key(k("s"), true)));
        b.sheet.of("the first 分词", || said(t.key(k("split"), true)));
        b.sheet.of("the stroke after it", || said(t.key(k("p"), true)));
        b.sheet.of("the next stroke", || said(t.key(k("n"), true)));
        said(t.reset());
        for n in ["h", "s"] {
            said(t.key(k(n), true));
        }
        b.sheet.of("the second 分词", || said(t.key(k("split"), true)));
        said(t.reset());
        said(t.set_method(im::PINYIN, true));
        said(t.field("", None, false, true, true));
    }
    let data = engine::data(&b.pinyin())?;
    let index = engine::index(data);
    let strokes = engine::strokes(&b.data.join("engine/stroke.data").to_string_lossy(), data, index)?;
    strokes.warm_up();
    let v = &data.vocabulary;
    println!("# {} words in the vocabulary", v.size());
    for _ in 0..b.rounds.div_ceil(10) {
        b.sheet.of("the buckets, all words, scored", || {
            let w = StrokeWords::of(&strokes, data, index);
            w.build();
            w
        });
        let w = StrokeWords::of(&strokes, data, index);
        let mut pieces = Vec::new();
        while !w.is_built() {
            pieces.push(took(|| w.warm_up_some()).1);
        }
        b.sheet.put("the warm-up's last piece", pieces.pop().expect("a piece"));
        pieces.into_iter().for_each(|t| b.sheet.put("another of its pieces", t));
        b.sheet.of(format!("the buckets of {} words, a score ready", v.size()), || {
            StrokeWords::new(&strokes, v, |id| data.model.score1(id as i32))
        });
    }
    Ok(())
}

/// A-core-06-well-01, A-core-06-well-06: 五笔 left for English and come back to.
fn table(b: &mut Bench) -> Result<()> {
    for rec in ["rec0", "rec5k", "rec10k", "imp10k", "imp100k"] {
        let mut t = b.typist(if rec == "rec0" { "" } else { rec }, &[]);
        for i in 0..b.rounds.div_ceil(4) + 1 {
            let nth = if i == 0 { ", the first time" } else { "" };
            b.sheet.of(format!("{rec}: to 五笔{nth}"), || said(t.set_method(im::WUBI, true)));
            b.sheet.of(format!("{rec}: the field told{nth}"), || said(t.field("", None, false, false, true)));
            b.sheet.of(format!("{rec}: key 1{nth}"), || said(t.key(Key::Char('w'), true)));
            b.sheet.of(format!("{rec}: key 2{nth}"), || said(t.key(Key::Char('q'), true)));
            said(t.reset());
            b.sheet.of(format!("{rec}: to English{nth}"), || said(t.set_method(im::ENGLISH, true)));
        }
    }
    for table in [TABLES[0], TABLES[2]] {
        let method = youmo_engine::runtime::shelf::table_method(table.own).expect("a table");
        let file = b.data.join(youmo_engine::runtime::shelf::TABLE_DIR).join(method.file);
        for _ in 0..b.rounds.div_ceil(4) {
            let d = crate::table::dictionary(&file.to_string_lossy())?;
            b.sheet
                .of(format!("{}: codes by character, of {} entries", table.name, d.size()), || d.encode(&u16s("我们")));
        }
    }
    Ok(())
}

/// The indexes of a dictionary merged into the base, made by the app, and 笔画 typed with one: of WORK/merged.txt
/// (`words:<n>`'s) and the text pack WORK/text.youmopack.
fn merged(b: &mut Bench) -> Result<()> {
    let at = b.work.join("merged");
    let _ = std::fs::remove_dir_all(&at);
    let base = said(Base::of_pack(&b.work.join("text.youmopack")));
    let on = |ims: &[&str]| Dictionaries::new(&at).typing(ims.iter().map(|s| s.to_string()).collect());
    let lines = b.work.join("merged.lines");
    let mut from = said(std::fs::File::open(b.work.join("merged.txt")));
    let words = said(prepare(&mut from, "merged.txt", &lines, Some(&base), None)).words;
    said(on(&[]).import(&lines, "merged", words));
    b.sheet.of(format!("{words} words compiled"), || said(on(&[]).make(Some(&base))));
    let mut sizes = String::new();
    for (name, im) in [("五笔 86 and 98", im::WUBI), ("笔画", im::STROKE)] {
        for _ in 0..3 {
            b.sheet.of(format!("their index for {name}"), || said(on(&[im]).make(Some(&base))));
            for file in said(std::fs::read_dir(&at)).flatten().filter(|f| {
                let name = f.file_name().to_string_lossy().into_owned();
                name.ends_with(".ymc") || name == ".merged.indexed"
            }) {
                sizes = format!("{sizes} {}={}", file.file_name().to_string_lossy(), said(file.metadata()).len());
                said(std::fs::remove_file(file.path()));
            }
        }
    }
    println!("#{sizes}");
    said(on(&[im::STROKE]).make(Some(&base)));
    let k = |n: &str| Key::Char(stroke_key(n).expect("a stroke key"));
    for with in [false, true] {
        let mut t = b.typist("rec5k", &[]);
        let seen = said(on(&[]).seen(Some(&base)));
        let none = Merged { dictionary: None, token: String::new(), stale: false, pending: false, unindexed: false };
        said(t.set_additions_merged("", "", "", if with { &seen } else { &none }));
        said(t.set_method(im::STROKE, true));
        said(t.field("", None, false, true, true));
        warm(&t);
        for round in 0..b.rounds {
            for (i, key) in ["h", "s", "split", "p", "n", "split", "s"].into_iter().enumerate() {
                let first = if round == 0 { ", the first time" } else { "" };
                b.sheet.of(format!("merged {with}: key {}{first}", i + 1), || said(t.key(k(key), true)));
            }
            said(t.reset());
        }
    }
    Ok(())
}

/// A-core-06-well-02: 五笔's keys by their place in a code, with words imported.
fn table_keys(b: &mut Bench) -> Result<()> {
    for rec in ["rec0", "rec5k", "imp10k", "imp100k"] {
        let mut t = b.typist(if rec == "rec0" { "" } else { rec }, &[]);
        said(t.set_method(im::WUBI, true));
        said(t.field("", None, false, true, true));
        for round in 0..b.rounds.div_ceil(20) + 1 {
            for a in b'a'..=b'y' {
                for (i, c) in [a, b'a' + (a * 7 + 3) % 25, b'a' + (a * 3 + 11) % 25].into_iter().enumerate() {
                    let (r, one) = took(|| said(t.key(Key::Char(c as char), true)));
                    if round > 0 {
                        b.sheet.put(format!("{rec}: key {} of a code", i + 1), one);
                    }
                    if !r.commit.is_empty() {
                        break;
                    }
                }
                said(t.reset());
            }
        }
    }
    Ok(())
}

/// A-core-02-well-02: a record read, and what it holds.
fn state(b: &mut Bench) -> Result<()> {
    for rec in ["rec5k", "rec10k", "imp10k", "imp100k"] {
        let bytes = std::fs::read(b.work.join(rec).join("learn.log")).or_else(|e| fail(e.to_string()))?;
        for _ in 0..b.rounds.div_ceil(10) {
            let read = format!("{rec}: read, {} KB", bytes.len() / 1024);
            let state = b.sheet.of(read, || youmo_engine::learn::log::replay(&bytes));
            b.sheet.of(format!("{rec}: copied"), || state.clone());
            let rows = state.snapshot(i32::MIN);
            let by_kind = rows.iter().fold(BTreeMap::new(), |mut n: BTreeMap<String, usize>, r| {
                let kind = format!("{r:?}");
                *n.entry(kind.split(['(', ' ', '{']).next().unwrap_or_default().to_string()).or_default() += 1;
                n
            });
            let once = b.sheet.0.last().is_some_and(|(_, all)| all.len() == 1);
            if once {
                println!("# {rec}: {} rows {by_kind:?}, {} stats", rows.len(), state.stats().len());
                let stats: Vec<_> = state.stats().keys().cloned().collect();
                b.sheet.of(format!("{rec}: its stats' keys once"), || stats.clone());
            }
        }
    }
    Ok(())
}

/// C-shared-01-well-01, -04, -05: Unicode input opened, searched and left; 繁體's data.
fn unicode(b: &mut Bench) -> Result<()> {
    for _ in 0..b.rounds.div_ceil(10) {
        let mut t = b.typist("", &[]);
        let before = LIVE.load(Ordering::Relaxed);
        let mb = |at: i64| (at - before) as f64 / 1048576.0;
        b.sheet.of("opened", || said(t.unicode(true)));
        let opened = LIVE.load(Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(700));
        let ready = LIVE.load(Ordering::Relaxed);
        for word in ["letter", "latin", "arrow", "ca"] {
            let mut typed = String::new();
            for c in word.chars() {
                typed.push(c);
                b.sheet.of(format!("the key making {typed}"), || said(t.key(Key::Char(c), true)));
            }
            for _ in 0..word.len() {
                said(t.key(Key::Backspace, true));
            }
        }
        said(t.reset());
        keys(&mut t, "nihao");
        said(t.reset());
        let left = LIVE.load(Ordering::Relaxed);
        println!("# MB: opened {:.2}, its index made {:.2}, left {:.2}", mb(opened), mb(ready), mb(left));
    }
    let size = std::fs::metadata(b.data.join("engine/opencc-s2tw.data")).map_or(0, |m| m.len());
    println!("# 繁體's data: {size} bytes");
    Ok(())
}

/// C-shared-03-well-01, C-shared-03-well-05, D-ffi-04-02, A-core-04-well-05: what a talk takes of the user's words.
fn voice(b: &mut Bench) -> Result<()> {
    // as many characters as the enhanced recognizer's
    let mut chars: Vec<Text> = (0x4e00u32..0xa000)
        .chain(0x3400..0x4dc0)
        .filter_map(char::from_u32)
        .map(|c| u16s(c.encode_utf8(&mut [0; 4])))
        .collect();
    chars.truncate(27_584);
    let words = b.words(6_000)?;
    for (rec, added) in [("0 words added", 0), ("1,000 words added", 1_000), ("5,000 words added", 5_000)] {
        let t = b.typist("rec5k", &[]);
        let e = t.engine_probed().clone();
        for (text, _) in words.iter().take(added) {
            if let Some(p) = said(e.pinyin_of(u16s(text).into())) {
                said(e.add_word(time(), text.clone(), lossy(&p.0)));
            }
        }
        println!("# {rec}: {} words of the user's", said(e.user_words(None)).len());
        for _ in 0..b.rounds.div_ceil(4) {
            let words = b.sheet.of(format!("{rec}: all of voice_words"), || t.voice().words(&chars, true));
            let all: Vec<RsUserWord> =
                b.sheet.of(format!("{rec}: 1 the user's words read"), || said(e.user_words(None)));
            b.sheet.of(format!("{rec}: 2 whether each is held, words"), || {
                said(e.rare_held(all.iter().map(|w| w.text.clone()).collect()))
            });
            b.sheet.of(format!("{rec}: 3 whether each is held, {} characters", chars.len()), || {
                said(e.rare_held(chars.iter().cloned().map(Utf16).collect()))
            });
            b.sheet.of(format!("{rec}: 4 their homophones"), || said(e.voice_homophones(all.clone())));
            b.sheet.of(format!("{rec}: 5 each character's readings"), || {
                let c: std::collections::HashMap<u16, Vec<i32>> = said(e.voice_chars())
                    .into_iter()
                    .filter_map(|c| u16::try_from(c.char).ok().map(|u| (u, c.syllables)))
                    .collect();
                c
            });
            b.sheet.of(format!("{rec}: the homophones copied (Loaded)"), || words.homophones.clone());
            // a correction: the words read, four lists of their texts, and the homophones made once or twice more
            b.sheet.of(format!("{rec}: what one correction asks of the words"), || {
                let all = said(e.user_words(None));
                let lists: Vec<Vec<Text>> = (0..3).map(|_| all.iter().map(|w| w.text.0.clone()).collect()).collect();
                (said(e.voice_homophones(all.clone())), lists, all)
            });
        }
    }
    let held: HashSet<Text> = chars[..20_000].iter().cloned().collect();
    for _ in 0..b.rounds.div_ceil(4) {
        b.sheet.of("20,000 held characters copied", || held.clone());
        b.sheet.of("20,000 held characters read off the door", || {
            chars[..20_000].iter().cloned().map(Utf16).map(|t| t.0).collect::<HashSet<Text>>()
        });
    }
    Ok(())
}

/// A-core-01-well-01: a word glided, beside the same keys typed, of which the last alone was wanted.
fn glide(b: &mut Bench) -> Result<()> {
    let rows = ["qwertyuiop", "asdfghjkl", "zxcvbnm"];
    let mut centres = Vec::new();
    for (y, row) in rows.iter().enumerate() {
        for (x, c) in row.chars().enumerate() {
            centres.push((c as u16, (x as f32 + 0.5 + [0.0, 0.5, 1.5][y], (y as f32 + 0.5) * 1.5)));
        }
    }
    let level = b.level.clone();
    let mut t = b.typist("rec5k", &[]);
    warm(&t);
    keys(&mut t, "nihao");
    said(t.reset());
    let e = t.engine_probed().clone();
    for (_, spelled) in b.words(b.rounds)? {
        let at = |c: char| centres.iter().find(|k| k.0 == c as u16).expect("a letter").1;
        let points: Vec<(f32, f32)> = spelled.chars().map(at).collect();
        let mut path = Vec::new();
        for w in points.windows(2) {
            for s in 0..12 {
                let f = s as f32 / 12.0;
                path.extend([w[0].0 + (w[1].0 - w[0].0) * f, w[0].1 + (w[1].1 - w[0].1) * f]);
            }
        }
        path.extend([points[points.len() - 1].0, points[points.len() - 1].1]);
        said(t.field("今天", None, false, true, true));
        let n = spelled.len();
        let of = match n {
            ..=5 => "3-5 keys",
            6..=8 => "6-8 keys",
            _ => "9 keys on",
        };
        // the glide's own reading, then the whole
        let g = youmo_engine_ffi::RsGlidePath {
            path: path.clone(),
            keys: centres.iter().map(|&(char, (x, y))| youmo_engine_ffi::RsGlideKey { char, x, y }).collect(),
            shift: false,
            caps_lock: false,
        };
        b.sheet.of(format!("{level} {of}: the path read"), || said(e.glide(time(), im::PINYIN.into(), g)));
        b.sheet.of(format!("{level} {of}: the glide, all"), || said(t.glide(path, &centres, (false, false), true)));
        said(t.reset());
        said(t.field("今天", None, false, true, true));
        let mut before = Took::default();
        for (i, c) in spelled.chars().enumerate() {
            let (_, one) = took(|| said(t.key(Key::Char(c), true)));
            if i + 1 == n {
                b.sheet.put(format!("{level} {of}: its keys typed, the last"), one);
            } else {
                before.ns += one.ns;
                before.allocs += one.allocs;
            }
        }
        b.sheet.put(format!("{level} {of}: its keys typed, those before the last"), before);
        said(t.reset());
    }
    Ok(())
}

/// A-core-03-well-06: the nine keys with custom phrases.
fn phrases(b: &mut Bench) -> Result<()> {
    let words = b.words(6_000)?;
    for n in [0usize, 200, 5_000] {
        let text: String = words.iter().take(n).map(|(t, s)| format!("{s},1={t}好\n")).collect();
        let mut t = b.typist("rec5k", &[]);
        said(t.set_additions(&text, "", ""));
        said(t.set_nine(true));
        said(t.field("", None, false, true, true));
        warm(&t);
        for (i, (_, s)) in words.iter().take(b.rounds + 3).enumerate() {
            for (k, c) in s.chars().enumerate() {
                let digit = b"22233344455566677778889999"[(c as u8 - b'a') as usize];
                let (_, one) = took(|| said(t.key(Key::Char(nine_key((digit - b'0') as u32).expect("a key")), true)));
                if i >= 3 {
                    b.sheet.put(format!("{n} phrases: key {} of a word", if k < 4 { "1-4" } else { "5 on" }), one);
                }
            }
            said(t.reset());
        }
    }
    Ok(())
}

// a scorer that packs its context once a state, as the user's does
struct Ready<'m>(&'m youmo_engine::data::NgramModel<'static>);

impl WordScorer for Ready<'_> {
    fn context(&self, prev2: i32, prev: i32) -> i64 {
        self.0.context(prev2, prev)
    }
    fn trigrams(&self, context: i64) -> youmo_engine::data::Trigrams {
        self.0.trigrams(context)
    }
    fn score_after(&self, context: i64, trigrams: youmo_engine::data::Trigrams, word: i32) -> f32 {
        self.0.score_after(context, trigrams, word)
    }
}

/// The small ones, each alone: A-core-03-well-04, -07, A-core-04-well-02, A-core-02-well-08, A-core-07-well-03, -04,
/// A-core-03-well-03, A-core-03-well-02's parts, A-core-01-well-05's.
fn small(b: &mut Bench) -> Result<()> {
    let data = engine::data(&b.pinyin())?;
    let index = engine::index(data);
    let rounds = b.rounds;
    let s = &mut b.sheet;
    let xiaohe = ShuangpinScheme::named("XIAOHE").expect("a scheme");
    for _ in 0..rounds {
        for (name, fuzzy) in [("no fuzzy pair", vec![]), ("every fuzzy pair", Fuzzy::ALL.to_vec())] {
            s.of(format!("双拼's tables, {name}"), || ShuangpinSegmenter::new(xiaohe, &fuzzy, true, true));
            s.of(format!("双拼's tables on 14 keys, {name}"), || {
                GroupedShuangpinSegmenter::new(xiaohe, NineKeyLetters::g14(), &fuzzy, true)
            });
        }
        s.of("each character's readings, a second copy", || char_readings_of(&data.dictionary, &data.vocabulary));
        let own = EngineSettings {
            own_keys: Some(
                ["qw", "er", "ty", "ui", "op", "as", "df", "gh", "jk", "l", "zx", "cv", "bn", "m"]
                    .map(String::from)
                    .to_vec(),
            ),
            ..EngineSettings::default()
        };
        s.of("a layout's own groups made", || own.own_keyboard());
        let k = NineKeyLetters::g14();
        s.of("1000 places on a key of 14", || {
            (0..1000).map(|i| k.against(k.key(b'q' as u16), i % 2, 0.3)).sum::<f32>()
        });
        s.of("1000 places on a key of 14, halves alone", || {
            (0..1000).map(|i| NineKeyLetters::against_halves(i % 2, 0.3)).sum::<f32>()
        });
        s.of("9 keys' letters copied 100 times", || {
            (0..100).map(|_| NineKeyLetters::standard().clone()).collect::<Vec<_>>()
        });
    }
    for (name, keys) in
        [("9", NineKeyLetters::standard()), ("14", NineKeyLetters::g14()), ("18", NineKeyLetters::g18())]
    {
        for _ in 0..rounds.div_ceil(4) {
            let words = youmo_engine::pinyin::LatinWords::of(&data.dictionary);
            let input: Vec<u16> = u16s("he").iter().map(|&c| keys.key(c)).collect();
            s.of(format!("English's words on {name} keys, {} of them", words.size), || {
                youmo_engine::pinyin::LatinSource::for_each_at_keys(&words, &input, 0, keys, &mut |_| {})
            });
        }
    }
    // 200 words of a code scored after the same two
    let words = engine::text_words(data, index);
    let ready = TextWords::new(&data.model, index, Ready(&data.model));
    let texts: Vec<Text> =
        likeliest(data, 200).iter().map(|l| u16s(l.split('\t').next().unwrap_or_default())).collect();
    let before = words.last_two(&u16s("我们今天"));
    let (p2, p1) = (before[0], before[before.len() - 1]);
    for _ in 0..rounds {
        let a: f32 =
            s.of("200 words scored, the context at each", || texts.iter().map(|t| words.log_prob(t, p2, p1)).sum());
        let c: f32 =
            s.of("200 words scored, the context once", || texts.iter().map(|t| ready.log_prob(t, p2, p1)).sum());
        ensure!(a == c, "the scores differ: {a} {c}");
    }
    // the user's chosen among four million merged words: the last
    let mut bits = BitSet::new();
    bits.set(3_999_999);
    for _ in 0..rounds {
        s.of("a chosen word looked for among 4,000,000, 100 times", || {
            (0..100).filter(|_| !std::hint::black_box(&bits).is_empty()).count()
        });
    }
    let words = b.words(12_000)?;
    let entries: Vec<Entry> = words
        .iter()
        .filter_map(|(t, r)| {
            let mut w = youmo_engine::user::word_lists::entry(t, "");
            if w.is_none() {
                w = youmo_engine::user::word_lists::entry(t, r);
            }
            w
        })
        .collect();
    println!("# {} words added by hand", entries.len());
    for n in [1_000, 10_000] {
        let mut lists = WordLists::new(None, crate::learner::silent());
        lists.add_all(&entries[..n.min(entries.len())]);
        let gone: Vec<Entry> = lists.added_words().into_iter().step_by(2).collect();
        b.sheet.of(format!("{} of {n} added words deleted", gone.len()), || lists.remove_all(&gone));
    }
    Ok(())
}

/// A-core-01-well-03, -04, -05: English's keys by their place in a word, with words of the user's and one blocked.
fn english(b: &mut Bench) -> Result<()> {
    let sentence = "the information about international development should probably understand something different";
    for (rec, added, block) in
        [("rec5k", 0, false), ("rec5k", 0, true), ("rec5k", 1_000, false), ("rec5k", 5_000, false)]
    {
        let mut t = b.typist(rec, &[]);
        let e = t.engine_probed().clone();
        for w in made_english(added) {
            said(e.add_english_word(time(), Utf16(w)));
        }
        if block {
            said(t.set_method(im::ENGLISH, true));
            said(t.field("", None, false, true, true));
            let mut done = 0;
            for w in ["the", "information", "about", "international", "should", "probably", "something", "different"] {
                let shown = keys(&mut t, &w[..w.len() - 1]);
                if let Some(i) = shown.iter().position(|c| c == w) {
                    let lines = said(t.menu(i as i32, w, false, true));
                    let line = lines.iter().find(|l| l.label.contains("屏蔽"));
                    if let Some(line) = line {
                        let out = said(t.menu_act(line.then.last().map_or(line.id, |sure| sure.id)));
                        let again = keys(&mut t, &w[..w.len() - 1]);
                        done += usize::from(!again.iter().any(|c| c == w));
                        println!("# {w}: {}, said {:?}", line.label, out.said);
                    } else if done == 0 {
                        println!("# {w}: {:?}", lines.iter().map(|l| &l.label).collect::<Vec<_>>());
                    }
                }
                said(t.reset());
            }
            println!("# {done} of 8 blocked");
        }
        let name = format!("{added} words added{}", if block { ", 8 common ones blocked" } else { "" });
        said(t.set_method(im::ENGLISH, true));
        said(t.field("", None, false, true, true));
        for (keyboard, round) in
            ["full", "nine"].iter().flat_map(|k| (0..b.rounds.div_ceil(5) + 1).map(move |r| (*k, r)))
        {
            for word in sentence.split(' ') {
                for (i, c) in word.chars().enumerate() {
                    let digit = i32::from(b"22233344455566677778889999"[(c as u8 - b'a') as usize] - b'0');
                    let c = match keyboard {
                        "full" => c,
                        _ => char::from_u32((NINE_DIGITS.0 + digit) as u32).expect("a key"),
                    };
                    let (_, one) = took(|| said(t.key(Key::Char(c), true)));
                    if round > 0 {
                        let at = if i == 0 {
                            "1"
                        } else if i < 4 {
                            "2-4"
                        } else {
                            "5 on"
                        };
                        b.sheet.put(format!("{keyboard}, {name}: key {at}"), one);
                    }
                }
                let (_, one) = took(|| said(t.key(Key::Space, true)));
                if round > 0 {
                    b.sheet.put(format!("{keyboard}, {name}: space"), one);
                }
            }
        }
    }
    Ok(())
}

/// A-core-05-well-04: strokes and tones that filter what `shi` offers.
fn filter(b: &mut Bench) -> Result<()> {
    for (name, options) in [("", &[][..]), ("单, ", &[("filter:singles:on", "")][..])] {
        for typed in ["shi", "yi", "shishi"] {
            let mut t = b.typist("rec5k", &[]);
            warm(&t);
            for _ in 0..b.rounds.div_ceil(4) {
                keys(&mut t, typed);
                for (key, _) in options {
                    let key = Key::named(key).expect("a key");
                    b.sheet.of(format!("{typed}: 单 on"), || said(t.key(key, true)));
                }
                for (i, s) in ["h", "s", "p", "n", "h"].iter().enumerate() {
                    let key = Key::named(&format!("stroke:{s}")).expect("a key");
                    b.sheet.of(format!("{name}{typed}: stroke {}", i + 1), || said(t.key(key, true)));
                }
                said(t.key(Key::named("filter:clear").expect("a key"), true));
                b.sheet.of(format!("{name}{typed}: tone 4"), || {
                    said(t.key(Key::named("filter:tone:4").expect("a key"), true))
                });
                said(t.key(Key::named("filter:clear").expect("a key"), true));
                said(t.key(Key::named("filter:singles:off").expect("a key"), true));
                said(t.reset());
            }
        }
    }
    Ok(())
}

/// A-core-01-well-06: a key's whole answer copied once more.
fn snapshot(b: &mut Bench) -> Result<()> {
    let files = Files::read(&b.data.to_string_lossy(), &[ModelLevel::Low])?;
    let world = World::new(&files)?;
    let set = As { level: ModelLevel::Low, as_typed: true };
    let mut k = world.keyboard(im::PINYIN, im::PINYIN, &set);
    for _ in 0..b.rounds.div_ceil(4) {
        for c in u16s("jintianwanshang") {
            let s = b.sheet.of("the key", || k.key(c));
            b.sheet.of("its answer copied", || s.clone());
        }
        k.drop_code();
    }
    Ok(())
}

/// Backspace held in a text of [long] words: each one by itself, the key and the text told apart.
fn rubbing(b: &mut Bench) -> Result<()> {
    let words = b.words(200)?;
    let level = b.level.clone();
    for long in [0usize, 40, 160] {
        for round in 0..b.rounds.div_ceil(10) {
            let mut t = b.typist("rec5k", &[("Prediction", "False")]);
            warm(&t);
            let mut doc = Doc::new(&mut t);
            words.iter().skip(round).take(long).for_each(|w| doc.0.push_str(&w.0));
            doc.told(&mut t);
            words.iter().skip(round).take(16).for_each(|w| _ = doc.word(&mut t, w));
            for i in 0..20 {
                b.sheet.of(format!("{level} after {long} words: backspace {i}, the key"), || {
                    said(t.key(Key::Backspace, true))
                });
                doc.0.pop();
                b.sheet.of(format!("{level} after {long} words: backspace {i}, the text told"), || doc.told(&mut t));
            }
        }
    }
    Ok(())
}

/// Whose a key's allocations are: the share of each function
/// named, inlined or not. Slow: every allocation's stack is read.
fn whose(b: &mut Bench) -> Result<()> {
    let names =
        ["ink_over", "Snapshot", "phrase", "sync", "rerank", "lattice", "segment", "habit", "to_string", "host", "ffi"];
    for (name, options, nine_on) in [("26 keys", &[][..], false), ("9 keys", &[][..], true)] {
        let mut t = b.typist("rec5k", options);
        warm(&t);
        if nine_on {
            said(t.set_nine(true));
            said(t.field("", None, false, true, true));
        }
        let mut n = 0;
        let mut total = 0;
        for pass in 0..2 {
            for c in "jintianwanshang".chars() {
                let key = if nine_on {
                    let digit = b"22233344455566677778889999"[(c as u8 - b'a') as usize];
                    nine_key((digit - b'0') as u32).expect("a key")
                } else {
                    c
                };
                NAMES.set(if n == 0 { names.iter().map(|n| (*n, 0)).collect() } else { NAMES.take() });
                TRACED.set(pass == 1);
                let (_, one) = took(|| said(t.key(Key::Char(key), true)));
                TRACED.set(false);
                if pass == 1 {
                    n += 1;
                    total += one.allocs;
                }
            }
            said(t.reset());
        }
        println!("# {name}: {n} keys, {} allocations a key", total / n);
        for (of, count) in NAMES.take() {
            println!("whose\t{name}: {of}\t{n}\t\t\t\t\t{:.1}", count as f64 / n as f64);
        }
    }
    Ok(())
}

const PROBES: &str = "undo run latin open grouped stroke table merged table-keys state unicode voice glide phrases small english filter snapshot rubbing whose";

/// `audit-2a <text pack's directory> <work dir> <probe>[,<probe>...]`: `seed:<sets dir>` first, once.
pub fn command(operands: &[String], o: &Options) -> Result<i32> {
    let mut b = Bench {
        data: PathBuf::from(&operands[0]),
        work: PathBuf::from(&operands[1]),
        rounds: o.count("rounds", 40)?,
        level: o.one_of("level", &["LOW", "MEDIUM", "HIGH"])?.unwrap_or("HIGH").to_string(),
        sheet: Sheet::default(),
    };
    // made-up words, as a dictionary `youmo-eval pinyin --merged` reads
    if let Some(n) = operands[2].strip_prefix("words:") {
        let files = Files::read(&b.data.to_string_lossy(), &[ModelLevel::Low])?;
        let Ok(n) = n.parse() else { return usage(format!("audit-2a: words:<n>, not {n}")) };
        for (text, pinyin) in World::new(&files)?.made_up(n, 7) {
            println!("{}\t{}", lossy(&text), pinyin.replace(' ', "'"));
        }
        return Ok(0);
    }
    if let Some(sets) = operands[2].strip_prefix("seed:") {
        seed(&mut b, sets)?;
        return Ok(0);
    }
    println!("{HEAD}");
    for probe in operands[2].split(',') {
        match probe {
            "undo" => undo(&mut b)?,
            "run" => run(&mut b)?,
            "latin" => latin(&mut b)?,
            "open" => {
                let seeds = o.get("seeds").unwrap_or("rec0,rec5k,rec10k,imp10k,imp100k").to_string();
                let seeds: Vec<&str> = seeds.split(',').map(|s| if s == "rec0" { "" } else { s }).collect();
                open(&mut b, &seeds)?
            }
            "grouped" => grouped(&mut b)?,
            "stroke" => stroke(&mut b)?,
            "table" => table(&mut b)?,
            "merged" => merged(&mut b)?,
            "table-keys" => table_keys(&mut b)?,
            "state" => state(&mut b)?,
            "unicode" => unicode(&mut b)?,
            "voice" => voice(&mut b)?,
            "glide" => glide(&mut b)?,
            "phrases" => phrases(&mut b)?,
            "small" => small(&mut b)?,
            "english" => english(&mut b)?,
            "filter" => filter(&mut b)?,
            "snapshot" => snapshot(&mut b)?,
            "rubbing" => rubbing(&mut b)?,
            "whose" => whose(&mut b)?,
            _ => return usage(format!("audit-2a: one of {PROBES}, not {probe}")),
        }
        b.sheet.print(probe);
        b.sheet = Sheet::default();
    }
    let _ = std::fs::remove_dir_all(b.work.join(format!("run-{}", std::process::id())));
    Ok(0)
}
