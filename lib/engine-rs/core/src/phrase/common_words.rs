// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{PhraseKeys, distinct, kt_is_blank, kt_is_whitespace, kt_lines, kt_trim, len16, regex_space};
use crate::pinyin::syllables;
use crate::util::LinkedMap;
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

/// `CommonWords.Word`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    pub syllables: Vec<i32>,
    pub replacements: Vec<String>,
}

impl Word {
    /// As the file writes it: `mi'zi'pang`.
    pub fn pinyin(&self) -> String {
        self.syllables.iter().map(|&s| syllables().spelling(s)).collect::<Vec<_>>().join("'")
    }
}

/// `CommonWords.Kind`: also the order replacements go when several words share a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WordKind {
    Whole,
    FirstThree,
    Initials,
}

/// `CommonWords.Problem`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    NoReplacement,
    NoPinyin,
    BadPinyin,
    TooLong,
    TooMany,
    BlankInReplacement,
    Newer,
}

/// `CommonWords.Skipped`: [line] is 1-based.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped {
    pub line: usize,
    pub text: String,
    pub problem: Problem,
}

/// `CommonWords.Read`.
pub struct Read {
    pub words: CommonWords,
    pub skipped: Vec<Skipped>,
}

/// `CommonWords.Imported`.
pub struct Imported {
    pub words: CommonWords,
    pub added: usize,
    pub updated: usize,
    pub full: Vec<Word>,
}

/// `CommonWords.Found`: a replacement offered for [word], first of [words] (all words offering it under these
/// keys: deleting removes it from each).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub text: String,
    pub word: String,
    pub words: Vec<String>,
}

/// 常用词: words the user wants replaced by others (`米字旁 → 米、糸`); typing a word puts its replacements first,
/// the word itself after them as ranked (`CommonWords.kt`).
///
/// Each word is keyed ([`WordKind`]) by its whole pinyin, its first three characters' pinyin (4+ characters), and
/// its initials (3+ syllables, or 2 on full pinyin's 26 keys only: elsewhere two initials spell a syllable). The
/// file and export are one text: a header, then a word per line with its replacements, tab-separated; an optional
/// reading in brackets (`重庆[chong'qing]`), else the dictionary's at import, kept. Unread lines are written back
/// as they were; a later-version file ([newer](Self::newer)) is not overwritten.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommonWords {
    pub words: Vec<Word>,
    /// Lines not read, written back after the words.
    pub unread: Vec<String>,
    /// From a later-version file: no words, never written over.
    pub newer: bool,
}

const SEPARATOR: char = '\'';
const MAX_WAYS: usize = 4;
const HEADER_PREFIX: &str = "# youmo-common-words ";

#[derive(Clone, Debug)]
struct Hit {
    word: usize,
    kind: WordKind,
    // where its syllables end in the key (0 and its length too)
    ends: Vec<usize>,
}

struct KeyParts {
    kind: WordKind,
    parts: Vec<String>,
}

/// Spells a syllable as typed; None where it cannot be.
pub type Spell<'a> = &'a dyn Fn(i32) -> Option<String>;
/// Another spelling of a syllable's.
pub type Also<'a> = &'a dyn Fn(&str) -> Option<String>;
/// Readings for words given none, by word (the dictionary's at import).
pub type Guess<'a> = &'a dyn Fn(&[String]) -> HashMap<String, Option<String>>;

impl CommonWords {
    /// A later version reads as none ([newer](Self::newer)).
    pub const VERSION: i32 = 1;
    pub const MAX_WORDS: usize = 2000;
    pub const MAX_REPLACEMENTS: usize = 9;
    pub const MAX_REPLACEMENT_CHARS: usize = 32;
    /// With a given reading; one read by the dictionary may be as long as it reads.
    pub const MAX_WORD_CHARS: usize = 16;
    /// A longer word is also keyed by this many first characters.
    pub const FIRST: usize = 3;

    pub fn header() -> String {
        format!("{HEADER_PREFIX}{}", Self::VERSION)
    }

    /// `of`: already checked by [problem](Self::problem) (the settings' list).
    pub fn of(words: Vec<Word>) -> Self {
        CommonWords { words, unread: Vec::new(), newer: false }
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// `format`. Panics on a later version's words, which are not written over (Kotlin's `check`).
    pub fn format(&self) -> String {
        assert!(!self.newer, "a later version's common words are not written over");
        let mut out = Self::header();
        out.push('\n');
        for w in &self.words {
            out.push_str(&format!("{}[{}]", w.text, w.pinyin()));
            for r in &w.replacements {
                out.push('\t');
                out.push_str(r);
            }
            out.push('\n');
        }
        for line in &self.unread {
            out.push_str(line);
            out.push('\n');
        }
        out
    }

    /// `without`: a word left with no replacements goes.
    pub fn without(&self, texts: &[String], replacement: &str) -> CommonWords {
        let words = self
            .words
            .iter()
            .filter_map(|w| {
                if !texts.contains(&w.text) {
                    return Some(w.clone());
                }
                let left: Vec<String> = w.replacements.iter().filter(|r| *r != replacement).cloned().collect();
                (!left.is_empty()).then(|| Word { replacements: left, ..w.clone() })
            })
            .collect();
        CommonWords { words, unread: self.unread.clone(), newer: self.newer }
    }

    /// `importing`: [file]'s words over these: a known word is replaced, others appended while under
    /// [MAX_WORDS](Self::MAX_WORDS); the rest are [full](Imported::full).
    pub fn importing(&self, file: &CommonWords) -> Imported {
        let mut out = self.words.clone();
        let at: HashMap<&str, usize> = self.words.iter().enumerate().map(|(i, w)| (w.text.as_str(), i)).collect();
        let (mut added, mut updated) = (0, 0);
        let mut full = Vec::new();
        for w in &file.words {
            if let Some(&i) = at.get(w.text.as_str()) {
                if out[i] != *w {
                    updated += 1;
                }
                out[i] = w.clone();
            } else if out.len() < Self::MAX_WORDS {
                out.push(w.clone());
                added += 1;
            } else {
                full.push(w.clone());
            }
        }
        Imported {
            words: CommonWords { words: out, unread: self.unread.clone(), newer: self.newer },
            added,
            updated,
            full,
        }
    }

    /// `index`: the words by key: [spell] types a syllable (None: cannot, dropping that key); [also] another
    /// spelling; [initials_of_two] whether two-syllable words get an initials key.
    pub fn index(&self, spell: Spell, initials_of_two: bool, also: Also) -> Index {
        let mut by_key: HashMap<String, Vec<Hit>> = HashMap::new();
        for (i, w) in self.words.iter().enumerate() {
            for k in key_parts(w, spell, initials_of_two, also) {
                let mut ends = vec![0];
                for p in &k.parts {
                    ends.push(ends.last().unwrap() + len16(p));
                }
                by_key.entry(k.parts.concat()).or_default().push(Hit { word: i, kind: k.kind, ends });
            }
        }
        Index { words: self.words.clone(), by_key, keys_by_length: OnceCell::new() }
    }

    /// `merged`: three-way merge of [mine] (since [base]) over [theirs] (the file now; settings page and keyboard
    /// both write it); words [theirs] added go after.
    pub fn merged(base: &CommonWords, mine: &CommonWords, theirs: &CommonWords) -> CommonWords {
        // the file's unread lines stay as it has them
        if theirs.words == base.words {
            return CommonWords { words: mine.words.clone(), unread: theirs.unread.clone(), newer: theirs.newer };
        }
        let before: HashMap<&str, &Word> = base.words.iter().map(|w| (w.text.as_str(), w)).collect();
        let now: HashMap<&str, &Word> = theirs.words.iter().map(|w| (w.text.as_str(), w)).collect();
        let mut out: LinkedMap<String, Word> = LinkedMap::new();
        for w in &mine.words {
            if before.get(w.text.as_str()) != Some(&w) {
                out.insert(w.text.clone(), w.clone());
            } else if let Some(n) = now.get(w.text.as_str()) {
                out.insert(w.text.clone(), (*n).clone());
            }
        }
        for w in &theirs.words {
            if !out.contains_key(&w.text) && !before.contains_key(w.text.as_str()) {
                out.insert(w.text.clone(), w.clone());
            }
        }
        CommonWords { words: out.values().cloned().collect(), unread: theirs.unread.clone(), newer: theirs.newer }
    }

    /// `keys`: [word]'s keys in [`WordKind`] order (none if a syllable cannot be typed); with [also], one key per
    /// spelling, 4 at most per kind.
    pub fn keys(word: &Word, spell: Spell, initials_of_two: bool, also: Also) -> Vec<(WordKind, String)> {
        key_parts(word, spell, initials_of_two, also).into_iter().map(|k| (k.kind, k.parts.concat())).collect()
    }

    /// `fullPinyinAlso`: full pinyin's `ue` for `ve` (lüe, nüe).
    pub fn full_pinyin_also(spelling: &str) -> Option<String> {
        (spelling.ends_with("ve") && len16(spelling) == 3).then(|| format!("{}ue", &spelling[..spelling.len() - 2]))
    }

    /// `problem`: what keeps the entry from being a word, None if nothing; [replacements] before
    /// [clean](Self::clean): all blank means none.
    pub fn problem(text: &str, syllables: Option<&[i32]>, replacements: &[String]) -> Option<Problem> {
        let kept = Self::clean(replacements);
        if text.chars().count() > Self::MAX_WORD_CHARS
            || replacements.iter().any(|r| r.chars().count() > Self::MAX_REPLACEMENT_CHARS)
        {
            Some(Problem::TooLong)
        } else if replacements.iter().any(|r| kt_trim(r).chars().any(kt_is_whitespace)) {
            // a word, not a sentence: refuse blanks rather than silently join
            Some(Problem::BlankInReplacement)
        } else if kept.is_empty() {
            Some(Problem::NoReplacement)
        } else if syllables.is_none() {
            Some(Problem::NoPinyin)
        } else {
            None
        }
    }

    /// `clean`: trimmed, none blank, each once, [MAX_REPLACEMENTS](Self::MAX_REPLACEMENTS) at most.
    pub fn clean(replacements: &[String]) -> Vec<String> {
        distinct(replacements.iter().map(|r| kt_trim(r).to_string()).filter(|r| !r.is_empty()))
            .into_iter()
            .take(Self::MAX_REPLACEMENTS)
            .collect()
    }

    /// `syllables`: [pinyin] (`chong'qing`, `chong qing`, `chongqing`) as syllables, as `WordLists.entry` reads it;
    /// None if it does not read.
    pub fn syllables(text: &str, pinyin: &str) -> Option<Vec<i32>> {
        word_lists_entry(text, pinyin)
    }

    /// `parse`: the file or a user's edit of it: a word per line with blank-separated replacements; `#` comments.
    /// A word without a bracketed reading takes [guess]'s, else is skipped. Duplicate words merge. Skipped lines and
    /// comments are kept ([unread](Self::unread)) and written after the words. A later version's header reads as
    /// none ([newer](Self::newer)).
    pub fn parse(text: &str, guess: Guess) -> Read {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        if let Some((number, header)) = later(text) {
            let words = CommonWords { words: Vec::new(), unread: Vec::new(), newer: true };
            return Read { words, skipped: vec![Skipped { line: number, text: header, problem: Problem::Newer }] };
        }
        let lines = lines(text);
        let mut skipped = Vec::new();
        let unguessed: Vec<String> = distinct(lines.iter().filter(|l| l.pinyin.is_none()).map(|l| l.word.clone()));
        let guessed = if unguessed.is_empty() { HashMap::new() } else { guess(&unguessed) };
        let mut words: LinkedMap<String, Word> = LinkedMap::new();
        for l in &lines {
            let pinyin = l.pinyin.clone().or_else(|| guessed.get(&l.word).cloned().flatten());
            let syllables = pinyin.and_then(|p| Self::syllables(&l.word, &p));
            let problem = Self::problem(&l.word, syllables.as_deref(), &l.replacements).or_else(|| {
                (!words.contains_key(&l.word) && words.len() >= Self::MAX_WORDS).then_some(Problem::TooMany)
            });
            let Some(syllables) = syllables.filter(|_| problem.is_none()) else {
                // a given reading that fails is wrong; a dictionary miss is none
                let why = if problem == Some(Problem::NoPinyin) && l.pinyin.is_some() {
                    Some(Problem::BadPinyin)
                } else {
                    problem
                };
                skipped.push(Skipped {
                    line: l.number,
                    text: l.raw.clone(),
                    problem: why.unwrap_or(Problem::NoPinyin),
                });
                continue;
            };
            let before = words.get(&l.word);
            let mut all: Vec<String> = before.map(|b| b.replacements.clone()).unwrap_or_default();
            all.extend(l.replacements.iter().cloned());
            let syllables = before.map_or(syllables, |b| b.syllables.clone());
            words.insert(l.word.clone(), Word { text: l.word.clone(), syllables, replacements: Self::clean(&all) });
        }
        // comments kept too, in order among skipped lines (all after the words); the header is rewritten
        let mut unread: Vec<(usize, String)> = skipped.iter().map(|s| (s.line, s.text.clone())).collect();
        unread.extend(comments(text));
        unread.sort_by_key(|u| u.0);
        let words = CommonWords {
            words: words.values().cloned().collect(),
            unread: unread.into_iter().map(|u| u.1).collect(),
            newer: false,
        };
        Read { words, skipped }
    }
}

fn key_parts(word: &Word, spell: Spell, initials_of_two: bool, also: Also) -> Vec<KeyParts> {
    let mut spelt = Vec::with_capacity(word.syllables.len());
    for &s in &word.syllables {
        match spell(s).filter(|t| !t.is_empty()) {
            Some(t) => spelt.push(t),
            None => return Vec::new(),
        }
    }
    let ways: Vec<Vec<String>> = spelt.iter().map(|s| std::iter::once(s.clone()).chain(also(s)).collect()).collect();
    let n = spelt.len();
    let every = |of: &[Vec<String>]| -> Vec<Vec<String>> {
        of.iter().fold(vec![Vec::new()], |acc, w| {
            acc.iter()
                .flat_map(|a| {
                    w.iter().map(move |s| {
                        let mut x = a.clone();
                        x.push(s.clone());
                        x
                    })
                })
                .take(MAX_WAYS)
                .collect()
        })
    };
    let mut out: Vec<KeyParts> =
        every(&ways).into_iter().map(|parts| KeyParts { kind: WordKind::Whole, parts }).collect();
    if n > CommonWords::FIRST {
        out.extend(
            every(&ways[..CommonWords::FIRST]).into_iter().map(|parts| KeyParts { kind: WordKind::FirstThree, parts }),
        );
    }
    if n > 2 || n == 2 && initials_of_two {
        let parts = spelt.iter().map(|s| s.chars().next().map(String::from).unwrap_or_default()).collect();
        out.push(KeyParts { kind: WordKind::Initials, parts });
    }
    out
}

/// `CommonWords.Index`.
pub struct Index {
    words: Vec<Word>,
    by_key: HashMap<String, Vec<Hit>>,
    // asked on every grouped-keys key: keys by length, once
    keys_by_length: OnceCell<HashMap<usize, Vec<String>>>,
}

impl Index {
    pub fn is_empty(&self) -> bool {
        self.by_key.is_empty()
    }

    pub fn contains(&self, key: &str) -> bool {
        self.by_key.contains_key(key)
    }

    /// `keysRead`: the keys [typed] reads, by length, then sorted.
    pub fn keys_read(&self, typed: &PhraseKeys) -> Vec<String> {
        let by_length = self.keys_by_length.get_or_init(|| {
            let mut m: HashMap<usize, Vec<String>> = HashMap::new();
            for k in self.by_key.keys() {
                m.entry(len16(k)).or_default().push(k.clone());
            }
            m.values_mut().for_each(|v| v.sort());
            m
        });
        typed
            .lengths()
            .flat_map(|n| by_length.get(&n).into_iter().flatten())
            .filter(|k| typed.reads(k))
            .cloned()
            .collect()
    }

    /// `found`: replacements under [keys], each text once: by [`WordKind`], then word order, then each word's own order.
    pub fn found(&self, keys: &[String]) -> Vec<Found> {
        self.of_hits(keys.iter().flat_map(|k| self.by_key.get(k).into_iter().flatten()).collect())
    }

    /// `foundTyped`: as [found](Self::found), typed in letters with any `'` at the word's syllable ends (`xi'an`
    /// 西安, not 先).
    pub fn found_typed(&self, typed: &str) -> Vec<Found> {
        let key: String = typed.chars().filter(|&c| c != SEPARATOR).collect();
        let Some(hits) = self.by_key.get(&key) else { return Vec::new() };
        let mut at = 0;
        let mut apart = Vec::new();
        for c in typed.chars() {
            if c == SEPARATOR {
                apart.push(at);
            } else {
                at += c.len_utf16();
            }
        }
        let length = len16(&key);
        self.of_hits(
            hits.iter().filter(|h| apart.iter().all(|a| *a == 0 || *a == length || h.ends.contains(a))).collect(),
        )
    }

    fn of_hits(&self, mut hits: Vec<&Hit>) -> Vec<Found> {
        // each word at its best kind, whatever order the keys came in
        hits.sort_by_key(|h| (h.kind, h.word));
        let mut seen = HashSet::new();
        let mut by_text: LinkedMap<String, Vec<String>> = LinkedMap::new();
        for h in hits.into_iter().filter(|h| seen.insert(h.word)) {
            let w = &self.words[h.word];
            for r in &w.replacements {
                by_text.entry_or(r.clone(), Vec::new).push(w.text.clone());
            }
        }
        by_text
            .iter()
            .map(|(text, words)| Found { text: text.clone(), word: words[0].clone(), words: words.clone() })
            .collect()
    }
}

struct Line {
    number: usize,
    raw: String,
    word: String,
    pinyin: Option<String>,
    replacements: Vec<String>,
}

// a later version's header line, 1-based, as written
fn later(text: &str) -> Option<(usize, String)> {
    let (i, first) = kt_lines(text).into_iter().enumerate().find(|(_, l)| !kt_is_blank(l))?;
    let version: i32 = header_version(kt_trim(first))?.parse().ok()?;
    (version > CommonWords::VERSION).then(|| (i + 1, kt_trim(first).to_string()))
}

// the digits of a `# youmo-common-words <digits>` line
fn header_version(line: &str) -> Option<&str> {
    let digits = line.strip_prefix(HEADER_PREFIX)?;
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())).then_some(digits)
}

fn split_blanks(s: &str) -> Vec<String> {
    s.split(regex_space).filter(|f| !f.is_empty()).map(str::to_string).collect()
}

fn lines(text: &str) -> Vec<Line> {
    let mut out = Vec::new();
    for (i, raw) in kt_lines(text).into_iter().enumerate() {
        let line = kt_trim(raw);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // the reading may have blanks (`[chong qing]`)
        match read_line(line) {
            Some((word, pinyin, rest)) => out.push(Line {
                number: i + 1,
                raw: line.to_string(),
                word: word.to_string(),
                pinyin: Some(pinyin.to_string()),
                replacements: split_blanks(kt_trim(rest)),
            }),
            None => {
                let fields = split_blanks(line);
                out.push(Line {
                    number: i + 1,
                    raw: line.to_string(),
                    word: fields[0].clone(),
                    pinyin: None,
                    replacements: fields[1..].to_vec(),
                });
            }
        }
    }
    out
}

// `(\S+?)\s*\[([^\]]*)\](.*)` matched whole: a word, its bracketed reading (a blank between allowed), the rest
fn read_line(line: &str) -> Option<(&str, &str, &str)> {
    // `.` matches no line break
    let breaks = |s: &str| s.contains(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}']);
    for (i, c) in line.char_indices() {
        if regex_space(c) {
            return None;
        }
        let word_end = i + c.len_utf8();
        let open = line[word_end..].find(|c: char| !regex_space(c)).map(|j| word_end + j)?;
        if line.as_bytes()[open] != b'[' {
            continue;
        }
        let Some(close) = line[open + 1..].find(']').map(|j| open + 1 + j) else { continue };
        let rest = &line[close + 1..];
        if !breaks(rest) {
            return Some((&line[..word_end], &line[open + 1..close], rest));
        }
    }
    None
}

fn comments(text: &str) -> Vec<(usize, String)> {
    kt_lines(text)
        .into_iter()
        .enumerate()
        .filter_map(|(i, raw)| {
            let t = kt_trim(raw);
            (t.starts_with('#') && header_version(t).is_none()).then(|| (i + 1, t.to_string()))
        })
        .collect()
}

// `WordLists.entry`: [text] read as [pinyin] as a user types it: syllables apart by spaces or `'`, or run together
// where it splits one way; ü as v or ü
pub(crate) fn word_lists_entry(text: &str, pinyin: &str) -> Option<Vec<i32>> {
    let word = kt_trim(text);
    let chars: Vec<char> = word.chars().collect();
    // as spelled first: a letter is a syllable of its own (A股 A'gu)
    let given = pieces(pinyin);
    // only where the word has that letter: 啊 A is the syllable a
    let letters = given.len() == chars.len()
        && !word.is_empty()
        && given
            .iter()
            .enumerate()
            .all(|(i, part)| !part.chars().any(char::is_uppercase) || *part == chars[i].to_string());
    if letters && let Some(s) = word_text_entry(word, &given.join("'")) {
        return Some(s);
    }
    let parts = pieces(&pinyin.to_lowercase());
    if word.is_empty() || parts.is_empty() {
        return None;
    }
    let spelt = if parts.len() == chars.len() { parts } else { split_pinyin(&parts.concat(), chars.len())? };
    word_text_entry(word, &spelt.join("'"))
}

fn pieces(pinyin: &str) -> Vec<String> {
    kt_trim(pinyin)
        .replace('ü', "v")
        .split(|c: char| regex_space(c) || c == '\'')
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect()
}

// `WordText.spelling`: libime writes lü and nüe with the ü, and reads lue as lüe
fn word_text_spelling(s: &str) -> String {
    match s {
        "lue" => "lve".to_string(),
        "nue" => "nve".to_string(),
        _ => s.replace('ü', "v"),
    }
}

// `WordText.entry`
fn word_text_entry(text: &str, code: &str) -> Option<Vec<i32>> {
    if text.is_empty() {
        return None;
    }
    let ids: Vec<i32> = code.split('\'').map(|s| syllables().id(&word_text_spelling(s))).collect();
    (!ids.iter().any(|&s| s < 0) && ids.len() == text.chars().count()).then_some(ids)
}

// `WordLists.split`: [spelling] into [count] syllables where it splits one way only
fn split_pinyin(spelling: &str, count: usize) -> Option<Vec<String>> {
    const MAX_SPELLING: usize = 6;
    const MAX_SPLIT: usize = 32;
    let s: Vec<u16> = spelling.encode_utf16().collect();
    // the tables below are (n+1)×(count+1): a line of an imported file can be any length
    if count > MAX_SPLIT || s.len() > count * MAX_SPELLING {
        return None;
    }
    let n = s.len();
    let mut ways = vec![vec![0u8; count + 1]; n + 1];
    let mut next = vec![vec![usize::MAX; count + 1]; n + 1];
    ways[n][0] = 1;
    for i in (0..n).rev() {
        for k in 1..=count {
            for j in i + 1..=n.min(i + MAX_SPELLING) {
                if ways[j][k - 1] == 0 || syllables().id(&word_text_spelling(&String::from_utf16_lossy(&s[i..j]))) < 0 {
                    continue;
                }
                ways[i][k] = 2.min(ways[i][k] + ways[j][k - 1]);
                next[i][k] = j;
            }
        }
    }
    if ways[0][count] != 1 {
        return None;
    }
    let mut out = Vec::with_capacity(count);
    let mut i = 0;
    for k in (1..=count).rev() {
        let j = next[i][k];
        out.push(String::from_utf16_lossy(&s[i..j]));
        i = j;
    }
    Some(out)
}
