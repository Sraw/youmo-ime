// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::*;
use crate::data::CodeTable;
use crate::data::code_table::tests::{table as table_bytes, utf16};
use crate::platform::StdFiles;
use crate::runtime::background::Queued;
use crate::user::dictionary_compiler::compile;
use std::sync::atomic::AtomicBool;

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
