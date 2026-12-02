// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `Json.kt`: just enough JSON for a safetensors header, over UTF-16 units as the Kotlin parser reads a `String`,
//! so a `\u` escape may leave a lone surrogate and an error names the same place.

use crate::text::{Text, lossy};
use std::collections::HashMap;

pub const MAX_DEPTH: usize = 16;
/// An 8192-token vocabulary's header has some 9000.
pub const MAX_VALUES: usize = 1 << 18;

/// A parsed value: numbers are doubles, an object's later key wins, as in a `LinkedHashMap`.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    String(Text),
    Array(Vec<Value>),
    Object(HashMap<Text, Value>),
}

impl Value {
    pub fn as_object(&self) -> Option<&HashMap<Text, Value>> {
        if let Value::Object(m) = self { Some(m) } else { None }
    }

    pub fn as_array(&self) -> Option<&[Value]> {
        if let Value::Array(a) = self { Some(a) } else { None }
    }

    pub fn as_string(&self) -> Option<&Text> {
        if let Value::String(s) = self { Some(s) } else { None }
    }

    pub fn as_number(&self) -> Option<f64> {
        if let Value::Number(d) = self { Some(*d) } else { None }
    }
}

/// `Json.parse`: the message of the Kotlin parser's `IllegalArgumentException` on anything else.
pub fn parse(text: &[u16]) -> Result<Value, String> {
    let mut p = Parser { text, at: 0, values: 0 };
    let v = p.value(0)?;
    p.skip_space();
    if p.at != text.len() {
        return Err(p.fail("trailing text"));
    }
    Ok(v)
}

struct Parser<'t> {
    text: &'t [u16],
    at: usize,
    values: usize,
}

fn is(c: u16, set: &str) -> bool {
    c < 0x80 && set.as_bytes().contains(&(c as u8))
}

impl Parser<'_> {
    fn fail(&self, what: &str) -> String {
        format!("JSON at {}: {what}", self.at)
    }

    fn peek(&self) -> Option<u16> {
        self.text.get(self.at).copied()
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(|c| is(c, " \t\r\n")) {
            self.at += 1;
        }
    }

    fn expect(&mut self, c: char) -> Result<(), String> {
        self.skip_space();
        if self.peek() != Some(c as u16) {
            return Err(self.fail(&format!("expected {c}")));
        }
        self.at += 1;
        Ok(())
    }

    fn value(&mut self, depth: usize) -> Result<Value, String> {
        if depth > MAX_DEPTH {
            return Err(self.fail("nested too deep"));
        }
        self.values += 1;
        if self.values > MAX_VALUES {
            return Err(self.fail("too many values"));
        }
        self.skip_space();
        let Some(c) = self.peek() else { return Err(self.fail("unexpected end")) };
        match c {
            0x7b => self.object(depth),
            0x5b => self.array(depth),
            0x22 => self.string().map(Value::String),
            0x74 => self.word("true", Value::Bool(true)),
            0x66 => self.word("false", Value::Bool(false)),
            0x6e => self.word("null", Value::Null),
            _ => self.number(),
        }
    }

    fn word(&mut self, w: &str, v: Value) -> Result<Value, String> {
        let units: Vec<u16> = w.encode_utf16().collect();
        if !self.text[self.at..].starts_with(&units) {
            return Err(self.fail(&format!("expected {w}")));
        }
        self.at += units.len();
        Ok(v)
    }

    fn object(&mut self, depth: usize) -> Result<Value, String> {
        self.at += 1;
        let mut map = HashMap::new();
        self.skip_space();
        if self.peek() == Some(0x7d) {
            self.at += 1;
            return Ok(Value::Object(map));
        }
        loop {
            self.skip_space();
            if self.peek() != Some(0x22) {
                return Err(self.fail("expected a key"));
            }
            let key = self.string()?;
            self.expect(':')?;
            let v = self.value(depth + 1)?;
            map.insert(key, v);
            self.skip_space();
            let Some(c) = self.peek() else { return Err(self.fail("unexpected end")) };
            self.at += 1;
            if c == 0x7d {
                return Ok(Value::Object(map));
            }
            if c != 0x2c {
                return Err(self.fail("expected , or }"));
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<Value, String> {
        self.at += 1;
        let mut list = Vec::new();
        self.skip_space();
        if self.peek() == Some(0x5d) {
            self.at += 1;
            return Ok(Value::Array(list));
        }
        loop {
            list.push(self.value(depth + 1)?);
            self.skip_space();
            let Some(c) = self.peek() else { return Err(self.fail("unexpected end")) };
            self.at += 1;
            if c == 0x5d {
                return Ok(Value::Array(list));
            }
            if c != 0x2c {
                return Err(self.fail("expected , or ]"));
            }
        }
    }

    fn string(&mut self) -> Result<Text, String> {
        self.at += 1;
        let mut out = Vec::new();
        loop {
            let Some(c) = self.peek() else { return Err(self.fail("unterminated string")) };
            self.at += 1;
            match c {
                0x22 => return Ok(out),
                0x5c => out.push(self.escape()?),
                _ => out.push(c),
            }
        }
    }

    fn escape(&mut self) -> Result<u16, String> {
        let Some(c) = self.peek() else { return Err(self.fail("unterminated escape")) };
        self.at += 1;
        Ok(match c {
            0x22 | 0x5c | 0x2f => c,
            0x62 => 0x08,
            0x66 => 0x0c,
            0x6e => 0x0a,
            0x72 => 0x0d,
            0x74 => 0x09,
            // a surrogate pair arrives as two escapes, each one unit here
            0x75 => {
                if self.at + 4 > self.text.len() {
                    return Err(self.fail("short \\u escape"));
                }
                let hex = &self.text[self.at..self.at + 4];
                if !hex.iter().all(|&h| is(h, "0123456789abcdefABCDEF")) {
                    return Err(self.fail("bad \\u escape"));
                }
                self.at += 4;
                hex.iter().fold(0u16, |v, &h| v << 4 | (h as u8 as char).to_digit(16).unwrap_or(0) as u16)
            }
            _ => return Err(self.fail(&format!("bad escape \\{}", lossy(&[c])))),
        })
    }

    fn number(&mut self) -> Result<Value, String> {
        let start = self.at;
        while self.peek().is_some_and(|c| is(c, "+-0123456789.eE")) {
            self.at += 1;
        }
        // the units are ASCII; Rust's grammar over them is Java's float literal's without a suffix
        let s: String = self.text[start..self.at].iter().map(|&c| c as u8 as char).collect();
        match s.parse::<f64>() {
            Ok(d) => Ok(Value::Number(d)),
            Err(_) => Err(self.fail("bad value")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::u16s;

    fn p(s: &str) -> Result<Value, String> {
        parse(&u16s(s))
    }

    #[test]
    fn parses_what_a_header_holds() {
        let v =
            p(r#" {"a": [1, 2.5e1, -3], "b": {"c": null, "d": true}, "e": "x\u00e9\ud800\n", "a": false} "#).unwrap();
        let m = v.as_object().unwrap();
        assert_eq!(m.len(), 3);
        assert_eq!(m[&u16s("a")], Value::Bool(false));
        assert_eq!(m[&u16s("e")], Value::String(vec![0x78, 0xe9, 0xd800, 0x0a]));
        assert_eq!(p("[]").unwrap(), Value::Array(vec![]));
    }

    #[test]
    fn says_where_it_failed() {
        assert_eq!(p("{\"a\" 1}").unwrap_err(), "JSON at 5: expected :");
        assert_eq!(p("[1,2").unwrap_err(), "JSON at 4: unexpected end");
        assert_eq!(p("[1 2]").unwrap_err(), "JSON at 4: expected , or ]");
        assert_eq!(p("\"\\x\"").unwrap_err(), "JSON at 3: bad escape \\x");
        assert_eq!(p("\"\\u12g4\"").unwrap_err(), "JSON at 3: bad \\u escape");
        assert_eq!(p("1 2").unwrap_err(), "JSON at 2: trailing text");
        assert_eq!(p("x").unwrap_err(), "JSON at 0: bad value");
        assert_eq!(p("tru").unwrap_err(), "JSON at 0: expected true");
        assert_eq!(p(&"[".repeat(17)).unwrap_err(), "JSON at 17: nested too deep");
    }
}
