// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Glides through the doors: what each input method reads, and the user's words and blocks in them.

use crate::fixture::{Dir, Files, WBX, With, World, done, path, run, strings};
use youmo_engine::glide::GlideLayout;
use youmo_engine::learn::control::learning_op::{BlockScope, CandidateAct, Listed, MenuItem};
use youmo_engine::pinyin::NineKeyLetters;
use youmo_engine::runtime::UserWordKind;
use youmo_engine::runtime::im::{ENGLISH, PINYIN, SHUANGPIN, T9, WUBI};
use youmo_engine::runtime::keyboard::event;
use youmo_engine::text::lossy;

#[test]
fn a_glide_in_pinyin_goes_on_after_one_and_after_a_lone_stroke_key() {
    run(&Files::default(), With::default(), |w| {
        assert_eq!(lossy(&w.glided(PINYIN, "ni").preedit).replace(' ', ""), "ni");
        assert_eq!(strings(&w.glided(PINYIN, "hao").candidates)[0], "你好");
        w.afresh(PINYIN);
        w.keys(PINYIN, "u");
        let s = w.glided(PINYIN, "hao");
        assert_eq!((lossy(&s.commit), &strings(&s.candidates)[0][..]), (String::new(), "好"));
    });
}

#[test]
fn a_glide_after_a_character_looked_up_by_strokes_commits_it() {
    run(&Files::default(), With::default(), |w| {
        w.keys(PINYIN, "uz");
        let s = w.glided(PINYIN, "hao");
        assert_eq!((&lossy(&s.commit)[..], &strings(&s.candidates)[0][..]), ("好", "好"));
    });
}

#[test]
fn a_glide_reads_the_keys_of_the_input_method_it_is_made_in() {
    run(&Files::default(), With::default(), |w| {
        assert_eq!(lossy(&w.glided(ENGLISH, "the").commit), "the ");
        assert_eq!(w.glides(SHUANGPIN, "ni")[0], "你");
        assert_eq!(w.glides(WUBI, "wqiy")[0], "你");
        let s = w.glided(WUBI, "vbg");
        assert_eq!((&lossy(&s.commit)[..], &strings(&s.candidates)[0][..]), ("你", "好"));
        assert!(w.engines.glide("keyboard-de", &path("ni", &GlideLayout::qwerty())).is_none());
    });
}

// the letters glided, not 426's other readings (gan, ian …)
#[test]
fn the_nine_keys_glide_their_letters_typed_as_themselves() {
    let nine = GlideLayout::nine_keys(NineKeyLetters::standard());
    run(&Files::default(), With::default(), |w| {
        let s = w.glided_on(T9, "hao", &nine);
        assert_eq!(lossy(&s.preedit).replace(' ', "").to_lowercase(), "hao");
        assert_eq!(strings(&w.glided_on(T9, "ni", &nine).candidates)[0], "好拟");
    });
}

// full pinyin's letters in pairs on ten keys share keys as the nine do: the keyed session reads the path
#[test]
fn a_glide_over_keys_with_two_letters_is_read_on_the_grouped_keyboard() {
    run(&Files::default(), With::default(), |w| {
        let nine = GlideLayout::nine_keys(NineKeyLetters::standard());
        let s = w.glided_on(PINYIN, "hao", &nine);
        assert!(strings(&s.candidates).contains(&"好".to_string()), "{:?}", strings(&s.candidates));
        // a later glide over the letters apart goes back
        assert_eq!(strings(&w.glided(PINYIN, "ni").candidates)[0], "你");
    });
}

// 小穴, one of the coarse words, read niao here: a bend away from ni'hao
const COARSE: [(&str, f32, &str); 4] =
    [("你好", -1.0, "ni hao"), ("小穴", -3.0, "niao"), ("你", -2.0, "ni"), ("好", -2.5, "hao")];

#[test]
fn a_coarse_word_is_glided_only_once_the_user_adds_it_and_not_with_habits_off() {
    let coarse = "小穴".to_string();
    run(&Files::with_words(&COARSE), With::default(), |w| {
        let shown = w.glides(PINYIN, "nihao");
        assert!(shown[0] == "你好" && !shown.contains(&coarse), "{shown:?}");
        assert!(w.engines.add_word("小穴", "ni'ao"));
        assert_eq!(w.glides(PINYIN, "nihao")[..2], ["你好", "小穴"]);
        w.engines.set_use_habits(false);
        assert!(!w.glides(PINYIN, "nihao").contains(&coarse));
        w.engines.set_use_habits(true);
        assert!(w.glides(PINYIN, "nihao").contains(&coarse));
    });
}

const NIAO: [(&str, f32, &str); 5] =
    [("你好", -1.0, "ni hao"), ("鸟", -3.0, "niao"), ("尿", -4.0, "niao"), ("你", -2.0, "ni"), ("好", -2.5, "hao")];

#[test]
fn a_word_blocked_leaves_its_reading_to_the_next_in_a_glide() {
    run(&Files::with_words(&NIAO), With::default(), |w| {
        assert_eq!(w.glides(PINYIN, "nihao")[..2], ["你好", "鸟"]);
        assert!(w.engines.block_word("鸟", "niao"));
        let shown = w.glides(PINYIN, "nihao");
        assert!(shown[..2] == ["你好", "尿"] && !shown.contains(&"鸟".to_string()), "{shown:?}");
    });
}

#[test]
fn a_word_learned_goes_before_the_likelier_one_of_its_reading_in_a_glide() {
    run(&Files::with_words(&NIAO), With::default(), |w| {
        assert_eq!(w.glides(PINYIN, "nihao")[..2], ["你好", "鸟"]);
        (0..3).for_each(|_| w.picked(PINYIN, "niao", "尿"));
        assert_eq!(w.glides(PINYIN, "nihao")[..2], ["你好", "尿"]);
    });
}

// niao likelier than ni'hao: the path reads 鸟 first, 你好 another reading's
fn other_reading() -> Files {
    Files::with_words(&[("鸟", -2.0, "niao"), ("你好", -3.0, "ni hao"), ("好", -2.5, "hao"), ("你", -2.0, "ni")])
}

#[test]
fn another_readings_word_is_blocked_as_it_reads_till_unblocked() {
    let dir = Dir::new();
    let word = "你好".to_string();
    let files = other_reading();
    run(&files, With::dir(&dir), |w| {
        assert_eq!(w.glides(PINYIN, "nihao")[..2], ["鸟", "你好"]);
        let m = w.menu(PINYIN, "你好");
        assert_eq!((m.items, m.scope), (vec![MenuItem::Block], BlockScope::Everywhere));
        let token = done(w.press(PINYIN, CandidateAct::Block, "你好"));
        assert!(!w.all(PINYIN).contains(&word));
        let blocked = w.engines.user_words(UserWordKind::Blocked);
        assert_eq!(
            (blocked.len(), lossy(&blocked[0].text), lossy(&blocked[0].pinyin)),
            (1, word.clone(), "ni hao".into())
        );
        w.undo(PINYIN, token);
        assert!(w.words(UserWordKind::Blocked).is_empty());
        assert!(w.glides(PINYIN, "nihao").contains(&word));
        w.event(PINYIN, event::BLOCK, 1);
        assert!(!w.glides(PINYIN, "nihao").contains(&word));
    });
    run(&files, With::dir(&dir), |w| {
        assert!(!w.glides(PINYIN, "nihao").contains(&word));
        let blocked = w.engines.user_words(UserWordKind::Blocked);
        w.engines.remove_words(&blocked);
        assert!(w.glides(PINYIN, "nihao").contains(&word));
    });
}

// a word at vbgf, 好 a key short of it
fn wubi_word() -> Files {
    let mut f = Files::default();
    f.table(WBX, &[("wqiy", "你"), ("vbg", "好"), ("vbgf", "你好")]);
    f
}

#[test]
fn a_table_glide_leaves_out_a_word_blocked_in_pinyin_never_a_character() {
    run(&wubi_word(), With::default(), |w| {
        assert_eq!(w.glides(WUBI, "vbgf")[0], "你好");
        assert!(w.engines.block_word("好", "hao") && w.engines.block_word("你好", "ni'hao"));
        assert_eq!(w.glides(WUBI, "vbg")[0], "好");
        assert!(!w.glides(WUBI, "vbgf").contains(&"你好".to_string()));
    });
}

#[test]
fn a_table_glides_other_word_is_blocked_everywhere() {
    run(&wubi_word(), With::default(), |w| {
        let shown = w.glides(WUBI, "vbg");
        assert!(shown[0] != "你好" && shown.contains(&"你好".to_string()), "{shown:?}");
        assert_eq!(w.menu(WUBI, "你好").scope, BlockScope::Everywhere);
        done(w.press(WUBI, CandidateAct::Block, "你好"));
        assert_eq!(w.words(UserWordKind::Blocked), ["你好"]);
    });
}

#[test]
fn a_table_glides_other_reading_is_blocked_under_its_code() {
    let dir = Dir::new();
    let hao = "好".to_string();
    run(&wubi_word(), With::dir(&dir), |w| {
        let shown = w.glides(WUBI, "vbgf");
        assert!(shown[0] != hao && shown.contains(&hao), "{shown:?}");
        assert_eq!(w.menu(WUBI, "好").scope, BlockScope::UnderCode);
        let token = done(w.press(WUBI, CandidateAct::Block, "好"));
        let listed = w.listed(Listed::TableBlocks);
        assert_eq!(listed.iter().map(|i| lossy(&i.code.as_ref().unwrap().keys)).collect::<Vec<_>>(), ["vbg"]);
        assert!(!w.offered(WUBI, "vbg").contains(&hao));
        w.undo(WUBI, token);
        assert!(w.offered(WUBI, "vbg").contains(&hao));
    });
}

// 你 and 拟 at one code, 你 the likelier
fn shared_code() -> Files {
    let mut f = Files::default();
    f.table(WBX, &[("wqiy", "你"), ("wqiy", "拟")]);
    f
}

#[test]
fn a_table_glide_goes_by_the_picks_and_blocks_under_the_code() {
    let dir = Dir::new();
    let pick_second = |w: &mut World<'_, '_>| {
        w.reset(WUBI);
        w.keys(WUBI, "wqiy");
        let at = w.at(WUBI, "拟");
        assert_eq!(w.pick(WUBI, at), "拟");
    };
    run(&shared_code(), With::default(), |w| {
        assert_eq!(w.glides(WUBI, "wqiy")[0], "你");
        let pinyin = w.offered(PINYIN, "ni");
        (0..3).for_each(|_| pick_second(w));
        assert_eq!(w.glides(WUBI, "wqiy")[0], "拟");
        assert_eq!(w.offered(PINYIN, "ni"), pinyin);
    });
    run(&shared_code(), With::dir(&dir), |w| {
        assert_eq!(w.glides(WUBI, "wqiy")[0], "你");
        w.reset(WUBI);
        assert_eq!(w.typed(WUBI, "wqiy")[0], "你");
        w.event(WUBI, event::BLOCK, 0);
        assert_eq!(w.glides(WUBI, "wqiy")[0], "拟");
    });
}
