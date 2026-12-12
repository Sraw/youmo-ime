// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! ime-core's measured fixtures (Python's gain, silero's odds on real audio), held here as VoiceGainTest,
//! VoiceQuietTest and FunCutterTest hold the Kotlin.

use std::path::PathBuf;
use youmo_voice::fun::config::FunConfig;
use youmo_voice::fun::cutter::{Ended, FunCutter};
use youmo_voice::jtext::u16s;
use youmo_voice::quiet::VoiceQuiet;
use youmo_voice::sound::VoiceGain;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ime-core/src/test/resources/voice").join(name)
}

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
    use super::fixture;
    use youmo_voice::jtext::{from_code_points, lossy, u16s};
    use youmo_voice::polish::{Labels, Tagger, VoicePolishStream, VoicePolishTags, norm};

    fn golden() -> Vec<Vec<String>> {
        std::fs::read_to_string(fixture("polish-golden.tsv"))
            .unwrap()
            .lines()
            .filter(|l| !l.is_empty())
            .map(|l| l.split('\t').map(String::from).collect())
            .collect()
    }

    fn tags(g: &[Vec<String>]) -> VoicePolishTags {
        let row = |k: &str| g.iter().find(|r| r[0] == k).unwrap()[1..].iter().map(String::as_str).collect::<Vec<_>>();
        VoicePolishTags::new(&row("ops"), &row("afters"), &["none"])
    }

    fn indices(s: &str) -> Vec<i32> {
        if s.is_empty() { Vec::new() } else { s.split(' ').map(|i| i.parse().unwrap()).collect() }
    }

    fn cps(s: &str) -> Vec<u32> {
        s.chars().map(|c| c as u32).collect()
    }

    // polish_golden.py's fake(): labels from the character, where it is in the window and the window's length
    struct Fake {
        ops: usize,
        afters: usize,
    }

    impl Tagger for Fake {
        fn labels(&mut self, w: &[u32]) -> Option<Labels> {
            let reps = (self.ops - 2) as u32;
            let n = w.len() as u32;
            let op = (0..w.len())
                .map(|i| {
                    let r = (w[i] * 31 + i as u32 * 7 + n * 3) % 11;
                    if r < 7 {
                        0
                    } else if r == 7 {
                        1
                    } else {
                        (2 + w[i] % reps) as i32
                    }
                })
                .collect();
            let after = (0..w.len())
                .map(|i| {
                    let r = (w[i] * 17 + i as u32 * 5 + n) % 9;
                    if r < 6 { 0 } else { (1 + (w[i] + i as u32) % (self.afters as u32 - 1)) as i32 }
                })
                .collect();
            Some(Labels { op, after, num: vec![0; w.len()] })
        }
    }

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
