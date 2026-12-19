// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 逐字打出后给出组词: what typing characters one at a time offers, and what a tap on it does.

use super::*;

fn spaced() -> TableOptions {
    TableOptions { space_picks_prediction: true, order_by_use: false, ..TableOptions::wubi() }
}

// 汪 ig, 小 ih and a character 联想 follows at je: 事 brings 亇, 亇 brings 九乽亻乒
fn followed() -> Dictionary {
    dictionary(&["ig 汪", "iggg 汪", "ih 小", "ihty 小", "je 事", "jeee 事", "iije 水暖", "ihjx 尖"])
}

// @Uat("TBL-11i")
#[test]
fn a_space_takes_the_word_drawn_first_after_a_remembered_word_and_after_its_undo() {
    // the last character picked by a space, or committed by its own code
    for keys in ["ig ih je ", "ig ih je"] {
        let typist = Typist::new();
        let mut t = typist.session(&followed(), spaced());
        let offer = t.keys(keys).word_offer.expect("an offer");
        t.wait(1000);
        let tapped = t.remember(&offer, "汪小事");
        assert_eq!(
            (lossy(&tapped.commit), tapped.predicting, marks(&tapped)),
            ("汪小事".into(), true, (0, true)),
            "{keys}"
        );
        assert_eq!(typist.remembered(), [("iije".into(), "汪小事".into())], "{keys}");
        t.wait(1000);
        assert_eq!(marks(&t.unremember("汪小事", "iije")), (0, true), "{keys}");
        t.wait(1000);
        assert_eq!(lossy(&t.act(Action::key(b' ' as u16)).commit), "亇", "{keys}");
    }
}

#[test]
fn a_tapped_offer_is_the_users_word_everywhere_and_its_undo_takes_it_back_unburied() {
    let typist = Typist::new();
    let mut parts = typist.parts(&followed(), spaced());
    parts.language.as_mut().unwrap().pinyin = Box::new(|_| Some(u16s("wang xiao shi")));
    let mut t = typist.with(&followed(), parts);
    let offer = t.keys("ig ih je ").word_offer.expect("an offer");
    t.wait(1000);
    assert_eq!(lossy(&t.remember(&offer, "汪小事").commit), "汪小事");
    let mine =
        |typist: &Typist| typist.log.lock().unwrap().state().mine.get(&u16s("汪小事")).map(|m| lossy(&m.reading));
    assert_eq!(mine(&typist).as_deref(), Some("wang xiao shi"));
    assert!(typist.remembered().is_empty(), "no table's own copy");
    t.wait(1000);
    t.unremember("汪小事", "iije");
    assert_eq!(mine(&typist), None);
    assert!(!t.session.habits().buried(&u16s("汪小事")));
}

const ENTRIES: [&str; 17] = [
    "ig 汪",
    "iggg 汪",
    "ih 小",
    "ihty 小",
    "je 明",
    "jeee 明",
    "iije 水暖",
    "ihjx 尖",
    "sb 李",
    "sbbb 李",
    "aa 工",
    "aaaa 工",
    "ua 的",
    "uaaa 的",
    "g 高",
    "g 歌",
    "igih 汪小",
];

// 汪 小 明, each by its 简码 and a space
const THREE: &str = "ig ih je ";

fn offered(s: &Snapshot) -> Vec<String> {
    s.word_offer.iter().flat_map(|o| &o.words).map(|w| lossy(&w.text)).collect()
}

fn field(before: &str, started: bool, said: bool) -> Action {
    Action::Context(Context { started, said, ..Context::of(u16s(before)) })
}

#[test]
fn what_ends_a_run_or_is_no_word_is_not_offered() {
    type Typed = fn(&mut Typing) -> Snapshot;
    let rows: Vec<(&str, Typed, &[&str])> = vec![
        ("a run offers its whole and its last two", |t| t.keys(THREE), &["汪小明", "小明"]),
        ("one character is no word", |t| t.keys("ig "), &[]),
        ("a mark ends the run: 明 committed by it is not offered", |t| t.keys("ig ih je,"), &[]),
        ("a space the app typed ends it", |t| t.keys("ig  ih je "), &["小明"]),
        ("a word the table has", |t| t.keys("ig ih "), &[]),
        ("a run starting with a function word offers its last two", |t| t.keys("ua ih je "), &["小明"]),
        ("the same character over and over", |t| t.keys("aa aa "), &[]),
        ("its prefix leads nowhere longer", |t| t.keys("sb je "), &["李明"]),
        ("a capital letter ends it", |t| t.keys("ig ih A je "), &[]),
        (
            "Enter ends it",
            |t| {
                t.keys("ig ih ");
                t.act(Action::CommitRaw);
                t.keys("je ")
            },
            &[],
        ),
        (
            "a character deleted, another in its place",
            |t| {
                t.keys("ig ih aa ");
                t.delete(1);
                t.keys("je ")
            },
            &["汪小明", "小明"],
        ),
        (
            "a glided code ends it, by a space",
            |t| {
                t.glided("ig");
                t.keys(" ih je ")
            },
            &["小明"],
        ),
        (
            "a code glided in part ends it too",
            |t| {
                t.glided("i");
                t.keys("g ih je ")
            },
            &["小明"],
        ),
        (
            "a glided code topped by a tapped key ends it",
            |t| {
                t.glided("ih");
                t.keys("ig je ")
            },
            &["汪明"],
        ),
        ("the same tapped goes on", |t| t.keys("ih ig je "), &["小汪明", "汪明"]),
        (
            "a tapped code topped by a glided key goes on",
            |t| {
                t.keys("ig ih");
                assert_eq!(lossy(&t.glided("g").commit), "小");
                assert!(t.act(Action::Backspace).handled);
                t.keys("je ")
            },
            &["汪小明", "小明"],
        ),
        (
            "a Backspace after a key the app took may delete anything",
            |t| {
                t.keys("ig ,ih aa ");
                t.delete(1);
                t.keys("je ")
            },
            &[],
        ),
        (
            "the field does not read: a tap could not be checked",
            |t| {
                t.act(field("", true, false));
                t.keys(THREE)
            },
            &[],
        ),
        (
            "the cursor moved between",
            |t| {
                t.keys("ig ");
                t.act(field("汪", false, true));
                t.keys("ih je ")
            },
            &["小明"],
        ),
    ];
    let table = dictionary(&ENTRIES);
    agree(rows.into_iter().map(|(why, typed, expected)| {
        let mut t = Typist::new().session(&table, TableOptions::wubi());
        (why, offered(&typed(&mut t)), expected.iter().map(|t| t.to_string()).collect())
    }));
    let off = TableOptions { offer_words: false, ..TableOptions::wubi() };
    assert_eq!(offered(&Typist::new().session(&table, off).keys(THREE)).len(), 0);
}

#[test]
fn a_word_its_table_would_not_type_is_not_offered() {
    let cangjie = "header.键码=abcdefghijklmnopqrstuvwxyz\nheader.码长=5\n";
    let erbi = format!("header.键码=abcdefghijklmnopqrstuvwxyz;\nheader.码长=4\n{RULES}");
    let rows: Vec<(&str, Dictionary, TableOptions, &str, &[&str])> = vec![
        ("no 组词规则", made(cangjie, &["ig 汪", "ih 小", "je 明"]), TableOptions::cangjie(), THREE, &[]),
        (
            "the table has it under a shorter code",
            dictionary(&["ig 汪", "ih 小", "je 明", "iij 汪小明", "iije 水暖", "ihjx 尖"]),
            TableOptions::wubi(),
            THREE,
            &["小明"],
        ),
        (
            "a lone shorter code commits first",
            dictionary(&["ig 汪", "ih 小", "igi 江"]),
            TableOptions::wubi(),
            "ig ih ",
            &[],
        ),
        (
            "a code shorter than the table's whole ones",
            dictionary(&["i 汪", "h 小"]),
            TableOptions::wubi(),
            "i h ",
            &[],
        ),
        (
            "its rules code it shorter than that",
            made("header.键码=hixy\nheader.码长=4\nrule.e2=p11+p21\n", &["ix 汪", "hx 小", "ihy 尖"]),
            TableOptions::wubi(),
            "ix hx ",
            &[],
        ),
        (
            "二笔's ; is a key of its codes and ends no run",
            made(&erbi, &["w; 汪", "w;aa 汪", "cx 小", "cxaa 小", "m; 明", "m;aa 明"]),
            TableOptions::erbi(),
            "w; cx m; ",
            &["汪小明", "小明"],
        ),
    ];
    agree(rows.into_iter().map(|(why, table, options, keys, expected)| {
        let s = Typist::new().session(&table, options).keys(keys);
        (why, offered(&s), expected.iter().map(|t| t.to_string()).collect())
    }));
}

#[test]
fn a_word_blocked_under_its_code_is_not_offered() {
    let typist = Typist::new();
    let mut t = typist.session(&dictionary(&ENTRIES), TableOptions::wubi());
    typist.habits.block_under(&Code::new(kinds::table(&u16s("wubi")), u16s("iije")), &u16s("汪小明"), true);
    assert_eq!(offered(&t.keys(THREE)), ["小明"]);
}

#[test]
fn an_offer_seen_and_left_is_not_made_again_in_its_field() {
    type Goes = fn(&mut Typing, i32);
    let rows: Vec<(&str, Goes, bool)> = vec![
        (
            "seen, then the next key",
            |t, id| {
                t.act(Action::OfferShown(id));
                t.keys(",");
            },
            false,
        ),
        (
            "seen, then the cursor moved",
            |t, id| {
                t.act(Action::OfferShown(id));
                t.act(field("汪小明", false, true));
            },
            false,
        ),
        (
            "seen, then another field",
            |t, id| {
                t.act(Action::OfferShown(id));
                t.act(field("", true, true));
            },
            true,
        ),
        (
            "gone before it was seen",
            |t, _| {
                t.keys(",");
            },
            true,
        ),
        (
            "an older offer seen, not this one",
            |t, id| {
                t.act(Action::OfferShown(id - 1));
                t.keys(",");
            },
            true,
        ),
        (
            "seen, left and the next one only flashed",
            |t, id| {
                t.act(Action::OfferShown(id));
                t.keys(",");
                t.keys("sb je ");
                t.keys(",");
                assert_eq!(offered(&t.keys("sb je ")), ["李明"]);
            },
            false,
        ),
    ];
    let table = dictionary(&ENTRIES);
    agree(rows.into_iter().map(|(why, goes, again)| {
        let mut t = Typist::new().session(&table, TableOptions::wubi());
        let id = t.keys(THREE).word_offer.expect("an offer").id;
        goes(&mut t, id);
        t.keys(",");
        (why, offered(&t.keys(THREE)).contains(&"汪小明".to_string()), again)
    }));
}

fn remember_at(id: i32, index: i32, before: &str) -> Action {
    Action::Remember { id, index, before: u16s(before) }
}

#[test]
fn a_tap_that_no_longer_fits_the_field_does_nothing() {
    type Tap = fn(&mut Typing, i32) -> Snapshot;
    let rows: Vec<(&str, Tap)> = vec![
        ("another offer's id", |t, id| t.act(remember_at(id + 1, 0, "汪小明"))),
        ("the field no longer ends with the word", |t, id| t.act(remember_at(id, 0, "汪小"))),
        ("no such word", |t, id| t.act(remember_at(id, 5, "汪小明"))),
    ];
    let table = dictionary(&ENTRIES);
    agree(rows.into_iter().map(|(why, tap)| {
        let typist = Typist::new();
        let mut t = typist.session(&table, TableOptions::wubi());
        let id = t.keys(THREE).word_offer.expect("an offer").id;
        (why, (lossy(&tap(&mut t, id).commit), typist.remembered()), (String::new(), vec![]))
    }));
}

#[test]
fn after_a_key_the_app_took_the_text_read_as_tapped_decides() {
    let table = dictionary(&ENTRIES);
    for (before, deletes, kept) in [("汪，小", 0, 0), ("汪，小明", 2, 1)] {
        let typist = Typist::new();
        let mut t = typist.session(&table, TableOptions::wubi());
        t.keys("ig ,");
        let s = t.keys("ih je ");
        assert_eq!(offered(&s), ["小明"]);
        assert_eq!(t.remember(&s.word_offer.unwrap(), before).delete_before, deletes, "{before}");
        assert_eq!(typist.remembered().len(), kept, "{before}");
    }
}

#[test]
fn a_tapped_word_replaces_its_characters_and_is_typed_by_its_code_after_the_tables_own() {
    let typist = Typist::new();
    let mut t = typist.session(&dictionary(&ENTRIES), TableOptions::wubi());
    let offer = t.keys(THREE).word_offer.expect("an offer");
    let s = t.remember(&offer, "她叫汪小明");
    assert_eq!((lossy(&s.commit), s.delete_before, s.remembered), ("汪小明".into(), 3, Some(offer.words[0].clone())));
    t.keys(",");
    let typed = t.keys("iije");
    assert_eq!((typed.commit.len(), texts(&typed.candidates)), (0, vec!["水暖".into(), "汪小明".into()]));
    assert_eq!(texts(&t.act(Action::Forget(1)).candidates), ["水暖"]);
    assert!(typist.remembered().is_empty());
}

#[test]
fn a_tap_is_undone_by_its_notice_or_by_deleting_the_whole_word() {
    type Undo = fn(&mut Typing, &mut Typing);
    let table = dictionary(&ENTRIES);
    let rows: Vec<(&str, Undo, usize, i32)> = vec![
        (
            "a part deleted: kept",
            |t, _| {
                t.delete(1);
                t.keys(",");
            },
            1,
            1,
        ),
        (
            "all of it deleted",
            |t, _| {
                t.delete(3);
                t.act(Action::Ink { piece: -1, reading: None });
            },
            0,
            0,
        ),
        ("the notice's 撤销", |t, _| assert!(t.unremember("汪小明", "iije").commit.is_empty()), 0, 0),
        (
            "the 撤销 in a session made anew",
            |_, anew| {
                anew.unremember("汪小明", "iije");
            },
            0,
            0,
        ),
    ];
    agree(rows.into_iter().map(|(why, undo, kept, uses)| {
        let typist = Typist::new();
        let parts = typist.parts(&table, TableOptions::wubi());
        let anew = TableParts { saved: parts.saved.clone(), ..typist.parts(&table, TableOptions::wubi()) };
        let (mut t, mut anew) = (typist.with(&table, parts), typist.with(&table, anew));
        let offer = t.keys(THREE).word_offer.expect("an offer");
        t.remember(&offer, "汪小明");
        assert_eq!(typist.uses("iije", "汪小明"), 1);
        undo(&mut t, &mut anew);
        (why, (typist.remembered().len(), typist.uses("iije", "汪小明")), (kept, uses))
    }));
}

#[test]
fn a_tap_off_the_bar_counts_for_the_space_only_if_it_wrote() {
    // 亇 follows 事, 九 亇
    let table = dictionary(&[
        "ig 汪",
        "iggg 汪",
        "ih 小",
        "ihty 小",
        "je 事",
        "jeee 事",
        "kk 亇",
        "kkkk 亇",
        "iije 水暖",
        "jekk 水",
    ]);
    let space = |t: &mut Typing| t.act(Action::key(b' ' as u16));
    let mut t = Typist::new().session(&table, spaced());
    let offer = t.keys(THREE).word_offer.expect("an offer");
    t.wait(1000);
    assert_eq!(lossy(&space(&mut t).commit), "亇");
    t.wait(1000);
    // the offer gone: nothing written, so the space after the one that took 亇 is a space
    let stale = t.remember(&offer, "汪小事亇");
    assert_eq!((stale.commit.len(), stale.space_picks), (0, -1));
    t.wait(1000);
    assert!(!space(&mut t).handled);

    // one that writes is an act after the space: the next space takes again
    let mut t = Typist::new().session(&table, spaced());
    t.keys(THREE);
    t.wait(1000);
    let offer = space(&mut t).word_offer.expect("亇 goes on the run");
    assert_eq!(lossy(&offer.words[0].text), "汪小事亇");
    t.wait(1000);
    assert_eq!(t.remember(&offer, "汪小事亇").space_picks, 0);
}
