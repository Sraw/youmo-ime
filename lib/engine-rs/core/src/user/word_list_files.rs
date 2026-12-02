// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Word list files as imported into the base dictionary, and the user's own exports told apart (`WordListFiles`).

use super::imports::word_text;
use super::source_text::{escape_value, trim};
use super::word_lists::{self, bom_charset};
use crate::phrase::kt_lines;
use crate::text::charset::{Charset, StrictReader};
use crate::text::java_encoded;
use std::io::{self, Read};

/// `EXPORT_MARK`: the export's first line, never translated, so an export is recognised in any language.
pub const EXPORT_MARK: &str = "# youmo-words 1";

/// `LEARNED_MARK`: before a learned word in the export, apart (`~ 拟好 ni'hao 3.0`).
pub const LEARNED_MARK: &str = "~";

/// `ENGLISH_BLOCK_MARK`: before an English word blocked in the export (`!@en the`).
pub const ENGLISH_BLOCK_MARK: &str = "!@en ";

// exports before EXPORT_MARK, one header per language shipped
const OLD_HEADERS: [&str; 3] = [
    "# Youmo IME user dictionary: a word a line, its pinyin after it; a ! before a word blocks it",
    "# 幽默输入法用户词库：一行一个词，词后面是拼音；! 开头的是屏蔽的词",
    "# 幽默輸入法使用者詞庫：一行一個詞，詞後面是拼音；! 開頭的是封鎖的詞",
];

const BUFFER: usize = 8192;

/// Opens the file anew from its start, once per pass.
pub type Open<'a> = dyn FnMut() -> io::Result<Box<dyn Read + 'a>> + 'a;

fn strip_bom(s: &str) -> &str {
    s.strip_prefix('\u{FEFF}').unwrap_or(s)
}

fn trim_start(s: &str) -> &str {
    s.trim_start_matches(super::source_text::is_whitespace)
}

/// `charset`: [open]'s word list's charset by [word_lists::decode]'s rules, read through rather than whole.
pub fn charset(open: &mut Open) -> io::Result<Charset> {
    let mut head = [0u8; 2];
    let n = open()?.read(&mut head)?;
    if let Some(c) = bom_charset(&head, n) {
        return Ok(c);
    }
    let mut input = open()?;
    let mut reader = StrictReader::new(&mut *input, Charset::Utf8);
    loop {
        match reader.read(BUFFER) {
            Ok(Some(_)) => {}
            Ok(None) => return Ok(Charset::Utf8),
            Err(Ok(_)) => return Ok(Charset::Gb18030),
            Err(Err(e)) => return Err(e),
        }
    }
}

/// `baseLine`: [line] of a file imported into the base, in libime's format: kept if already so, else read as a word
/// list line; None for a line without pinyin or a blocked one. A learned word is read only in the user's [export].
pub fn base_line(line: &str, export: bool) -> Option<String> {
    let bare = strip_bom(line);
    let learned = trim_start(bare).starts_with(LEARNED_MARK);
    if learned && !export {
        return None;
    }
    let plain = if learned { &trim_start(bare)[LEARNED_MARK.len()..] } else { bare };
    if !learned && word_text::dictionary_entry(plain).is_some() {
        return Some(plain.to_string());
    }
    let read = word_lists::line(plain)?;
    if read.blocked {
        return None;
    }
    let entry = word_lists::entry(&read.text, read.pinyin.as_deref()?)?;
    Some(format!("{} {} 0", escape_value(&java_encoded(&entry.text)), String::from_utf16_lossy(&entry.apostrophed())))
}

/// `baseLines`: whether it is an export told by its first non-blank line.
pub fn base_lines<'a, I: IntoIterator<Item = String> + 'a>(lines: I) -> impl Iterator<Item = String> + 'a {
    let mut export: Option<bool> = None;
    lines.into_iter().filter_map(move |line| {
        if export.is_none() {
            export = export_mark(&line, false);
        }
        base_line(&line, export == Some(true))
    })
}

// the lines of [head] up to its last whole line: a cut character would read UTF-8 as GB18030; UTF-16 to a whole unit
fn head_lines(head: &[u8]) -> Vec<String> {
    let utf16 = bom_charset(head, head.len()).is_some();
    let end = if utf16 { head.len() & !1 } else { head.iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1) };
    let text = word_lists::decode(if end > 0 { &head[..end] } else { head });
    kt_lines(&text).into_iter().map(str::to_string).collect()
}

fn header(line: &str) -> Option<&str> {
    Some(trim(strip_bom(line))).filter(|h| !h.is_empty())
}

/// `exportMark`: whether a file is an export, by its first non-blank line; None for a blank [line].
pub fn export_mark(line: &str, old: bool) -> Option<bool> {
    header(line).map(|h| h == EXPORT_MARK || old && OLD_HEADERS.contains(&h))
}

/// `isOwnExport`: whether [head]'s first non-blank line is [EXPORT_MARK] or an older export's header.
pub fn is_own_export(head: &[u8]) -> bool {
    own_export(&head_lines(head))
}

fn own_export(lines: &[String]) -> bool {
    lines.iter().find_map(|l| export_mark(l, true)) == Some(true)
}

/// `isUserExport`: [is_own_export], or a `!` line, which no other list has and the base would drop.
pub fn is_user_export(head: &[u8]) -> bool {
    let lines = head_lines(head);
    own_export(&lines) || lines.iter().any(|l| trim_start(strip_bom(l)).starts_with('!'))
}
