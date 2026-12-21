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
        crate::user::word_lists::entry(text, pinyin).map(|e| e.syllables)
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

    /// `found`: replacements under [keys], each text once: by [`WordKind`], then word order, then each word's own
    /// order.
    pub fn found(&self, keys: &[String], initials: bool) -> Vec<Found> {
        self.of_hits(keys.iter().flat_map(|k| self.by_key.get(k).into_iter().flatten()).collect(), initials)
    }

    /// `foundTyped`: as [found](Self::found), typed in letters with any `'` at the word's syllable ends (`xi'an`
    /// 西安, not 先).
    pub fn found_typed(&self, typed: &str, initials: bool) -> Vec<Found> {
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
            initials,
        )
    }

    // [initials] off (简拼), none by [WordKind::Initials]
    fn of_hits(&self, mut hits: Vec<&Hit>, initials: bool) -> Vec<Found> {
        hits.retain(|h| initials || h.kind != WordKind::Initials);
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
    let last_break = line.rfind(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}']);
    // kept between the `[`s: searched from each, a line of them alone would take a file's length squared
    let mut close = 0;
    for (i, c) in line.char_indices() {
        if regex_space(c) {
            return None;
        }
        let word_end = i + c.len_utf8();
        let open = line[word_end..].find(|c: char| !regex_space(c)).map(|j| word_end + j)?;
        if line.as_bytes()[open] != b'[' {
            continue;
        }
        if close <= open {
            close = line[open + 1..].find(']').map(|j| open + 1 + j)?;
        }
        if last_break.is_none_or(|b| b < close) {
            return Some((&line[..word_end], &line[open + 1..close], &line[close + 1..]));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_reads_by_its_first_bracket_however_many_there_are() {
        assert_eq!(read_line("你[ni] 尔"), Some(("你", "ni", " 尔")));
        assert_eq!(read_line("a[b[c]d]e"), Some(("a", "b[c", "d]e")));
        for line in [
            "a[b]\u{2028}[c]d",
            "[[]",
            "a [b]c",
            "a b[c]",
            "a[b",
            "a[b]\u{85}c]d",
            "ab]\u{85}[c]",
            "[a]\u{85}[b]",
            "x[[]\u{85}[]]",
        ] {
            assert_eq!(read_line(line), read_slowly(line), "{line}");
        }
        // an 8 MB line of them ends
        for end in ["", "]\u{85}"] {
            assert_eq!(read_line(&("[".repeat(8 << 20) + end)), None);
        }
    }

    // each `[` searched from anew
    fn read_slowly(line: &str) -> Option<(&str, &str, &str)> {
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
            if !rest.contains(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}']) {
                return Some((&line[..word_end], &line[open + 1..close], rest));
            }
        }
        None
    }

    fn word(text: &str, replacements: &[&str]) -> Word {
        let pinyin = ["mu", "zi", "pang"].map(|s| syllables().id(s));
        let syllables = [if text.starts_with('米') { syllables().id("mi") } else { pinyin[0] }, pinyin[1], pinyin[2]];
        let replacements = replacements.iter().map(|r| r.to_string()).collect();
        Word { text: text.into(), syllables: syllables.into(), replacements }
    }

    // @Uat("WD-44")
    #[test]
    fn a_replacement_two_words_give_is_taken_off_both() {
        let words = CommonWords::of(vec![word("木字旁", &["木", "米"]), word("米字旁", &["米", "糸"])]);
        let index = words.index(&|s| Some(syllables().spelling(s).into()), true, &|_| None);
        let found = index.found(&["mzp".into()], true);
        let mi: Vec<&Found> = found.iter().filter(|f| f.text == "米").collect();
        assert_eq!(mi.len(), 1);
        assert_eq!(mi[0].words, ["木字旁", "米字旁"]);
        let left = words.without(&mi[0].words, "米");
        assert_eq!(left.words, [word("木字旁", &["木"]), word("米字旁", &["糸"])]);
    }

    // @Uat("WD-45")
    #[test]
    fn replacements_are_kept_once_nine_at_most_the_word_itself_too() {
        let line = "米字旁[mi'zi'pang] 米 米字旁 糸 米 一 二 三 四 五 六 七 八 九\n";
        let read = CommonWords::parse(line, &|_| HashMap::new());
        assert_eq!(read.words.words, [word("米字旁", &["米", "米字旁", "糸", "一", "二", "三", "四", "五", "六"])]);
    }

    fn read(text: &str) -> Read {
        CommonWords::parse(text, &|_| HashMap::new())
    }

    fn listed(words: &CommonWords) -> Vec<String> {
        words.words.iter().map(|w| format!("{}[{}] {}", w.text, w.pinyin(), w.replacements.join(" "))).collect()
    }

    fn of(text: &str) -> CommonWords {
        let read = read(text);
        assert_eq!(read.skipped, []);
        read.words
    }

    fn problems(read: &Read) -> Vec<(usize, Problem)> {
        read.skipped.iter().map(|s| (s.line, s.problem)).collect()
    }

    #[test]
    fn words_without_a_reading_are_asked_for_once_all_together() {
        let asked = std::cell::RefCell::new(Vec::new());
        let read = CommonWords::parse("米字旁 米\n木字旁 木\n米字旁 糸\n", &|texts| {
            asked.borrow_mut().push(texts.to_vec());
            HashMap::from([("米字旁".into(), Some("mi zi pang".into())), ("木字旁".into(), None)])
        });
        assert_eq!(*asked.borrow(), [["米字旁", "木字旁"]]);
        assert_eq!(listed(&read.words), ["米字旁[mi'zi'pang] 米 糸"]);
        assert_eq!(problems(&read), [(2, Problem::NoPinyin)]);
    }

    #[test]
    fn a_replacement_too_long_or_with_a_blank_in_it_is_refused() {
        let syllables = CommonWords::syllables("米字旁", "mizipang");
        let problem = |replacement: &str| CommonWords::problem("米字旁", syllables.as_deref(), &[replacement.into()]);
        assert_eq!(problem(&"米".repeat(32)), None);
        assert_eq!(problem(&"米".repeat(33)), Some(Problem::TooLong));
        assert_eq!(problem("米 糸"), Some(Problem::BlankInReplacement));
        // around it, trimmed
        assert_eq!(problem(" 米 "), None);
    }

    #[test]
    fn past_the_most_words_the_rest_are_skipped_but_a_word_kept_still_takes_replacements() {
        let one = |i: usize| format!("{}[yi] r\n", char::from_u32('一' as u32 + i as u32).unwrap());
        let most = CommonWords::MAX_WORDS;
        let text: String = (0..most + 2).map(one).collect::<String>() + "一[yi] s\n";
        let read = read(&text);
        assert_eq!(read.words.words.len(), most);
        assert_eq!(problems(&read), [(most + 1, Problem::TooMany), (most + 2, Problem::TooMany)]);
        assert_eq!(read.words.words[0].replacements, ["r", "s"]);
        // an import the same: a word the phone has is laid over, a new one left out
        let imported = read.words.importing(&of("中国[zhong'guo] 华\n一[yi] 壹\n"));
        assert_eq!((imported.added, imported.updated), (0, 1));
        assert_eq!(imported.full.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(), ["中国"]);
        assert_eq!((imported.words.words.len(), imported.words.words[0].replacements[0].as_str()), (most, "壹"));
    }

    #[test]
    fn a_word_left_with_no_replacement_goes() {
        let words = of("米字旁[mi'zi'pang] 米 糸\n中国[zhong'guo] 华\n");
        assert_eq!(listed(&words.without(&["中国".into()], "华")), ["米字旁[mi'zi'pang] 米 糸"]);
    }

    // the settings' page saves over what the keyboard deleted meanwhile
    #[test]
    fn a_pages_changes_are_laid_over_the_file_as_it_is_now() {
        let (mi, mu, zg) = ("米字旁[mi'zi'pang] 米 糸\n", "木字旁[mu'zi'pang] 木\n", "中国[zhong'guo] 华\n");
        let base = of(&[mi, mu].concat());
        let merged = |page: &str, file: &str| listed(&CommonWords::merged(&base, &of(page), &of(file)));
        // the keyboard took 米 off 米字旁 and 木字旁 out, the page added 中国
        let want = ["米字旁[mi'zi'pang] 糸", "中国[zhong'guo] 华"];
        assert_eq!(merged(&[mi, mu, zg].concat(), "米字旁[mi'zi'pang] 糸\n"), want);
        // the page changed 木字旁 and took 米字旁 out, the file has 中国 new
        let want = ["木字旁[mu'zi'pang] 沐", "中国[zhong'guo] 华"];
        assert_eq!(merged("木字旁[mu'zi'pang] 沐\n", &[mi, mu, zg].concat()), want);
    }

    // a later version's file is never written over; a line this one cannot read is kept
    #[test]
    fn a_file_with_more_than_this_version_reads_loses_none_of_it() {
        let later = read("# youmo-common-words 2\n米字旁[mi'zi'pang]\t米\n").words;
        assert!(later.is_empty() && later.newer);
        let page = of("中国[zhong'guo] 華\n");
        assert!(CommonWords::merged(&CommonWords::default(), &page, &later).newer);
        assert!(std::panic::catch_unwind(|| later.format()).is_err());
        let file = read("米字旁 米\n中国[zhong'guo]\t华\n").words;
        assert_eq!(CommonWords::merged(&file, &page, &file).unread, ["米字旁 米"]);
    }

    #[test]
    fn a_word_with_a_syllable_the_keyboard_cannot_type_has_no_key() {
        let word = &of("A股[A'gu] 股票\n").words[0];
        let spell = |s: i32| Some(syllables().spelling(s).to_string()).filter(|s| s != "A");
        assert_eq!(CommonWords::keys(word, &spell, true, &|_| None), []);
    }

    #[test]
    fn a_whole_spelling_goes_before_a_start_and_a_start_before_initials_then_as_listed() {
        let words = of("米字旁边[mi'zi'pang'bian] 边\n木字旁[mu'zi'pang] 木 米\n米字旁[mi'zi'pang] 米 糸\n");
        let index = words.index(&|s| Some(syllables().spelling(s).into()), true, &|_| None);
        let found = |keys: &[&str], initials: bool| -> Vec<(String, String)> {
            let keys: Vec<String> = keys.iter().map(|k| k.to_string()).collect();
            index.found(&keys, initials).into_iter().map(|f| (f.text, f.word)).collect()
        };
        let of = |all: &[(&str, &str)]| -> Vec<(String, String)> {
            all.iter().map(|(t, w)| (t.to_string(), w.to_string())).collect()
        };
        let whole = of(&[("米", "米字旁"), ("糸", "米字旁"), ("边", "米字旁边")]);
        assert_eq!(found(&["mizipang"], true), whole);
        assert_eq!(found(&["mzp"], true), of(&[("木", "木字旁"), ("米", "木字旁"), ("糸", "米字旁")]));
        // under both, whole: whichever key came first
        let both = [whole, of(&[("木", "木字旁")])].concat();
        assert_eq!(found(&["mzp", "mizipang"], true), both);
        assert_eq!(found(&["mizipang", "mzp"], true), both);
        // 简拼 off: by the whole spelling still
        assert_eq!(found(&["mzp"], false), []);
        assert_eq!(found(&["mizipang"], false).len(), 3);
    }
}
