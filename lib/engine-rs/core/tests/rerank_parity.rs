// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Kotlin sentence reranker's answers (`parity/rerank`, recorded by ime-eval's RerankParityTest), held to the
//! Rust one's: the float formulas' bits, why a file does not load, and a script of scorers, rerankers and gated
//! pickers over two made-up models, each score's bits and each pick.

use std::collections::HashMap;
use std::path::PathBuf;
use youmo_engine::rerank::kernel::{exp_f, gelu_f, log_f, log_sum_f, quantize};
use youmo_engine::rerank::reranker::{GatedPicker, LIMIT, LargeHandle, Reranker, SentencePicker, WEIGHT};
use youmo_engine::rerank::{Scorer, SentenceModel};
use youmo_engine::text::{Text, u16s};

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/rerank").join(name)
}

/// As RerankParityTest's `Texts.bits`: NaN's payload is no answer.
fn bits(f: f32) -> String {
    if f.is_nan() { "nan".into() } else { format!("{:08x}", f.to_bits()) }
}

fn float(s: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(s, 16).unwrap())
}

fn unesc(s: &str) -> Text {
    let mut out = Vec::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.extend(c.encode_utf16(&mut [0; 2]).iter());
            continue;
        }
        match chars.next().unwrap() {
            't' => out.push(9),
            'n' => out.push(10),
            'r' => out.push(13),
            'u' => {
                let hex: String = chars.by_ref().take(4).collect();
                out.push(u16::from_str_radix(&hex, 16).unwrap());
            }
            e => out.extend(e.encode_utf16(&mut [0; 2]).iter()),
        }
    }
    out
}

fn esc(s: &[u16]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if (0xD800..0xDC00).contains(&c) && i + 1 < s.len() && (0xDC00..0xE000).contains(&s[i + 1]) {
            out.push_str(&String::from_utf16(&s[i..i + 2]).unwrap());
            i += 2;
            continue;
        }
        match c {
            0x5c => out.push_str("\\\\"),
            9 => out.push_str("\\t"),
            10 => out.push_str("\\n"),
            13 => out.push_str("\\r"),
            _ if (0xD800..0xE000).contains(&c) || c < 0x20 => out.push_str(&format!("\\u{c:04x}")),
            _ => out.push(char::from_u32(c as u32).unwrap()),
        }
        i += 1;
    }
    out
}

/// Each line's input replayed, its result compared with the recorded one.
fn check(name: &str, mut run: impl FnMut(&[&str]) -> String) {
    let text = std::fs::read_to_string(parity(name)).unwrap();
    for (n, line) in text.lines().filter(|l| !l.is_empty()).enumerate() {
        let (input, expected) = line.split_once("\t=\t").unwrap();
        let fields: Vec<&str> = input.split('\t').collect();
        assert_eq!(run(&fields), expected, "{name} line {}: {input}", n + 1);
    }
}

#[test]
fn rust_formulas_give_the_kotlin_bits() {
    check("functions.tsv", |f| {
        let args: Vec<f32> = f[1].split(',').filter(|s| !s.is_empty()).map(float).collect();
        match f[0] {
            "exp" => bits(exp_f(args[0])),
            "gelu" => bits(gelu_f(args[0])),
            "log" => bits(log_f(args[0])),
            "logsum" => bits(log_sum_f(&args)),
            _ => {
                let mut q = vec![0i8; args.len()];
                let scale = quantize(&args, &mut q);
                format!("{}\t{}", bits(scale), q.iter().map(i8::to_string).collect::<Vec<_>>().join(","))
            }
        }
    });
}

#[test]
fn rust_loads_what_kotlin_loads() {
    check("loads.tsv", |f| {
        let bytes: Vec<u8> =
            (0..f[1].len() / 2).map(|i| u8::from_str_radix(&f[1][2 * i..2 * i + 2], 16).unwrap()).collect();
        match SentenceModel::load(&bytes, false) {
            Ok(m) => format!("ok\t{}\t{}\t{}", m.window(), esc(&m.license), esc(&m.attribution)),
            Err(e) => format!("error\t{}", esc(&u16s(&e.0))),
        }
    });
}

enum Picker<'m> {
    Reranker(Reranker<'m, 'm>),
    Gated(Box<GatedPicker<'m, 'm, Option<Reranker<'m, 'm>>>>),
}

impl<'m> Picker<'m> {
    fn picker(&mut self) -> &mut dyn SentencePicker {
        match self {
            Picker::Reranker(r) => r,
            Picker::Gated(g) => g.as_mut(),
        }
    }
}

/// RerankParityTest's `Script`.
struct Script<'m> {
    models: &'m HashMap<String, SentenceModel<'m>>,
    scorers: HashMap<String, Scorer<'m, 'm>>,
    pickers: HashMap<String, Picker<'m>>,
}

fn texts(f: &[&str], from: usize, n: usize) -> Vec<Text> {
    (from..from + n).map(|i| unesc(f[i])).collect()
}

impl<'m> Script<'m> {
    fn gated(&self, f: &[&str]) -> GatedPicker<'m, 'm, Option<Reranker<'m, 'm>>> {
        let small = Reranker::new(&self.models[f[2]], WEIGHT, LIMIT);
        let large = self.models.get(f[3]).map(|m| Reranker::new(m, WEIGHT, LIMIT));
        match f[4] {
            "full" => GatedPicker::of(small, large, false),
            "nine" => GatedPicker::of(small, large, true),
            custom => {
                let p: Vec<&str> = custom.split(',').collect();
                GatedPicker::new(small, large, float(p[0]), p[1].parse().unwrap(), p[2] == "1")
            }
        }
    }

    fn scorer(&self, f: &[&str]) -> Scorer<'m, 'm> {
        let model = &self.models[f[2]];
        let limit = if f[4] == "-" { model.kept_limit() } else { f[4].parse().unwrap() };
        Scorer::new(model, f[3].parse().unwrap(), limit, f[5] == "1")
    }

    fn pick(&mut self, f: &[&str]) -> String {
        let n: usize = f[3].parse().unwrap();
        let readings = texts(f, 4, n);
        let scores: Vec<f32> = f[4 + n..4 + 2 * n].iter().map(|s| float(s)).collect();
        let picker = self.pickers.get_mut(f[1]).unwrap();
        let i = picker.picker().pick(&unesc(f[2]), &readings, &scores);
        match picker {
            Picker::Gated(g) => format!("{i}\t{}", g.escalations()),
            Picker::Reranker(_) => i.to_string(),
        }
    }

    fn run(&mut self, f: &[&str]) -> String {
        match f[0] {
            "model" => {
                let m = &self.models[f[1]];
                format!("{}\t{}\t{}", m.window(), esc(&m.license), esc(&m.attribution))
            }
            "encode" => self.models[f[1]].encode(&unesc(f[2])).iter().map(u32::to_string).collect::<Vec<_>>().join(","),
            "scorer" => {
                let s = self.scorer(f);
                self.scorers.insert(f[1].into(), s);
                "ok".into()
            }
            "score" => {
                let n: usize = f[4].parse().unwrap();
                let scorer = self.scorers.get_mut(f[1]).unwrap();
                let scores = scorer.score(&unesc(f[3]), &texts(f, 5, n), f[2] == "1");
                scores.iter().map(|&s| bits(s)).collect::<Vec<_>>().join(",")
            }
            "prewarm" => {
                let context = unesc(f[2]);
                match self.scorers.get_mut(f[1]) {
                    Some(s) => s.prewarm(&context),
                    None => self.pickers.get_mut(f[1]).unwrap().picker().prewarm(&context),
                }
                "ok".into()
            }
            "readNext" => {
                self.scorers.get_mut(f[1]).unwrap().read_next(&unesc(f[2]), || false);
                "ok".into()
            }
            "reranker" => {
                let r = Reranker::new(&self.models[f[2]], float(f[3]), f[4].parse().unwrap());
                self.pickers.insert(f[1].into(), Picker::Reranker(r));
                "ok".into()
            }
            "gated" => {
                let g = self.gated(f);
                self.pickers.insert(f[1].into(), Picker::Gated(Box::new(g)));
                "ok".into()
            }
            "pick" => self.pick(f),
            op => panic!("no op {op}"),
        }
    }
}

#[test]
fn rust_scores_and_picks_as_kotlin_does() {
    let text = std::fs::read_to_string(parity("script.tsv")).unwrap();
    let files: Vec<(String, String, bool)> = text
        .lines()
        .map(|l| l.split('\t').collect::<Vec<_>>())
        .filter(|f| f[0] == "model")
        .map(|f| (f[1].to_string(), f[2].to_string(), f[3] == "1"))
        .collect();
    let bytes: Vec<Vec<u8>> = files.iter().map(|(_, file, _)| std::fs::read(parity(file)).unwrap()).collect();
    let models: HashMap<String, SentenceModel> = files
        .iter()
        .zip(&bytes)
        .map(|((name, _, unpack), b)| (name.clone(), SentenceModel::load(b, *unpack).unwrap()))
        .collect();
    let mut script = Script { models: &models, scorers: HashMap::new(), pickers: HashMap::new() };
    check("script.tsv", |f| script.run(f));
}

/// The chain read ahead changes the time only: scores after it are those of a scorer that never read ahead.
#[test]
fn reading_ahead_changes_no_score() {
    let bytes = std::fs::read(parity("model-a.safetensors")).unwrap();
    let model = SentenceModel::load(&bytes, false).unwrap();
    let mut ahead = Scorer::new(&model, 8, model.kept_limit(), true);
    let mut plain = Scorer::new(&model, 8, model.kept_limit(), false);
    let text = u16s(
        "的一是不了人我在有他这中大来上国个到说们为子和你地出道也时年得就那要下以生会自着去之过家学对可里后小么心多天而能好都然没日于",
    );
    let readings = [u16s("我们"), u16s("我在"), u16s("你好")];
    for end in (1..text.len()).step_by(3) {
        let context = &text[..end];
        ahead.prewarm(context);
        ahead.read_next(context, || false);
        let a = ahead.score(context, &readings, true);
        let p = plain.score(context, &readings, true);
        assert_eq!(
            a.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
            p.iter().map(|s| s.to_bits()).collect::<Vec<_>>()
        );
    }
}

/// A reranker reading ahead leaves the prewarm's reading to the owner, a step at a time, and picks the same.
#[test]
fn a_reranker_reading_ahead_leaves_it_to_the_owner() {
    let bytes = std::fs::read(parity("model-a.safetensors")).unwrap();
    let model = SentenceModel::load(&bytes, false).unwrap();
    let (mut ahead, reading) = Reranker::ahead(&model, WEIGHT, LIMIT);
    let mut plain = Reranker::new(&model, WEIGHT, LIMIT);
    let text = u16s(
        "的一是不了人我在有他这中大来上国个到说们为子和你地出道也时年得就那要下以生会自着去之过家学对可里后小么心多天而能好都然没日于",
    );
    let readings = [u16s("我们"), u16s("我在"), u16s("你好")];
    let scores = [-2.0, -2.1, -2.5];
    let reading = reading.upgrade().expect("kept by the reranker");
    for end in (1..text.len()).step_by(7) {
        let context = &text[..end];
        ahead.prewarm(context);
        plain.prewarm(context);
        // stopped at once: the context read, the next chain left for another call
        let mut calls = 0;
        let left = reading.borrow_mut().read_ahead(&mut || {
            calls += 1;
            true
        });
        assert!(left && calls == 1);
        assert!(!reading.borrow_mut().read_ahead(&mut || false), "all read");
        assert!(!reading.borrow_mut().read_ahead(&mut || false), "nothing asked since");
        assert_eq!(ahead.pick(context, &readings, &scores), plain.pick(context, &readings, &scores));
    }
    ahead.prewarm(&text);
    reading.borrow_mut().stop_reading();
    assert!(!reading.borrow_mut().read_ahead(&mut || false), "given up");
    drop(reading);
    let (r, handle) = Reranker::ahead(&model, WEIGHT, LIMIT);
    drop(r);
    assert!(handle.upgrade().is_none(), "the handle does not keep a reranker its session let go");
}

/// A large model that cannot be read leaves the small one's pick.
#[test]
fn an_unread_large_model_leaves_the_small_pick() {
    struct Unread;
    impl LargeHandle for Unread {
        fn get(&mut self) -> Option<&mut dyn SentencePicker> {
            None
        }
        fn loaded(&mut self) -> Option<&mut dyn SentencePicker> {
            None
        }
    }
    let bytes = std::fs::read(parity("model-a.safetensors")).unwrap();
    let model = SentenceModel::load(&bytes, false).unwrap();
    let readings = [u16s("我们"), u16s("我在")];
    let small = Reranker::new(&model, 0.4, 5).pick(&[], &readings, &[-3.0, -3.0]);
    let mut gated = GatedPicker::new(Reranker::new(&model, 0.4, 5), Unread, 100.0, 2, false);
    assert_eq!(gated.pick(&[], &readings, &[-3.0, -3.0]), small);
    assert_eq!(gated.escalations(), 0);
}
