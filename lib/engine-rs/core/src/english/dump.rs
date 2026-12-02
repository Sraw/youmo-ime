// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! English suggestions as lines, the format ime-eval's `english-dump` writes for the Kotlin engine: the two
//! engines' outputs compare byte for byte (`parity/english/`, specs/rust-engine.md).
//!
//! An input list is a script. A line is keys to read: `keys`, then optionally a tab and the text before the
//! cursor (read by `EnglishText.context`), a tab and a touch per key (`Touch` text, `-` for none,
//! space-separated), a tab and asks (space-separated): `p<n>` that many predictions, `c` the autocorrection, `n`
//! the autocorrection of a name. A line `~x,y,...` is a glide's path, optionally a tab and the text before. A line
//! starting with `@` sets how what follows is read, and is echoed: `@exact` and `@start` (the text before is from a
//! field's start) with `on` or `off`; `@limit <n>`; `@legal <cost>` (the typed keys' legal slip); `@correction
//! <cost>`; `@costs` and `@weights` with `name=value,...` or `-`; `@keys` with `nine`, `nine:<8 groups>` or `-`
//! (the nine keys); `@glide` with `qwerty`, `nine` or `nine:<8 groups>`.

use super::autocorrect::{Autocorrect, MAX_CORRECTION};
use super::data::{EnglishData, key};
use super::decoder::{EnglishDecoder, Suggestion, TypingCosts};
use super::glide_decoder::GlideDecoder;
use super::misspellings::misspellings;
use super::nine_key_words::{NineFound, NineKeyWords};
use super::text::context;
use super::typed_keys::TypedKeys;
use crate::data::NgramModel;
use crate::glide::{GlideLayout, Weights};
use crate::pinyin::{NineKeyLetters, Touch};
use std::fmt::Write;

type Decoder<'d, 'a> = EnglishDecoder<'d, 'a, &'d NgramModel<'a>>;

/// ime-eval's `EnglishDump.run`: the script's lines read as its settings say.
pub fn run(data: &EnglishData, script: &[&str], out: &mut String) {
    let mut config = Config::default();
    let mut inputs: Vec<&str> = Vec::new();
    for &line in script.iter().filter(|l| !l.is_empty()) {
        if let Some(directive) = line.strip_prefix('@') {
            read(data, &config, &inputs, out);
            inputs.clear();
            config.set(directive);
            let _ = writeln!(out, "{line}");
        } else {
            inputs.push(line);
        }
    }
    read(data, &config, &inputs, out);
}

#[derive(Clone)]
struct Config {
    exact: bool,
    start: bool,
    limit: usize,
    legal: f32,
    correction: f32,
    costs: TypingCosts,
    keys: Option<String>,
    glide: String,
    weights: Weights,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            exact: false,
            start: true,
            limit: 10,
            legal: 0.0,
            correction: MAX_CORRECTION,
            costs: TypingCosts::default(),
            keys: None,
            glide: "qwerty".into(),
            weights: Weights::default(),
        }
    }
}

fn pairs(arg: &str) -> Vec<(&str, f32)> {
    if arg == "-" {
        return Vec::new();
    }
    arg.split(',')
        .map(|p| {
            let (name, value) = p.split_once('=').expect("name=value");
            (name, value.parse().expect("a number"))
        })
        .collect()
}

impl Config {
    fn set(&mut self, directive: &str) {
        let (name, arg) = directive.split_once(' ').unwrap_or((directive, ""));
        match name {
            "exact" => self.exact = arg == "on",
            "start" => self.start = arg == "on",
            "limit" => self.limit = arg.parse().expect("a limit"),
            "legal" => self.legal = arg.parse().expect("a cost"),
            "correction" => self.correction = arg.parse().expect("a cost"),
            "keys" => self.keys = (arg != "-").then(|| arg.to_string()),
            "glide" => self.glide = arg.to_string(),
            "costs" => self.costs = costs(arg),
            "weights" => self.weights = weights(arg),
            _ => panic!("no setting @{name}"),
        }
    }
}

fn costs(arg: &str) -> TypingCosts {
    let mut c = TypingCosts::default();
    for (name, v) in pairs(arg) {
        match name {
            "near" => c.near = v,
            "far" => c.far = v,
            "missed" => c.missed = v,
            "extra" => c.extra = v,
            "swapped" => c.swapped = v,
            "repeated" => c.repeated = v,
            "limit" => c.limit = v,
            "complete" => c.complete = v,
            "completeLimit" => c.complete_limit = v,
            "completeFrom" => c.complete_from = v as usize,
            _ => panic!("no cost {name}"),
        }
    }
    c
}

fn weights(arg: &str) -> Weights {
    let mut w = Weights::default();
    for (name, v) in pairs(arg) {
        match name {
            "near" => w.near = v,
            "ends" => w.ends = v,
            "shape" => w.shape = v,
            "proximity" => w.proximity = v,
            "edges" => w.edges = v,
            "corner" => w.corner = v,
            "turn" => w.turn = v,
            _ => panic!("no weight {name}"),
        }
    }
    w
}

fn letters(name: &str) -> NineKeyLetters {
    match name.strip_prefix("nine:") {
        Some(groups) => NineKeyLetters::of(&groups.split(',').collect::<Vec<_>>()),
        None if name == "nine" => NineKeyLetters::standard().clone(),
        None => panic!("no keyboard {name}"),
    }
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn read(data: &EnglishData, config: &Config, inputs: &[&str], out: &mut String) {
    if inputs.is_empty() {
        return;
    }
    let model = &data.model;
    let nine =
        config.keys.as_deref().map(|k| NineKeyWords::new(data, &letters(k), NineKeyWords::<&NgramModel>::SLIP, model));
    let typed = Decoder::new(data, config.costs, None, None, config.legal, model);
    let layout =
        if config.glide == "qwerty" { GlideLayout::qwerty() } else { GlideLayout::nine_keys(&letters(&config.glide)) };
    let mut glider = GlideDecoder::new(data, model, config.weights);
    for line in inputs {
        let fields: Vec<&str> = line.split('\t').collect();
        let before = utf16(fields.get(1).copied().unwrap_or(""));
        let words = context(&before, config.start);
        let decoder = nine.as_ref().map_or(&typed, |n| &n.decoder);
        let ctx = decoder.context(&words);
        let _ = writeln!(out, "#{line}\nX\t{}\t{ctx}", words.join(" "));
        if let Some(path) = fields[0].strip_prefix('~') {
            let path: Vec<f32> =
                path.split(',').filter(|p| !p.is_empty()).map(|p| p.parse().expect("a point")).collect();
            for (i, s) in glider.decode(&path, &layout, ctx, config.limit).iter().enumerate() {
                let _ = writeln!(
                    out,
                    "G\t{i}\t{}\t{}\t{:08x}\t{:08x}",
                    data.word(s.word),
                    s.word,
                    s.lm.to_bits(),
                    s.cost.to_bits()
                );
            }
            let _ = writeln!(out, "K\t{}", glider.last_steps);
            continue;
        }
        let input = utf16(fields[0]);
        let keys = if nine.is_some() { NineKeyWords::<&NgramModel>::keys(&input) } else { key(&input) };
        let touches = key_touches(&input, fields.get(2).copied().unwrap_or(""));
        let found = decoder.suggest(&keys, ctx, config.limit, config.exact, touches.as_deref());
        write_found(data, &found, out);
        if let Some(n) = &nine {
            write_nine(data, n, &found, &input, out);
        }
        for ask in fields.get(3).copied().unwrap_or("").split(' ').filter(|a| !a.is_empty()) {
            asked(data, config, decoder, ask, (&input, &keys), &found, ctx, out);
        }
    }
}

// as the session hands them: through TypedKeys, so an apostrophe's tap is dropped
fn key_touches(input: &[u16], field: &str) -> Option<Vec<Option<Touch>>> {
    let mut typed = TypedKeys::default();
    let taps: Vec<Option<Touch>> = if field.is_empty() {
        vec![None; input.len()]
    } else {
        field.split(' ').map(|t| if t == "-" { None } else { Some(Touch::parse(t).expect("a touch")) }).collect()
    };
    assert_eq!(taps.len(), input.len(), "a touch per key");
    for (&c, t) in input.iter().zip(taps) {
        typed.append(c, false, t);
    }
    typed.key_touches()
}

fn write_found(data: &EnglishData, found: &[Suggestion], out: &mut String) {
    for (i, s) in found.iter().enumerate() {
        let _ = writeln!(
            out,
            "S\t{i}\t{}\t{}\t{:08x}\t{:08x}\t{}",
            data.word(s.word),
            s.word,
            s.lm.to_bits(),
            s.cost.to_bits(),
            u8::from(s.completes)
        );
    }
}

// the nine keys' list as the session orders and cases it, and its first letters
fn write_nine<S>(data: &EnglishData, nine: &NineKeyWords<S>, found: &[Suggestion], input: &[u16], out: &mut String)
where
    S: super::EnglishScorer,
{
    let words: Vec<NineFound> = found
        .iter()
        .map(|s| NineFound { text: data.word_utf16(s.word), score: s.score(), completes: s.completes })
        .collect();
    out.push('O');
    for w in NineKeyWords::<S>::ordered(words, input) {
        let _ = write!(out, "\t{}", String::from_utf16_lossy(&NineKeyWords::<S>::in_case(&w, input, &[])));
    }
    let _ = writeln!(out, "\nF\t{}", String::from_utf16_lossy(&nine.first_letters(input, &[])));
}

fn asked(
    data: &EnglishData,
    config: &Config,
    decoder: &Decoder,
    ask: &str,
    (input, keys): (&[u16], &[u16]),
    found: &[Suggestion],
    ctx: i64,
    out: &mut String,
) {
    match ask.as_bytes()[0] {
        b'p' => {
            let limit = ask[1..].parse().expect("a limit");
            for (i, s) in decoder.predict(ctx, limit).iter().enumerate() {
                let _ = writeln!(out, "P\t{i}\t{}\t{}\t{:08x}", data.word(s.word), s.word, s.lm.to_bits());
            }
        }
        b'c' | b'n' => {
            let a = Autocorrect::new(config.correction, misspellings());
            let made = a.of(data, input, keys, found, ctx, ask == "n");
            let _ = writeln!(out, "C\t{}", made.as_deref().unwrap_or("-"));
        }
        _ => panic!("no ask {ask}"),
    }
}
