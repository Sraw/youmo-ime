// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The text sources' lines, and Java's orders and number formats the shipped data keeps.

use std::collections::HashMap;
use std::fmt;
use std::hash::Hash;
use youmo_engine::text::u16s;
use youmo_engine::user::SourceError;
use youmo_engine::user::dictionary_file::java_hash;

/// What stops a command: bad input, said as it is.
#[derive(Debug)]
pub struct Fail(pub String);

pub type Result<T> = std::result::Result<T, Fail>;

impl fmt::Display for Fail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<String> for Fail {
    fn from(e: String) -> Fail {
        Fail(e)
    }
}

impl From<&str> for Fail {
    fn from(e: &str) -> Fail {
        Fail(e.into())
    }
}

impl From<SourceError> for Fail {
    fn from(e: SourceError) -> Fail {
        Fail(e.to_string())
    }
}

impl From<youmo_engine::DataError> for Fail {
    fn from(e: youmo_engine::DataError) -> Fail {
        Fail(e.to_string())
    }
}

impl From<std::io::Error> for Fail {
    fn from(e: std::io::Error) -> Fail {
        Fail(e.to_string())
    }
}

/// Wrong at [line] (from 1) of [source].
pub fn fail<T>(source: &str, line: usize, message: impl fmt::Display) -> Result<T> {
    Err(Fail(format!("{source}:{line}: {message}")))
}

macro_rules! ensure {
    ($cond:expr, $($msg:tt)+) => {
        if !$cond {
            return Err($crate::text::Fail(format!($($msg)+)));
        }
    };
}
pub(crate) use ensure;

/// [text]'s lines, ended by `\n`, `\r\n` or `\r`; no empty one after the last end.
pub fn lines(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let end = rest.bytes().position(|b| b == b'\n' || b == b'\r').unwrap_or(rest.len());
        let line = &rest[..end];
        rest = &rest[end..];
        rest = rest.strip_prefix("\r\n").unwrap_or_else(|| if rest.is_empty() { rest } else { &rest[1..] });
        Some(line)
    })
}

/// [lines] numbered from 1, a leading BOM dropped, what [each] finds wrong said with where.
pub fn each_line<'t>(text: &'t str, source: &str, mut each: impl FnMut(&'t str, usize) -> Result<()>) -> Result<()> {
    for (i, line) in lines(text.strip_prefix('\u{FEFF}').unwrap_or(text)).enumerate() {
        each(line, i + 1).or_else(|e| fail(source, i + 1, e))?;
    }
    Ok(())
}

/// `lineSequence`: as [lines], and the empty line after a last line's end.
pub fn all_lines(text: &str) -> impl Iterator<Item = &str> {
    lines(text).chain((text.is_empty() || text.ends_with(['\n', '\r'])).then_some(""))
}

pub fn read(path: &str) -> Result<String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    Ok(String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))
}

/// What is before [at], all of it without one.
pub fn before(text: &str, at: char) -> &str {
    text.split_once(at).map_or(text, |(b, _)| b)
}

pub fn one_char(text: &str) -> Option<char> {
    let mut it = text.chars();
    it.next().filter(|_| it.next().is_none())
}

/// Kotlin's `toIntOrNull(16)`.
pub fn hex(text: &str) -> Option<i32> {
    i32::from_str_radix(text, 16).ok()
}

/// Strings in Java's order, by UTF-16 unit.
pub fn units(text: &str) -> Vec<u16> {
    u16s(text)
}

pub fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// [keys] in a java.util.HashMap's order, each put in this order: the order the shipped data has where nothing else
/// tells two entries apart.
pub fn hash_order<K>(keys: Vec<K>, hash: impl Fn(&K) -> i32) -> Vec<K> {
    let mut capacity = 16usize;
    while keys.len() * 4 > capacity * 3 {
        capacity *= 2;
    }
    let mut placed: Vec<(usize, K)> = keys
        .into_iter()
        .map(|k| {
            let h = hash(&k) as u32;
            ((h ^ (h >> 16)) as usize & (capacity - 1), k)
        })
        .collect();
    placed.sort_by_key(|p| p.0);
    placed.into_iter().map(|p| p.1).collect()
}

pub fn string_hash(text: &str) -> i32 {
    java_hash(&u16s(text))
}

/// `List<Int>.hashCode`.
pub fn ints_hash(list: &[i32]) -> i32 {
    list.iter().fold(1i32, |h, &v| h.wrapping_mul(31).wrapping_add(v))
}

/// Entries in the order first put, a later value in its key's place.
pub struct Ordered<K, V> {
    places: HashMap<K, usize>,
    pub entries: Vec<(K, V)>,
}

impl<K: Hash + Eq + Clone, V> Ordered<K, V> {
    pub fn new() -> Self {
        Ordered { places: HashMap::new(), entries: Vec::new() }
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        self.places.get(key).map(|&i| &self.entries[i].1)
    }

    pub fn put(&mut self, key: K, value: V) {
        match self.places.get(&key) {
            Some(&i) => self.entries[i].1 = value,
            None => {
                self.places.insert(key.clone(), self.entries.len());
                self.entries.push((key, value));
            }
        }
    }

    pub fn entry(&mut self, key: K, make: impl FnOnce() -> V) -> &mut V {
        let i = *self.places.entry(key.clone()).or_insert_with(|| {
            self.entries.push((key, make()));
            self.entries.len() - 1
        });
        &mut self.entries[i].1
    }
}

/// Java's `%.<places>f`: the shortest decimal that reads as [v], rounded half up.
pub fn fixed(v: f64, places: usize) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    let shortest = format!("{}", v.abs());
    let (whole, part) = shortest.split_once('.').unwrap_or((&shortest, ""));
    let mut digits: Vec<u8> = whole.bytes().chain(part.bytes().chain(std::iter::repeat(b'0')).take(places)).collect();
    if part.as_bytes().get(places).is_some_and(|&d| d >= b'5') {
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, b'1');
                break;
            }
            i -= 1;
            if digits[i] == b'9' {
                digits[i] = b'0';
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let mut out = String::from_utf8(digits).unwrap();
    if places > 0 {
        out.insert(out.len() - places, '.');
    }
    if v.is_sign_negative() { format!("-{out}") } else { out }
}

/// Every row's (why, got, expected) that differs, at once.
#[cfg(test)]
#[track_caller]
pub fn agree<W: std::fmt::Display, T: PartialEq + std::fmt::Debug>(rows: impl IntoIterator<Item = (W, T, T)>) {
    let differ = rows.into_iter().filter(|(_, got, expected)| got != expected);
    let wrong: Vec<String> = differ.map(|(why, got, e)| format!("{why}: {got:?}, not {e:?}")).collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_end_as_java_reads_them() {
        assert_eq!(lines("a\r\nb\rc\n\nd").collect::<Vec<_>>(), ["a", "b", "c", "", "d"]);
        assert_eq!(lines("a\n").collect::<Vec<_>>(), ["a"]);
        assert_eq!(all_lines("a\n").collect::<Vec<_>>(), ["a", ""]);
    }

    #[test]
    fn numbers_round_half_up_as_javas_formatter() {
        assert_eq!(fixed(0.0005, 3), "0.001");
        assert_eq!(fixed(-5.6, 3), "-5.600");
        assert_eq!(fixed(9.9996, 3), "10.000");
        assert_eq!(fixed(12.0, 0), "12");
        assert_eq!(fixed(-0.0001, 3), "-0.000");
    }

    #[test]
    fn keys_come_as_a_hash_map_gives_them() {
        // "Aa" and "BB" hash alike: in the order put
        let keys = vec!["b", "BB", "a", "Aa"];
        assert_eq!(hash_order(keys, |k| string_hash(k)), ["BB", "Aa", "a", "b"]);
    }
}
