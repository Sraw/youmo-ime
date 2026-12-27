//! Kotlin `Json`: a strict JSON reader for the app's own files (env, look themes), with the line each value starts on
//! and the same refusals and messages; read in UTF-16 units, as Kotlin counts its limits.
pub mod env_json;

use crate::kt::{OBuild, OMap, encoded};
use crate::parsed::Parsed;

pub const MAX_CHARS: usize = 1_000_000;
pub const MAX_DEPTH: usize = 32;
pub const MAX_STRING: usize = 4096;
const BOM: u16 = 0xFEFF;

/// What a string is read as: a Kotlin string may hold half a surrogate pair (`\ud800`), which a `String` cannot.
pub trait Text: Clone + Eq + std::hash::Hash {
    fn of(units: Vec<u16>) -> Self;
}

/// Half a pair becomes U+FFFD.
impl Text for String {
    fn of(units: Vec<u16>) -> Self {
        String::from_utf16_lossy(&units)
    }
}

impl Text for Vec<u16> {
    fn of(units: Vec<u16>) -> Self {
        units
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum JsonValue<S = String> {
    Object(OMap<S, JsonValue<S>>, i32),
    Array(Vec<JsonValue<S>>, i32),
    Str(S, i32),
    Number(String, i32),
    Bool(bool, i32),
    Null(i32),
}

impl<S> JsonValue<S> {
    pub fn line(&self) -> i32 {
        match self {
            JsonValue::Object(_, l)
            | JsonValue::Array(_, l)
            | JsonValue::Str(_, l)
            | JsonValue::Number(_, l)
            | JsonValue::Bool(_, l)
            | JsonValue::Null(l) => *l,
        }
    }
}

pub fn parse(source: &str) -> Parsed<JsonValue> {
    parse_units(source.encode_utf16().collect())
}

pub fn parse_units<S: Text>(s: Vec<u16>) -> Parsed<JsonValue<S>> {
    if s.len() > MAX_CHARS {
        return Parsed::failed(0, format!("the file is over {MAX_CHARS} characters"));
    }
    let mut r = Reader { s, i: 0, line: 1 };
    crate::parsed::safely("the file could not be read", 0, || match r.document() {
        Ok(v) => Parsed::ok(v),
        Err((line, message)) => Parsed::failed(line, message),
    })
}

type R<T> = Result<T, (i32, String)>;

struct Reader {
    s: Vec<u16>,
    i: usize,
    line: i32,
}

impl Reader {
    fn fail<T>(&self, message: impl Into<String>) -> R<T> {
        Err((self.line, message.into()))
    }

    fn at(&self) -> Option<u16> {
        self.s.get(self.i).copied()
    }

    fn document<S: Text>(&mut self) -> R<JsonValue<S>> {
        if self.at() == Some(BOM) {
            self.i += 1;
        }
        let v = self.value(0)?;
        self.space();
        if self.i < self.s.len() {
            return self.fail("text after the value");
        }
        Ok(v)
    }

    fn space(&mut self) {
        while let Some(c) = self.at() {
            match c {
                0x0A => self.line += 1,
                0x20 | 0x09 | 0x0D => {}
                _ => return,
            }
            self.i += 1;
        }
    }

    fn value<S: Text>(&mut self, depth: usize) -> R<JsonValue<S>> {
        self.space();
        let Some(c) = self.at() else { return self.fail("the file ends where a value was to be") };
        let at = self.line;
        Ok(match c {
            0x7B => self.obj(depth + 1, at)?,
            0x5B => self.array(depth + 1, at)?,
            0x22 => JsonValue::Str(S::of(self.string()?), at),
            0x74 => self.word("true", JsonValue::Bool(true, at))?,
            0x66 => self.word("false", JsonValue::Bool(false, at))?,
            0x6E => self.word("null", JsonValue::Null(at))?,
            _ if c == 0x2D || (0x30..=0x39).contains(&c) => JsonValue::Number(self.number()?, at),
            _ => return self.fail(format!("'{}' where a value was to be", encoded(&[c]))),
        })
    }

    fn deeper(&self, depth: usize) -> R<()> {
        if depth > MAX_DEPTH {
            return self.fail(format!("nested over {MAX_DEPTH} deep"));
        }
        Ok(())
    }

    fn obj<S: Text>(&mut self, depth: usize, at: i32) -> R<JsonValue<S>> {
        self.deeper(depth)?;
        self.i += 1;
        let mut members: OBuild<S, JsonValue<S>> = OBuild::new();
        self.space();
        if self.at() == Some(0x7D) {
            self.i += 1;
            return Ok(JsonValue::Object(members.done(), at));
        }
        loop {
            self.space();
            if self.at() != Some(0x22) {
                return self.fail("a name in quotes was to be here");
            }
            let name = self.string()?;
            self.space();
            self.expect(':')?;
            let key = S::of(name.clone());
            if members.get(&key).is_some() {
                return self.fail(format!("\"{}\" given twice", encoded(&name)));
            }
            let v = self.value(depth)?;
            members.put_new(key, v);
            self.space();
            match self.at() {
                Some(0x2C) => self.i += 1,
                Some(0x7D) => {
                    self.i += 1;
                    return Ok(JsonValue::Object(members.done(), at));
                }
                _ => return self.fail("',' or '}' was to be here"),
            }
        }
    }

    fn array<S: Text>(&mut self, depth: usize, at: i32) -> R<JsonValue<S>> {
        self.deeper(depth)?;
        self.i += 1;
        let mut items = Vec::new();
        self.space();
        if self.at() == Some(0x5D) {
            self.i += 1;
            return Ok(JsonValue::Array(items, at));
        }
        loop {
            items.push(self.value(depth)?);
            self.space();
            match self.at() {
                Some(0x2C) => self.i += 1,
                Some(0x5D) => {
                    self.i += 1;
                    return Ok(JsonValue::Array(items, at));
                }
                _ => return self.fail("',' or ']' was to be here"),
            }
        }
    }

    fn expect(&mut self, c: char) -> R<()> {
        if self.at() != Some(c as u16) {
            return self.fail(format!("'{c}' was to be here"));
        }
        self.i += 1;
        Ok(())
    }

    fn word<S>(&mut self, w: &str, v: JsonValue<S>) -> R<JsonValue<S>> {
        let units: Vec<u16> = w.encode_utf16().collect();
        if !self.s[self.i..].starts_with(&units) {
            return self.fail("not a value");
        }
        self.i += units.len();
        Ok(v)
    }

    /// Kotlin's NUMBER regex `-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?`, matched at i.
    fn number(&mut self) -> R<String> {
        let s = &self.s;
        let digit = |j: usize| s.get(j).is_some_and(|c| (0x30..=0x39).contains(c));
        let mut j = self.i;
        if s.get(j) == Some(&0x2D) {
            j += 1;
        }
        if s.get(j) == Some(&0x30) {
            j += 1;
        } else if digit(j) {
            while digit(j) {
                j += 1;
            }
        } else {
            return self.fail("not a number");
        }
        if s.get(j) == Some(&0x2E) && digit(j + 1) {
            j += 1;
            while digit(j) {
                j += 1;
            }
        }
        if matches!(s.get(j), Some(0x65 | 0x45)) {
            let mut k = j + 1;
            if matches!(s.get(k), Some(0x2B | 0x2D)) {
                k += 1;
            }
            if digit(k) {
                while digit(k) {
                    k += 1;
                }
                j = k;
            }
        }
        let text = String::from_utf16_lossy(&s[self.i..j]);
        self.i = j;
        Ok(text)
    }

    fn string(&mut self) -> R<Vec<u16>> {
        self.i += 1;
        let mut b: Vec<u16> = Vec::new();
        loop {
            let Some(c) = self.at() else { return self.fail("the file ends in a string") };
            if b.len() > MAX_STRING {
                return self.fail(format!("a string over {MAX_STRING} characters"));
            }
            match c {
                0x22 => {
                    self.i += 1;
                    return Ok(b);
                }
                0x5C => b.push(self.escape()?),
                _ => {
                    if c < 0x20 {
                        return self.fail("a control character in a string");
                    }
                    b.push(c);
                    self.i += 1;
                }
            }
        }
    }

    fn escape(&mut self) -> R<u16> {
        if self.i + 1 >= self.s.len() {
            return self.fail("the file ends in a string");
        }
        let c = self.s[self.i + 1];
        self.i += 2;
        Ok(match c {
            0x22 | 0x5C | 0x2F => c,
            0x62 => 0x08,
            0x66 => 0x0C,
            0x6E => 0x0A,
            0x72 => 0x0D,
            0x74 => 0x09,
            0x75 => {
                let end = (self.i + 4).min(self.s.len());
                let hex = String::from_utf16_lossy(&self.s[self.i..end]);
                if hex.chars().count() != 4 || !hex.chars().all(|h| h.is_ascii_hexdigit()) {
                    return self.fail("\\u needs four hex digits");
                }
                self.i += 4;
                u16::from_str_radix(&hex, 16).unwrap_or(0)
            }
            _ => return self.fail(format!("\\{} is no escape", encoded(&[c]))),
        })
    }
}
