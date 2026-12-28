// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The clipboard panel and its folders, the address suggestions and the user's quick phrases for Android (the board crate's
//! `clip_folders`, `clipboard_pages`, `clipboard_chunks`, `clipboard_search`, `address_book`, `address_learning`, `address_suggestions`, the
//! host's `quickphrase_store`) through [crate::policy_door]: Kotlin's `RustClipboard.kt`, `RustAddress.kt` and
//! `RustQuickPhrases.kt`, which keep the files and the settings. The clipboard's search runs off the main thread on a
//! matcher that never changes, so it has natives of its own.

use jni_sys::{JNIEnv, jclass, jint, jintArray, jlong, jstring};
use std::collections::HashMap;
use std::ffi::c_void;
use youmo_board::address_book::{self as address, AddressBook, AddressField, AddressLists};
use youmo_board::address_learning::{AddressLearning, Left, Read};
use youmo_board::address_suggestions::suggest;
use youmo_board::clip_folders::{self, Chip, Target};
use youmo_board::clipboard_chunks::{self as chunks, Chunk, SwipePick};
use youmo_board::clipboard_kinds as kinds;
use youmo_board::clipboard_pages::{self as pages, ClipboardPage};
use youmo_board::clipboard_search::{self as search, ClipboardSearch};
use youmo_board::code_row;
use youmo_board::word_before;
use youmo_host::quickphrase_book::{QuickPhraseEntry, files};
use youmo_host::quickphrase_store::{QuickPhraseStore, Removed};

use crate::board_door::units;
use crate::board_touch_door::{boxed, release};
use crate::jni_door::method;
use crate::notice_door::Figures;
use crate::policy_door::{In, Out};
use crate::touch_door::{bind, guarded};

fn page(n: i64) -> ClipboardPage {
    if n == 0 { ClipboardPage::Recent } else { ClipboardPage::Favorites }
}

const FIELDS: [AddressField; 2] = [AddressField::Email, AddressField::Url];

impl In<'_> {
    fn size(&mut self) -> usize {
        self.number() as usize
    }

    fn own(&mut self) -> Vec<u16> {
        self.units().expect("a text")
    }

    fn book(&mut self) -> AddressBook {
        AddressBook::parse(&self.text(), &self.text())
    }

    fn lists(&mut self) -> AddressLists {
        AddressLists::parse(&self.text(), &self.text())
    }

    fn read(&mut self) -> Read {
        match (self.flag(), self.maybe()) {
            (false, _) => Read::Nothing,
            (_, None) => Read::TooLong,
            (_, Some(text)) => Read::Text(text),
        }
    }

    fn entry(&mut self) -> QuickPhraseEntry {
        let (key, content, note, folder) = (self.text(), self.text(), self.text(), self.text());
        QuickPhraseEntry { key, content, note, folder, ..Default::default() }.ticked(self.flag())
    }

    /// The two files as they are, `mine` a byte a unit.
    fn phrases(&mut self) -> QuickPhraseStore {
        let mine: Option<Vec<u8>> = self.units().map(|m| m.iter().map(|&b| b as u8).collect());
        QuickPhraseStore::read(mine.as_deref(), self.maybe().as_deref())
    }
}

impl Out {
    fn book(self, book: &AddressBook) -> Self {
        let o = self.text(&book.serialize_counts()).text(&book.serialize_addresses());
        o.all(&book.addresses, |o, a| o.number(a.count).text(&a.address))
    }

    fn left(self, left: Option<Left>) -> Self {
        match left {
            None => self.number(-1),
            Some(l) => self.number(l.field as i32).text(&l.text).text(&l.started),
        }
    }

    /// What is to be written: both files, or where only a time changed the second.
    fn phrases(self, changed: bool, mine: bool, all: &QuickPhraseStore) -> Self {
        let mine = (changed && mine).then(|| all.mine_text());
        self.maybe(mine.as_deref()).maybe(changed.then(|| all.used_text()).as_deref())
    }
}

/// The ops of the three files named above.
pub(crate) fn answer(op: jint, i: &mut In) -> Out {
    let o = Out::default();
    match op {
        140 => o.text(&search::letters(&i.text())),
        141 => {
            let (shown, at) = search::excerpt(&i.own(), &(i.size()..i.size()), i.size(), i.size());
            o.units(Some(&shown)).number(at.start as i32).number(at.end as i32)
        }
        142 => {
            let (page, listening) = (page(i.number()), i.flag());
            // each text's number, whether masked, and its place in the two lists together
            let mut at = 0;
            let mut list = || {
                i.many(|i| {
                    at += 1;
                    (i.number(), i.flag(), at - 1)
                })
            };
            let (recent, favorites) = (list(), list());
            o.all(pages::searched(page, listening, &recent, &favorites, |e| e.1, |e| e.0), |o, e| o.number(e.2))
        }
        143 => o.units(Some(&pages::excerpt(&i.own(), i.flag(), pages::EXCERPT_LINES, pages::EXCERPT_CHARS))),
        144 => o.all(chunks::han_runs(&i.own()), |o, run| o.units(Some(&run))),
        145 => {
            let text = i.own();
            let words: HashMap<_, _> = i.many(|i| (i.own(), i.many(In::size))).into_iter().collect();
            o.all(chunks::chunks(&text, &words), |o, c| o.number(c.start as i32).number(c.end as i32))
        }
        // 删除前一个词: the run to be split, then the units that go
        149 => match i.flag() {
            true => o.units(word_before::asks(&i.own()).as_deref()),
            false => {
                let before = i.own();
                let words: HashMap<_, _> = i.many(|i| (i.own(), i.many(In::size))).into_iter().collect();
                o.number(word_before::word_before(&before, &words).units as i32)
            }
        },
        146 => o.number(chunks::cut(&i.own(), i.size()).len() as i32),
        // the kinds of one entry by their bits
        148 => o.number(kinds::kinds(&i.own()).bits().into()),
        147 => {
            let (text, all): (_, Vec<Chunk>) = (i.own(), i.many(|i| i.size()..i.size()));
            o.units(Some(&chunks::join(&text, &all, &i.many(In::size))))
        }
        // an entry's menu in its order, each with whether a screen reader offers it
        560 => {
            let menu = pages::actions(page(i.number()), i.flag(), i.flag(), i.flag(), i.flag());
            o.all(menu, |o, a| o.flag(a.read_out()).number(a as i32))
        }
        561 => match files::clip_folder(&i.text()) {
            Ok(name) => o.maybe(None).text(&name),
            Err(why) => o.text(why),
        },
        562 => {
            let of = |o: Out, chip| match chip {
                Chip::All => o.number(0).text("").number(0),
                Chip::Folder(name) => o.number(1).text(&name).number(0),
                Chip::Kind(bit) => o.number(2).text("").number(bit.into()),
                Chip::New => o.number(3).text("").number(0),
            };
            o.all(clip_folders::chips(page(i.number()), &i.texts(), i.number() as u8), of)
        }
        563 => {
            let (folder, kind) = (i.text(), i.number() as u8);
            let (folder, kind) = clip_folders::kept(&folder, kind, &i.texts(), i.number() as u8);
            o.text(folder).number(kind.into())
        }
        564 => {
            let of = |o: Out, (target, on)| match target {
                Target::Out => o.number(0).text("").flag(on),
                Target::Folder(name) => o.number(1).text(&name).flag(on),
                Target::New => o.number(2).text("").flag(on),
            };
            o.all(clip_folders::targets(&i.texts(), i.maybe().as_deref()), of)
        }
        565 => o.all(clip_folders::folder_menu(&i.texts(), &i.text()), |o, a| o.number(a as i32)),
        // none where it stays
        566 => {
            let moved = clip_folders::moved(&i.texts(), &i.text(), i.number() as i32);
            o.all(moved.unwrap_or_default(), |o, f| o.text(&f))
        }
        567 => o.all(clip_folders::merged(&i.texts(), &i.texts()), |o, f| o.text(&f)),
        150 => {
            let lists = i.lists();
            let o = o.number(lists.email.len() as i32);
            o.all(lists.email.iter().chain(&lists.url), |o, s| o.text(s))
        }
        151 => o.maybe(address::email_entry(&i.text()).as_deref()),
        152 => o.maybe(address::url_entry(&i.text()).as_deref()),
        153..160 => {
            let mut book = i.book();
            match op {
                153 => {}
                154 => {
                    let (field, text, lists) = (FIELDS[i.size()], i.text(), i.lists());
                    book.left(field, &text, &lists, i.flag(), &i.text());
                }
                155 => book.forget(&i.text()),
                156 => book.forget_addresses(),
                _ => book.merge(&i.book()),
            }
            o.book(&book)
        }
        _ => changed(op, i),
    }
}

fn changed(op: jint, i: &mut In) -> Out {
    let (o, mut all) = (Out::default(), i.phrases());
    match op {
        160 => {
            let old = i.flag().then(|| i.entry());
            let put = all.put(old.as_ref(), i.entry(), i.number());
            o.phrases(put, true, &all)
        }
        161 => match all.remove(&i.entry()) {
            None => o.phrases(false, true, &all),
            Some(r) => {
                let o = o.phrases(true, true, &all).number(r.index as i32).text(&r.entry.key).text(&r.entry.content);
                o.text(&r.entry.note)
                    .text(&r.entry.folder)
                    .flag(r.entry.variables)
                    .maybe(r.used_at.map(|t| t.to_string()).as_deref())
            }
        },
        162 => {
            let (entry, index) = (i.entry(), i.size());
            let used_at = i.maybe().map(|t| t.parse().expect("a time"));
            let put = all.restore(Removed { entry, index, used_at });
            o.phrases(put, true, &all)
        }
        163 => {
            let used = all.mark_used(&i.entry(), i.number());
            o.phrases(used, false, &all)
        }
        164 => {
            let added = all.add_folder(&i.text());
            o.phrases(added, true, &all)
        }
        165 => {
            let renamed = all.rename_folder(&i.text(), &i.text());
            o.phrases(renamed, true, &all)
        }
        166 => {
            let moved = all.delete_folder(&i.text());
            o.phrases(moved.is_some(), true, &all).number(moved.map_or(-1, |n| n as i32))
        }
        _ => {
            let bytes: Vec<u8> = i.own().iter().map(|&b| b as u8).collect();
            let n = all.import(&bytes);
            let counts = [n.added, n.duplicates, n.too_long, n.bad_key, n.keyless, n.over_limit];
            o.phrases(n.changed, true, &all).all(counts, |o, c| o.number(c as i32))
        }
    }
}

/// What is asked in numbers alone.
pub(crate) fn worked(op: jint, f: &mut Figures) -> [f64; 6] {
    let one = |v: i32| [v.into(), 0.0, 0.0, 0.0, 0.0, 0.0];
    let on = |f: &mut Figures| page(f.int().into());
    match op {
        60 => {
            let (remembered, at_leave, copies) = (on(f), f.next() as i64, f.next() as i64);
            let (listening, back) = (f.flag(), f.int());
            let back = (back >= 0).then(|| page(back.into()));
            one(pages::opening(remembered, at_leave, copies, listening, back) as i32)
        }
        61 => one(pages::shows(on(f), f.flag(), f.flag()) as i32),
        62 => one(pages::favorites_empty(f.flag(), f.int()) as i32),
        63 => one(pages::returns_after_paste(f.flag(), f.flag()).into()),
        64 => one(pages::unfavorited(f.flag(), f.flag()) as i32),
        66 => one(chunks::starts_swipe(f.float(), f.float(), f.float()).map_or(-1, i32::from)),
        68 => one(pages::shows_enter(f.flag(), f.flag()).into()),
        69 => one(youmo_board::quick_list::opens(f.flag(), f.flag(), f.flag()).into()),
        70 => one(youmo_board::quick_list::closes(f.flag(), f.flag()).into()),
        // the code row's, asked as a finger moves
        71 => one(code_row::enlarged(f.flag(), f.flag(), f.flag(), f.int()).into()),
        72 => one(code_row::magnifier_top(f.int(), f.int(), f.int(), f.int(), f.int())),
        73 => one(code_row::magnifier_left(f.int(), f.int(), f.int())),
        74 => [code_row::ENLARGED_DP.into(), code_row::ENLARGED_TEXT.into(), 0.0, 0.0, 0.0, 0.0],
        75 => one(code_row::toolbar_fills(f.flag(), f.flag(), f.flag(), f.flag()).into()),
        76 => one(kinds::kept(f.int() as u8, f.int() as u8).into()),
        77 => [kinds::ROW_DP.into(), kinds::ROW_REACH_DP.into(), f64::from(kinds::row_stays(f.float())), 0.0, 0.0, 0.0],
        _ => one(chunks::scroll_direction(f.float(), (f.float(), f.float()), f.int(), f.int(), f.float())),
    }
}

/// What these keep between calls.
pub(crate) enum Kept {
    /// The lists, the book and its counts alone.
    Suggestions(AddressLists, AddressBook, AddressBook),
    Learning(AddressLearning),
    Sweep(SwipePick),
}

impl Kept {
    pub(crate) fn new(kind: jint, i: &mut In) -> Self {
        match kind {
            60 => {
                let (lists, book) = (i.lists(), i.book());
                let mut bare = book.clone();
                bare.forget_addresses();
                Self::Suggestions(lists, book, bare)
            }
            61 => Self::Learning(AddressLearning::default()),
            _ => Self::Sweep(SwipePick::new(i.size(), i.many(In::size), i.size())),
        }
    }

    pub(crate) fn call(&mut self, op: jint, i: &mut In) -> Out {
        let o = Out::default();
        match self {
            Self::Suggestions(lists, book, bare) => {
                let (field, before, after) = (FIELDS[i.size()], i.text(), i.text());
                let (habits, remembers) = (i.flag(), i.flag());
                let book = habits.then_some(if remembers { &*book } else { &*bare });
                o.all(suggest(field, &before, &after, lists, book, i.size()), |o, s| {
                    let o = o.text(&s.shown).text(&s.text).number(s.cursor as i32);
                    o.number(s.delete_before as i32).number(s.delete_after as i32)
                })
            }
            Self::Learning(learning) => {
                // what the field held since, as first and last read
                for read in i.many(In::read) {
                    learning.seen(read);
                }
                if op == 1 {
                    return o.left(learning.end(i.number() as i32));
                }
                let (name, field, read) = (i.text(), usize::try_from(i.number()).ok().map(|f| FIELDS[f]), i.read());
                o.left(learning.start(&name, field, read, i.number() as i32))
            }
            Self::Sweep(sweep) => o.all(sweep.to(i.number() as i32), |o, at| o.number(at as i32)),
        }
    }
}

/// `readings`: each character, how many syllables it has and their ids.
///
/// # Safety
/// As [crate::policy_door::ask].
unsafe extern "system" fn make(env: *mut JNIEnv, _: jclass, readings: jintArray) -> jlong {
    crate::error::hook_panics();
    // SAFETY: the array's own length, copied out before anything runs
    let all = unsafe {
        let mut all = vec![0; ((**env).v1_6.GetArrayLength)(env, readings) as usize];
        ((**env).v1_6.GetIntArrayRegion)(env, readings, 0, all.len() as jint, all.as_mut_ptr());
        all
    };
    let matcher = || {
        let (mut syllables, mut rest) = (HashMap::new(), &all[..]);
        while let [c, n, more @ ..] = rest {
            let (ids, next) = more.split_at(*n as usize);
            syllables.insert(*c as u32, ids.to_vec());
            rest = next;
        }
        boxed(ClipboardSearch::of(&syllables))
    };
    // SAFETY: as above
    unsafe { guarded(env, 0, matcher) }
}

/// Where the letters match, its start above its end; -1 for nowhere. On any thread.
///
/// # Safety
/// As [make]; [handle] [make]'s, not released before this returns.
unsafe extern "system" fn find(env: *mut JNIEnv, _: jclass, handle: jlong, text: jstring, letters: jstring) -> jlong {
    // SAFETY: as above
    unsafe {
        let (matcher, text, letters) =
            (&*(handle as usize as *const ClipboardSearch), units(env, text), units(env, letters));
        guarded(env, -1, || match matcher.find(&text, &String::from_utf16_lossy(&letters)) {
            Some(at) => (at.start as jlong) << 32 | at.end as jlong,
            None => -1,
        })
    }
}

/// # Safety
/// As [crate::touch_door::register].
pub(crate) unsafe fn register(env: *mut JNIEnv) -> bool {
    let natives = [
        method(b"make\0", b"([I)J\0", make as *mut c_void),
        method(b"find\0", b"(JLjava/lang/String;Ljava/lang/String;)J\0", find as *mut c_void),
        method(b"release\0", b"(J)V\0", release::<ClipboardSearch> as *mut c_void),
    ];
    // SAFETY: as above
    unsafe { bind(env, c"org/fcitx/fcitx5/android/engine/rs/RustClipboardSearch", &natives).is_some() }
}
