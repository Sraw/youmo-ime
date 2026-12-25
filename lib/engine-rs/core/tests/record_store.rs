// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The bytes of a `RecordStore`'s log over a format of words counted.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use youmo_engine::platform::{LogFile, LogOutput, StdFile};
use youmo_engine::store::{
    Background, Counts, DataIn, DataOut, Executor, Fold, KeptAside, RecordFormat, RecordStore, is_aside,
};

const ADDED: i8 = 1;
const COUNT: i8 = 2;
const PADDING: i8 = 3;
const FORMAT: RecordFormat = RecordFormat::new(b"TEST", 1);

type Kept = Arc<Mutex<BTreeMap<String, i32>>>;
type Errors = Arc<Mutex<Vec<io::Error>>>;

struct Tmp(PathBuf);

impl Tmp {
    fn new(name: &str) -> Tmp {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "youmo-record-store-{}-{name}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Tmp(dir)
    }

    fn file(&self) -> PathBuf {
        self.0.join("words.log")
    }

    fn beside(&self, suffix: &str) -> PathBuf {
        self.0.join(format!("words.log{suffix}"))
    }

    /// What a compaction wrote and none has put in place.
    fn compacting(&self) -> Option<PathBuf> {
        let mut there = fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().path());
        there.find(|p| p.to_string_lossy().ends_with(".compacting"))
    }

    fn bytes(&self) -> Vec<u8> {
        fs::read(self.file()).unwrap()
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn utf(word: &str) -> Vec<u8> {
    let mut out = DataOut::new();
    out.utf(&word.encode_utf16().collect::<Vec<u16>>());
    out.bytes
}

fn added(word: &str) -> Vec<u8> {
    FORMAT.record(ADDED, &utf(word))
}

fn count(word: &str, n: i32) -> Vec<u8> {
    let mut f = utf(word);
    f.extend(n.to_be_bytes());
    FORMAT.record(COUNT, &f)
}

/// A record whose fields are [length] bytes long.
fn padding(length: usize) -> Vec<u8> {
    FORMAT.record(PADDING, &vec![0; length - 1])
}

// a record whose CRC fails, its length sound
fn garbled(word: &str) -> Vec<u8> {
    let mut r = added(word);
    let last = r.len() - 1;
    r[last] = r[last].wrapping_add(1);
    r
}

// a record whose length is [length], its bytes otherwise sound
fn of_length(word: &str, length: i32) -> Vec<u8> {
    let mut r = added(word);
    r[..4].copy_from_slice(&length.to_be_bytes());
    r
}

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

fn header() -> Vec<u8> {
    FORMAT.header()
}

fn replay(kind: i8, fields: &[u8], into: &Kept) -> Result<(), youmo_engine::store::IoError> {
    let mut input = DataIn::new(fields);
    let mut into = into.lock().unwrap();
    match kind {
        ADDED => *into.entry(String::from_utf16_lossy(&input.utf()?)).or_insert(0) += 1,
        COUNT => {
            let word = String::from_utf16_lossy(&input.utf()?);
            into.insert(word, input.int()?);
        }
        _ => {}
    }
    Ok(())
}

fn counts(kept: &Kept) -> Counts {
    let kept = kept.clone();
    Box::new(move |write| {
        for (w, n) in kept.lock().unwrap().iter() {
            write(&count(w, *n));
        }
    })
}

type Append = Box<dyn Fn(&dyn LogFile) -> io::Result<Box<dyn LogOutput>> + Send>;

#[derive(Default)]
struct Opts {
    compact_at: Option<u64>,
    background: Option<Arc<dyn Executor>>,
    open_append: Option<Append>,
    fold: Option<Arc<Fold>>,
}

/// A store of the file, opened: its log replayed into [kept], which it compacts to.
fn store(tmp: &Tmp, kept: &Kept, errors: &Errors, o: Opts) -> RecordStore {
    store_of(Arc::new(StdFile::new(tmp.file())), kept, errors, o)
}

fn store_of(file: Arc<dyn LogFile>, kept: &Kept, errors: &Errors, o: Opts) -> RecordStore {
    let errors = errors.clone();
    let mut s = RecordStore::with_append(
        file,
        FORMAT,
        o.compact_at.unwrap_or(youmo_engine::store::DEFAULT_COMPACT_AT),
        Arc::new(move |e| errors.lock().unwrap().push(e)),
        o.open_append.unwrap_or_else(|| Box::new(|f: &dyn LogFile| f.append())),
        o.background,
        o.fold,
    );
    let k = kept.clone();
    s.open(&mut |kind, fields| replay(kind, fields, &k), counts(kept), None).unwrap();
    s
}

fn errors() -> Errors {
    Arc::new(Mutex::new(Vec::new()))
}

fn kept() -> Kept {
    Arc::new(Mutex::new(BTreeMap::new()))
}

/// What the log holds, as the next start reads it.
fn read(tmp: &Tmp, errors: &Errors) -> BTreeMap<String, i32> {
    let k = kept();
    store(tmp, &k, errors, Opts::default()).close();
    k.lock().unwrap().clone()
}

fn map(pairs: &[(&str, i32)]) -> BTreeMap<String, i32> {
    pairs.iter().map(|&(w, n)| (w.to_string(), n)).collect()
}

fn learn(s: &mut RecordStore, kept: &Kept, word: &str) {
    *kept.lock().unwrap().entry(word.to_string()).or_insert(0) += 1;
    s.append(&added(word));
}

fn messages(errors: &Errors) -> Vec<String> {
    errors.lock().unwrap().iter().map(|e| e.to_string()).collect()
}

fn kept_aside(e: &io::Error) -> bool {
    e.get_ref().is_some_and(|i| i.is::<KeptAside>())
}

/// Runs what it is given only when told to, on the telling thread.
#[derive(Default)]
struct Later {
    tasks: Mutex<Vec<Option<Background>>>,
}

impl Executor for Later {
    fn execute(&self, task: Background) -> Result<(), Background> {
        self.tasks.lock().unwrap().push(Some(task));
        Ok(())
    }
}

impl Later {
    fn len(&self) -> usize {
        self.tasks.lock().unwrap().len()
    }

    fn run(&self) {
        let tasks: Vec<_> = self.tasks.lock().unwrap().iter_mut().filter_map(Option::take).collect();
        for t in tasks {
            t();
        }
    }
}

struct Refuses;

impl Executor for Refuses {
    fn execute(&self, task: Background) -> Result<(), Background> {
        Err(task)
    }
}

/// An append stream that refuses while [full] is set.
struct Disk {
    real: Box<dyn LogOutput>,
    full: Arc<AtomicBool>,
}

impl Write for Disk {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.full.load(Ordering::SeqCst) {
            return Err(io::Error::other("disk full"));
        }
        self.real.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.real.flush()
    }
}

impl LogOutput for Disk {
    fn sync(&mut self) -> io::Result<()> {
        self.real.sync()
    }
}

fn disk(full: &Arc<AtomicBool>, opens: &Arc<AtomicUsize>) -> Append {
    let (full, opens) = (full.clone(), opens.clone());
    Box::new(move |f: &dyn LogFile| {
        opens.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(Disk { real: f.append()?, full: full.clone() }) as Box<dyn LogOutput>)
    })
}

fn exists(p: &Path) -> bool {
    p.exists()
}

#[test]
fn a_record_is_written_if_a_reader_takes_it_and_otherwise_said_so() {
    let tmp = Tmp::new("fits");
    let (k, e) = (kept(), errors());
    let mut s = store(&tmp, &k, &e, Opts::default());
    s.append(&padding(RecordFormat::MAX_RECORD));
    s.append(&padding(RecordFormat::MAX_RECORD + 1));
    learn(&mut s, &k, "a");
    s.close();
    assert_eq!(1, e.lock().unwrap().len());
    assert_eq!(8 + padding(RecordFormat::MAX_RECORD).len() + added("a").len(), tmp.bytes().len());
    let reading = errors();
    assert_eq!(map(&[("a", 1)]), read(&tmp, &reading));
    assert!(reading.lock().unwrap().is_empty());
}

#[test]
fn a_record_of_the_type_that_marks_a_log_emptied_is_not_written_and_said_so() {
    let tmp = Tmp::new("emptied-type");
    let (k, e) = (kept(), errors());
    let mut s = store(&tmp, &k, &e, Opts::default());
    s.append(&FORMAT.record(0, &utf("x")));
    learn(&mut s, &k, "a");
    s.close();
    assert_eq!(1, e.lock().unwrap().len());
    assert_eq!(cat(&[&header(), &added("a")]), tmp.bytes());
    assert_eq!(map(&[("a", 1)]), read(&tmp, &errors()));
}

#[test]
fn records_appended_all_at_once_are_the_log_one_at_a_time_would_be() {
    let tmp = Tmp::new("append-all");
    let (k, e) = (kept(), errors());
    let mut s = store(&tmp, &k, &e, Opts::default());
    assert!(!s.append_all(&[added("a"), FORMAT.record(0, &utf("x")), added("b")]));
    assert!(s.append_all(&[added("c")]));
    s.close();
    assert_eq!(1, e.lock().unwrap().len());
    assert_eq!(cat(&[&header(), &added("a"), &added("b"), &added("c")]), tmp.bytes());
    assert_eq!(map(&[("a", 1), ("b", 1), ("c", 1)]), read(&tmp, &errors()));
}

#[test]
fn a_count_too_long_for_a_reader_is_left_out_of_the_compacted_log_and_said_so() {
    let tmp = Tmp::new("long-count");
    let (k, e) = (kept(), errors());
    let mut s = store(&tmp, &k, &e, Opts::default());
    k.lock().unwrap().insert("x".repeat(65535), 1);
    learn(&mut s, &k, "a");
    s.compact();
    s.close();
    assert_eq!(1, e.lock().unwrap().len());
    assert_eq!(map(&[("a", 1)]), read(&tmp, &errors()));
    assert!(!exists(&tmp.beside(".unreadable")));
}

#[test]
fn a_last_record_garbled_after_good_ones_is_kept_aside_and_cut_without_marking_the_log_emptied() {
    let tmp = Tmp::new("garbled-last");
    let damaged = cat(&[&header(), &added("a"), &garbled("b")]);
    fs::write(tmp.file(), &damaged).unwrap();
    let e = errors();
    assert_eq!(map(&[("a", 1)]), read(&tmp, &e));
    let e = e.lock().unwrap();
    assert_eq!(1, e.len());
    assert!(kept_aside(&e[0]));
    assert_eq!(damaged, fs::read(tmp.beside(".unreadable")).unwrap());
    assert_eq!(cat(&[&header(), &added("a")]), tmp.bytes());
}

// @Uat("WD-47")
#[test]
fn records_garbled_mid_log_are_dropped_and_the_rest_read_on() {
    let torn = {
        let d = added("d");
        d[..d.len() - 1].to_vec()
    };
    let rows: Vec<(&str, Vec<u8>, Vec<&str>, bool)> = vec![
        ("one garbled", cat(&[&added("a"), &garbled("b"), &added("d")]), vec!["a", "d"], false),
        ("a run", cat(&[&added("a"), &garbled("b"), &garbled("c"), &added("d")]), vec!["a", "d"], false),
        ("a torn append after", cat(&[&added("a"), &garbled("b"), &added("c"), &torn]), vec!["a", "c"], false),
        ("a garbled last after", cat(&[&added("a"), &garbled("b"), &added("c"), &garbled("d")]), vec!["a", "c"], true),
        // near the end, where a torn append has such a length too
        ("a length past the end", cat(&[&added("a"), &of_length("b", 60_000), &added("d")]), vec!["a", "d"], false),
        (
            "one past any",
            cat(&[&added("a"), &of_length("b", -5), &added("c"), &added("d")]),
            vec!["a", "c", "d"],
            false,
        ),
        ("none", cat(&[&added("a"), &of_length("b", 0), &added("d"), &torn]), vec!["a", "d"], false),
        ("one after a garbled one", cat(&[&garbled("a"), &of_length("b", 60_000), &added("d")]), vec!["d"], false),
        ("one into the next", cat(&[&added("a"), &of_length("b", 9), &added("d")]), vec!["a", "d"], false),
    ];
    for (why, records, words, stops) in rows {
        let tmp = Tmp::new("garbled-mid");
        let damaged = cat(&[&header(), &records]);
        fs::write(tmp.file(), &damaged).unwrap();
        let want: BTreeMap<String, i32> = words.iter().map(|w| (w.to_string(), 1)).collect();
        let e = errors();
        assert_eq!(want, read(&tmp, &e), "{why}");
        {
            let e = e.lock().unwrap();
            assert_eq!(1, e.len(), "{why}");
            assert!(kept_aside(&e[0]), "{why}");
            assert_eq!(stops, e[0].to_string().contains("stops reading"), "{why}: {}", e[0]);
        }
        assert_eq!(damaged, fs::read(tmp.beside(".unreadable")).unwrap(), "{why}");
        let log: Vec<u8> = words.iter().fold(header(), |mut log, w| {
            log.extend(added(w));
            log
        });
        assert_eq!(log, tmp.bytes(), "{why}");
        let again = errors();
        assert_eq!(want, read(&tmp, &again), "{why}");
        assert!(again.lock().unwrap().is_empty(), "{why}");
        assert!(!exists(&tmp.beside(".unreadable.1")), "{why}");
    }
}

#[test]
fn a_record_that_is_a_field_of_another_is_never_read_as_one_of_its_own() {
    // as an undo has the commit it takes back
    let nested = added("b");
    let whole = FORMAT.record(PADDING, &cat(&[&(nested.len() as u32).to_be_bytes(), &nested, &[0, 0]]));
    let before = cat(&[&header(), &added("a")]);
    for end in 0..whole.len() {
        let tmp = Tmp::new("nested-torn");
        fs::write(tmp.file(), cat(&[&before, &whole[..end]])).unwrap();
        let e = errors();
        assert_eq!(map(&[("a", 1)]), read(&tmp, &e), "torn at {end}");
        assert_eq!((messages(&e), tmp.bytes()), (vec![], before.clone()), "torn at {end}: no damage");
    }
    let tmp = Tmp::new("nested-garbled");
    fs::write(tmp.file(), cat(&[&before, &[0; 4], &whole[4..], &added("c")])).unwrap();
    assert_eq!(map(&[("a", 1), ("c", 1)]), read(&tmp, &errors()));
}

#[test]
fn a_reader_not_told_of_garbled_records_stops_at_the_first() {
    let good = cat(&[&header(), &added("a")]);
    let (log, to) = (cat(&[&good, &garbled("b"), &added("d")]), good.len() + garbled("b").len());
    let read = |garbled: Option<&mut dyn FnMut(usize, usize)>| {
        let words = kept();
        let end = FORMAT.read(&log, &mut |_| {}, garbled, &mut |kind, fields| replay(kind, fields, &words));
        let words: Vec<String> = words.lock().unwrap().keys().cloned().collect();
        (end, words)
    };
    assert_eq!(read(None), (good.len(), vec!["a".to_string()]));
    let mut dropped = Vec::new();
    let past = read(Some(&mut |from, to| dropped.push((from, to))));
    assert_eq!(past, (log.len(), vec!["a".to_string(), "d".to_string()]));
    assert_eq!(dropped, [(good.len(), to)]);
}

// @Uat("WD-47")
#[test]
fn a_log_that_is_not_one_this_reads_is_kept_aside_and_said_so() {
    let tmp = Tmp::new("foreign");
    fs::write(tmp.file(), b"not a log").unwrap();
    let e = errors();
    assert!(read(&tmp, &e).is_empty());
    assert!(kept_aside(&e.lock().unwrap()[0]));
    assert_eq!(1, e.lock().unwrap().len());
    assert_eq!(b"not a log".to_vec(), fs::read(tmp.beside(".unreadable")).unwrap());
}

// @Uat("WD-47")
#[test]
fn a_log_kept_aside_never_goes_over_an_earlier_one() {
    let tmp = Tmp::new("aside-again");
    let damaged = |w: &str| cat(&[&header(), &added(w), &garbled(w)]);
    // one a newer version may have left, then each way a log is kept
    let kept = [b"a newer version's".to_vec(), b"not a log".to_vec(), damaged("a"), damaged("b")];
    fs::write(tmp.beside(".unreadable"), &kept[0]).unwrap();
    for log in &kept[1..] {
        fs::write(tmp.file(), log).unwrap();
        read(&tmp, &errors());
    }
    for (suffix, log) in [".unreadable", ".unreadable.1", ".unreadable.2", ".unreadable.3"].iter().zip(&kept) {
        assert!(log == &fs::read(tmp.beside(suffix)).unwrap(), "{suffix}");
    }
}

#[test]
fn the_copies_kept_aside_are_known_by_name() {
    for name in ["learn.log.unreadable", "learn.log.unreadable.1", "learn.log.unreadable.12"] {
        assert!(is_aside("learn.log", name), "{name}");
    }
    for name in [
        "learn.log",
        "learn.log.unreadable.",
        "learn.log.unreadable.x",
        "learn.log.unreadable.cleared",
        "words.log.unreadable",
    ] {
        assert!(!is_aside("learn.log", name), "{name}");
    }
}

#[test]
fn a_torn_append_is_cut_without_a_word_but_a_length_past_what_append_writes_is_damage() {
    let good = added("a");
    let longest = padding(RecordFormat::MAX_RECORD);
    for tail in [&good[..2], &good[..good.len() - 1], &longest[..longest.len() - 1]] {
        let tmp = Tmp::new("torn");
        fs::write(tmp.file(), cat(&[&header(), &good, tail])).unwrap();
        let e = errors();
        assert_eq!(map(&[("a", 1)]), read(&tmp, &e));
        assert!(e.lock().unwrap().is_empty());
        assert_eq!(cat(&[&header(), &good]), tmp.bytes());
        assert!(!exists(&tmp.beside(".unreadable")));
    }
    let tmp = Tmp::new("torn-long");
    let mut past = ((RecordFormat::MAX_RECORD + 1) as i32).to_be_bytes().to_vec();
    past.extend([0; 4]);
    fs::write(tmp.file(), cat(&[&header(), &good, &past])).unwrap();
    let e = errors();
    assert_eq!(map(&[("a", 1)]), read(&tmp, &e));
    assert_eq!(1, e.lock().unwrap().len());
    assert!(exists(&tmp.beside(".unreadable")));
}

#[test]
fn a_length_garbled_since_the_log_was_opened_is_damage_with_records_after_it_whole() {
    let tmp = Tmp::new("garbled-length-open");
    let (kept, e) = (kept(), errors());
    let mut s = store(&tmp, &kept, &e, Opts::default());
    for word in ["a", "b", "c"] {
        learn(&mut s, &kept, word);
    }
    let log = cat(&[&header(), &added("a"), &of_length("b", 60_000), &added("c")]);
    fs::write(tmp.file(), &log).unwrap();
    assert!(s.rewrite(&mut |log, to| to.write_all(log).is_ok()).is_err(), "written anew it would lose c");
    assert_eq!(log, tmp.bytes());
    s.close();
    assert_eq!(map(&[("a", 1), ("c", 1)]), read(&tmp, &e));
}

#[test]
fn a_compaction_an_append_made_due_is_written_by_the_executor_and_put_in_place_by_the_next_append() {
    let tmp = Tmp::new("bg");
    let later = Arc::new(Later::default());
    let (k, e) = (kept(), errors());
    let mut s =
        store(&tmp, &k, &e, Opts { compact_at: Some(40), background: Some(later.clone()), ..Default::default() });
    for _ in 0..3 {
        learn(&mut s, &k, "a");
    }
    assert_eq!(1, later.len());
    learn(&mut s, &k, "a");
    later.run();
    assert_eq!(8 + 4 * added("a").len(), tmp.bytes().len());
    learn(&mut s, &k, "a");
    assert_eq!(cat(&[&header(), &count("a", 3), &added("a"), &added("a")]), tmp.bytes());
    assert!(tmp.compacting().is_none());
    s.close();
    assert_eq!(map(&[("a", 5)]), read(&tmp, &errors()));
}

#[test]
fn a_compaction_no_thread_has_written_at_close_is_written_then_and_put_in_place() {
    let tmp = Tmp::new("bg-close");
    let (k, e) = (kept(), errors());
    let mut s = store(
        &tmp,
        &k,
        &e,
        Opts { compact_at: Some(40), background: Some(Arc::new(Later::default())), ..Default::default() },
    );
    for _ in 0..3 {
        learn(&mut s, &k, "a");
    }
    s.close();
    assert_eq!(cat(&[&header(), &count("a", 3)]), tmp.bytes());
    assert_eq!(map(&[("a", 3)]), read(&tmp, &errors()));
}

#[test]
fn a_compaction_that_fails_in_the_background_is_said_so_and_the_log_kept() {
    let tmp = Tmp::new("bg-fail");
    let later = Arc::new(Later::default());
    let (k, e) = (kept(), errors());
    let fold: Arc<Fold> = Arc::new(|_: &[u8], to: &mut dyn Write| {
        to.write_all(&header())?;
        Err(io::Error::other("disk full"))
    });
    let mut s = store(
        &tmp,
        &k,
        &e,
        Opts { compact_at: Some(40), background: Some(later.clone()), fold: Some(fold), ..Default::default() },
    );
    for _ in 0..3 {
        learn(&mut s, &k, "a");
    }
    later.run();
    assert_eq!(0, e.lock().unwrap().len(), "heard of by the store, at its next append");
    assert!(tmp.compacting().is_none(), "cut short, not left behind");
    learn(&mut s, &k, "a");
    assert_eq!(1, e.lock().unwrap().len());
    learn(&mut s, &k, "a");
    assert_eq!(1, later.len());
    s.close();
    assert_eq!(8 + 5 * added("a").len(), tmp.bytes().len());
    assert_eq!(map(&[("a", 5)]), read(&tmp, &errors()));
}

#[test]
fn a_seed_that_seeded_nothing_is_tried_again_at_the_next_open() {
    let tmp = Tmp::new("seed");
    let k = kept();
    let mut seeds = 0;
    for seeded in [false, true] {
        let mut s = RecordStore::new(Arc::new(StdFile::new(tmp.file())), FORMAT, 1 << 20, Arc::new(|_| {}), None, None);
        let k2 = k.clone();
        let mut seed = || {
            seeds += 1;
            if seeded {
                k.lock().unwrap().insert("a".into(), 3);
            }
            seeded
        };
        s.open(&mut |kind, f| replay(kind, f, &k2), counts(&k), Some(&mut seed)).unwrap();
        s.close();
        if !seeded {
            assert_eq!(header(), tmp.bytes());
        }
    }
    assert_eq!(2, seeds);
    assert_eq!(cat(&[&header(), &count("a", 3)]), tmp.bytes());
}

#[test]
fn a_fold_with_nothing_to_fold_leaves_the_log_as_it_was_and_is_not_due_again_at_the_next_append() {
    let tmp = Tmp::new("fold-nothing");
    let later = Arc::new(Later::default());
    let (k, e) = (kept(), errors());
    let fold: Arc<Fold> = Arc::new(|_: &[u8], _: &mut dyn Write| Ok(false));
    let mut s = store(
        &tmp,
        &k,
        &e,
        Opts { compact_at: Some(40), background: Some(later.clone()), fold: Some(fold), ..Default::default() },
    );
    for _ in 0..3 {
        learn(&mut s, &k, "a");
    }
    assert_eq!(1, later.len());
    later.run();
    learn(&mut s, &k, "a");
    assert_eq!(cat(&[&header(), &added("a"), &added("a"), &added("a"), &added("a")]), tmp.bytes());
    assert!(tmp.compacting().is_none());
    learn(&mut s, &k, "a");
    assert_eq!(1, later.len());
    s.close();
    assert!(e.lock().unwrap().is_empty());
    assert_eq!(map(&[("a", 5)]), read(&tmp, &errors()));
}

#[test]
fn a_rewrite_to_a_header_alone_is_written_as_a_log_emptied() {
    let tmp = Tmp::new("rewrite-header");
    let (k, e) = (kept(), errors());
    let emptied = cat(&[&header(), &FORMAT.record(0, &[])]);
    let mut s = store(&tmp, &k, &e, Opts::default());
    learn(&mut s, &k, "a");
    let written = s
        .rewrite(&mut |_, out| {
            out.extend(header());
            true
        })
        .unwrap();
    assert_eq!(Some(emptied.clone()), written);
    assert_eq!(emptied, tmp.bytes());
    assert!(s.writing());
    s.close();
    assert!(e.lock().unwrap().is_empty());
    assert!(read(&tmp, &errors()).is_empty());
    let mut seeds = 0;
    let mut s = RecordStore::new(Arc::new(StdFile::new(tmp.file())), FORMAT, 1 << 20, Arc::new(|_| {}), None, None);
    let mut seed = || {
        seeds += 1;
        true
    };
    s.open(&mut |_, _| Ok(()), Box::new(|_| {}), Some(&mut seed)).unwrap();
    s.append(&added("b"));
    s.close();
    assert_eq!(0, seeds);
    assert_eq!(map(&[("b", 1)]), read(&tmp, &errors()));
}

#[test]
fn a_rewrite_to_less_than_a_header_is_declined_and_said_so() {
    let tmp = Tmp::new("rewrite-short");
    let (k, e) = (kept(), errors());
    let mut s = store(&tmp, &k, &e, Opts::default());
    learn(&mut s, &k, "a");
    let before = tmp.bytes();
    assert_eq!(None, s.rewrite(&mut |_, _| true).unwrap());
    assert_eq!(1, e.lock().unwrap().len());
    assert_eq!(before, tmp.bytes());
    learn(&mut s, &k, "b");
    s.close();
    assert_eq!(map(&[("a", 1), ("b", 1)]), read(&tmp, &errors()));
}

#[test]
fn an_executor_that_refuses_leaves_the_compaction_to_the_thread_that_learns() {
    let tmp = Tmp::new("refuses");
    let (k, e) = (kept(), errors());
    let mut s =
        store(&tmp, &k, &e, Opts { compact_at: Some(40), background: Some(Arc::new(Refuses)), ..Default::default() });
    for _ in 0..4 {
        learn(&mut s, &k, "a");
    }
    assert_eq!(cat(&[&header(), &count("a", 3), &added("a")]), tmp.bytes());
    s.close();
}

#[test]
fn an_explicit_compaction_first_puts_one_in_the_background_in_place_and_is_not_undone_by_it() {
    let tmp = Tmp::new("explicit");
    let later = Arc::new(Later::default());
    let (k, e) = (kept(), errors());
    let mut s =
        store(&tmp, &k, &e, Opts { compact_at: Some(40), background: Some(later.clone()), ..Default::default() });
    for _ in 0..3 {
        learn(&mut s, &k, "a");
    }
    learn(&mut s, &k, "b");
    k.lock().unwrap().remove("a");
    s.compact();
    assert_eq!(cat(&[&header(), &count("b", 1)]), tmp.bytes());
    assert!(tmp.compacting().is_none());
    later.run();
    assert!(tmp.compacting().is_none());
    learn(&mut s, &k, "b");
    assert_eq!(cat(&[&header(), &count("b", 1), &added("b")]), tmp.bytes());
    s.close();
    assert_eq!(map(&[("b", 2)]), read(&tmp, &errors()));
}

#[test]
fn a_compaction_killed_before_it_was_put_in_place_is_done_again_in_the_background_at_the_next_open() {
    let tmp = Tmp::new("killed");
    let first = Arc::new(Later::default());
    let (k, e) = (kept(), errors());
    let mut killed =
        store(&tmp, &k, &e, Opts { compact_at: Some(40), background: Some(first.clone()), ..Default::default() });
    for _ in 0..3 {
        learn(&mut killed, &k, "a");
    }
    learn(&mut killed, &k, "b");
    first.run();
    assert_eq!(cat(&[&header(), &count("a", 3)]), fs::read(tmp.compacting().unwrap()).unwrap());
    // no append nor close puts it in place: the process dies
    std::mem::forget(killed);
    let log = cat(&[&header(), &added("a"), &added("a"), &added("a"), &added("b")]);
    assert_eq!(log, tmp.bytes());
    let later = Arc::new(Later::default());
    let reopened = kept();
    let mut s = store(
        &tmp,
        &reopened,
        &e,
        Opts { compact_at: Some(40), background: Some(later.clone()), ..Default::default() },
    );
    assert_eq!(map(&[("a", 3), ("b", 1)]), *reopened.lock().unwrap());
    assert_eq!(log, tmp.bytes());
    assert_eq!(1, later.len());
    later.run();
    learn(&mut s, &reopened, "b");
    assert_eq!(cat(&[&header(), &count("a", 3), &count("b", 1), &added("b")]), tmp.bytes());
    assert!(tmp.compacting().is_none());
    s.close();
    assert_eq!(map(&[("a", 3), ("b", 2)]), read(&tmp, &errors()));
}

#[test]
fn counts_written_in_the_background_but_gone_when_put_in_place_are_said_so_and_the_log_kept() {
    let tmp = Tmp::new("gone");
    let later = Arc::new(Later::default());
    let (k, e) = (kept(), errors());
    let mut s =
        store(&tmp, &k, &e, Opts { compact_at: Some(40), background: Some(later.clone()), ..Default::default() });
    for _ in 0..3 {
        learn(&mut s, &k, "a");
    }
    later.run();
    fs::remove_file(tmp.compacting().unwrap()).unwrap();
    learn(&mut s, &k, "a");
    assert_eq!(1, e.lock().unwrap().len());
    assert!(tmp.compacting().is_none());
    assert_eq!(cat(&[&header(), &added("a"), &added("a"), &added("a"), &added("a")]), tmp.bytes());
    s.close();
    assert_eq!(map(&[("a", 4)]), read(&tmp, &errors()));
}

struct Failing;

impl Write for Failing {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("disk full"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl LogOutput for Failing {
    fn sync(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_store_that_stopped_taking_writes_after_a_failed_one_does_not_compact_nor_throw() {
    let tmp = Tmp::new("stopped");
    let (k, e) = (kept(), errors());
    let opens = Arc::new(AtomicUsize::new(0));
    let o = opens.clone();
    let open_append: Append = Box::new(move |_: &dyn LogFile| {
        if o.fetch_add(1, Ordering::SeqCst) > 0 {
            return Err(io::Error::other("cannot open"));
        }
        Ok(Box::new(Failing) as Box<dyn LogOutput>)
    });
    let mut s = store(&tmp, &k, &e, Opts { open_append: Some(open_append), ..Default::default() });
    assert!(s.writing());
    learn(&mut s, &k, "a");
    assert!(!s.writing());
    s.compact();
    s.close();
    assert_eq!(vec!["disk full", "cannot open", "cannot open"], messages(&e), "tried again as it is asked to write");
    assert_eq!(header(), tmp.bytes());
}

// @Uat("WD-46")
#[test]
fn a_store_whose_writes_keep_failing_is_not_writing_until_one_is_written() {
    for all in [false, true] {
        let tmp = Tmp::new("keep-failing");
        let (k, e) = (kept(), errors());
        let full = Arc::new(AtomicBool::new(false));
        let opens = Arc::new(AtomicUsize::new(0));
        let mut s = store(&tmp, &k, &e, Opts { open_append: Some(disk(&full, &opens)), ..Default::default() });
        let append = |s: &mut RecordStore| if all { s.append_all(&[added("c")]) } else { s.append(&added("c")) };
        learn(&mut s, &k, "a");
        assert!(s.writing());
        full.store(true, Ordering::SeqCst);
        learn(&mut s, &k, "b");
        assert_eq!(2, opens.load(Ordering::SeqCst), "opened again after the write refused");
        assert!(!s.writing());
        assert!(!append(&mut s));
        assert!(!s.writing());
        assert_eq!(vec!["disk full", "disk full"], messages(&e));
        full.store(false, Ordering::SeqCst);
        assert!(append(&mut s));
        assert!(s.writing());
        s.close();
        assert_eq!(cat(&[&header(), &added("a"), &added("c")]), tmp.bytes());
    }
}

// @Uat("WD-46")
#[test]
fn a_store_a_write_was_refused_is_writing_again_once_the_log_is_written_whole() {
    let keep_all: Arc<Fold> = Arc::new(|log: &[u8], to: &mut dyn Write| {
        to.write_all(log)?;
        Ok(true)
    });
    for (why, fold, rewrite) in
        [("rewritten", None, true), ("compacted to counts", None, false), ("folded", Some(keep_all), false)]
    {
        let tmp = Tmp::new("whole");
        let (k, e) = (kept(), errors());
        let full = Arc::new(AtomicBool::new(false));
        let opens = Arc::new(AtomicUsize::new(0));
        let mut s = store(&tmp, &k, &e, Opts { open_append: Some(disk(&full, &opens)), fold, ..Default::default() });
        learn(&mut s, &k, "a");
        full.store(true, Ordering::SeqCst);
        s.append(&added("b"));
        assert!(!s.writing(), "{why}");
        full.store(false, Ordering::SeqCst);
        if rewrite {
            assert!(
                s.rewrite(&mut |bytes, out| {
                    out.extend_from_slice(bytes);
                    true
                })
                .unwrap()
                .is_some()
            );
        } else {
            s.compact();
        }
        assert!(s.writing(), "{why}");
        assert!(s.append(&added("c")), "{why}");
        s.close();
        assert_eq!(vec!["disk full"], messages(&e), "{why}");
        assert_eq!(map(&[("a", 1), ("c", 1)]), read(&tmp, &errors()), "{why}");
    }
}

/// Who to tell at a sync, and whose word to wait for.
type Held = Arc<Mutex<Option<(mpsc::Sender<()>, mpsc::Receiver<()>)>>>;

/// A file whose first sync of what it writes anew tells [held] and waits to be let go on.
struct HeldAtSync {
    file: Arc<dyn LogFile>,
    held: Held,
}

struct HeldOutput {
    real: Box<dyn LogOutput>,
    held: Held,
}

impl Write for HeldOutput {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.real.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.real.flush()
    }
}

impl LogOutput for HeldOutput {
    fn sync(&mut self) -> io::Result<()> {
        if let Some((at_sync, go_on)) = self.held.lock().unwrap().take() {
            at_sync.send(()).unwrap();
            go_on.recv().unwrap();
        }
        self.real.sync()
    }
}

impl LogFile for HeldAtSync {
    fn name(&self) -> String {
        self.file.name()
    }
    fn exists(&self) -> bool {
        self.file.exists()
    }
    fn taken(&self) -> bool {
        self.file.taken()
    }
    fn length(&self) -> u64 {
        self.file.length()
    }
    fn read(&self) -> io::Result<Vec<u8>> {
        self.file.read()
    }
    fn read_prefix(&self, length: usize) -> io::Result<Vec<u8>> {
        self.file.read_prefix(length)
    }
    fn last_modified(&self) -> i64 {
        self.file.last_modified()
    }
    fn set_last_modified(&self, time: i64) -> bool {
        self.file.set_last_modified(time)
    }
    fn create(&self) -> io::Result<Box<dyn LogOutput>> {
        Ok(Box::new(HeldOutput { real: self.file.create()?, held: self.held.clone() }))
    }
    fn append(&self) -> io::Result<Box<dyn LogOutput>> {
        self.file.append()
    }
    fn truncate(&self, length: u64) -> io::Result<()> {
        self.file.truncate(length)
    }
    fn rename_to(&self, dest: &dyn LogFile) -> bool {
        self.file.rename_to(dest)
    }
    fn delete(&self) -> bool {
        self.file.delete()
    }
    fn create_new(&self) -> io::Result<bool> {
        self.file.create_new()
    }
    fn mkdirs(&self) {
        self.file.mkdirs()
    }
    fn beside(&self, suffix: &str) -> Arc<dyn LogFile> {
        Arc::new(HeldAtSync { file: self.file.beside(suffix), held: self.held.clone() })
    }
    fn delete_beside(&self, ending: &str) {
        self.file.delete_beside(ending);
    }
    fn path(&self) -> String {
        self.file.path()
    }
}

// The compaction goes to a file beside the log, renamed over it: whether the store is writing again after it depends on
// when the disk refused a write. [AtItsSync]: every byte of it
// written, its sync to come and its task not ended.
// @Uat("WD-46")
#[test]
fn a_compaction_put_in_place_after_a_write_refused_is_writing_only_if_written_since() {
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Refused {
        AfterIt,
        AtItsSync,
        AfterItAndOneBefore,
        BeforeIt,
    }
    for (folds, when, writing) in [
        (false, Refused::AfterIt, false),
        (true, Refused::AfterIt, false),
        (false, Refused::AtItsSync, false),
        (true, Refused::AtItsSync, false),
        (false, Refused::AfterItAndOneBefore, true),
        (true, Refused::AfterItAndOneBefore, true),
        (false, Refused::BeforeIt, true),
        (true, Refused::BeforeIt, true),
    ] {
        let why = format!("{when:?}, folds {folds}");
        let tmp = Tmp::new("since");
        let (k, e) = (kept(), errors());
        let (full, later) = (Arc::new(AtomicBool::new(false)), Arc::new(Later::default()));
        let (syncs, at_sync) = mpsc::channel();
        let (go_on, gone_on) = mpsc::channel();
        let held = Arc::new(Mutex::new(None));
        // keeps every record, as the learning record's
        let fold: Arc<Fold> = Arc::new(move |log: &[u8], to: &mut dyn Write| {
            to.write_all(log)?;
            Ok(true)
        });
        let file = HeldAtSync { file: Arc::new(StdFile::new(tmp.file())), held: held.clone() };
        let mut s = store_of(
            Arc::new(file),
            &k,
            &e,
            Opts {
                compact_at: Some(40),
                background: Some(later.clone()),
                open_append: Some(disk(&full, &Arc::new(AtomicUsize::new(0)))),
                fold: folds.then_some(fold),
            },
        );
        (0..3).for_each(|_| learn(&mut s, &k, "a"));
        assert_eq!(1, later.len(), "{why}");
        let refuse = |s: &mut RecordStore| {
            full.store(true, Ordering::SeqCst);
            assert!(!s.append(&added("b")), "{why}");
            full.store(false, Ordering::SeqCst);
        };
        match when {
            Refused::AfterIt => {
                later.run();
                refuse(&mut s);
            }
            Refused::AtItsSync => {
                *held.lock().unwrap() = Some((syncs, gone_on));
                let at = later.clone();
                let task = thread::spawn(move || at.run());
                at_sync.recv_timeout(std::time::Duration::from_secs(10)).unwrap();
                refuse(&mut s);
                go_on.send(()).unwrap();
                task.join().unwrap();
            }
            Refused::AfterItAndOneBefore => {
                assert!(s.append(&added("a")), "{why}");
                later.run();
                refuse(&mut s);
            }
            Refused::BeforeIt => refuse(&mut s),
        }
        assert!(!s.writing(), "{why}");
        // puts the compaction in place, itself declined
        assert!(s.rewrite(&mut |_, _| false).unwrap().is_none(), "{why}");
        assert!(tmp.compacting().is_none(), "{why}");
        let mut log = if folds { [header(), added("a").repeat(3)].concat() } else { cat(&[&header(), &count("a", 3)]) };
        if when == Refused::AfterItAndOneBefore {
            log.extend(added("a"));
        }
        assert_eq!(log, tmp.bytes(), "{why}");
        assert_eq!(writing, s.writing(), "{why}");
        assert!(s.append(&added("c")) && s.writing(), "{why}");
        s.close();
        assert_eq!(vec!["disk full"], messages(&e), "{why}");
    }
}

// @Uat("WD-46")
#[test]
fn a_rewrite_of_a_log_not_opened_again_behind_its_compaction_throws_and_writes_nothing() {
    let tmp = Tmp::new("not-opened");
    let later = Arc::new(Later::default());
    let (k, e) = (kept(), errors());
    let refuse = Arc::new(AtomicBool::new(false));
    let r = refuse.clone();
    let open_append: Append =
        Box::new(
            move |f: &dyn LogFile| {
                if r.load(Ordering::SeqCst) { Err(io::Error::other("not opened")) } else { f.append() }
            },
        );
    let mut s = store(
        &tmp,
        &k,
        &e,
        Opts {
            compact_at: Some(40),
            background: Some(later.clone()),
            open_append: Some(open_append),
            ..Default::default()
        },
    );
    for _ in 0..3 {
        learn(&mut s, &k, "a");
    }
    assert_eq!(1, later.len());
    later.run();
    assert!(s.writing(), "taking writes till the compaction is put in place");
    refuse.store(true, Ordering::SeqCst);
    let rewrite = |s: &mut RecordStore| {
        s.rewrite(&mut |_, out| {
            out.extend(header());
            true
        })
    };
    assert!(rewrite(&mut s).is_err());
    assert!(!s.writing());
    assert!(tmp.compacting().is_none());
    assert_eq!(cat(&[&header(), &count("a", 3)]), tmp.bytes());
    assert!(rewrite(&mut s).is_err());
    assert!(s.check_rewrites().is_err());
    assert_eq!(cat(&[&header(), &count("a", 3)]), tmp.bytes());
    assert!(messages(&e).iter().all(|m| m == "not opened"));
    refuse.store(false, Ordering::SeqCst);
    learn(&mut s, &k, "a");
    assert!(s.writing(), "opened again");
    s.close();
    assert_eq!(map(&[("a", 4)]), read(&tmp, &errors()));
}

/// A thread of its own for each compaction, as Engines' default is.
#[derive(Default)]
struct Threads {
    started: Mutex<Vec<std::thread::JoinHandle<()>>>,
}

impl Executor for Threads {
    fn execute(&self, task: Background) -> Result<(), Background> {
        self.started.lock().unwrap().push(std::thread::spawn(task));
        Ok(())
    }
}

impl Threads {
    fn join(&self) -> usize {
        let started: Vec<_> = self.started.lock().unwrap().drain(..).collect();
        let n = started.len();
        for t in started {
            t.join().unwrap();
        }
        n
    }
}

fn words(bytes: &[u8]) -> BTreeMap<String, i32> {
    let k = kept();
    FORMAT.read(bytes, &mut |_| {}, None, &mut |kind, f| replay(kind, f, &k));
    k.lock().unwrap().clone()
}

const APPENDED: usize = 200;

#[test]
fn records_appended_while_a_fold_runs_follow_its_counts() {
    use std::sync::mpsc::channel;
    let tmp = Tmp::new("concurrent-fold");
    let (folding_tx, folding) = channel::<Vec<u8>>();
    let (appended_tx, appended) = channel::<()>();
    let appended = Mutex::new(appended);
    let folding_tx = Mutex::new(folding_tx);
    let fold: Arc<Fold> = Arc::new(move |log: &[u8], to: &mut dyn Write| {
        folding_tx.lock().unwrap().send(log.to_vec()).unwrap();
        appended.lock().unwrap().recv_timeout(std::time::Duration::from_secs(10)).unwrap();
        to.write_all(&header())?;
        for (w, n) in words(log) {
            to.write_all(&count(&w, n))?;
        }
        Ok(true)
    });
    let threads = Arc::new(Threads::default());
    let (k, e) = (kept(), errors());
    let mut s = store(
        &tmp,
        &k,
        &e,
        Opts { compact_at: Some(40), background: Some(threads.clone()), fold: Some(fold), ..Default::default() },
    );
    for _ in 0..3 {
        s.append(&added("a"));
    }
    let folded = folding.recv_timeout(std::time::Duration::from_secs(10)).unwrap();
    let mut since = Vec::new();
    for i in 0..APPENDED {
        let r = added(&format!("w{i}"));
        assert!(s.append(&r));
        since.extend(r);
    }
    appended_tx.send(()).unwrap();
    assert_eq!(1, threads.join());
    // the next append puts the counts in place, what was appended meanwhile behind them
    s.append(&added("last"));
    since.extend(added("last"));
    s.close();
    assert_eq!(
        cat(&[&header(), &added("a"), &added("a"), &added("a")]),
        folded,
        "the fold read the log as it was when due"
    );
    assert_eq!(cat(&[&header(), &count("a", 3), &since]), tmp.bytes());
    assert!(tmp.compacting().is_none());
    assert!(e.lock().unwrap().is_empty());
    let read = words(&tmp.bytes());
    assert_eq!(Some(&3), read.get("a"));
    assert_eq!(APPENDED + 2, read.len());
}

#[test]
fn records_appended_while_counts_are_written_follow_them() {
    let tmp = Tmp::new("concurrent-counts");
    let threads = Arc::new(Threads::default());
    let (k, e) = (kept(), errors());
    let mut s =
        store(&tmp, &k, &e, Opts { compact_at: Some(40), background: Some(threads.clone()), ..Default::default() });
    for _ in 0..3 {
        learn(&mut s, &k, "a");
    }
    for i in 0..APPENDED {
        learn(&mut s, &k, &format!("w{}", i % 7));
    }
    threads.join();
    learn(&mut s, &k, "last");
    s.close();
    assert!(tmp.compacting().is_none());
    assert_eq!(*k.lock().unwrap(), words(&tmp.bytes()));
    assert!(e.lock().unwrap().is_empty());
}
