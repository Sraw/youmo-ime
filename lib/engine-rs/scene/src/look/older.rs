//! Kotlin `CustomThemeSerializer`: a theme's json as Android saves and imports it, of any version, brought to 3.0. Its
//! text is read as kotlinx.serialization's `Json` reads it, looser than ours (a key twice: the last; a bare word a
//! value), and what comes of it is held to [reader]'s rules.
use super::*;
use crate::kt::{OBuild, encoded};
use crate::parsed::{Parsed, Problem};

/// UTF-16 units taken at most, where Kotlin has no limit but its memory: four times what a 3.0 file may be without its
/// white space.
pub const MAX_UNITS: usize = 4 * crate::json::MAX_CHARS;

/// kotlinx's `maxNestingDepth`.
const MAX_DEPTH: usize = 400;

/// Why a file is no theme.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Not JSON, or over [MAX_UNITS].
    Json,
    /// Kotlin `UnknownVersion`: a later build's file, or no version of ours.
    Version(String),
    /// A field an older version has to have is not there, by its name, or not what it is to be.
    Older(Option<&'static str>),
    /// [reader]'s, without lines: they are not the file's (Kotlin reads the text rewritten).
    Look(Vec<String>),
}

/// Kotlin `CustomThemeSerializer.WithMigrationStatus`: the theme, and whether it was brought up from an older version.
pub fn read(source: &str) -> Result<(ThemeLookFile, bool), Refused> {
    let s: Units = source.encode_utf16().take(MAX_UNITS + 1).collect();
    if s.len() > MAX_UNITS {
        return Err(Refused::Json);
    }
    let mut r = Reader { s, i: 0 };
    let root = r.element(0).ok_or(Refused::Json)?;
    let file = file(root)?;
    // after the theme, as Kotlin looks for it: a file wrong twice is refused for the first
    if r.peek() == End { Ok(file) } else { Err(Refused::Json) }
}

/// Kotlin's `JsonElement`: `null` is the bare word.
#[derive(Clone, Debug)]
enum Element {
    Object(OMap<Units, Element>),
    Array(Vec<Element>),
    Quoted(Units),
    Bare(Units),
}

fn find<'a>(members: &'a [(Units, Element)], name: &str) -> Option<&'a Element> {
    members.iter().find(|(k, _)| k.iter().copied().eq(name.encode_utf16())).map(|(_, v)| v)
}

fn is(units: &[u16], text: &str) -> bool {
    units.iter().copied().eq(text.encode_utf16())
}

impl Element {
    fn content(&self) -> Result<&Units, Refused> {
        match self {
            Element::Quoted(s) | Element::Bare(s) => Ok(s),
            _ => Err(Refused::Older(None)),
        }
    }

    fn int(&self) -> Result<i32, Refused> {
        number(self.content()?).and_then(|n| n.try_into().ok()).ok_or(Refused::Older(None))
    }

    fn bool(&self) -> Result<bool, Refused> {
        // Kotlin's ignoreCase compares capitals, and ſ has S's
        let word = encoded(self.content()?).replace('ſ', "s").to_ascii_lowercase();
        word.parse().map_err(|_| Refused::Older(None))
    }

    fn write(&self, out: &mut Units) {
        let mark = |out: &mut Units, c: char| out.push(c as u16);
        match self {
            Element::Bare(s) => out.extend(s),
            Element::Quoted(s) => writer::quote(out, s, true),
            Element::Array(items) => {
                mark(out, '[');
                for (i, v) in items.iter().enumerate() {
                    if i > 0 {
                        mark(out, ',');
                    }
                    v.write(out);
                }
                mark(out, ']');
            }
            Element::Object(members) => {
                mark(out, '{');
                for (i, (k, v)) in members.iter().enumerate() {
                    if i > 0 {
                        mark(out, ',');
                    }
                    writer::quote(out, k, true);
                    mark(out, ':');
                    v.write(out);
                }
                mark(out, '}');
            }
        }
    }
}

fn file(root: Element) -> Result<(ThemeLookFile, bool), Refused> {
    let Element::Object(mut members) = root else { return Err(Refused::Older(None)) };
    let version = match find(&members, "version") {
        Some(v) => encoded(v.content()?),
        None => "1.0".into(),
    };
    let text = match version.as_str() {
        reader::VERSION => {
            members.retain(|(k, _)| !is(k, "version"));
            let version = Element::Quoted(reader::VERSION.encode_utf16().collect());
            members.insert(0, ("version".encode_utf16().collect(), version));
            let mut text = Units::new();
            Element::Object(members).write(&mut text);
            text
        }
        "2.1" | "2.0" | "1.0" => writer::written(&older(&members, &version)?, true),
        _ => return Err(Refused::Version(version)),
    };
    match reader::read_units(text, usize::MAX) {
        Parsed::Ok { value, .. } => Ok((value, version != reader::VERSION)),
        Parsed::Failed(p) => Err(Refused::Look(p.into_iter().map(|p: Problem| p.message).collect())),
    }
}

// the built-in Pixel themes' popup colours when 2.1 came
const POPUP_DARK: i32 = 0xff37_3737_u32 as i32;
const POPUP_LIGHT: i32 = 0xffee_eeee_u32 as i32;

/// Kotlin's `strategies` in one: a colour a later version added is what was drawn in its place before.
fn older(members: &[(Units, Element)], version: &str) -> Result<ThemeLookFile, Refused> {
    let get = |name: &'static str| find(members, name).ok_or(Refused::Older(Some(name)));
    let picture = find(members, "backgroundImage");
    let pictured = picture.is_some_and(|p| !matches!(p, Element::Bare(w) if is(w, "null")));
    // the first one missing is told of, in the order Kotlin's steps asked for them
    let first: &[&'static str] = match version {
        "1.0" if pictured => {
            &["isDark", "keyTextColor", "accentKeyBackgroundColor", "accentKeyTextColor", "altKeyTextColor"]
        }
        "1.0" => &["barColor", "keyTextColor", "accentKeyBackgroundColor", "accentKeyTextColor", "altKeyTextColor"],
        "2.0" => &["keyTextColor", "altKeyTextColor"],
        _ => &[],
    };
    for name in first {
        get(name)?;
    }
    let mut palette = Palette([0; COLORS.len()]);
    for (at, (name, _)) in COLORS.iter().enumerate() {
        let from = match (*name, version) {
            ("candidateTextColor" | "candidateLabelColor", "1.0" | "2.0") => "keyTextColor",
            ("candidateCommentColor", "1.0" | "2.0") => "altKeyTextColor",
            ("popupBackgroundColor", "1.0") if pictured => {
                palette.0[at] = if get("isDark")?.bool()? { POPUP_DARK } else { POPUP_LIGHT };
                continue;
            }
            ("popupBackgroundColor", "1.0") => "barColor",
            ("popupTextColor", "1.0") => "keyTextColor",
            ("genericActiveBackgroundColor", "1.0") => "accentKeyBackgroundColor",
            ("genericActiveForegroundColor", "1.0") => "accentKeyTextColor",
            ("keyBorderColor", _) => "keyShadowColor",
            ("keyHintColor" | "toolbarIconColor", _) => "altKeyTextColor",
            (own, _) => own,
        };
        palette.0[at] = get(from)?.int()?;
    }
    let picture = if let Some(Element::Object(image)) = picture { Some(cut(image)?) } else { None };
    let name = get("name")?.content()?.clone();
    Ok(ThemeLookFile { name, dark: get("isDark")?.bool()?, look: default_look(palette, picture) })
}

fn cut(image: &[(Units, Element)]) -> Result<Picture, Refused> {
    let int = |from: &[(Units, Element)], name: &str, none| find(from, name).map_or(Ok(none), Element::int);
    let path = |name: &'static str| find(image, name).ok_or(Refused::Older(Some(name)))?.content().cloned();
    let rect = match find(image, "cropRect") {
        Some(Element::Object(r)) => Some(Box4 {
            left: int(r, "left", -1)?,
            top: int(r, "top", -1)?,
            right: int(r, "right", -1)?,
            bottom: int(r, "bottom", -1)?,
        }),
        _ => None,
    };
    let turn = int(image, "cropRotation", 0)?;
    let src = path("srcFilePath")?;
    let portrait = Crop::new(path("croppedFilePath")?, rect, turn).map_err(|_| Refused::Older(None))?;
    Picture::new(src, portrait, None, int(image, "brightness", 70)?, 0).map_err(|_| Refused::Older(None))
}

/// kotlinx's `consumeNumericLiteralFully` over a value's text: a whole number, in quotes of its own or not, its exponent
/// taken where a whole number comes of it (`8e0`, `50e-1`).
fn number(text: &[u16]) -> Option<i64> {
    let at = |i: usize| text.get(i).copied();
    let ws = |mut i: usize| {
        while at(i).is_some_and(white) {
            i += 1;
        }
        i
    };
    let mut i = ws(0);
    let quoted = at(i) == Some(QUOTE);
    i += usize::from(quoted);
    let start = i;
    let (mut value, mut exponent, mut negative) = (0_i64, 0_i64, false);
    // Some(+1 or -1) once an `e` is read
    let mut raised: Option<bool> = None;
    while let Some(c) = at(i) {
        match char::from_u32(c.into()).unwrap_or('\0') {
            'e' | 'E' if raised.is_none() => {
                if i == start {
                    return None;
                }
                raised = Some(true);
            }
            '-' if raised.is_some() => raised = Some(false),
            '+' if raised.is_some() => raised = Some(true),
            '-' if i == start => negative = true,
            '0'..='9' => {
                let digit = i64::from(c - u16::from(b'0'));
                if raised.is_some() {
                    exponent = exponent.wrapping_mul(10).wrapping_add(digit);
                } else {
                    // below zero, as Long's least has no positive
                    value = value.wrapping_mul(10).wrapping_sub(digit);
                    if value > 0 {
                        return None;
                    }
                }
            }
            _ if class(c) == Other => return None,
            _ => break,
        }
        i += 1;
    }
    if i == start || (negative && i == start + 1) {
        return None;
    }
    if quoted {
        if at(i) != Some(QUOTE) {
            return None;
        }
        i += 1;
    }
    if let Some(up) = raised {
        let power = if up { exponent as f64 } else { -(exponent as f64) };
        let raised = value as f64 * 10_f64.powf(power);
        // NaN is no whole number: 0 times 10 to more than a double holds
        if !(raised >= i64::MIN as f64 && raised <= i64::MAX as f64) || raised.floor() != raised {
            return None;
        }
        value = raised as i64;
    }
    if ws(i) < text.len() {
        return None;
    }
    if negative { Some(value) } else { value.checked_neg() }
}

const QUOTE: u16 = b'"' as u16;

fn white(c: u16) -> bool {
    matches!(c, 0x20 | 0x0A | 0x0D | 0x09)
}

/// kotlinx's token classes, as far as they are told apart here.
#[derive(Clone, Copy, PartialEq)]
enum Class {
    Mark(u8),
    Other,
    /// A control character or a backslash, which starts and goes on nothing.
    Never,
    End,
}
use Class::{End, Mark, Never, Other};

fn class(c: u16) -> Class {
    match u8::try_from(c) {
        Ok(m @ (b',' | b':' | b'{' | b'}' | b'[' | b']' | b'"')) => Mark(m),
        Ok(0..=0x20 | b'\\') => Never,
        _ => Other,
    }
}

/// kotlinx's `JsonTreeReader` over its `StringJsonLexer`, with `Json`'s default settings; None: not JSON to it.
struct Reader {
    s: Units,
    i: usize,
}

impl Reader {
    fn peek(&mut self) -> Class {
        while self.s.get(self.i).copied().is_some_and(white) {
            self.i += 1;
        }
        self.s.get(self.i).map_or(End, |c| class(*c))
    }

    fn take(&mut self, mark: u8) -> Option<()> {
        let there = self.peek() == Mark(mark);
        self.i += usize::from(there);
        there.then_some(())
    }

    fn element(&mut self, depth: usize) -> Option<Element> {
        match self.peek() {
            Mark(b'"') => self.string().map(Element::Quoted),
            Other => {
                let from = self.i;
                while self.s.get(self.i).is_some_and(|c| class(*c) == Other) {
                    self.i += 1;
                }
                Some(Element::Bare(self.s[from..self.i].to_vec()))
            }
            Mark(open @ (b'{' | b'[')) if depth < MAX_DEPTH => {
                self.i += 1;
                if open == b'{' { self.object(depth + 1) } else { self.array(depth + 1) }
            }
            _ => None,
        }
    }

    fn object(&mut self, depth: usize) -> Option<Element> {
        let mut members = OBuild::new();
        if self.take(b'}').is_some() {
            return Some(Element::Object(members.done()));
        }
        loop {
            self.peek();
            let name = self.string()?;
            self.take(b':')?;
            members.put(name, self.element(depth)?);
            if self.take(b',').is_none() {
                self.take(b'}')?;
                return Some(Element::Object(members.done()));
            }
        }
    }

    fn array(&mut self, depth: usize) -> Option<Element> {
        let mut items = Vec::new();
        if self.take(b']').is_some() {
            return Some(Element::Array(items));
        }
        loop {
            items.push(self.element(depth)?);
            if self.take(b',').is_none() {
                self.take(b']')?;
                return Some(Element::Array(items));
            }
        }
    }

    /// Any character as it is, control ones too.
    fn string(&mut self) -> Option<Units> {
        self.take(b'"')?;
        let mut out = Units::new();
        loop {
            let c = *self.s.get(self.i)?;
            self.i += 1;
            if c == QUOTE {
                return Some(out);
            }
            if c != u16::from(b'\\') {
                out.push(c);
                continue;
            }
            let escape = u8::try_from(*self.s.get(self.i)?).ok()?;
            self.i += 1;
            out.push(match escape {
                b'"' | b'\\' | b'/' => escape.into(),
                b'b' => 0x08,
                b't' => 0x09,
                b'n' => 0x0A,
                b'f' => 0x0C,
                b'r' => 0x0D,
                b'u' => {
                    let mut unit = 0;
                    for h in self.s.get(self.i..self.i + 4)? {
                        unit = unit << 4 | char::from_u32((*h).into())?.to_digit(16)? as u16;
                    }
                    self.i += 4;
                    unit
                }
                _ => return None,
            });
        }
    }
}
