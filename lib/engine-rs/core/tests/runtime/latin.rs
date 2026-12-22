// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! English typed and glided beside what the app types itself, and its words typed in pinyin.

use crate::small::*;
use std::sync::atomic::Ordering;
use youmo_engine::learn::control::learning_op::{CandidateAct, LearningOp, LearningResult};
use youmo_engine::learn::state::WINDOW;
use youmo_engine::pinyin::NineKeyLetters;
use youmo_engine::runtime::im::{ENGLISH, SHUANGPIN};
use youmo_engine::runtime::keyboard::{
    AGAIN, G14_FIRST, G18_FIRST, NINE_DIGITS, NINE_LETTERS, PINYIN_18, RECALL, SHUANGPIN_14, event, pinyin_nine_key,
};
use youmo_engine::runtime::settings::EngineSettings;
use youmo_engine::runtime::{Engines, UserWordKind};
use youmo_engine::session::{Context, ERASED};
use youmo_engine::text::u16s;

/// Over an English of `the`, `you`, `he` and `hello`.
fn hello() -> World {
    let mut w = World::new();
    w.put(youmo_engine::runtime::assets::files::ENGLISH_DATA, english(&["he", "hello"]));
    w
}

/// What the app typed itself, English suggesting nothing in its field.
fn app_typed(e: &mut Engines<'_>, typed: &str) {
    for c in typed.chars() {
        e.press(ENGLISH, event::TYPED, c as i32);
    }
}

fn app_erased(e: &mut Engines<'_>, times: usize) {
    for _ in 0..times {
        assert!(!e.press(ENGLISH, event::TYPED, ERASED as i32).handled);
    }
}

/// hello glided: whether with a space before it. The space after is always there.
fn spaced(e: &mut Engines<'_>) -> bool {
    let commit = text(&e.glided(ENGLISH, "hello").commit);
    assert_eq!(commit.trim_start(), "hello ", "{commit:?}");
    commit.starts_with(' ')
}

/// A field begun with [before] the cursor, nothing known of it till then.
fn field(e: &mut Engines<'_>, before: &str) {
    e.press(ENGLISH, event::TYPED, 0);
    e.before(ENGLISH, before);
}

#[test]
fn a_glide_takes_a_space_after_what_the_app_typed_itself() {
    hello().run(|e| {
        app_typed(e, "c");
        assert!(spaced(e));
        e.press(ENGLISH, event::ENTER, 0);
        assert!(!spaced(e));
        // a hardware key's Enter carries its code, no character typed
        e.press(ENGLISH, event::ENTER, 'c' as i32);
        assert!(!spaced(e));
        // an emoji forgets the c before it
        app_typed(e, "c");
        assert!(!e.press(ENGLISH, event::TYPED, 0x1F600).handled);
        assert!(!spaced(e));
        // what was offered put away, the text is read again
        assert!(!e.glided(ENGLISH, "hello").candidates.is_empty());
        let away = e.press(ENGLISH, event::TYPED, 0);
        assert!(!away.handled && away.candidates.is_empty());
        e.before(ENGLISH, "abc");
        assert!(spaced(e));
        field(e, "   ");
        assert!(!spaced(e));
    });
}

// the field's flags changed under the word being typed
#[test]
fn a_word_typed_is_put_in_by_what_the_app_types_itself() {
    hello().run(|e| {
        for (typed, then) in [(' ' as i32, false), ('c' as i32, true), (0x1F600, false)] {
            field(e, "");
            e.keys(ENGLISH, "he");
            let s = e.press(ENGLISH, event::TYPED, typed);
            assert_eq!((text(&s.commit).as_str(), s.preedit.is_empty()), ("he", true));
            assert!(typed <= 0xFFFF || !s.handled);
            assert_eq!(spaced(e), then, "{typed:x}");
        }
        field(e, "ab ");
        e.keys(ENGLISH, "h");
        assert_eq!(text(&e.press(ENGLISH, event::TYPED, ERASED as i32).commit), "h");
        // the h taken back: after the space again
        assert!(!spaced(e));
    });
}

#[test]
fn a_backspace_the_app_did_takes_off_the_last_character_known() {
    hello().run(|e| {
        field(e, "");
        app_typed(e, "abc");
        app_erased(e, 1);
        assert!(spaced(e));
        field(e, "ab ");
        app_erased(e, 1);
        assert!(spaced(e));
        // the text never read: what was typed is known back to its start
        let long = "a".repeat(129) + "  ";
        for (typed, times, then) in [
            ("c", 1, false),
            ("abc", 1, true),
            ("ab c", 2, true),
            ("ab c", 3, true),
            ("ab c", 4, false),
            // the last 128 characters before the spaces
            (long.as_str(), 2 + 127, true),
            (long.as_str(), 2 + 128, false),
            // the editor may take an accent alone or with its letter
            ("ab\u{301}", 1, false),
        ] {
            e.press(ENGLISH, event::ENTER, 0);
            app_typed(e, typed);
            app_erased(e, times);
            assert_eq!(spaced(e), then, "{} typed, {times} erased", typed.len());
        }
    });
}

#[test]
fn a_backspace_the_app_did_forgets_what_a_part_of_a_character_may_leave() {
    hello().run(|e| {
        for (before, then) in [
            ("abcd", true),
            ("abc😀", false),
            ("", false),
            ("ab👨\u{200D}👩", false),
            ("ab👍🏽", false),
            ("ab🇯🇵", false),
            ("abe\u{301}", false),
            ("ab❤\u{FE0F}c", false),
            ("ab1\u{20E3}", false),
            ("abकि", false),
            ("ab\u{200D}", false),
            ("ab\n", true),
            ("ab\r", false),
        ] {
            field(e, before);
            app_erased(e, 1);
            assert_eq!(spaced(e), then, "{before:?}");
        }
        field(e, "ab\r\n");
        app_erased(e, 2);
        assert!(!spaced(e));
    });
}

// a chat's box empty once its text was sent: the reply follows that text, but nothing is before the cursor
#[test]
fn a_glide_in_a_field_cleared_since_it_was_written_has_no_space_before() {
    hello().run(|e| {
        for learning in [true, false] {
            let cleared = |e: &mut Engines<'_>| {
                e.press(ENGLISH, event::TYPED, 0);
                e.context(ENGLISH, &Context { cleared: true, ..Context::of(u16s("ok")) }, learning);
            };
            cleared(e);
            assert!(!spaced(e));
            cleared(e);
            app_erased(e, 1);
            assert!(!spaced(e), "nothing of it to take back");
            cleared(e);
            spaced(e);
            e.press(ENGLISH, event::BACKSPACE, 0);
            app_erased(e, 1);
            assert!(!spaced(e));
            cleared(e);
            app_typed(e, "a");
            assert!(spaced(e));
            cleared(e);
            app_typed(e, "hi ");
            app_erased(e, 4);
            assert!(!spaced(e), "typed and taken back to its start");
        }
        field(e, "ok");
        assert!(spaced(e));
    });
}

/// The capital a sentence's start gives goes on a word written in lower case alone: iPhone is no IPhone.
// @Uat("EN-44")
#[test]
fn a_name_with_a_capital_inside_keeps_its_own_at_a_sentences_start() {
    let mut w = World::new();
    w.put(youmo_engine::runtime::assets::files::ENGLISH_DATA, english(&["hello", "iPhone"]));
    w.run(|e| {
        for (typed, digits, meant) in [("Hello", "43556", "Hello"), ("Iphone", "474663", "iPhone")] {
            field(e, "");
            e.keys(ENGLISH, typed);
            assert_eq!(text(&e.press(ENGLISH, event::CHAR, ' ' as i32).commit), format!("{meant} "));
            field(e, "");
            for (i, d) in digits.bytes().enumerate() {
                let upper = if i == 0 { 10 } else { 0 };
                e.press(ENGLISH, event::CHAR, NINE_DIGITS.0 + i32::from(d - b'0') + upper);
            }
            assert_eq!(text(&e.press(ENGLISH, event::CHAR, ' ' as i32).commit), format!("{meant} "), "{digits}");
        }
        field(e, "");
        e.keys(ENGLISH, "IPHO");
        assert!(e.listed(ENGLISH).contains(&"IPHONE".to_string()), "all capitals typed");
    });
}

#[test]
fn the_nine_keys_digits_spell_english_and_a_keypads_picks_while_they_do() {
    hello().run(|e| {
        let nine = |e: &mut Engines<'_>, digit: i32, upper: bool| {
            e.press(ENGLISH, event::CHAR, NINE_DIGITS.0 + digit + if upper { 10 } else { 0 })
        };
        nine(e, 4, true);
        assert_eq!(text(&nine(e, 3, false).preedit), "He");
        assert_eq!(text(&e.press(ENGLISH, event::KEYPAD, '2' as i32).commit), "Hello ");
        e.reset(ENGLISH);
        assert!(!e.press(ENGLISH, event::KEYPAD, '2' as i32).handled);
        // a hardware digit is none of theirs: it ends the word, and is the app's
        nine(e, 4, false);
        nine(e, 3, false);
        let digit = e.keys(ENGLISH, "4");
        assert_eq!((text(&digit.commit).as_str(), digit.handled), ("he", false));
        nine(e, 4, false);
        nine(e, 3, false);
        assert_eq!(text(&e.press(ENGLISH, event::ENTER, 0).commit), "he");
        // a letter a long press pinned among them, in its case
        nine(e, 4, false);
        assert_eq!(text(&e.press(ENGLISH, event::CHAR, NINE_LETTERS.0 + 26 + 4).preedit), "hE");
        e.reset(ENGLISH);
        // typed by its letters, a word is put in by the keypad's digit, not picked by it
        e.keys(ENGLISH, "he");
        let keypad = e.press(ENGLISH, event::KEYPAD, '2' as i32);
        assert_eq!((text(&keypad.commit).as_str(), keypad.handled), ("he", false));
    });
}

#[test]
fn a_tap_back_after_a_correction_offers_the_word_typed() {
    World::new().run(|e| {
        // a word before it: with nothing known before it, a correction is none to tap back to
        e.keys(ENGLISH, "fed ");
        assert_eq!(text(&e.keys(ENGLISH, "teh ").commit), "the ");
        e.reset(ENGLISH);
        let fed = Context::of(u16s("I fed the "));
        assert!(!e.context(PINYIN, &fed, true), "told while pinyin is shown, English offers nothing");
        assert!(e.context(ENGLISH, &fed, true));
        assert_eq!(listed(&e.press(ENGLISH, event::CHAR, RECALL)), ["teh"]);
        let back = e.press(ENGLISH, event::PICK, 0);
        assert_eq!((text(&back.commit).as_str(), back.delete_before), ("teh ", 4));
        e.reset(ENGLISH);
        assert!(!e.context(ENGLISH, &Context::of(u16s("I fed teh ")), true));
    });
}

#[test]
fn an_undo_in_english_keeps_the_word_typed() {
    let disk = Disk::new();
    World::new().on(disk.files()).run(|e| {
        e.keys(ENGLISH, "youmo ");
        let shown = listed(&e.keys(ENGLISH, "you"));
        let at = shown.iter().position(|t| t == "youmo").expect("learned") as i32;
        let LearningResult::Done(undo) = e.act(ENGLISH, CandidateAct::Delete, at, "youmo") else { panic!("done") };
        assert!(!listed(&e.press(ENGLISH, event::CHAR, AGAIN)).contains(&"youmo".into()));
        assert!(matches!(e.apply(Some(ENGLISH), &LearningOp::Undo(undo)), LearningResult::Done(_)));
        let again = e.press(ENGLISH, event::CHAR, AGAIN);
        assert_eq!(text(&again.preedit), "you");
        assert!(listed(&again).contains(&"youmo".into()), "{:?}", listed(&again));
    });
}

/// [word] offered for its letters on full pinyin and on the nine, 14 and 18 keys, all or none of them.
fn offered(e: &mut Engines<'_>, word: &str) -> bool {
    let keys = word.to_lowercase();
    let nine: Vec<i32> = keys.encode_utf16().map(|c| pinyin_nine_key(NineKeyLetters::standard().key(c))).collect();
    let on18 = codes(NineKeyLetters::g18(), &keys).into_iter().map(|c| PINYIN_18.0 + c - G18_FIRST).collect();
    let full = keys.chars().map(|c| c as i32).collect();
    let boards = [full, nine, codes(NineKeyLetters::g14(), &keys), on18];
    let has = boards.map(|codes: Vec<i32>| {
        let shown = listed(&e.codes(PINYIN, &codes));
        e.reset(PINYIN);
        shown.iter().any(|t| t == word)
    });
    assert!(has.iter().all(|&h| h == has[0]), "{word} on the full, nine, 14 and 18 keys: {has:?}");
    has[0]
}

#[test]
fn a_word_english_learned_is_typed_in_pinyin_while_the_habits_and_the_setting_are_on() {
    World::new().run(|e| {
        assert!(!offered(e, "GitHub"));
        e.keys(ENGLISH, "GitHub ");
        assert!(offered(e, "GitHub"));
        e.apply(None, &LearningOp::UseHabits(false));
        assert!(!offered(e, "GitHub"));
        e.apply(None, &LearningOp::UseHabits(true));
        assert!(offered(e, "GitHub"));
        let mut s = e.settings().clone();
        s.latin_words = false;
        e.set_settings(s.clone());
        assert!(!offered(e, "GitHub"));
        s.latin_words = true;
        e.set_settings(s);
        assert!(offered(e, "GitHub"));
        e.forget_english_words(&[u16s("GitHub")]);
        assert!(!offered(e, "GitHub"));
    });
}

#[test]
fn a_word_englishs_dictionary_has_is_typed_in_pinyin_only_once_added() {
    let mut w = World::new();
    w.put(youmo_engine::runtime::assets::files::ENGLISH_DATA, english(&["GitHub"]));
    w.run(|e| {
        e.keys(ENGLISH, "GitHub ");
        assert!(!offered(e, "GitHub"));
        assert!(e.add_english_word(&u16s("GitHub")));
        assert!(offered(e, "GitHub"));
    });
}

#[test]
fn pinyin_typed_in_english_goes_after_what_it_reads() {
    World::new().run(|e| {
        for _ in 0..3 {
            e.keys(ENGLISH, "nihao ");
        }
        assert_eq!(e.afresh(PINYIN, "nihao")[0], "你好");
    });
}

#[test]
fn a_word_learned_in_two_spellings_is_offered_in_the_one_more_used() {
    World::new().run(|e| {
        for typed in ["Github ", "GitHub ", "GitHub "] {
            e.keys(ENGLISH, typed);
        }
        let shown = e.afresh(PINYIN, "github");
        assert!(shown.contains(&"GitHub".into()) && !shown.contains(&"Github".into()), "{shown:?}");
        // one added is meant so, however often another was typed
        assert!(e.add_english_word(&u16s("gitHub")));
        (0..3).for_each(|_| drop(e.keys(ENGLISH, "GitHub ")));
        let shown = e.afresh(PINYIN, "github");
        assert!(shown.contains(&"gitHub".into()) && !shown.contains(&"GitHub".into()), "{shown:?}");
    });
}

// the text there is unknown to it
#[test]
fn english_first_typed_after_another_keyboards_field_starts_no_sentence() {
    World::new().run(|e| {
        e.reset(PINYIN);
        e.before(PINYIN, "abc ");
        assert_eq!(text(&e.keys(ENGLISH, "the ").commit), "the ");
    });
}

#[test]
fn a_word_not_typed_in_english_for_long_is_no_more_typed_in_pinyin() {
    let w = World::new();
    w.run(|e| {
        e.keys(ENGLISH, "GitHub ");
        assert!(e.afresh(PINYIN, "github").contains(&"GitHub".into()));
        // past the typing days a word counts for, pinyin alone typed on each
        for _ in 0..WINDOW {
            w.now.0.fetch_add(DAY, Ordering::SeqCst);
            e.keys(PINYIN, "ni ");
            e.reset(PINYIN);
        }
        assert!(!e.afresh(PINYIN, "github").contains(&"GitHub".into()));
    });
}

// with no key of full pinyin's before it
#[test]
fn a_word_of_englishs_is_typed_on_each_of_shuangpins_keyboards() {
    let own14 = codes(NineKeyLetters::g14(), "youmo").into_iter().map(|c| SHUANGPIN_14.0 + c - G14_FIRST).collect();
    let full = "youmo".chars().map(|c| c as i32).collect();
    let boards: [(&str, Vec<i32>); 4] = [
        ("full", full),
        ("18", codes(NineKeyLetters::g18(), "youmo")),
        ("14", own14),
        ("nine", codes(NineKeyLetters::nine_sp(), "youmo")),
    ];
    for (keys, typed) in boards {
        World::new().run(|e| {
            assert!(e.add_english_word(&u16s("YouMo")));
            let shown = listed(&e.codes(SHUANGPIN, &typed));
            assert!(shown.contains(&"YouMo".into()), "{keys}: {shown:?}");
        });
    }
}

#[test]
fn the_english_words_listed_are_those_typed_added_or_never_corrected() {
    World::new().run(|e| {
        e.keys(ENGLISH, "fed the ");
        e.keys(ENGLISH, "the ");
        e.keys(ENGLISH, "fed teh ");
        // the correction taken back
        e.press(ENGLISH, event::BACKSPACE, 0);
        assert!(e.add_english_word(&u16s("Youmo")));
        assert!(!e.add_english_word(&u16s("you mo")));
        let words = |e: &mut Engines<'_>| -> Vec<(String, bool, bool)> {
            let added = UserWordKind::Added;
            e.english_words().iter().map(|w| (text(&w.text), w.kind == added, w.never_corrected)).collect()
        };
        let row = |t: &str, added, kept| (t.to_string(), added, kept);
        let listed = words(e);
        assert!(listed.contains(&row("Youmo", true, true)) && listed.contains(&row("teh", false, true)), "{listed:?}");
        assert!(listed.contains(&row("the", false, false)), "{listed:?}");
        // 恢复 gives a word back to correction, still listed; 删除 forgets it
        e.restore_english_correction(&[u16s("teh")]);
        assert!(words(e).contains(&row("teh", false, false)), "{:?}", words(e));
        e.forget_english_words(&[u16s("teh"), u16s("Youmo")]);
        let left = words(e);
        assert!(!left.iter().any(|w| w.0 == "teh" || w.0 == "Youmo"), "{left:?}");
        e.keys(ENGLISH, "fed ");
        assert_eq!(text(&e.keys(ENGLISH, "teh ").commit), "the ", "corrected again");
    });
}

#[test]
fn the_english_words_listed_are_the_records_in_use_not_one_closed() {
    World::new().run(|e| {
        e.keys(ENGLISH, "the ");
        assert_eq!(e.english_words().iter().map(|w| text(&w.text)).collect::<Vec<_>>(), ["the"]);
        // learning is in memory here: opened again, the record has nothing
        e.close();
        assert!(e.english_words().is_empty());
    });
}

#[test]
fn a_field_started_in_pinyin_reads_english_ahead_of_the_first_key_only_for_a_word_learned() {
    let rows: [(&str, bool, bool, bool, bool); 4] = [
        ("none learned", false, true, true, false),
        ("the habits off", true, false, true, false),
        ("English in pinyin off", true, true, false, false),
        ("one learned", true, true, true, true),
    ];
    for (why, learned, habits, in_pinyin, read) in rows {
        let mut w = World::new();
        w.settings.latin_words = in_pinyin;
        w.run(|e| {
            assert!(!learned || e.add_english_word(&u16s("youmo")));
            e.set_use_habits(habits);
            e.before(PINYIN, "");
        });
        assert_eq!(w.english_read.get(), read, "{why}");
    }
}

#[test]
fn a_word_learned_is_offered_in_english_and_a_picked_one_has_its_space_by_the_settings() {
    World::new().run(|e| {
        e.keys(ENGLISH, "youmo ");
        let shown = |e: &mut Engines<'_>| e.afresh(ENGLISH, "youm").contains(&"youmo".into());
        assert!(shown(e));
        e.set_use_habits(false);
        assert!(!shown(e));
        for (on, commit) in [(true, "the "), (false, "the")] {
            e.set_settings(EngineSettings { english_auto_space: on, ..EngineSettings::default() });
            e.reset(ENGLISH);
            e.keys(ENGLISH, "th");
            assert_eq!(e.pick(ENGLISH, "the"), commit);
        }
    });
}
