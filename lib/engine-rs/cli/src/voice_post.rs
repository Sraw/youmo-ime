// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `voice-post <clips.tsv>`: `ime-eval voice-post --engine rust`'s typing of recorded stretches through youmo-voice,
//! the scores left to ime-eval. The first line is the run's: guard, add marks, units, the polish's op, after and num
//! tags (`\x1f` between), the writing rules' text. Each line after is a clip's: its stretches and the words put in
//! (`\x1f` between), then if it was tagged, the tagged text, its op, after and num labels and the swaps (put:heard),
//! comma-separated. Fields are apart by tabs, a tab, line break or backslash in one escaped. An output line is a
//! clip's typed text (escaped the same), the writing's rewrites and the windows its labels did not hold.

use std::collections::HashSet;
use std::io::Write;
use youmo_voice::jtext::Text;
use youmo_voice::polish::{Labels, Tagger, VoicePolishStream, VoicePolishTags};
use youmo_voice::post;
use youmo_voice::writing::{self, VoiceWriting};

/// ime-eval's Replay: a window's labels where it is found in the tagged text, from where the last was found on.
struct Replay {
    text: Vec<u32>,
    labels: Labels,
    swaps: HashSet<(u32, u32)>,
    from: usize,
    misses: usize,
}

impl Replay {
    fn find(&self, w: &[u32], start: usize) -> Option<usize> {
        let last = self.text.len().checked_sub(w.len())?;
        (start..=last).find(|&i| {
            w.iter().enumerate().all(|(k, &c)| self.text[i + k] == c || self.swaps.contains(&(c, self.text[i + k])))
        })
    }
}

impl Tagger for Replay {
    fn labels(&mut self, w: &[u32]) -> Option<Labels> {
        let Some(at) = self.find(w, self.from).or_else(|| self.find(w, 0)) else {
            self.misses += 1;
            return Some(Labels { op: vec![0; w.len()], after: vec![0; w.len()], num: vec![0; w.len()] });
        };
        self.from = at;
        let l = &self.labels;
        let r = at..at + w.len();
        Some(Labels { op: l.op[r.clone()].to_vec(), after: l.after[r.clone()].to_vec(), num: l.num[r].to_vec() })
    }
}

fn unescape(s: &str) -> String {
    let mut chars = s.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next() {
                Some('t') => '\t',
                Some('n') => '\n',
                Some('r') => '\r',
                Some(other) => other,
                None => '\\',
            },
            _ => c,
        });
    }
    out
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "\\r")
}

fn t(s: &str) -> Text {
    s.encode_utf16().collect()
}

fn list(s: &str) -> Vec<&str> {
    if s.is_empty() { Vec::new() } else { s.split('\x1f').collect() }
}

fn ints(s: &str) -> Result<Vec<i32>, std::num::ParseIntError> {
    if s.is_empty() { Ok(Vec::new()) } else { s.split(',').map(str::parse).collect() }
}

pub fn run(path: &str, out: &mut impl Write) -> Result<(), Box<dyn std::error::Error>> {
    let input = std::fs::read_to_string(path)?;
    let mut lines = input.lines();
    let head: Vec<String> = lines.next().ok_or("no run line")?.split('\t').map(unescape).collect();
    if head.len() != 7 {
        return Err(format!("the run line has {} fields, not 7", head.len()).into());
    }
    let (guard, add_marks, units) = (head[0] == "true", head[1] == "true", head[2] == "true");
    let tags = (!head[3].is_empty()).then(|| VoicePolishTags::new(&list(&head[3]), &list(&head[4]), &list(&head[5])));
    let read = writing::parse(&t(&head[6]));
    if read.newer || !read.skipped.is_empty() {
        return Err("the writing rules do not read".into());
    }
    let writing = VoiceWriting::new(units, &read.rules);
    for (i, line) in lines.enumerate() {
        let f: Vec<String> = line.split('\t').map(unescape).collect();
        if f.len() != 2 && f.len() != 7 {
            return Err(format!("clip {}: {} fields, not 2 or 7", i + 1, f.len()).into());
        }
        let stretches: Vec<Text> = list(&f[0]).into_iter().map(t).collect();
        let mut replay = if f.len() == 7 {
            let swaps = list(&f[6].replace(',', "\x1f"))
                .into_iter()
                .map(|p| {
                    let (a, b) = p.split_once(':').ok_or("a swap not put:heard")?;
                    Ok((a.parse()?, b.parse()?))
                })
                .collect::<Result<HashSet<(u32, u32)>, Box<dyn std::error::Error>>>()?;
            let labels = Labels { op: ints(&f[3])?, after: ints(&f[4])?, num: ints(&f[5])? };
            let n = f[2].chars().count();
            // a label a character, else a window's slice would panic the whole run
            if [&labels.op, &labels.after, &labels.num].iter().any(|l| l.len() != n) {
                return Err(format!("clip {}: labels not one a character of {n}", i + 1).into());
            }
            Some(Replay { text: f[2].chars().map(u32::from).collect(), labels, swaps, from: 0, misses: 0 })
        } else {
            None
        };
        let polish = tags.as_ref().filter(|_| replay.is_some()).map(|tags| {
            let mut p = VoicePolishStream::new(tags.clone(), guard, add_marks);
            p.words = list(&f[1]).into_iter().map(t).collect();
            p
        });
        let mut none = youmo_voice::polish::NoTagger;
        let typed = match replay.as_mut() {
            Some(r) => post::text(&stretches, polish, r),
            None => post::text(&stretches, None, &mut none),
        }
        .ok_or("the replayed tagger gave no labels")?;
        let (hyp, n) = writing.written(&typed, &[]);
        let misses = replay.map_or(0, |r| r.misses);
        writeln!(out, "{}\t{n}\t{misses}", escape(&String::from_utf16_lossy(&hyp)))?;
    }
    out.flush()?;
    Ok(())
}
