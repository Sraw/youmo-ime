// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! QuickPhraseMineTest (ime-core): quick input with the user's own entries, through the temp mode rig.

mod rig;

use std::collections::HashMap;
use std::sync::Arc;

use rig::Rig;
use youmo_engine::pinyin::NineKeyLetters;
use youmo_engine::runtime::keyboard::{self as kb, G14_FIRST};
use youmo_host::input_context::Capability;
use youmo_host::key::{KeyStates, KeySyms};
use youmo_host::quickphrase::QuickPhraseHooks;
use youmo_host::quickphrase_book::{QuickPhraseBook, QuickPhraseEntry as E, excerpt};
use youmo_host::quickphrase_table::{PkgDataDir, QuickPhraseTable};
use youmo_host::temp_mode::{TempMode, temp_keys};

struct Mem;

impl PkgDataDir for Mem {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        (path == "data/quickphrase.d/t.mb").then(|| "ghost 👻\n".as_bytes().to_vec())
    }
    fn list(&self, _: &str) -> Vec<String> {
        vec!["t.mb".into()]
    }
}

fn built_in() -> QuickPhraseTable {
    QuickPhraseTable::load(&[&Mem])
}

fn gh() -> E {
    E::new("gh", "https://github.com/Sraw/youmo-ime/releases/latest")
}

fn addr() -> E {
    E::new("addr", "北京市海淀区\n3 号楼 502")
}

fn hooks() -> QuickPhraseHooks {
    QuickPhraseHooks { now: Box::new(|| 100), ..QuickPhraseHooks::default() }
}

fn book_of(mine: Vec<E>) -> Arc<QuickPhraseBook> {
    Arc::new(QuickPhraseBook::new(built_in(), mine, HashMap::new()))
}

fn rig_of(book: &Arc<QuickPhraseBook>) -> Rig {
    Rig::new(book.clone(), None, hooks())
}

fn open(r: &mut Rig) {
    r.press_with(temp_keys::GRAVE, KeyStates::SUPER);
}

fn send(r: &mut Rig, code_point: i32) {
    r.press(KeySyms::from_unicode(code_point));
}

fn v(s: &[&str]) -> Vec<String> {
    s.iter().map(|x| x.to_string()).collect()
}

#[test]
fn nothing_typed_lists_mine_then_add_with_nothing_lit() {
    let book = book_of(vec![gh(), addr()]);
    let mut r = rig_of(&book);
    open(&mut r);
    let gh_shown = excerpt::of(&gh().content, excerpt::WIDTH);
    assert_eq!(vec![gh_shown.clone(), "北京市海淀区⏎".into(), "+ Add".into()], r.page());
    assert!(gh_shown.ends_with(excerpt::ELLIPSIS));
    assert_eq!(v(&["gh", "addr", ""]), r.comments());
    assert_eq!(-1, r.list().unwrap().cursor_index());
    assert_eq!("Quick Phrase: ", r.aux());
    assert!(r.panel.quick_phrase);
    // ＋添加 is no entry; the others are
    assert!(r.quick_phrase.entry_at(&r.ic, 2).is_none());
    assert_eq!(addr(), r.quick_phrase.entry_at(&r.ic, 1).unwrap().entry());
}

// the old #wz百度 and #wz新浪 are #wz with two notes, both found by #wz; an all-Chinese old key is found by none
#[test]
fn notes_show_beside_the_content_and_a_keyless_one_is_listed_but_never_found() {
    let baidu = E::noted("#wz", "www.baidu.com", "百度").filed("网址");
    let sina = E::noted("#wz", "www.sina.com.cn", "新浪");
    let home = E::noted("", "北京市海淀区", "地址");
    let noted = book_of(vec![baidu.clone(), sina.clone(), home.clone()]);
    let mut r = rig_of(&noted);
    open(&mut r);
    assert_eq!(v(&["www.baidu.com", "www.sina.com.cn", "北京市海淀区", "+ Add"]), r.page());
    assert_eq!(v(&["百度", "新浪", "地址", ""]), r.comments());
    r.type_text("#wz");
    assert_eq!(v(&["www.baidu.com", "www.sina.com.cn"]), r.page());
    assert_eq!(v(&["百度", "新浪"]), r.comments());
    r.tap(1);
    assert_eq!(v(&["www.sina.com.cn"]), r.commits());
    // its use kept with its note, so the right one of the two goes first
    assert_eq!(vec![(sina.clone(), 100)], r.used);
    assert_eq!(vec![sina, baidu, home], noted.mine());
    // the note is no key: 百度's letters find nothing of mine
    open(&mut r);
    r.type_text("bd");
    let size = r.list().map_or(0, |l| l.size());
    assert!((0..size).all(|i| !r.quick_phrase.entry_at(&r.ic, i as usize).is_some_and(|f| f.mine)));
}

#[test]
fn space_with_nothing_typed_leaves_and_types_a_space() {
    let book = book_of(vec![gh(), addr()]);
    let mut r = rig_of(&book);
    open(&mut r);
    r.press(KeySyms::SPACE);
    assert_eq!(v(&[" "]), r.commits());
    assert!(!r.quick_phrase.is_active(&r.ic));
    assert!(r.used.is_empty());
}

#[test]
fn a_digit_with_nothing_typed_is_typed_not_picked() {
    let book = book_of(vec![gh(), addr()]);
    let mut r = rig_of(&book);
    open(&mut r);
    r.type_text("1");
    assert_eq!("1", r.preedit());
    assert!(r.commits().is_empty());
}

// @Uat("QU-23")
#[test]
fn tapping_mine_commits_it_whole_as_it_is_and_puts_it_first() {
    let book = book_of(vec![gh(), addr()]);
    let mut r = rig_of(&book);
    open(&mut r);
    r.tap(1);
    assert_eq!(v(&[&addr().content]), r.commits());
    assert_eq!(v(&[&addr().content]), r.as_is);
    assert_eq!(vec![(addr(), 100)], r.used);
    assert_eq!(vec![addr(), gh()], book.mine());
    // the built-in ones through the filters, as before; their use not kept
    open(&mut r);
    r.type_text("gho");
    r.press(KeySyms::SPACE);
    assert_eq!(v(&[&addr().content, "👻"]), r.commits());
    assert_eq!(v(&[&addr().content]), r.as_is);
    assert_eq!(1, r.used.len());
}

#[test]
fn in_a_password_field_mine_commits_but_its_use_is_not_kept() {
    // a shown password and a field asking for no learning are both sensitive ones
    for (field, kept) in [(Capability::PASSWORD, false), (Capability::SENSITIVE, false), (Capability::URL, true)] {
        let book = book_of(vec![gh(), addr()]);
        let mut r = rig_of(&book);
        r.ic.capabilities = field;
        open(&mut r);
        r.tap(1);
        assert_eq!(v(&[&addr().content]), r.commits());
        assert_eq!(!r.used.is_empty(), kept, "{field}");
        assert_eq!(if kept { vec![addr(), gh()] } else { vec![gh(), addr()] }, book.mine());
    }
}

// an entry deleted from its card goes from the list at once, what is typed kept
// @Uat("QU-17")
#[test]
fn refreshed_after_a_reload_the_list_is_the_new_books() {
    let book = book_of(vec![gh(), addr()]);
    let mut r = rig_of(&book);
    open(&mut r);
    r.reload(book_of(vec![gh()]));
    let gh_shown = excerpt::of(&gh().content, excerpt::WIDTH);
    assert_eq!(vec![gh_shown.clone(), "北京市海淀区⏎".into(), "+ Add".into()], r.page());
    r.refresh();
    assert_eq!(vec![gh_shown, "+ Add".into()], r.page());
    r.type_text("g");
    r.reload(book_of(vec![]));
    r.refresh();
    assert_eq!("g", r.preedit());
    assert_eq!(v(&["ghost"]), r.comments());
    // off, nothing is shown
    r.press(KeySyms::ESCAPE);
    r.refresh();
    assert!(!r.quick_phrase.is_active(&r.ic));
    assert!(r.page().is_empty());
}

// the page a deletion leaves the list on, and the one lit
// @Uat("QU-17")
#[test]
fn refreshed_after_a_deletion_the_list_stays_on_its_page_or_its_new_last() {
    let mine = |n: usize| (0..n).map(|i| E::new("k", &format!("text {i}"))).collect::<Vec<_>>();
    // why, how many of mine, what is typed, the one deleted on the second page, the page left shown, the one lit in it
    type Row = (&'static str, usize, &'static str, usize, &'static [&'static str], i32);
    let rows: [Row; 4] = [
        ("one of several on it", 8, "", 6, &["text 5", "text 7", "+ Add"], -1),
        ("its only one, ＋添加 left there", 6, "", 5, &["+ Add"], -1),
        ("one of several found", 8, "k", 6, &["text 5", "text 7"], 0),
        (
            "the only one found on it: the page before, its last lit",
            6,
            "k",
            5,
            &["text 0", "text 1", "text 2", "text 3", "text 4"],
            4,
        ),
    ];
    let mut failed = Vec::new();
    for (why, n, typed, deleted, page, lit) in rows {
        let mut r = rig_of(&book_of(mine(n)));
        open(&mut r);
        if !typed.is_empty() {
            r.type_text(typed);
        }
        r.press(temp_keys::NEXT_PAGE.sym);
        let before = r.list().unwrap().current_page();
        let mut left = mine(n);
        left.remove(deleted);
        r.reload(book_of(left));
        r.refresh();
        let now = (before, r.page(), r.list().unwrap().cursor_index());
        if now != (1, v(page), lit) {
            failed.push(format!("{why}: {now:?}"));
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn add_leaves_and_asks_the_app() {
    let book = book_of(vec![gh(), addr()]);
    let mut r = rig_of(&book);
    open(&mut r);
    r.tap(2);
    assert_eq!(1, r.added);
    assert!(!r.quick_phrase.is_active(&r.ic));
    assert!(r.commits().is_empty());
}

#[test]
fn habits_off_show_none_of_mine() {
    let book = book_of(vec![gh(), addr()]);
    let mut r = rig_of(&book);
    r.quick_phrase.hooks.with_mine = false;
    open(&mut r);
    assert!(r.page().is_empty());
    assert_eq!("Quick Phrase: ", r.aux());
    r.type_text("gh");
    assert_eq!(v(&["👻"]), r.page());
}

#[test]
fn none_of_mine_yet_shows_the_hint_and_add() {
    let mut r = rig_of(&book_of(vec![]));
    open(&mut r);
    assert_eq!("Quick Phrase: type a key, or tap + Add for your own", r.aux());
    assert_eq!(v(&["+ Add"]), r.page());
}

#[test]
fn the_nine_keys_find_a_key_by_its_letters_showing_digits() {
    let book = book_of(vec![gh(), addr()]);
    let mut r = rig_of(&book);
    open(&mut r);
    send(&mut r, kb::pinyin_nine_key(b'4' as u16));
    send(&mut r, kb::pinyin_nine_key(b'4' as u16));
    assert_eq!("44", r.preedit());
    assert_eq!(v(&["gh", "ghost"]), r.comments());
    // digits typed select nothing; Space commits the first
    r.press(KeySyms::SPACE);
    assert_eq!(v(&[&gh().content]), r.commits());
    // the user's letters: 4 no longer has g
    r.quick_phrase.hooks.nine_keys = NineKeyLetters::of(&["abcg", "def", "hi", "jkl", "mno", "pqrs", "tuv", "wxyz"]);
    open(&mut r);
    send(&mut r, kb::pinyin_nine_key(b'2' as u16));
    send(&mut r, kb::pinyin_nine_key(b'4' as u16));
    assert_eq!(v(&["gh", "ghost"]), r.comments());
}

fn g14_code(first: char) -> u16 {
    (G14_FIRST + (first as i32 - 'a' as i32)) as u16
}

#[test]
fn the_14_keys_find_by_the_whole_key_and_backspace_keeps_step() {
    let book = book_of(vec![gh(), addr()]);
    let mut r = rig_of(&book);
    open(&mut r);
    send(&mut r, kb::tap_key(g14_code('g'), 0.9));
    send(&mut r, kb::tap_key(g14_code('g'), 0.1));
    assert_eq!("hg", r.preedit());
    assert_eq!(v(&["gh", "ghost"]), r.comments());
    r.press(KeySyms::BACKSPACE);
    r.type_text("x");
    assert_eq!("hx", r.preedit());
    assert!(r.page().is_empty());
    r.press(KeySyms::BACKSPACE);
    r.type_text("h");
    assert_eq!(v(&["gh", "ghost"]), r.comments());
    // the cursor moved back: Delete takes the key after it
    r.press(temp_keys::HOME);
    r.press(KeySyms::DELETE);
    assert_eq!("h", r.preedit());
    assert!(r.page().is_empty());
}

#[test]
fn typing_case_aside_finds_mine() {
    let book = book_of(vec![gh(), addr()]);
    let mut r = rig_of(&book);
    open(&mut r);
    r.type_text("ADD");
    assert_eq!(v(&["北京市海淀区⏎"]), r.page());
    r.press(KeySyms::SPACE);
    assert_eq!(v(&[&addr().content]), r.as_is);
}

#[test]
fn the_open_list_is_turned_through_its_folders_and_round() {
    let of = |key: &str, folder: &str| E { folder: folder.into(), ..E::new(key, key) };
    let mine = vec![of("a", "工作"), of("b", ""), of("c", "聊天"), of("d", "工作")];
    let mut r = rig_of(&book_of(mine.clone()));
    r.turn_folder(true);
    assert!(r.list().is_none(), "not open");
    open(&mut r);
    let mut seen = Vec::new();
    for _ in 0..4 {
        r.turn_folder(true);
        seen.push((r.quick_phrase.list_folder(&r.ic), r.page().join(" ")));
    }
    let some = |f: &str| Some(f.to_owned());
    let all = (None, "a b c d + Add".to_owned());
    let work = (some("工作"), "a d + Add".to_owned());
    assert_eq!(seen, [(some(""), "b + Add".into()), work.clone(), (some("聊天"), "c + Add".into()), all.clone()]);
    r.turn_folder(false);
    r.turn_folder(false);
    assert_eq!((r.quick_phrase.list_folder(&r.ic), r.page().join(" ")), work);
    // a key finds in all of them, and its arrows are its own
    send(&mut r, 'c' as i32);
    r.turn_folder(true);
    assert_eq!(r.page(), ["c"]);
    r.press(KeySyms::ESCAPE);
    open(&mut r);
    assert_eq!((r.quick_phrase.list_folder(&r.ic), r.page().join(" ")), all, "opened anew on all");
    r.turn_folder(true);
    r.reload(book_of(vec![mine[0].clone(), mine[2].clone()]));
    r.refresh();
    assert_eq!((r.quick_phrase.list_folder(&r.ic), r.page().join(" ")), (None, "a c + Add".into()), "its last is gone");
    r.turn_folder(true);
    r.press(temp_keys::NEXT_CANDIDATE.sym);
    r.press(KeySyms::SPACE);
    assert_eq!(r.as_is, ["a"]);
}
