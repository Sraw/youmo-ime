// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's layouts' files.

use std::fs;
use youmo_board::layout_store::LayoutStore;

#[test]
fn a_layout_is_written_whole_with_nothing_left_beside_it() {
    let home = tempfile::tempdir().unwrap();
    let s = LayoutStore::new(home.path(), "0.8.1");
    assert!(s.ids().unwrap().is_empty(), "no directory is no layout");
    s.write("aa", "one").unwrap();
    s.write("aa", "two").unwrap();
    assert!(s.write("../aa", "x").is_err());
    let names =
        || fs::read_dir(home.path().join("layouts")).unwrap().map(|f| f.unwrap().file_name()).collect::<Vec<_>>();
    assert_eq!(names(), ["aa.xml"]);
    assert_eq!(s.entry("aa").unwrap().text, "two");

    // not renamed: over a directory
    fs::create_dir_all(s.file("bb").join("x")).unwrap();
    assert!(s.write("bb", "x").is_err());
    fs::remove_dir_all(s.file("bb")).unwrap();
    assert_eq!(names(), ["aa.xml"], "nor the file of a save that failed");

    // what another process is saving, or left
    fs::write(home.path().join("layouts/.saving-1.xml.tmp"), "").unwrap();
    fs::write(home.path().join("layouts/cc.xml.tmp"), "").unwrap();
    assert_eq!(s.ids().unwrap(), ["aa"]);
    s.delete("aa").unwrap();
    s.delete("aa").unwrap();
    assert!(s.entry("aa").is_none());
}
