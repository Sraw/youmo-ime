//! Kotlin `Colors.kt`: a colour, and a colour as a theme writes it before its variables are known.
use crate::kt::{len16, round_int, trim};
use std::fmt;

/// Kotlin `Argb`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Argb(pub i32);

impl Argb {
    pub const TRANSPARENT: Argb = Argb(0);

    pub fn alpha(self) -> i32 {
        ((self.0 as u32) >> 24) as i32 & 0xFF
    }
    pub fn red(self) -> i32 {
        (self.0 >> 16) & 0xFF
    }
    pub fn green(self) -> i32 {
        (self.0 >> 8) & 0xFF
    }
    pub fn blue(self) -> i32 {
        self.0 & 0xFF
    }
    pub fn transparent(self) -> bool {
        self.alpha() == 0
    }
    pub fn of(a: i32, r: i32, g: i32, b: i32) -> Argb {
        let c = |v: i32| v.clamp(0, 255);
        Argb(((c(a) as u32) << 24 | (c(r) as u32) << 16 | (c(g) as u32) << 8 | c(b) as u32) as i32)
    }
}

/// `#aarrggbb`, as the scene's text writes it.
impl fmt::Display for Argb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:08x}", self.0 as u32)
    }
}

/// Kotlin `ColorExpr`.
#[derive(Clone, Debug, PartialEq)]
pub enum ColorExpr {
    Literal(Argb),
    Ref(String),
    Fn { name: String, args: Vec<ColorExpr>, percent: f64 },
    System { name: String, fallback: Box<ColorExpr> },
}

pub const MAX_DEPTH: usize = 8;
pub const MAX_LENGTH: usize = 256;

pub fn system_names() -> Vec<String> {
    let mut out: Vec<String> = [
        "primary",
        "on-primary",
        "secondary-container",
        "surface-container",
        "surface-container-high",
        "surface-container-highest",
        "surface-bright",
        "on-surface",
        "on-surface-variant",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    for g in ["accent1", "accent2", "accent3", "neutral1", "neutral2"] {
        for t in [0, 10, 50, 100, 200, 300, 400, 500, 600, 700, 800, 900, 1000] {
            out.push(format!("{g}-{t}"));
        }
    }
    out
}

fn is_system_name(s: &str) -> bool {
    system_names().iter().any(|n| n == s)
}

fn hex(t: &str, n: usize) -> bool {
    t.len() == n + 1 && t.starts_with('#') && t[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_var(t: &str) -> bool {
    let Some(b) = t.strip_prefix('@') else { return false };
    let mut c = b.chars();
    c.next().is_some_and(|c| c.is_ascii_alphabetic()) && c.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn percent_arg(t: &str) -> Option<f64> {
    let d = t.strip_suffix('%')?;
    let ok = match d.len() {
        1 => d.as_bytes()[0].is_ascii_digit(),
        2 => d.as_bytes()[0] != b'0' && d.bytes().all(|b| b.is_ascii_digit()),
        3 => d == "100",
        _ => false,
    };
    ok.then(|| d.parse().ok()).flatten()
}

impl ColorExpr {
    /// Its colour, [vars] giving a variable's, [system] the system's (None: the fallback).
    pub fn resolve(&self, vars: &dyn Fn(&str) -> Option<Argb>, system: &dyn Fn(&str) -> Option<Argb>) -> Option<Argb> {
        match self {
            ColorExpr::Literal(a) => Some(*a),
            ColorExpr::Ref(n) => vars(n),
            ColorExpr::Fn { name, args, percent } => {
                let mut c = Vec::with_capacity(args.len());
                for a in args {
                    c.push(a.resolve(vars, system)?);
                }
                Some(apply(name, &c, percent / 100.0))
            }
            ColorExpr::System { name, fallback } => fallback.resolve(vars, system).map(|f| system(name).unwrap_or(f)),
        }
    }

    pub fn refs(&self) -> Vec<String> {
        match self {
            ColorExpr::Literal(_) => Vec::new(),
            ColorExpr::Ref(n) => vec![n.clone()],
            ColorExpr::Fn { args, .. } => args.iter().flat_map(ColorExpr::refs).collect(),
            ColorExpr::System { fallback, .. } => fallback.refs(),
        }
    }

    pub fn parse(text: &str) -> Option<ColorExpr> {
        if len16(text) > MAX_LENGTH { None } else { Self::parse_at(text, 0) }
    }

    fn parse_at(text: &str, depth: usize) -> Option<ColorExpr> {
        let t = trim(text);
        if t == "transparent" {
            Some(ColorExpr::Literal(Argb::TRANSPARENT))
        } else if hex(t, 6) {
            Some(ColorExpr::Literal(Argb(u32::from_str_radix(&t[1..], 16).ok()? as i32 | (255u32 << 24) as i32)))
        } else if hex(t, 8) {
            Some(ColorExpr::Literal(Argb(u32::from_str_radix(&t[1..], 16).ok()? as i32)))
        } else if is_var(t) {
            Some(ColorExpr::Ref(t[1..].to_string()))
        } else if depth >= MAX_DEPTH {
            None
        } else {
            Self::function(t, depth + 1)
        }
    }

    fn function(t: &str, depth: usize) -> Option<ColorExpr> {
        let name = t.split('(').next().unwrap_or(t);
        if name == "system" {
            return Self::system(t, depth);
        }
        let arity = match name {
            "darker" | "lighter" | "alpha" => 1,
            "mix" => 2,
            _ => return None,
        };
        if !t.ends_with(')') || t.len() < name.len() + 2 {
            return None;
        }
        let args = split_top(&t[name.len() + 1..t.len() - 1])?;
        if args.len() != arity + 1 {
            return None;
        }
        let percent = percent_arg(trim(args.last()?))?;
        let mut colors = Vec::new();
        for a in &args[..args.len() - 1] {
            colors.push(Self::parse_at(a, depth)?);
        }
        Some(ColorExpr::Fn { name: name.to_string(), args: colors, percent })
    }

    // system(name, fallback): a name of the list, then any colour with no system() anywhere in it
    fn system(t: &str, depth: usize) -> Option<ColorExpr> {
        if !t.ends_with(')') || t.len() < "system(".len() + 1 {
            return None;
        }
        let args = split_top(&t["system(".len()..t.len() - 1])?;
        if args.len() != 2 {
            return None;
        }
        let name = trim(&args[0]);
        if !is_system_name(name) {
            return None;
        }
        let fallback = Self::parse_at(&args[1], depth)?;
        if fallback.has_system() {
            None
        } else {
            Some(ColorExpr::System { name: name.to_string(), fallback: Box::new(fallback) })
        }
    }

    fn has_system(&self) -> bool {
        match self {
            ColorExpr::System { .. } => true,
            ColorExpr::Fn { args, .. } => args.iter().any(ColorExpr::has_system),
            _ => false,
        }
    }
}

/// [s] split at its commas outside parentheses; None where they do not match.
pub fn split_top(s: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
            }
            ',' if depth == 0 => {
                out.push(s[start..i].to_string());
                start = i + 1;
            }
            _ => {}
        }
    }
    if depth != 0 {
        return None;
    }
    out.push(s[start..].to_string());
    Some(out)
}

fn toward(from: i32, to: i32, f: f64) -> i32 {
    round_int(from as f64 + (to - from) as f64 * f)
}

fn apply(name: &str, c: &[Argb], f: f64) -> Argb {
    let a = c[0];
    match name {
        "darker" => Argb::of(a.alpha(), toward(a.red(), 0, f), toward(a.green(), 0, f), toward(a.blue(), 0, f)),
        "lighter" => Argb::of(a.alpha(), toward(a.red(), 255, f), toward(a.green(), 255, f), toward(a.blue(), 255, f)),
        "alpha" => Argb::of(round_int(255.0 * f), a.red(), a.green(), a.blue()),
        _ => {
            let b = c[1];
            Argb::of(
                toward(a.alpha(), b.alpha(), f),
                toward(a.red(), b.red(), f),
                toward(a.green(), b.green(), f),
                toward(a.blue(), b.blue(), f),
            )
        }
    }
}
