// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! libime's pinyin `.dict` files (fcitx5-pinyin-zhwiki's) read without libime, as the text its own tools write
//! (`LibimeFiles`).

use super::libime_trie::{BigEndianInput, LibimeTrie};
use super::zstd;
use crate::data::DataError;
use crate::text::charset::Charset;
use crate::user::source_text::{escape_value, java_float_string};
use std::borrow::Cow;

const PINYIN_MAGIC: i32 = 0x000fc613;

const PINYIN_SEPARATOR: u8 = b'!';

/// `pinyinDictionary`: a `.dict` as `saveText` writes it: `text pin'yin cost` a line, the cost written to read back
/// as the same float.
pub fn pinyin_dictionary(data: &[u8]) -> Result<Vec<String>, DataError> {
    let mut lines = Vec::new();
    pinyin_lines(data, &mut |l| lines.push(l))?;
    Ok(lines)
}

/// `writePinyinDictionary`: [pinyin_dictionary]'s lines streamed to [line], so no list of a whole dictionary's
/// strings is held.
pub fn pinyin_lines(data: &[u8], line: &mut dyn FnMut(String)) -> Result<(), DataError> {
    let body = body(data, PINYIN_MAGIC, "pinyin dictionary", 2)?;
    let trie = LibimeTrie::read(&mut BigEndianInput::new(&body, 0))?;
    trie.for_each(&mut |key, value| {
        let Some(sep) = key.iter().position(|&b| b == PINYIN_SEPARATOR) else { return };
        let Some(reading) = spell(&key[..sep]) else { return };
        let cost = f32::from_bits(value as u32);
        if !cost.is_finite() {
            return;
        }
        let text = Charset::Utf8.string(&key[sep + 1..]);
        line(format!("{} {reading} {}", escape_value(&text), java_float_string(cost)));
    })
}

fn spell(bytes: &[u8]) -> Option<String> {
    if bytes.len() % 2 != 0 {
        return None;
    }
    let mut out = String::new();
    for (n, pair) in bytes.chunks(2).enumerate() {
        if n != 0 {
            out.push('\'');
        }
        // Kotlin's bytes are signed: a high byte is no index either
        let index = |b: u8| usize::try_from(i32::from(b as i8) - i32::from(b'A')).ok();
        out.push_str(index(pair[0]).and_then(|i| INITIALS.get(i)).copied().unwrap_or(""));
        out.push_str(&index(pair[1]).and_then(final_of).unwrap_or(Cow::Borrowed("")));
    }
    Some(out)
}

fn final_of(i: usize) -> Option<Cow<'static, str>> {
    match FINALS.get(i) {
        Some(f) => Some(Cow::Borrowed(f)),
        None => (i - FINALS.len() < 26).then(|| Cow::Owned(char::from(b'A' + (i - FINALS.len()) as u8).to_string())),
    }
}

const INITIALS: [&str; 24] = [
    "b", "p", "m", "f", "d", "t", "n", "l", "g", "k", "h", "j", "q", "x", "zh", "ch", "sh", "r", "z", "c", "s", "y",
    "w", "",
];

// then 'A' to 'Z', each itself
const FINALS: [&str; 36] = [
    "a", "ai", "an", "ang", "ao", "e", "ei", "en", "eng", "er", "o", "ong", "ou", "i", "ia", "ie", "iao", "iu", "ian",
    "in", "iang", "ing", "iong", "u", "ua", "uo", "uai", "ui", "uan", "un", "uang", "v", "ve", "ue", "ng", "",
];

fn magic(data: &[u8]) -> i32 {
    if data.len() < 8 { -1 } else { i32::from_be_bytes([data[0], data[1], data[2], data[3]]) }
}

fn body<'a>(data: &'a [u8], want: i32, what: &str, compressed_from: i32) -> Result<Cow<'a, [u8]>, DataError> {
    if magic(data) != want {
        return Err(DataError(format!("not a libime {what}")));
    }
    let version = BigEndianInput::new(data, 4).u32()?;
    match version {
        v if (1..compressed_from).contains(&v) => Ok(Cow::Borrowed(&data[8..])),
        v if v == compressed_from => Ok(Cow::Owned(zstd::decompress(data, 8, zstd::MAX_OUTPUT)?)),
        v => Err(DataError(format!("libime {what} version {v}"))),
    }
}
