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
        let mut gone: HashSet<&[u16]> = removed.iter().map(|r| &r.text[..]).collect();
        if !self.always.is_empty() {
            self.added.keys().for_each(|e| _ = gone.remove(&e.text[..]));
            let gone: HashSet<String> = gone.into_iter().map(text_string).collect();
            let before = self.always.len();
            self.always.retain(|t, _| !gone.contains(t));
            if self.always.len() != before {
                self.write_texts(ALWAYS);
            }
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

    /// `clear` (「全部清空」): the lists emptied, unknown lines too, or a later build's block would come back; a list
    /// whose file did not read is deleted unread, or its words return at the next start. Whether none is left on the disk.
    pub fn clear(&mut self) -> bool {
        self.added_changes += 1;
        for name in [ADDED, BLOCKED] {
            let empty = if name == ADDED { self.added.is_empty() } else { self.blocked.is_empty() };
            if self.unread.contains(name) {
                self.list(name).clear();
                self.delete_unread(name);
            } else if !empty || self.unknown.contains_key(name) || self.unwritten.contains(name) {
                self.list(name).clear();
                self.unknown.remove(name);
                self.write(name);
            }
        }
        let empty = self.always.is_empty();
        self.always.clear();
        if self.unread.contains(ALWAYS) {
            self.delete_unread(ALWAYS);
        } else if !empty || self.unwritten.contains(ALWAYS) {
            self.write_texts(ALWAYS);
        }
        let mut cleared = self.unread.is_empty() && self.unwritten.is_empty();
        // what a write killed halfway left has the words too
        for name in [ADDED, BLOCKED, ALWAYS] {
            if let Some(half) = self.dir.as_ref().map(|d| d.file(&format!("{name}.new")))
                && half.taken()
                && !half.delete()
            {
                (self.on_error)(unsaved(format!("{} not cleared", half.path())));
                cleared = false;
            }
        }
        cleared
    }

    // a file that did not read goes unread; one that stays is said, and is still not written over
    fn delete_unread(&mut self, name: &'static str) {
        match self.dir.as_ref().map(|d| d.file(name)) {
            Some(f) if f.taken() && !f.delete() => {
                (self.on_error)(unsaved(format!("{} did not read: not cleared", f.path())))
            }
            _ => {
                self.unread.remove(name);
                self.unwritten.remove(name);
            }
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

/// `-?\d+(\.\d+)?` (and with [exponent], `([eE][+-]?\d+)?`), ASCII digits as Java's `\d`.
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
        if matches!(b.get(at), Some(b'+' | b'-')) {
            at += 1;
        }
        if !digits(b, &mut at) {
            return false;
        }
    }
    at == b.len()
}

/// Rime's share of a polyphone's readings (`的 di 10%`): no weight.
pub(crate) fn is_percent(s: &str) -> bool {
    s.strip_suffix('%').is_some_and(|n| !n.starts_with('-') && is_number(n, false))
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
        // never the first: a word may look like either
        let after = text.is_some() || !pinyin.is_empty();
        if token.is_empty() || is_number(token, false) || after && (is_number(token, true) || is_percent(token)) {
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

/// What a picked file that is no text is refused with.
pub const NOT_TEXT: &str = "这不是文本文件";

/// [decode], for a file the user picked: an error for one with a NUL, a picture or a pack picked by mistake.
pub fn picked_text(bytes: &[u8]) -> Result<String, String> {
    // UTF-8's mark, which an older Notepad writes, would be part of the first line
    let text = decode(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes));
    if text.contains('\0') { Err(NOT_TEXT.into()) } else { Ok(text) }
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

/// `blockedEntry`: a blocked [text] read as [pinyin]: as [entry], but its letters may be of either case (我的iPhone
/// wo'de'I'P'H'O'N'E), and a text with no Han (an emoji: 👍🏻 hao) takes the syllables given whatever its code points.
pub fn blocked_entry(text: &str, pinyin: &str) -> Option<Entry> {
    let word = trim(text);
    let chars = word.chars().count();
    let given = pieces(pinyin);
    let spelt = |(c, p): (char, &String)| {
        !p.chars().any(upper) || c.is_ascii_alphabetic() && p.eq_ignore_ascii_case(&c.to_string())
    };
    if given.len() == chars
        && word.chars().zip(&given).all(spelt)
        && let Some(e) = word_text::entry(word, &given.join("'"))
    {
        return Some(e);
    }
    // only a text with no Han, ASCII letter or digit; a Latin candidate blocked in pinyin is its letters (hello
    // H'E'L'L'O)
    if !word.is_empty()
        && !word.chars().any(|c| is_han(c as u32))
        && let Some(e) = word_text::entry(word, &given.join("'"))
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::platform::StdFiles;
    use crate::user::fixture::entry;
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::PathBuf;
    use std::sync::Mutex;

    #[test]
    fn a_picked_file_reads_in_each_charset_and_a_picture_is_refused() {
        let utf16 = |to: fn(u16) -> [u8; 2]| "\u{feff}你好".encode_utf16().flat_map(to).collect::<Vec<u8>>();
        for text in [
            "你好".as_bytes(),
            "\u{feff}你好".as_bytes(),
            b"\xc4\xe3\xba\xc3",
            &utf16(u16::to_le_bytes),
            &utf16(u16::to_be_bytes),
        ] {
            assert_eq!(picked_text(text).as_deref(), Ok("你好"), "{text:x?}");
        }
        let jpeg = b"\xff\xd8\xff\xe0\x00\x10JFIF\x00\x01";
        assert_eq!(picked_text(jpeg), Err(NOT_TEXT.into()));
        assert_eq!(picked_text(b""), Ok(String::new()));
    }

    struct Disk(PathBuf);

    impl Disk {
        fn new(name: &str) -> Disk {
            let dir = std::env::temp_dir().join(format!("youmo-word-lists-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("lists")).unwrap();
            Disk(dir)
        }

        fn at(&self, name: &str) -> PathBuf {
            self.0.join("lists").join(name)
        }

        fn text(&self, name: &str) -> String {
            fs::read_to_string(self.at(name)).unwrap()
        }

        // in a list's place what no read takes for a file, yet a rename could go over
        fn unreadable(&self, name: &str) {
            symlink(&self.0, self.at(name)).unwrap();
        }

        fn lists(&self) -> (WordLists, Told) {
            let told = Told::default();
            let t = told.0.clone();
            let dir = Arc::new(StdFiles::new(self.0.join("lists")));
            let on_error = move |e: io::Error| t.lock().unwrap().push(e.get_ref().is_some_and(|r| r.is::<Unsaved>()));
            (WordLists::new(Some(dir), Arc::new(on_error)), told)
        }
    }

    impl Drop for Disk {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    // each error told: whether it is said on the keyboard, as a change not kept
    #[derive(Default)]
    struct Told(Arc<Mutex<Vec<bool>>>);

    impl Told {
        fn all(&self) -> Vec<bool> {
            self.0.lock().unwrap().clone()
        }
    }

    // @Uat("WD-48")
    #[test]
    fn a_list_the_disk_refuses_is_kept_in_memory_and_said() {
        let disk = Disk::new("refused");
        fs::remove_dir(disk.0.join("lists")).unwrap();
        fs::write(disk.0.join("lists"), "").unwrap();
        let (mut lists, told) = disk.lists();
        assert!(lists.add(&entry("你好", "ni hao")));
        assert_eq!(lists.added_words(), [entry("你好", "ni hao")]);
        assert_eq!(told.all(), [true]);
    }

    #[test]
    fn a_list_that_cannot_be_renamed_in_leaves_no_temp_file() {
        let disk = Disk::new("renamed");
        let (mut lists, told) = disk.lists();
        fs::create_dir(disk.at(ADDED)).unwrap();
        assert!(lists.add(&entry("你好", "ni hao")));
        assert_eq!(told.all(), [true]);
        assert!(!disk.at("words.added.new").exists());
    }

    #[test]
    fn a_list_that_did_not_read_is_not_written_over_and_the_other_still_is() {
        let disk = Disk::new("unread");
        disk.unreadable(ADDED);
        let (mut lists, told) = disk.lists();
        assert_eq!(told.all(), [false]);
        assert!(lists.add(&entry("你好", "ni hao")));
        assert_eq!(lists.added_words(), [entry("你好", "ni hao")]);
        assert_eq!(told.all(), [false, true]);
        assert!(disk.at(ADDED).is_symlink() && !disk.at("words.added.new").exists());
        assert!(lists.block(&entry("拟", "ni")));
        assert_eq!(disk.text(BLOCKED), "拟 ni\n");
        assert_eq!(told.all().len(), 2);
    }

    // or a later start, which reads it, brings its words back
    // @Uat("WD-25")
    #[test]
    fn a_clear_deletes_a_list_that_did_not_read_or_says_it_could_not() {
        let disk = Disk::new("clear");
        disk.unreadable(ADDED);
        let (mut lists, told) = disk.lists();
        lists.clear();
        assert!(!disk.at(ADDED).is_symlink());
        assert!(lists.add(&entry("拟", "ni")));
        assert_eq!(disk.text(ADDED), "拟 ni\n");
        assert_eq!(told.all(), [false]);

        let disk = Disk::new("clear-not");
        fs::create_dir_all(disk.at(ADDED).join("x")).unwrap();
        let (mut lists, told) = disk.lists();
        lists.clear();
        assert_eq!(told.all(), [false, true]);
        // and is still not written over
        assert!(lists.add(&entry("拟", "ni")));
        assert_eq!(told.all(), [false, true, true]);
        assert!(disk.at(ADDED).join("x").exists());
    }

    // @Uat("WD-25")
    #[test]
    fn a_clear_deletes_the_voice_list_that_did_not_read_or_says_it_could_not() {
        let disk = Disk::new("clear-voice");
        disk.unreadable(ALWAYS);
        let (mut lists, told) = disk.lists();
        assert_eq!(told.all(), [false]);
        lists.clear();
        assert!(!disk.at(ALWAYS).is_symlink());
        // and is written again
        assert!(lists.add(&entry("拟", "ni")) && lists.set_voice_always("拟", true));
        assert_eq!(disk.text(ALWAYS), "拟\n");
        assert_eq!(told.all(), [false]);

        let disk = Disk::new("clear-voice-not");
        fs::create_dir_all(disk.at(ALWAYS).join("x")).unwrap();
        let (mut lists, told) = disk.lists();
        lists.clear();
        assert_eq!(told.all(), [false, true]);
        assert!(disk.at(ALWAYS).join("x").exists());
    }

    // @Uat("VO-59")
    #[test]
    fn the_words_voice_always_puts_in_stay_marked_where_the_added_list_did_not_read() {
        let disk = Disk::new("marks");
        let (mut lists, _) = disk.lists();
        lists.add(&entry("攻势", "gong shi"));
        assert!(lists.set_voice_always("攻势", true));
        fs::rename(disk.at(ADDED), disk.at("aside")).unwrap();
        disk.unreadable(ADDED);
        disk.lists();
        fs::rename(disk.at("aside"), disk.at(ADDED)).unwrap();
        assert_eq!(disk.lists().0.voice_always(), ["攻势"]);
    }
    #[test]
    fn a_line_this_build_does_not_read_is_kept_through_a_change() {
        let disk = Disk::new("unknown");
        fs::write(disk.at(BLOCKED), "拟 ni\n你好 ni'hao 1.5 later\n").unwrap();
        let (mut lists, _) = disk.lists();
        assert_eq!(lists.blocked_words(), [entry("拟", "ni")]);
        assert!(lists.block(&entry("好", "hao")) && !lists.block(&entry("好", "hao")));
        assert_eq!(disk.text(BLOCKED), "拟 ni\n好 hao\n你好 ni'hao 1.5 later\n");
        assert!(lists.unblock(&entry("拟", "ni")));
        assert_eq!(disk.lists().0.blocked_words(), [entry("好", "hao")]);
    }

    // a later build's block would come back with the line
    // @Uat("WD-25")
    #[test]
    fn a_clear_empties_the_lists_and_the_lines_that_do_not_read() {
        let disk = Disk::new("cleared");
        fs::write(disk.at(ADDED), "你好 ni'hao\n幽默 you'mo 2 later\n").unwrap();
        fs::write(disk.at(BLOCKED), "你好 ni'hao 1.5 later\n").unwrap();
        let (mut lists, _) = disk.lists();
        assert_eq!((lists.added_words().len(), lists.blocked_words().len()), (1, 0));
        lists.clear();
        assert_eq!(lists.added_words(), []);
        assert_eq!((disk.text(ADDED), disk.text(BLOCKED)), (String::new(), String::new()));
    }

    #[test]
    fn a_clear_the_disk_refused_is_done_by_the_next() {
        for (name, line) in [(ADDED, "你好 ni'hao\n"), (BLOCKED, "你好 ni'hao\n"), (ALWAYS, "你好\n")] {
            let disk = Disk::new("clear-refused");
            // voice has always only what is added
            fs::write(disk.at(ADDED), "你好 ni'hao\n").unwrap();
            fs::write(disk.at(name), line).unwrap();
            let (mut lists, _) = disk.lists();
            let refused = disk.at(&format!("{name}.new")).join("x");
            fs::create_dir_all(&refused).unwrap();
            assert!(!lists.clear() && lists.added_words().is_empty() && lists.blocked_words().is_empty());
            assert_eq!(disk.text(name), line, "{name}");
            fs::remove_dir_all(refused.parent().unwrap()).unwrap();
            assert!(lists.clear());
            assert_eq!(disk.text(name), "", "{name}");
        }
    }

    #[test]
    fn a_clear_takes_what_a_write_killed_halfway_left_of_any_list() {
        // the lists empty, and not
        for added in ["", "你好 ni'hao\n"] {
            let disk = Disk::new("half");
            fs::write(disk.at(ADDED), added).unwrap();
            let halves = [ADDED, BLOCKED, ALWAYS].map(|n| disk.at(&format!("{n}.new")));
            halves.iter().for_each(|f| fs::write(f, "幽默 you'mo\n").unwrap());
            let (mut lists, told) = disk.lists();
            lists.clear();
            assert!(halves.iter().all(|f| !f.exists()), "{added:?}");
            assert!(told.0.lock().unwrap().is_empty());
        }
    }

    #[test]
    fn words_put_back_go_where_they_were() {
        let disk = Disk::new("back");
        let (mut lists, _) = disk.lists();
        let [a, b, c, d] = [("你", "ni"), ("好", "hao"), ("吗", "ma"), ("拟", "ni")].map(|(t, p)| entry(t, p));
        lists.add_all(&[a.clone(), b.clone(), c.clone(), d.clone()]);
        lists.remove_all(&[a.clone(), c.clone(), d.clone()]);
        // past the end at the end; one still there put back by no one
        let back = lists.put_back(&[(9, d.clone()), (2, c.clone()), (1, b.clone()), (0, a.clone())]);
        assert_eq!(back, [a.clone(), c.clone(), d.clone()]);
        let all = [a, b.clone(), c, d];
        assert_eq!(lists.added_words(), all);
        assert_eq!(disk.lists().0.added_words(), all);
        assert_eq!(lists.put_back(&[(0, b)]), []);
    }

    // @Uat("VO-59")
    #[test]
    fn a_word_is_marked_for_voice_while_its_text_is_added() {
        let gong = entry("攻势", "gong shi");
        // [change] made where 攻势 is added and marked: what is marked after, as the files say
        let after = |name: &str, change: &dyn Fn(&mut WordLists, &Disk)| -> Vec<String> {
            let disk = Disk::new(name);
            let (mut lists, _) = disk.lists();
            lists.add(&gong);
            assert!(lists.set_voice_always("攻势", true));
            assert_eq!(disk.text(ADDED), "攻势 gong'shi\n", "as an older build reads it");
            change(&mut lists, &disk);
            disk.lists().0.voice_always()
        };
        let none: [&str; 0] = [];
        assert_eq!(after("kept", &|_, _| ()), ["攻势"]);
        assert_eq!(after("only-added", &|l, _| assert!(!l.set_voice_always("徐婧", true))), ["攻势"]);
        assert_eq!(after("unmarked", &|l, _| assert!(l.set_voice_always("攻势", false))), none);
        let deleted = after("deleted", &|l, _| {
            l.remove(&gong);
            l.add(&gong);
        });
        assert_eq!(deleted, none);
        // an edit adds the edited word, then removes the old: of its reading alone, the same word still
        let edited = |name: &str, to: Entry| {
            after(name, &|l, _| {
                l.add(&to);
                l.remove(&gong);
            })
        };
        assert_eq!(edited("reading", entry("攻势", "gong si")), ["攻势"]);
        assert_eq!(edited("text", entry("功势", "gong shi")), none);
        let cleared = after("cleared-marks", &|l, _| {
            l.clear();
            l.add(&gong);
        });
        assert_eq!(cleared, none);
        // deleted by an older build, which leaves the marks' file
        let older = after("older", &|_, disk| {
            fs::write(disk.at(ADDED), "").unwrap();
            disk.lists().0.add(&gong);
        });
        assert_eq!(older, none);
        // a restore's, beside those marked or in their place: added ones alone
        let put = |name: &str, merge: bool| {
            after(name, &|l, _| {
                l.add(&entry("徐婧", "xu jing"));
                l.put_voice_always(&["徐婧".into(), "不在".into()], merge);
            })
        };
        assert_eq!(put("merged", true), ["攻势", "徐婧"]);
        assert_eq!(put("replaced", false), ["徐婧"]);
    }

    #[test]
    fn the_lists_read_back_are_applied_to_a_model() {
        let disk = Disk::new("applied");
        let (mut lists, _) = disk.lists();
        lists.add(&entry("拟好", "ni hao"));
        lists.block(&entry("你好", "ni hao"));
        let words = crate::user::fixture::words();
        let mut model = words.model();
        disk.lists().0.apply_to(&mut model);
        assert_eq!(model.listed_texts(), ["拟好"].map(u16s));
        assert!(model.blocks_text(&u16s("你好")) && !model.blocks_text(&u16s("你")));
    }

    #[test]
    fn pinyin_run_together_is_split_for_a_word_not_a_sentence() {
        let nis = |n: usize, sep: &str| super::entry(&"你".repeat(n), &format!("ni{sep}").repeat(n));
        let read = |n: usize| Some(entry(&"你".repeat(n), "ni ".repeat(n).trim_end()));
        assert_eq!(nis(MAX_SPLIT, ""), read(MAX_SPLIT));
        assert_eq!(nis(MAX_SPLIT + 1, ""), None);
        assert_eq!(nis(MAX_SPLIT + 1, " "), read(MAX_SPLIT + 1));
        assert_eq!(super::entry("你好", &"a".repeat(100_000)), None);
    }

    #[test]
    fn a_blocked_word_of_han_and_letters_is_read_back_as_written() {
        let disk = Disk::new("mixed");
        let letters = |s: &str| s.chars().map(|c| crate::pinyin::letter_syllable(c as u16)).collect::<Vec<_>>();
        let phone = [entry("我的", "wo de").syllables, letters("iphone")].concat();
        let e_ren = [letters("e"), entry("人", "ren").syllables].concat();
        let written = [Entry::new(u16s("我的iPhone"), phone), Entry::new(u16s("e人"), e_ren)];
        disk.lists().0.block_all(&written);
        assert_eq!(disk.text(BLOCKED), "我的iPhone wo'de'I'P'H'O'N'E\ne人 E'ren\n");
        assert_eq!(disk.lists().0.blocked_words(), written);
        // typed in capitals, not by letters
        assert_eq!(blocked_entry("我的", "WO DE"), Some(entry("我的", "wo de")));
        assert_eq!(blocked_entry("啊", "A"), Some(entry("啊", "a")));
    }

    #[test]
    fn a_blocked_emoji_reads_as_its_word_whatever_its_code_points() {
        // a keycap is an emoji, though its digit is a word's: no table hides it
        for (emoji, word) in [("👍🏻", "hao"), ("😃", "ni hao"), ("ℹ️", "xin"), ("1️⃣", "yi")] {
            assert_eq!(blocked_entry(emoji, word), Some(entry(emoji, word)), "{emoji}");
            assert!(!is_wordly(emoji), "{emoji}");
        }
        // letters as any word: a syllable a character, or none
        assert_eq!(blocked_entry("abc", "a'o"), None);
        let disk = Disk::new("emoji");
        fs::write(disk.at(BLOCKED), "👍🏻 hao\n😃 ni'hao 0\n👌 hao x\nℹ️ xin\n").unwrap();
        let texts: Vec<Text> = disk.lists().0.blocked_words().into_iter().map(|e| e.text).collect();
        assert_eq!(texts, ["👍🏻", "😃", "ℹ️"].map(u16s));
    }

    // a Latin candidate blocked in pinyin is written as its letters
    // @Uat("PY-117")
    #[test]
    fn a_blocked_latin_word_reads_back_as_its_letters() {
        let disk = Disk::new("latin");
        fs::write(disk.at(BLOCKED), "hello H'E'L'L'O\niPhone I'P'H'O'N'E\n").unwrap();
        let read = disk.lists().0.blocked_words();
        let letters = |word: &str| {
            Entry::new(u16s(word), word.to_uppercase().chars().map(|c| syllables().id(&c.to_string())).collect())
        };
        assert_eq!(read, ["hello", "iPhone"].map(letters));
    }
}
