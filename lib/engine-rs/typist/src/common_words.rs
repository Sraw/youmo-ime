//! 常用词's page, as Android's `CommonWordsFragment` has it of `CommonWords`: the file as a list, an entry checked, the
//! list written over the file, another's list laid over it.

use crate::typist::Typist;
use std::collections::HashMap;
use youmo_engine::phrase::{CommonWords, Problem, Word, WordKind};
use youmo_engine::pinyin::syllables;
use youmo_engine::user::word_lists;
use youmo_engine_ffi::Utf16;

/// A word as the page lists it: [keys] what it is typed by, the last on full pinyin's 26 keys alone where [full_only].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommonWord {
    pub text: String,
    pub pinyin: String,
    pub replacements: Vec<String>,
    pub keys: Vec<String>,
    pub full_only: bool,
}

/// Nor a file of more: a word list picked by mistake, every word of it looked up for nothing.
pub const MAX_LINES: usize = 20_000;

/// The reasons [CommonImport] gives, as many as the dialog shows, and how much of a line.
const SHOWN: usize = 8;
const LINE_SHOWN: usize = 64;

/// What an import came to, [list] then whole; [skipped] lines by number (from 1), text and `CommonWords.Problem`;
/// [full] the words there was no room for: the first of each, [passed] them all.
#[derive(Debug, PartialEq, Eq)]
pub struct CommonImport {
    pub list: Vec<CommonWord>,
    pub added: usize,
    pub updated: usize,
    pub skipped: Vec<(usize, String, &'static str)>,
    pub full: Vec<String>,
    pub passed: usize,
}

// Kotlin's names
fn named(p: Problem) -> &'static str {
    match p {
        Problem::NoReplacement => "NO_REPLACEMENT",
        Problem::NoPinyin => "NO_PINYIN",
        Problem::BadPinyin => "BAD_PINYIN",
        Problem::TooLong => "TOO_LONG",
        Problem::TooMany => "TOO_MANY",
        Problem::BlankInReplacement => "BLANK_IN_REPLACEMENT",
        Problem::Newer => "NEWER",
    }
}

fn listed(w: &Word) -> CommonWord {
    let keys = CommonWords::keys(w, &|s| Some(syllables().spelling(s).to_string()), true, &|_| None);
    let full_only = w.syllables.len() == 2 && keys.last().is_some_and(|(kind, _)| *kind == WordKind::Initials);
    CommonWord {
        text: w.text.clone(),
        pinyin: w.pinyin(),
        replacements: w.replacements.clone(),
        keys: keys.into_iter().map(|(_, key)| key).collect(),
        full_only,
    }
}

fn words(list: &[CommonWord]) -> Result<CommonWords, String> {
    let of = |w: &CommonWord| {
        let syllables = CommonWords::syllables(&w.text, &w.pinyin)?;
        Some(Word { text: w.text.clone(), syllables, replacements: w.replacements.clone() })
    };
    list.iter()
        .map(of)
        .collect::<Option<Vec<_>>>()
        .map(CommonWords::of)
        .ok_or_else(|| "a word without its pinyin".into())
}

fn parsed(text: &str) -> CommonWords {
    CommonWords::parse(text, &|_| HashMap::new()).words
}

/// The file's words; none for a later version's, which is not to be shown, nor saved over.
pub fn common_words_of(text: &str) -> Option<Vec<CommonWord>> {
    let read = parsed(text);
    (!read.newer).then(|| read.words.iter().map(listed).collect())
}

/// The dialog's fields as a word, or the `CommonWords.Problem` with them.
pub fn common_word(text: &str, pinyin: &str, replacements: &[String]) -> Result<CommonWord, &'static str> {
    let syllables = CommonWords::syllables(text, pinyin);
    match (CommonWords::problem(text, syllables.as_deref(), replacements), syllables) {
        (None, Some(syllables)) => {
            Ok(listed(&Word { text: text.to_string(), syllables, replacements: CommonWords::clean(replacements) }))
        }
        (problem, _) => Err(named(problem.unwrap_or(Problem::NoPinyin))),
    }
}

/// [list] as the file, the lines [file] has that are not words kept. An error for a later version's.
pub fn common_words_text(list: &[CommonWord], file: &str) -> Result<String, String> {
    let read = parsed(file);
    if read.newer {
        return Err("a later version's common words".into());
    }
    Ok(CommonWords::merged(&read, &words(list)?, &read).format())
}

/// More lines than an import takes: no list of common words.
pub fn too_long(text: &str) -> bool {
    // a line may end in \r alone, as the parse has it
    text.replace("\r\n", "\n").split_terminator(['\n', '\r']).nth(MAX_LINES).is_some()
}

impl Typist {
    /// [bytes], a user's file, laid over [list]; words it gives no pinyin take the dictionary's.
    pub fn import_common_words(&self, list: &[CommonWord], bytes: &[u8]) -> Result<CommonImport, String> {
        let text = word_lists::picked_text(bytes)?;
        if too_long(&text) {
            return Err(format!("这不像常用词文件：超过 {MAX_LINES} 行"));
        }
        let guess = |asked: &[String]| {
            let texts = asked.iter().map(|t| Utf16::from(t.as_str())).collect();
            let found = self.engine.pinyins_of(texts).unwrap_or_default();
            found.into_iter().map(|t| (t.text.lossy(), t.value.map(|v| v.lossy()))).collect()
        };
        let read = CommonWords::parse(&text, &guess);
        let made = words(list)?.importing(&read.words);
        Ok(CommonImport {
            list: made.words.words.iter().map(listed).collect(),
            added: made.added,
            updated: made.updated,
            passed: read.skipped.len() + made.full.len(),
            skipped: read
                .skipped
                .into_iter()
                .take(SHOWN)
                .map(|s| (s.line, s.text.chars().take(LINE_SHOWN).collect(), named(s.problem)))
                .collect(),
            full: made.full.into_iter().take(SHOWN).map(|w| w.text).collect(),
        })
    }
}
