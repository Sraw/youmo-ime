// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the voice tests share: ime-core's fixtures and the polish golden's fake tagger.

#![allow(dead_code)]

use std::path::PathBuf;
use youmo_voice::polish::{Labels, Tagger, VoicePolishTags};

pub fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ime-core/src/test/resources/voice").join(name)
}

pub fn golden() -> Vec<Vec<String>> {
    std::fs::read_to_string(fixture("polish-golden.tsv"))
        .unwrap()
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| l.split('\t').map(String::from).collect())
        .collect()
}

pub fn tags(g: &[Vec<String>]) -> VoicePolishTags {
    let row = |k: &str| g.iter().find(|r| r[0] == k).unwrap()[1..].iter().map(String::as_str).collect::<Vec<_>>();
    VoicePolishTags::new(&row("ops"), &row("afters"), &["none"])
}

pub fn indices(s: &str) -> Vec<i32> {
    if s.is_empty() { Vec::new() } else { s.split(' ').map(|i| i.parse().unwrap()).collect() }
}

pub fn cps(s: &str) -> Vec<u32> {
    s.chars().map(|c| c as u32).collect()
}

// polish_golden.py's fake(): labels from the character, where it is in the window and the window's length
pub struct Fake {
    pub ops: usize,
    pub afters: usize,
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
