// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 笔画's lists as lines, the format ime-eval's `stroke-dump` writes for the Kotlin engine: the two outputs
//! compare byte for byte (`parity/stroke/`, specs/rust-engine.md).
//!
//! A script's line is an input, echoed as `#input`; a line starting with `@` sets what follows, and is echoed.
//! `@mode` picks what an input is:
//!
//! - `session` (the default): a pattern of `h s p n z`, `*` and `'` typed into a fresh 笔画 session after the
//!   text set by `@before <text>` (`-` for none): its candidates, `C<TAB>i<TAB>text`, then `N<TAB>how many`.
//! - `lookup`: strokes typed after pinyin's 笔画查字 key: its characters as `C` lines, then `N`.
//! - `filter`: strokes drawn, a tab and another input method's candidates (space-separated), which 笔画筛选
//!   keeps: `C` lines, then `N`; `@look-ahead <n>` and `@singles <n>` as its settings have them.
//! - `index`: a pattern's characters (`C<TAB>i<TAB>text<TAB>score bits<TAB>held back 0/1`) and those of just its
//!   strokes (`W<TAB>i<TAB>text`, `@whole <n>` of them); a pattern with `'`, its words (`F<TAB>i<TAB>text`, the walk
//!   looking at `@most <n>`).
//!
//! `@limit <n>` caps the `C` and `F` lines an input writes (20 unless set); `@mainland off` drops the mainland's
//! stroke orders (`on` as `charinfo.data` has them); `@keys screen` types a session's pattern by its screen keys
//! (`letters`: as written), which must come to the same.

use super::filter::{LOOK_AHEAD, SINGLES};
use super::words::MAX_LOOKED;
use super::{
    CandidateSource, Mainland, NoUser, StrokeFilter, StrokeFinder, StrokeIndex, StrokeKeys, StrokeWords, Strokes,
    lookup_found, utf16,
};
use crate::data::{CharInfo, PinyinData, WordIndex};
use crate::lattice::{ModelScores, TextWords};
use std::fmt::Write;

/// What a dump reads: the data and what is made of it once.
pub struct StrokeParts<'p, 'a> {
    pub data: &'p PinyinData<'a>,
    pub index: &'p WordIndex<'p, 'a>,
    pub strokes: &'p Strokes<'a>,
    pub words: &'p StrokeWords<'p, 'a>,
    pub char_info: Option<&'p CharInfo<'a>>,
}

/// A character's score as `EngineAssets.strokes` gives the table: its unigram, -inf for one the model lacks.
pub fn char_score<'p, 'a>(data: &'p PinyinData<'a>, index: &'p WordIndex<'p, 'a>) -> super::strokes::CharScore<'p> {
    Box::new(move |text: &[u16]| {
        let id = index.find(text);
        if id < 0 { f32::NEG_INFINITY } else { data.model.score1(id) }
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Session,
    Lookup,
    Filter,
    Index,
}

/// A script run a line at a time, so a caller can time each.
pub struct StrokeDump<'p, 'a> {
    parts: &'p StrokeParts<'p, 'a>,
    with_mainland: StrokeIndex<'p, 'a>,
    without: StrokeIndex<'p, 'a>,
    mode: Mode,
    before: Vec<u16>,
    limit: usize,
    mainland: bool,
    look_ahead: usize,
    singles: usize,
    whole: usize,
    most: usize,
}

impl<'p, 'a> StrokeDump<'p, 'a> {
    pub fn new(parts: &'p StrokeParts<'p, 'a>) -> Self {
        let orders: &'p dyn Mainland = match parts.char_info {
            Some(c) => c,
            None => &(),
        };
        StrokeDump {
            parts,
            with_mainland: StrokeIndex::new(parts.strokes, orders),
            without: StrokeIndex::new(parts.strokes, &()),
            mode: Mode::Session,
            before: Vec::new(),
            limit: 20,
            mainland: true,
            look_ahead: LOOK_AHEAD,
            singles: SINGLES,
            whole: 3,
            most: MAX_LOOKED,
        }
    }

    fn index(&self) -> &StrokeIndex<'p, 'a> {
        if self.mainland { &self.with_mainland } else { &self.without }
    }

    fn orders(&self) -> &'p dyn Mainland {
        match self.parts.char_info {
            Some(c) if self.mainland => c,
            _ => &(),
        }
    }

    /// One line of a script: a setting, an input, or nothing.
    pub fn line(&mut self, line: &str, out: &mut String) -> Result<(), String> {
        let line = line.trim();
        if line.is_empty() {
            return Ok(());
        }
        if let Some(directive) = line.strip_prefix('@') {
            self.set(directive)?;
            let _ = writeln!(out, "{line}");
            return Ok(());
        }
        let _ = writeln!(out, "#{line}");
        match self.mode {
            Mode::Session => self.session(line, out),
            Mode::Lookup => {
                let found = lookup_found(self.parts.strokes, &utf16(line), |_| false);
                write_list(out, found.iter().map(Vec::as_slice), self.limit);
            }
            Mode::Filter => self.filter(line, out)?,
            Mode::Index => self.index_lines(line, out),
        }
        Ok(())
    }

    fn set(&mut self, directive: &str) -> Result<(), String> {
        let (name, arg) = directive.split_once(' ').unwrap_or((directive, ""));
        let number = || arg.parse::<usize>().map_err(|_| format!("@{name} {arg}: not a count"));
        match name {
            "mode" => {
                self.mode = match arg {
                    "session" => Mode::Session,
                    "lookup" => Mode::Lookup,
                    "filter" => Mode::Filter,
                    "index" => Mode::Index,
                    _ => return Err(format!("no mode {arg}")),
                }
            }
            "before" => self.before = if arg == "-" { Vec::new() } else { utf16(arg) },
            "limit" => self.limit = number()?,
            "mainland" => self.mainland = arg == "on",
            "keys" => {}
            "look-ahead" => self.look_ahead = number()?,
            "singles" => self.singles = number()?,
            "whole" => self.whole = number()?,
            "most" => self.most = number()?,
            _ => return Err(format!("no setting @{name}")),
        }
        Ok(())
    }

    fn session(&self, pattern: &str, out: &mut String) {
        // typed by the screen's keys, read back as the session reads them
        let typed: Vec<u16> = utf16(pattern)
            .into_iter()
            .map(|c| match Strokes::KEYS.iter().position(|&k| k == c) {
                Some(i) => StrokeKeys::pattern_char(StrokeKeys::CHARS[i]).unwrap_or(c),
                None => c,
            })
            .collect();
        let text_words = TextWords::new(&self.parts.data.model, self.parts.index, ModelScores(&self.parts.data.model));
        let finder = StrokeFinder::new(self.index(), self.parts.words, &text_words, &NoUser);
        let found = finder.found(&typed, &self.before);
        write_list(out, found.iter().map(|f| f.text.as_slice()), self.limit);
    }

    fn filter(&self, line: &str, out: &mut String) -> Result<(), String> {
        let (drawn, list) = line.split_once('\t').ok_or_else(|| format!("no candidates: {line}"))?;
        let mut source = Listed(list.split(' ').filter(|t| !t.is_empty()).map(utf16).collect());
        let mut filter = StrokeFilter::new(self.parts.strokes, self.orders(), self.look_ahead, self.singles);
        utf16(drawn).into_iter().for_each(|c| filter.stroke(c));
        let mut shown = Vec::new();
        while let Some((_, text)) = filter.kept_at(&mut source, shown.len()) {
            shown.push(text.to_vec());
        }
        write_list(out, shown.iter().map(Vec::as_slice), self.limit);
        Ok(())
    }

    fn index_lines(&self, pattern: &str, out: &mut String) {
        let p = utf16(pattern);
        if p.contains(&StrokeKeys::SEPARATOR) {
            let parts: Vec<Vec<u16>> = p.split(|&c| c == StrokeKeys::SEPARATOR).map(<[u16]>::to_vec).collect();
            for (i, w) in self.parts.words.find(&parts, self.most).take(self.limit).enumerate() {
                let _ = writeln!(out, "F\t{i}\t{}", String::from_utf16_lossy(&w));
            }
            return;
        }
        let index = self.index();
        for (i, c) in index.chars(&p).take(self.limit).enumerate() {
            let bits = self.parts.strokes.score_of(&c).to_bits();
            let held = index.held_back(&c, &p) as u8;
            let _ = writeln!(out, "C\t{i}\t{}\t{bits:08x}\t{held}", String::from_utf16_lossy(&c));
        }
        for (i, c) in index.whole(&p, self.whole).iter().enumerate() {
            let _ = writeln!(out, "W\t{i}\t{}", String::from_utf16_lossy(c));
        }
    }
}

// the first [limit] as `C` lines, then how many in all
fn write_list<'t>(out: &mut String, texts: impl Iterator<Item = &'t [u16]>, limit: usize) {
    let mut n = 0;
    for t in texts {
        if n < limit {
            let _ = writeln!(out, "C\t{n}\t{}", String::from_utf16_lossy(t));
        }
        n += 1;
    }
    let _ = writeln!(out, "N\t{n}");
}

// another input method's list, as given
struct Listed(Vec<Vec<u16>>);

impl CandidateSource for Listed {
    fn candidates(&mut self, from: usize, count: usize) -> Vec<Vec<u16>> {
        let to = (from.saturating_add(count)).min(self.0.len());
        self.0[from.min(to)..to].to_vec()
    }
}

/// ime-eval's `StrokeDump.run`: each line of [script] in turn.
pub fn run(parts: &StrokeParts, script: &[&str], out: &mut String) -> Result<(), String> {
    let mut dump = StrokeDump::new(parts);
    script.iter().try_for_each(|line| dump.line(line, out))
}
