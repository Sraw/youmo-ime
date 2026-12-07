//! Kotlin `Parsed.kt`: a reader's value with its warnings, or why it failed.
use std::fmt;

/// Kotlin `Problem`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub line: i32,
    pub message: String,
}

impl Problem {
    pub fn new(line: i32, message: impl Into<String>) -> Self {
        Self { line, message: message.into() }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line > 0 { write!(f, "line {}: {}", self.line, self.message) } else { f.write_str(&self.message) }
    }
}

/// Kotlin `Parsed`.
#[derive(Clone, Debug, PartialEq)]
pub enum Parsed<T> {
    Ok { value: T, warnings: Vec<Problem> },
    Failed(Vec<Problem>),
}

impl<T> Parsed<T> {
    pub fn ok(value: T) -> Self {
        Parsed::Ok { value, warnings: Vec::new() }
    }

    pub fn failed(line: i32, message: impl Into<String>) -> Self {
        Parsed::Failed(vec![Problem::new(line, message)])
    }

    pub fn or_null(self) -> Option<T> {
        match self {
            Parsed::Ok { value, .. } => Some(value),
            Parsed::Failed(_) => None,
        }
    }

    pub fn value(&self) -> Option<&T> {
        match self {
            Parsed::Ok { value, .. } => Some(value),
            Parsed::Failed(_) => None,
        }
    }

    pub fn problems(&self) -> &[Problem] {
        match self {
            Parsed::Ok { .. } => &[],
            Parsed::Failed(p) => p,
        }
    }

    pub fn warnings(&self) -> &[Problem] {
        match self {
            Parsed::Ok { warnings, .. } => warnings,
            Parsed::Failed(_) => &[],
        }
    }

    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Parsed<U> {
        match self {
            Parsed::Ok { value, warnings } => Parsed::Ok { value: f(value), warnings },
            Parsed::Failed(p) => Parsed::Failed(p),
        }
    }
}

/// Kotlin `Problems`.
#[derive(Default, Debug)]
pub struct Problems {
    list: Vec<Problem>,
    warned: Vec<Problem>,
}

impl Problems {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn all(&self) -> &[Problem] {
        &self.list
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn add(&mut self, line: i32, message: impl Into<String>) {
        self.list.push(Problem::new(line, message));
    }

    pub fn warn(&mut self, line: i32, message: impl Into<String>) {
        self.warned.push(Problem::new(line, message));
    }

    pub fn add_all(&mut self, problems: &[Problem]) {
        self.list.extend_from_slice(problems);
    }

    pub fn warned(&self) -> &[Problem] {
        &self.warned
    }

    pub fn result<T>(&self, value: impl FnOnce() -> T) -> Parsed<T> {
        if self.list.is_empty() {
            Parsed::Ok { value: value(), warnings: self.warned.clone() }
        } else {
            Parsed::Failed(self.list.clone())
        }
    }
}

/// Kotlin's catch around every reader and builder entry: a bad imported file, or a bug of ours it reaches, is a
/// problem, never a panic into the keyboard drawing (through UniFFI a panic is an exception the callers don't catch).
/// Needs `panic = "unwind"` (see the workspace Cargo.toml). Stack overflow aborts and cannot be caught, so recursion is
/// bounded where input drives it: XML and JSON nesting at 32 (`xml::MAX_DEPTH`, `json::MAX_DEPTH`), colour functions
/// at 8 (`colors::MAX_DEPTH`), at most 200 colour references a theme.
/// `failure` is the problem's start, as Kotlin's: "the theme could not be read".
pub fn safely<T>(failure: &str, line: i32, make: impl FnOnce() -> Parsed<T>) -> Parsed<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(make)) {
        Ok(p) => p,
        Err(payload) => Parsed::failed(line, format!("{failure}: {}", fault(&*payload))),
    }
}

fn fault(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "a panic".to_string()
    }
}
