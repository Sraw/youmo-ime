// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Just enough JSON for a safetensors header. An error names its place in bytes; a string is UTF-16 units, as a `\u`
//! escape may leave a lone surrogate.

use crate::text::{Text, lossy};
use std::collections::HashMap;

pub const MAX_DEPTH: usize = 16;
/// An 8192-token vocabulary's header has some 9000.
pub const MAX_VALUES: usize = 1 << 18;

/// A parsed value: numbers are doubles, an object's later key wins.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    String(Text),
    Array(Vec<Value>),
    Object(HashMap<String, Value>),
}

impl Value {
    pub fn as_object(&self) -> Option<&HashMap<String, Value>> {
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

/// The value [text] is, or where it is none and why.
pub fn parse(text: &str) -> Result<Value, String> {
    let mut p = Parser { text, at: 0, values: 0 };
    let v = p.value(0)?;
    p.skip_space();
    if p.at != text.len() {
        return Err(p.fail("trailing text"));
    }
    Ok(v)
}

struct Parser<'t> {
    text: &'t str,
    at: usize,
    values: usize,
}

impl Parser<'_> {
    fn fail(&self, what: &str) -> String {
        format!("JSON at {}: {what}", self.at)
    }

    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(|c| b" \t\r\n".contains(&c)) {
            self.at += 1;
        }
    }

    fn expect(&mut self, c: u8) -> Result<(), String> {
        self.skip_space();
        if self.peek() != Some(c) {
            return Err(self.fail(&format!("expected {}", char::from(c))));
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
            b'{' => self.object(depth),
            b'[' => self.array(depth),
            b'"' => self.string().map(Value::String),
            b't' => self.word("true", Value::Bool(true)),
            b'f' => self.word("false", Value::Bool(false)),
            b'n' => self.word("null", Value::Null),
            _ => self.number(),
        }
    }

    fn word(&mut self, w: &str, v: Value) -> Result<Value, String> {
        if !self.text[self.at..].starts_with(w) {
            return Err(self.fail(&format!("expected {w}")));
        }
        self.at += w.len();
        Ok(v)
    }

    fn object(&mut self, depth: usize) -> Result<Value, String> {
        self.at += 1;
        let mut map = HashMap::new();
        self.skip_space();
        if self.peek() == Some(b'}') {
            self.at += 1;
            return Ok(Value::Object(map));
        }
        loop {
            self.skip_space();
            if self.peek() != Some(b'"') {
                return Err(self.fail("expected a key"));
            }
            let key = lossy(&self.string()?);
            self.expect(b':')?;
            let v = self.value(depth + 1)?;
            map.insert(key, v);
            self.skip_space();
            let Some(c) = self.peek() else { return Err(self.fail("unexpected end")) };
            self.at += 1;
            if c == b'}' {
                return Ok(Value::Object(map));
            }
            if c != b',' {
                return Err(self.fail("expected , or }"));
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<Value, String> {
        self.at += 1;
        let mut list = Vec::new();
        self.skip_space();
        if self.peek() == Some(b']') {
            self.at += 1;
            return Ok(Value::Array(list));
        }
        loop {
            list.push(self.value(depth + 1)?);
            self.skip_space();
            let Some(c) = self.peek() else { return Err(self.fail("unexpected end")) };
            self.at += 1;
            if c == b']' {
                return Ok(Value::Array(list));
            }
            if c != b',' {
                return Err(self.fail("expected , or ]"));
            }
        }
    }

    fn string(&mut self) -> Result<Text, String> {
        self.at += 1;
        let mut out = Vec::new();
        loop {
            let rest = &self.text[self.at..];
            let Some(plain) = rest.find(['"', '\\']) else {
                self.at = self.text.len();
                return Err(self.fail("unterminated string"));
            };
            out.extend(rest[..plain].encode_utf16());
            self.at += plain + 1;
            if rest.as_bytes()[plain] == b'"' {
                return Ok(out);
            }
            out.push(self.escape()?);
        }
    }

    fn escape(&mut self) -> Result<u16, String> {
        let Some(c) = self.text[self.at..].chars().next() else { return Err(self.fail("unterminated escape")) };
        self.at += c.len_utf8();
        Ok(match c {
            '"' | '\\' | '/' => c as u16,
            'b' => 0x08,
            'f' => 0x0c,
            'n' => 0x0a,
            'r' => 0x0d,
            't' => 0x09,
            // a surrogate pair arrives as two escapes, each one unit here
            'u' => {
                let Some(hex) = self.text.as_bytes().get(self.at..self.at + 4) else {
                    return Err(self.fail("short \\u escape"));
                };
                if !hex.iter().all(u8::is_ascii_hexdigit) {
                    return Err(self.fail("bad \\u escape"));
                }
                self.at += 4;
                hex.iter().fold(0, |v, &h| v << 4 | char::from(h).to_digit(16).unwrap_or(0) as u16)
            }
            _ => return Err(self.fail(&format!("bad escape \\{c}"))),
        })
    }

    fn number(&mut self) -> Result<Value, String> {
        let start = self.at;
        while self.peek().is_some_and(|c| b"+-0123456789.eE".contains(&c)) {
            self.at += 1;
        }
        self.text[start..self.at].parse().map(Value::Number).map_err(|_| self.fail("bad value"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_what_a_header_holds() {
        let v = parse(r#" {"a": [1, 2.5e1, -3], "b": {"c": null, "d": true}, "e": "x\u00e9字\ud800\n", "a": false} "#)
            .unwrap();
        let m = v.as_object().unwrap();
        assert_eq!(m.len(), 3);
        assert_eq!(m["a"], Value::Bool(false));
        assert_eq!(m["e"], Value::String(vec![0x78, 0xe9, '字' as u16, 0xd800, 0x0a]));
        assert_eq!(parse("[]").unwrap(), Value::Array(vec![]));
    }

    #[test]
    fn says_where_it_failed() {
        assert_eq!(parse("{\"a\" 1}").unwrap_err(), "JSON at 5: expected :");
        assert_eq!(parse("[1,2").unwrap_err(), "JSON at 4: unexpected end");
        assert_eq!(parse("[1 2]").unwrap_err(), "JSON at 4: expected , or ]");
        assert_eq!(parse("\"\\x\"").unwrap_err(), "JSON at 3: bad escape \\x");
        assert_eq!(parse("\"\\u12g4\"").unwrap_err(), "JSON at 3: bad \\u escape");
        assert_eq!(parse("\"字\\é\"").unwrap_err(), "JSON at 7: bad escape \\é");
        assert_eq!(parse("1 2").unwrap_err(), "JSON at 2: trailing text");
        assert_eq!(parse("x").unwrap_err(), "JSON at 0: bad value");
        assert_eq!(parse("tru").unwrap_err(), "JSON at 0: expected true");
        assert_eq!(parse(&"[".repeat(17)).unwrap_err(), "JSON at 17: nested too deep");
    }
}
