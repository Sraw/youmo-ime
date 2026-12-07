//! Kotlin `Attributes.kt`.
use super::XmlElement;
use crate::parsed::Problems;
use crate::scene_text::n;
use std::collections::HashSet;

/// Kotlin `Attributes`: an element's attributes read once each, the ones never asked for reported by [Attributes::done].
pub struct Attributes<'a> {
    element: &'a XmlElement,
    pub problems: &'a mut Problems,
    asked: HashSet<String>,
}

impl<'a> Attributes<'a> {
    pub fn new(element: &'a XmlElement, problems: &'a mut Problems) -> Self {
        Self { element, problems, asked: HashSet::new() }
    }

    pub fn line(&self) -> i32 {
        self.element.line
    }

    pub fn element(&self) -> &'a XmlElement {
        self.element
    }

    pub fn problem(&mut self, message: impl AsRef<str>) {
        self.problems.add(self.element.line, format!("<{}>: {}", self.element.name, message.as_ref()));
    }

    pub fn warn(&mut self, message: impl AsRef<str>) {
        self.problems.warn(self.element.line, format!("<{}>: {}", self.element.name, message.as_ref()));
    }

    pub fn string(&mut self, name: &str) -> Option<String> {
        self.asked.insert(name.to_string());
        self.element.get(name).map(str::to_string)
    }

    pub fn required(&mut self, name: &str) -> Option<String> {
        let v = self.string(name);
        if v.is_none() {
            self.problem(format!("{name}= is required"));
        }
        v
    }

    pub fn value<T>(&mut self, name: &str, what: &str, read: impl FnOnce(&str) -> Option<T>) -> Option<T> {
        let raw = self.string(name)?;
        let v = read(&raw);
        if v.is_none() {
            self.problem(format!("{name}=\"{raw}\" is not {what}"));
        }
        v
    }

    pub fn matching(&mut self, name: &str, pattern: impl Fn(&str) -> bool, what: &str) -> Option<String> {
        self.value(name, what, |s| pattern(s).then(|| s.to_string()))
    }

    pub fn one_of(&mut self, name: &str, values: &[&str]) -> Option<String> {
        let what = values.join("|");
        self.value(name, &what, |s| values.contains(&s).then(|| s.to_string()))
    }

    pub fn boolean(&mut self, name: &str) -> Option<bool> {
        self.value(name, "true or false", |s| match s {
            "true" | "1" => Some(true),
            "false" | "0" => Some(false),
            _ => None,
        })
    }

    /// A decimal in (min, max] or [min, max] where [min_included].
    pub fn decimal(&mut self, name: &str, min: f64, max: f64, min_included: bool) -> Option<f64> {
        let range =
            if min_included { format!("[{}, {}]", n(min), n(max)) } else { format!("({}, {}]", n(min), n(max)) };
        self.value(name, &format!("a number in {range}"), |raw| {
            decimal(raw).filter(|&v| (if min_included { v >= min } else { v > min }) && v <= max)
        })
    }

    pub fn positive_int(&mut self, name: &str) -> Option<i32> {
        self.value(name, "a positive whole number", |raw| whole(raw).filter(|&v| v > 0))
    }

    /// Notes every attribute not asked for, but namespace declarations and XML Schema's.
    pub fn done(&mut self) {
        let unknown: Vec<String> = self
            .element
            .attributes
            .iter()
            .map(|(k, _)| k)
            .filter(|k| !self.asked.contains(*k) && *k != "xmlns" && !k.starts_with("xmlns:") && !k.starts_with("xsi:"))
            .cloned()
            .collect();
        for k in unknown {
            self.problem(format!("unknown attribute {k}="));
        }
    }
}

/// Kotlin `Attributes.decimal(raw)`: `[+-]?([0-9]{1,9}(\.[0-9]{0,9})?|\.[0-9]{1,9})`, no exponent, no hex.
pub fn decimal(raw: &str) -> Option<f64> {
    let body = raw.strip_prefix(['+', '-']).unwrap_or(raw);
    let (w, f) = match body.split_once('.') {
        Some((w, f)) => (w, Some(f)),
        None => (body, None),
    };
    let digits =
        |s: &str, lo: usize, hi: usize| s.len() >= lo && s.len() <= hi && s.bytes().all(|b| b.is_ascii_digit());
    let ok = match f {
        None => digits(w, 1, 9),
        Some(f) => (digits(w, 1, 9) && digits(f, 0, 9)) || (w.is_empty() && digits(f, 1, 9)),
    };
    if !ok {
        return None;
    }
    // Rust reads "1." and ".5" as Kotlin does; a lone sign was refused above
    let s = raw.strip_suffix('.').unwrap_or(raw);
    let s = s.strip_prefix('+').unwrap_or(s);
    s.parse::<f64>().ok()
}

/// `[0-9]{1,6}` as an Int.
pub fn whole(raw: &str) -> Option<i32> {
    (!raw.is_empty() && raw.len() <= 6 && raw.bytes().all(|b| b.is_ascii_digit())).then(|| raw.parse().ok()).flatten()
}
