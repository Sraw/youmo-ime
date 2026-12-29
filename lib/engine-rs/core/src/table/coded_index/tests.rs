// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::*;
use crate::data::CodeTable;
use crate::data::code_table::tests::{table as table_bytes, utf16};
use crate::platform::StdFiles;
use crate::runtime::background::Queued;
use crate::user::dictionary_compiler::compile;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering as Atomic};

fn dir() -> StdFiles {
    static MADE: AtomicU64 = AtomicU64::new(0);
    let n = MADE.fetch_add(1, Atomic::SeqCst);
    let d = std::env::temp_dir().join(format!("youmo-coded-index-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("a temporary directory");
    StdFiles::new(d)
}

fn wubi() -> TableDictionary<'static> {
    let meta =
        "header.键码=abcdefghijklmnopqrstuvwxyz\nheader.码长=4\nrule.e2=p11+p12+p21+p22\nrule.a3=p11+p21+p31+n11\n";
    let bytes = table_bytes(meta, &[("aaaa", "甲"), ("bbbb", "乙"), ("cccc", "丙"), ("dddd", "丁"), ("aabb", "甲乙")]);
    TableDictionary::new(CodeTable::owning(bytes, false).expect("the table")).expect("its dictionary")
}

// 甲乙 the table has; 乙甲 twice (one record); 丙 alone (one character); 戊己 not codable
fn merged() -> Vec<u8> {
    let lines = [
        "甲乙 jia'yi 0",
        "乙甲 yi'jia 0",
        "乙甲 yi'jia'a -1",
        "丙丁 bing'ding -0.5",
        "甲丙丁 jia'bing'ding -0.2",
        "丙 bing 0",
        "戊己 wu'ji 0",
    ];
    compile(&[&lines], "s1", "", &|_, _| false, &["made-up"]).expect("compiled").bytes
}

fn u(s: &str) -> Vec<u16> {
    utf16(s)
}

fn texts(words: impl IntoIterator<Item = Coded>) -> Vec<(String, String)> {
    words.into_iter().map(|(c, t)| (String::from_utf16_lossy(&c), String::from_utf16_lossy(&t))).collect()
}

#[test]
fn built_it_reads_back_and_answers_by_code() {
    let (table, bytes, d) = (wubi(), merged(), dir());
    let file = Arc::new(DictionaryFile::open(&bytes, true).expect("the merged file"));
    let built = CodedIndex::build(&table, &file, &d, "merged.wubi.ymc", "7/7/s1", &|| true)
        .expect("built")
        .expect("not stopped");
    assert_eq!(built.size, 3, "乙甲 once, 丙丁 and 甲丙丁; not 甲乙, 丙 nor 戊己");
    let index = Arc::new(CodedIndex::open(&*d.file("merged.wubi.ymc"), "7/7/s1").expect("opens"));
    assert!(CodedIndex::open(&*d.file("merged.wubi.ymc"), "7/7/s2").is_none(), "another key");
    assert_eq!(texts(index.exact(&u("bbaa"), &file)), [("bbaa".into(), "乙甲".into())]);
    assert!(index.has(&u("ccdd"), &u("丙丁"), &file));
    assert!(!index.has(&u("ccdd"), &u("乙甲"), &file));
    assert!(index.leads_anywhere(&u("c")) && index.leads_anywhere(&u("ccdd")) && !index.leads_anywhere(&u("ab")));
    let by_code = texts(index.longer(&u("a"), false, file.clone()));
    assert_eq!(by_code, [("acdd".to_string(), "甲丙丁".to_string())]);
    let all: Vec<_> = texts(index.longer(&u("c"), true, file.clone()));
    assert_eq!(all, [("ccdd".to_string(), "丙丁".to_string())]);
    assert!(index.longer(&u("ccdd"), true, file.clone()).next().is_none(), "none longer than the whole code");
    assert!(d.files().iter().all(|f| !f.ends_with(".tmp")), "the temporary file is gone: {:?}", d.files());
}

#[test]
fn longer_codes_come_by_length_or_by_code_alone() {
    let meta = "header.键码=abcd\nheader.码长=4\nrule.e2=p11+p21\nrule.e3=p11+p21+p31\n";
    let bytes = table_bytes(meta, &[("aaaa", "甲"), ("bbbb", "乙"), ("cccc", "丙"), ("dddd", "丁")]);
    let table = TableDictionary::new(CodeTable::owning(bytes, false).expect("the table")).expect("its dictionary");
    let lines = ["乙甲丁 yi'jia'ding 0", "乙丙 yi'bing 0", "乙甲 yi'jia 0"];
    let bytes = compile(&[&lines], "s1", "", &|_, _| false, &["made-up"]).expect("compiled").bytes;
    let (file, d) = (Arc::new(DictionaryFile::open(&bytes, true).expect("the merged file")), dir());
    let index = CodedIndex::build(&table, &file, &d, "m.ymc", "k", &|| true).expect("built").expect("whole");
    let index = Arc::new(index);
    let codes = |by_length| index.longer(&u("b"), by_length, file.clone()).map(|(c, _)| c).collect::<Vec<_>>();
    assert_eq!(codes(true), ["ba", "bc", "bad"].map(u));
    assert_eq!(codes(false), ["ba", "bad", "bc"].map(u));
}

#[test]
fn what_a_killed_build_left_is_written_over_under_a_work_files_name() {
    let (table, bytes, d) = (wubi(), merged(), dir());
    let file = DictionaryFile::open(&bytes, true).expect("the merged file");
    let left = d.file("m.ymc").beside(".rs.ymc.tmp");
    crate::platform::write(&*left, b"half an index").expect("written");
    assert!(left.name().ends_with(".ymc.tmp"), "the app's work files' ending: {}", left.name());
    CodedIndex::build(&table, &file, &d, "m.ymc", "k", &|| true).expect("built").expect("whole");
    assert_eq!(d.files(), ["m.ymc"], "only the index");
}

#[test]
fn builds_of_one_file_take_turns() {
    let (bytes, d) = (merged(), Arc::new(dir()));
    let bytes = Arc::new(bytes);
    let builds: Vec<_> = (0..4)
        .map(|_| {
            let (bytes, d) = (bytes.clone(), d.clone());
            std::thread::spawn(move || {
                let file = DictionaryFile::open(&bytes, true).expect("the merged file");
                (0..20).all(|_| CodedIndex::build(&wubi(), &file, &*d, "m.ymc", "k", &|| true).is_ok())
            })
        })
        .collect();
    assert!(builds.into_iter().all(|b| b.join().expect("no panic")), "none failed another's rename");
    assert!(CodedIndex::open(&*d.file("m.ymc"), "k").is_some());
    assert!(!building().contains_key(&d.file("m.ymc").path()), "no lock kept past the builds");
}

// a file of [records] (code, place) at [width], with a whole CRC: as a tampered or hand-copied cache can be
fn crafted(key: &str, width: i32, records: &[(&str, i32)]) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&MAGIC.to_be_bytes());
    b.extend_from_slice(&VERSION.to_be_bytes());
    b.extend_from_slice(&(key.len() as u16).to_be_bytes());
    b.extend_from_slice(key.as_bytes());
    b.extend_from_slice(&width.to_be_bytes());
    b.extend_from_slice(&(records.len() as i32).to_be_bytes());
    let start = b.len();
    for (code, place) in records {
        let code = u(code);
        for k in 0..width as usize {
            b.extend_from_slice(&code.get(k).copied().unwrap_or(0).to_be_bytes());
        }
        b.extend_from_slice(&place.to_be_bytes());
    }
    let crc = i64::from(crate::data::crc32(&b[start..]));
    b.extend_from_slice(&crc.to_be_bytes());
    b
}

#[test]
fn a_tampered_file_neither_panics_nor_allocates_by_its_header() {
    let (bytes, d) = (merged(), dir());
    let file = Arc::new(DictionaryFile::open(&bytes, true).expect("the merged file"));
    std::fs::write(d.file("neg.ymc").path(), crafted("k", 4, &[("abcd", -5), ("abcd", 0)])).expect("written");
    let index = Arc::new(CodedIndex::open(&*d.file("neg.ymc"), "k").expect("whole by its CRC"));
    assert_eq!(index.exact(&u("abcd"), &file).len(), 1, "the negative place passed over");
    assert_eq!(texts(index.longer(&u("abc"), true, file.clone())).len(), 1);
    std::fs::write(d.file("wide.ymc").path(), crafted("k", i32::MAX, &[])).expect("written");
    assert!(CodedIndex::open(&*d.file("wide.ymc"), "k").is_none(), "a width no table has");
    std::fs::write(d.file("max.ymc").path(), crafted("k", MAX_WIDTH, &[])).expect("written");
    assert!(CodedIndex::open(&*d.file("max.ymc"), "k").is_some());
}

#[test]
fn a_damaged_file_is_none_and_a_stopped_build_writes_nothing() {
    let (table, bytes, d) = (wubi(), merged(), dir());
    let file = DictionaryFile::open(&bytes, true).expect("the merged file");
    assert!(CodedIndex::build(&table, &file, &d, "m.ymc", "k", &|| false).expect("no error").is_none());
    assert!(!d.file("m.ymc").exists());
    CodedIndex::build(&table, &file, &d, "m.ymc", "k", &|| true).expect("built");
    let mut on_disk = std::fs::read(d.file("m.ymc").path()).expect("written");
    let last = on_disk.len() - 9;
    on_disk[last] ^= 1;
    std::fs::write(d.file("m.ymc").path(), &on_disk).expect("damaged");
    assert!(CodedIndex::open(&*d.file("m.ymc"), "k").is_none(), "its CRC differs");
    assert!(CodedIndex::open(&*d.file("none.ymc"), "k").is_none());
}

#[test]
fn made_on_an_executor_it_is_none_till_run_and_a_later_ask_drops_it() {
    let q = Queued::new();
    let mut indexing: Indexing<u32> = Indexing::default();
    let errors = std::cell::RefCell::new(Vec::new());
    let on_error = |e: io::Error| errors.borrow_mut().push(e.to_string());
    let make = |ok: bool| -> Make<'static> {
        Make::Sent(Box::new(
            move |_: &dyn Fn() -> bool| if ok { Ok(CodedIndex::none()) } else { Err(io::Error::other("full")) },
        ))
    };
    let same = |a: &u32, b: &u32| a == b;
    assert!(indexing.get(1, same, Some(&*q), || make(true), &on_error).is_none(), "being made");
    q.run();
    assert!(indexing.get(1, same, Some(&*q), || unreachable!("asked once per key"), &on_error).is_some());
    assert!(indexing.get(2, same, Some(&*q), || make(true), &on_error).is_none());
    assert!(indexing.get(3, same, Some(&*q), || make(false), &on_error).is_none());
    q.run();
    assert!(indexing.get(3, same, Some(&*q), || unreachable!(), &on_error).is_none(), "failed");
    assert_eq!(*errors.borrow(), ["coding the merged dictionaries for a table: full"], "told once, on this thread");
    // a session made anew asks again, once the disk has room
    indexing.retry();
    assert!(indexing.get(3, same, Some(&*q), || make(true), &on_error).is_none());
    q.run();
    assert!(indexing.get(3, same, Some(&*q), || unreachable!(), &on_error).is_some());
    indexing.retry();
    assert!(indexing.get(3, same, Some(&*q), || unreachable!("made"), &on_error).is_some());
    // stopped as the engines close: what runs after writes nothing
    let ran = Arc::new(AtomicBool::new(false));
    let r = ran.clone();
    let run = move |_: &dyn Fn() -> bool| {
        r.store(true, Atomic::SeqCst);
        Ok(CodedIndex::none())
    };
    assert!(indexing.get(4, same, Some(&*q), || Make::Sent(Box::new(run)), &on_error).is_none());
    indexing.stop();
    q.run();
    assert!(!ran.load(Atomic::SeqCst), "not started once stopped");
    assert!(indexing.get(5, same, None, || make(true), &on_error).is_some(), "in place without an executor");
}

// the engine golden's 五笔 index as Kotlin built it: the same bytes, and each opens the other's
#[test]
fn built_as_kotlin_builds_it() {
    let parity = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity");
    let data = std::fs::read(parity.join("table/wubi.data")).expect("the table");
    let merged = std::fs::read(parity.join("engine/files/merged.ymd")).expect("the merged file");
    let kotlin = std::fs::read(parity.join("engine/merged.wubi.ymc")).expect("Kotlin's index");
    let table = TableDictionary::new(CodeTable::owning(data.clone(), false).expect("read")).expect("the table");
    let file = DictionaryFile::open(&merged, true).expect("opens");
    let key = format!("{}/{}/{}", crate::data::crc32(&data), file.size, file.stamp);
    let d = dir();
    let index = CodedIndex::build(&table, &file, &d, "m.ymc", &key, &|| true).expect("built").expect("whole");
    assert!(index.size > 0, "some words coded");
    assert_eq!(std::fs::read(d.file("m.ymc").path()).expect("written"), kotlin);
}

// each table's index of the coded fixture as Kotlin built it, byte for byte; the fixture's words take codes shorter
// than the widest, share codes, and come with more than one reading, so each of those orders is compared
#[test]
fn built_as_kotlin_builds_them_over_codes_of_every_length() {
    let parity = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity");
    let merged = std::fs::read(parity.join("engine/coded/merged.ymd")).expect("the merged file");
    let file = DictionaryFile::open(&merged, true).expect("opens");
    let readings = |p: i32| {
        let mut n = 0;
        file.for_each_of_text(&file.text(p), |_| n += 1);
        n
    };
    assert!((0..file.size).any(|p| readings(p) > 1), "a word of two readings");
    let (mut shorter, mut shared) = (false, false);
    for name in ["wubi", "erbi", "zrm", "short"] {
        // the table goldens' tables, and one whose characters' whole codes are one to four keys long
        let path = if name == "short" { "engine/coded/short.data".into() } else { format!("table/{name}.data") };
        let data = std::fs::read(parity.join(path)).expect("the table");
        let table = TableDictionary::new(CodeTable::owning(data.clone(), false).expect("read")).expect("the table");
        let key = format!("{}/{}/{}", crate::data::crc32(&data), file.size, file.stamp);
        let d = dir();
        let index = CodedIndex::build(&table, &file, &d, "m.ymc", &key, &|| true).expect("built").expect("whole");
        let kotlin = std::fs::read(parity.join(format!("engine/coded/{name}.ymc"))).expect("Kotlin's index");
        assert_eq!(std::fs::read(d.file("m.ymc").path()).expect("written"), kotlin, "{name}");
        shorter |= (0..index.size).any(|i| index.length(i) < index.width);
        shared |= (1..index.size).any(|i| index.code(i) == index.code(i - 1));
    }
    assert!(shorter && shared, "codes shorter than the widest {shorter}, codes shared {shared}");
}
