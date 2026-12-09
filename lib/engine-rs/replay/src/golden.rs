//! The golden files of parity/ (written by ime-eval from Kotlin's ime-core): a script and what was answered, a line for
//! each of its lines.

use std::fmt::Display;
use std::path::Path;

use crate::{PARITY, read_text};

/// Its files under parity/ and what answers a script's lines.
pub(crate) type Case = (&'static str, fn(&[&str]) -> Vec<String>);

/// The case's name, script and expected transcript.
pub(crate) fn case(root: &Path, name: &str) -> (String, String, String) {
    let dir = root.join(PARITY);
    let (script, expected) = if name == crate::bar::FRAMES {
        crate::bar::frames_case(root)
    } else {
        (read_text(&dir.join(format!("{name}-in.txt"))), read_text(&dir.join(format!("{name}.tsv"))))
    };
    (name.into(), format!("@ {name}\n{script}"), expected)
}

/// Lines of fields apart by spaces.
pub(crate) fn words(lines: &[&str], mut run: impl FnMut(&[&str]) -> String) -> Vec<String> {
    lines.iter().map(|l| run(&l.split(' ').collect::<Vec<_>>())).collect()
}

/// ime-eval's KeyParity lines: fields apart by tabs, a tab, line break or backslash in one escaped.
pub(crate) fn fields(lines: &[&str], mut run: impl FnMut(&[&str]) -> Vec<String>) -> Vec<String> {
    let mut answer = |l: &&str| {
        let fields: Vec<String> = l.split('\t').map(unescape).collect();
        let made = run(&fields.iter().map(String::as_str).collect::<Vec<_>>());
        made.iter().map(|s| escape(s)).collect::<Vec<_>>().join("\t")
    };
    lines.iter().map(&mut answer).collect()
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "\\r")
}

fn unescape(s: &str) -> String {
    let mut chars = s.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next().unwrap() {
                't' => '\t',
                'n' => '\n',
                'r' => '\r',
                other => other,
            },
            _ => c,
        });
    }
    out
}

pub(crate) fn or_null<T: Display>(v: Option<T>) -> String {
    v.map_or("null".into(), |v| v.to_string())
}

macro_rules! said {
    ($($v:expr),* $(,)?) => { vec![$($v.to_string()),*] };
}
pub(crate) use said;
