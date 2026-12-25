// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What `pinyin`, `table`, `table-slips` and `pinyin-glide` count, over the same words.

use super::Data;
use super::pinyin::PinyinBuilder;
use youmo_engine::pinyin::syllables;

const WORDS: &str = "words/engine/pinyin.data";
const WUBI: &str = "tables/engine/table/wbx.data";

fn lines(printed: &[Vec<String>]) -> Vec<String> {
    printed.iter().map(|l| l.join("  ")).collect()
}

#[test]
fn a_set_typed_lists_the_longer_words_before_the_shorter_and_reads_clean_taps_as_none() {
    let d = Data::new();
    let set = d.write("set.tsv", "wangyunle\t王云了\tt\ntianwanglai\t甜王来\tt\njiaoqu\t叫去\tt\n");
    let shown = |more: &[&str]| -> Vec<Vec<String>> {
        let out = d.path("out.tsv");
        d.run(&[&["pinyin", &d.path(WORDS), &set, &out, "--threads", "1"], more].concat()).unwrap();
        d.read("out.tsv").into_iter().map(|row| row[2..].to_vec()).collect()
    };
    let plain = shown(&[]);
    // 王 is the likelier of the two, 王云 reads more keys
    assert_eq!(plain[0], ["王云了", "王云", "王"]);
    for seed in 1..=3 {
        let taps = format!("qwerty:s0.25:clean:{seed}");
        assert_eq!(shown(&["--neighbours", "on", "--touch", &taps]), plain, "{taps}");
    }
}

// contract: release-report.sh reads these cells of what `score` and `learn` print, by the column's and the row's name
#[test]
fn the_release_report_finds_its_numbers_in_what_is_printed() {
    let d = Data::new();
    let set = "wangyunle\t王云了\tt\ntianwanglai\t甜王来\tt\njiaoqu\t叫去\tt\nqule\t去了\tt\nlaile\t来了\tt\nyunle\t云了\tt\n";
    let set = d.write("set.tsv", set);
    let (base, now) = (d.path("base.tsv"), d.path("now.tsv"));
    d.run(&["pinyin", &d.path(WORDS), &set, &base]).unwrap();
    // one lost: 王 first for the first sample
    let lost = std::fs::read_to_string(&base).unwrap().replacen("王云了\t王云", "王云\t王云了", 1);
    d.write("now.tsv", lost);
    let score = d.run(&["score", &set, &now, &base]).unwrap();
    let learn = d.run(&["learn", &d.path(WORDS), &set]).unwrap();
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ime-eval/release-report.sh");
    let script = std::fs::read_to_string(script).unwrap();
    // a cell's first word, the header above its row naming the column
    let cell = |table: &[Vec<String>], column: &str, row: &str| -> String {
        let mut at = None;
        for line in table.iter().filter(|l| !l.is_empty()) {
            if line[0] == "group" {
                at = line.iter().position(|c| c == column);
            } else if let Some(i) = at.filter(|_| line[0] == row) {
                return line[i].split(' ').next().unwrap().into();
            }
        }
        String::new()
    };
    let rows = [
        (&score, "top1", "all", "83.3%"),
        (&score, "won", "all", "0"),
        (&score, "lost", "all", "1"),
        (&score, "p", "all", "1.0"),
        (&learn, "top1", "tune, typed a third time", "100.0%"),
        (&learn, "top1", "held-out, learning nothing", "100.0%"),
        (&learn, "top1", "held-out, tune learned", "100.0%"),
    ];
    let mut wrong: Vec<String> = Vec::new();
    for (table, column, row, expected) in rows {
        let read = if row == "all" { format!("$(cell {column} all ") } else { format!("$(cell {column} \"{row}\" ") };
        if !script.contains(&read) {
            wrong.push(format!("the script reads no {read}"));
        }
        let got = cell(table, column, row);
        if got != expected {
            wrong.push(format!("{column} of {row}: {got:?}, not {expected:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}\n{score:?}\n{learn:?}", wrong.join("\n"));
    assert_eq!(script.matches("$(cell ").count(), rows.len(), "a cell read that is not held here");
}

#[test]
fn a_text_is_typed_in_a_tables_fewest_keys() {
    let d = Data::new();
    // the same text twice is one
    let set = d.write("set.tsv", "x\t了去云王日期山\tt\ny\t了去云王日期山\tt\n");
    let args = ["table", &d.path(WUBI), &set, "--preset", "wubi", "--pinyin", &d.path(WORDS)];
    let printed = lines(&d.run(&args).unwrap());
    // 了 1, 王 4 and 日期 4 put themselves in, 去 4 goes in by 云's first key, 云 4 and a pick
    assert_eq!(printed[0], "text: 7 characters, 1 not in the table, 5 words");
    assert_eq!(printed[1], "first  80.0% of words (committed by itself: 60.0%, by the next key: 20.0%)");
    assert_eq!(printed[2], "keys/char  3.000");
    assert!(printed[4].starts_with("entries: 1 sampled, first 100.0%"), "{}", printed[4]);
    // 去 and 云 under one code: the table's order has the one right, the model the other
    let ranked = ["重码 words: 2", "table's order  first 50.0%", "word model (low)  first 50.0%"];
    assert_eq!(printed[5..], ranked);
}

#[test]
fn a_slip_into_an_empty_code_read_back_is_counted_recovered() {
    let d = Data::new();
    let set = d.write("set.tsv", "x\t甜来叫甜来叫甜来叫王甜来叫去\tt\n");
    let (table, out) = (d.path(WUBI), d.path("touched.tsv"));
    // 仓颉 drops a code that leads nowhere, so each slip not read back puts nothing in
    let args = ["table-slips", &table, &set, "--preset", "cangjie", "--touched", &out];
    let printed = lines(&d.run(&args).unwrap());
    for line in [
        "clean: 14 words, changed by reading slips (exact -> other) 0",
        "slipped: 14 words; still a code 0, made an empty code 14",
        "all  off: right 0 (0.0%) / wrong 0 (0.0%) / none 14 (100.0%)",
        "on:  right 8 (57.1%) / wrong 0 (0.0%) / none 6 (42.9%)",
        "empty, off -> on: none->right 8, none->none 6",
        "recovered 8 (57.1% of slips, 57.1% of empty codes), broken 0",
    ] {
        assert!(printed.iter().any(|l| l == line), "{line}: {printed:#?}");
    }
    // as tapped, for the device's runner: a word's keys with their places, and a space with none
    let tapped = d.read("touched.tsv");
    assert_eq!(tapped.len(), 2, "the clean and the slipped, some 60 keys a line");
    assert!(tapped[0][0].starts_with("tdafgoiiknhhtdaf") && tapped[0][0].ends_with("fcua "), "{}", tapped[0][0]);
    for row in &tapped {
        for (key, touch) in row[0].chars().zip(row[4].split(' ')) {
            assert_eq!(key == ' ', touch == "-", "{row:?}");
        }
        assert_eq!(row[0].chars().count(), row[4].split(' ').count());
    }
}

#[test]
fn glides_count_the_words_they_could_type() {
    let d = Data::new();
    // two samples no words read so
    let left = "le\t了去\tt\nni1\t了\tt\n";
    let words = d.write("words.tsv", format!("wangyun\t王云\tt\nriqi\t日期\tt\n{left}"));
    let ming = d.write("ming.tsv", "ming\t明\tt\nle\t了\tt\n");
    let (data, table) = (d.path(WORDS), d.path(WUBI));
    let glided_on = |data: &str, set: &str, more: &[&str]| -> Vec<String> {
        let args = [&["pinyin-glide", data, set, "--wobble", "0"], more].concat();
        lines(&d.run(&args).unwrap()).into_iter().skip(1).collect()
    };
    let glided = |set: &str, more: &[&str]| glided_on(&data, set, more);
    let right = |got: &[String], n: usize, share: &str| {
        assert!(got[0].starts_with(&format!("wobble  {n}  {share}  {share}  ")), "{got:?}");
    };
    const SAMPLES: &str = "2 samples left out: no words of the dictionary read them so";
    let left_out = |n| format!("{n} words left out: no code for them, a key the layout lacks, or all on one key");

    let got = glided(&words, &[]);
    right(&got, 2, "100.0%");
    assert_eq!(got[1], SAMPLES);
    // 日 and 期 are no words of the dictionary's, so glided a syllable at a time they are missed
    right(&glided(&words, &["--syllables", "1"]), 4, "50.0%");
    let got = glided(&words, &["--keys", "nine", "--fuzzy", "off"]);
    right(&got, 2, "100.0%");
    assert_eq!(got[1], "first in a nine-key session, fuzzy off: 100.00% (2)");
    // 微软 types ing with ;, no key a glide crosses
    let bright = d.write("ming.data", pinyin_of(&[("明", "ming"), ("了", "le")]));
    let got = glided_on(&bright, &ming, &["--syllables", "1", "--shuangpin", "MS"]);
    right(&got, 1, "100.0%");
    assert_eq!(got[1], left_out(1));
    // a table's codes: 期 by its own, 日 has none, 王's gggg is on one key
    let got = glided(&words, &["--syllables", "1", "--table", &table]);
    right(&got, 2, "100.0%");
    assert_eq!(got[1..3], [left_out(2), SAMPLES.to_string()]);
}

fn pinyin_of(words: &[(&str, &str)]) -> Vec<u8> {
    let mut b = PinyinBuilder::new(&["base".into()]).unwrap();
    b.model.unigram("<unk>", -7.0, 0.0).unwrap();
    for (word, reading) in words {
        b.model.unigram(word, -3.0, 0.0).unwrap();
        b.entry(word, reading.split(' ').map(|s| syllables().id(s)).collect(), 0.0, 0).unwrap();
    }
    b.build(&[]).unwrap()
}

#[test]
fn a_glided_sample_is_cut_into_the_syllables_its_words_have() {
    let d = Data::new();
    // keneng is ken eng by the longest syllable first, xiane xian e; 先 before 西安 too, by which 恶 cannot be reached
    let words = [("可能", "ke neng"), ("肯", "ken"), ("西安", "xi an"), ("恶", "e"), ("先", "xian"), ("很", "hen")];
    let data = d.write("cuts.data", pinyin_of(&words));
    let set = d.write("set.tsv", "henkeneng\t很可能\tt\nxiane\t西安恶\tt\n");
    let got = lines(&d.run(&["pinyin-glide", &data, &set, "--wobble", "0", "--misses", &d.path("missed")]).unwrap());
    // 很, 可能 and 西安 (恶's one key is no glide)
    assert!(got[1].starts_with("wobble  3  100.0%"), "{got:?}");
    assert_eq!(got[2], "1 words left out: no code for them, a key the layout lacks, or all on one key");
}
