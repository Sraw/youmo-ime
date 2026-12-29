// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What an input method held goes as it is left: an iOS keyboard over 77 MB on an iPhone 11 is killed, and HarmonyOS's
//! types by the same Typist. Here, as counting the memory takes an allocator, which youmo-typist (no unsafe) cannot have.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::path::Path;
use std::time::Duration;
use youmo_engine::runtime::im;
use youmo_pack::testing::{scratch, stored_zip};
use youmo_typist::typist::{Key, Typist};

struct Counting;

// each thread's: a test's own, whatever runs beside it
thread_local! {
    static HELD: Cell<isize> = const { Cell::new(0) };
}

// SAFETY: the system's own, counted
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let _ = HELD.try_with(|h| h.set(h.get() + l.size() as isize));
        unsafe { System.alloc(l) }
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        let _ = HELD.try_with(|h| h.set(h.get() - l.size() as isize));
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

#[test]
fn a_method_left_holds_no_memory() {
    let parity = Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity");
    let read = |p: &str| std::fs::read(parity.join(p)).unwrap();
    let files = [
        ("manifest.json", b"{}".to_vec()),
        ("engine/pinyin.data", read("fixture.data")),
        ("engine/table/cj.data", read("engine/files/engine/table/cj.data")),
        ("engine/table/wbx.data", read("engine/files/engine/table/wbx.data")),
        ("engine/stroke.data", read("engine/files/engine/stroke.data")),
    ];
    let pack = scratch("left-method").join("text.youmopack");
    std::fs::write(&pack, stored_zip(&files.each_ref().map(|(n, b)| (*n, &b[..])))).unwrap();
    let mut t = Typist::open(&pack, None, 0, Duration::ZERO).unwrap();
    let mut visit = |method: &str, keys: &str| {
        let before = HELD.get();
        t.set_method(method, true).unwrap();
        keys.chars().for_each(|c| drop(t.key(Key::Char(c), true).unwrap()));
        let there = HELD.get();
        t.set_method(im::PINYIN, true).unwrap();
        (there - before, HELD.get() - before)
    };
    visit(im::WUBI, "a");
    for (method, keys) in [(im::WUBI, "a"), (im::CANGJIE, "c"), (im::STROKE, "h"), (im::SHUANGPIN, "ni")] {
        let (there, after) = visit(method, keys);
        assert!(there > 0 && after < there / 4, "{method}: {there} bytes in it, {after} once left");
    }
}
