// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `TempModeGoldenTest`'s goldens, from fcitx's `charselectdata.cpp` and `quickphraseprovider.cpp` compiled
//! unchanged (`tools/host-golden`), read as the Kotlin test reads them.

mod common;
use common::unescape_golden;
use std::path::PathBuf;
use std::sync::OnceLock;

use sha2::{Digest, Sha256};
use youmo_host::charselect::{CharNames, CharSelectData};
use youmo_host::quickphrase_table::{FilePkgDataDir, QuickPhraseTable};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn host_resource(name: &str) -> PathBuf {
    repo().join("lib/ime-core/src/test/resources/host").join(name)
}

fn lines(name: &str) -> Vec<String> {
    std::fs::read_to_string(host_resource(name)).unwrap().lines().map(str::to_string).collect()
}

fn sha(s: &str) -> String {
    Sha256::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn char_select() -> &'static CharSelectData {
    static D: OnceLock<CharSelectData> = OnceLock::new();
    D.get_or_init(|| {
        let data = std::fs::read(repo().join("app/src/main/host-assets/pkgdata/unicode/charselectdata")).unwrap();
        CharSelectData::new(data, CharNames::default()).expect("charselectdata")
    })
}

#[test]
fn find_matches_fcitx() {
    let rows = lines("charselect-find.tsv");
    assert_eq!(168, rows.len());
    for row in &rows {
        let f: Vec<&str> = row.split('\t').collect();
        let (q, count, hash, first) = (f[0], f[1], f[2], f[3]);
        let got: Vec<String> = char_select().find(&unescape_golden(q)).iter().map(|c| format!("{c:X}")).collect();
        assert_eq!(count.parse::<usize>().unwrap(), got.len(), "count of '{q}'");
        assert_eq!(first, got.iter().take(40).cloned().collect::<Vec<_>>().join(","), "first of '{q}'");
        assert_eq!(hash, sha(&got.join(",")), "list of '{q}'");
    }
}

#[test]
fn every_name_matches_fcitx() {
    let rows = lines("charselect-names.tsv");
    let blocks: Vec<(u32, &str)> = rows
        .iter()
        .filter_map(|r| r.strip_prefix("B\t"))
        .map(|r| r.split_once('\t').map(|(b, h)| (u32::from_str_radix(b, 16).unwrap(), h)).unwrap())
        .collect();
    assert_eq!(0x110, blocks.len());
    for (block, hash) in blocks {
        let mut text = String::new();
        for c in block << 12..(block + 1) << 12 {
            text += &format!("{c:X}\t{}\n", char_select().name(c));
        }
        assert_eq!(hash, sha(&text), "block {block:X}");
    }
    for row in rows.iter().filter_map(|r| r.strip_prefix("S\t")) {
        let (c, name) = row.split_once('\t').unwrap();
        assert_eq!(name, char_select().name(u32::from_str_radix(c, 16).unwrap()));
    }
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n")
}

fn check_quick_phrase(table: &QuickPhraseTable, golden: &str) {
    let rows = lines(golden);
    let mut checked = 0;
    let mut i = 0;
    while i < rows.len() {
        let f: Vec<&str> = rows[i].split('\t').skip(1).collect();
        let (q, count, hash) = (f[0], f[1], f[2]);
        let expected: Vec<&str> =
            rows[i + 1..].iter().take_while(|r| r.starts_with("C\t")).map(|r| &r["C\t".len()..]).collect();
        let got: Vec<String> =
            table.populate(&unescape_golden(q)).iter().map(|(k, v)| format!("{}\t{}", esc(k), esc(v))).collect();
        assert_eq!(count.parse::<usize>().unwrap(), got.len(), "count of '{q}'");
        assert_eq!(expected, got.iter().take(40).map(String::as_str).collect::<Vec<_>>(), "first of '{q}'");
        assert_eq!(hash, sha(&got.join("\n")), "list of '{q}'");
        i += 1 + expected.len();
        checked += 1;
    }
    assert!(checked > 0, "no rows in the golden");
}

#[test]
fn shipped_tables_match_fcitx() {
    let shipped = FilePkgDataDir(repo().join("app/src/main/host-assets/pkgdata"));
    check_quick_phrase(&QuickPhraseTable::load(&[&shipped]), "quickphrase-builtin.tsv");
}

#[test]
fn loading_rules_match_fcitx() {
    let user = FilePkgDataDir(host_resource("quickphrase-fixture/user"));
    let builtin = FilePkgDataDir(host_resource("quickphrase-fixture/builtin"));
    check_quick_phrase(&QuickPhraseTable::load(&[&user, &builtin]), "quickphrase-fixture.tsv");
}

// a pack cut short or damaged is refused or reads as names missing, never a panic
#[test]
fn a_cut_or_damaged_file_does_not_panic() {
    let data = std::fs::read(repo().join("app/src/main/host-assets/pkgdata/unicode/charselectdata")).unwrap();
    assert!(CharSelectData::new(data[..39].to_vec(), CharNames::default()).is_err());
    let mut bad_header = data.clone();
    bad_header[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(CharSelectData::new(bad_header, CharNames::default()).is_err());
    for cut in [40, data.len() / 3, data.len() / 2, data.len() - 1] {
        let mut body = data.clone();
        body.truncate(cut);
        body.extend(std::iter::repeat_n(0xFF, 64));
        if let Ok(d) = CharSelectData::new(body, CharNames::default()) {
            d.find("latin");
            d.name(0x41);
            d.name(0x1F600);
        }
    }
}
