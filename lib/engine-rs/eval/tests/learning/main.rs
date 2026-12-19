// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `table-blind`, `table-words` and `key-times` over a few made-up words.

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

use container::Writer;
use pinyin::PinyinBuilder;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use youmo_engine::data::CodeTable;
use youmo_engine::pinyin::syllables;

// each with the word model's log10, its reading and its strokes
const WORDS: [(&str, f32, &str, &str); 8] = [
    ("了", -1.5, "le", "zs"),
    ("去", -4.0, "qu", "hshzn"),
    ("云", -2.0, "yun", "hhzn"),
    ("甜", -3.0, "tian", "phspnhsshh"),
    ("王", -3.0, "wang", "hhsh"),
    ("来", -2.5, "lai", "hnphspn"),
    ("叫", -2.5, "jiao", "szhzs"),
    ("日期", -3.0, "ri qi", ""),
];

// 去 before 云 in the table, whatever the model says; 日期 alone under the code 甜王 makes
const WUBI: [(&str, &str); 8] = [
    ("b", "了"),
    ("fcua", "去"),
    ("fcua", "云"),
    ("tdaf", "甜"),
    ("gggg", "王"),
    ("goii", "来"),
    ("knhh", "叫"),
    ("tdgg", "日期"),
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
        let mut run = Command::new(env!("CARGO_BIN_EXE_youmo-eval"));
        let out = run.arg(command).arg(&self.0).args(args).output().unwrap();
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
    let of = |order: &str, typist: &str| -> Vec<&str> {
        let row = rows.iter().find(|r| r[at("order")] == order && r[at("typist")] == typist).unwrap();
        ["chars", "short wrong", "full blind", "full wrong", "full behind", "full gained", "full picked"]
            .map(|n| row[at(n)].as_str())
            .to_vec()
    };
    // a table always orders by use now: the old switch changes nothing
    for typist in ["learns nothing", "never looks", "looks 100%", "2 own words"] {
        assert_eq!(of("off", typist), of("on", typist), "{typist}");
    }
    assert_eq!(of("on", "learns nothing"), ["6", "0", "2", "2", "2", "2", "0"]);
    // the first of the two by eye takes a look, the next is first by then or not: never more than without the order
    assert_eq!(of("on", "looks 100%")[..4], ["6", "0", "0", "0"]);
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
    for order in ["off", "on"] {
        for (typist, stopped) in [("learns nothing", "0"), ("never looks", "0"), ("10 own words", "1")] {
            let row = rows.iter().find(|r| r[at("order")] == order && r[at("typist")] == typist).unwrap();
            assert_eq!([&row[at("full wrong")], &row[at("full stopped")]], ["0", stopped], "{order}, {typist}");
        }
    }
}

#[test]
fn characters_typed_apart_are_words_once_their_offer_is_tapped() {
    let d = Data::new();
    let text = d.write("text.txt", "叫甜王，来甜王\n甜王来\n");
    let labels = d.write("labels.tsv", "甜王\tW\n叫甜\tX\n");
    let out = d.path("out.tsv");
    let args = [&text, "--labels", &labels, "--spell", "1", "--pauses", "0,1", "--own", "2", "--out", &out];
    let printed = d.eval("table-words", &args).unwrap();
    let row = |stops: &str, tapped: &str| -> Vec<String> {
        let found = printed.iter().find(|r| r.len() > 11 && r[3] == stops && r[4] == tapped).unwrap();
        found[5..].to_vec()
    };
    // too few sightings for a word to be made untapped
    for stops in ["0%", "100%"] {
        assert_eq!(row(stops, "by itself"), ["0", "0", "0", "-", "0", "0", "0", "0", "0", "0", "0"]);
    }
    assert_eq!(
        row("0%", "offers tapped"),
        ["0", "0", "0", "-", "0", "0", "0", "0", "0", "0", "0"],
        "an offer not stopped for is not read"
    );
    let learned: Vec<_> = d.read("out.tsv").into_iter().skip(1).map(|r| r[5].clone() + &r[6]).collect();
    assert_eq!(learned, ["叫甜X", "来甜?", "甜王W"]);
    // one with no label is in no share; 日期 no more puts itself in under 甜王's code
    assert_eq!(row("100%", "offers tapped"), ["3", "0", "1", "50%", "1", "1", "1", "0", "0", "0", "0"]);
}

#[test]
fn a_word_offered_once_is_learned_by_a_gate_alone_never_by_the_repeats() {
    let d = Data::new();
    let text = d.write("text.txt", "叫甜王\n");
    let out = d.path("out.tsv");
    let args = [&text, "--spell", "1", "--pauses", "0", "--models", "off", "--out", &out];
    let printed = d.eval("table-rules", &args).unwrap();
    let learned = |rule: &str| printed.iter().find(|r| r.len() > 10 && r[3] == rule).map(|r| r[4].clone());
    assert_eq!(learned("repeats").as_deref(), Some("0"));
    assert_ne!(learned("n-gram alone").as_deref(), Some("0"));
    let words: Vec<String> = d.read("out.tsv").into_iter().skip(1).map(|r| r[4].clone() + ":" + &r[5]).collect();
    assert!(words.iter().all(|w| w.starts_with("n-gram alone:") || w.contains(" alone:")), "{words:?}");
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
