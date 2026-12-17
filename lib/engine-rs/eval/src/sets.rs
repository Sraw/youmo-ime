// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The evaluation sets and the files a run's results go to.

use crate::{Result, ensure, fail};
use std::collections::HashMap;
use youmo_engine::pinyin::{Near, PinyinSegmenter, Segmenter, SyllableGraph, Touch};
use youmo_engine::user::source_text::java_float_string;

/// One thing a user types as [input] after [context], meaning [expected]; [taps] places across keys (NaN for none),
/// [touches] places for `touch_sim`. Every character of a set is in the BMP, so a char is a key or a UTF-16 unit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sample {
    pub input: String,
    pub expected: String,
    pub tag: String,
    pub context: String,
    pub taps: Option<Vec<f32>>,
    pub touches: Option<Vec<Option<Touch>>>,
}

impl Sample {
    pub fn typed(&self, input: impl Into<String>) -> Sample {
        Sample { input: input.into(), ..self.clone() }
    }
}

const NO_TOUCH: &str = "-";
const CONTEXT: usize = 3;
const PLACES: usize = 5;

/// `input<TAB>expected<TAB>tag[<TAB>context[<TAB>touches[<TAB>places]]]`, `-` for no place; `#` starts a comment line.
pub fn parse(text: &str) -> Result<Vec<Sample>> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        let empty = |(i, f): (usize, &&str)| f.is_empty() && (i != CONTEXT || fields.len() == CONTEXT + 1);
        ensure!(
            (3..=PLACES + 1).contains(&fields.len()) && !fields.iter().enumerate().any(empty),
            "line {}: expected input<TAB>expected<TAB>tag[<TAB>context[<TAB>touches[<TAB>places]]], got \"{line}\"",
            i + 1
        );
        let keys = fields[0].chars().count();
        let mut touches = fields.get(CONTEXT + 1).map(|t| touches(t)).transpose()?;
        if fields.len() > PLACES {
            touches = touches.filter(|t| t.iter().any(Option::is_some));
        }
        ensure!(
            touches.as_ref().is_none_or(|t| t.len() == keys),
            "line {}: a touch for each key of {}",
            i + 1,
            fields[0]
        );
        let taps = fields.get(PLACES).map(|t| t.split(' ').map(place).collect::<Result<Vec<f32>>>()).transpose()?;
        ensure!(taps.as_ref().is_none_or(|t| t.len() == keys), "line {}: a place for each key of {}", i + 1, fields[0]);
        let of = |i: usize| fields.get(i).copied().unwrap_or_default().to_string();
        out.push(Sample { input: of(0), expected: of(1), tag: of(2), context: of(3), taps, touches });
    }
    Ok(out)
}

fn place(text: &str) -> Result<f32> {
    if text == NO_TOUCH { Ok(f32::NAN) } else { text.parse().or_else(|_| fail(format!("no place: {text}"))) }
}

fn touches(text: &str) -> Result<Vec<Option<Touch>>> {
    let touch = |t| match Touch::parse(t) {
        None if t != NO_TOUCH => fail(format!("no touch: {t}")),
        read => Ok(read),
    };
    text.split(' ').map(touch).collect()
}

fn touch_text(t: &Touch) -> String {
    let four = |v: [f32; 4]| v.map(java_float_string).join(",");
    let near = t.near.iter().map(|n: &Near| {
        format!("|{},{}", char::from_u32(n.char as u32).unwrap_or_default(), four([n.nx, n.ny, n.nw, n.nh]))
    });
    four([t.dx, t.dy, t.width_dp, t.height_dp]) + &near.collect::<String>()
}

/// [s] as a line [parse] reads, its touches and places too.
pub fn line(s: &Sample) -> String {
    let mut after = String::new();
    let touches: Option<Vec<String>> = match (&s.touches, &s.taps) {
        (Some(t), _) => Some(t.iter().map(|t| t.as_ref().map_or(NO_TOUCH.into(), touch_text)).collect()),
        (None, Some(taps)) => Some(taps.iter().map(|_| NO_TOUCH.into()).collect()),
        (None, None) => None,
    };
    if let Some(t) = touches {
        after += &format!("\t{}", t.join(" "));
    }
    if let Some(taps) = &s.taps {
        let places: Vec<String> =
            taps.iter().map(|t| if t.is_nan() { NO_TOUCH.into() } else { java_float_string(*t) }).collect();
        after += &format!("\t{}", places.join(" "));
    }
    // an empty context with nothing after it is no field: [parse] reads an empty one only before the touches
    let context = if s.context.is_empty() && after.is_empty() { String::new() } else { format!("\t{}", s.context) };
    format!("{}\t{}\t{}{context}{after}", s.input, s.expected, s.tag)
}

/// What an engine did with one sample: its candidates for the whole input, best first, and each keystroke's time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunResult {
    pub input: String,
    pub candidates: Vec<String>,
    pub micros: Vec<i64>,
}

impl RunResult {
    /// `input<TAB>latency,...<TAB>candidate...`; tabs and newlines in a candidate become spaces.
    pub fn line(&self) -> String {
        let micros: Vec<String> = self.micros.iter().map(i64::to_string).collect();
        let mut out = format!("{}\t{}", self.input, micros.join(","));
        for c in &self.candidates {
            out.push('\t');
            out += &c.replace(['\t', '\r', '\n'], " ");
        }
        out
    }

    pub fn parse(text: &str) -> Result<Vec<RunResult>> {
        let mut out = Vec::new();
        for (i, line) in text.lines().enumerate().filter(|l| !l.1.trim().is_empty()) {
            let fields: Vec<&str> = line.split('\t').collect();
            let wrong = || format!("line {}: expected input<TAB>latencies[<TAB>candidates], got \"{line}\"", i + 1);
            ensure!(fields.len() >= 2, "{}", wrong());
            let micros =
                fields[1].split(',').filter(|m| !m.is_empty()).map(str::parse).collect::<std::result::Result<_, _>>();
            out.push(RunResult {
                input: fields[0].into(),
                candidates: fields[2..].iter().map(|c| c.to_string()).collect(),
                micros: micros.or_else(|_| fail(wrong()))?,
            });
        }
        Ok(out)
    }
}

pub const HALVES: [&str; 2] = ["tune", "held-out"];

/// A set split in two by expected text, so a sentence and the sets derived from it land in the same half.
pub fn half(sample: &Sample) -> &'static str {
    HALVES[pick(&sample.expected, 2)]
}

pub fn of_half(samples: Vec<Sample>, name: Option<&str>) -> Vec<Sample> {
    samples.into_iter().filter(|s| name.is_none_or(|n| half(s) == n)).collect()
}

/// One of [size] by [key]'s hash, the same every run.
pub fn pick(key: &str, size: usize) -> usize {
    youmo_zip::crc32_update(0, key.as_bytes()) as usize % size
}

/// A syllable of an exact reading and where it was typed: [length] letters from [at], separators not counted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Read {
    pub syllable: i32,
    pub at: usize,
    pub length: usize,
}

/// The syllables a full-pinyin sample was typed as, one per character of its expected text (`xian` for 先, `xi'an` for
/// 西安): the one exact cut of its input that [keep] allows, or None if there is none or several.
pub fn exact_reading(sample: &Sample, keep: impl Fn(i32) -> bool) -> Option<Vec<Read>> {
    thread_local!(static SEGMENTER: PinyinSegmenter<'static> = PinyinSegmenter::with_typos(false));
    let graph = SEGMENTER.with(|s| s.segment(&sample.input));
    cut(&graph, sample.expected.chars().count(), keep)
}

fn cut(graph: &SyllableGraph, count: usize, keep: impl Fn(i32) -> bool) -> Option<Vec<Read>> {
    let n = graph.end();
    // cuts of the input from an offset into k syllables, capped at 2; the last one found is kept
    let mut ways = vec![vec![(0u8, 0usize, 0i32); count + 1]; n + 1];
    ways[n][0].0 = 1;
    for at in (graph.start..n).rev() {
        for e in graph.edges(at).filter(|&e| graph.kind(e) == youmo_engine::pinyin::Kind::Syllable) {
            let matches = graph.matches(e);
            for i in (0..matches.syllables.len()).filter(|&i| matches.flags[i] == 0 && keep(matches.syllables[i])) {
                for k in 1..=count {
                    let on = ways[graph.to(e)][k - 1].0;
                    if on > 0 {
                        ways[at][k] = (2.min(ways[at][k].0 + on), graph.to(e), matches.syllables[i]);
                    }
                }
            }
        }
    }
    if ways[graph.start][count].0 != 1 {
        return None;
    }
    let mut at = graph.start;
    let read = (1..=count).rev().map(|k| {
        let (_, to, syllable) = ways[at][k];
        let read = Read { syllable, at, length: graph.text(at, to).len() };
        at = to;
        read
    });
    Some(read.collect())
}

/// The samples of [items] by [key], each key's in order, the keys as first met.
pub fn grouped<T, K: Clone + Eq + std::hash::Hash>(items: Vec<T>, key: impl Fn(&T) -> K) -> Vec<(K, Vec<T>)> {
    let mut at: HashMap<K, usize> = HashMap::new();
    let mut out: Vec<(K, Vec<T>)> = Vec::new();
    for item in items {
        let k = key(&item);
        let i = *at.entry(k.clone()).or_insert_with(|| {
            out.push((k, Vec::new()));
            out.len() - 1
        });
        out[i].1.push(item);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(input: &str, expected: &str) -> Sample {
        Sample { input: input.into(), expected: expected.into(), tag: "t".into(), ..Sample::default() }
    }

    #[test]
    fn a_line_reads_back_with_its_context_touches_and_places() {
        for line_ in [
            "ni\t你\tt",
            "ni\t你\tt\t前文",
            "ni\t你\tt\t\t0.1,-0.2,40.0,56.0|o,1.0,0.0,1.0,1.0 -",
            "ni\t你\tt\t前\t- -\t0.5 -",
        ] {
            assert_eq!(line(&parse(line_).unwrap()[0]), line_);
        }
        assert_eq!(parse("# a comment\n\nni\t你\tt\n").unwrap(), vec![sample("ni", "你")]);
        for (wrong, why) in [
            ("ni\t你", "line 1: expected input"),
            ("ni\t\tt", "line 1: expected input"),
            ("ni\t你\tt\t", "line 1: expected input"),
            ("ni\t你\tt\t\t-", "line 1: a touch for each key of ni"),
            ("ni\t你\tt\t\t- -\t0.5", "line 1: a place for each key of ni"),
            ("ni\t你\tt\t\tx -", "no touch: x"),
        ] {
            assert!(parse(wrong).unwrap_err().0.starts_with(why), "{wrong}");
        }
    }

    #[test]
    fn a_result_reads_back() {
        let r =
            RunResult { input: "ni".into(), candidates: vec!["你\t好".into(), "呢".into()], micros: vec![12, 7] };
        assert_eq!(r.line(), "ni\t12,7\t你 好\t呢");
        assert_eq!(RunResult::parse(&r.line()).unwrap()[0].candidates, ["你 好", "呢"]);
        assert_eq!(
            RunResult::parse("ni\t\n\n").unwrap(),
            vec![RunResult { input: "ni".into(), ..RunResult::default() }]
        );
        assert!(RunResult::parse("ni").is_err() && RunResult::parse("ni\tx").is_err());
    }

    #[test]
    fn the_exact_reading_has_a_syllable_a_character() {
        let spelled = |input: &str, expected: &str| {
            let read = exact_reading(&sample(input, expected), |_| true)?;
            let s = youmo_engine::pinyin::syllables();
            Some(
                read.iter()
                    .map(|r| format!("{}@{}+{}", s.spelling(r.syllable), r.at, r.length))
                    .collect::<Vec<_>>()
                    .join(" "),
            )
        };
        assert_eq!(spelled("xian", "先").unwrap(), "xian@0+4");
        assert_eq!(spelled("xi'an", "西安").unwrap(), "xi@0+2 an@3+2");
        // two cuts of as many syllables, or none
        assert_eq!((spelled("fangan", "方案"), spelled("ni", "你好")), (None, None));
        assert_eq!(spelled("xian", "西安"), None);
    }

    fn set(name: &str) -> Vec<Sample> {
        let path = format!("{}/../../ime-eval/data/{name}", env!("CARGO_MANIFEST_DIR"));
        parse(&std::fs::read_to_string(path).unwrap()).unwrap_or_else(|_| panic!("{name}"))
    }

    // the set is written by hand
    #[test]
    fn the_pinyin_set_is_well_formed() {
        let samples = set("pinyin.tsv");
        assert!(samples.len() >= 500);
        for s in &samples {
            assert!(["daily", "written", "abbrev", "partial", "ambiguous"].contains(&s.tag.as_str()), "{s:?}");
            assert!(s.input.bytes().all(|c| c.is_ascii_lowercase() || c == b'\''), "{s:?}");
            assert!(s.expected.chars().all(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c) || c == '〇'), "{s:?}");
        }
        let inputs: std::collections::HashSet<_> = samples.iter().map(|s| &s.input).collect();
        assert_eq!(inputs.len(), samples.len(), "duplicate inputs");
        let tune = samples.iter().filter(|s| half(s) == "tune").count();
        assert!((samples.len() * 2 / 5..=samples.len() * 3 / 5).contains(&tune), "{tune} of {}", samples.len());
    }

    #[test]
    fn the_sets_made_from_the_pinyin_set_are_made_from_it_as_it_is() {
        let samples = set("pinyin.tsv");
        assert!(crate::typed::slips(&samples) == set("pinyin-slips.tsv"), "run `slips` again");
        let xiaohe = crate::typed::shuangpin("xiaohe").unwrap();
        assert!(
            crate::typed::in_shuangpin(&samples, xiaohe, None) == set("shuangpin-xiaohe.tsv"),
            "run `shuangpin xiaohe` again"
        );
    }

    #[test]
    fn every_set_parses() {
        let dir = format!("{}/../../ime-eval/data", env!("CARGO_MANIFEST_DIR"));
        for file in std::fs::read_dir(dir).unwrap() {
            let name = file.unwrap().file_name().into_string().unwrap();
            // the tier guard's baseline is its numbers, not a set
            if name.ends_with(".tsv") && name != "tier-baseline.tsv" {
                assert!(!set(&name).is_empty(), "{name}");
            }
        }
    }
}
