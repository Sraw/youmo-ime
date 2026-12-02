// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::Entry;
use super::imports::word_text;
use super::source_text::{fields, is_blank, is_whitespace, java_float, trim, trim_end};
use std::fmt;

/// New words shipped sooner than a release (`WordPack`), UTF-8 text: [HEADER] first, then `# layer: name` (the
/// words' layer for the prior, [DEFAULT_LAYER] without it) and lines of text, `pin'yin`, log10 probability on the
/// unigram scale. Words the model knows keep its score.
#[derive(Clone, Debug, PartialEq)]
pub struct WordPack {
    pub layer: String,
    pub words: Vec<Word>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub entry: Entry,
    pub score: f32,
}

/// `SourceException`: what is wrong, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceError {
    pub source: String,
    pub line: usize,
    pub message: String,
}

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.source, self.line, self.message)
    }
}

impl std::error::Error for SourceError {}

pub const HEADER: &str = "# youmo words 1";
pub const DEFAULT_LAYER: &str = "pack";
const LAYER_KEY: &str = "# layer:";
const KIND: &str = "# youmo words";
const MAX_NAME: usize = 64;

/// Whether [first_line] starts a pack of any version (as against a libime dictionary); [parse] says whether this
/// one reads it.
pub fn is_pack(first_line: &str) -> bool {
    clean(first_line).starts_with(KIND)
}

fn clean(line: &str) -> &str {
    trim_end(line.strip_prefix('\u{FEFF}').unwrap_or(line))
}

/// A layer name fitting `name=value,...` lists and the log's `writeUTF`: no comma, `=` or space, 1 to 64 UTF-16
/// units.
pub fn valid_layer(name: &str) -> bool {
    (1..=MAX_NAME).contains(&name.encode_utf16().count())
        && !name.contains(|c| c == ',' || c == '=' || is_whitespace(c))
}

pub fn parse<'l>(lines: impl IntoIterator<Item = &'l str>, source: &str) -> Result<WordPack, SourceError> {
    let fail = |line, message: String| SourceError { source: source.to_string(), line, message };
    let mut rest = lines.into_iter();
    let first = rest.next().ok_or_else(|| fail(1, "not a word pack: empty".into()))?;
    if !is_pack(first) {
        return Err(fail(1, format!("not a word pack: expected \"{HEADER}\"")));
    }
    if clean(first) != HEADER {
        return Err(fail(1, format!("a word pack of another version: expected \"{HEADER}\"")));
    }
    let mut layer = DEFAULT_LAYER.to_string();
    let mut words = Vec::new();
    for (i, line) in rest.enumerate() {
        let (line, n) = (trim_end(line), i + 2);
        if is_blank(line) {
            continue;
        }
        if let Some(name) = line.strip_prefix(LAYER_KEY) {
            let name = trim(name);
            if !valid_layer(name) {
                return Err(fail(n, format!("bad layer name \"{name}\"")));
            }
            layer = name.to_string();
        } else if !line.starts_with('#') {
            words.push(word(line).ok_or_else(|| fail(n, "expected \"word pin'yin log10P\"".into()))?);
        }
    }
    Ok(WordPack { layer, words })
}

fn word(line: &str) -> Option<Word> {
    let f = fields(line);
    if f.len() != 3 {
        return None;
    }
    let score = java_float(f[2]).filter(|s| s.is_finite() && *s <= 0.0)?;
    Some(Word { entry: word_text::entry(f[0], f[1])?, score })
}
