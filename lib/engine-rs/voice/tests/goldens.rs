// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! ime-core's measured fixtures (Python's gain, silero's odds on real audio), held here as VoiceGainTest,
//! VoiceQuietTest and FunCutterTest hold the Kotlin.

use youmo_voice::fun::config::FunConfig;
use youmo_voice::fun::cutter::{Ended, FunCutter};
use youmo_voice::jtext::u16s;
use youmo_voice::quiet::VoiceQuiet;
use youmo_voice::sound::VoiceGain;

mod common;

use common::fixture;

// @Uat("VO-24")
#[test]
fn gain_as_the_measured_one_sample_for_sample() {
    let bytes = std::fs::read(fixture("gain-golden.bin")).unwrap();
    let all: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    let n = all.len() / 2;
    let (x, expected) = all.split_at(n);
    assert_eq!(n % 512, 0);
    let mut gain = VoiceGain::new(16_000);
    let mut worst = 0f32;
    for (part, want) in x.chunks(512).zip(expected.chunks(512)) {
        let mut part = part.to_vec();
        gain.apply(&mut part);
        for (a, b) in part.iter().zip(want) {
            worst = worst.max((a - b).abs());
        }
    }
    assert!(worst <= 1e-5, "worst {worst}");
}

// @Uat("VO-32", "VO-33", "VO-73", "VO-75", "VO-77")
#[test]
fn quiet_golden_cases() {
    let text = std::fs::read_to_string(fixture("quiet-golden.tsv")).unwrap();
    let mut got = std::collections::HashMap::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let mut quiet = VoiceQuiet::new();
        for w in &f[5..] {
            let (p, v) = w.split_once(':').unwrap();
            let s = p.parse::<f64>().unwrap().sqrt() as f32;
            quiet.window(&[s; 512], Some(v == "1"));
        }
        let keeps = quiet.keeps(&u16s(f[1]), f[2].parse().unwrap(), f[3].parse().unwrap());
        assert_eq!(f[4] == "1", keeps, "{}", f[0]);
        got.insert(f[0].split('#').next().unwrap().to_string(), keeps);
    }
    for room in ["white-66", "pink-60", "fan", "noise-26", "sneeze-fsd", "car-only"] {
        assert!(!got[room], "{room}");
    }
    for speech in [
        "loud-english",
        "ok",
        "no",
        "yes",
        "hi",
        "soft-english-over-room",
        "q44-in-room",
        "zouba-q44-room",
        "soft-chinese",
        "hao-crisp",
        "shi-crisp",
        "car-speech",
    ] {
        assert!(got[speech], "{speech}");
    }
}

// @Uat("VO-77")
#[test]
fn a_sentence_in_a_cars_rumble_is_cut_once_high_passed() {
    let text = std::fs::read_to_string(fixture("cut-golden.tsv")).unwrap();
    let odds: std::collections::HashMap<String, Vec<f32>> = text
        .lines()
        .map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            (format!("{} {}", f[0], f[1]), f[2..].iter().map(|p| p.parse().unwrap()).collect())
        })
        .collect();
    let blocks = |key: &str| {
        let mut c = FunCutter::new(&FunConfig::default());
        let mut ended = Vec::new();
        for &p in &odds[key] {
            ended.extend(c.window(512, p));
        }
        ended.extend(c.end());
        ended
            .into_iter()
            .filter_map(|e| if let Ended::Block(b) = e { Some((c.blocks[b].from, c.blocks[b].to)) } else { None })
            .collect::<Vec<_>>()
    };
    assert!(blocks("car-speech raw").is_empty());
    let heard = blocks("car-speech highpass");
    assert!(!heard.is_empty());
    for (i, &p) in odds["car-speech highpass"].iter().enumerate() {
        let i = i as i64;
        if p >= 0.5 && !(17..=19).contains(&i) {
            assert!(heard.iter().any(|&(from, to)| from <= i * 512 && (i + 1) * 512 <= to), "window {i}");
        }
    }
    assert!(blocks("car-only raw").is_empty());
    assert!(blocks("car-only highpass").is_empty());
}

mod polish {
    use super::common::{Fake, cps, golden, indices, tags};
    use youmo_voice::jtext::{from_code_points, lossy, u16s};
    use youmo_voice::polish::{VoicePolishStream, norm};

    // @Uat("VO-35")
    #[test]
    fn norms_applies_and_freezes_as_python() {
        let g = golden();
        let tags = tags(&g);
        for c in g.iter().filter(|r| r[0] == "norm") {
            assert_eq!(lossy(&from_code_points(&norm(&u16s(&c[1])))), c[2], "{}", c[1]);
        }
        for c in g.iter().filter(|r| r[0] == "apply") {
            let got = tags.apply(&cps(&c[1]), &indices(&c[2]), &indices(&c[3]), None, None, None, None, false);
            assert_eq!(lossy(&got), c[4], "{}", c[1]);
        }
        let mut fake = Fake { ops: tags.ops.len(), afters: tags.afters.len() };
        let streams: Vec<_> = g.iter().filter(|r| r[0] == "stream").collect();
        assert!(!streams.is_empty());
        for c in streams {
            let text = cps(&c[1]);
            let step: usize = c[2].parse().unwrap();
            let mut stream =
                VoicePolishStream::with_window(tags.clone(), c[3].parse().unwrap(), c[4].parse().unwrap(), false, true);
            let mut p = step;
            while p < text.len() {
                stream.update(&from_code_points(&text[..p]), &[], &mut fake).unwrap();
                p += step;
            }
            let got = stream.finish(&u16s(&c[1]), &[], &mut fake).unwrap();
            assert_eq!(lossy(&got), c[5], "{} step {step}", c[1]);
        }
    }
}

// contract: the golden's header is the model's tables (polish_golden.py): its `after` labels' characters are TAGGED,
// no more and no fewer, so a retrained tagger writing a new mark fails here until it is added to TAGGED; which of the
// other sets it belongs in is still for whoever adds it to decide, set by set
#[test]
fn tagged_is_what_the_tagger_writes() {
    use std::collections::BTreeSet;
    let g = common::golden();
    let afters: BTreeSet<char> = g.iter().find(|r| r[0] == "afters").unwrap()[1..].concat().chars().collect();
    assert_eq!(youmo_voice::marks::TAGGED.chars().collect::<BTreeSet<_>>(), afters);
}

#[test]
fn wide_and_ascii_marks_pair_up() {
    assert_eq!(youmo_voice::marks::WIDE.chars().count(), youmo_voice::marks::ASCII.chars().count());
}
