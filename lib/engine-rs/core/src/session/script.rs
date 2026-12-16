// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The session parity scripts' lines (ime-eval's `SessionDump` at the tag v0.7.3): texts escaped and [Action]s as tab-separated
//! fields, shared by every session's dump.

use super::{Action, Context, GlidePath, GlideReading, InkReading};
use crate::pinyin::Touch;
use crate::text::{Text, u16s};

/// `SessionDump.esc`: `\\`, tab, newline and control or lone surrogate units as `\uXXXX`; pairs kept.
pub fn esc(s: &[u16]) -> String {
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        let pair = (0xD800..0xDC00).contains(&c) && i + 1 < s.len() && (0xDC00..0xE000).contains(&s[i + 1]);
        if pair {
            let cp = 0x10000 + ((u32::from(c) - 0xD800) << 10) + (u32::from(s[i + 1]) - 0xDC00);
            out.push(char::from_u32(cp).expect("a pair"));
            i += 2;
            continue;
        }
        match c {
            0x5C => out.push_str("\\\\"),
            0x09 => out.push_str("\\t"),
            0x0A => out.push_str("\\n"),
            _ if c < 0x20 || c == 0x7F || (0xD800..0xE000).contains(&c) => out.push_str(&format!("\\u{c:04x}")),
            _ => out.push(char::from_u32(u32::from(c)).expect("a BMP character")),
        }
        i += 1;
    }
    out
}

/// `SessionDump.unesc`.
pub fn unesc(s: &str) -> Text {
    let u = u16s(s);
    let mut out = Vec::with_capacity(u.len());
    let mut i = 0;
    while i < u.len() {
        if u[i] != 0x5C || i + 1 >= u.len() {
            out.push(u[i]);
            i += 1;
            continue;
        }
        match u[i + 1] {
            0x74 => {
                out.push(0x09);
                i += 2;
            }
            0x6E => {
                out.push(0x0A);
                i += 2;
            }
            0x75 => {
                let hex = String::from_utf16_lossy(&u[i + 2..i + 6]);
                out.push(u16::from_str_radix(&hex, 16).expect("four hex digits"));
                i += 6;
            }
            c => {
                out.push(c);
                i += 2;
            }
        }
    }
    out
}

fn int(f: &[&str], k: usize) -> i32 {
    f[k].parse().unwrap_or_else(|_| panic!("a number: {}", f[k]))
}

fn char_at(f: &[&str], k: usize) -> u16 {
    unesc(f[k])[0]
}

fn flag(f: &[&str], k: usize) -> bool {
    f.get(k) == Some(&"1")
}

fn touch(f: &[&str], k: usize) -> Option<Touch> {
    f.get(k).filter(|t| **t != "-").map(|t| Touch::parse(t).unwrap_or_else(|| panic!("a touch: {t}")))
}

fn float(s: &str) -> f32 {
    s.parse().unwrap_or_else(|_| panic!("a number: {s}"))
}

/// `SessionDump.action`: the action of a script line's fields.
pub fn action(f: &[&str]) -> Action {
    match f[0] {
        "key" => Action::Key {
            char: char_at(f, 1),
            glided: flag(f, 2),
            at: f.get(3).filter(|a| **a != "-").map_or(f32::NAN, |a| float(a)),
            touch: touch(f, 4),
            caps_lock: flag(f, 5),
        },
        "bs" => Action::Backspace,
        "select" => Action::Select(int(f, 1)),
        "pick" => Action::Pick(int(f, 1)),
        "forget" => Action::Forget(int(f, 1)),
        "pin" => Action::Pin(int(f, 1)),
        "unpin" => Action::Unpin(int(f, 1)),
        "demote" => Action::Demote { index: int(f, 1), on: f.get(2).copied() != Some("0") },
        "showntext" => Action::Shown(unesc(f[1])),
        "block" => Action::Block(int(f, 1)),
        "next" => Action::NextPage,
        "prev" => Action::PreviousPage,
        "syllable" => Action::Syllable { index: int(f, 1), of: int(f, 2) },
        "letter" => Action::Letter { letter: char_at(f, 1), again: flag(f, 2), glided: flag(f, 3) },
        "ninekey" => Action::NineKey { digit: char_at(f, 1), upper: flag(f, 2), touch: touch(f, 3) },
        "raw" => Action::CommitRaw,
        "ink" => Action::Ink { piece: int(f, 1), reading: ink(&f[2..]) },
        "glide" => Action::Glide { glide: glide(f), readings: glide_readings(f.get(5).copied()) },
        "stroke" => Action::Stroke(char_at(f, 1)),
        "cursor" => Action::Cursor(int(f, 1)),
        "step" => Action::Step(match f[1] {
            "min" => i32::MIN,
            "max" => i32::MAX,
            _ => int(f, 1),
        }),
        "lookup" => Action::LookUp,
        "reset" => Action::Reset,
        "remember" => Action::Remember { id: int(f, 1), index: int(f, 2), before: unesc(f[3]) },
        "unremember" => Action::Unremember { text: unesc(f[1]), code: unesc(f[2]) },
        "shown" => Action::OfferShown(int(f, 1)),
        "drop" => Action::DropPredictions,
        "context" => Action::Context(context(f)),
        other => panic!("no action {other}"),
    }
}

fn context(f: &[&str]) -> Context {
    let flags = f.get(2).filter(|s| **s != "-").copied().unwrap_or("");
    Context {
        before: unesc(f[1]),
        cleared: flags.contains('c'),
        host: flags.contains('h'),
        started: flags.contains('s'),
        after: f.get(3).filter(|s| **s != "-").map(|s| unesc(s)),
        selected: flags.contains('x'),
        offers: !flags.contains('n'),
        said: flags.contains('y'),
    }
}

fn ink(pairs: &[&str]) -> Option<InkReading> {
    if pairs.is_empty() {
        return None;
    }
    let texts = pairs.chunks(2).map(|p| unesc(p[0])).collect();
    let scores = pairs.chunks(2).map(|p| p[1].parse::<f64>().expect("a score")).collect();
    Some(InkReading { texts, scores })
}

fn glide(f: &[&str]) -> Option<GlidePath> {
    if f[1] == "-" {
        return None;
    }
    let path = f[1].split(',').map(float).collect();
    let keys = f[2]
        .split(';')
        .map(|k| {
            let c = u16s(k)[0];
            let (x, y) = k[k.char_indices().nth(2).map_or(k.len(), |(i, _)| i)..].split_once(',').expect("x,y");
            (c, (float(x), float(y)))
        })
        .collect();
    Some(GlidePath { path, keys, shift: f[3] == "1", caps_lock: f[4] == "1" })
}

fn glide_readings(field: Option<&str>) -> Option<Vec<GlideReading>> {
    let field = field.filter(|s| *s != "-")?;
    Some(
        field
            .split(';')
            .map(|r| {
                let p: Vec<&str> = r.split('|').collect();
                GlideReading { keys: unesc(p[0]), word: unesc(p[1]), score: float(p[2]), pinyin: unesc(p[3]) }
            })
            .collect(),
    )
}

/// `SessionDump.whyFields`: a `?why` answer's fields; demoted (往后排) only where it is, so older answers read alike.
pub fn why_fields(w: Option<&crate::learn::control::learning_op::Why>) -> Vec<String> {
    let Some(w) = w else { return vec!["-".into()] };
    let b = |v: bool| if v { "1" } else { "0" }.to_string();
    let mut out = vec![
        w.tier.map_or("-", |t| t.name()).into(),
        w.uses.to_string(),
        w.code.as_ref().map_or("-".into(), |c| esc(&c.kind)),
        w.code.as_ref().map_or("-".into(), |c| esc(&c.keys)),
        esc(&w.whole),
        b(w.remembered),
        b(w.long),
    ];
    if w.demoted {
        out.push("demoted".into());
    }
    out
}
