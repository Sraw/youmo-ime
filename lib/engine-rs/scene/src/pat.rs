//! The few patterns the Kotlin readers wrote as regexes, by hand: whole-string matches as `Regex.matches`, no
//! dependency (the engine's crates have none), each named for the Kotlin pattern it stands for.

/// `[0-9]{lo,hi}`.
pub fn digits(s: &str, lo: usize, hi: usize) -> bool {
    s.len() >= lo && s.len() <= hi && s.bytes().all(|b| b.is_ascii_digit())
}

/// `-?[0-9]+(\.[0-9]+)?` (the sign only where [neg]).
pub fn decimal(s: &str, neg: bool) -> bool {
    let s = if neg { s.strip_prefix('-').unwrap_or(s) } else { s };
    match s.split_once('.') {
        Some((w, f)) => digits(w, 1, usize::MAX) && digits(f, 1, usize::MAX),
        None => digits(s, 1, usize::MAX),
    }
}

/// `[0-9]{1,w}(\.[0-9]+)?`.
pub fn decimal_upto(s: &str, w: usize) -> bool {
    match s.split_once('.') {
        Some((a, f)) => digits(a, 1, w) && digits(f, 1, usize::MAX),
        None => digits(s, 1, w),
    }
}

/// `(-?[0-9]+(\.[0-9]+)?dp|0)`.
pub fn len(s: &str) -> bool {
    s == "0" || s.strip_suffix("dp").is_some_and(|d| decimal(d, true))
}

/// `[0-9]+(\.[0-9]+)?%`.
pub fn percent(s: &str) -> bool {
    s.strip_suffix('%').is_some_and(|d| decimal(d, false))
}

/// `.` of the JVM's regexes: anything but a line terminator.
pub fn dot(c: char) -> bool {
    !matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// `(.+)`.
pub fn dots(s: &str) -> bool {
    !s.is_empty() && s.chars().all(dot)
}

/// `, ?(.+)` → the captured part.
pub fn comma_rest(s: &str) -> Option<&str> {
    let r = s.strip_prefix(',')?;
    // ` ?` greedy, backing off where `.+` then has nothing
    if let Some(t) = r.strip_prefix(' ')
        && dots(t)
    {
        return Some(t);
    }
    dots(r).then_some(r)
}

/// `, ?` then the rest.
pub fn comma_space(s: &str) -> Option<&str> {
    let r = s.strip_prefix(',')?;
    Some(r.strip_prefix(' ').unwrap_or(r))
}

/// `[a-zA-Z][a-zA-Z0-9_-]{0,31}`.
pub fn font(s: &str) -> bool {
    let mut c = s.chars();
    c.next().is_some_and(|c| c.is_ascii_alphabetic())
        && s.len() <= 32
        && c.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// `[a-z0-9]+(-[a-z0-9]+)*`.
pub fn kebab(s: &str) -> bool {
    !s.is_empty()
        && s.split('-').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
}

/// Values' FILE: `[^,()/\\:*?"<>| \t\n\r\f\x0B]{1,128}`.
pub fn value_file(s: &str) -> bool {
    let n = s.chars().count();
    (1..=128).contains(&n)
        && s.chars().all(|c| {
            !matches!(
                c,
                ',' | '('
                    | ')'
                    | '/'
                    | '\\'
                    | ':'
                    | '*'
                    | '?'
                    | '"'
                    | '<'
                    | '>'
                    | '|'
                    | ' '
                    | '\t'
                    | '\n'
                    | '\r'
                    | '\u{0C}'
                    | '\u{0B}'
            )
        })
}

/// ThemeReader's FILE: `(?!\.+$)[^/\\:*?"<>| \x00-\x1F ][^/\\:*?"<>|\x00-\x1F]{0,127}`.
pub fn theme_file(s: &str) -> bool {
    let bad = |c: char| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c <= '\u{1F}';
    let mut it = s.chars();
    let Some(first) = it.next() else { return false };
    if s.chars().all(|c| c == '.') {
        return false;
    }
    !bad(first) && first != ' ' && first != '\u{A0}' && s.chars().count() <= 128 && it.all(|c| !bad(c))
}
