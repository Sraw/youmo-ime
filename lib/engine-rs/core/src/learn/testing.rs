// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A record 0.7.3 left, for the tests of what opens it: the typist's and the bindings'.

use super::Code;
use super::log::{FILE, replay};
use super::record::kinds;
use super::state::ANY_PREV;
use crate::runtime::im;
use crate::text::{lossy, u16s};
use std::path::Path;

// contract: 0.7.3's own bytes, its typist typing 云 twice by 86's or 98's `fcu` and 好 twice by 笔画's `z` over the text
// pack: the commits, and folded to a snapshot. Never written anew by this build, which must read them as they are
const TYPED: &[u8] = include_bytes!("record-073-wbx-typed.bin");
const FOLDED: &[u8] = include_bytes!("record-073-wbx-folded.bin");
const TYPED_98: &[u8] = include_bytes!("record-073-wbx98-typed.bin");

// contract: 0.7.3's own bytes, its log told in turn: 山水 remembered by 五笔 then forgotten in pinyin, 水山 forgotten then
// remembered, the dictionary's 山山 forgotten, the user's own 水水 deleted
const FORGETS: &[u8] = include_bytes!("record-073-forgets.bin");

// contract: 0.8.0's own bytes, which knows no table on keys of several letters: a record of 0.8.1 it opened, added 事 by the
// 26 keys' `qyuh` to and folded. On the 18 keys 是 was picked three times by the same keys, 你 put behind, 坏 blocked, and
// 工 pinned under `aaaa`
#[cfg(test)]
pub(crate) const GROUPED_BY_080: &[u8] = include_bytes!("record-080-grouped.bin");

fn fcu() -> Code {
    Code::new(kinds::table(&u16s(im::WUBI)), u16s("fcu"))
}

fn written(dir: &Path, log: &[u8]) {
    std::fs::create_dir_all(dir).and_then(|()| std::fs::write(dir.join(FILE), log)).expect("written");
}

/// 五笔's `fcu` first 云 with no word before, as 0.7.3 learned every table's firsts, and 笔画's `z` first 好, as the
/// record in [dir].
pub fn record_of_073(dir: &Path) {
    written(dir, TYPED);
}

/// [record_of_073] as 0.7.3 had folded it since.
pub fn folded_record_of_073(dir: &Path) {
    written(dir, FOLDED);
}

/// 五笔's 山水 (`mmii`) and 水山 (`iimm`), each forgotten in pinyin too, 山山 forgotten and the user's 水水 deleted, as
/// 0.7.3 recorded it.
pub fn forgets_of_073(dir: &Path) {
    written(dir, FORGETS);
}

/// [record_of_073] with the 五笔 that learned it: [table], 86's or 98's.
pub fn record_of_073_in(dir: &Path, table: &str) {
    written(dir, if table == im::WUBI98 { TYPED_98 } else { TYPED });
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
