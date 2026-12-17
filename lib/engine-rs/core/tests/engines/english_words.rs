// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! English's words blocked from a long press, and what else the settings have of its words.

use crate::fixture::{Dir, Files, With, World, done, english, run, shown, strings};
use std::fs;
use youmo_engine::learn::control::learning_op::{CandidateAct, MenuItem};
use youmo_engine::learn::control::{BackupOp, LearningOp};
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::im::{ENGLISH, PINYIN};
use youmo_engine::runtime::keyboard::event;
use youmo_engine::runtime::settings::EngineSettings;
use youmo_engine::runtime::{UserWord, UserWordKind};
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
