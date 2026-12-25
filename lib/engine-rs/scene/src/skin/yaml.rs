//! `SkinYaml.kt`: the part of YAML that Trime's themes are written in, read as plain data: block mappings and sequences
//! by indentation, flow `{…}` and `[…]` (over lines too), quoted and plain scalars, `|` and `>` blocks, comments,
//! anchors and aliases, `<<` merges. Every scalar is a string; `~` and `null` none. Lenient: a line it cannot place is
//! skipped, never an error; held to [MAX_DEPTH], aliases' values too. An alias is the anchored value itself (an `Rc`), never a copy; a `<<`
//! merge does copy its keys, so a document's merges are held to [MAX_MERGED] keys in all.

use crate::kt::{OBuild, OMap, is_whitespace, oget, trim};
use std::collections::HashMap;
use std::rc::Rc;

pub const MAX_DEPTH: usize = 64;

/// The keys a document's `<<` merges copy in all; a real Trime theme merges some hundreds.
pub const MAX_MERGED: i32 = 100_000;

/// A value; none is YAML's null.
pub type Y = Option<Rc<Node>>;

#[derive(Debug, PartialEq)]
pub enum Node {
    Map(OMap<String, Y>),
    List(Vec<Y>),
    Str(String),
}

pub fn map(y: &Y) -> Option<&OMap<String, Y>> {
    match y.as_deref() {
        Some(Node::Map(m)) => Some(m),
        _ => None,
    }
}

pub fn list(y: &Y) -> Option<&Vec<Y>> {
    match y.as_deref() {
        Some(Node::List(l)) => Some(l),
        _ => None,
    }
}

pub fn string(y: &Y) -> Option<&str> {
    match y.as_deref() {
        Some(Node::Str(s)) => Some(s),
        _ => None,
    }
}

/// `(y as? Map)?.get(key)`, none where either is none.
pub fn get<'a>(y: &'a Y, key: &str) -> Option<&'a Y> {
    map(y).and_then(|m| oget(m, key))
}

fn node(n: Node) -> Y {
    Some(Rc::new(n))
}

pub fn parse(text: &str) -> Y {
    Parser::new(text).document()
}

struct Line {
    indent: usize,
    text: String,
    raw: String,
}

fn trim_end(s: &str) -> &str {
    s.trim_end_matches(is_whitespace)
}

// the keys a document's merges have looked at, held to MAX_MERGED: one merged again and again copies none, yet costs all
struct Merges {
    left: i32,
}

impl Merges {
    // [v]'s mappings' keys [into] lacks, copied in while the budget lasts
    fn merge(&mut self, into: &mut OBuild<String, Y>, v: &Y) {
        let maps: Vec<&Y> = match list(v) {
            Some(l) => l.iter().collect(),
            None => vec![v],
        };
        for m in maps {
            let Some(m) = map(m) else { continue };
            for (k, x) in m {
                if self.left <= 0 {
                    return;
                }
                self.left -= 1;
                if into.get(k).is_none() {
                    into.put(k.clone(), x.clone());
                }
            }
        }
    }
}

// the values anchored, each with its levels, so an alias is held to MAX_DEPTH as what is written out in its place would be:
// `k: &a [*a]` over and over is one level deeper a line, and dropping or walking a deep enough tree overflows the stack
#[derive(Default)]
struct Anchors {
    values: HashMap<String, (Y, usize)>,
    // the deepest level of the value being read, since the last [begin]
    deepest: usize,
}

impl Anchors {
    fn reach(&mut self, depth: usize) {
        self.deepest = self.deepest.max(depth);
    }

    // the value [name] stands for, at [depth]; none where it would go past MAX_DEPTH there
    fn alias(&mut self, name: &str, depth: usize) -> Y {
        let (v, levels) = self.values.get(name)?;
        if depth + levels > MAX_DEPTH {
            return None;
        }
        self.deepest = self.deepest.max(depth + levels);
        v.clone()
    }

    // a value at [depth] to be read, whose levels [end] takes; what was deepest above it
    fn begin(&mut self, depth: usize) -> usize {
        std::mem::replace(&mut self.deepest, depth)
    }

    fn end(&mut self, names: Vec<String>, v: &Y, depth: usize, above: usize) {
        for name in names {
            self.values.insert(name, (v.clone(), self.deepest - depth));
        }
        self.reach(above);
    }
}

struct Parser {
    lines: Vec<Line>,
    i: usize,
    anchors: Anchors,
    merges: Merges,
}

impl Parser {
    fn new(text: &str) -> Parser {
        let mut lines = Vec::new();
        for raw in super::text::lines(text) {
            let no_tabs = raw.replace('\t', " ");
            let indent = no_tabs.len() - no_tabs.trim_start_matches(' ').len();
            let content = trim_end(strip_comment(&no_tabs[indent..])).to_string();
            let document =
                indent == 0 && (content.starts_with("---") || content.starts_with("...") || content.starts_with('%'));
            if !content.is_empty() && !document {
                lines.push(Line { indent, text: content, raw: no_tabs });
            }
        }
        Parser { lines, i: 0, anchors: Anchors::default(), merges: Merges { left: MAX_MERGED } }
    }

    fn document(&mut self) -> Y {
        if self.lines.is_empty() { None } else { self.node(0, 0) }
    }

    fn node(&mut self, min: usize, depth: usize) -> Y {
        if self.i >= self.lines.len() || self.lines[self.i].indent < min {
            return None;
        }
        let (indent, text) = (self.lines[self.i].indent, self.lines[self.i].text.clone());
        if depth > MAX_DEPTH {
            self.skip(indent);
            return None;
        }
        self.anchors.reach(depth);
        if seq(&text) {
            self.sequence(indent, depth)
        } else if key(&text).is_some() {
            self.mapping(indent, depth)
        } else {
            self.i += 1;
            self.value(&text, indent, depth)
        }
    }

    // the lines at [indent] and under: a block too deep to read
    fn skip(&mut self, indent: usize) {
        self.i += 1;
        while self.i < self.lines.len() && self.lines[self.i].indent > indent {
            self.i += 1;
        }
    }

    fn sequence(&mut self, ind: usize, depth: usize) -> Y {
        let mut out = Vec::new();
        while let Some(l) = self.at(ind) {
            if !seq(&self.lines[l].text) {
                break;
            }
            let text = self.lines[l].text.clone();
            let rest = text[1..].trim_start_matches(is_whitespace);
            if rest.is_empty() {
                self.i += 1;
                out.push(self.node(ind + 1, depth + 1));
            } else {
                // the item's own text read as if it began its line: `- a: 1` then `  b: 2` is one mapping
                let at = ind + crate::kt::len16(&text) - crate::kt::len16(rest);
                let raw = std::mem::take(&mut self.lines[self.i].raw);
                self.lines[self.i] = Line { indent: at, text: rest.to_string(), raw };
                out.push(self.node(at, depth + 1));
            }
        }
        node(Node::List(out))
    }

    fn mapping(&mut self, ind: usize, depth: usize) -> Y {
        let mut out = OBuild::new();
        while let Some(l) = self.at(ind) {
            if seq(&self.lines[l].text) {
                break;
            }
            let text = self.lines[l].text.clone();
            self.i += 1;
            if let Some((k, rest)) = key(&text) {
                let v = if rest.is_empty() { self.child(ind, depth) } else { self.value(&rest, ind, depth) };
                if k == "<<" {
                    self.merges.merge(&mut out, &v);
                } else {
                    out.put(k, v);
                }
            }
        }
        node(Node::Map(out.done()))
    }

    // the next line at [ind], those deeper before it stepped over
    fn at(&mut self, ind: usize) -> Option<usize> {
        while self.i < self.lines.len() && self.lines[self.i].indent > ind {
            self.i += 1;
        }
        (self.i < self.lines.len() && self.lines[self.i].indent == ind).then_some(self.i)
    }

    // a key's value on the lines under it: deeper, or a sequence at the key's own indent
    fn child(&mut self, ind: usize, depth: usize) -> Y {
        let next = self.lines.get(self.i)?;
        if next.indent > ind {
            let n = next.indent;
            self.node(n, depth + 1)
        } else if next.indent == ind && seq(&next.text) {
            self.sequence(ind, depth + 1)
        } else {
            None
        }
    }

    fn value(&mut self, text: &str, ind: usize, depth: usize) -> Y {
        // the anchors (`&a`) and tags (`!t`) before it, stepped over in a loop
        let mut p = 0;
        let b = text.as_bytes();
        let mut names = Vec::new();
        loop {
            while p < b.len() && b[p] == b' ' {
                p += 1;
            }
            if p >= b.len() || (b[p] != b'&' && b[p] != b'!') {
                break;
            }
            let end = text[p..].find(' ').map_or(text.len(), |e| p + e);
            if b[p] == b'&' {
                names.push(text[p + 1..end].to_string());
            }
            p = end;
        }
        let above = self.anchors.begin(depth);
        let t = trim(&text[p..]);
        let v = if t.is_empty() && p > 0 {
            self.child(ind, depth)
        } else if let Some(name) = t.strip_prefix('*') {
            self.anchors.alias(trim(name), depth)
        } else if block(t) {
            node(Node::Str(self.block(ind, t.starts_with('>'))))
        } else if t.starts_with('{') || t.starts_with('[') {
            let s = self.flow_text(t);
            let mut f = Flow { s: &s, p: 0, anchors: &mut self.anchors, merges: &mut self.merges };
            f.value(depth)
        } else {
            scalar(t)
        };
        self.anchors.end(names, &v, depth, above);
        v
    }

    // a `|` or `>` block: the deeper lines' text, as they stand under the first one
    fn block(&mut self, ind: usize, folded: bool) -> String {
        let mut parts = Vec::new();
        let mut cut: Option<usize> = None;
        while self.i < self.lines.len() && self.lines[self.i].indent > ind {
            let raw = &self.lines[self.i].raw;
            self.i += 1;
            let c = *cut.get_or_insert(raw.len() - raw.trim_start_matches(' ').len());
            parts.push(trim_end(drop16(raw, c)).to_string());
        }
        parts.join(if folded { " " } else { "\n" })
    }

    // a flow collection over as many lines as its brackets take (within MAX_FLOW_LINES)
    fn flow_text(&mut self, first: &str) -> String {
        let mut sb = first.to_string();
        let mut n = 0;
        while !balanced(&sb) && self.i < self.lines.len() && {
            n += 1;
            n - 1 < MAX_FLOW_LINES
        } {
            sb.push(' ');
            sb.push_str(&self.lines[self.i].text);
            self.i += 1;
        }
        sb
    }
}

// Kotlin's `drop(n)`: past the first n UTF-16 units
fn drop16(s: &str, n: usize) -> &str {
    let mut units = 0;
    for (i, c) in s.char_indices() {
        if units >= n {
            return &s[i..];
        }
        units += c.len_utf16();
    }
    ""
}

fn seq(t: &str) -> bool {
    t == "-" || t.starts_with("- ")
}

// Regex("[|>][-+0-9]*") matched whole
fn block(t: &str) -> bool {
    let mut c = t.chars();
    matches!(c.next(), Some('|' | '>')) && c.all(|x| x == '-' || x == '+' || x.is_ascii_digit())
}

fn balanced(s: &str) -> bool {
    let mut open = 0i64;
    let mut quote = ' ';
    let mut escaped = false;
    let mut prev = None;
    for c in s.chars() {
        if escaped {
            escaped = false;
        } else if quote == '"' && c == '\\' {
            escaped = true;
        } else if quote != ' ' {
            if c == quote {
                quote = ' ';
            }
        } else if (c == '"' || c == '\'') && prev.is_none_or(opens_quote) {
            quote = c;
        } else if c == '{' || c == '[' {
            open += 1;
        } else if c == '}' || c == ']' {
            open -= 1;
        }
        prev = Some(c);
    }
    open <= 0
}

// what stands before a quote that opens a value; elsewhere it is a character (`don't`)
fn opens_quote(before: char) -> bool {
    " :{[,".contains(before)
}

// a flow collection: {a: b, c: [d, e]}
struct Flow<'s, 'p> {
    s: &'s str,
    p: usize,
    anchors: &'p mut Anchors,
    merges: &'p mut Merges,
}

const FLOW_ENDS: &str = ",}]";

impl Flow<'_, '_> {
    fn c(&self) -> char {
        self.s[self.p..].chars().next().unwrap_or('\0')
    }

    fn step(&mut self) {
        self.p += self.c().len_utf8();
    }

    fn more(&self) -> bool {
        self.p < self.s.len()
    }

    fn value(&mut self, depth: usize) -> Y {
        self.ws();
        if !self.more() {
            return None;
        }
        if depth > MAX_DEPTH {
            self.p = self.s.len();
            return None;
        }
        self.anchors.reach(depth);
        match self.c() {
            '{' => self.map(depth),
            '[' => self.list(depth),
            '"' | '\'' => node(Node::Str(self.quoted())),
            '*' => {
                self.p += 1;
                let name = self.plain(false);
                self.anchors.alias(&name, depth)
            }
            '&' => {
                // a run of anchors taken in a loop, as a block value's are
                let mut names = Vec::new();
                while self.more() && self.c() == '&' {
                    self.p += 1;
                    let from = self.p;
                    while self.more() && self.c() != ' ' && !FLOW_ENDS.contains(self.c()) {
                        self.step();
                    }
                    names.push(self.s[from..self.p].to_string());
                    self.ws();
                }
                let above = self.anchors.begin(depth);
                let v = self.value(depth);
                self.anchors.end(names, &v, depth, above);
                v
            }
            _ => typed(&self.plain(false)),
        }
    }

    fn map(&mut self, depth: usize) -> Y {
        let mut out = OBuild::new();
        self.p += 1;
        loop {
            self.ws();
            if !self.more() {
                return node(Node::Map(out.done()));
            }
            match self.c() {
                '}' => {
                    self.p += 1;
                    return node(Node::Map(out.done()));
                }
                ',' => {
                    self.p += 1;
                    continue;
                }
                _ => {}
            }
            let at = self.p;
            let k = if matches!(self.c(), '"' | '\'') { self.quoted() } else { self.plain(true) };
            self.ws();
            let v = if self.more() && self.c() == ':' {
                self.p += 1;
                self.ws();
                if self.more() && matches!(self.c(), ',' | '}') { None } else { self.value(depth + 1) }
            } else {
                None
            };
            if k == "<<" {
                self.merges.merge(&mut out, &v);
            } else {
                out.put(k, v);
            }
            // a stray ']' where a key was to be: stepped over, never read again
            if self.p == at {
                self.step();
            }
        }
    }

    fn list(&mut self, depth: usize) -> Y {
        let mut out = Vec::new();
        self.p += 1;
        loop {
            self.ws();
            if !self.more() {
                return node(Node::List(out));
            }
            match self.c() {
                ']' => {
                    self.p += 1;
                    return node(Node::List(out));
                }
                // a stray '}' in a list: stepped over
                ',' | '}' => self.p += 1,
                _ => {
                    let at = self.p;
                    let v = self.value(depth + 1);
                    out.push(v);
                    if self.p == at {
                        self.step();
                    }
                }
            }
        }
    }

    fn quoted(&mut self) -> String {
        let q = self.c();
        self.step();
        let mut sb = String::new();
        while self.more() {
            let c = self.c();
            self.step();
            if q == '\'' && c == '\'' && self.more() && self.c() == '\'' {
                sb.push('\'');
                self.step();
            } else if c == q {
                return sb;
            } else if q == '"' && c == '\\' && self.more() {
                let e = self.c();
                self.step();
                sb.push(escape(e));
            } else {
                sb.push(c);
            }
        }
        sb
    }

    fn plain(&mut self, key: bool) -> String {
        let from = self.p;
        while self.more() && !self.ends(key) {
            self.step();
        }
        trim(&self.s[from..self.p]).to_string()
    }

    // a plain scalar's end: a flow's comma or bracket, or a key's colon (one a space or the flow's end follows)
    fn ends(&self, key: bool) -> bool {
        let c = self.c();
        if FLOW_ENDS.contains(c) {
            return true;
        }
        key && c == ':' && self.s[self.p + 1..].chars().next().is_none_or(|n| " ,}".contains(n))
    }

    fn ws(&mut self) {
        while self.more() && self.c() == ' ' {
            self.p += 1;
        }
    }
}

// `"…"`, `'…'` or a plain scalar
fn scalar(t: &str) -> Y {
    if crate::kt::len16(t) >= 2 && (t.starts_with('"') || t.starts_with('\'')) {
        let mut anchors = Anchors::default();
        let mut merges = Merges { left: MAX_MERGED };
        Flow { s: t, p: 0, anchors: &mut anchors, merges: &mut merges }.value(0)
    } else {
        typed(t)
    }
}

fn typed(t: &str) -> Y {
    if t == "~" || t == "null" || t.is_empty() { None } else { node(Node::Str(t.to_string())) }
}

fn escape(c: char) -> char {
    match c {
        'n' => '\n',
        't' => '\t',
        '0' => '\0',
        _ => c,
    }
}

// `key: value` or `key:` (quoted keys too); none where the line is no key's
fn key(t: &str) -> Option<(String, String)> {
    let first = t.chars().next()?;
    if "{[&*!".contains(first) {
        return None;
    }
    if first == '"' || first == '\'' {
        let end = t[1..].find(first)? + 1;
        let after = t[end + 1..].trim_start_matches(is_whitespace);
        if !after.starts_with(':') || (after.len() > 1 && !after[1..].starts_with(' ')) {
            return None;
        }
        return Some((t[1..end].to_string(), trim(&after[1..]).to_string()));
    }
    let b = t.as_bytes();
    let mut at = t.find(':');
    while let Some(a) = at {
        if a + 1 < b.len() && b[a + 1] != b' ' {
            at = t[a + 1..].find(':').map(|n| a + 1 + n);
        } else {
            break;
        }
    }
    let at = at.filter(|&a| a > 0)?;
    Some((trim(&t[..at]).to_string(), trim(&t[at + 1..]).to_string()))
}

// [s] up to a comment: `#` at its start or after a space, outside quotes
fn strip_comment(s: &str) -> &str {
    let mut quote = ' ';
    let mut escaped = false;
    let mut prev: Option<char> = None;
    for (n, c) in s.char_indices() {
        if escaped {
            escaped = false;
        } else if quote == '"' && c == '\\' {
            escaped = true;
        } else if quote != ' ' {
            if c == quote {
                quote = ' ';
            }
        } else if (c == '"' || c == '\'') && prev.is_none_or(opens_quote) {
            quote = c;
        } else if c == '#' && prev.is_none_or(|p| p == ' ') {
            return &s[..n];
        }
        prev = Some(c);
    }
    s
}

const MAX_FLOW_LINES: i32 = 200;
