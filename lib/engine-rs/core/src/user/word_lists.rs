// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The words added by hand and the words blocked (`WordLists`), and word list lines as others write theirs.

use super::Entry;
use super::UserModel;
use super::imports::word_text;
use super::source_text::{escape_value, java_float, split_values, trim};
use crate::phrase::regex_space;
use crate::pinyin::syllables;
use crate::platform::{UserFiles, write as write_file};
use crate::store::{OnError, Unsaved, replace_file};
use crate::text::charset::{Charset, java_lines};
use crate::text::{Text, is_han, java_encoded, u16s};
use crate::util::LinkedMap;
use std::collections::{HashMap, HashSet};
use std::io;
use std::sync::Arc;

pub const ADDED: &str = "words.added";
pub const BLOCKED: &str = "words.blocked";
pub const ALWAYS: &str = "words.voice-always";

const MAX_SPELLING: usize = 6;
const MAX_SPLIT: usize = 32;
const KEYCAP: char = '\u{20E3}';

/// `WordLists`: a file per list in [dir] (`你好 ni'hao` a line), written whole on each change; in memory without
/// one. Beside them the added words voice always puts in, a text a line.
pub struct WordLists {
    dir: Option<Arc<dyn UserFiles>>,
    on_error: OnError,
    // a list whose file did not read is not written over
    unread: HashSet<&'static str>,
    // in memory alone since the disk refused them
    unwritten: HashSet<&'static str>,
    // lines this build does not read are written back as they were, not lost to the next change
    unknown: HashMap<&'static str, Vec<String>>,
    added: LinkedMap<Entry, ()>,
    blocked: LinkedMap<Entry, ()>,
    always: LinkedMap<String, ()>,
    refused: usize,
    /// As [LearnLog::only_kept](crate::learn::LearnLog::only_kept), for what is taken off a list.
    pub only_kept: bool,
    /// Bumped at each change of [added_words](Self::added_words): a table codes them again only then.
    pub added_changes: i32,
}

fn unsaved(message: String) -> io::Error {
    io::Error::other(Unsaved(message))
}

impl WordLists {
    pub fn new(dir: Option<Arc<dyn UserFiles>>, on_error: OnError) -> Self {
        let l = load(dir.as_deref(), &*on_error);
        WordLists {
            dir,
            on_error,
            unread: l.unread,
            unwritten: HashSet::new(),
            unknown: l.unknown,
            added: l.added,
            blocked: l.blocked,
            always: l.always,
            refused: 0,
            only_kept: false,
            added_changes: 0,
        }
    }

    /// The added and blocked words and the added ones voice always puts in, as [new](Self::new) reads [dir] (and
    /// writes back its voice list pruned), for a reader that holds the directory only for a while.
    pub fn read(dir: &dyn UserFiles, on_error: &dyn Fn(io::Error)) -> (Vec<Entry>, Vec<Entry>, Vec<String>) {
        let l = load(Some(dir), on_error);
        let texts: HashSet<String> = l.added.keys().map(|e| text_string(&e.text)).collect();
        let always = l.always.keys().filter(|t| texts.contains(*t)).cloned().collect();
        (l.added.keys().cloned().collect(), l.blocked.keys().cloned().collect(), always)
    }

    /// Writes the disk did not take, so far.
    pub fn refused(&self) -> usize {
        self.refused
    }

    /// Whether every list's file read: one that did not is listed as empty.
    pub fn read_whole(&self) -> bool {
        self.unread.is_empty()
    }

    /// Writes again what the disk refused; whether all is written.
    pub fn save(&mut self) -> bool {
        for name in std::mem::take(&mut self.unwritten) {
            if name == ALWAYS { self.write_texts(name) } else { self.write(name) }
        }
        self.unwritten.is_empty()
    }

    pub fn added_words(&self) -> Vec<Entry> {
        self.added.keys().cloned().collect()
    }

    pub fn blocked_words(&self) -> Vec<Entry> {
        self.blocked.keys().cloned().collect()
    }

    fn added_texts(&self) -> HashSet<String> {
        self.added.keys().map(|e| text_string(&e.text)).collect()
    }

    /// `voiceAlways`: of the added words' texts.
    pub fn voice_always(&self) -> Vec<String> {
        let texts = self.added_texts();
        self.always.keys().filter(|t| texts.contains(*t)).cloned().collect()
    }

    /// `setVoiceAlways`: whether it changed; only an added word's is set.
    pub fn set_voice_always(&mut self, text: &str, on: bool) -> bool {
        let changed = if on {
            let u = u16s(text);
            self.added.keys().any(|e| e.text == u) && self.always.insert(text.to_string(), ()).is_none()
        } else {
            self.always.remove(&text.to_string()).is_some()
        };
        if changed {
            self.write_texts(ALWAYS);
        }
        changed
    }

    /// `putVoiceAlways`: marks the added ones of [texts], beside those marked ([merge]) or as the only ones.
    pub fn put_voice_always(&mut self, texts: &[String], merge: bool) {
        let mut next: LinkedMap<String, ()> = LinkedMap::new();
        if merge {
            for t in self.always.keys() {
                next.insert(t.clone(), ());
            }
        }
        let all = self.added_texts();
        for t in texts.iter().filter(|t| all.contains(*t)) {
            next.insert(t.clone(), ());
        }
        // a set's equality: order aside
        if next.len() == self.always.len() && next.keys().all(|t| self.always.contains_key(t)) {
            return;
        }
        self.always = next;
        self.write_texts(ALWAYS);
    }

    pub fn add(&mut self, entry: &Entry) -> bool {
        !self.add_all(std::slice::from_ref(entry)).is_empty()
    }

    pub fn remove(&mut self, entry: &Entry) -> bool {
        !self.remove_all(std::slice::from_ref(entry)).is_empty()
    }

    pub fn block(&mut self, entry: &Entry) -> bool {
        !self.block_all(std::slice::from_ref(entry)).is_empty()
    }

    pub fn unblock(&mut self, entry: &Entry) -> bool {
        !self.unblock_all(std::slice::from_ref(entry)).is_empty()
    }

    pub fn add_all(&mut self, entries: &[Entry]) -> Vec<Entry> {
        let done: Vec<Entry> =
            entries.iter().filter(|e| self.added.insert((*e).clone(), ()).is_none()).cloned().collect();
        self.changed(ADDED, !done.is_empty());
        done
    }

    pub fn remove_all(&mut self, entries: &[Entry]) -> Vec<Entry> {
        let removed = self.take_off(ADDED, entries);
        // a word deleted is no longer always put in, nor is it again once added anew
        let gone: HashSet<String> = removed
            .iter()
            .filter(|r| !self.added.keys().any(|e| e.text == r.text))
            .map(|r| text_string(&r.text))
            .collect();
        let before = self.always.len();
        self.always.retain(|t, _| !gone.contains(t));
        if self.always.len() != before {
            self.write_texts(ALWAYS);
        }
        removed
    }

    /// `putBack`: puts [entries] back at their indexes (a delete taken back); those that were not there.
    pub fn put_back(&mut self, entries: &[(usize, Entry)]) -> Vec<Entry> {
        let mut back: Vec<&(usize, Entry)> = entries.iter().filter(|(_, e)| !self.added.contains_key(e)).collect();
        back.sort_by_key(|(i, _)| *i);
        if back.is_empty() {
            return Vec::new();
        }
        let mut all = self.added_words();
        for (i, e) in &back {
            all.insert((*i).min(all.len()), e.clone());
        }
        self.added.clear();
        for e in all {
            self.added.insert(e, ());
        }
        self.added_changes += 1;
        self.write(ADDED);
        back.into_iter().map(|(_, e)| e.clone()).collect()
    }

    pub fn block_all(&mut self, entries: &[Entry]) -> Vec<Entry> {
        let done: Vec<Entry> =
            entries.iter().filter(|e| self.blocked.insert((*e).clone(), ()).is_none()).cloned().collect();
        self.changed(BLOCKED, !done.is_empty());
        done
    }

    pub fn unblock_all(&mut self, entries: &[Entry]) -> Vec<Entry> {
        self.take_off(BLOCKED, entries)
    }

    fn take_off(&mut self, name: &'static str, entries: &[Entry]) -> Vec<Entry> {
        let was = self.only_kept.then(|| (self.list(name).clone(), self.unwritten.contains(name)));
        let list = self.list(name);
        let gone: Vec<Entry> = entries.iter().filter(|e| list.remove(e).is_some()).cloned().collect();
        self.changed(name, !gone.is_empty());
        if let Some((list, unwritten)) = was.filter(|_| !gone.is_empty() && self.unwritten.contains(name)) {
            *self.list(name) = list;
            if !unwritten {
                self.unwritten.remove(name);
            }
            return Vec::new();
        }
        gone
    }

    // in memory alone, or where [only_kept](Self::only_kept) not done, which the caller says
    fn not_written(&mut self, message: String) {
        self.refused += 1;
        (self.on_error)(if self.only_kept { io::Error::other(message) } else { unsaved(message) });
    }

    // a list written once however many change: a thousand words imported are one write
    fn changed(&mut self, name: &'static str, any: bool) {
        if any {
            if name == ADDED {
                self.added_changes += 1;
            }
            self.write(name);
        }
    }

    /// `clear` (「全部清空」): both lists emptied, unknown lines too, or a later build's block would come back; a list
    /// whose file did not read is deleted unread, or its words return at the next start.
    pub fn clear(&mut self) {
        self.added_changes += 1;
        for name in [ADDED, BLOCKED] {
            let empty = if name == ADDED { self.added.is_empty() } else { self.blocked.is_empty() };
            if self.unread.contains(name) {
                self.list(name).clear();
                let file = self.dir.as_ref().map(|d| d.file(name));
                match file {
                    Some(f) if f.taken() && !f.delete() => {
                        (self.on_error)(unsaved(format!("{} did not read: not cleared", f.path())))
                    }
                    _ => {
                        self.unread.remove(name);
                        self.unwritten.remove(name);
                    }
                }
            } else if !empty || self.unknown.contains_key(name) {
                self.list(name).clear();
                self.unknown.remove(name);
                self.write(name);
            }
        }
        if !self.always.is_empty() {
            self.always.clear();
            self.write_texts(ALWAYS);
        }
    }

    fn list(&mut self, name: &str) -> &mut LinkedMap<Entry, ()> {
        if name == ADDED { &mut self.added } else { &mut self.blocked }
    }

    /// `applyTo`.
    pub fn apply_to(&self, model: &mut UserModel) {
        for e in self.added.keys() {
            model.list_by_hand(e);
        }
        for e in self.blocked.keys() {
            model.block(e);
        }
    }

    fn write(&mut self, name: &'static str) {
        let Some(dir) = self.dir.clone() else { return };
        let file = dir.file(name);
        self.unwritten.insert(name);
        if self.unread.contains(name) {
            return self.not_written(format!("{} did not read: not written over", file.path()));
        }
        let list = if name == ADDED { &self.added } else { &self.blocked };
        let mut out = String::new();
        for e in list.keys() {
            out.push_str(&escape_value(&java_encoded(&e.text)));
            out.push(' ');
            out.push_str(&String::from_utf16_lossy(&e.apostrophed()));
            out.push('\n');
        }
        for line in self.unknown.get(name).into_iter().flatten() {
            out.push_str(line);
            out.push('\n');
        }
        dir.mkdirs();
        // a whole list or the one before it, never half, nor an empty one after a power cut
        let temp = dir.file(&format!("{name}.new"));
        match replace_file(&*file, &*temp, |t| write_file(t, out.as_bytes())) {
            Ok(()) => _ = self.unwritten.remove(name),
            // kept in memory: what the user sees stays as they asked, till the next start
            Err(e) => self.not_written(format!("{} not written: {e}", file.path())),
        }
    }

    fn write_texts(&mut self, name: &'static str) {
        if write_texts(self.dir.as_deref(), name, &self.always, &self.unread, &*self.on_error) {
            self.unwritten.remove(name);
        } else {
            self.refused += 1;
            self.unwritten.insert(name);
        }
    }
}

// what the lists' files held, and which did not read
struct Loaded {
    unread: HashSet<&'static str>,
    unknown: HashMap<&'static str, Vec<String>>,
    added: LinkedMap<Entry, ()>,
    blocked: LinkedMap<Entry, ()>,
    always: LinkedMap<String, ()>,
}

fn load(dir: Option<&dyn UserFiles>, on_error: &dyn Fn(io::Error)) -> Loaded {
    let mut unread = HashSet::new();
    let mut unknown = HashMap::new();
    let added = read_entries(dir, ADDED, &word_text::dictionary_entry, on_error, &mut unread, &mut unknown);
    // an emoji blocked in its word's reading has that word's syllables, not one per code point
    let blocked_line = |line: &str| {
        let v = split_values(line);
        (v.len() == 2 || v.len() == 3 && java_float(&v[2]).is_some()).then(|| blocked_entry(&v[0], &v[1]))?
    };
    let blocked = read_entries(dir, BLOCKED, &blocked_line, on_error, &mut unread, &mut unknown);
    // a file of its own: an older build reads the added list as it was; one deleted by an older build goes here,
    // or adding it again would bring its mark back
    let mut always = read_texts(dir, ALWAYS, on_error, &mut unread);
    if !unread.contains(ADDED) {
        let texts: HashSet<String> = added.keys().map(|e| text_string(&e.text)).collect();
        let before = always.len();
        always.retain(|t, _| texts.contains(t));
        if always.len() != before {
            write_texts(dir, ALWAYS, &always, &unread, on_error);
        }
    }
    Loaded { unread, unknown, added, blocked, always }
}

fn read_entries(
    dir: Option<&dyn UserFiles>,
    name: &'static str,
    entry: &dyn Fn(&str) -> Option<Entry>,
    on_error: &dyn Fn(io::Error),
    unread: &mut HashSet<&'static str>,
    unknown: &mut HashMap<&'static str, Vec<String>>,
) -> LinkedMap<Entry, ()> {
    let mut entries = LinkedMap::new();
    let Some(file) = dir.map(|d| d.file(name)) else { return entries };
    if !file.taken() {
        return entries;
    }
    match file.read() {
        Ok(bytes) => {
            let text = Charset::Utf8.decode(&bytes);
            let mut kept = Vec::new();
            for line in java_lines(&text) {
                let line = String::from_utf16_lossy(line);
                match entry(&line) {
                    Some(e) => {
                        entries.insert(e, ());
                    }
                    None if !super::source_text::is_blank(&line) => kept.push(line),
                    None => {}
                }
            }
            if !kept.is_empty() {
                unknown.insert(name, kept);
            }
        }
        Err(e) => {
            on_error(e);
            unread.insert(name);
        }
    }
    entries
}

fn read_texts(
    dir: Option<&dyn UserFiles>,
    name: &'static str,
    on_error: &dyn Fn(io::Error),
    unread: &mut HashSet<&'static str>,
) -> LinkedMap<String, ()> {
    let mut texts = LinkedMap::new();
    let Some(file) = dir.map(|d| d.file(name)) else { return texts };
    if !file.taken() {
        return texts;
    }
    match file.read() {
        Ok(bytes) => {
            let text = Charset::Utf8.decode(&bytes);
            for line in java_lines(&text) {
                let line = String::from_utf16_lossy(line);
                let t = trim(&line);
                if !t.is_empty() {
                    texts.insert(t.to_string(), ());
                }
            }
        }
        Err(e) => {
            on_error(e);
            unread.insert(name);
        }
    }
    texts
}

fn write_texts(
    dir: Option<&dyn UserFiles>,
    name: &'static str,
    texts: &LinkedMap<String, ()>,
    unread: &HashSet<&'static str>,
    on_error: &dyn Fn(io::Error),
) -> bool {
    let Some(dir) = dir else { return true };
    let file = dir.file(name);
    if unread.contains(name) {
        on_error(unsaved(format!("{} did not read: not written over", file.path())));
        return false;
    }
    let out: String = texts.keys().map(|t| format!("{t}\n")).collect();
    dir.mkdirs();
    let temp = dir.file(&format!("{name}.new"));
    let written = replace_file(&*file, &*temp, |t| write_file(t, out.as_bytes()));
    if let Err(e) = &written {
        on_error(unsaved(format!("{} not written: {e}", file.path())));
    }
    written.is_ok()
}

// a lone surrogate (only in a text added by hand) as U+FFFD
fn text_string(t: &[u16]) -> String {
    String::from_utf16_lossy(t)
}

/// `WordLists.Line`: an imported word list line: a word and its pinyin either way round, a count after them
/// ignored, or a word alone ([pinyin] None); `!` blocks it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub pinyin: Option<String>,
    pub blocked: bool,
}

impl Line {
    /// `Line.UNREAD`.
    pub fn unread() -> Line {
        Line { text: String::new(), pinyin: None, blocked: false }
    }
}

/// `split(Regex("\\s+"))`: a run of spaces one break; empty pieces at either end kept.
pub(crate) fn split_spaces(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut from = 0;
    let mut chars = s.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if regex_space(c) {
            out.push(&s[from..i]);
            let mut end = i + c.len_utf8();
            while let Some(&(j, d)) = chars.peek() {
                if !regex_space(d) {
                    break;
                }
                end = j + d.len_utf8();
                chars.next();
            }
            from = end;
        }
    }
    out.push(&s[from..]);
    out
}

/// `-?\d+(\.\d+)?` (and with [exponent], `([eE]-?\d+)?`), ASCII digits as Java's `\d`.
pub(crate) fn is_number(s: &str, exponent: bool) -> bool {
    fn digits(b: &[u8], at: &mut usize) -> bool {
        let start = *at;
        while *at < b.len() && b[*at].is_ascii_digit() {
            *at += 1;
        }
        *at > start
    }
    let b = s.as_bytes();
    let mut at = 0;
    if b.first() == Some(&b'-') {
        at = 1;
    }
    if !digits(b, &mut at) {
        return false;
    }
    if b.get(at) == Some(&b'.') {
        at += 1;
        if !digits(b, &mut at) {
            return false;
        }
    }
    if exponent && matches!(b.get(at), Some(b'e' | b'E')) {
        at += 1;
        if b.get(at) == Some(&b'-') {
            at += 1;
        }
        if !digits(b, &mut at) {
            return false;
        }
    }
    at == b.len()
}

/// A token of pinyin letters alone: ASCII letters, `'` and ü (none for an empty one too).
pub(crate) fn is_pinyin_token(token: &str) -> bool {
    token.chars().all(|c| c.is_ascii_alphabetic() || c == '\'' || c == 'ü')
}

/// `line`: None for a blank line or a comment; [Line::unread] for one not read.
pub fn line(line: &str) -> Option<Line> {
    let trimmed = trim(line);
    let mut rest = trimmed.strip_prefix('\u{FEFF}').unwrap_or(trimmed);
    if rest.is_empty() || rest.starts_with('#') {
        return None;
    }
    let blocked = rest.starts_with('!');
    if blocked {
        rest = &rest[1..];
    }
    let mut text: Option<&str> = None;
    let mut pinyin = Vec::new();
    for token in split_spaces(rest) {
        if token.is_empty() || is_number(token, false) {
        } else if is_pinyin_token(token) {
            pinyin.push(token);
        } else if text.is_none() {
            text = Some(token);
        } else {
            return Some(Line::unread());
        }
    }
    let Some(text) = text else { return Some(Line::unread()) };
    let pinyin = pinyin.join(" ");
    Some(Line { text: text.to_string(), pinyin: (!pinyin.is_empty()).then_some(pinyin), blocked })
}

/// `isWordly`: whether [text] is a word as block lists take one: Han, or an ASCII letter or digit, and no keycap
/// emoji (1️⃣); else a blocked text is an emoji in its word's reading.
pub fn is_wordly(text: &str) -> bool {
    !text.contains(KEYCAP) && text.chars().any(|c| is_han(c as u32) || c.is_ascii_alphanumeric())
}

/// `decode`: a word list as others write theirs: UTF-8, UTF-16 by BOM (Sogou), else GB18030 (older Windows).
pub fn decode(bytes: &[u8]) -> String {
    match bom_charset(bytes, bytes.len()) {
        Some(c) => c.string(&bytes[2..]),
        None => match Charset::Utf8.decode_strict(bytes) {
            Some(t) => String::from_utf16_lossy(&t),
            None => Charset::Gb18030.string(bytes),
        },
    }
}

/// `bomCharset`: UTF-16 by its byte order mark in the first [size] bytes of [head].
pub fn bom_charset(head: &[u8], size: usize) -> Option<Charset> {
    let bom = |a: u8, b: u8| size >= 2 && head[0] == a && head[1] == b;
    if bom(0xFF, 0xFE) {
        Some(Charset::Utf16Le)
    } else if bom(0xFE, 0xFF) {
        Some(Charset::Utf16Be)
    } else {
        None
    }
}

// as Kotlin's Char.isUpperCase: a UTF-16 unit, so never a supplementary letter
fn upper(c: char) -> bool {
    (c as u32) <= 0xFFFF && c.is_uppercase()
}

/// `entry`: [text] read as [pinyin] as a user types it: syllables apart by spaces or `'`, or run together where it
/// splits one way; ü as v or ü.
pub fn entry(text: &str, pinyin: &str) -> Option<Entry> {
    let word = trim(text);
    let chars: Vec<char> = word.chars().collect();
    // as spelled first: a letter is a syllable of its own (A股 A'gu)
    let given = pieces(pinyin);
    // only where the word has that letter: 啊 A is the syllable a
    let letters = given.len() == chars.len()
        && !word.is_empty()
        && given.iter().enumerate().all(|(i, part)| !part.chars().any(upper) || *part == chars[i].to_string());
    if letters && let Some(e) = word_text::entry(word, &given.join("'")) {
        return Some(e);
    }
    let parts = pieces(&pinyin.to_lowercase());
    if word.is_empty() || parts.is_empty() {
        return None;
    }
    let spelt = if parts.len() == chars.len() { parts } else { split(&parts.concat(), chars.len())? };
    word_text::entry(word, &spelt.join("'"))
}

/// `blockedEntry`: a blocked [text] read as [pinyin]: as [entry], but a text with no Han (an emoji: 👍🏻 hao) takes
/// the syllables given whatever its code points.
pub fn blocked_entry(text: &str, pinyin: &str) -> Option<Entry> {
    let word = trim(text);
    let chars = word.chars().count();
    // only a text with no Han, ASCII letter or digit; a Latin candidate blocked in pinyin is its letters (hello H'E'L'L'O)
    if !word.is_empty()
        && !word.chars().any(|c| is_han(c as u32))
        && let Some(e) = word_text::entry(word, &pieces(pinyin).join("'"))
    {
        return Some(e);
    }
    if word.is_empty() || is_wordly(word) {
        return entry(text, pinyin);
    }
    let all = syllables();
    let ids: Vec<i32> = pieces(&pinyin.to_lowercase()).iter().map(|p| all.id(&word_text::spelling(p))).collect();
    if !ids.is_empty() && !ids.iter().any(|&i| i < 0) && ids.len() != chars {
        Some(Entry::new(u16s(word), ids))
    } else {
        entry(text, pinyin)
    }
}

fn pieces(pinyin: &str) -> Vec<String> {
    trim(pinyin)
        .replace('ü', "v")
        .split(|c: char| regex_space(c) || c == '\'')
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect()
}

// [spelling] into [count] syllables where it splits one way only
fn split(spelling: &str, count: usize) -> Option<Vec<String>> {
    let s: Text = u16s(spelling);
    // the tables below are (n+1)×(count+1): a line of an imported file can be any length
    if count > MAX_SPLIT || s.len() > count * MAX_SPELLING {
        return None;
    }
    let n = s.len();
    // ways[i][k]: splits of spelling[i:] into k syllables, capped at 2
    let mut ways = vec![vec![0u8; count + 1]; n + 1];
    let mut next = vec![vec![usize::MAX; count + 1]; n + 1];
    ways[n][0] = 1;
    let all = syllables();
    for i in (0..n).rev() {
        for k in 1..=count {
            for j in i + 1..=n.min(i + MAX_SPELLING) {
                if ways[j][k - 1] == 0 || all.id(&word_text::spelling(&String::from_utf16_lossy(&s[i..j]))) < 0 {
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
