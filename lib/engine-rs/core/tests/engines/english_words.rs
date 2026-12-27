// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! English's words blocked from a long press, and what else the settings have of its words.

use crate::fixture::{Dir, Files, With, World, done, english, path, run, shown, strings};
use std::fs;
use std::rc::Rc;
use youmo_engine::english::text::START;
use youmo_engine::english::{EnglishData, EnglishParts, EnglishPhrases, EnglishSession, EnglishUser};
use youmo_engine::glide::GlideLayout;
use youmo_engine::learn::control::learning_op::{CandidateAct, MenuItem};
use youmo_engine::learn::control::{BackupOp, LearningOp};
use youmo_engine::phrase::{CustomPhrases, Now, Phrase, PhraseBook};
use youmo_engine::pinyin::NineKeyLetters;
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::im::{ENGLISH, PINYIN};
use youmo_engine::runtime::keyboard::{GLIDE, NINE_DIGITS, RECALL, event};
use youmo_engine::runtime::settings::EngineSettings;
use youmo_engine::runtime::{UserWord, UserWordKind};
use youmo_engine::session::{Action, GlidePath, Session, Snapshot};
use youmo_engine::text::{lossy, u16s};

fn block_the(w: &mut World<'_, '_>) -> i64 {
    w.reset(ENGLISH);
    w.keys(ENGLISH, "th");
    done(w.press(ENGLISH, CandidateAct::Block, "the"))
}

fn the() -> UserWord {
    UserWord::new(u16s("the"), u16s(""), UserWordKind::Blocked)
}

fn offers_the(w: &mut World<'_, '_>) -> bool {
    w.offered(ENGLISH, "th").contains(&"the".to_string())
}

// @Uat("EN-27")
#[test]
fn an_english_word_blocked_is_not_completed_till_unblocked_in_the_settings() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        w.keys(ENGLISH, "th");
        assert_eq!(w.menu(ENGLISH, "the").items, [MenuItem::Block]);
        assert!(!w.menu(ENGLISH, "th").items.contains(&MenuItem::Block));
        done(w.press(ENGLISH, CandidateAct::Block, "you"));
        let token = block_the(w);
        assert!(!w.all(ENGLISH).contains(&"the".to_string()));
        assert!(w.engines.user_words(UserWordKind::Blocked).contains(&the()));
        w.undo(ENGLISH, token);
        assert_eq!(w.words(UserWordKind::Blocked), ["you"], "blocked before, and still");
        assert!(offers_the(w));
        block_the(w);
    });
    assert!(dir.path().join("words.en.blocked").exists());
    run(&Files::default(), With::dir(&dir), |w| {
        assert!(!offers_the(w));
        w.engines.remove_words(&[the()]);
        assert!(offers_the(w));
    });
    run(&Files::default(), With::dir(&dir), |w| assert!(offers_the(w)));
}

#[test]
fn an_english_word_blocked_is_neither_corrected_to_nor_glided() {
    let spaced = |w: &mut World<'_, '_>| {
        w.reset(ENGLISH);
        w.keys(ENGLISH, "thw");
        lossy(&w.event(ENGLISH, event::CHAR, ' ' as i32).commit)
    };
    run(&Files::default(), With::default(), |w| {
        assert_eq!(spaced(w), "the ");
        assert_eq!(lossy(&w.glided(ENGLISH, "the").commit), "the ");
        block_the(w);
        assert_eq!(spaced(w), "thw ");
        w.reset(ENGLISH);
        assert_ne!(lossy(&w.glided(ENGLISH, "the").commit), "the ");
        w.engines.remove_words(&[the()]);
        assert_eq!(spaced(w), "the ");
        w.reset(ENGLISH);
        assert_eq!(lossy(&w.glided(ENGLISH, "the").commit), "the ");
    });
    let mut thy = Files::default();
    thy.put(files::ENGLISH_DATA, english(&["thy"]));
    run(&thy, With::default(), |w| {
        block_the(w);
        assert_eq!(spaced(w), "thy ");
    });
}

#[test]
fn an_unblock_in_the_settings_is_undone_one_of_no_word_blocks_nothing() {
    run(&Files::default(), With::default(), |w| {
        block_the(w);
        let token = done(w.engines.apply(None, &LearningOp::RemoveWords(vec![the()])));
        assert!(w.words(UserWordKind::Blocked).is_empty());
        w.undo(ENGLISH, token);
        assert_eq!(w.engines.user_words(UserWordKind::Blocked), [the()]);
        assert!(!offers_the(w));
        let other = UserWord { text: u16s("The"), ..the() };
        let token = done(w.engines.apply(None, &LearningOp::RemoveWords(vec![other])));
        w.undo(ENGLISH, token);
        assert_eq!(w.engines.user_words(UserWordKind::Blocked), [the()]);
    });
}

#[test]
fn english_blocks_go_through_a_backup_and_the_text_export() {
    let dirs: [Dir; 4] = std::array::from_fn(|_| Dir::new());
    let (empty, full, lines) = run(&Files::default(), With::dir(&dirs[0]), |w| {
        let empty = w.backup(BackupOp::Copy).bytes.unwrap();
        block_the(w);
        (empty, w.backup(BackupOp::Copy).bytes.unwrap(), w.engines.export_words())
    });
    run(&Files::default(), With::dir(&dirs[1]), |w| {
        assert!(w.backup(BackupOp::Restore(full)).ok);
        assert_eq!(w.engines.user_words(UserWordKind::Blocked), [the()]);
        assert!(!offers_the(w));
        // a restore with none of them, and its being taken back, leave the phone's
        w.backup(BackupOp::Restore(empty));
        assert_eq!(w.engines.user_words(UserWordKind::Blocked), [the()]);
        assert!(w.backup(BackupOp::Revert).ok);
        assert_eq!(w.engines.user_words(UserWordKind::Blocked), [the()]);
    });
    assert!(lines.contains(&"!@en the".to_string()), "{lines:?}");
    run(&Files::default(), With::dir(&dirs[2]), |w| {
        assert_eq!(w.engines.import_words(&lines, "").blocked, 1);
        assert_eq!(w.engines.user_words(UserWordKind::Blocked), [the()]);
        assert!(!offers_the(w));
    });
    // a zip restored while the engine was stopped: the phone's and the backup's both
    run(&Files::default(), With::dir(&dirs[3]), |w| {
        block_the(w);
    });
    let stash = dirs[3].path().join("learn.restore/1000");
    fs::create_dir_all(&stash).unwrap();
    fs::write(stash.join("words.en.blocked"), "hello\n").unwrap();
    run(&Files::default(), With::dir(&dirs[3]), |w| {
        let mut blocked = w.words(UserWordKind::Blocked);
        blocked.sort();
        assert_eq!(blocked, ["hello", "the"]);
    });
    assert!(!dirs[3].path().join("learn.restore").exists());
}

#[test]
fn with_habits_off_english_offers_no_word_of_the_users() {
    let word = "thlorp".to_string();
    run(&Files::default(), With::default(), |w| {
        assert!(w.engines.add_english_word(&u16s(&word)));
        assert!(w.offered(ENGLISH, "thl").contains(&word));
        w.engines.set_use_habits(false);
        assert!(!w.offered(ENGLISH, "thl").contains(&word));
    });
}

// typed whole it stands, as anything typed; it is the completion that is held back
#[test]
fn a_coarse_english_word_is_not_completed() {
    let mut f = Files::default();
    f.put(files::ENGLISH_DATA, english(&["fuck", "fuchsia"]));
    run(&f, With::default(), |w| {
        let shown = w.offered(ENGLISH, "fuc");
        assert!(shown.contains(&"fuchsia".to_string()) && !shown.contains(&"fuck".to_string()), "{shown:?}");
    });
}

#[test]
fn a_word_added_to_english_is_offered_in_pinyin_till_latin_words_are_off() {
    let word = "nilorp".to_string();
    run(&Files::default(), With::default(), |w| {
        assert!(w.engines.add_english_word(&u16s(&word)));
        assert!(w.offered(PINYIN, &word).contains(&word));
        w.engines.set_settings(EngineSettings { latin_words: false, ..shown() });
        w.reset(PINYIN);
        let off = strings(&w.keys(PINYIN, &word).candidates);
        assert!(!off.contains(&word), "{off:?}");
    });
}

fn blocked_words(typed: &str, block: &str, nine: bool) -> (Vec<String>, Vec<String>) {
    let mut f = Files::default();
    let words = ["Hello", "hello", "help", "Thanks", "thanks", "Apple", "apple", "US", "us", "London", "iPhone"];
    f.put(files::ENGLISH_DATA, english(&words));
    run(&f, With::default(), |w| {
        w.afresh(ENGLISH);
        if nine {
            nine_keys(w, typed)
        } else {
            w.keys(ENGLISH, typed)
        };
        done(w.press(ENGLISH, CandidateAct::Block, block));
        (w.words(UserWordKind::Blocked), w.again(ENGLISH))
    })
}

// a capital by Shift, as the keyboard sends the nine keys
fn nine_keys(w: &mut World<'_, '_>, typed: &str) -> Snapshot {
    let digit = |c: char| i32::from(NineKeyLetters::standard().key(c.to_ascii_lowercase() as u16) - u16::from(b'0'));
    let code = |c: char| NINE_DIGITS.0 + digit(c) + if c.is_uppercase() { 10 } else { 0 };
    typed.chars().map(|c| w.event(ENGLISH, event::CHAR, code(c))).last().expect("a key")
}

// @Uat("EN-27")
#[test]
fn a_word_shown_with_the_capital_typed_is_blocked_as_it_is_written() {
    for (typed, shown, nine, blocked) in [
        ("Hel", "Hello", false, "hello"),
        ("Than", "Thanks", false, "thanks"),
        ("HEL", "HELLO", false, "hello"),
        ("LOND", "LONDON", false, "London"),
        ("Hel", "Hello", true, "hello"),
        // a capital that is the word's own: apple and us stay
        ("appl", "Apple", false, "Apple"),
        ("U", "US", false, "US"),
        // no word's in capitals, nor all lower case: the data's own spelling
        ("IPH", "IPHONE", false, "iPhone"),
    ] {
        let (list, left) = blocked_words(typed, shown, nine);
        assert_eq!(list, [blocked], "{typed}");
        assert!(!left.contains(&shown.to_string()), "{typed}: {left:?}");
        assert!(typed != "appl" || left.contains(&"apple".to_string()), "{left:?}");
    }
}

// @Uat("EN-27")
#[test]
fn a_word_offered_or_glided_with_a_sentence_starts_capital_is_blocked_as_it_is_written() {
    let mut m = crate::ngram::Ngrams::default();
    for (word, p) in [("<unk>", -7.0), (START, -9.0), ("you", -1.8), ("Hello", -3.0), ("hello", -3.0)] {
        m.unigram(word, p, 0.0).unwrap();
    }
    m.ngram(&[START, "hello"], -0.5, 0.0).unwrap();
    let mut f = Files::default();
    f.put(files::ENGLISH_DATA, crate::english::build(&m).unwrap());
    run(&f, With::default(), |w| {
        w.afresh(ENGLISH);
        w.keys(ENGLISH, "you  ");
        assert!(w.all(ENGLISH).contains(&"Hello".to_string()), "{:?}", w.all(ENGLISH));
        done(w.press(ENGLISH, CandidateAct::Block, "Hello"));
        assert_eq!(w.words(UserWordKind::Blocked), ["hello"]);
        assert!(!w.again(ENGLISH).contains(&"Hello".to_string()));
    });
    f.put(files::ENGLISH_DATA, english(&["Hello", "hello", "Help", "help"]));
    for (shift, caps_lock) in [(true, false), (false, true)] {
        run(&f, With::default(), |w| {
            w.afresh(ENGLISH);
            let glide = GlidePath { shift, caps_lock, ..path("helo", &GlideLayout::qwerty()) };
            let glide = Action::Glide { glide: Some(glide), readings: None };
            w.engines.on_event(ENGLISH, event::CHAR, GLIDE, true, Some(&glide));
            let other = w.all(ENGLISH)[1].clone();
            done(w.press(ENGLISH, CandidateAct::Block, &other));
            assert_eq!(w.words(UserWordKind::Blocked), [other.to_lowercase()]);
        });
    }
}

fn halves() -> Files {
    let mut f = Files::default();
    f.put(files::ENGLISH_DATA, english(&["inform", "action", "tax", "I", "and", "then"]));
    f
}

// the rest of a word is no word of its own: neither corrected nor learned
// @Uat("EN-45")
#[test]
fn the_rest_of_a_word_finished_after_it_was_put_in_stays_as_typed() {
    for (first, rest) in [("inform", "ation"), ("tax", "i"), ("don'", "teh"), ("don’", "teh")] {
        for by_backspace in [true, false] {
            // a space after a word alone is deleted to go on with it
            if by_backspace && !first.chars().all(|c| c.is_ascii_alphabetic()) {
                continue;
            }
            run(&halves(), With::default(), |w| {
                w.afresh(ENGLISH);
                if by_backspace {
                    w.keys(ENGLISH, &format!("{first} "));
                    assert!(!w.event(ENGLISH, event::BACKSPACE, 0).handled, "the app's space to delete");
                } else {
                    w.context(ENGLISH, &format!("my {first}"));
                }
                assert_eq!(lossy(&w.keys(ENGLISH, &format!("{rest} ")).commit), format!("{rest} "), "{first}");
                assert!(!w.engines.english_words().iter().any(|l| l.text == u16s(rest)), "{first}");
                // the next word is one of its own again
                assert_eq!(lossy(&w.keys(ENGLISH, "ation ").commit), "action ");
            });
        }
    }
    run(&halves(), With::default(), |w| {
        w.afresh(ENGLISH);
        w.context(ENGLISH, "tax");
        assert_eq!(lossy(&nine_keys(w, "i").preedit), "i");
        w.afresh(ENGLISH);
        w.context(ENGLISH, "tax");
        assert_eq!(lossy(&w.keys(ENGLISH, "I ").commit), "I ", "a capital typed");
        w.context(ENGLISH, "my 'tis '");
        assert_eq!(lossy(&w.keys(ENGLISH, "teh ").commit), "the ", "an opening quote");
        w.context(ENGLISH, "我");
        assert_eq!(lossy(&w.keys(ENGLISH, "teh ").commit), "the ");
    });
}

// the line Enter makes is not told where nothing is learned
// @Uat("EN-45")
#[test]
fn a_word_after_one_enter_put_in_is_corrected_with_nothing_told_between() {
    run(&halves(), With::default(), |w| {
        let mut on = |event: i32, arg: i32| w.engines.on_event(ENGLISH, event, arg, false, None);
        for c in "then".chars() {
            on(event::CHAR, c as i32);
        }
        assert_eq!(lossy(&on(event::ENTER, 0).commit), "then");
        let last = "teh ".chars().map(|c| on(event::CHAR, c as i32)).last().unwrap();
        assert_eq!(lossy(&last.commit), "the ");
    });
}

// @Uat("EN-45")
#[test]
fn a_word_given_back_with_the_cursor_behind_it_is_gone_on_with() {
    run(&halves(), With::default(), |w| {
        w.afresh(ENGLISH);
        assert_eq!(lossy(&w.keys(ENGLISH, "then teh ").commit), "the ");
        assert!(w.context(ENGLISH, "then the"));
        w.event(ENGLISH, event::CHAR, RECALL);
        assert_eq!(w.pick(ENGLISH, 0), "teh");
        assert_eq!(lossy(&w.keys(ENGLISH, "adn ").commit), "adn ");
    });
}

// @Uat("EN-45")
#[test]
fn a_phrase_ending_in_a_letter_is_gone_on_with() {
    let bytes = halves().0.remove(files::ENGLISH_DATA).unwrap();
    let data = EnglishData::open(&bytes, true).unwrap();
    let phrase = Phrase { key: "zq".into(), order: 1, value: "inf".into() };
    let book = PhraseBook::new(
        CustomPhrases::parse(&CustomPhrases::format(&[phrase])),
        CustomPhrases::empty(),
        Box::new(|_| Ok(())),
    );
    let mut parts = EnglishParts::new(Rc::new(EnglishUser::in_memory()));
    parts.phrases = EnglishPhrases::new(book, Box::new(|| Now::new(2026, 1, 1, 0, 0, 0)));
    let mut s = EnglishSession::new(Some(&data), parts);
    let mut on = |keys: &str| lossy(&keys.encode_utf16().map(|c| s.apply(&Action::key(c))).last().unwrap().commit);
    on("zq");
    let at = s.candidates(0, 10).iter().position(|c| c.text == u16s("inf")).unwrap();
    assert_eq!(lossy(&s.apply(&Action::Pick(at as i32)).commit), "inf");
    let mut on = |keys: &str| lossy(&keys.encode_utf16().map(|c| s.apply(&Action::key(c))).last().unwrap().commit);
    assert_eq!(on("adn "), "adn ");
}

// a sensitive field tells nothing of the line Enter made: the word before it is not before what is glided next
// @Uat("EN-45")
#[test]
fn what_enter_left_behind_in_a_sensitive_field_is_not_before_the_next_word() {
    let bytes = halves().0.remove(files::ENGLISH_DATA).unwrap();
    let data = EnglishData::open(&bytes, true).unwrap();
    let mut s = EnglishSession::new(Some(&data), EnglishParts::new(Rc::new(EnglishUser::in_memory())));
    s.set_learning(false);
    "then".encode_utf16().for_each(|c| drop(s.apply(&Action::key(c))));
    assert_eq!(lossy(&s.apply(&Action::CommitRaw).commit), "then");
    let glide = Action::Glide { glide: Some(path("then", &GlideLayout::qwerty())), readings: None };
    assert_eq!(lossy(&s.apply(&glide).commit), "then ");
}

// @Uat("EN-46")
#[test]
fn a_word_on_the_nine_keys_is_in_lower_case_first_and_a_name_as_it_is_written() {
    let mut m = crate::ngram::Ngrams::default();
    for (word, p) in [("<unk>", -7.0), (START, -9.0), ("the", -1.3), ("Hello", -2.7), ("hello", -3.0), ("Google", -3.0)]
    {
        m.unigram(word, p, 0.0).unwrap();
    }
    let mut f = Files::default();
    f.put(files::ENGLISH_DATA, crate::english::build(&m).unwrap());
    run(&f, With::default(), |w| {
        let mut first = |before: &str, typed: &str| {
            w.reset(ENGLISH);
            w.context(ENGLISH, before);
            nine_keys(w, typed);
            w.all(ENGLISH)
        };
        assert_eq!(first("the ", "hello"), ["hello", "Hello"]);
        assert_eq!(first("the ", "hell")[0], "hello", "a word begun too");
        assert_eq!(first("the ", "google"), ["Google"]);
        // the start of a sentence goes by Shift, which the keyboard presses by the setting
        assert_eq!(first("", "Hello"), ["Hello"]);
        assert_eq!(first("", "hello")[0], "hello");
        // a capital given to it by Shift is the user's
        w.reset(ENGLISH);
        w.context(ENGLISH, "the ");
        nine_keys(w, "Hello");
        w.event(ENGLISH, event::CHAR, i32::from(b' '));
        w.reset(ENGLISH);
        w.context(ENGLISH, "the ");
        nine_keys(w, "hello");
        assert_eq!(w.all(ENGLISH)[0], "Hello");
    });
}

// @Uat("EN-46")
#[test]
fn a_lower_case_past_those_listed_leads_its_capital_all_the_same() {
    let mut m = crate::ngram::Ngrams::default();
    for (word, p) in [("<unk>", -7.0), (START, -9.0), ("the", -1.3), ("US", -2.0), ("us", -2.3)] {
        m.unigram(word, p, 0.0).unwrap();
    }
    for word in ["tp", "tq", "tr", "ts", "up", "uq", "ur", "vp", "vq", "vr", "vs"] {
        m.unigram(word, -2.1, 0.0).unwrap();
    }
    let mut f = Files::default();
    f.put(files::ENGLISH_DATA, crate::english::build(&m).unwrap());
    run(&f, With::default(), |w| {
        w.reset(ENGLISH);
        w.context(ENGLISH, "the ");
        nine_keys(w, "us");
        let all = w.all(ENGLISH);
        assert_eq!((&all[..2], all.len()), (&["us".to_string(), "US".to_string()][..], 10));
    });
}

// @Uat("EN-47")
#[test]
fn a_name_picked_at_a_sentences_start_is_learned_with_its_capital_a_word_without() {
    let mut m = crate::ngram::Ngrams::default();
    let words = [("<unk>", -7.0), (START, -9.0), ("ok", -2.0), ("Hello", -3.0), ("hello", -3.0)];
    for (word, p) in words.into_iter().chain([("Twitter", -3.0), ("twitter", -3.7)]) {
        m.unigram(word, p, 0.0).unwrap();
    }
    for word in ["Twitter", "Hello"] {
        m.ngram(&[START, word], -0.5, 0.0).unwrap();
    }
    let mut f = Files::default();
    f.put(files::ENGLISH_DATA, crate::english::build(&m).unwrap());
    for on in [false, true] {
        run(&f, With::settings(EngineSettings { english_sentence_caps: on, ..shown() }), |w| {
            for shown in ["Twitter", if on { "Hello" } else { "hello" }] {
                w.afresh(ENGLISH);
                w.keys(ENGLISH, "ok  ");
                let at = w.at(ENGLISH, shown);
                w.pick(ENGLISH, at);
            }
            let learned: Vec<String> = w.engines.english_words().iter().map(|w| lossy(&w.text)).collect();
            let has = |t: &str| learned.iter().any(|l| l == t);
            assert!(has("Twitter") && !has("twitter") && has("hello") && !has("Hello"), "{on}: {learned:?}");
        });
    }
}

// @Uat("EN-46")
#[test]
fn the_words_before_choose_the_capital_on_the_nine_keys_and_a_pair_keeps_the_likelier_ones_place() {
    let mut m = crate::ngram::Ngrams::default();
    for (word, p) in [("<unk>", -7.0), (START, -9.0), ("the", -1.3), ("tell", -3.0), ("of", -2.0), ("fed", -4.0)] {
        m.unigram(word, p, 0.0).unwrap();
    }
    for (word, p) in [("up", -2.8), ("us", -3.0), ("US", -3.2), ("Twitter", -3.0), ("twitter", -3.7)] {
        m.unigram(word, p, 0.0).unwrap();
    }
    for (of, p) in [(["the", "US"], -1.0), (["the", "us"], -3.0), (["tell", "us"], -0.5), (["of", "US"], -2.45)] {
        m.ngram(&of, p, 0.0).unwrap();
    }
    m.ngram(&["of", "us"], -2.6, 0.0).unwrap();
    let mut f = Files::default();
    f.put(files::ENGLISH_DATA, crate::english::build(&m).unwrap());
    run(&f, With::default(), |w| {
        for (before, first) in [
            ("fed the ", ["US", "up", "us"]),
            ("tell ", ["us", "up", "US"]),
            // the capital likelier, not clearly: before up all the same, in lower case
            ("fed of ", ["us", "US", "up"]),
            ("fed ", ["up", "us", "US"]),
        ] {
            w.reset(ENGLISH);
            w.context(ENGLISH, before);
            nine_keys(w, "up");
            assert_eq!(w.all(ENGLISH)[..3], first, "{before}");
        }
        w.reset(ENGLISH);
        w.context(ENGLISH, "fed ");
        nine_keys(w, "twitter");
        assert_eq!(w.all(ENGLISH), ["Twitter", "twitter"], "a name for all its lower case");
    });
}

// @Uat("EN-47")
#[test]
fn a_word_predicted_at_a_sentences_start_has_a_capital_by_the_setting_a_name_its_own() {
    let mut m = crate::ngram::Ngrams::default();
    let words = [("<unk>", -7.0), (START, -9.0), ("the", -1.3), ("Hello", -3.0), ("hello", -3.0), ("London", -3.0)];
    for (word, p) in
        words.into_iter().chain([("I", -3.0), ("i", -4.0), ("iPhone", -3.0), ("Twitter", -3.0), ("twitter", -3.7)])
    {
        m.unigram(word, p, 0.0).unwrap();
    }
    for (word, p) in
        [("the", -0.5), ("Hello", -0.6), ("London", -0.7), ("I", -0.8), ("iPhone", -0.9), ("Twitter", -1.0)]
    {
        m.ngram(&[START, word], p, 0.0).unwrap();
    }
    let mut f = Files::default();
    f.put(files::ENGLISH_DATA, crate::english::build(&m).unwrap());
    for (on, offered) in [
        (true, ["The", "Hello", "London", "I", "iPhone", "Twitter"]),
        (false, ["the", "hello", "London", "I", "iPhone", "Twitter"]),
    ] {
        run(&f, With::settings(EngineSettings { english_sentence_caps: on, ..shown() }), |w| {
            w.afresh(ENGLISH);
            w.keys(ENGLISH, "the  ");
            assert_eq!(w.all(ENGLISH)[..6], offered);
            done(w.press(ENGLISH, CandidateAct::Block, offered[1]));
            assert_eq!(w.words(UserWordKind::Blocked), ["hello"]);
        });
    }
}

// @Uat("EN-04")
#[test]
fn only_the_word_given_back_stays_uncorrected_another_typed_in_its_place_does_not() {
    let given_back = |w: &mut World<'_, '_>| {
        w.afresh(ENGLISH);
        assert_eq!(lossy(&w.keys(ENGLISH, "teh ").commit), "the ");
        assert_eq!(lossy(&w.event(ENGLISH, event::BACKSPACE, 0).preedit), "teh");
    };
    let never = |w: &mut World<'_, '_>| -> Vec<String> {
        let words = w.engines.english_words();
        words.iter().filter(|w| w.never_corrected).map(|w| lossy(&w.text)).collect()
    };
    run(&halves(), With::default(), |w| {
        given_back(w);
        (0..3).for_each(|_| drop(w.event(ENGLISH, event::BACKSPACE, 0)));
        assert_eq!(lossy(&w.keys(ENGLISH, "adn ").commit), "and ");
        assert_eq!(never(w), ["teh"]);
    });
    run(&halves(), With::default(), |w| {
        given_back(w);
        w.event(ENGLISH, event::BACKSPACE, 0);
        assert_eq!(lossy(&w.keys(ENGLISH, "h ").commit), "teh ", "typed again as it was");
    });
    // edited into a right word: nothing marked
    run(&halves(), With::default(), |w| {
        given_back(w);
        (0..2).for_each(|_| drop(w.event(ENGLISH, event::BACKSPACE, 0)));
        assert_eq!(lossy(&w.keys(ENGLISH, "hen ").commit), "then ");
        assert_eq!(never(w), ["teh"]);
    });
}

#[test]
fn the_word_as_typed_offered_in_place_of_its_correction_is_not_one_to_block() {
    run(&halves(), With::default(), |w| {
        w.afresh(ENGLISH);
        assert_eq!(lossy(&w.keys(ENGLISH, "then teh ").commit), "the ");
        assert!(w.context(ENGLISH, "then the"));
        w.event(ENGLISH, event::CHAR, RECALL);
        assert_eq!(w.engines.offers(ENGLISH, 0).0, 0);
        assert_eq!(w.pick(ENGLISH, 0), "teh");
    });
}

// typed right later, in the same place
#[test]
fn a_correction_taken_back_is_not_offered_again_on_a_tap() {
    let tapped = |w: &mut World<'_, '_>, back: bool| {
        w.afresh(ENGLISH);
        assert_eq!(lossy(&w.keys(ENGLISH, "then teh ").commit), "the ");
        if back {
            assert_eq!(lossy(&w.event(ENGLISH, event::BACKSPACE, 0).preedit), "teh");
            (0..3).for_each(|_| drop(w.event(ENGLISH, event::BACKSPACE, 0)));
            assert_eq!(lossy(&w.keys(ENGLISH, "the ").commit), "the ");
        }
        w.context(ENGLISH, "then the");
        strings(&w.event(ENGLISH, event::CHAR, RECALL).candidates)
    };
    run(&halves(), With::default(), |w| assert_eq!(tapped(w, false), ["teh"]));
    run(&halves(), With::default(), |w| assert!(!tapped(w, true).contains(&"teh".to_string())));
}
