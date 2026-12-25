// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The config files read as ime-core's `IniFileTest` has them, of the same file.

use youmo_host::ini::read;

#[test]
fn a_path_too_deep_is_skipped() {
    for row in include_str!("data/ini_deep.tsv").lines().filter(|l| !l.starts_with('#')) {
        let (text, kept) = row.split_once('\t').unwrap();
        let got: Vec<_> = read(&text.replace("\\n", "\n")).leaves().iter().map(|(p, v)| format!("{p}={v}")).collect();
        assert_eq!(got.join(";"), kept, "{text}");
    }
}
