// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The golden files under `parity/`: what the engine answered when they were recorded, which its tests hold it to.
//! After a deliberate change, `PARITY_RECORD=1 cargo test` writes the answers anew; read `git diff` before committing.

use std::path::Path;

/// Whether the tests write the golden files rather than compare with them.
pub fn recording() -> bool {
    std::env::var_os("PARITY_RECORD").is_some_and(|v| v == "1")
}

/// Runs `held`, which holds a golden file, for each of `files` to the end, then fails once where any differed: each
/// one's first difference is told as it is found.
#[track_caller]
pub fn each<T: Copy + std::fmt::Display>(files: impl IntoIterator<Item = T>, held: impl Fn(T)) {
    let fails = |&f: &T| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| held(f))).is_err();
    let differ: Vec<String> = files.into_iter().filter(fails).map(|f| f.to_string()).collect();
    assert!(differ.is_empty(), "differ: {}", differ.join(", "));
}

/// Fails where there is a file at `path`, the one after the last its test holds: none would hold it.
#[track_caller]
pub fn no_more(path: impl AsRef<Path>) {
    let path = path.as_ref();
    assert!(!path.exists(), "{}: past the last one held, its test's range is to go on to it", path.display());
}

/// The folder the first argument names holds cases.txt, a case a line (its kind, then its fields, apart by tabs,
/// escaped): `answer` of each written to rust.txt, on the same line.
pub fn answer_cases(answer: impl Fn(&str, &[String], &Path) -> Vec<String>) {
    let dir = std::path::PathBuf::from(std::env::args_os().nth(1).expect("a folder of cases"));
    let mut out = String::new();
    for case in std::fs::read_to_string(dir.join("cases.txt")).unwrap().lines() {
        let fields: Vec<String> = case.split('\t').map(unescape).collect();
        let made: Vec<String> = answer(&fields[0], &fields[1..], &dir).iter().map(|s| escape(s)).collect();
        out.push_str(&made.join("\t"));
        out.push('\n');
    }
    std::fs::write(dir.join("rust.txt"), out).unwrap();
}

/// Holds `actual` to the golden file at `path`, line by line; the first line that differs is told, not the whole file.
#[track_caller]
pub fn hold(path: impl AsRef<Path>, actual: &str) {
    let path = path.as_ref();
    let said = match std::fs::read_to_string(path) {
        // a new case's file
        Err(e) if recording() && e.kind() == std::io::ErrorKind::NotFound => String::new(),
        said => said.unwrap_or_else(|e| panic!("{}: {e}", path.display())),
    };
    if recording() {
        // the file's own end, so that answers unchanged leave it as it is
        let body = actual.strip_suffix('\n').unwrap_or(actual);
        let end = if said.is_empty() || said.ends_with('\n') { "\n" } else { "" };
        return write(path, format!("{body}{end}").as_bytes());
    }
    for (i, (e, a)) in said.lines().zip(actual.lines()).enumerate() {
        assert_eq!(e, a, "{} line {}", path.display(), i + 1);
    }
    assert_eq!(said.lines().count(), actual.lines().count(), "{}: lines", path.display());
}

/// Holds bytes to the golden file at `path`.
#[track_caller]
pub fn hold_bytes(path: impl AsRef<Path>, actual: &[u8]) {
    let path = path.as_ref();
    if recording() {
        return write(path, actual);
    }
    let said = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert!(said == actual, "{}: other bytes", path.display());
}

/// Holds `each`'s answer to every line of `input` to the same line of `golden`.
#[track_caller]
pub fn hold_lines(input: impl AsRef<Path>, golden: impl AsRef<Path>, each: impl FnMut(&str) -> String) {
    let input = input.as_ref();
    let script = std::fs::read_to_string(input).unwrap_or_else(|e| panic!("{}: {e}", input.display()));
    let made: Vec<String> = script.split_terminator('\n').map(each).collect();
    hold(golden, &(made.join("\n") + "\n"));
}

/// [`hold_lines`] of `<dir>/<name>-in.txt` and `<dir>/<name>.tsv`, whose fields are apart by tabs, escaped.
#[track_caller]
pub fn hold_fields(dir: &str, name: &str, mut run: impl FnMut(&[&str]) -> Vec<String>) {
    hold_lines(format!("{dir}/{name}-in.txt"), format!("{dir}/{name}.tsv"), |line| {
        let fields: Vec<String> = line.split('\t').map(unescape).collect();
        let made = run(&fields.iter().map(String::as_str).collect::<Vec<_>>());
        made.iter().map(|s| escape(s)).collect::<Vec<_>>().join("\t")
    });
}

/// A tab, line break or backslash in a field, escaped.
pub fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "\\r")
}

pub fn unescape(s: &str) -> String {
    let mut chars = s.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next().expect("an escape has a letter") {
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

fn write(path: &Path, bytes: &[u8]) {
    std::fs::write(path, bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}
