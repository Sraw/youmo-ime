// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::*;
use crate::user::dictionary_file::DictionaryFile;
use std::sync::atomic::AtomicUsize;

const NONE: &dyn Fn(&[u16], &[i32]) -> bool = &|_, _| false;
// a run of a few words and files of a few numbers: every stream spills
const TINY: Budget = Budget { units: 24, words: 5, stream: 16 };

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let path =
            std::env::temp_dir().join(format!("youmo-compile-{}-{}", std::process::id(), N.fetch_add(1, Relaxed)));
        std::fs::create_dir_all(&path).unwrap();
        Scratch(path)
    }

    fn dest(&self) -> PathBuf {
        self.0.join("d.ymd")
    }

    fn files(&self) -> Vec<String> {
        let files = std::fs::read_dir(&self.0).unwrap();
        files.map(|f| f.unwrap().file_name().to_string_lossy().into_owned()).collect()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn u16s(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn ids(reading: &str) -> Vec<i32> {
    reading.split('\'').map(|s| syllables().id(s)).collect()
}

fn small(names: &[&str], dest: &Path) -> Compiler {
    Compiler { budget: TINY, ..Compiler::beside(names, dest) }
}

// numbers that look random and are the same at every run
struct Draw(u64);

impl Draw {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % n
    }
}

fn random_sources(draw: &mut Draw, words: usize) -> Vec<Vec<String>> {
    const SPELLED: [&str; 7] = ["a", "shi", "you", "zhong", "guo", "ren", "zhuang"];
    const WEIGHTS: [&str; 8] = ["", " 0", " 0.5", " 12", " -3", " 1e-30", " 0.25", " x"];
    (0..1 + draw.below(3))
        .map(|_| {
            let line = |draw: &mut Draw| {
                let n = [1, 2, 3, 8, 16, 32][draw.below(6)];
                let few = 1 + draw.below(7);
                let text: String =
                    (0..n).map(|_| char::from_u32(0x4e00 + draw.below(few * 3) as u32).unwrap()).collect();
                let reading: Vec<&str> = (0..n).map(|_| SPELLED[draw.below(few)]).collect();
                format!("{text} {}{}", reading.join("'"), WEIGHTS[draw.below(8)])
            };
            (0..words).map(|_| line(draw)).collect()
        })
        .collect()
}

#[test]
fn a_compile_that_spills_to_the_disk_makes_the_same_file() {
    let scratch = Scratch::new();
    let mut draw = Draw(7);
    let in_base = |text: &[u16], path: &[i32]| (text[0] as usize + path.len()).is_multiple_of(3);
    for words in [0, 1, 4, 5, 6, 40, 400] {
        let sources = random_sources(&mut draw, words);
        let sources: Vec<Vec<&str>> = sources.iter().map(|s| s.iter().map(String::as_str).collect()).collect();
        let sources: Vec<&[&str]> = sources.iter().map(Vec::as_slice).collect();
        let names = &["a", "b", "c"][..sources.len()];
        let whole = compile(&sources, "s", "b", &in_base, names).unwrap();
        let mut spilled = small(names, &scratch.dest());
        for (i, s) in sources.iter().enumerate() {
            s.iter().for_each(|l| spilled.line(i, l).unwrap());
        }
        assert!(words < 6 || !spilled.runs.is_empty(), "{words} words");
        let made = spilled.finish("s", "b", &in_base, &mut |_| true).unwrap();
        assert_eq!(made, Made { words: whole.words, in_base: whole.in_base, unread: whole.unread });
        assert!(std::fs::read(scratch.dest()).unwrap() == whole.bytes, "{words} words");
        assert_eq!(scratch.files(), ["d.ymd"]);
        DictionaryFile::open(&whole.bytes, true).unwrap();
    }
}

#[test]
fn what_is_held_of_the_words_read_stays_within_the_budget() {
    let scratch = Scratch::new();
    let mut c = small(&["a"], &scratch.dest());
    for i in 0..500u32 {
        let text: String = (0..8).map(|k| char::from_u32(0x4e00 + i * 7 + k).unwrap()).collect();
        c.line(0, &format!("{text} {}", ["de"; 8].join("'"))).unwrap();
        assert!(c.words.units.len() <= TINY.units && c.words.words.len() <= TINY.words);
    }
    assert!(c.runs.len() > 50 && c.runs.iter().all(|r| r.held.capacity() == 0));
    drop(c);
    assert_eq!(scratch.files(), Vec::<String>::new());
}

#[test]
fn a_compile_cancelled_at_any_step_keeps_the_file_that_was_there_and_leaves_nothing_else() {
    let scratch = Scratch::new();
    std::fs::write(scratch.dest(), "before").unwrap();
    let make = |stop: usize| {
        let mut c = small(&["a"], &scratch.dest());
        for i in 0..40u32 {
            c.line(0, &format!("{} shi 0.5", char::from_u32(0x4e00 + i).unwrap())).unwrap();
        }
        let mut told = Vec::new();
        let made = c.finish("", "", NONE, &mut |share| {
            told.push(share);
            told.len() != stop
        });
        (made, told)
    };
    // counted on a run elsewhere, none stopped
    let steps = {
        let elsewhere = Scratch::new();
        let mut c = small(&["a"], &elsewhere.dest());
        c.line(0, "好 hao").unwrap();
        let mut told = Vec::new();
        c.finish("", "", NONE, &mut |share| {
            told.push(share);
            true
        })
        .unwrap();
        assert!(told.is_sorted() && told[0] == 0.0 && told.last() == Some(&WRITTEN));
        told.len()
    };
    for stop in 1..=steps {
        let (made, told) = make(stop);
        assert_eq!(made, Err(CompileError(CANCELLED.into())), "stopped at {told:?}");
        assert_eq!(std::fs::read(scratch.dest()).unwrap(), b"before");
        assert_eq!(scratch.files(), ["d.ymd"]);
    }
    make(0).0.unwrap();
    assert_ne!(std::fs::read(scratch.dest()).unwrap(), b"before");
}

#[test]
fn what_a_killed_compile_left_is_not_read_by_the_next() {
    let scratch = Scratch::new();
    let left = scratch.0.join(".d.ymd.build");
    std::fs::create_dir(&left).unwrap();
    for n in 0..20 {
        std::fs::write(left.join(n.to_string()), [0xff; 64]).unwrap();
    }
    let lines: Vec<String> = (0..40u32).map(|i| format!("{} shi", char::from_u32(0x4e00 + i).unwrap())).collect();
    let mut c = small(&["a"], &scratch.dest());
    lines.iter().for_each(|l| c.line(0, l).unwrap());
    c.finish("", "", NONE, &mut |_| true).unwrap();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    assert!(std::fs::read(scratch.dest()).unwrap() == compile(&[&lines], "", "", NONE, &["a"]).unwrap().bytes);
    assert_eq!(scratch.files(), ["d.ymd"]);
}

#[test]
fn source_names_past_the_headers_room_fail_the_compile_and_the_file_there_stays() {
    let scratch = Scratch::new();
    std::fs::write(scratch.dest(), "before").unwrap();
    let names = ["名".repeat(20_000), "字".repeat(20_000)];
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut c = Compiler::beside(&names, &scratch.dest());
    c.line(0, "优美 you'mei").unwrap();
    let e = c.finish("", "", NONE, &mut |_| true).unwrap_err();
    assert!(e.0.starts_with("dictionary header: "), "{e}");
    assert_eq!(std::fs::read(scratch.dest()).unwrap(), b"before");
    assert_eq!(scratch.files(), ["d.ymd"]);
}

fn scores(sources: &[&[&str]]) -> Vec<f32> {
    let made = compile(sources, "", "", NONE, &vec!["n"; sources.len()]).unwrap().bytes;
    let d = DictionaryFile::open(&made, true).unwrap();
    let line = |l: &str| {
        let fields: Vec<&str> = l.split(' ').collect();
        d.score(d.find(&u16s(fields[0]), &ids(fields[1])))
    };
    sources.iter().flat_map(|s| s.iter().map(|l| line(l))).collect()
}

#[test]
fn weights_read_as_their_sources_kind_and_the_best_scores_nothing_off() {
    type Row<'a> = (&'a str, &'a [&'a [&'a str]], &'a [f32]);
    let rows: [Row; 8] = [
        ("log10", &[&["好 hao -3", "坏 huai -5"]], &[0.0, -2.0]),
        ("none, however written", &[&["好 hao", "坏 huai 0", "幽默 you'mo 0.0"]], &[0.0, 0.0, 0.0]),
        ("counts", &[&["好 hao 12.0", "坏 huai 120"]], &[-1.0, 0.0]),
        ("probabilities", &[&["好 hao 0.1", "坏 huai 0.01"]], &[0.0, -1.0]),
        ("mixed signs are none", &[&["好 hao -3", "坏 huai 5"]], &[0.0, 0.0]),
        (
            "each source against its own best, a word of two its better",
            &[&["行 xing 10", "好 hao 1000"], &["行 xing 1", "坏 huai 0.1"]],
            &[0.0, 0.0, 0.0, -1.0],
        ),
        ("a word listed twice its best", &[&["行 xing 0.001", "行 xing 0.1", "好 hao 1"]], &[-1.0, -1.0, 0.0]),
        (
            "one without a weight the least any source ranks",
            &[&["好 hao 0.5", "号 hao 0.005", "浩 hao 0.0"], &["豪 hao 0"]],
            &[0.0, -2.0, -2.0, -2.0],
        ),
    ];
    for (why, sources, expected) in rows {
        let got = scores(sources);
        let near = got.iter().zip(expected).all(|(a, b)| (a - b).abs() < 1e-5);
        assert!(got.len() == expected.len() && near, "{why}: {got:?}");
    }
}

#[test]
fn a_reading_past_its_cap_keeps_the_best_ranked_not_the_first() {
    let text = |i: usize| -> String {
        [0x4e00 + i % 20_000, 0x4e00 + i / 20_000].iter().map(|&c| char::from_u32(c as u32).unwrap()).collect()
    };
    let n = MAX_PER_READING + 100;
    let lines: Vec<String> = (0..n).map(|i| format!("{} shi'shi {}", text(i), i + 1)).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let made = compile(&[&lines], "", "", NONE, &["a"]).unwrap();
    assert_eq!((made.words, made.unread), (MAX_PER_READING as i32, 100));
    let d = DictionaryFile::open(&made.bytes, true).unwrap();
    let has = |i: usize| d.find(&u16s(&text(i)), &ids("shi'shi")) >= 0;
    assert!(!has(0) && !has(99) && has(100) && has(n - 1));
}

#[test]
fn more_scores_than_codes_tell_apart_go_linear_within_half_a_step() {
    const READINGS: [&str; 8] = ["shi", "you", "mo", "zhong", "guo", "ren", "hao", "de"];
    let text = |i: usize| -> String {
        [0x4e00 + i % 20_000, 0x4e00 + i / 20_000].iter().map(|&c| char::from_u32(c as u32).unwrap()).collect()
    };
    for (n, kind) in [(MAX_CODES, SCORES_BOOK), (MAX_CODES + 1, SCORES_LINEAR)] {
        let weight = |i: usize| (i + 1) as f32 / n as f32;
        let line = |i: usize| format!("{} {}'shi {}", text(i), READINGS[i % 8], weight(i));
        let lines: Vec<String> = (0..n).map(line).collect();
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        let made = compile(&[&lines], "", "", NONE, &["a"]).unwrap().bytes;
        let meta = DataFile::open(&made, KIND_USER_DICTIONARY, VERSION, true).unwrap().meta(file::META).unwrap();
        assert_eq!(meta["scores"], kind.to_string(), "{n} scores");
        let d = DictionaryFile::open(&made, true).unwrap();
        let half = if kind == SCORES_BOOK { 0.0 } else { (n as f32).log10() / CODE_MASK as f32 / 2.0 };
        for i in (0..n).step_by(97).chain([n - 1]) {
            let score = d.score(d.find(&u16s(&text(i)), &ids(&format!("{}'shi", READINGS[i % 8]))));
            assert!((score - weight(i).log10()).abs() <= half + 2e-6, "{n} scores, word {i}: {score}");
        }
    }
}
