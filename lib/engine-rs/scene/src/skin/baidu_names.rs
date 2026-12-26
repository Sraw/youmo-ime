//! `BaiduNames.kt`: Baidu's names for keys, shared by its classic skins (a key's `CENTER=` action) and `.bda`
//! (`KEY_<action>[_S<state>][_<variant>]`): a letter, a punctuation mark, or a function code `F<n>`.

use super::look::SkinAction;
use crate::kt::{len16, round_int};

/// The kinds of key styled on their own, in the order read, each with its theme selector.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Letter,
    Function,
    Space,
    Enter,
    Backspace,
    Shift,
    Lang,
    Comma,
    Period,
}

impl Kind {
    pub const ALL: [Kind; 9] = [
        Kind::Letter,
        Kind::Function,
        Kind::Space,
        Kind::Enter,
        Kind::Backspace,
        Kind::Shift,
        Kind::Lang,
        Kind::Comma,
        Kind::Period,
    ];

    /// A function key to the app too: left to that style where the two are one. Its 中/英 key is a letter key's to it.
    pub fn function(self) -> bool {
        matches!(self, Kind::Backspace | Kind::Shift | Kind::Comma | Kind::Period)
    }

    pub fn selector(self) -> &'static str {
        match self {
            Kind::Letter => "key",
            Kind::Function => "key.function",
            Kind::Space => "key.space",
            Kind::Enter => "key.enter",
            Kind::Backspace => "key[role=backspace]",
            Kind::Shift => "key[role=shift]",
            Kind::Lang => "key[role=lang]",
            Kind::Comma => "key[role=comma]",
            Kind::Period => "key[role=period]",
        }
    }
}

/// A `.bda` key's name split: its action as a classic skin's `CENTER=` has it (a letter in lower case), its state, its variant.
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub action: String,
    pub state: Option<i32>,
    pub variant: Option<String>,
}

const KINDS: [(&str, Kind); 12] = [
    ("F38", Kind::Space),
    ("F39", Kind::Enter),
    ("F75", Kind::Enter),
    ("F36", Kind::Backspace),
    ("F10", Kind::Shift),
    ("F11", Kind::Shift),
    ("F15", Kind::Lang),
    ("F16", Kind::Lang),
    ("，", Kind::Comma),
    (",", Kind::Comma),
    ("。", Kind::Period),
    (".", Kind::Period),
];

// the layouts' roles and key ids a code stands for
const ROLES: [(&str, &str); 13] = [
    ("F36", "backspace"),
    ("F10", "shift"),
    ("F11", "shift"),
    ("F39", "enter"),
    ("F75", "enter"),
    ("F38", "space"),
    ("F6", "numbers"),
    ("F1", "symbols"),
    ("F90", "symbols"),
    ("F15", "lang"),
    ("F16", "lang"),
    ("F7", "emoji"),
    ("F40", "reset"),
];
const MARKS: [(&str, &str); 5] =
    [("，", "comma"), (",", "comma"), ("。", "period"), (".", "period"), ("'", "apostrophe")];

// the nine keys' letters, digit by digit (Baidu names a nine key by one of its letters; 1 is the apostrophe's)
const NINE: [&str; 9] = ["'", "abc", "def", "ghi", "jkl", "mno", "pqrs", "tuv", "wxyz"];

fn find<T: Copy>(table: &[(&str, T)], k: &str) -> Option<T> {
    table.iter().find(|(n, _)| *n == k).map(|(_, v)| *v)
}

// real names are under twenty; the splits tried below cost the square of it
const MAX_KEY: usize = 128;

/// Regex("KEY_(.+?)(?:_S(\\d{1,6}))?(?:_([A-Za-z0-9]{1,16}))?") matched whole: the action as short as the rest lets it; none for one past [MAX_KEY].
pub fn key(name: &str) -> Option<Key> {
    let rest = name.strip_prefix("KEY_").filter(|r| !r.is_empty() && len16(name) <= MAX_KEY)?;
    // the lazy group takes the fewest characters (at least one) after which the optional tail matches the rest
    for (i, _) in rest.char_indices().skip(1).chain(std::iter::once((rest.len(), ' '))) {
        // `.` takes no line terminator
        if rest[..i].contains(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}']) {
            return None;
        }
        if let Some((state, variant)) = tail(&rest[i..]) {
            let a = &rest[..i];
            let action =
                if a.len() == 1 && a.as_bytes()[0].is_ascii_uppercase() { a.to_lowercase() } else { a.to_string() };
            return Some(Key {
                action,
                state: state.and_then(|s| s.parse().ok()),
                variant: variant.map(str::to_string),
            });
        }
    }
    None
}

// `(?:_S(\d{1,6}))?(?:_([A-Za-z0-9]{1,16}))?` over all of [t], the state tried first as the regex does
fn tail(t: &str) -> Option<(Option<&str>, Option<&str>)> {
    fn variant(v: &str) -> Option<Option<&str>> {
        if v.is_empty() {
            return Some(None);
        }
        let w = v.strip_prefix('_')?;
        ((1..=16).contains(&w.len()) && w.bytes().all(|c| c.is_ascii_alphanumeric())).then_some(Some(w))
    }
    if let Some(s) = t.strip_prefix("_S") {
        let d = s.bytes().take_while(u8::is_ascii_digit).count();
        // the digits greedy, then fewer: a variant after them may start with a digit
        for n in (1..=d.min(6)).rev() {
            if let Some(v) = variant(&s[n..]) {
                return Some((Some(&s[..n]), v));
            }
        }
    }
    variant(t).map(|v| (None, v))
}

/// A key's kind by its action; none: a key not styled by kind (a punctuation mark, none).
pub fn kind(action: &str) -> Option<Kind> {
    if letter(action).is_some() {
        return Some(Kind::Letter);
    }
    find(&KINDS, action).or_else(|| function(action).then_some(Kind::Function))
}

// Regex("F\\d{1,4}")
fn function(a: &str) -> bool {
    a.strip_prefix('F').is_some_and(|d| (1..=4).contains(&d.len()) && d.bytes().all(|c| c.is_ascii_digit()))
}

pub fn letter(action: &str) -> Option<char> {
    let mut c = action.chars();
    match (c.next(), c.next()) {
        (Some(x), None) if x.is_ascii_lowercase() => Some(x),
        _ => None,
    }
}

/// The app's icon a function key's picture stands for.
pub fn icon(action: &str) -> Option<&'static str> {
    super::icons::by_baidu_code(action)
}

/// [action] as a layout key: a letter (on [nine] keys its digit, and a digit itself), a role, or none for a key without
/// one; a code of no role is a role no layout has, so its board does not match rather than lose a key.
pub fn action(action: &str, nine: bool) -> SkinAction {
    if action.is_empty() {
        return SkinAction::None;
    }
    let single = {
        let mut c = action.chars();
        match (c.next(), c.next()) {
            (Some(x), None) if x.len_utf16() == 1 => Some(x),
            _ => None,
        }
    };
    if nine {
        if let Some(c) = single {
            if let Some(i) = NINE.iter().position(|g| g.contains(c)) {
                return SkinAction::Letter((b'1' + i as u8) as char);
            }
            if c.is_ascii_digit() {
                return SkinAction::Letter(c);
            }
        }
    }
    if let Some(l) = letter(action) {
        return SkinAction::Letter(l);
    }
    SkinAction::Role(
        find(&ROLES, action).or_else(|| find(&MARKS, action)).map_or_else(|| format!("baidu-{action}"), str::to_string),
    )
}

/// The app's layout a board of these letters is, or none: 26 the full keys, 18 and 14 the grouped ones, the nine keys'
/// few on a `_9` board.
pub fn board_id(letters: usize, nine: bool) -> Option<&'static str> {
    match letters {
        26 => Some("qwerty"),
        18 => Some("k18"),
        14 => Some("k14"),
        n if nine && n > 0 && n < NINE.len() => Some("nine"),
        _ => None,
    }
}

/// A key's text against the app's: its `scale` (%, none near 100), and whether it was past the theme's bounds or the letters' differ.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    pub percent: Option<i32>,
    pub noted: bool,
}

/// The app's key at its standard keyboard height (a 360 dp phone's), dp: a skin's text is measured against it.
/// LayoutCheck.keysDp of its first screen (360 dp across, 780 tall, keys 30% of it) over 4 rows.
pub const ROW_DP: f64 = (780 * 30 / 100) as f64 / 4.0;

// the app's text over its key's height
const APP_RATIO: f64 = crate::engine::content::DEFAULT_TEXT_DP / ROW_DP;

/// [ratios] (each a key's text size over its key's height) as one `scale`: their median against the app's.
pub fn scale(ratios: &[f64]) -> Option<Scale> {
    let mut sorted: Vec<f64> = ratios.iter().copied().filter(|r| r.is_finite() && *r > 0.0).collect();
    if sorted.is_empty() {
        return None;
    }
    sorted.sort_by(f64::total_cmp);
    let median = sorted[sorted.len() / 2];
    let percent = round_int(median / APP_RATIO * 100.0);
    let differ = sorted[sorted.len() - 1] - sorted[0] > median * SAME_SIZE;
    let past = (percent as f64) < crate::theme::values::MIN_SCALE || (percent as f64) > crate::theme::values::MAX_SCALE;
    Some(Scale { percent: ((percent - 100).abs() >= NEAR).then_some(percent), noted: differ || past })
}

/// A skin's font weight as the theme's two: bold, light, or none.
pub fn weight(w: Option<i32>) -> Option<i32> {
    match w? {
        w if w >= 600 => Some(700),
        w if w <= 350 => Some(300),
        _ => None,
    }
}

const NEAR: i32 = 5;
const SAME_SIZE: f64 = 0.02;
