//! What every platform's own doors answer alike, beside the core's cases: a binding plays the same scripts through the
//! code its keyboard calls ([Doors]), where the platforms' adapters differ and the core's goldens cannot see. The answers
//! are Android's. A door a binding does not have is told in the report, never passed over.
//!
//! - `editing`, `pairs` (parity/doors/, recorded by engine-binding's RustReplayTest): a field edited and its cursor
//!   followed. `field ab|c` a field and its cursor; `reply <n> <text>` the engine takes [n] code points back and puts
//!   text in; `back` ⌫; `tap <at> [<to>]` the user's cursor or selection, told; `tell` the field tells where its cursor
//!   is, not before: as the platform does, once (Android) or for each write since (HarmonyOS), `tell last` once on any; `enter [<action>]`; `type <text>` a mark typed where brackets close themselves. Each is
//!   followed by `=`, whose move the field told (`own`, `user`) or the action done, and the field.
//! - `touch` ([touch_case]): the app's recordings (BoardReplayTest's `.board` and `.golden`) as fingers on keys.
//! - `bar`: the bar's and the expanded candidates' frames (the app's CandidateFramesParityTest), as the core's case.

use std::fmt::Write;
use std::path::Path;

use crate::{PARITY, read_text};

/// A binding's own doors.
pub trait Doors {
    /// [door]'s [script] played through it, as [cases] expects the transcript; None where the platform has no such door.
    fn play(&self, door: &str, script: &str) -> Option<String>;
}

/// A platform with none connected yet.
pub struct NoDoors;

impl Doors for NoDoors {
    fn play(&self, _: &str, _: &str) -> Option<String> {
        None
    }
}

pub(crate) const RECORDED: &str = "app/src/test/resources/board";

// one finger on the letters and the bottom row; strokes and glides are the whole keyboard's
const RECORDINGS: [&str; 6] = ["taps", "double-space", "long-press", "swipes", "cursor-moves", "repeat-delete"];

/// Each door, its script and what Android answers.
pub fn cases(root: &Path) -> Vec<(&'static str, String, String)> {
    let dir = root.join(PARITY);
    let recorded = |door: &'static str, file: &str| {
        let expected = read_text(&dir.join(file));
        (door, script_of(&expected), expected)
    };
    let mut touch = (String::new(), String::new());
    for name in RECORDINGS {
        let of = |kind: &str| read_text(&root.join(RECORDED).join(format!("{name}.{kind}")));
        let (script, expected) = touch_case(&of("board"), &of("golden"));
        let _ = write!(touch.0, "# {name}\n{script}");
        let _ = write!(touch.1, "# {name}\n{expected}");
    }
    let frames = crate::bar::frames_case(root);
    vec![
        recorded("editing", "doors/editing.txt"),
        recorded("pairs", "doors/pairs.txt"),
        ("touch", touch.0, touch.1),
        ("bar", frames.0, frames.1),
    ]
}

fn script_of(expected: &str) -> String {
    expected.lines().filter(|l| !l.starts_with('=')).fold(String::new(), |s, l| s + l + "\n")
}

// the keys of the recordings' keyboard in its px, 2.75 to a dp
fn keys() -> String {
    let mut out = String::from("density 2.75\n");
    let rows = [("qwertyuiop", 0, 1370, 1546), ("asdfghjkl", 54, 1546, 1721), ("zxcvbnm", 162, 1721, 1897)];
    for (letters, left, top, bottom) in rows {
        for (i, c) in letters.chars().enumerate() {
            let l = left + i as i32 * 108;
            let _ = writeln!(out, "key {c} {l} {top} {} {bottom}", l + 108);
        }
    }
    out + "key backspace 918 1721 1080 1897\nkey space 367 1897 702 2072\nkey enter 918 1897 1080 2072\n"
}

/// A recording as a door's script: `key <id> <left> <top> <right> <bottom>` for each, then, each at its uptime ms,
/// `<t> down|move|up <x> <y>` and `<t> composing 0|1` once the engine answered. After each touch, what it and the time till
/// the next did: `= click <key>`, `= other <key>` its long press's first, swiped to or held for, `= repeat <key>`,
/// `= cursor <n>` and `= select <n>` (added up till the lift), `= delete` what ⌫'s swipe selected, `= drop` what is typed.
/// Long press 300 ms, every other setting Android's default.
fn touch_case(board: &str, golden: &str) -> (String, String) {
    let said = |step: usize| {
        let step = format!("{step} act ");
        golden.lines().filter_map(move |l| l.strip_prefix(&step))
    };
    let (mut script, mut transcript) = (keys(), keys());
    let (mut step, mut key, mut composing, mut answers) = (0, String::new(), false, String::new());
    let mut moved = [("cursor", 0), ("select", 0)];
    let mut echo = |line: &str| {
        let _ = writeln!(script, "{line}");
        let _ = writeln!(transcript, "{line}");
    };
    let lines: Vec<&str> = board.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        let f: Vec<&str> = line.splitn(5, ' ').collect();
        match f[..] {
            [t, "touch", action, _, at] => {
                // 0:756.0,1809.0@"n"#0:0.500,0.500, then a move's earlier places; no key past the keyboard's edge
                let (at, on) = at.split_once('@').unwrap_or((at, ""));
                let at = at.split(' ').next().and_then(|at| at.split_once(':'));
                let (x, y) = at.and_then(|(_, at)| at.split_once(',')).expect("a place");
                if !answers.is_empty() {
                    echo(std::mem::take(&mut answers).trim_end());
                }
                step += 1;
                echo(&format!("{t} {action} {x} {y}"));
                if action == "down" {
                    key = on.split('"').nth(1).expect("a key's name").to_string();
                }
                // a hold that empties what is typed stops there: the keyboard still sends one more, which does nothing
                let rest = lines[i + 1..].iter().take_while(|l| !l.contains(" touch "));
                let emptied = rest.filter(|l| l.contains(" reply panel ")).count();
                answers = told(said(step), &key, composing, emptied, &mut moved);
                for (what, n) in moved.iter_mut().filter(|(_, n)| action == "up" && *n != 0) {
                    answers += &format!("= {what} {}\n", std::mem::take(n));
                }
            }
            [t, "reply", "panel", text, ..] if composing == (text == "\"\"") => {
                composing = !composing;
                echo(&format!("{t} composing {}", u8::from(composing)));
            }
            _ => {}
        }
    }
    if !answers.is_empty() {
        echo(answers.trim_end());
    }
    drop(echo);
    (script_of(&script), transcript)
}

fn told<'a>(
    acts: impl Iterator<Item = &'a str>,
    key: &str,
    composing: bool,
    emptied: usize,
    [(_, cursor), (_, select)]: &mut [(&str, i32); 2],
) -> String {
    let mut out = String::new();
    let mut repeats = 0;
    let number = |act: &str, name: &str| -> i32 {
        let v = act.split(name).nth(1).expect(name);
        v.split(' ').next().and_then(|n| n.parse().ok()).expect(name)
    };
    for act in acts {
        match act.split(' ').next() {
            Some("HostKeyAction") => out += &format!("= click {key}\n"),
            Some("popup") => out += &format!("= other {key}\n"),
            Some("MoveSelectionAction") if !composing => *select += number(act, "start="),
            Some("DeleteSelectionAction") if number(act, "totalCnt=") != 0 => {
                out += if composing { "= drop\n" } else { "= delete\n" };
            }
            Some("SymAction") => match number(act, "sym=") {
                65361 => *cursor -= 1,
                65363 => *cursor += 1,
                65288 if act.ends_with("hold=1") => repeats += 1,
                _ => out += &format!("= click {key}\n"),
            },
            Some(
                "MoveSelectionAction" | "DeleteSelectionAction" | "BeginSelectionSwipeAction" | "BackspaceDownAction",
            ) => {}
            _ => panic!("an act no door answers: {act}"),
        }
    }
    let repeats = if composing { repeats.min(emptied) } else { repeats };
    out + &format!("= repeat {key}\n").repeat(repeats)
}
