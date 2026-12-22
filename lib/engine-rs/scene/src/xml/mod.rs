//! Kotlin `scene.xml`: the one XML reader both platforms share, and the attribute reading the formats build on.
pub mod attributes;

pub use attributes::Attributes;

use crate::kt;
use crate::parsed::Parsed;
use std::ops::Range;

/// Kotlin `XmlElement`. Attributes keep their written order.
#[derive(Clone, Debug)]
pub struct XmlElement {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<XmlElement>,
    pub text: String,
    pub line: i32,
    pub offsets: Option<XmlOffsets>,
}

impl XmlElement {
    pub fn get(&self, attribute: &str) -> Option<&str> {
        self.attributes.iter().find(|(k, _)| k == attribute).map(|(_, v)| v.as_str())
    }

    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a XmlElement> + 'a {
        self.children.iter().filter(move |c| c.name == name)
    }

    pub fn describe(&self) -> String {
        format!("<{}> at line {}", self.name, self.line)
    }
}

/// Kotlin `XmlOffsets`, in bytes of the source (the Kotlin one's are UTF-16 units; only this crate's own edits use them).
#[derive(Clone, Debug)]
pub struct XmlOffsets {
    pub from: usize,
    pub close: usize,
    pub to: usize,
    pub values: Vec<(String, Range<usize>)>,
}

pub const MAX_CHARS: usize = 1_000_000;
pub const MAX_DEPTH: usize = 32;
/// An element's: a style may set some sixty.
pub const MAX_ATTRIBUTES: usize = 256;

/// Kotlin `Xml.allows`: XML 1.0 §2.2.
pub fn allows(c: char) -> bool {
    !(c < ' ' && c != '\t' && c != '\n' && c != '\r' || c == '\u{FFFE}' || c == '\u{FFFF}')
}

/// Kotlin `Xml.parse`.
pub fn parse(source: &str, offsets: bool) -> Parsed<XmlElement> {
    if kt::len16(source) > MAX_CHARS {
        return Parsed::failed(0, format!("the file is over {MAX_CHARS} characters"));
    }
    let mut r = Reader { s: source, i: 0, line: 1, offsets };
    crate::parsed::safely("the file could not be read", 0, || match r.document() {
        Ok(e) => Parsed::ok(e),
        Err(XmlError(line, m)) => Parsed::failed(line, m),
    })
}

struct XmlError(i32, String);

type R<T> = Result<T, XmlError>;

struct Reader<'a> {
    s: &'a str,
    i: usize,
    line: i32,
    offsets: bool,
}

const TEXT_SHOWN: usize = 20;
const MAX_REFERENCE: usize = 12;

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\n' | '\t' | '\r')
}

// names are ASCII: what Unicode calls a letter the JVM's and JS's tables may not agree on
fn is_name_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || c == ':'
}

fn is_name_char(c: char) -> bool {
    is_name_start(c) || c.is_ascii_digit() || c == '-' || c == '.'
}

impl Reader<'_> {
    fn fail<T>(&self, m: impl Into<String>) -> R<T> {
        Err(XmlError(self.line, m.into()))
    }

    fn at(&self, t: &str) -> bool {
        self.s[self.i..].starts_with(t)
    }

    fn cur(&self) -> Option<char> {
        self.s[self.i..].chars().next()
    }

    fn ends_line(&self, at: usize) -> bool {
        let b = self.s.as_bytes();
        b.get(at) == Some(&b'\n') || b.get(at) == Some(&b'\r') && b.get(at + 1) != Some(&b'\n')
    }

    /// Moves to byte [to], counting the lines passed (LF, CRLF at its LF, a CR alone).
    fn advance_to(&mut self, to: usize) {
        while self.i < to {
            if self.ends_line(self.i) {
                self.line += 1;
            }
            self.i += 1;
        }
    }

    fn advance_char(&mut self) {
        let n = self.cur().map_or(1, char::len_utf8);
        self.advance_to(self.i + n);
    }

    fn skip_space(&mut self) {
        while self.cur().is_some_and(is_space) {
            self.advance_char();
        }
    }

    fn document(&mut self) -> R<XmlElement> {
        if self.s.starts_with('\u{FEFF}') {
            self.i = '\u{FEFF}'.len_utf8();
        }
        self.skip_misc()?;
        if !self.at("<") || self.at("</") {
            return self.fail("no root element");
        }
        let root = self.element(0)?;
        self.skip_misc()?;
        if self.i < self.s.len() {
            return self.fail("text after the root element");
        }
        Ok(root)
    }

    fn skip_misc(&mut self) -> R<()> {
        loop {
            self.skip_space();
            if self.at("<!--") {
                self.comment()?;
            } else if self.at("<?") {
                self.skip_past("?>", "a processing instruction")?;
            } else if self.at("<!DOCTYPE") {
                return self.fail("a DOCTYPE is not allowed");
            } else {
                return Ok(());
            }
        }
    }

    fn comment(&mut self) -> R<()> {
        self.advance_to(self.i + 4);
        let Some(end) = self.s[self.i..].find("--").map(|e| e + self.i) else {
            return self.fail("a comment not closed");
        };
        self.advance_to(end);
        if !self.at("-->") {
            return self.fail("'--' inside a comment");
        }
        self.advance_to(self.i + 3);
        Ok(())
    }

    fn skip_past(&mut self, end: &str, what: &str) -> R<()> {
        let Some(at) = self.s[self.i..].find(end).map(|e| e + self.i) else {
            return self.fail(format!("{what} not closed"));
        };
        self.advance_to(at + end.len());
        Ok(())
    }

    fn name(&mut self) -> R<String> {
        let start = self.i;
        while self.cur().is_some_and(is_name_char) {
            self.advance_char();
        }
        if self.i == start || !self.s[start..].chars().next().is_some_and(is_name_start) {
            return self.fail("a name expected");
        }
        Ok(self.s[start..self.i].to_string())
    }

    fn element(&mut self, depth: usize) -> R<XmlElement> {
        if depth >= MAX_DEPTH {
            return self.fail(format!("elements nested over {MAX_DEPTH} deep"));
        }
        let start_line = self.line;
        let from = self.i;
        self.advance_to(self.i + 1);
        let q = self.name()?;
        // the files are in one namespace, the default one
        if q.contains(':') {
            return self.fail(format!("<{q}>: an element with a prefix (write the namespace as xmlns=)"));
        }
        let mut values = if self.offsets { Some(Vec::new()) } else { None };
        let attributes = self.attributes(&q, &mut values)?;
        let close = self.i;
        let placed = |to: usize, values: Option<Vec<(String, Range<usize>)>>| {
            values.map(|values| XmlOffsets { from, close, to, values })
        };
        if self.at("/>") {
            self.advance_to(self.i + 2);
            let o = placed(self.i, values);
            return Ok(XmlElement {
                name: q,
                attributes,
                children: Vec::new(),
                text: String::new(),
                line: start_line,
                offsets: o,
            });
        }
        if !self.at(">") {
            return self.fail(format!("'>' expected in <{q}>"));
        }
        self.advance_to(self.i + 1);
        let mut children = Vec::new();
        let mut text = String::new();
        loop {
            if self.i >= self.s.len() {
                return self.fail(format!("<{q}> not closed"));
            } else if self.at("</") {
                self.advance_to(self.i + 2);
                let closing = self.name()?;
                if closing != q {
                    return self.fail(format!("</{closing}> closes <{q}>"));
                }
                self.skip_space();
                if !self.at(">") {
                    return self.fail(format!("'>' expected in </{q}>"));
                }
                self.advance_to(self.i + 1);
                let o = placed(self.i, values);
                return Ok(XmlElement { name: q, attributes, children, text, line: start_line, offsets: o });
            } else if self.at("<!--") {
                self.comment()?;
            } else if self.at("<![CDATA[") {
                return self.fail("CDATA is not allowed");
            } else if self.at("<!") {
                return self.fail("a declaration is not allowed here");
            } else if self.at("<?") {
                self.skip_past("?>", "a processing instruction")?;
            } else if self.at("<") {
                children.push(self.element(depth + 1)?);
            } else {
                let text_line = self.line;
                let t = self.chars('<', false)?;
                // no element here holds text: a word between them is a mistake (a quote not closed, a > too many)
                if let Some(first) = t.find(|c: char| !is_space(c)) {
                    let before = t[..first].replace("\r\n", "\n");
                    let lines = before.chars().filter(|&c| c == '\n' || c == '\r').count() as i32;
                    let shown = kt::take16(kt::trim(&t), TEXT_SHOWN);
                    return Err(XmlError(text_line + lines, format!("text in <{q}>: \"{shown}\"")));
                }
                text.push_str(&t);
            }
        }
    }

    fn attributes(
        &mut self,
        element: &str,
        values: &mut Option<Vec<(String, Range<usize>)>>,
    ) -> R<Vec<(String, String)>> {
        let mut out: Vec<(String, String)> = Vec::new();
        loop {
            let spaced = self.cur().is_some_and(is_space);
            self.skip_space();
            if self.i >= self.s.len() {
                return self.fail(format!("<{element}> not closed"));
            }
            if self.at("/>") || self.at(">") {
                return Ok(out);
            }
            if !spaced {
                return self.fail("a space expected between attributes");
            }
            let name = self.name()?;
            self.skip_space();
            if !self.at("=") {
                return self.fail(format!("'=' expected after {name}"));
            }
            self.advance_to(self.i + 1);
            self.skip_space();
            let quote = self.cur();
            if quote != Some('"') && quote != Some('\'') {
                return self.fail(format!("a quoted value expected for {name}"));
            }
            let quote = quote.unwrap_or('"');
            self.advance_to(self.i + 1);
            let start = self.i;
            let value = self.chars(quote, true)?;
            if self.i >= self.s.len() {
                return self.fail(format!("the value of {name} not closed"));
            }
            if let Some(v) = values.as_mut() {
                v.retain(|(k, _)| *k != name);
                v.push((name.clone(), start..self.i));
            }
            self.advance_to(self.i + 1);
            if out.len() == MAX_ATTRIBUTES {
                return self.fail(format!("over {MAX_ATTRIBUTES} attributes"));
            }
            if out.iter().any(|(k, _)| *k == name) {
                return self.fail(format!("{name} given twice"));
            }
            out.push((name, value));
        }
    }

    fn plain_ends(c: char, end: char, attribute: bool) -> bool {
        c == end || c == '&' || attribute && matches!(c, '\t' | '\n' | '\r')
    }

    // a literal tab, LF or CR (CRLF as one) is a space, as XML 1.0 §3.3.3 normalises an attribute value; a reference stays
    fn chars(&mut self, end: char, attribute: bool) -> R<String> {
        let start = self.i;
        while let Some(c) = self.cur() {
            if Self::plain_ends(c, end, attribute) || !allows(c) {
                break;
            }
            if c == '<' {
                return self.fail("'<' in a value");
            }
            self.advance_char();
        }
        if self.cur().is_none_or(|c| c == end) {
            return Ok(self.s[start..self.i].to_string());
        }
        let mut b = String::from(&self.s[start..self.i]);
        while let Some(c) = self.cur() {
            if c == end {
                break;
            }
            match c {
                '&' => {
                    let r = self.reference()?;
                    b.push_str(&r);
                }
                '<' => return self.fail("'<' in a value"),
                _ if attribute && matches!(c, '\t' | '\n' | '\r') => {
                    b.push(' ');
                    let n = if c == '\r' && self.s.as_bytes().get(self.i + 1) == Some(&b'\n') { 2 } else { 1 };
                    self.advance_to(self.i + n);
                }
                _ => {
                    if allows(c) {
                        b.push(c);
                    }
                    self.advance_char();
                }
            }
        }
        Ok(b)
    }

    fn reference(&mut self) -> R<String> {
        // Kotlin measures the reference's length in UTF-16 units; its body is ASCII when it is one at all
        let end = self.s[self.i..].find(';').map(|e| e + self.i);
        let Some(end) = end.filter(|&e| kt::len16(&self.s[self.i..e]) <= MAX_REFERENCE) else {
            return self.fail("'&' not starting a reference");
        };
        let body = &self.s[self.i + 1..end];
        let text = if let Some(h) = body.strip_prefix("#x") {
            let v = (h.len() <= 6 && !h.is_empty() && h.bytes().all(|b| b.is_ascii_hexdigit()))
                .then(|| u32::from_str_radix(h, 16).ok())
                .flatten();
            self.code_point(v)?
        } else if let Some(d) = body.strip_prefix('#') {
            let v = (d.len() <= 7 && !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
                .then(|| d.parse::<u32>().ok())
                .flatten();
            self.code_point(v)?
        } else {
            match body {
                "lt" => "<".into(),
                "gt" => ">".into(),
                "amp" => "&".into(),
                "quot" => "\"".into(),
                "apos" => "'".into(),
                _ => return self.fail(format!("the entity &{body}; is not one of XML's five")),
            }
        };
        self.advance_to(end + 1);
        Ok(text)
    }

    fn code_point(&self, c: Option<u32>) -> R<String> {
        let bad = || XmlError(self.line, "a character reference to no character".into());
        let c = c.filter(|c| (1..=0x10FFFF).contains(c)).ok_or_else(bad)?;
        let ch = char::from_u32(c).ok_or_else(bad)?;
        if c < 0x10000 && !allows(ch) {
            return Err(bad());
        }
        Ok(ch.to_string())
    }
}

#[cfg(test)]
mod tests;
