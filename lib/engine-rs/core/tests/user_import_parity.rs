// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Other input methods' files as the Kotlin engine reads them (`parity/user-imports/imports.tsv`, recorded by
//! ime-eval's UserImportParityTest from `imports-in.txt` and `tries.bin`): zstd frames whole, cut and with bytes set,
//! libime pinyin dictionaries (fixtures and generated tries), Sogou .scel files, and list lines' counts.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use youmo_engine::store::crc32;
use youmo_engine::user::import_files::{frequency, scel};
use youmo_engine::user::imports::{libime_files, zstd};
use youmo_engine::user::source_text::java_double_string;

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/user-imports").join(name)
}

// ime-eval's ImportCases.escape and unescape
fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "\\r")
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        out.push(match it.next() {
            Some('t') => '\t',
            Some('n') => '\n',
            Some('r') => '\r',
            _ => '\\',
        });
    }
    out
}

fn tries(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut p = 0;
    while p < bytes.len() {
        let n = u32::from_be_bytes(bytes[p..p + 4].try_into().unwrap()) as usize;
        out.push(bytes[p + 4..p + 4 + n].to_vec());
        p += 4 + n;
    }
    out
}

const WHOLE: usize = 40;

fn lines(out: &mut String, lines: &[String], whole: bool) {
    let joined: String = lines.iter().map(|l| format!("{l}\n")).collect();
    write!(out, "ok {} {:x}", lines.len(), crc32(joined.as_bytes())).unwrap();
    if whole {
        for l in lines.iter().take(WHOLE) {
            write!(out, "\n\t{}", escape(l)).unwrap();
        }
    }
}

fn run(cases: &str, tries: &[Vec<u8>]) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut files: HashMap<&str, Vec<u8>> = HashMap::new();
    let mut out = String::new();
    for line in cases.split('\n').filter(|l| !l.is_empty()) {
        if let Some(rest) = line.strip_prefix("file\t") {
            let (name, path) = rest.split_once('\t').unwrap();
            files.insert(name, std::fs::read(root.join(path)).unwrap());
            continue;
        }
        let f: Vec<&str> = line.splitn(4, '\t').collect();
        let (kind, name, source, mutation) = (f[0], f[1], f[2], f[3]);
        out.push_str(name);
        out.push('\t');
        if kind == "freq" {
            out.push_str(&frequency(&unescape(mutation)).map_or("null".into(), java_double_string));
            out.push('\n');
            continue;
        }
        let mut bytes = match source.split_once(' ').unwrap() {
            ("F", n) => files[n].clone(),
            (_, n) => tries[n.parse::<usize>().unwrap()].clone(),
        };
        let mut limit = zstd::MAX_OUTPUT;
        let mut from = if kind == "zstd8" { 8 } else { 0 };
        for m in mutation.split(',').filter(|m| *m != "-") {
            let f: Vec<&str> = m.split(' ').collect();
            match f[0] {
                "cut" => bytes.truncate(f[1].parse().unwrap()),
                "set" => bytes[f[1].parse::<usize>().unwrap()] = f[2].parse::<u32>().unwrap() as u8,
                "limit" => limit = f[1].parse().unwrap(),
                "from" => from = f[1].parse().unwrap(),
                other => panic!("mutation {other}"),
            }
        }
        let whole = mutation == "-";
        let result: Result<(), String> = match kind {
            "zstd" | "zstd8" => zstd::decompress(&bytes, from, limit)
                .map(|u| write!(out, "ok {} {:x}", u.len(), crc32(&u)).unwrap())
                .map_err(|e| e.0),
            "libime" => libime_files::pinyin_dictionary(&bytes).map(|l| lines(&mut out, &l, whole)).map_err(|e| e.0),
            _ => {
                let mut words = Vec::new();
                let mut text = Vec::new();
                scel::read(&bytes, &mut |w| {
                    words.push(w.line());
                    Ok(())
                })
                .and_then(|()| scel::write_text_dictionary(&bytes, &mut text))
                .map(|()| {
                    lines(&mut out, &words, whole);
                    write!(out, " {:x}", crc32(&text)).unwrap();
                })
                .map_err(|e| e.to_string())
            }
        };
        if let Err(message) = result {
            write!(out, "error {message}").unwrap();
        }
        out.push('\n');
    }
    out
}

#[test]
fn imports_read_as_kotlin_reads_them() {
    let cases = std::fs::read_to_string(parity("imports-in.txt")).unwrap();
    let tries = tries(&std::fs::read(parity("tries.bin")).unwrap());
    let expected = std::fs::read_to_string(parity("imports.tsv")).unwrap();
    let actual = run(&cases, &tries);
    let (e, a): (Vec<&str>, Vec<&str>) = (expected.lines().collect(), actual.lines().collect());
    let mut differ = 0;
    for i in 0..e.len().max(a.len()) {
        if e.get(i) != a.get(i) {
            if differ < 20 {
                eprintln!("line {}\n  kotlin {:?}\n  rust   {:?}", i + 1, e.get(i), a.get(i));
            }
            differ += 1;
        }
    }
    assert_eq!(differ, 0, "{differ} of {} lines differ", e.len());
}
