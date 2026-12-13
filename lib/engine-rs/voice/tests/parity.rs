// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The golden files of parity/voice (ime-eval's VoiceParityTest): made-up sound, texts and talks, what ime-core's voice
//! classes said of each, every line. A line's fields are apart by tabs, a tab, line break or backslash in one escaped.

mod common;

use common::Fake;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use youmo_engine::pinyin::syllables;
use youmo_engine::voice::homophones::{CharTable, TONE_STRIDE, VoiceHomophones, Word};
use youmo_voice::blocking::{self, Fix};
use youmo_voice::choice::{self, Heard, Language};
use youmo_voice::end::{self, Field, Mode};
use youmo_voice::fun::config::FunConfig;
use youmo_voice::fun::cutter::{Ended, FunCutter};
use youmo_voice::jmath::{bits32, bits64};
use youmo_voice::jtext::{Text, contains};
use youmo_voice::live::{self, VoiceLive};
use youmo_voice::marks::{restored, unseamed};
use youmo_voice::numbers::{self, Kind};
use youmo_voice::polish::{self, VoicePolishStream};
use youmo_voice::quiet::VoiceQuiet;
use youmo_voice::segments::{SegmentResult, VoiceSegments};
use youmo_voice::sound::{Stamp, VoiceCaptureEnd, VoiceGain, VoiceOdds, VoiceOnset, VoiceRead};
use youmo_voice::talk::VoiceTalk;
use youmo_voice::writing::{self, VoiceWriting};
use youmo_voice::{fdlibm, post, text};

const RATE: i32 = 16_000;

fn same(name: &str, mut run: impl FnMut(&[&str]) -> Vec<String>) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/voice");
    let input = std::fs::read_to_string(format!("{dir}/{name}-in.txt")).unwrap();
    let expected = std::fs::read_to_string(format!("{dir}/{name}.tsv")).unwrap();
    assert_eq!(input.split('\n').count(), expected.split('\n').count(), "{name}: line count");
    for (i, (l, e)) in input.split_terminator('\n').zip(expected.split_terminator('\n')).enumerate() {
        let fields: Vec<String> = l.split('\t').map(unescape).collect();
        let made = run(&fields.iter().map(String::as_str).collect::<Vec<_>>());
        let expected: Vec<String> = e.split('\t').map(unescape).collect();
        assert_eq!(made, expected, "{name}.tsv line {}: {l}", i + 1);
    }
}

fn unescape(s: &str) -> String {
    let mut chars = s.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next().unwrap() {
                't' => '\t',
                'n' => '\n',
                'r' => '\r',
                other => other,
            },
            _ => c,
        });
    }
    out
}

fn t(s: &str) -> Text {
    s.encode_utf16().collect()
}

fn s(t: &[u16]) -> String {
    String::from_utf16(t).unwrap()
}

fn opt(t: Option<Text>) -> String {
    t.map_or("null".into(), |t| s(&t))
}

fn null<T: std::fmt::Display>(v: Option<T>) -> String {
    v.map_or("null".into(), |v| v.to_string())
}

/// VoiceParityTest's sound: a 64-bit LCG, now and then a NaN or an infinity where [nan].
fn samples(seed: i64, n: usize, amp: f32, nan: bool) -> Vec<f32> {
    let mut state = seed.wrapping_mul(2862933555777941757).wrapping_add(3037000493);
    (0..n)
        .map(|_| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let u = state as u64;
            let v = ((u >> 33) % 20001) as i64;
            if nan && (u >> 20) % 251 == 0 {
                f32::NAN
            } else if nan && (u >> 20) % 251 == 1 {
                f32::INFINITY
            } else {
                (v - 10000) as f32 / 10000.0 * amp
            }
        })
        .collect()
}

fn hash(s: &[f32]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for &f in s {
        h ^= u64::from(bits32(f));
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:x}")
}

fn hex(d: f64) -> String {
    format!("{:x}", bits64(d))
}

fn unhex(s: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(s, 16).unwrap())
}

fn sizes(s: &str) -> Vec<usize> {
    s.split(',').map(|n| n.parse().unwrap()).collect()
}

fn amp(s: &str, i: usize) -> f32 {
    let a: Vec<&str> = s.split(',').collect();
    a[i % a.len()].parse().unwrap()
}

fn speech(s: &str) -> Option<bool> {
    match s {
        "t" => Some(true),
        "f" => Some(false),
        _ => None,
    }
}

fn split(s: &str, by: char) -> Vec<&str> {
    s.split(by).filter(|x| !x.is_empty()).collect()
}

#[test]
fn the_strict_math_the_sound_uses() {
    same("fdlibm", |f| {
        let (a, b) = (unhex(f[1]), unhex(f[2]));
        vec![hex(match f[0] {
            "log10" => fdlibm::log10(a),
            "pow" => fdlibm::pow(a, b),
            _ => fdlibm::tan(a),
        })]
    });
}

#[test]
fn the_gain_on_blocks_of_sound() {
    same("gain", |f| {
        let mut gain = VoiceGain::new(RATE);
        let mut all = Vec::new();
        for (i, n) in sizes(f[1]).into_iter().enumerate() {
            let mut s = samples(f[0].parse::<i64>().unwrap() + i as i64, n, amp(f[2], i), false);
            gain.apply(&mut s);
            all.extend(s);
        }
        vec![hash(&all), hex(gain.gain), gain.env_peak.map_or("null".into(), hex), hex(gain.peak_gain)]
    });
}

#[test]
fn a_read_gained_and_high_passed() {
    same("read", |f| {
        let mut read = VoiceRead::new(RATE);
        sizes(f[1])
            .into_iter()
            .enumerate()
            .map(|(i, n)| {
                let mut buffer = samples(f[0].parse::<i64>().unwrap() + i as i64, n, amp(f[2], i), true);
                let r = read.next(&mut buffer);
                format!("{} {} {}", hash(&buffer), hash(&r.samples), hash(&r.for_silero))
            })
            .collect()
    });
}

#[test]
fn the_onset_and_the_captures_end() {
    same("capture", |f| {
        let mut onset = VoiceOnset::with_silence(4000);
        let mut end = VoiceCaptureEnd::new(RATE, 8000);
        let lift: i64 = f[1].parse().unwrap();
        let seed: i64 = f[0].parse().unwrap();
        let mut now = 1000i64;
        let mut said: Vec<String> = f[3]
            .split(',')
            .enumerate()
            .map(|(i, step)| {
                let (n, kind) = step.split_once(':').unwrap();
                let n: usize = n.parse().unwrap();
                now += 32;
                let s = if kind == "z" { vec![0f32; n] } else { samples(seed + i as i64, n, 0.2, false) };
                let o = onset.window(&s);
                let silent = onset.silent();
                let read = end.read;
                let lifted = (i as i64 >= lift).then_some(1000 + 32 * lift);
                let over = end.window(n as i32, now, lifted, |at| match f[2] {
                    "0" => None,
                    "1" => Some(Stamp { lift_frame: at / 4, captured: read }),
                    _ => Some(Stamp { lift_frame: read + 4000, captured: read + 9000 }),
                });
                format!("{o} {silent} {over}")
            })
            .collect();
        said.push(format!("{} {} {} {}", null(end.stop_at), null(end.lift_frame), end.read, null(onset.before)));
        said
    });
}

#[test]
fn the_cut_odds_scored() {
    same("odds", |f| {
        let scores: Vec<f32> = f[2].split(',').map(|x| x.parse().unwrap()).collect();
        let mut asked = 0;
        let mut windows = Vec::new();
        let mut odds = VoiceOdds::new(512, RATE, true);
        let mut said: Vec<String> = sizes(f[1])
            .into_iter()
            .enumerate()
            .map(|(i, n)| {
                let s = samples(f[0].parse::<i64>().unwrap() + i as i64, n, 0.3, false);
                let o = odds.next(&s, |w| {
                    windows.push(hash(w));
                    asked += 1;
                    scores[(asked - 1) % scores.len()]
                });
                hex(f64::from(o))
            })
            .collect();
        said.push(windows.join(" "));
        said.push(odds.speech.to_string());
        said
    });
}

#[test]
fn the_quiet_judges_what_was_heard() {
    same("quiet", |f| {
        let mut quiet = VoiceQuiet::new();
        for (i, w) in f[1].split(',').enumerate() {
            let (a, sp) = w.split_once(':').unwrap();
            quiet.window(&samples(f[0].parse::<i64>().unwrap() + i as i64, 512, a.parse().unwrap(), false), speech(sp));
        }
        let mut said: Vec<String> = f[2]
            .split(',')
            .map(|q| {
                let p: Vec<&str> = q.split('|').collect();
                quiet.keeps(&t(p[0]), p[1].parse().unwrap(), p[2].parse().unwrap()).to_string()
            })
            .collect();
        said.push(quiet.summary());
        said
    });
}

#[test]
fn a_text_cleaned_marked_and_ended() {
    same("text", |f| {
        let x = t(f[0]);
        let mut said = vec![
            opt(text::clean(&x)),
            s(&unseamed(&x)),
            s(&restored(&x)),
            s(&polish::unmarked(&x)),
            polish::norm(&x).iter().map(u32::to_string).collect::<Vec<_>>().join(","),
            s(&end::unended(&x)),
        ];
        for field in [Field::Chat, Field::Line, Field::Other] {
            for mode in [Mode::Auto, Mode::Keep, Mode::Drop] {
                for whole in [true, false] {
                    said.push(s(&end::apply(&x, field, mode, whole)));
                }
            }
        }
        said
    });
}

#[test]
fn the_writing_rules_read_written_and_used() {
    same("writing", |f| {
        let read = writing::parse(&t(f[0]));
        let rules = read
            .rules
            .iter()
            .map(|r| format!("{}>{}>{}", s(&r.said), s(&r.written), r.after_number))
            .collect::<Vec<_>>()
            .join(" ");
        let skipped = read
            .skipped
            .iter()
            .map(|k| format!("{}:{}:{}", k.line, s(&k.text), k.problem as i32))
            .collect::<Vec<_>>()
            .join(" ");
        let (written, count) = VoiceWriting::new(f[1] == "true", &read.rules).written(&t(f[2]), &t(f[3]));
        let take = read.rules.len().min(2);
        let drop = read.rules.len().min(1);
        let imported = writing::importing(&read.rules[..take], &read.rules[drop..]);
        vec![
            rules,
            read.unread.iter().map(|u| s(u)).collect::<Vec<_>>().join("|"),
            skipped,
            read.newer.to_string(),
            s(&writing::format(&read.rules, &read.unread)),
            s(&written),
            count.to_string(),
            format!("{} {} {}", imported.added, imported.updated, imported.full.len()),
            null(writing::problem(&t(f[2]), &t(f[3])).map(|p| p as i32)),
        ]
    });
}

#[test]
fn chinese_numbers_written() {
    let kinds = [
        Kind::None,
        Kind::Value,
        Kind::Digits,
        Kind::Date,
        Kind::Time,
        Kind::Money,
        Kind::Percent,
        Kind::Model,
        Kind::Ratio,
    ];
    same("numbers", |f| vec![s(&numbers::written(&t(f[0]), kinds[f[1].parse::<usize>().unwrap()]))]);
}

fn polish_stream(words: &[&str]) -> VoicePolishStream {
    let mut p = VoicePolishStream::new(common::tags(&common::golden()), true, true);
    p.words = words.iter().map(|w| t(w)).collect();
    p
}

fn fake() -> Fake {
    let tags = common::tags(&common::golden());
    Fake { ops: tags.ops.len(), afters: tags.afters.len() }
}

fn heard_line(h: &live::Heard, talk: &mut VoiceTalk) -> String {
    let step = talk.heard(h, h.utterance % 2 == 0);
    let mark = h.up_to.as_ref().map(|m| format!("{}~{}~{}~{}", s(&m.said), s(&m.hearing), s(&m.hearing_raw), m.closed));
    format!(
        "{}|{}|{}|{}|{}|{}|{}|{}|{}",
        s(&h.whole),
        h.settled,
        h.fallback,
        h.utterance,
        s(&h.text),
        null(mark),
        s(&step.typed),
        s(&step.composing),
        s(&talk.shown(h))
    )
}

#[test]
fn a_talk_live_and_typed() {
    same("live", |f| {
        let mut live = VoiceLive::new((f[0] == "true").then(|| polish_stream(&["公园"])));
        let writing = if f[2] == "true" { VoiceWriting::new(true, &[]) } else { VoiceWriting::none() };
        let mut talk = VoiceTalk::new(f[1] == "true", writing);
        let mut tagger = fake();
        let mut heard: Option<live::Heard> = None;
        f[3..]
            .iter()
            .map(|op| {
                let (c, arg) = op.split_at(op.chars().next().unwrap().len_utf8());
                match c {
                    "h" | "c" | "C" => {
                        let h = match c {
                            "h" => live.heard(&t(arg), &mut tagger),
                            "c" => live.closed(&t(arg), false, &mut tagger),
                            _ => live.closed(&t(arg), true, &mut tagger),
                        }
                        .unwrap();
                        let line = heard_line(&h, &mut talk);
                        heard = Some(h);
                        line
                    }
                    "r" => {
                        let to: i32 = arg.parse().unwrap();
                        let mark =
                            if to % 2 == 0 { Some(live.mark()) } else { heard.as_ref().and_then(|h| h.up_to.clone()) };
                        live.restart(to, mark.as_ref());
                        live.utterance.to_string()
                    }
                    "k" => {
                        talk.kept();
                        "kept".into()
                    }
                    "x" => {
                        talk.consumed();
                        "consumed".into()
                    }
                    "R" => {
                        let whole = t(arg);
                        opt(talk.rest((!arg.is_empty()).then_some(&whole[..]), arg.chars().count() % 2 == 1))
                    }
                    "N" => opt(talk.rest_now()),
                    "S" => opt(talk.rest_shown()),
                    _ => {
                        let finished = live.finished(&mut tagger).unwrap();
                        let finish = live.finish(&mut tagger).unwrap();
                        format!("{}|{}|{}", s(&finished), opt(finish), s(&live.raw()))
                    }
                }
            })
            .collect()
    });
}

/// VoiceParityTest's language: likelier the fewer code units mod 97 a text sums to; 再见 likeliest.
struct FakeLanguage;

impl Language for FakeLanguage {
    fn boundaries(&mut self, texts: &[Text]) -> HashMap<Text, Vec<i32>> {
        texts.iter().map(|x| (x.clone(), (2..=x.len() as i32).step_by(2).collect())).collect()
    }

    fn log_probs(&mut self, texts: &[Text]) -> Option<Vec<f32>> {
        Some(
            texts
                .iter()
                .map(|x| {
                    if contains(x, &t("再见")) {
                        0.0
                    } else {
                        -((x.iter().map(|&c| i32::from(c)).sum::<i32>() % 97) as f32) / 10.0
                    }
                })
                .collect(),
        )
    }

    fn alike(&mut self, text: &[u16]) -> Vec<Text> {
        let alike: [(&str, &[&str]); 5] =
            [("坏词", &["怀瓷"]), ("龘", &["达", "大"]), ("兼", &["见"]), ("天气", &["添妻"]), ("再见", &["在建"])];
        alike.iter().find(|(k, _)| t(k) == text).map(|(_, v)| v.iter().map(|x| t(x)).collect()).unwrap_or_default()
    }
}

fn heard(nbest: &str, scores: &str, text: &str) -> Heard {
    Heard {
        nbest: split(nbest, '/').into_iter().map(t).collect(),
        scores: split(scores, '/').into_iter().map(|x| x.parse().unwrap()).collect(),
        text: t(text),
    }
}

#[test]
fn a_stretch_chosen_from_its_nbest() {
    same("choice", |f| {
        let h = heard(f[0], f[1], f[2]);
        let held: Vec<Text> = split(f[4], '/').into_iter().map(t).collect();
        let holds = |x: &[u16]| held.iter().any(|h| contains(x, h));
        let blocked: Vec<Text> = split(f[3], '/').into_iter().map(t).collect();
        let rev = |s: &str| s.split('/').rev().collect::<Vec<_>>().join("/");
        let chosen = choice::choose(&h, &blocked, &mut FakeLanguage, &holds, || {
            heard(&rev(f[0]), &rev(f[1]), &format!("{}再", f[2]))
        });
        vec![s(&chosen)]
    });
}

#[test]
fn a_blocked_phrase_written_another_way() {
    same("blocking", |f| {
        let blocked: Vec<Text> = f[1].split('/').filter(|x| !x.is_empty() || !f[1].is_empty()).map(t).collect();
        let held: HashSet<Text> = split(f[2], '/').into_iter().map(t).collect();
        let unheld = blocking::unheld(&t(f[0]), &held, &mut FakeLanguage);
        let fix = match blocking::fix(&unheld, &blocked, &mut FakeLanguage) {
            Fix::Clean(x) => format!("clean {}", s(&x)),
            Fix::Redecode(p, x) => {
                format!("redecode {} {}", p.iter().map(|w| s(w)).collect::<Vec<_>>().join("/"), s(&x))
            }
        };
        let phrases: Vec<Text> = blocked.iter().filter(|w| !w.is_empty()).cloned().collect();
        vec![s(&unheld), fix, s(&blocking::deleted(&t(f[0]), &phrases))]
    });
}

#[test]
fn segments_closed_at_their_endpoints() {
    same("segments", |f| {
        let mut told = Vec::new();
        let mut quiet = VoiceQuiet::new();
        let mut segments = VoiceSegments::new(RATE);
        let decode = |spec: &str, segments: &mut VoiceSegments, quiet: &mut VoiceQuiet, told: &mut Vec<String>| {
            for d in split(spec, ';') {
                let (kind, rest) = d.split_at(1);
                if kind == "e" {
                    let p: Vec<&str> = rest.split('~').collect();
                    let result = SegmentResult { text: t(p[0]), first_time: p[1].parse().ok() };
                    if let Some(x) = segments.endpoint(&result, || t(p[2]), quiet) {
                        told.push(format!("C{}", s(&x)));
                    }
                } else if let Some(x) = segments.decoded(&t(rest), quiet) {
                    told.push(format!("L{}", s(&x)));
                }
            }
        };
        for (i, step) in f[1].split(',').enumerate() {
            let p: Vec<&str> = step.splitn(4, ':').collect();
            let n: usize = p[0].parse().unwrap();
            let x = samples(f[0].parse::<i64>().unwrap() + i as i64, n, p[1].parse().unwrap(), false);
            quiet.window(&x, speech(p[2]));
            segments.accepted(n);
            decode(p[3], &mut segments, &mut quiet, &mut told);
        }
        decode(f[2], &mut segments, &mut quiet, &mut told);
        let last = SegmentResult { text: Text::new(), first_time: None };
        if let Some(x) = segments.finished(&last, Text::new, &mut quiet) {
            told.push(format!("C{}", s(&x)));
        }
        told.push(format!("{} {} {}", segments.kept, segments.dropped, null(segments.speech_start)));
        told
    });
}

#[test]
fn the_enhanced_voices_cuts() {
    same("cutter", |f| {
        let mut cutter = FunCutter::new(&FunConfig::default());
        let mut events = Vec::new();
        let mut tell = |e: Vec<Ended>| {
            for x in e {
                events.push(match x {
                    Ended::Part(p) => format!("P{p}"),
                    Ended::Block(b) => format!("B{b}"),
                });
            }
        };
        for w in f[0].split(',') {
            let (n, p) = w.split_once(':').unwrap();
            tell(cutter.window(n.parse().unwrap(), p.parse().unwrap()));
        }
        let before_end = format!("{} {} {}", null(cutter.open), null(cutter.speech_from), cutter.paused());
        tell(cutter.end());
        vec![
            events.join(" "),
            before_end,
            cutter.parts.iter().map(|p| format!("{}-{}:{}", p.from, p.to, p.block)).collect::<Vec<_>>().join(" "),
            cutter
                .blocks
                .iter()
                .map(|b| format!("{}-{}:{}", b.from, b.to, b.parts.len()))
                .collect::<Vec<_>>()
                .join(" "),
        ]
    });
}

#[test]
fn stretches_posted_as_the_eval_does() {
    same("post", |f| {
        let stretches: Vec<Text> = split(f[0], '/').into_iter().map(t).collect();
        let polish = (f[1] == "true").then(|| polish_stream(&[]));
        vec![s(&post::text(&stretches, polish, &mut fake()).unwrap())]
    });
}

/// Held to the second column, not the first: a token after the word-start mark ▁ is the same character and held back
/// too, where the app's Kotlin (the first) lets it through.
#[test]
fn the_characters_the_streaming_voice_writes() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/voice");
    let input = std::fs::read_to_string(format!("{dir}/chars-in.txt")).unwrap();
    let expected = std::fs::read_to_string(format!("{dir}/chars.tsv")).unwrap();
    assert_eq!(input.lines().count(), expected.lines().count());
    let mut apart = 0;
    for (i, (l, e)) in input.lines().zip(expected.lines()).enumerate() {
        let (kotlin, meant) = e.split_once('\t').unwrap();
        let rust = post::recognizer_chars(false, &t(&unescape(l))).iter().map(|c| s(c)).collect::<Vec<_>>().join("/");
        assert_eq!(rust, unescape(meant), "chars.tsv line {}: {l}", i + 1);
        apart += usize::from(kotlin != meant);
    }
    assert!(apart > 0, "no line where the mark makes a difference");
}

const PROMPT_CHARS: [(char, &[(&str, i32)]); 17] = [
    ('知', &[("zhi", 1)]),
    ('资', &[("zi", 1)]),
    ('吃', &[("chi", 1)]),
    ('词', &[("ci", 2)]),
    ('是', &[("shi", 4)]),
    ('四', &[("si", 4)]),
    ('林', &[("lin", 2)]),
    ('灵', &[("ling", 2)]),
    ('您', &[("nin", 2)]),
    ('宁', &[("ning", 2), ("ning", 4)]),
    ('门', &[("men", 2)]),
    ('梦', &[("meng", 4)]),
    ('李', &[("li", 3)]),
    ('你', &[("ni", 3)]),
    ('兰', &[("lan", 2)]),
    ('南', &[("nan", 2)]),
    ('行', &[("xing", 2), ("hang", 2)]),
];

fn readings(c: u16) -> Vec<i32> {
    PROMPT_CHARS
        .iter()
        .find(|(k, _)| *k as u32 == u32::from(c))
        .map(|(_, r)| r.iter().map(|(sp, tone)| syllables().id(sp) * TONE_STRIDE + tone).collect())
        .unwrap_or_default()
}

#[test]
fn the_user_words_fun_asr_is_told_of() {
    same("prompt", |f| {
        let words: Vec<Word> = f[0]
            .split(',')
            .map(|w| {
                let (x, bonus) = w.split_once(':').unwrap();
                let text = t(x);
                Word { readings: text.iter().map(|&c| readings(c)).collect(), text, bonus: bonus.parse().unwrap() }
            })
            .collect();
        let chars: CharTable =
            PROMPT_CHARS.iter().map(|(c, _)| (*c as u32 as u16, readings(*c as u32 as u16))).collect();
        let own = words.iter().map(|w| w.text.clone()).collect();
        let added = words.len() / 2;
        let h = VoiceHomophones::new(words, own, Some(Arc::new(chars)), added);
        let always = h.always_only();
        vec![
            h.prompt_words(&t(f[1]), f[2].parse().unwrap()).iter().map(|w| s(w)).collect::<Vec<_>>().join("/"),
            always.words().iter().map(|w| s(&w.text)).collect::<Vec<_>>().join("/"),
            always.added().to_string(),
        ]
    });
}
