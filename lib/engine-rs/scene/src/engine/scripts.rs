//! Kotlin `Scripts`: a text cut in runs by script, each drawn in the font the theme gives that script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Script {
    Han,
    Latin,
    Other,
}

const HAN: [(u32, u32); 8] = [
    (0x2E80, 0x2FDF),
    (0x3000, 0x303F),
    (0x3400, 0x4DBF),
    (0x4E00, 0x9FFF),
    (0xF900, 0xFAFF),
    (0xFF00, 0xFF64),
    (0xFFE0, 0xFFEF),
    (0x20000, 0x3134F),
];
const JOINERS: [(u32, u32); 6] =
    [(0x0300, 0x036F), (0x200D, 0x200D), (0x20D0, 0x20FF), (0xFE00, 0xFE0F), (0x1F3FB, 0x1F3FF), (0xE0100, 0xE01EF)];
const LATIN: [(u32, u32); 5] = [(0x21, 0x7E), (0xC0, 0xD6), (0xD8, 0xF6), (0xF8, 0x24F), (0x1E00, 0x1EFF)];

fn within(r: &[(u32, u32)], cp: u32) -> bool {
    r.iter().any(|(a, b)| (*a..=*b).contains(&cp))
}

pub fn of(cp: u32) -> Script {
    if within(&HAN, cp) {
        Script::Han
    } else if within(&LATIN, cp) {
        Script::Latin
    } else {
        Script::Other
    }
}

pub fn runs(text: &str, font: &str, han: Option<&str>, latin: Option<&str>) -> Vec<(String, String)> {
    if han.is_none() && latin.is_none() {
        return vec![(text.to_string(), font.to_string())];
    }
    let mut out = Vec::new();
    let mut start = 0;
    let mut current: Option<&str> = None;
    for (i, c) in text.char_indices() {
        let cp = c as u32;
        let f = if (cp <= 0xFFFF && crate::kt::is_whitespace(c)) || within(&JOINERS, cp) {
            None
        } else {
            Some(match of(cp) {
                Script::Han => han.unwrap_or(font),
                Script::Latin => latin.unwrap_or(font),
                Script::Other => font,
            })
        };
        if let (Some(f), Some(cur)) = (f, current)
            && f != cur
        {
            out.push((text[start..i].to_string(), cur.to_string()));
            start = i;
        }
        if f.is_some() {
            current = f;
        }
    }
    out.push((text[start..].to_string(), current.unwrap_or(font).to_string()));
    out
}
