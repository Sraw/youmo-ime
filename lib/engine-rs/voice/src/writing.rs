// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 语音写法 (`VoiceWriting`): words of voice's final text written another way, after the clean and before the end's
//! mark. At each place the longest said that applies goes, left to right once: what was written is not looked at again.

use crate::jtext::{Text, among, ascii_digit, code_point_count, code_points, lines, lossy, starts_with_at, trim, u16s};
use crate::said;
use std::collections::{HashMap, HashSet};
use youmo_engine::text::is_letter_or_digit;

/// [after_number]: only right after a number in digits (「克 → g」 not in 「克服」).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub said: Text,
    pub written: Text,
    pub after_number: bool,
}

impl Rule {
    pub fn new(said: &str, written: &str, after_number: bool) -> Self {
        Rule { said: u16s(said), written: u16s(written), after_number }
    }
}

#[derive(Clone, Debug)]
struct Way {
    written: Text,
    after_number: bool,
    unit: bool,
}

#[derive(Clone, Debug, Default)]
pub struct VoiceWriting {
    ways: HashMap<Text, Way>,
    lengths: Vec<usize>,
    // where no said starts, no lookup
    firsts: HashSet<u16>,
}

pub const VERSION: i32 = 1;
pub const HEADER: &str = "# youmo-voice-writing 1";
pub const MAX_RULES: usize = 500;
pub const MAX_SAID: usize = 16;
pub const MAX_WRITTEN: usize = 32;
/// The third field of a rule only after a number.
pub const AFTER_NUMBER: &str = "数字后";
// a file written by hand in traditional characters, as its hint shows it
const AFTER_NUMBER_READ: [&str; 2] = [AFTER_NUMBER, "數字後"];

/// The preset's table: no 度 (most 「N度」 are 百度, 一度), nor 秒 or 百分之 (the polish writes %).
pub const UNITS: [(&str, &str); 15] = [
    ("毫克", "mg"),
    ("克", "g"),
    ("千克", "kg"),
    ("公斤", "kg"),
    ("毫升", "ml"),
    ("升", "L"),
    ("毫米", "mm"),
    ("厘米", "cm"),
    ("米", "m"),
    ("千米", "km"),
    ("公里", "km"),
    ("平方米", "m²"),
    ("平方公里", "km²"),
    ("立方米", "m³"),
    ("摄氏度", "℃"),
];
// words a one-character unit begins, said after a number too (「5克拉」, 「3升级」): no measure there
const KEPT: [&str; 9] = ["克拉", "克隆", "克服", "升级", "升高", "升至", "升到", "米饭", "米粒"];
// the polish writes 「5万」, not 「50000」: its unit follows the 万
const LARGE: &str = "万亿";
const ARROW: &str = "→";

impl VoiceWriting {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn new(units: bool, own: &[Rule]) -> Self {
        let mut ways = HashMap::new();
        if units {
            for (said, written) in UNITS {
                ways.insert(u16s(said), Way { written: u16s(written), after_number: true, unit: true });
            }
        }
        // one's own 「克 → g｜数字后」 still leaves 「5克拉」 be, as the preset does
        for r in own {
            let unit = r.after_number && UNITS.iter().any(|(s, _)| u16s(s) == r.said);
            ways.insert(r.said.clone(), Way { written: r.written.clone(), after_number: r.after_number, unit });
        }
        let mut lengths: Vec<usize> = ways.keys().map(Vec::len).collect::<HashSet<_>>().into_iter().collect();
        lengths.sort_unstable_by(|a, b| b.cmp(a));
        let firsts = ways.keys().filter_map(|k| k.first().copied()).collect();
        VoiceWriting { ways, lengths, firsts }
    }

    pub fn is_empty(&self) -> bool {
        self.ways.is_empty()
    }

    /// [before]: what is in the field before [text], already written: looked at, never written nor matched across.
    pub fn write(&self, text: &[u16], before: &[u16]) -> Text {
        self.written(text, before).0
    }

    /// The text and how many places it wrote anew.
    pub fn written(&self, text: &[u16], before: &[u16]) -> (Text, i32) {
        if self.ways.is_empty() {
            return (text.to_vec(), 0);
        }
        let all = [before, text].concat();
        let mut out = Text::with_capacity(text.len());
        let mut n = 0;
        let mut i = before.len();
        while i < all.len() {
            let at = i;
            let way = if !self.firsts.contains(&all[at]) {
                None
            } else {
                self.lengths.iter().find_map(|&len| {
                    if at + len > all.len() {
                        return None;
                    }
                    let w = self.ways.get(&all[at..at + len])?;
                    let lengths = if w.after_number { said::length_before(&all, at) } else { Vec::new() };
                    let kept = lengths.is_empty() || lengths.iter().any(|l| l.0 < before.len());
                    if self.applies(w, &all, at, at + len, !kept) { Some((w, len, lengths)) } else { None }
                })
            };
            match way {
                None => {
                    out.push(all[i]);
                    i += 1;
                }
                Some((w, len, lengths)) => {
                    // 十分钟 beside 15min: 10min
                    if !number_before(&all, at)
                        && let Some(first) = lengths.last()
                        && out.ends_with(&all[first.0..at])
                    {
                        out.truncate(out.len() - (at - first.0));
                        for (k, l) in lengths.iter().enumerate().rev() {
                            out.extend(l.2.to_string().encode_utf16());
                            out.extend_from_slice(&all[l.1..if k > 0 { lengths[k - 1].0 } else { at }]);
                        }
                        n += 1;
                    }
                    out.extend_from_slice(&w.written);
                    if w.written.len() != len || !starts_with_at(&all, &w.written, at) {
                        n += 1;
                    }
                    i += len;
                }
            }
        }
        (out, n)
    }

    /// [length]: a short length's number said is before it, which goes in digits with it.
    fn applies(&self, way: &Way, text: &[u16], from: usize, to: usize, length: bool) -> bool {
        if way.after_number && !length && !number_before(text, from) {
            return false;
        }
        if !way.unit {
            return true;
        }
        // 「1米8」 is a height; 「1克拉」, 「3升级」 no measure
        if text.get(to).is_some_and(|&c| ascii_digit(c)) {
            return false;
        }
        !KEPT.iter().any(|k| starts_with_at(text, &u16s(k), from))
    }
}

fn number_before(text: &[u16], at: usize) -> bool {
    let mut j = at;
    if j > 0 && among(text[j - 1], LARGE) {
        j -= 1;
    }
    j > 0 && ascii_digit(text[j - 1])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    NoSaid,
    SaidTooLong,
    MarkInSaid,
    NoWritten,
    WrittenTooLong,
    TabInWritten,
    BadFlag,
    TooMany,
    Newer,
}

/// [line] is 1-based.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped {
    pub line: usize,
    pub text: Text,
    pub problem: Problem,
}

/// [unread]: the lines not read and the comments, written back after the rules; [newer]: a later version's file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Read {
    pub rules: Vec<Rule>,
    pub unread: Vec<Text>,
    pub skipped: Vec<Skipped>,
    pub newer: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imported {
    pub rules: Vec<Rule>,
    pub added: i32,
    pub updated: i32,
    pub full: Vec<Rule>,
}

/// What keeps [said] → [written] from being a rule, none if nothing.
pub fn problem(said: &[u16], written: &[u16]) -> Option<Problem> {
    let said_chars = code_point_count(said);
    if said_chars == 0 {
        Some(Problem::NoSaid)
    } else if said_chars > MAX_SAID {
        Some(Problem::SaidTooLong)
    } else if code_points(said).any(|c| !is_letter_or_digit(c)) {
        // typed a part at a time, cut after a mark: a said with one would never be whole
        Some(Problem::MarkInSaid)
    } else if written.is_empty() {
        Some(Problem::NoWritten)
    } else if code_point_count(written) > MAX_WRITTEN {
        Some(Problem::WrittenTooLong)
    } else if written.iter().any(|&c| c < 0x20) {
        Some(Problem::TabInWritten)
    } else {
        None
    }
}

// `# youmo-voice-writing (\d+)`, its number if it fits an Int
fn header_version(line: &[u16]) -> Option<Option<i32>> {
    let prefix = u16s("# youmo-voice-writing ");
    if !crate::jtext::starts_with(line, &prefix) {
        return None;
    }
    let digits = &line[prefix.len()..];
    if digits.is_empty() || !digits.iter().all(|&c| ascii_digit(c)) {
        return None;
    }
    Some(lossy(digits).parse::<i32>().ok())
}

/// `said<Tab>written[<Tab>数字后]` a line (`said → written` too), `#` comments, the header first.
pub fn parse(text: &[u16]) -> Read {
    let text = if text.first() == Some(&0xFEFF) { &text[1..] } else { text };
    let lines = lines(text);
    // a comment may be put above the header by hand
    let head = lines.iter().enumerate().find_map(|(i, l)| header_version(trim(l)).map(|v| (i, v)));
    if let Some((i, Some(version))) = head
        && version > VERSION
    {
        let skipped = vec![Skipped { line: i + 1, text: trim(lines[i]).to_vec(), problem: Problem::Newer }];
        return Read { rules: Vec::new(), unread: Vec::new(), skipped, newer: true };
    }
    let mut rules: Vec<Rule> = Vec::new();
    let mut unread = Vec::new();
    let mut skipped = Vec::new();
    for (i, raw) in lines.iter().enumerate() {
        let line = trim(raw);
        if line.is_empty() || header_version(line).is_some() {
            continue;
        }
        if line.first() == Some(&u16::from(b'#')) {
            unread.push(raw.to_vec());
            continue;
        }
        let why = match rule(line) {
            Err(p) => Some(p),
            Ok(r) => {
                let at = rules.iter().position(|x| x.said == r.said);
                match at {
                    Some(k) => {
                        rules[k] = r;
                        None
                    }
                    None if rules.len() >= MAX_RULES => Some(Problem::TooMany),
                    None => {
                        rules.push(r);
                        None
                    }
                }
            }
        };
        if let Some(problem) = why {
            skipped.push(Skipped { line: i + 1, text: line.to_vec(), problem });
            unread.push(raw.to_vec());
        }
    }
    Read { rules, unread, skipped, newer: false }
}

fn rule(line: &[u16]) -> Result<Rule, Problem> {
    let fields: Vec<&[u16]> = if line.contains(&0x09) {
        line.split(|&c| c == 0x09).map(trim).collect()
    } else {
        let arrow = u16s(ARROW)[0];
        match line.iter().position(|&c| c == arrow) {
            Some(k) => vec![trim(&line[..k]), trim(&line[k + 1..])],
            None => vec![trim(line)],
        }
    };
    let said = fields[0];
    let written = fields.get(1).copied().unwrap_or(&[]);
    let flag = fields.get(2).copied().unwrap_or(&[]);
    let flag_read = AFTER_NUMBER_READ.iter().any(|f| u16s(f) == flag);
    let problem = problem(said, written).or(if fields.len() > 3 || (!flag.is_empty() && !flag_read) {
        Some(Problem::BadFlag)
    } else {
        None
    });
    match problem {
        Some(p) => Err(p),
        None => Ok(Rule { said: said.to_vec(), written: written.to_vec(), after_number: flag_read }),
    }
}

pub fn format(rules: &[Rule], unread: &[Text]) -> Text {
    let mut out = u16s(HEADER);
    out.push(0x0A);
    for r in rules {
        out.extend_from_slice(&r.said);
        out.push(0x09);
        out.extend_from_slice(&r.written);
        if r.after_number {
            out.push(0x09);
            out.extend(u16s(AFTER_NUMBER));
        }
        out.push(0x0A);
    }
    for line in unread {
        out.extend_from_slice(line);
        out.push(0x0A);
    }
    out
}

/// [file]'s rules over [rules]: a said there is replaced, others appended while under [MAX_RULES].
pub fn importing(rules: &[Rule], file: &[Rule]) -> Imported {
    let mut out = rules.to_vec();
    let mut at: HashMap<&[u16], usize> = HashMap::new();
    for (i, r) in rules.iter().enumerate() {
        at.insert(&r.said, i);
    }
    let (mut added, mut updated) = (0, 0);
    let mut full = Vec::new();
    for r in file {
        match at.get(&r.said[..]) {
            Some(&i) => {
                if out[i] != *r {
                    updated += 1;
                }
                out[i] = r.clone();
            }
            None if out.len() < MAX_RULES => {
                out.push(r.clone());
                added += 1;
            }
            None => full.push(r.clone()),
        }
    }
    Imported { rules: out, added, updated, full }
}
