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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::user::fixture::entry;

    fn read(text: &str) -> Result<WordPack, String> {
        parse(text.lines(), "p.words").map_err(|e| e.to_string())
    }

    #[test]
    fn a_pack_names_its_layer_and_scores_its_words() {
        let pack = "\u{FEFF}# youmo words 1\n# layer: 2026q1\n# from the pipeline\n\n搭子\tda'zi\t-5.6\n绿 lü -4\n";
        let words =
            vec![Word { entry: entry("搭子", "da zi"), score: -5.6 }, Word { entry: entry("绿", "lv"), score: -4.0 }];
        assert_eq!(read(pack), Ok(WordPack { layer: "2026q1".into(), words }));
        assert_eq!(read("# youmo words 1\n").map(|p| p.layer), Ok(DEFAULT_LAYER.into()));
        assert!(is_pack("\u{FEFF}# youmo words 1\r"));
        // a later version is a pack still, so it is not taken for a dictionary
        assert!(is_pack("# youmo words 2") && !is_pack("你 ni 0"));
    }

    #[test]
    fn what_is_not_a_pack_says_where() {
        let long = format!("# layer: {}", "x".repeat(65));
        let long_name = format!("bad layer name \"{}\"", "x".repeat(65));
        let word = "expected \"word pin'yin log10P\"";
        let rows = [
            (1, "not a word pack: expected \"# youmo words 1\"", "你 ni 0"),
            (1, "a word pack of another version: expected \"# youmo words 1\"", "# youmo words 2\n搭子 da'zi -1"),
            (1, "not a word pack: empty", ""),
            (2, "bad layer name \"a b\"", "# youmo words 1\n# layer: a b"),
            (2, "bad layer name \"\"", "# youmo words 1\n# layer:"),
            (2, "bad layer name \"a,b\"", "# youmo words 1\n# layer: a,b"),
            (2, &long_name, &format!("# youmo words 1\n{long}")),
            (3, word, "# youmo words 1\n搭子 da'zi -1\n搭子 da'zi"),
            (2, word, "# youmo words 1\n搭子 da'zi 0.5"),
            (2, word, "# youmo words 1\n搭子 da'zi NaN"),
            (2, word, "# youmo words 1\n搭子 da -1"),
            (2, word, "# youmo words 1\n搭子 xx'zi -1"),
        ];
        for (line, message, text) in rows {
            assert_eq!(read(text), Err(format!("p.words:{line}: {message}")), "{text}");
        }
    }
}
