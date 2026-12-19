// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A record as 0.7.3 left one, for the tests of what opens it: the typist's and the bindings'.

use super::Code;
use super::log::{FILE, replay, write_snapshot};
use super::record::{First, LearnRecord, Words, kinds};
use super::records::FORMAT;
use super::state::{ANY_PREV, LearnState};
use crate::runtime::im;
use crate::stroke::lookup::BLOCK_TABLE;
use crate::text::{lossy, u16s};
use std::collections::HashMap;
use std::path::Path;

fn fcu() -> Code {
    Code::new(kinds::table(&u16s(im::WUBI)), u16s("fcu"))
}

/// 五笔's `fcu` first 云 with no word before, as 0.7.3 learned every table's firsts, and 笔画's `uz` first 好, written as
/// the record in [dir].
pub fn record_of_073(dir: &Path) {
    record_of_073_in(dir, crate::runtime::im::WUBI);
}

/// [record_of_073] with the 五笔 that learned it: [table], 86's or 98's.
pub fn record_of_073_in(dir: &Path, table: &str) {
    let mut s = LearnState::new();
    let first = First { first: Some(Words::of(u16s("云"), Vec::new())), set: Vec::new(), last_day: 1, last_by: 1 };
    let code = Code { kind: kinds::table(&u16s(table)), ..fcu() };
    s.apply(&LearnRecord::FirstRow { code, prev: Vec::new(), value: first });
    let strokes = Code::new(kinds::table(&u16s(BLOCK_TABLE)), u16s("uz"));
    let first = First { first: Some(Words::of(u16s("好"), Vec::new())), set: Vec::new(), last_day: 1, last_by: 1 };
    s.apply(&LearnRecord::FirstRow { code: strokes, prev: Vec::new(), value: first });
    let mut log = FORMAT.header();
    write_snapshot(&s, 0, &mut |b| log.extend(b), &HashMap::new(), &|_| true);
    std::fs::create_dir_all(dir).and_then(|()| std::fs::write(dir.join(FILE), log)).expect("written");
}

/// What the record in [dir] has first under `fcu`: with no word before, and after any word; and whether the old
/// firsts were moved.
pub fn firsts_in(dir: &Path) -> (Option<String>, Option<String>, bool) {
    let s = replay(&std::fs::read(dir.join(FILE)).expect("a record"));
    let first = |prev: &[u16]| {
        let of = s.firsts.iter().find(|(k, _)| k.code == fcu() && k.prev == prev);
        of.and_then(|(_, f)| f.first.as_ref()).map(|w| lossy(&w.text))
    };
    (first(&[]), first(&ANY_PREV), s.firsts_moved)
}
