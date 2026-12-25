// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::data::DataError;

struct Part {
    from_end: bool,
    char: usize,
    key: i32,
}

struct Rule {
    exact: bool,
    length: usize,
    parts: Vec<Part>,
}

/// A table's 组词规则 as libime reads them (`table/PhraseRules.kt`): `e2=p11+p12+p21+p22` codes a two-character
/// phrase from the first two keys of each, `a4=p11+p21+p31+n11` one of four or more (`n` counts characters from
/// the end); a key index may be a letter counting from the code's end (`z` last). The first rule that applies wins.
pub struct PhraseRules {
    rules: Vec<Rule>,
}

/// A character's code, read where it is.
pub trait Keyed {
    fn length(&self) -> usize;

    fn key(&self, at: usize) -> u16;
}

impl PhraseRules {
    /// [rules] in the table's order; a malformed one is the Kotlin parser's IllegalArgumentException.
    pub fn new(rules: &[(String, String)]) -> Result<Self, DataError> {
        Ok(PhraseRules { rules: rules.iter().map(|(n, v)| parse(n, v)).collect::<Result<_, _>>()? })
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// `encode`: the code of [text] from its characters' [code_of]; None if no rule applies or a character has none.
    pub fn encode<C: Keyed>(&self, text: &[u16], code_of: &dyn Fn(&[u16]) -> Option<C>) -> Option<Vec<u16>> {
        let chars = code_points(text);
        self.rules.iter().find_map(|rule| {
            let applies = if rule.exact { chars.len() == rule.length } else { chars.len() >= rule.length };
            if applies { apply(rule, &chars, code_of) } else { None }
        })
    }
}

fn apply<C: Keyed>(rule: &Rule, chars: &[&[u16]], code_of: &dyn Fn(&[u16]) -> Option<C>) -> Option<Vec<u16>> {
    let mut out = Vec::new();
    let mut taken: Vec<(usize, i64, bool)> = Vec::new();
    // p00: a placeholder some tables pad their rules with
    for part in rule.parts.iter().filter(|p| p.char != 0) {
        if part.char > chars.len() {
            return None;
        }
        let index = if part.from_end { chars.len() - part.char } else { part.char - 1 };
        let code = code_of(chars[index])?;
        let at = if part.key > 0 { part.key as i64 - 1 } else { code.length() as i64 + part.key as i64 };
        let key_from_end = part.key < 0;
        // a key named from both ends is taken once, checked as the Kotlin rule checks it
        if (0..code.length() as i64).contains(&at) && !taken.contains(&(index, at, !key_from_end)) {
            out.push(code.key(at as usize));
            taken.push((index, at, key_from_end));
        }
    }
    if out.is_empty() { None } else { Some(out) }
}

fn bad(what: String) -> DataError {
    DataError(what)
}

fn parse(name: &str, value: &str) -> Result<Rule, DataError> {
    let n: Vec<u16> = name.encode_utf16().collect();
    let lower = |c: u16| if (b'A' as u16..=b'Z' as u16).contains(&c) { c + 32 } else { c };
    let is = |c: u16, set: &str| set.encode_utf16().any(|s| s == c);
    let digit = |c: u16, from: u8| (from as u16..=b'9' as u16).contains(&c);
    if !(n.len() == 2 && is(lower(n[0]), "ea") && digit(n[1], b'1')) {
        return Err(bad(format!("rule \"{name}\"")));
    }
    let mut parts = Vec::new();
    for part in value.split('+') {
        let p: Vec<u16> = part.encode_utf16().collect();
        let fail = || bad(format!("rule part \"{part}\" in {name}"));
        if !(p.len() == 3 && is(lower(p[0]), "pn") && digit(p[1], b'0')) {
            return Err(fail());
        }
        let k = lower(p[2]);
        let key = if digit(k, b'0') {
            (k - b'0' as u16) as i32
        } else if (b'a' as u16..=b'z' as u16).contains(&k) {
            k as i32 - b'z' as i32 - 1
        } else {
            return Err(fail());
        };
        if (p[1] == b'0' as u16) != (key == 0) {
            return Err(fail());
        }
        parts.push(Part { from_end: lower(p[0]) == b'n' as u16, char: (p[1] - b'0' as u16) as usize, key });
    }
    Ok(Rule { exact: lower(n[0]) == b'e' as u16, length: (n[1] - b'0' as u16) as usize, parts })
}

/// `PhraseRules.codePoints`: [text] cut into its code points, a lone surrogate one of its own.
pub fn code_points(text: &[u16]) -> Vec<&[u16]> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let pair = i + 1 < text.len() && is_high(text[i]) && is_low(text[i + 1]);
        let next = if pair { i + 2 } else { i + 1 };
        out.push(&text[i..next]);
        i = next;
    }
    out
}

/// `codePointCount` of the whole of [text].
pub fn code_point_count(text: &[u16]) -> usize {
    let pairs = text.windows(2).filter(|w| is_high(w[0]) && is_low(w[1])).count();
    text.len() - pairs
}

fn is_high(c: u16) -> bool {
    (0xd800..0xdc00).contains(&c)
}

fn is_low(c: u16) -> bool {
    (0xdc00..0xe000).contains(&c)
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Keyed for Vec<u16> {
        fn length(&self) -> usize {
            self.len()
        }

        fn key(&self, at: usize) -> u16 {
            self[at]
        }
    }

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn rules(list: &[(&str, &str)]) -> PhraseRules {
        PhraseRules::new(&list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>()).unwrap()
    }

    #[test]
    fn codes_as_libime() {
        let r = rules(&[("e2", "p11+p12+p21+p22"), ("e3", "p11+p21+p31+p32"), ("a4", "p11+p21+p31+n11")]);
        let code = |c: &[u16]| -> Option<Vec<u16>> {
            match String::from_utf16_lossy(c).as_str() {
                "工" => Some(u("a")),
                "人" => Some(u("w")),
                "们" => Some(u("wun")),
                "中" => Some(u("khk")),
                _ => None,
            }
        };
        assert_eq!(r.encode(&u("工人"), &code), Some(u("aw")));
        assert_eq!(r.encode(&u("人们"), &code), Some(u("wwu")));
        assert_eq!(r.encode(&u("中工人们"), &code), Some(u("kaww")));
        assert_eq!(r.encode(&u("工"), &code), None);
        assert_eq!(r.encode(&u("工吗"), &code), None);
    }

    #[test]
    fn reads_keys_from_the_end_and_refuses_bad_rules() {
        let r = rules(&[("e2", "p1z+p2y+p00")]);
        let code = |_: &[u16]| Some(u("abc"));
        assert_eq!(r.encode(&u("甲乙"), &code), Some(u("cb")));
        let bad = |n: &str, v: &str| PhraseRules::new(&[(n.to_string(), v.to_string())]).is_err();
        assert!(bad("x2", "p11"));
        assert!(bad("e0", "p11"));
        assert!(bad("e2", "p1"));
        assert!(bad("e2", "p01"));
        assert!(bad("e2", "q11"));
        assert!(bad("e", "p11"));
        assert!(bad("e2", "p10"));
        assert!(bad("e2", "p1!"));
        assert!(!bad("E2", "P11+N1Z"));
    }

    #[test]
    fn the_first_rule_wins_and_a_key_named_from_both_ends_is_taken_once() {
        let code = |c: &[u16]| match String::from_utf16_lossy(c).as_str() {
            "你" => Some(u("wqiy")),
            "们" => Some(u("wun")),
            "人" => Some(u("w")),
            _ => None,
        };
        // (why, rules, text, code); 你们's 们 is the second character and the last
        type Row<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a str, &'a str);
        let rows: [Row; 4] = [
            ("the first rule that applies", &[("a2", "p11+n11"), ("e2", "p11+p12+p21+p22")], "你们", "ww"),
            ("keys counted from the code's end", &[("e2", "p1z+p1y+p2z+p00")], "你们", "yin"),
            ("one key named from both ends", &[("e1", "p11+p1z")], "人", "w"),
            ("one key named twice from the front", &[("e2", "p11+p21+n11")], "你们", "www"),
        ];
        let failed: Vec<String> = rows
            .iter()
            .filter_map(|(why, list, text, expected)| {
                let got = rules(list).encode(&u(text), &code);
                (got != Some(u(expected))).then(|| format!("{why}: {got:?}"))
            })
            .collect();
        assert!(failed.is_empty(), "{failed:#?}");
    }

    #[test]
    fn counts_code_points() {
        let t = u("𠜎字");
        assert_eq!(code_points(&t).len(), 2);
        assert_eq!(code_point_count(&t), 2);
        assert_eq!(code_point_count(&[0xd800, 0xd800]), 2);
    }
}
