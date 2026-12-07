//! `SkinJson.kt`: JSON read as plain data (FlorisBoard's `extension.json` and stylesheets): an object in its order, a
//! number its text. Lenient where it costs nothing (a trailing comma); none for text that is no JSON at all; held to
//! [super::yaml::MAX_DEPTH]. Read by UTF-16 units, as Kotlin's.

use crate::kt::OMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Obj(OMap<String, Json>),
    Arr(Vec<Json>),
    Str(String),
    Num(String),
    Bool(bool),
    Null,
}

impl Json {
    pub fn obj(&self) -> Option<&OMap<String, Json>> {
        match self {
            Json::Obj(m) => Some(m),
            _ => None,
        }
    }

    pub fn arr(&self) -> Option<&Vec<Json>> {
        match self {
            Json::Arr(a) => Some(a),
            _ => None,
        }
    }

    pub fn str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    /// `(map as? Map)?.get(key)`.
    pub fn get(&self, key: &str) -> Option<&Json> {
        self.obj().and_then(|m| crate::kt::oget(m, key))
    }
}

/// None where it is malformed (`null` in Kotlin, as is the JSON `null`: [Json::Null] here).
pub fn parse(text: &str) -> Option<Json> {
    let mut r = Reader { s: text.encode_utf16().collect(), p: 0 };
    let v = r.value(0)?;
    r.ws();
    (r.p >= r.s.len()).then_some(v)
}

struct Reader {
    s: Vec<u16>,
    p: usize,
}

fn unit(c: char) -> u16 {
    c as u16
}

impl Reader {
    fn peek(&self) -> Option<u16> {
        self.s.get(self.p).copied()
    }

    fn value(&mut self, depth: usize) -> Option<Json> {
        if depth > super::yaml::MAX_DEPTH {
            return None;
        }
        self.ws();
        let c = self.peek()?;
        match char::from_u32(c as u32) {
            Some('{') => self.obj(depth),
            Some('[') => self.arr(depth),
            Some('"') => self.str().map(Json::Str),
            Some('t') => self.word("true", Json::Bool(true)),
            Some('f') => self.word("false", Json::Bool(false)),
            Some('n') => self.word("null", Json::Null),
            _ => self.number(),
        }
    }

    fn obj(&mut self, depth: usize) -> Option<Json> {
        let mut out = crate::kt::OBuild::new();
        self.p += 1;
        loop {
            self.ws();
            if self.at('}') {
                return Some(Json::Obj(out.done()));
            }
            if self.peek() != Some(unit('"')) {
                return None;
            }
            let k = self.str()?;
            self.ws();
            if !self.at(':') {
                return None;
            }
            let v = self.value(depth + 1)?;
            out.put(k, v);
            self.ws();
            if self.at('}') {
                return Some(Json::Obj(out.done()));
            }
            if !self.at(',') {
                return None;
            }
        }
    }

    fn arr(&mut self, depth: usize) -> Option<Json> {
        let mut out = Vec::new();
        self.p += 1;
        loop {
            self.ws();
            if self.at(']') {
                return Some(Json::Arr(out));
            }
            out.push(self.value(depth + 1)?);
            self.ws();
            if self.at(']') {
                return Some(Json::Arr(out));
            }
            if !self.at(',') {
                return None;
            }
        }
    }

    fn str(&mut self) -> Option<String> {
        self.p += 1;
        let mut sb: Vec<u16> = Vec::new();
        while let Some(c) = self.peek() {
            self.p += 1;
            if c == unit('"') {
                return Some(String::from_utf16_lossy(&sb));
            } else if c == unit('\\') {
                sb.push(self.escape()?);
            } else {
                sb.push(c);
            }
        }
        None
    }

    fn escape(&mut self) -> Option<u16> {
        let c = self.peek()?;
        self.p += 1;
        Some(match char::from_u32(c as u32) {
            Some('n') => unit('\n'),
            Some('t') => unit('\t'),
            Some('r') => unit('\r'),
            Some('b') => 8,
            Some('f') => 12,
            Some('u') => {
                // four hex digits, no sign
                let d = self.s.get(self.p..self.p + 4)?;
                let mut code = 0u16;
                for &x in d {
                    code = code * 16 + char::from_u32(x as u32).and_then(|c| c.to_digit(16))? as u16;
                }
                self.p += 4;
                code
            }
            _ => c,
        })
    }

    fn word(&mut self, w: &str, v: Json) -> Option<Json> {
        let units: Vec<u16> = w.encode_utf16().collect();
        if !self.s[self.p..].starts_with(&units) {
            return None;
        }
        self.p += units.len();
        Some(v)
    }

    fn number(&mut self) -> Option<Json> {
        let from = self.p;
        while let Some(c) = self.peek().and_then(|c| char::from_u32(c as u32)) {
            if !(c.is_ascii_digit() || "+-.eE".contains(c)) {
                break;
            }
            self.p += 1;
        }
        let n = String::from_utf16_lossy(&self.s[from..self.p]);
        number_pattern(&n).then_some(Json::Num(n))
    }

    fn at(&mut self, c: char) -> bool {
        let yes = self.peek() == Some(unit(c));
        if yes {
            self.p += 1;
        }
        yes
    }

    fn ws(&mut self) {
        while let Some(c) = self.peek() {
            if !char::from_u32(c as u32).is_some_and(crate::kt::is_whitespace) {
                break;
            }
            self.p += 1;
        }
    }
}

// Regex("-?\\d+(\\.\\d+)?([eE][+-]?\\d+)?")
fn number_pattern(n: &str) -> bool {
    fn digits(s: &str) -> usize {
        s.bytes().take_while(u8::is_ascii_digit).count()
    }
    let s = n.strip_prefix('-').unwrap_or(n);
    let d = digits(s);
    if d == 0 {
        return false;
    }
    let mut s = &s[d..];
    if let Some(r) = s.strip_prefix('.') {
        let f = digits(r);
        if f == 0 {
            return false;
        }
        s = &r[f..];
    }
    if let Some(r) = s.strip_prefix(['e', 'E']) {
        let r = r.strip_prefix(['+', '-']).unwrap_or(r);
        let e = digits(r);
        if e == 0 {
            return false;
        }
        s = &r[e..];
    }
    s.is_empty()
}
