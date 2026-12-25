// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What a word page's 撤销 needs of a removal, as a text: a page's engine or process is not the one that undoes it.

use crate::learn::LearnRecord;
use crate::learn::control::log_rewrites;
use crate::text::{Text, lossy, u16s};
use crate::user::{Entry, word_lists};

/// What the record wrote, and what left the lists: added words with their places, voice's 总是换, blocked words and
/// English's; or an import.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Removal {
    pub(super) records: Vec<LearnRecord>,
    /// The words' rows as they were, for once the records are folded.
    pub(super) rows: Vec<LearnRecord>,
    pub(super) added: Vec<(usize, Entry)>,
    pub(super) always: Vec<String>,
    pub(super) blocked: Vec<Entry>,
    pub(super) english: Vec<Text>,
    /// An import taken back: its batch and words, as they were written.
    pub(super) imports: Vec<LearnRecord>,
}

impl Removal {
    /// The records in hex, then a line a word.
    pub fn text(&self) -> String {
        let mut out = hex(&self.records);
        if !self.rows.is_empty() {
            out += &format!("\nrows\t{}", hex(&self.rows));
        }
        for (place, e) in &self.added {
            out += &format!("\nadded\t{place}\t{}\t{}", field(&lossy(&e.text)), lossy(&e.spelled()));
        }
        for e in &self.blocked {
            out += &format!("\nblocked\t{}\t{}", field(&lossy(&e.text)), lossy(&e.spelled()));
        }
        self.always.iter().for_each(|t| out += &format!("\nalways\t{}", field(t)));
        self.english.iter().for_each(|t| out += &format!("\nenglish\t{}", field(&lossy(t))));
        if !self.imports.is_empty() {
            out += &format!("\nimports\t{}", hex(&self.imports));
        }
        out
    }

    /// None for a text of another build or cut short: nothing is then put back.
    pub fn of(text: &str) -> Option<Removal> {
        let mut lines = text.split('\n');
        let mut out = Removal { records: unhex(lines.next()?)?, ..Removal::default() };
        for line in lines {
            match line.split('\t').collect::<Vec<_>>()[..] {
                ["rows", rows] => out.rows = unhex(rows)?,
                ["imports", records] => out.imports = unhex(records)?,
                ["added", place, text, pinyin] => {
                    out.added.push((place.parse().ok()?, word_lists::entry(&unfield(text), pinyin)?));
                }
                ["blocked", text, pinyin] => out.blocked.push(word_lists::blocked_entry(&unfield(text), pinyin)?),
                ["always", text] => out.always.push(unfield(text)),
                ["english", text] => out.english.push(u16s(&unfield(text))),
                _ => return None,
            }
        }
        Some(out)
    }
}

fn hex(records: &[LearnRecord]) -> String {
    log_rewrites::packed(records).iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<LearnRecord>> {
    let digit = |b: u8| (b as char).to_digit(16);
    let pairs = text.as_bytes().chunks(2);
    let bytes: Vec<u8> = pairs.map(|p| Some((digit(p[0])? << 4 | digit(*p.get(1)?)?) as u8)).collect::<Option<_>>()?;
    log_rewrites::unpacked(&bytes)
}

// a word may have a tab or a line's end in it, which here part fields and lines
fn field(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n")
}

fn unfield(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        out.push(match (c, chars.as_str().chars().next()) {
            ('\\', Some(e @ ('\\' | 't' | 'n'))) => {
                chars.next();
                match e {
                    't' => '\t',
                    'n' => '\n',
                    _ => e,
                }
            }
            _ => c,
        });
    }
    out
}
