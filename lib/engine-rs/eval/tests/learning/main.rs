// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `table-blind`, `table-words`, `key-times` and `key-work` over a few made-up words.

#![allow(dead_code)]

#[path = "../../../dict/src/char_readings.rs"]
mod char_readings;

#[path = "../../../dict/src/container.rs"]
mod container;

#[path = "../../../dict/src/ngram.rs"]
mod ngram;

#[path = "../../../dict/src/pinyin.rs"]
mod pinyin;

#[path = "../../../dict/src/text.rs"]
mod text;

mod measures;

use container::Writer;
use pinyin::PinyinBuilder;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use youmo_engine::data::CodeTable;
use youmo_engine::pinyin::syllables;

// each with the word model's log10, its reading and its strokes
const WORDS: [(&str, f32, &str, &str); 9] = [
    ("了", -1.5, "le", "zs"),
    ("去", -4.0, "qu", "hshzn"),
    ("云", -2.0, "yun", "hhzn"),
    ("甜", -3.0, "tian", "phspnhsshh"),
    ("王", -3.0, "wang", "hhsh"),
    ("来", -2.5, "lai", "hnphspn"),
    ("叫", -2.5, "jiao", "szhzs"),
    ("日期", -3.0, "ri qi", ""),
    ("王云", -4.0, "wang yun", ""),
];

// 去 before 云 in the table, whatever the model says; 日期 alone under the code 甜王 makes, 期 under 来叫's
const WUBI: [(&str, &str); 9] = [
    ("b", "了"),
    ("fcua", "去"),
    ("fcua", "云"),
    ("tdaf", "甜"),
    ("gggg", "王"),
    ("goii", "来"),
    ("knhh", "叫"),
    ("tdgg", "日期"),
    ("gokn", "期"),
];

/// The app's data made up, in a directory gone with it.
struct Data(PathBuf);

impl Data {
    fn new() -> Data {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let n = MADE.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("youmo-eval-learning-{}-{n}", std::process::id()));
        // the build keeps its tables apart from pinyin's
        for part in ["words/engine", "tables/engine/table"] {
            std::fs::create_dir_all(dir.join(part)).unwrap();
        }
        let d = Data(dir);
        d.write("words/engine/pinyin.data", words());
        d.write("tables/engine/table/wbx.data", codes(&WUBI));
        let strokes = WORDS.iter().filter(|w| !w.3.is_empty()).map(|w| (w.3, w.0)).collect::<Vec<_>>();
        d.write("tables/engine/stroke.data", codes(&strokes));
        d
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into()
    }

    fn write(&self, name: &str, bytes: impl AsRef<[u8]>) -> String {
        std::fs::write(self.0.join(name), bytes).unwrap();
        self.path(name)
    }

    fn read(&self, name: &str) -> Vec<Vec<String>> {
        let text = std::fs::read_to_string(self.0.join(name)).unwrap();
        text.lines().map(|l| l.split('\t').map(String::from).collect()).collect()
    }

    /// youmo-eval's [command] over this data: what it printed, told apart by columns, or why it did not run.
    fn eval(&self, command: &str, args: &[&str]) -> Result<Vec<Vec<String>>, String> {
        self.run(&[&[command, &self.path("")], args].concat())
    }

    fn run(&self, args: &[&str]) -> Result<Vec<Vec<String>>, String> {
        let out = Command::new(env!("CARGO_BIN_EXE_youmo-eval")).args(args).output().unwrap();
        if !out.status.success() {
            return Err(String::from_utf8(out.stderr).unwrap());
        }
        let cells = |l: &str| l.split("  ").map(str::trim).filter(|c| !c.is_empty()).map(String::from).collect();
        Ok(String::from_utf8(out.stdout).unwrap().lines().map(cells).collect())
    }
}

impl Drop for Data {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn words() -> Vec<u8> {
    let mut b = PinyinBuilder::new(&["base".into()]).unwrap();
    b.model.unigram("<unk>", -7.0, 0.0).unwrap();
    for (word, prob, reading, _) in WORDS {
        b.model.unigram(word, prob, 0.0).unwrap();
        b.entry(word, reading.split(' ').map(|s| syllables().id(s)).collect(), 0.0, 0).unwrap();
    }
    // the only two that hold together when typed apart
    b.model.ngram(&["来", "叫"], -0.5, 0.0).unwrap();
    b.build(&[]).unwrap()
}

fn codes(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut sorted = entries.to_vec();
    sorted.sort_by_key(|e| e.0);
    let mut out = Writer::new(CodeTable::KIND, CodeTable::VERSION);
    let meta = [("header.键码", "abcdefghijklmnopqrstuvwxy"), ("header.码长", "4"), ("rule.e2", "p11+p12+p21+p22")];
    out.meta(1, &meta.map(|(k, v)| (k.to_string(), v.to_string()))).unwrap();
    out.strings(2, 3, sorted.iter().map(|e| e.0));
    out.strings(4, 5, sorted.iter().map(|e| e.1));
    out.bytes()
}

#[test]
fn a_code_typed_by_heart_is_wrong_where_the_engine_puts_another_first() {
    let d = Data::new();
    // the model has 云 the likelier: 去 typed blind goes wrong, 云 comes first; 了 alone under its code is neither
    let text = d.write("text.txt", "了去\n了云\n云，去\n");
    let out = d.path("out.tsv");
    let args = [&text, "--tables", "wubi", "--tiers", "low", "--sight", "1", "--own", "2", "--out", &out];
    d.eval("table-blind", &args).unwrap();
    let rows = d.read("out.tsv");
    let at = |name: &str| rows[0].iter().position(|h| h == name).unwrap();
    let of = |typist: &str| -> Vec<&str> {
        let row = rows.iter().find(|r| r[at("typist")] == typist).unwrap();
        ["chars", "short wrong", "full blind", "full wrong", "full behind", "full gained", "full picked"]
            .map(|n| row[at(n)].as_str())
            .to_vec()
    };
    assert_eq!(of("learns nothing"), ["6", "0", "2", "2", "2", "2", "0"]);
    // the first of the two by eye takes a look, the next is first by then or not: never more than without the order
    assert_eq!(of("looks 100%")[..4], ["6", "0", "0", "0"]);
}

#[test]
fn words_of_the_users_own_stop_a_code_and_take_no_first_place() {
    let d = Data::new();
    let text = d.write("text.txt", "日期\n");
    let out = d.path("out.tsv");
    // with this seed one of them is 甜王, under 日期's code
    let args =
        [&text, "--tables", "wubi", "--tiers", "low", "--sight", "1", "--own", "10", "--seed", "14", "--out", &out];
    d.eval("table-blind", &args).unwrap();
    let rows = d.read("out.tsv");
    let at = |name: &str| rows[0].iter().position(|h| h == name).unwrap();
    for (typist, stopped) in [("learns nothing", "0"), ("never looks", "0"), ("10 own words", "1")] {
        let row = rows.iter().find(|r| r[at("typist")] == typist).unwrap();
        assert_eq!([&row[at("full wrong")], &row[at("full stopped")]], ["0", stopped], "{typist}");
    }
}

#[test]
fn characters_typed_apart_seen_too_few_times_make_no_word() {
    let d = Data::new();
    let text = d.write("text.txt", "叫甜王，来甜王\n甜王来\n");
    let labels = d.write("labels.tsv", "甜王\tW\n叫甜\tX\n");
    let out = d.path("out.tsv");
    let args = [&text, "--labels", &labels, "--spell", "1", "--own", "2", "--out", &out];
    let printed = d.eval("table-words", &args).unwrap();
    let found = printed.iter().find(|r| r.len() > 9 && r[0] == "wubi").unwrap();
    assert_eq!(found[3..], ["0", "0", "0", "-", "0", "0", "0", "0", "0", "0"]);
    assert_eq!(d.read("out.tsv").len(), 1, "the head alone");
}

#[test]
fn characters_typed_apart_often_enough_make_a_word_that_stops_its_code() {
    let d = Data::new();
    let text = d.write("text.txt", "王云来叫\n来叫王云\n");
    let labels = d.write("labels.tsv", "来叫\tX\n王云\tW\n");
    let out = d.path("out.tsv");
    let row = |labels: &[&str]| -> Vec<String> {
        let args = [&[text.as_str(), "--spell", "1", "--own", "2", "--out", &out], labels].concat();
        let printed = d.eval("table-words", &args).unwrap();
        printed.into_iter().find(|r| r.len() > 9 && r[0] == "wubi").unwrap().split_off(3)
    };
    // 来叫's code gokn, which put 期 in by itself till then, waits for a pick; 王云 is a word of the model's (A)
    assert_eq!(row(&["--labels", &labels]), ["2", "0", "1", "50%", "0", "1", "1", "0", "1", "0"]);
    assert_eq!(row(&[]), ["2", "0", "0", "-", "2", "1", "1", "0", "0", "0"]);
    let mut rows = d.read("out.tsv");
    rows[1..].sort();
    let head = ["table", "text", "spell", "word", "label", "split"];
    assert_eq!(rows, [head, ["wubi", "text", "1", "来叫", "?", "B"], ["wubi", "text", "1", "王云", "?", "A"]]);
}

#[test]
fn a_label_is_one_of_three() {
    let d = Data::new();
    let text = d.write("text.txt", "甜王\n");
    let labels = d.write("labels.tsv", "甜王\tW\n王来\tword\n");
    let why = d.eval("table-words", &[&text, "--labels", &labels]).unwrap_err();
    assert!(why.contains("labels.tsv:2"), "{why}");
}

#[test]
fn words_recalled_from_strokes_typed_apart_are_asked_for_by_fewer_strokes() {
    let d = Data::new();
    let text = d.write("text.txt", "甜王来了\n叫\n去云\n");
    let printed = d.eval("stroke-recall", &[&text]).unwrap();
    assert!(printed[0][0].starts_with("text: 5 characters typed, "), "{printed:?}");
    for strokes in ["1", "2", "3"] {
        let row = printed.iter().find(|r| r.len() > 4 && r[1] == strokes && r[2] == "recalled").unwrap();
        assert!(row[3] != "0" && row.last().unwrap() == "100.0%", "{row:?}");
    }
}

#[test]
fn keys_are_timed_apart_by_what_the_one_before_did() {
    let d = Data::new();
    let set = d.write("set.tsv", "lequ\t了去\tt\ntianwanglai\t甜王来\tt\njiaole\t叫了\tt\n");
    let printed = d.eval("key-times", &[&set, "--own", "0,2", "--new-words", "1"]).unwrap();
    for typed_with in ["wubi", "pinyin", "strokes"] {
        for own in ["0", "2"] {
            let what: Vec<&str> = printed
                .iter()
                .filter(|r| r.len() == 8 && r[1] == typed_with && r[2] == own && r[4] != "0")
                .map(|r| r[3].as_str())
                .collect();
            for each in ["a key of a code", "a pick", "the first after a new word"] {
                assert!(what.contains(&each), "{typed_with}, {own} words: {what:?}");
            }
        }
    }
}

#[test]
fn the_work_gate_fails_where_it_has_too_little_to_type() {
    let d = Data::new();
    for set in ["shuangpin-xiaohe.tsv", "pinyin-chat.tsv"] {
        d.write(set, "lequ\t了去\tt\n");
    }
    let why = d.run(&["key-work", &d.path("words/engine/pinyin.data"), &d.path("")]).unwrap_err();
    assert!(why.contains("1 lines to type, not 8"), "{why}");
}

#[test]
fn what_is_asked_wrongly_is_told() {
    let d = Data::new();
    let text = d.write("text.txt", "了\n");
    for (args, why) in [
        (["--tables", "wubi21"].as_slice(), "wubi98"),
        (&["--tiers", "lowest"], "--tiers: not lowest"),
        (&["--sight", "2"], "--sight: not 2"),
        (&["--slip", "nan"], "--slip: not nan"),
        (&["--tables", "wubi", "--tiers", "low", "--own", "4000"], "words to be made of this data"),
        (&["--tables", "wubi"], "no engine/sentence-model.safetensors"),
    ] {
        let told = d.eval("table-blind", &[[text.as_str()].as_slice(), args].concat()).unwrap_err();
        assert!(told.contains(why), "{args:?}: {told}");
    }
}
