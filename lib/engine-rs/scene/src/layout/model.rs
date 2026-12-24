//! Kotlin `Layout.kt`, `Condition.kt`, `Groups.kt`, `LegacyNumberKeys.kt`: a keyboard as layout-1.xsd writes it.
use crate::kt::{OMap, oplus};
use crate::parsed::Parsed;
use std::fmt;

/// Kotlin `Layout`.
#[derive(Clone, Debug)]
pub struct Layout {
    pub id: String,
    pub name: String,
    pub family: String,
    pub columns: f64,
    pub on_split: OnSplit,
    pub defaults: KeyAttrs,
    pub parts: Vec<Part>,
    pub preview: bool,
    pub popups: bool,
    pub based_on: Option<String>,
    pub meta: Option<LayoutMeta>,
    pub pads: Option<Vec<String>>,
}

impl Layout {
    /// Kotlin `Layout.with`.
    pub fn with(&self, defaults: KeyAttrs, parts: Vec<Part>, popups: bool) -> Layout {
        Layout { defaults, parts, popups, ..self.clone() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LayoutMeta {
    pub author: Option<String>,
    pub version: Option<String>,
    pub license: Option<String>,
    pub min_app: Option<String>,
    pub description: Option<String>,
}

// Most rows hold keys: boxing them to shrink the rare variant would cost every key an allocation.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug)]
pub enum Part {
    Include(Include),
    Row(Row),
}

impl Part {
    pub fn line(&self) -> i32 {
        match self {
            Part::Include(i) => i.line,
            Part::Row(r) => r.line,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Include {
    pub src: String,
    pub condition: Option<Condition>,
    pub line: i32,
}

#[derive(Clone, Debug)]
pub struct Fragment {
    pub id: String,
    pub defaults: KeyAttrs,
    pub rows: Vec<Row>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnSplit {
    Split,
    Side,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowSplit {
    Halves,
    Scale,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub id: Option<String>,
    pub indent: f64,
    pub end_indent: f64,
    pub height: f64,
    pub condition: Option<Condition>,
    pub split: RowSplit,
    pub defaults: KeyAttrs,
    pub cells: Vec<Cell>,
    pub line: i32,
}

impl Row {
    pub fn with_cells(&self, cells: Vec<Cell>) -> Row {
        Row { cells, ..self.clone() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Width {
    Units(f64),
    Fill,
}

// Most rows hold keys: boxing them to shrink the rare variant would cost every key an allocation.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug)]
pub enum Cell {
    Key(Key),
    Gap(Gap),
    Slot(Slot),
}

impl Cell {
    pub fn id(&self) -> Option<&str> {
        match self {
            Cell::Key(k) => Some(&k.id),
            Cell::Gap(g) => g.id.as_deref(),
            Cell::Slot(s) => s.id.as_deref(),
        }
    }
    pub fn condition(&self) -> Option<&Condition> {
        match self {
            Cell::Key(k) => k.condition.as_ref(),
            Cell::Gap(g) => g.condition.as_ref(),
            Cell::Slot(s) => s.condition.as_ref(),
        }
    }
    pub fn line(&self) -> i32 {
        match self {
            Cell::Key(k) => k.line,
            Cell::Gap(g) => g.line,
            Cell::Slot(s) => s.line,
        }
    }
}

/// Kotlin `Key`.
#[derive(Clone, Debug)]
pub struct Key {
    pub id: String,
    pub condition: Option<Condition>,
    pub attrs: KeyAttrs,
    pub popup: Option<Popup>,
    pub menu: Vec<MenuItem>,
    pub line: i32,
    pub variants: Vec<Variant>,
    pub letters: Option<Letters>,
    pub lean: Option<bool>,
    pub place: Option<i32>,
}

impl Key {
    pub fn leans(&self) -> bool {
        self.letters.as_ref().is_some_and(|l| kt_len(&l.group()) >= 2) && self.lean != Some(false)
    }

    pub fn named(&self, shortcut: &str) -> Key {
        let mut k = self.clone();
        k.attrs.shortcut = Some(shortcut.to_string());
        k
    }
}

fn kt_len(s: &str) -> usize {
    crate::kt::len16(s)
}

/// Kotlin `Letters`: a key's letters, rows apart by a space.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Letters {
    pub rows: Vec<String>,
}

impl Letters {
    pub fn group(&self) -> String {
        self.rows.concat()
    }
    pub fn of(text: &str) -> Letters {
        Letters { rows: text.split(' ').map(str::to_string).collect() }
    }
}

impl fmt::Display for Letters {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.rows.join(" "))
    }
}

#[derive(Clone, Debug)]
pub struct Gap {
    pub id: Option<String>,
    pub width: Width,
    pub condition: Option<Condition>,
    pub line: i32,
}

/// Kotlin `Slot`.
#[derive(Clone, Debug)]
pub struct Slot {
    pub id: Option<String>,
    pub kind: String,
    pub width: Width,
    pub rows: i32,
    pub face: Face,
    pub look: Option<String>,
    pub classes: Vec<String>,
    pub condition: Option<Condition>,
    pub line: i32,
    pub list: Option<String>,
    pub direction: Direction,
    pub show: i32,
}

pub const DEFAULT_SHOW: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Vertical,
    Horizontal,
}

impl Direction {
    pub fn xml(self) -> &'static str {
        match self {
            Direction::Vertical => "vertical",
            Direction::Horizontal => "horizontal",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Variant {
    pub condition: Condition,
    pub attrs: KeyAttrs,
    pub line: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Default,
    Keep,
    None,
    Special,
}

impl Face {
    pub fn xml(self) -> &'static str {
        match self {
            Face::Default => "default",
            Face::Keep => "keep",
            Face::None => "none",
            Face::Special => "special",
        }
    }
    pub const ALL: [Face; 4] = [Face::Default, Face::Keep, Face::None, Face::Special];
}

/// Kotlin `KeyAttrs`. Actions are carried to the scene as written: the app runs them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyAttrs {
    pub width: Option<Width>,
    pub rows: Option<i32>,
    pub label: Option<Text>,
    pub alt: Option<Text>,
    pub icon: Option<Text>,
    pub kind: Option<String>,
    pub role: Option<String>,
    pub classes: Option<Vec<String>>,
    pub text_size: Option<f64>,
    pub compact_text_scale: Option<f64>,
    pub bold: Option<bool>,
    pub face: Option<Face>,
    pub margin: Option<bool>,
    pub a11y: Option<Text>,
    pub sound: Option<String>,
    pub badge: Option<Text>,
    pub actions: OMap<String, String>,
    pub shortcut: Option<String>,
    pub mark: Option<bool>,
    pub split_after: Option<bool>,
}

impl KeyAttrs {
    pub fn over(&self, under: &KeyAttrs) -> KeyAttrs {
        fn o<T: Clone>(a: &Option<T>, b: &Option<T>) -> Option<T> {
            a.clone().or_else(|| b.clone())
        }
        KeyAttrs {
            width: o(&self.width, &under.width),
            rows: o(&self.rows, &under.rows),
            label: o(&self.label, &under.label),
            alt: o(&self.alt, &under.alt),
            icon: o(&self.icon, &under.icon),
            kind: o(&self.kind, &under.kind),
            role: o(&self.role, &under.role),
            classes: o(&self.classes, &under.classes),
            text_size: o(&self.text_size, &under.text_size),
            compact_text_scale: o(&self.compact_text_scale, &under.compact_text_scale),
            bold: o(&self.bold, &under.bold),
            face: o(&self.face, &under.face),
            margin: o(&self.margin, &under.margin),
            a11y: o(&self.a11y, &under.a11y),
            sound: o(&self.sound, &under.sound),
            badge: o(&self.badge, &under.badge),
            actions: oplus(&under.actions, &self.actions),
            shortcut: o(&self.shortcut, &under.shortcut),
            mark: o(&self.mark, &under.mark),
            split_after: o(&self.split_after, &under.split_after),
        }
    }
}

/// Kotlin `Popup`.
#[derive(Clone, Debug, PartialEq)]
pub struct Popup {
    pub from: String,
    pub preset: Option<String>,
    pub items: Vec<(String, Option<String>)>,
    pub options: OMap<String, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MenuItem {
    pub label: String,
    pub icon: Option<String>,
    pub action: String,
}

/// Kotlin `Text`: a literal or a binding the environment fills.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Text {
    Literal(String),
    Binding { name: String, arg: Option<String> },
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // a data class's toString
            Text::Literal(t) => write!(f, "Literal(text={t})"),
            Text::Binding { name, arg: None } => write!(f, "{{{name}}}"),
            Text::Binding { name, arg: Some(a) } => write!(f, "{{{name}:{a}}}"),
        }
    }
}

pub mod text {
    pub const WITH_LETTER: [&str; 4] = ["case", "root", "sp-hint", "alt"];
    pub const WITH_NUMBER: [&str; 2] = ["zhuyin-group", "nine-letters"];
    pub const GROUP: &str = "group";
    /// The letters given, over what 双拼's scheme has on them; `{sp-hint:x}` is that alone.
    pub const SP_KEYS: &str = "sp-keys";
    pub const PUNCT: &str = "punct";
    pub const PLAIN: [&str; 7] = ["ime-name", "return", "confirm", "table-extra", "comma", "period", "back"];
    pub const ICONS: [&str; 4] = ["shift-icon", "return-icon", "hold-badge", "lock-icon"];
}

/// Kotlin `Condition`: groups split by ", " are "or", a group's terms by spaces "and", `!` "not".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Condition {
    pub any_of: Vec<Vec<Term>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Term {
    pub name: String,
    /// Kotlin's is a set; written order kept, which `toString` showed for a set of few.
    pub values: Option<Vec<String>>,
    pub negated: bool,
}

impl fmt::Display for Term {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.negated {
            f.write_str("!")?;
        }
        f.write_str(&self.name)?;
        if let Some(v) = &self.values {
            write!(f, "={}", v.join("|"))?;
        }
        Ok(())
    }
}

impl fmt::Display for Condition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s: Vec<String> =
            self.any_of.iter().map(|g| g.iter().map(Term::to_string).collect::<Vec<_>>().join(" ")).collect();
        f.write_str(&s.join(", "))
    }
}

/// Kotlin `Condition.Facts`.
pub trait Facts {
    fn has(&self, name: &str, values: Option<&[String]>) -> bool;
}

impl Condition {
    pub const VALUED: [&'static str; 9] =
        ["ime", "scheme", "scheme-types", "table", "table-extra", "field", "action", "split-side", "pad"];
    pub const FLAGS: [&'static str; 19] = [
        "roots",
        "compact",
        "landscape",
        "split",
        "floating",
        "one-handed",
        "voice",
        "hold-voice",
        "lang-key",
        "composing",
        "looking-up",
        "table-lookup",
        "shifted",
        "caps-lock",
        "backspace-top",
        "filter-tones",
        "filter-kinds",
        "filter-singles",
        "filter-strokes",
    ];

    pub fn holds(&self, facts: &dyn Facts) -> bool {
        self.any_of.iter().any(|g| g.iter().all(|t| facts.has(&t.name, t.values.as_deref()) != t.negated))
    }

    pub fn parse(text: &str) -> Parsed<Condition> {
        if crate::kt::trim(text).is_empty() {
            return Parsed::failed(0, "an empty when=");
        }
        let mut groups = Vec::new();
        for group in text.split(", ") {
            let mut terms = Vec::new();
            for raw in group.split(' ') {
                match Self::term(raw) {
                    Some(t) => terms.push(t),
                    None => return Parsed::failed(0, format!("when=\"{text}\": \"{raw}\" is no condition")),
                }
            }
            groups.push(terms);
        }
        Parsed::ok(Condition { any_of: groups })
    }

    fn term(raw: &str) -> Option<Term> {
        let negated = raw.starts_with('!');
        let body = raw.strip_prefix('!').unwrap_or(raw);
        let name = body.split('=').next().unwrap_or("");
        let values: Option<Vec<String>> = body.split_once('=').map(|(_, v)| {
            let mut out: Vec<String> = Vec::new();
            for s in v.split('|') {
                if !out.iter().any(|o| o == s) {
                    out.push(s.to_string());
                }
            }
            out
        });
        let valued = Self::VALUED.contains(&name);
        match values {
            None if Self::FLAGS.contains(&name) || valued => Some(Term { name: name.into(), values: None, negated }),
            Some(v)
                if valued
                    && v.iter().all(|s| {
                        !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                    }) =>
            {
                Some(Term { name: name.into(), values: Some(v), negated })
            }
            _ => None,
        }
    }
}

/// Kotlin `Groups`: what a grouped keyboard's letters must be.
pub mod groups {
    pub const MAX: usize = 5;
    pub const CUSTOM_MAX: usize = 30;

    pub fn shape(groups: &[String]) -> Option<String> {
        if groups.is_empty() || groups.len() > CUSTOM_MAX {
            return Some(format!("{} keys, not 1 to {CUSTOM_MAX}", groups.len()));
        }
        for g in groups {
            let letters = g.replace(' ', "");
            let n = crate::kt::len16(&letters);
            if n == 0 || n > MAX {
                return Some(format!("\"{g}\" is not 1 to {MAX} letters"));
            }
            if letters.chars().any(|c| !c.is_ascii_lowercase() && c != ';') || g.split(' ').any(str::is_empty) {
                return Some(format!("\"{g}\" is not letters in rows"));
            }
            let mut seen: Vec<char> = letters.chars().collect();
            seen.sort_unstable();
            seen.dedup();
            if seen.len() != letters.chars().count() {
                return Some(format!("\"{g}\" has a letter twice"));
            }
        }
        None
    }

    pub fn missing(groups: &[String]) -> String {
        ('a'..='z').filter(|&c| !groups.iter().any(|g| g.contains(c))).collect()
    }
}

/// Kotlin `LegacyNumberKeys.SENDS`.
pub const LEGACY_NUMBER_SENDS: [(&str, &str); 11] = [
    ("+", "sym:KP_Add"),
    ("-", "sym:KP_Subtract"),
    ("*", "sym:KP_Multiply"),
    ("/", "sym:KP_Divide"),
    (",", "sym:KP_Separator"),
    ("=", "sym:KP_Equal"),
    (".", "sym:KP_Decimal"),
    ("#", "commit:#"),
    ("(", "commit:("),
    (")", "commit:)"),
    (":", "commit::"),
];
