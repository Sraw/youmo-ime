// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `PkgDataDir`, `FilePkgDataDir` and `QuickPhraseTable`: fcitx's `quickphraseprovider.cpp` on its `.mb` files.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

use crate::ini::unescape_for_value;

/// `PkgDataDir`: a data directory the platform reads.
pub trait PkgDataDir {
    fn read(&self, path: &str) -> Option<Vec<u8>>;

    /// File names; empty when there are none.
    fn list(&self, dir: &str) -> Vec<String>;
}

/// `FilePkgDataDir`.
pub struct FilePkgDataDir(pub PathBuf);

impl PkgDataDir for FilePkgDataDir {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let p = self.0.join(path);
        if p.is_file() { std::fs::read(p).ok() } else { None }
    }

    fn list(&self, dir: &str) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(self.0.join(dir)) else { return Vec::new() };
        entries.flatten().filter(|e| e.path().is_file()).filter_map(|e| e.file_name().into_string().ok()).collect()
    }
}

const MAIN: &str = "data/QuickPhrase.mb";
const DIR: &str = "data/quickphrase.d";
const EXTENSION: &str = ".mb";
const DISABLE: &str = ".disable";

/// `QuickPhraseTable`: keys in code point order, which is `String`'s byte order and `std::string`'s.
#[derive(Default)]
pub struct QuickPhraseTable {
    map: BTreeMap<String, Vec<String>>,
}

fn is_whitespace(b: u8) -> bool {
    b == b' ' || (0x09..=0x0d).contains(&b)
}

/// `std::filesystem::path::extension`: from the last dot, unless the name starts with it.
fn extension(name: &str) -> &str {
    match name.rfind('.') {
        Some(dot) if dot > 0 => &name[dot..],
        _ => "",
    }
}

/// One `\n` line as `load` reads it: None for a blank, invalid UTF-8 or unclosed quote; `Err` for a line with no
/// whitespace (the user's file marks its version and folders so).
fn parse_line(line: &[u8]) -> Option<Result<(String, String), String>> {
    let s = line.iter().position(|&b| !is_whitespace(b))?;
    let e = line.iter().rposition(|&b| !is_whitespace(b))? + 1;
    let text = std::str::from_utf8(&line[s..e]).ok()?;
    let Some(pos) = text.find(|c: char| c.is_ascii() && is_whitespace(c as u8)) else {
        return Some(Err(text.to_string()));
    };
    let word = pos + text[pos..].find(|c: char| !(c.is_ascii() && is_whitespace(c as u8)))?;
    let value = unescape_for_value(&text[word..])?;
    Some(Ok((text[..pos].to_string(), value)))
}

impl QuickPhraseTable {
    /// What [`populate`](Self::populate) gives for the empty input.
    pub fn entries(&self) -> impl Iterator<Item = (&str, &str)> {
        self.map.iter().flat_map(|(k, vs)| vs.iter().map(move |v| (k.as_str(), v.as_str())))
    }

    /// In table order.
    pub fn populate(&self, input: &str) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for (key, values) in self.map.range(input.to_string()..) {
            if !key.starts_with(input) {
                break;
            }
            out.extend(values.iter().map(|v| (key.clone(), v.clone())));
        }
        out
    }

    /// The user's first.
    pub fn load(dirs: &[&dyn PkgDataDir]) -> Self {
        let mut table = Self::default();
        if let Some(bytes) = dirs.iter().find_map(|d| d.read(MAIN)) {
            table.load_into(&bytes);
        }
        let mut files: BTreeMap<String, usize> = BTreeMap::new();
        let mut disabled = HashSet::new();
        for (i, dir) in dirs.iter().enumerate() {
            for name in dir.list(DIR) {
                match extension(&name) {
                    EXTENSION => {
                        files.entry(name).or_insert(i);
                    }
                    DISABLE => {
                        disabled.insert(name);
                    }
                    _ => {}
                }
            }
        }
        for (name, i) in files {
            if disabled.contains(&format!("{name}{DISABLE}")) {
                continue;
            }
            if let Some(bytes) = dirs[i].read(&format!("{DIR}/{name}")) {
                table.load_into(&bytes);
            }
        }
        table
    }

    /// Lines [`load`](Self::load) skips left out.
    pub fn parse(bytes: &[u8]) -> Vec<(String, String)> {
        let mut out = Vec::new();
        Self::each_line(bytes, |_| {}, |kv| out.push(kv));
        out
    }

    /// Lines skipped only for having no whitespace go to [bare] in place.
    pub fn parse_with_bare(bytes: &[u8], bare: impl FnMut(String), each: impl FnMut((String, String))) {
        Self::each_line(bytes, bare, each);
    }

    fn load_into(&mut self, bytes: &[u8]) {
        let map = &mut self.map;
        Self::each_line(bytes, |_| {}, |(k, v)| map.entry(k).or_default().push(v));
    }

    fn each_line(bytes: &[u8], mut bare: impl FnMut(String), mut each: impl FnMut((String, String))) {
        // split() yields one empty piece past a final \n, which Kotlin's loop never reads; it parses to nothing
        for line in bytes.split(|&b| b == b'\n') {
            match parse_line(line) {
                Some(Ok(kv)) => each(kv),
                Some(Err(text)) => bare(text),
                None => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_as_fcitx_reads_them() {
        let got = QuickPhraseTable::parse(b"  a  b c \n\nbare\nq \"x\\ty\"\nu \"a\" \"b\"\n\xff k\n");
        assert_eq!(got, vec![("a".into(), "b c".into()), ("q".into(), "x\ty".into())]);
        let mut bare = Vec::new();
        QuickPhraseTable::parse_with_bare(b"#v2\nk v\n", |b| bare.push(b), |_| {});
        assert_eq!(bare, vec!["#v2".to_string()]);
    }

    #[test]
    fn unescape_keeps_an_unquoted_value() {
        assert_eq!(unescape_for_value("a\"b").as_deref(), Some("a\"b"));
        assert_eq!(unescape_for_value("\"a\\nb\"").as_deref(), Some("a\nb"));
        assert_eq!(unescape_for_value("\"a\" \"b\""), None);
    }

    #[test]
    fn extension_from_the_last_dot() {
        assert_eq!(extension("x.mb.disable"), ".disable");
        assert_eq!(extension(".mb"), "");
        assert_eq!(extension("mb"), "");
    }
}
