// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! ChineseConverterGoldenTest's cases: the Rust s2tw against OpenCC itself (ime-eval's `opencc/golden.tsv.gz`,
//! `opencc -c s2tw.json` over every dictionary key and data/ sentence), on data written from the repository's tables.

use std::collections::HashMap;
use std::path::PathBuf;
use youmo_engine::text::{Text, lossy};
use youmo_host::chinese_converter::{ChineseConverter, OpenCcData};

fn repo(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..").join(path)
}

fn data() -> Vec<u8> {
    let dicts: Vec<_> = ChineseConverter::S2TW
        .iter()
        .map(|name| {
            OpenCcData::parse(&std::fs::read_to_string(repo(&format!("lib/ime-dict-tool/opencc/{name}.txt"))).unwrap())
        })
        .collect();
    OpenCcData::write(&dicts).unwrap()
}

// the gzip's one member inflated here: Windows has no gzip to run
fn golden_lines() -> Vec<Vec<u8>> {
    let gz = std::fs::read(repo("lib/ime-eval/src/test/resources/opencc/golden.tsv.gz")).unwrap();
    assert_eq!(gz[..3], [0x1f, 0x8b, 8], "gzip, deflated");
    let flags = gz[3];
    let mut at = 10;
    if flags & 4 != 0 {
        at += 2 + usize::from(u16::from_le_bytes([gz[at], gz[at + 1]]));
    }
    for field in [8, 16] {
        if flags & field != 0 {
            at += gz[at..].iter().position(|&b| b == 0).unwrap() + 1;
        }
    }
    if flags & 2 != 0 {
        at += 2;
    }
    let out = miniz_oxide::inflate::decompress_to_vec(&gz[at..]).expect("inflated");
    out.split(|&b| b == b'\n').map(<[u8]>::to_vec).collect()
}

/// UTF-8 with a lone surrogate read as CESU-8, as JNI hands it over.
fn decode(bytes: &[u8]) -> Text {
    let mut out = Text::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = u32::from(bytes[i]);
        let (cp, n) = match b {
            0..=0x7F => (b, 1),
            0xC0..=0xDF => (((b & 0x1F) << 6) | (u32::from(bytes[i + 1]) & 0x3F), 2),
            0xE0..=0xEF => {
                (((b & 0x0F) << 12) | ((u32::from(bytes[i + 1]) & 0x3F) << 6) | (u32::from(bytes[i + 2]) & 0x3F), 3)
            }
            _ => (
                ((b & 0x07) << 18)
                    | ((u32::from(bytes[i + 1]) & 0x3F) << 12)
                    | ((u32::from(bytes[i + 2]) & 0x3F) << 6)
                    | (u32::from(bytes[i + 3]) & 0x3F),
                4,
            ),
        };
        if cp >= 0x10000 {
            let c = cp - 0x10000;
            out.extend([0xD800 + (c >> 10) as u16, 0xDC00 + (c & 0x3FF) as u16]);
        } else {
            out.push(cp as u16);
        }
        i += n;
    }
    out
}

// the Kotlin writer (ime-dict-tool, the app's file) is held to the same digest by ChineseConverterGoldenTest
#[test]
fn the_written_file_is_the_one_kotlin_writes() {
    use sha2::{Digest, Sha256};
    let want = std::fs::read_to_string(repo("lib/ime-eval/src/test/resources/opencc/s2tw-data.sha256")).unwrap();
    let got: String = Sha256::digest(data()).iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(got, want.trim());
}

#[test]
fn every_golden_case_matches() {
    let data = data();
    let dicts = OpenCcData::read(data.as_slice()).unwrap();
    let converter = ChineseConverter::s2tw(&dicts).unwrap();
    let lines = golden_lines();
    let header: Vec<&str> = std::str::from_utf8(&lines[0]).unwrap().split('\t').collect();
    let column = header.iter().position(|h| *h == "s2tw").unwrap();
    // the file ends with a newline: nothing after the last one
    let cases = &lines[1..lines.len() - 1];
    let mut wrong = Vec::new();
    for line in cases {
        let fields: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
        let input = decode(fields[0]);
        // an empty column: OpenCC's output is the input
        let expected = if fields[column].is_empty() { input.clone() } else { decode(fields[column]) };
        let got = converter.convert(&input, &mut |_| false);
        if got != expected {
            wrong.push(format!("{} → {}, OpenCC {}", lossy(&input), lossy(&got), lossy(&expected)));
        }
    }
    assert_eq!(82_800, cases.len());
    assert!(wrong.is_empty(), "{} cases differ (the first 20): {:?}", wrong.len(), &wrong[..wrong.len().min(20)]);
}

// 繁體's page: its forms asked at once, then each text converted reading those answers
#[test]
fn a_pages_forms_asked_at_once_convert_as_each_asked_alone() {
    let data = data();
    let dicts = OpenCcData::read(data.as_slice()).unwrap();
    let converter = ChineseConverter::s2tw(&dicts).unwrap();
    let lines = golden_lines();
    let inputs: Vec<Text> =
        lines[1..lines.len() - 1].iter().map(|l| decode(l.split(|&b| b == b'\t').next().unwrap())).collect();
    let mut seed: u64 = 11;
    let mut next = |n: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };
    let (mut batches, mut alone, mut reused) = (0, 0, 0);
    for page in inputs.chunks(10) {
        // a tenth of the forms held, and every form of a page now and then
        let all = next(20) == 0;
        let mut held: HashMap<Text, bool> = HashMap::new();
        let mut withheld = |f: &[u16]| *held.entry(f.to_vec()).or_insert_with(|| all || next(10) == 0);
        let expected: Vec<Text> = page.iter().map(|t| converter.convert(t, &mut withheld)).collect();
        let made = converter.page(page, &mut |forms| {
            batches += 1;
            forms.iter().map(|f| withheld(f)).collect()
        });
        let got: Vec<Text> = page
            .iter()
            .map(|t| {
                converter.convert(t, &mut |f| {
                    made.forms.get(f).copied().unwrap_or_else(|| {
                        alone += 1;
                        withheld(f)
                    })
                })
            })
            .collect();
        assert_eq!(expected, got);
        for (i, t) in page.iter().enumerate() {
            if let Some(m) = made.converted.get(t) {
                assert_eq!(&expected[i], m);
            }
        }
        let clean: std::collections::HashSet<Text> = page
            .iter()
            .filter(|t| {
                let mut none = true;
                converter.convert(t, &mut |f| {
                    none = none && held.get(f) != Some(&true);
                    false
                });
                none
            })
            .cloned()
            .collect();
        assert_eq!(clean, made.converted.keys().cloned().collect());
        reused += made.converted.len();
    }
    assert!(batches > 1_000, "{batches} pages asked");
    assert!(reused > inputs.len() / 2, "{reused} texts converted once");
    // only a held form changing the next step's input is asked past the page's
    assert!(alone < batches / 10, "{alone} asked alone");
}
