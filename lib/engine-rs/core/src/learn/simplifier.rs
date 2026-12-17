// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Traditional characters to simplified, one at a time, for app text learning reads (`Simplifier`): OpenCC's
//! character tables as the app ships them. Text is traditional if one of its characters never appears in simplified
//! text; simplified text is left alone. A character simplified text also has (one OpenCC's T2S table keeps as one of
//! its own readings, or one in GB2312) is changed only in traditional text; one OpenCC's S2T table has as simplified
//! is never changed.

use super::gb2312;
use crate::text::{Text, code_point_count, code_points, is_whitespace};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Default)]
pub struct Simplifier {
    map: HashMap<u32, u32>,
    in_traditional: HashMap<u32, u32>,
}

impl Simplifier {
    /// Nothing changed (`Simplifier.NONE`).
    pub fn none() -> Self {
        Self::default()
    }

    pub fn simplify(&self, text: &[u16]) -> Text {
        if !code_points(text).any(|c| self.map.contains_key(&c)) {
            return text.to_vec();
        }
        let mut out = Text::with_capacity(text.len());
        for c in code_points(text) {
            push_code_point(&mut out, *self.map.get(&c).or_else(|| self.in_traditional.get(&c)).unwrap_or(&c));
        }
        out
    }

    /// [by_char]'s readings with each traditional character read as its simplified one too: 園 as 园, 乾 as qian
    /// and as 干.
    pub fn with_traditional(&self, by_char: &HashMap<u32, Vec<i32>>) -> HashMap<u32, Vec<i32>> {
        let mut out = by_char.clone();
        for table in [&self.map, &self.in_traditional] {
            for (from, to) in table {
                let Some(theirs) = by_char.get(to) else { continue };
                match by_char.get(from) {
                    None => {
                        out.insert(*from, theirs.clone());
                    }
                    Some(own) => {
                        let new: Vec<i32> = theirs.iter().copied().filter(|t| !own.contains(t)).collect();
                        if !new.is_empty() {
                            out.insert(*from, own.iter().copied().chain(new).collect());
                        }
                    }
                }
            }
        }
        out
    }

    /// Reads OpenCC's `TSCharacters.txt` ([traditional]: per line a character, a tab, its simplified ones
    /// space-separated, the usual first) and `STCharacters.txt` ([simplified], the reverse): each traditional
    /// character to its first simplified one; one whose first is itself stays. `#` lines and phrases are skipped.
    pub fn read(traditional: &[u8], simplified: &[u8]) -> Simplifier {
        let simplified_already: HashSet<u32> = entries(simplified).into_iter().map(|(k, _)| k).collect();
        let mut s = Simplifier::default();
        for (key, values) in entries(traditional) {
            // OpenCC's first value unless it is the character itself (覆 覆 复: 覆蓋 is 覆盖, not 复盖)
            let Some(&to) = values.first().filter(|&&v| v != key) else { continue };
            if simplified_already.contains(&key) {
                continue;
            }
            let shared = values.contains(&key) || in_gb2312(key);
            if shared { &mut s.in_traditional } else { &mut s.map }.insert(key, to);
        }
        s
    }
}

/// Whether GB2312's encoder takes [c] (`CharsetEncoder.canEncode`): a BMP character in [gb2312]'s table, which
/// tools/Gb2312.java writes from the JVM.
pub fn in_gb2312(c: u32) -> bool {
    if c > 0xFFFF {
        return false;
    }
    let c = c as u16;
    if c >= gb2312::HAN_FROM {
        let at = (c - gb2312::HAN_FROM) as usize;
        if let Some(bits) = gb2312::HAN.get(at / 64) {
            return bits >> (at % 64) & 1 != 0;
        }
    }
    gb2312::RANGES
        .binary_search_by(|&(from, to)| {
            if to < c {
                std::cmp::Ordering::Less
            } else if from > c {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

fn push_code_point(out: &mut Text, c: u32) {
    if c >= 0x10000 {
        let c = c - 0x10000;
        out.push(0xD800 + (c >> 10) as u16);
        out.push(0xDC00 + (c & 0x3FF) as u16);
    } else {
        out.push(c as u16);
    }
}

// each table line as a character and the single characters it maps to: Kotlin's lineSequence, trim and split
fn entries(table: &[u8]) -> Vec<(u32, Vec<u32>)> {
    let text: Text = String::from_utf8_lossy(table).encode_utf16().collect();
    let mut out = Vec::new();
    for line in lines(&text) {
        let Some(tab) = line.iter().position(|&c| c == b'\t' as u16) else { continue };
        if line.first() == Some(&(b'#' as u16)) {
            continue;
        }
        let key = &line[..tab];
        if code_point_count(key) != 1 {
            continue;
        }
        let mut rest = &line[tab + 1..];
        while let Some((&c, r)) = rest.split_first()
            && is_whitespace(c)
        {
            rest = r;
        }
        while let Some((&c, r)) = rest.split_last()
            && is_whitespace(c)
        {
            rest = r;
        }
        let values = rest
            .split(|&c| c == b' ' as u16)
            .filter(|v| code_point_count(v) == 1)
            .map(|v| code_points(v).next().unwrap())
            .collect();
        out.push((code_points(key).next().unwrap(), values));
    }
    out
}

// split at \r\n, \n and \r, as Kotlin's lineSequence
fn lines(text: &[u16]) -> Vec<&[u16]> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < text.len() {
        let c = text[i];
        if c == b'\n' as u16 || c == b'\r' as u16 {
            out.push(&text[start..i]);
            i += if c == b'\r' as u16 && text.get(i + 1) == Some(&(b'\n' as u16)) { 2 } else { 1 };
            start = i;
        } else {
            i += 1;
        }
    }
    out.push(&text[start..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::u16s;

    #[test]
    fn comments_phrases_and_lines_of_no_character_change_nothing() {
        let rows = [
            ("# 點\t点\n軟體\t软件\n點\n\n", "", "軟體點", "軟體點"),
            ("#\t号\n點\t 点 \r\n", "", "#點", "#点"),
            // a phrase among the simplified ones is none of the character's
            ("點\t点点 点\n", "", "點", "点"),
            // simplified already
            ("點\t点\n", "點\t點\n", "點", "點"),
            // the character itself its usual one
            ("淨\t净\n覆\t覆 复\n", "", "覆淨", "覆净"),
            // simplified text has 乾 too
            ("乾\t干 乾\n淨\t净\n", "", "乾", "乾"),
            ("乾\t干 乾\n淨\t净\n", "", "乾淨", "干净"),
        ];
        for (traditional, simplified, text, expected) in rows {
            let s = Simplifier::read(traditional.as_bytes(), simplified.as_bytes());
            assert_eq!(s.simplify(&u16s(text)), u16s(expected), "{traditional:?}");
        }
        assert_eq!(Simplifier::none().simplify(&u16s("點")), u16s("點"));
    }
}
