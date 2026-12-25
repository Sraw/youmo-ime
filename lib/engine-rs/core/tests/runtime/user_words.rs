// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The words the user adds, makes and blocks, as the settings list them.

use crate::small::*;
use std::sync::atomic::Ordering::SeqCst;
use youmo_engine::learn::control::backup_ops::BackupOp;
use youmo_engine::learn::control::learning_control::TakenBack;
use youmo_engine::learn::control::learning_op::{BlockScope, CandidateAct, LearningOp, LearningResult, MenuItem};
use youmo_engine::runtime::im::{ENGLISH, SHUANGPIN, T9};
use youmo_engine::runtime::keyboard::event;
use youmo_engine::runtime::word_import::Imported;
use youmo_engine::runtime::{Engines, UserWordKind};
use youmo_engine::session::Offer;
use youmo_engine::text::u16s;
use youmo_engine::user::word_list_files::{ENGLISH_BLOCK_MARK, EXPORT_MARK};

use UserWordKind::{Added, Blocked, Learned};

fn world() -> World {
    World::of(
        Pinyin::new()
            .word("你", -2.0, "ni")
            .word("拟", -3.0, "ni")
            .word("好", -2.5, "hao")
            .after("好", "拟", -0.5)
            .scored("行", -2.0)
            .read("行", "xing", 0.0)
            .read("行", "hang", 0.0)
            .word("航", -3.0, "hang")
            .word("星", -3.0, "xing")
            .scored("你好拟", -3.0)
            .scored("iPhone", -5.0)
            .read("iPhone", "I P H O N E", 0.0),
    )
}

/// Every word of the user's, `text pinyin` by its kind.
fn all(e: &mut Engines<'_>) -> Vec<(String, UserWordKind)> {
    e.all_user_words().iter().map(|w| (format!("{} {}", text(&w.text), text(&w.pinyin)), w.kind)).collect()
}

fn one(word: &str, kind: UserWordKind) -> Vec<(String, UserWordKind)> {
    vec![(word.into(), kind)]
}

fn offers(e: &mut Engines<'_>, im: &str, keys: &str, word: &str) -> bool {
    let found = e.afresh(im, keys).contains(&word.to_string());
    e.reset(im);
    found
}

/// 拟 then 好, over the decoder's 你好.
fn put_together(e: &mut Engines<'_>) {
    e.afresh(PINYIN, "nihao");
    e.pick(PINYIN, "拟");
    e.press(PINYIN, event::PICK, 0);
    e.reset(PINYIN);
}

fn import(e: &mut Engines<'_>, lines: &[&str]) -> Imported {
    e.import_words(&lines.iter().map(|l| l.to_string()).collect::<Vec<_>>(), "list.txt")
}

fn import_export(e: &mut Engines<'_>, lines: &[&str]) -> Imported {
    import(e, &[&[EXPORT_MARK, "# header"], lines].concat())
}

fn learned(e: &mut Engines<'_>) -> Vec<(String, f32)> {
    e.user_words(Learned).iter().map(|w| (text(&w.text), w.count)).collect()
}

// a word, a sentence that is no word itself, and an English word of the dictionary
// @Uat("PY-29")
#[test]
fn what_is_blocked_from_the_keyboard_is_not_offered_again_till_unblocked_the_rest_is() {
    for (keys, what, pinyin, left) in
        [("ni", "拟", "ni", "你"), ("nihao", "你好", "ni hao", "你"), ("iphone", "iPhone", "I P H O N E", "")]
    {
        let disk = Disk::new();
        let w = world().on(disk.files());
        w.run(|e| {
            assert!(offers(e, PINYIN, keys, what), "{what}");
            e.keys(PINYIN, keys);
            let at = e.at(PINYIN, what);
            assert!(e.offered(PINYIN, at, Offer::Block), "{what}");
            let after = listed(&e.press(PINYIN, event::BLOCK, at));
            assert!(!after.contains(&what.to_string()), "{what}: {after:?}");
            assert!(left.is_empty() || after.contains(&left.to_string()), "{what}: {after:?}");
            assert!(!e.listed(PINYIN).contains(&what.to_string()), "nor past those shown");
            assert_eq!(e.words(Blocked), [what]);
        });
        w.run(|e| {
            assert!(!offers(e, PINYIN, keys, what), "{what}");
            let blocked = e.user_words(Blocked);
            assert_eq!((blocked.len(), text(&blocked[0].pinyin).as_str()), (1, pinyin), "{what}");
            e.remove_words(&blocked);
            assert!(offers(e, PINYIN, keys, what) && e.all_user_words().is_empty(), "{what}");
        });
    }
}

#[test]
fn a_sentence_blocked_by_its_menu_is_so_everywhere_and_its_undo_brings_it_back() {
    world().run(|e| {
        assert_eq!(e.afresh(PINYIN, "nihao")[0], "你好");
        let LearningResult::Menu(menu) = e.act(PINYIN, CandidateAct::Menu, 0, "你好") else { panic!() };
        assert_eq!(menu.items, [MenuItem::Block, MenuItem::Pin, MenuItem::Demote, MenuItem::Why]);
        assert_eq!(menu.scope, BlockScope::Everywhere);
        let LearningResult::Done(undo) = e.act(PINYIN, CandidateAct::Block, 0, "你好") else { panic!() };
        assert!(!e.listed(PINYIN).contains(&"你好".to_string()));
        e.apply(Some(PINYIN), &LearningOp::Undo(undo));
        assert!(e.all_user_words().is_empty());
        assert_eq!(e.afresh(PINYIN, "nihao")[0], "你好");
    });
}

#[test]
fn a_sentence_is_blocked_on_every_pinyin_keyboard_as_it_reads() {
    for (im, keys) in [(SHUANGPIN, "nihk"), (T9, "64426")] {
        world().run(|e| {
            assert_eq!(e.afresh(im, keys)[0], "你好", "{im}");
            e.press(im, event::BLOCK, 0);
            assert!(!offers(e, im, keys, "你好"), "{im}");
            let blocked = e.all_user_words();
            e.remove_words(&blocked);
            assert_eq!((blocked.len(), e.afresh(im, keys)[0].as_str()), (1, "你好"), "{im}");
        });
    }
    world().run(|e| {
        e.afresh(PINYIN, "xinghao");
        let at = e.at(PINYIN, "行好");
        e.press(PINYIN, event::BLOCK, at);
        assert_eq!(all(e), one("行好 xing hao", Blocked));
        assert_eq!(["xinghao", "hanghao"].map(|keys| offers(e, PINYIN, keys, "行好")), [false, true]);
    });
}

#[test]
fn a_word_blocked_in_one_reading_is_offered_in_its_other_and_added_again_in_the_first() {
    world().run(|e| {
        assert_eq!(e.afresh(PINYIN, "hang"), ["行", "航"]);
        e.press(PINYIN, event::BLOCK, 0);
        assert_eq!(e.afresh(PINYIN, "hang"), ["航"]);
        assert_eq!(e.afresh(PINYIN, "xing"), ["行", "星"]);
        assert!(e.add_word("行", "hang"));
        assert!(offers(e, PINYIN, "hang", "行"));
    });
}

// the habits know it as typed before
#[test]
fn a_sentence_used_before_is_not_put_back_by_the_habits_once_blocked() {
    world().run(|e| {
        for _ in 0..2 {
            assert_eq!(e.afresh(PINYIN, "nihao")[0], "你好");
            e.press(PINYIN, event::PICK, 0);
        }
        e.afresh(PINYIN, "nihao");
        e.press(PINYIN, event::BLOCK, 0);
        assert!(!offers(e, PINYIN, "nihao", "你好") && !offers(e, PINYIN, "nihaoni", "你好"));
    });
}

/// [pinyin] and the Latin words [forms], each read by its letters, the first the likeliest.
fn latin_pack(forms: &[&str]) -> World {
    let words = forms.iter().enumerate().fold(pinyin(), |p, (i, form)| {
        let letters: Vec<String> = form.to_uppercase().chars().map(String::from).collect();
        p.word(form, -3.0 - i as f32 / 10.0, &letters.join(" "))
    });
    World::of(words)
}

fn pin(e: &mut Engines<'_>, keys: &str, what: &str) {
    e.afresh(PINYIN, keys);
    let at = e.at(PINYIN, what);
    e.press(PINYIN, event::PIN, at);
}

/// The text pack has one form of a Latin word (store); one pinned of a pack that had more (Store) is the user's, alone
/// or in a longer pin, till it is unpinned.
// @Uat("PY-365")
#[test]
fn a_latin_words_form_the_pack_no_longer_has_is_still_typed_where_the_user_pinned_it() {
    for (keys, what, now) in [("store", "Store", "store"), ("nistore", "你Store", "你store")] {
        let disk = Disk::new();
        latin_pack(&["store", "Store"]).on(disk.files()).run(|e| pin(e, keys, what));
        let w = latin_pack(&["store"]).on(disk.files());
        for _ in 0..2 {
            w.run(|e| assert_eq!(e.afresh(PINYIN, keys)[..2], [what, now]));
        }
        w.run(|e| {
            e.afresh(PINYIN, keys);
            let at = e.at(PINYIN, what);
            e.press(PINYIN, event::UNPIN, at);
            assert!(!offers(e, PINYIN, keys, what) && offers(e, PINYIN, keys, now), "{what} gone with its pin");
        });
    }
}

// @Uat("PY-365")
#[test]
fn a_latin_words_form_pinned_is_predicted_after_what_it_followed_when_opened_anew_too() {
    let disk = Disk::new();
    latin_pack(&["store", "Store"]).on(disk.files()).run(|e| pin(e, "store", "Store"));
    let w = latin_pack(&["store"]).on(disk.files());
    let predicted = |e: &mut Engines<'_>| {
        e.afresh(PINYIN, "ni");
        e.pick(PINYIN, "你");
        let shown = e.listed(PINYIN);
        e.reset(PINYIN);
        shown
    };
    let running = w.run(|e| {
        for _ in 0..3 {
            e.afresh(PINYIN, "ni");
            e.pick(PINYIN, "你");
            e.keys(PINYIN, "store");
            e.pick(PINYIN, "Store");
            e.reset(PINYIN);
        }
        predicted(e)
    });
    assert_eq!(running.first().map(String::as_str), Some("Store"), "{running:?}");
    assert_eq!(w.run(|e| predicted(e)), running);
}

/// A Latin word of the user's, pinned, is gone when it is deleted, from English's words or the settings' list, at once
/// and after a restart.
#[test]
fn a_latin_word_pinned_does_not_come_back_once_deleted() {
    type Act = fn(&mut Engines<'_>, &str);
    let english: (Act, Act) = (|e, w| assert!(e.add_english_word(&u16s(w))), |e, w| e.forget_english_words(&[u16s(w)]));
    let by_hand: (Act, Act) =
        (|e, w| assert!(e.add_word(w, "S'T'O'R'E")), |e, w| e.remove_words(&[user_word(w, "S T O R E", Added)]));
    for (word, keys, (add, delete)) in [
        // a name no list has
        ("Youmo", "youmo", english),
        // another form of a word of English's own
        ("Store", "store", english),
        // added by hand
        ("STORE", "store", by_hand),
    ] {
        let disk = Disk::new();
        let w = latin_pack(&["store"]).on(disk.files());
        w.run(|e| {
            add(e, word);
            pin(e, keys, word);
            assert_eq!(e.afresh(PINYIN, keys)[0], word);
        });
        w.run(|e| {
            assert_eq!(e.afresh(PINYIN, keys)[0], word);
            delete(e, word);
            assert!(!offers(e, PINYIN, keys, word), "{word}");
        });
        w.run(|e| assert!(!offers(e, PINYIN, keys, word), "{word} after a restart"));
    }
}

/// Unpinned, a form English's words or the user's list has stays theirs.
#[test]
fn a_latin_word_unpinned_stays_where_english_has_it() {
    let disk = Disk::new();
    latin_pack(&["store", "Store"]).on(disk.files()).run(|e| pin(e, "store", "Store"));
    latin_pack(&["store"]).on(disk.files()).run(|e| {
        assert_eq!(e.afresh(PINYIN, "store")[0], "Store");
        assert!(e.add_english_word(&u16s("Store")));
        e.afresh(PINYIN, "store");
        let at = e.at(PINYIN, "Store");
        e.press(PINYIN, event::UNPIN, at);
        assert!(offers(e, PINYIN, "store", "Store"));
        e.forget_english_words(&[u16s("Store")]);
        assert!(!offers(e, PINYIN, "store", "Store"));
    });
}

#[test]
fn a_word_added_in_the_settings_is_typed_at_every_start_till_removed() {
    let disk = Disk::new();
    let w = world().on(disk.files());
    w.run(|e| {
        assert!(!e.add_word("妮浩", "ni") && !e.add_word("妮浩", "nizz"), "its pinyin not its characters'");
        assert!(e.add_word("妮浩", "nihao"));
        assert!(offers(e, PINYIN, "nihao", "妮浩"));
        assert_eq!(all(e), one("妮浩 ni hao", Added));
    });
    w.run(|e| {
        assert!(offers(e, PINYIN, "nihao", "妮浩"));
        e.remove_words(&[user_word("妮浩", "ni hao", Added)]);
        assert!(!offers(e, PINYIN, "nihao", "妮浩") && e.all_user_words().is_empty());
    });
    w.run(|e| assert!(!offers(e, PINYIN, "nihao", "妮浩")));
}

// 拟 is offered too, as ni with n begun, after it; sentences of ni n may come first
#[test]
fn a_word_added_by_hand_at_a_new_reading_is_the_models_word_and_a_dictionarys_is_not() {
    let at_nin = |e: &mut Engines<'_>| {
        let shown = e.afresh(PINYIN, "nin");
        e.reset(PINYIN);
        shown.into_iter().filter(|t| t == "你" || t == "拟").collect::<Vec<_>>()
    };
    let disk = Disk::new();
    let mut w = world().on(disk.files());
    w.additions = Some(w.dictionary("d", &["你 nin 0"]));
    w.run(|e| {
        assert_eq!(at_nin(e), ["你", "拟"]);
        assert!(e.add_word("拟", "nin"));
        assert_eq!(at_nin(e), ["拟", "你"]);
    });
    w.run(|e| assert_eq!(at_nin(e), ["拟", "你"]));
    w.files = None;
    w.run(|e| {
        e.add_word("拟", "nin");
        assert_eq!(at_nin(e), ["拟", "你"]);
        e.remove_words(&[user_word("拟", "nin", Added)]);
        assert_eq!(at_nin(e)[0], "你", "no record to make the model again from");
    });
}

#[test]
fn a_word_put_together_twice_is_the_users_till_removed_for_good() {
    let disk = Disk::new();
    let w = world().on(disk.files());
    w.run(|e| {
        e.keys(PINYIN, "nihao");
        assert_eq!(e.pick(PINYIN, "拟"), "");
        e.press(PINYIN, event::PICK, 0);
        assert!(e.all_user_words().is_empty(), "once may be a slip");
        put_together(e);
        assert_eq!(all(e), one("拟好 ni hao", Learned));
        for _ in 0..2 {
            e.afresh(PINYIN, "haoxing");
            e.pick(PINYIN, "好");
            e.pick(PINYIN, "星");
        }
        let mut both = e.words(Learned);
        both.sort();
        assert_eq!(both, ["好星", "拟好"]);
        let words = e.all_user_words();
        e.remove_words(&words);
        assert!(e.all_user_words().is_empty());
    });
    w.run(|e| assert!(e.all_user_words().is_empty()));
}

// as many of each kind as of no other
#[test]
fn each_kind_is_listed_and_counted_alone() {
    world().run(|e| {
        put_together(e);
        put_together(e);
        assert!(e.add_word("妮浩", "nihao") && e.add_word("星航", "xing hang"));
        for (text, pinyin) in [("航", "hang"), ("星", "xing"), ("你", "ni")] {
            assert!(e.block_word(text, pinyin));
        }
        assert_eq!(e.words(Added), ["妮浩", "星航"]);
        assert_eq!(e.words(Learned), ["拟好"]);
        assert_eq!(e.words(Blocked), ["航", "星", "你"]);
        let every: Vec<String> = e.all_user_words().iter().map(|w| text(&w.text)).collect();
        assert_eq!(every, ["妮浩", "星航", "拟好", "航", "星", "你"]);
        let counts = e.user_word_counts();
        assert_eq!([Added, Learned, Blocked].map(|k| counts[&k]), [2, 1, 3]);
    });
}

#[test]
fn a_word_is_read_as_the_dictionary_reads_its_characters_and_split_into_its_words() {
    world().run(|e| {
        for (word, pinyin) in [("你好", Some("ni hao")), ("拟你", Some("ni ni")), ("你x", None), ("", None)] {
            assert_eq!(e.pinyin_of(&u16s(word)).map(|p| text(&p)).as_deref(), pinyin, "{word}");
        }
        assert_eq!(e.pinyin_of(&u16s(&"好".repeat(33))), None, "a text, no word");
        assert_eq!(e.word_boundaries(&[u16s("你好拟")])[&u16s("你好拟")], [0, 1, 2, 3]);
    });
}

#[test]
fn another_input_methods_list_is_imported_and_blocked_none_of_it_added_by_hand() {
    world().run(|e| {
        let list = [
            "# a comment",
            "妮浩 ni'hao",
            // the other way round, a count after it, and no pinyin to read as the dictionary does
            "hang xing 航星 12",
            "好你",
            "!拟 ni",
            // pinyin it does not read as, a character the dictionary has not
            "妮浩 nizz",
            "妮x",
            "妮 c=3",
            "你好 ni'hao",
            "!你好 ni'hao",
            "",
        ];
        assert_eq!(import(e, &list), Imported { blocked: 2, unread: 3, imported: 3, ..Imported::default() });
        let imported: Vec<String> =
            e.imported_words(None).iter().map(|w| format!("{} {}", text(&w.text), text(&w.pinyin))).collect();
        assert_eq!(imported, ["航星 hang xing", "妮浩 ni hao", "好你 hao ni"]);
        assert!(offers(e, PINYIN, "nihao", "妮浩") && !offers(e, PINYIN, "ni", "拟"));
        let export = e.export_words();
        assert_eq!(export, ["!拟 ni", "!你好 ni'hao"]);
        assert_eq!(e.import_words(&export, ""), Imported::default(), "blocked already");
        assert_eq!(import(e, &["妮浩 ni'hao"]).imported, 0, "imported already");
        assert_eq!(e.all_user_words().len(), 2);
    });
}

#[test]
fn an_export_brings_learned_words_back_learned_with_their_counts() {
    let export = world().run(|e| {
        put_together(e);
        put_together(e);
        e.add_word("妮浩", "nihao");
        e.block_word("航", "hang");
        assert_eq!(learned(e), [("拟好".into(), 2.0)]);
        e.export_words()
    });
    assert_eq!(export, ["妮浩 ni'hao", "~ 拟好 ni'hao 2.0", "!航 hang"]);
    let lines: Vec<&str> = export.iter().map(String::as_str).collect();
    let disk = Disk::new();
    let w = world().on(disk.files());
    w.run(|e| {
        let came = Imported { added: 1, blocked: 1, learned: 1, ..Imported::default() };
        assert_eq!(import_export(e, &lines), came);
        assert_eq!((e.words(Added), e.words(Blocked)), (vec!["妮浩".into()], vec!["航".into()]));
    });
    w.run(|e| {
        assert_eq!(learned(e), [("拟好".into(), 2.0)]);
        assert_eq!(import_export(e, &lines), Imported::default());
        assert_eq!(learned(e), [("拟好".into(), 2.0)], "not counted twice");
    });
}

#[test]
fn an_export_is_told_by_its_first_line_that_is_not_blank() {
    let rows: [(Vec<&str>, Imported, Vec<_>); 3] = [
        (
            vec!["\u{FEFF}", "", EXPORT_MARK, "~ 拟好 ni'hao 2.0"],
            Imported { learned: 1, ..Imported::default() },
            one("拟好 ni hao", Learned),
        ),
        (
            vec!["# 幽默输入法用户词库：一行一个词，词后面是拼音；! 开头的是屏蔽的词", "拟好 ni'hao"],
            Imported { added: 1, ..Imported::default() },
            one("拟好 ni hao", Added),
        ),
        (vec!["~拟好 ni'hao 3"], Imported { unread: 1, ..Imported::default() }, vec![]),
    ];
    for (lines, came, words) in rows {
        world().run(|e| assert_eq!((import(e, &lines), all(e)), (came, words), "{lines:?}"));
    }
}

#[test]
fn a_word_added_or_blocked_stays_so_where_an_export_has_it_learned() {
    for kind in [Added, Blocked] {
        world().run(|e| {
            assert!(if kind == Added { e.add_word("拟好", "ni hao") } else { e.block_word("拟好", "ni hao") });
            assert_eq!(import_export(e, &["~ 拟好 ni'hao 2.0"]).learned, 0);
            assert_eq!(all(e), one("拟好 ni hao", kind));
        });
    }
}

#[test]
fn a_learned_line_of_no_count_or_under_one_is_once_and_one_of_no_word_is_unread() {
    let disk = Disk::new();
    let w = world().on(disk.files());
    let halved = [("拟好".to_string(), 1.0)];
    w.run(|e| {
        import_export(e, &["~ 拟好 ni'hao 0.5"]);
        assert_eq!(learned(e), halved);
    });
    w.run(|e| assert_eq!(learned(e), halved));
    world().run(|e| {
        let lines = ["~ 拟好 ni'hao", "~ !航 hang", "~ 航星", "~ 航星 zz", "~好拟 hao'ni 2.0"];
        assert_eq!(import_export(e, &lines), Imported { unread: 3, learned: 2, ..Imported::default() });
        assert_eq!(learned(e), [("好拟".into(), 2.0), ("拟好".into(), 1.0)]);
    });
}

#[test]
fn a_thousand_words_are_added_and_removed_at_once() {
    let chars = [("你", "ni"), ("拟", "ni"), ("好", "hao"), ("行", "xing"), ("航", "hang"), ("星", "xing")];
    let mut words = vec![(String::new(), Vec::new())];
    for _ in 0..4 {
        words = words
            .iter()
            .flat_map(|(w, p)| chars.map(|(c, s)| (format!("{w}{c}"), [p.as_slice(), &[s]].concat())))
            .collect();
    }
    let lines: Vec<String> = words.iter().map(|(w, p)| format!("{w} {}", p.join("'"))).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let disk = Disk::new();
    let w = world().on(disk.files());
    let first = w.run(|e| {
        assert_eq!(import_export(e, &lines), Imported { added: lines.len(), ..Imported::default() });
        let listed = e.all_user_words();
        assert_eq!(listed.len(), lines.len());
        e.remove_words(&listed[1..]);
        listed[0].text.clone()
    });
    w.run(|e| assert_eq!(e.words(Added), [text(&first)]));
}

#[test]
fn a_word_blocked_is_so_with_the_habits_off_too_and_on_an_undo_only_what_the_act_blocked_is_back() {
    World::new().run(|e| {
        for habits in [false, true] {
            e.set_use_habits(habits);
            assert!(offers(e, PINYIN, "ni", "拟"));
        }
        assert!(e.block_word("拟", "ni"));
        e.set_use_habits(false);
        assert!(!offers(e, PINYIN, "ni", "拟"));
        e.set_use_habits(true);
        // 角色 read jiao se was blocked before the act
        assert!(e.block_word("角色", "jiao se"));
        e.afresh(PINYIN, "juese");
        let at = e.at(PINYIN, "角色");
        let LearningResult::Done(undo) = e.act(PINYIN, CandidateAct::Block, at, "角色") else { panic!() };
        assert!(!offers(e, PINYIN, "juese", "角色"));
        e.apply(Some(PINYIN), &LearningOp::Undo(undo));
        assert!(offers(e, PINYIN, "juese", "角色"));
        assert_eq!(all(e), [("拟 ni".into(), Blocked), ("角色 jiao se".into(), Blocked)]);
    });
}

#[test]
fn an_english_word_blocked_is_listed_taken_off_put_back_and_restored_as_pinyins_are() {
    let disk = Disk::new();
    let w = World::new().on(disk.files());
    let shown = |e: &mut Engines<'_>| offers(e, ENGLISH, "yo", "you");
    let block = format!("{ENGLISH_BLOCK_MARK}you");
    w.run(|e| {
        assert!(shown(e));
        let none = format!("{ENGLISH_BLOCK_MARK}你");
        assert_eq!(import(e, &[&block, &none]), Imported { blocked: 1, unread: 1, ..Imported::default() });
        let blocked = e.user_words(Blocked);
        assert_eq!((blocked.len(), text(&blocked[0].text).as_str(), blocked[0].pinyin.is_empty()), (1, "you", true));
        assert!(!shown(e));
        assert!(e.export_words().contains(&block));
        let LearningResult::Done(undo) = e.apply(None, &LearningOp::RemoveWords(blocked.clone())) else { panic!() };
        assert!(shown(e));
        e.apply(None, &LearningOp::Undo(undo));
        assert!(!shown(e));

        let backup = |e: &mut Engines<'_>, op| match e.apply(None, &LearningOp::Backup(op)) {
            LearningResult::Backup(b) => b,
            r => panic!("{r:?}"),
        };
        let copy = backup(e, BackupOp::Copy).bytes.expect("a copy");
        assert!(matches!(e.apply(None, &LearningOp::ClearLearned(true)), LearningResult::Cleared(_)));
        assert!(shown(e) && e.all_user_words().is_empty());
        assert!(backup(e, BackupOp::Restore(copy)).ok);
        assert!(!shown(e));

        disk.refusing.creates.store(true, SeqCst);
        assert_eq!(e.apply(None, &LearningOp::RemoveWords(blocked)), LearningResult::Failed);
        disk.refusing.creates.store(false, SeqCst);
        assert!(!shown(e) && e.words(Blocked) == ["you"]);
    });
}

#[test]
fn an_import_leaves_out_what_is_known_blocked_or_no_chinese() {
    world().run(|e| {
        assert!(e.block_word("妮浩", "ni hao"));
        for line in [
            // the dictionary's, whatever the reading; the blocked one; a word of letters
            "航 xing",
            "妮浩 ni'hao",
        ] {
            assert_eq!(import(e, &[line]), Imported::default(), "{line}");
        }
        assert_eq!(import(e, &["oo o'o"]), Imported { unread: 1, ..Imported::default() });
        assert_eq!(import(e, &["浩妮 hao'ni", "!浩妮 hao'ni"]), Imported { blocked: 1, ..Imported::default() });
        put_together(e);
        put_together(e);
        assert_eq!(e.words(Learned), ["拟好"]);
        assert_eq!(import(e, &["拟好 ni'hao"]), Imported::default(), "the user's own already");
    });
}

#[test]
fn an_import_dropped_leaves_the_users_own_words_and_comes_back_by_its_undo() {
    let disk = Disk::new();
    World::new().on(disk.files()).run(|e| {
        let list = ["妮浩 ni'hao", "浩妮 hao'ni", "浩拟 hao'ni"];
        assert_eq!(import(e, &list).imported, 3);
        for _ in 0..3 {
            e.afresh(PINYIN, "nihao");
            e.pick(PINYIN, "妮浩");
        }
        e.reset(PINYIN);
        assert!(e.block_word("浩拟", "hao ni"));
        assert_eq!(e.words(Learned), ["妮浩"]);
        let batches = e.import_batches();
        let batch = batches[0].id;
        assert_eq!((batches.len(), text(&batches[0].file).as_str(), batches[0].left), (1, "list.txt", 1));
        assert_eq!(e.drop_import(batch + 1), None);
        disk.refusing.full.store(true, SeqCst);
        assert_eq!(e.drop_import(batch), None, "the disk refuses");
        assert_eq!((e.import_batches().len(), offers(e, PINYIN, "haoni", "浩妮")), (1, true));
        disk.refusing.full.store(false, SeqCst);
        assert_eq!(e.drop_import(batch), Some(1));
        assert!(!offers(e, PINYIN, "haoni", "浩妮") && offers(e, PINYIN, "nihao", "妮浩"));
        assert!(e.restore_import(batch));
        assert!(offers(e, PINYIN, "haoni", "浩妮"));
    });
}

#[test]
fn a_word_two_imports_have_stays_till_both_are_dropped() {
    let disk = Disk::new();
    World::new().on(disk.files()).run(|e| {
        let left = |e: &mut Engines| e.import_batches().iter().map(|b| b.left).collect::<Vec<_>>();
        assert_eq!(import(e, &["妮浩 ni'hao", "浩妮 hao'ni"]).imported, 2);
        // the same file again is no other batch
        assert_eq!((import(e, &["浩妮 hao'ni", "妮浩 ni'hao"]).imported, left(e)), (0, vec![2]));
        // the new one alone is told; each word is counted once
        assert_eq!((import(e, &["浩拟 hao'ni", "浩妮 hao'ni"]).imported, left(e)), (1, vec![2, 1]));
        let ids: Vec<i32> = e.import_batches().iter().map(|b| b.id).collect();
        assert_eq!(e.drop_import(ids[0]), Some(1), "the one no other has");
        assert_eq!(left(e), [2]);
        assert!(offers(e, PINYIN, "haoni", "浩妮") && !offers(e, PINYIN, "nihao", "妮浩"));
        assert!(e.restore_import(ids[0]));
        assert_eq!(left(e), [2, 1]);
        // out of the file too, then taken back
        assert_eq!(e.drop_import(ids[0]), Some(1));
        let undo = e.dropped_import(ids[0]).unwrap();
        assert!(e.purge_import(ids[0]));
        assert_eq!(e.put_back_within(&undo, 2), TakenBack::Full, "one word more");
        assert_eq!(e.put_back_within(&undo, 3), TakenBack::Done);
        assert_eq!((e.put_back_within(&undo, 3), left(e)), (TakenBack::Gone, vec![2, 1]));
        assert_eq!((e.drop_import(ids[1]), offers(e, PINYIN, "haoni", "浩妮")), (Some(1), true));
        assert_eq!((e.drop_import(ids[0]), offers(e, PINYIN, "haoni", "浩妮")), (Some(2), false));
    });
}

#[test]
fn a_word_deleted_comes_back_to_its_place_in_the_list_by_its_undo() {
    let disk = Disk::new();
    world().on(disk.files()).run(|e| {
        assert!(e.add_word("妮浩", "ni hao") && e.add_word("星航", "xing hang"));
        e.afresh(PINYIN, "nihao");
        let at = e.at(PINYIN, "妮浩");
        let LearningResult::Done(undo) = e.act(PINYIN, CandidateAct::Delete, at, "妮浩") else { panic!() };
        assert_eq!(e.words(Added), ["星航"]);
        e.apply(Some(PINYIN), &LearningOp::Undo(undo));
        assert_eq!(e.words(Added), ["妮浩", "星航"]);
        assert!(offers(e, PINYIN, "nihao", "妮浩"));
    });
}

// @Uat("WD-46")
#[test]
fn an_export_the_disk_refuses_learns_only_what_it_says() {
    let disk = Disk::new();
    world().on(disk.files()).run(|e| {
        assert_eq!(learned(e), []);
        disk.refusing.full.store(true, SeqCst);
        assert_eq!(import_export(e, &["~ 拟好 ni'hao 2.0"]).learned, 0);
        assert_eq!(learned(e), []);
        disk.refusing.full.store(false, SeqCst);
        assert_eq!(import_export(e, &["~ 拟好 ni'hao 2.0"]).learned, 1);
    });
}
