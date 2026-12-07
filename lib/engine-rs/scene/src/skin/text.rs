//! `SkinText.kt`: the text files of a skin (INI files and their colours). They are hand-edited and come from anywhere,
//! so the reading forgives what it can and never fails: a line that is not `key=value` or `[section]` is skipped, keys
//! before any section are dropped, a section written twice is one, and the first value of a key wins.

use crate::kt::{OMap, len16, trim};

/// An INI file of a skin, read: its sections by name, each its keys and values.
pub type Ini = OMap<String, OMap<String, String>>;

/// Bytes as text: UTF-16 or UTF-8 by its byte-order mark, UTF-8 where it reads as such, else [legacy]'s.
pub fn decode(bytes: &[u8], legacy: &dyn Fn(&[u8]) -> String) -> String {
    if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE {
        return utf16(bytes, true);
    }
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        return utf16(bytes, false);
    }
    let from = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) { 3 } else { 0 };
    match std::str::from_utf8(&bytes[from..]) {
        Ok(s) => s.to_string(),
        Err(_) => legacy(bytes),
    }
}

// a lone surrogate, which a Kotlin string keeps, is U+FFFD here
fn utf16(b: &[u8], little: bool) -> String {
    let units: Vec<u16> = b[2..]
        .chunks_exact(2)
        .map(|p| if little { u16::from_le_bytes([p[0], p[1]]) } else { u16::from_be_bytes([p[0], p[1]]) })
        .collect();
    String::from_utf16_lossy(&units)
}

/// Kotlin's `lineSequence()`: split at `\r\n`, `\n` or `\r`.
pub fn lines(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = Some(text);
    std::iter::from_fn(move || {
        let s = rest?;
        match s.find(['\r', '\n']) {
            None => {
                rest = None;
                Some(s)
            }
            Some(i) => {
                let skip = if s[i..].starts_with("\r\n") { 2 } else { 1 };
                rest = Some(&s[i + skip..]);
                Some(&s[..i])
            }
        }
    })
}

/// [text] as INI sections; comments start with `;`, `#` or `//`.
pub fn ini(text: &str) -> Ini {
    let mut out: Ini = Vec::new();
    let mut index = std::collections::HashMap::<String, usize>::new();
    let mut section: Option<usize> = None;
    for raw in lines(text) {
        let line = trim(raw);
        if comment(line) {
            continue;
        }
        if len16(line) >= 2 && line.starts_with('[') && line.ends_with(']') {
            // an empty name, or one past the cap: its keys dropped till the next
            let name = trim(&line[1..line.len() - 1]);
            section = if name.is_empty() || out.len() >= MAX_SECTIONS {
                None
            } else {
                Some(*index.entry(name.to_string()).or_insert_with(|| {
                    out.push((name.to_string(), Vec::new()));
                    out.len() - 1
                }))
            };
        } else if let Some(s) = section {
            pair(line, &mut out[s].1);
        }
    }
    out
}

fn comment(line: &str) -> bool {
    line.is_empty() || line.starts_with(';') || line.starts_with('#') || line.starts_with("//")
}

fn pair(line: &str, into: &mut OMap<String, String>) {
    let Some(eq) = line.find('=') else { return };
    if eq == 0 || into.len() >= MAX_KEYS {
        return;
    }
    let key = trim(&line[..eq]);
    if !key.is_empty() && !into.iter().any(|(k, _)| k == key) {
        into.push((key.to_string(), trim(&line[eq + 1..]).to_string()));
    }
}

/// A section's value.
pub fn get<'a>(ini: &'a Ini, section: &str, key: &str) -> Option<&'a str> {
    sec(ini, section).and_then(|s| val(s, key))
}

pub fn sec<'a>(ini: &'a Ini, section: &str) -> Option<&'a OMap<String, String>> {
    ini.iter().find(|(k, _)| k == section).map(|(_, v)| v)
}

pub fn val<'a>(s: &'a OMap<String, String>, key: &str) -> Option<&'a str> {
    s.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

/// A colour as skins write it: Baidu's `rrggbb` or `aarrggbb`, Sogou's `0xAARRGGBB`, either with `#`; as ARGB, or none.
pub fn color(value: Option<&str>) -> Option<i32> {
    let v = trim(value?);
    let v = v.strip_prefix("0x").unwrap_or(v);
    let v = v.strip_prefix("0X").unwrap_or(v);
    let v = v.strip_prefix('#').unwrap_or(v);
    if !v.chars().all(|c| c.is_ascii_hexdigit()) || v.len() != RGB_DIGITS && v.len() != ARGB_DIGITS {
        return None;
    }
    let n = u32::from_str_radix(v, 16).ok()? as i32;
    Some(if v.len() == RGB_DIGITS { n | OPAQUE } else { n })
}

/// Whole numbers separated by commas (`0,0,1080,126`), [count] of them, or none.
pub fn ints(value: Option<&str>, count: usize) -> Option<Vec<i32>> {
    let parts: Vec<&str> = value?.split(',').map(trim).collect();
    if parts.len() < count {
        return None;
    }
    parts[..count].iter().map(|p| to_int(p).filter(|n| (-MAX_COORD..=MAX_COORD).contains(n))).collect()
}

/// Kotlin's `String.toIntOrNull()`: a sign, then decimal digits of any script (`１０８０` is 1080).
pub fn to_int(s: &str) -> Option<i32> {
    if s.is_empty() || s == "+" || s == "-" {
        return None;
    }
    let ascii: Option<String> = s
        .chars()
        .map(|c| if c == '+' || c == '-' { Some(c) } else { crate::kt::decimal(c).map(|d| (b'0' + d as u8) as char) })
        .collect();
    ascii?.parse::<i32>().ok()
}

// a section or a key past these is dropped: a skin has a few hundred of each, a crafted file millions
pub const MAX_SECTIONS: usize = 10_000;
pub const MAX_KEYS: usize = 1_000;

// a coordinate past this is no skin's (they are a few thousand pixels)
const MAX_COORD: i32 = 100_000;
const RGB_DIGITS: usize = 6;
const ARGB_DIGITS: usize = 8;
const OPAQUE: i32 = -0x100_0000;

/// Kotlin's `String.toDoubleOrNull()` (Java's `Double.valueOf` grammar, screened): white space around, a sign, `NaN`,
/// `Infinity`, a decimal with an exponent, a trailing `f` or `d`; not Rust's `inf` or `nan`. Hexadecimal ones are none here.
pub fn to_double(s: &str) -> Option<f64> {
    let t = s.trim_matches(|c: char| c <= ' ');
    let body = t.strip_prefix(['+', '-']).unwrap_or(t);
    if body == "NaN" {
        return Some(f64::NAN);
    }
    if body == "Infinity" {
        return Some(if t.starts_with('-') { f64::NEG_INFINITY } else { f64::INFINITY });
    }
    let t = t.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(t);
    let body = t.strip_prefix(['+', '-']).unwrap_or(t);
    let mantissa = body.split(['e', 'E']).next().unwrap_or("");
    let ok = !body.is_empty()
        && mantissa.bytes().any(|c| c.is_ascii_digit())
        && body.bytes().all(|c| c.is_ascii_digit() || matches!(c, b'.' | b'e' | b'E' | b'+' | b'-'));
    if !ok {
        return None;
    }
    t.parse::<f64>().ok()
}
