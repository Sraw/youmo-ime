// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 笔画 through the engines, and full pinyin's 笔画查字.

use crate::small::*;
use youmo_engine::learn::control::learning_op::{
    BlockScope, CandidateAct, LearningOp, LearningResult, Listed, ListedItem, MenuItem,
};
use youmo_engine::learn::record::{Code, kinds};
use youmo_engine::runtime::Engines;
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::im::STROKE;
use youmo_engine::runtime::keyboard::{REMEMBER, STROKE_KEYS, STROKE_ZERO, event};
use youmo_engine::runtime::settings::EngineSettings;
use youmo_engine::session::{Action, Context};
use youmo_engine::text::u16s;

fn blocked(e: &mut Engines<'_>) -> Vec<ListedItem> {
    match e.apply(None, &LearningOp::ListItems(Listed::TableBlocks)) {
        LearningResult::Listed(items) => items,
        r => panic!("{r:?}"),
    }
}

#[test]
fn a_character_blocked_under_its_strokes_is_shown_again_from_the_settings() {
    let disk = Disk::new();
    let w = World::new().on(disk.files());
    let found = |e: &mut Engines<'_>, keys: &str| e.afresh(PINYIN, keys).contains(&"好".to_string());
    w.run(|e| {
        assert!(found(e, "uzp"));
        let at = e.at(PINYIN, "好");
        let LearningResult::Menu(menu) = e.act(PINYIN, CandidateAct::Menu, at, "好") else { panic!() };
        assert_eq!((menu.items, menu.scope), (vec![MenuItem::Block], BlockScope::UnderCode));
        let LearningResult::Done(undo) = e.act(PINYIN, CandidateAct::Block, at, "好") else { panic!() };
        assert!(!e.listed(PINYIN).contains(&"好".to_string()));
        e.apply(Some(PINYIN), &LearningOp::Undo(undo));
        assert!(found(e, "uzp"));
        let at = e.at(PINYIN, "好");
        e.press(PINYIN, event::BLOCK, at);
        assert_eq!(["uzp", "uzph", "hao"].map(|keys| found(e, keys)), [false, true, true], "under those strokes alone");
    });
    w.run(|e| {
        assert!(!found(e, "uzp"));
        let items = blocked(e);
        assert_eq!(items.len(), 1);
        let code = Code::new(kinds::table(&u16s("strokes")), u16s("zp"));
        assert_eq!((items[0].code.as_ref(), &items[0].text, items[0].blocked), (Some(&code), &u16s("好"), true));
        e.apply(None, &LearningOp::RemoveItems(items));
        assert!(blocked(e).is_empty() && found(e, "uzp"));
    });
}

#[test]
fn a_hardware_keyboard_types_strokes_and_the_wildcard_and_split_only_while_typing() {
    World::new().run(|e| {
        e.reset(STROKE);
        let mut hard = |c: char| e.press(STROKE, event::HARD_CHAR, c as i32);
        assert!(!hard('\'').handled && !hard('*').handled, "idle they are the app's to type");
        hard('z');
        hard('p');
        assert_eq!(text(&hard('*').preedit), "乛丿＊");
        assert_eq!(text(&hard('\'').preedit), "乛丿＊'");
        assert_eq!(text(&e.press(STROKE, event::ENTER, 0).commit), "乛丿＊'");
        e.press(STROKE, event::HARD_CHAR, 'p' as i32);
        assert!(e.press(STROKE, event::ESCAPE, 0).preedit.is_empty());
        for c in "zphzsh".chars() {
            e.press(STROKE, event::HARD_CHAR, c as i32);
        }
        let ended = e.press(STROKE, event::HARD_CHAR, 'a' as i32);
        assert_eq!((text(&ended.commit).as_str(), ended.handled), ("好", false));
    });
}

#[test]
fn the_screens_zero_ends_the_input_each_parts_first_going_in_before_it() {
    use youmo_engine::stroke::{StrokeKeys, Strokes};
    World::new().run(|e| {
        e.reset(STROKE);
        let key = |c: u16| STROKE_KEYS.0 + StrokeKeys::CHARS.iter().position(|&k| k == c).unwrap() as i32;
        let stroked = |keys: &str| -> Vec<i32> {
            let at = |c: u16| Strokes::KEYS.iter().position(|&k| k == c).unwrap();
            keys.encode_utf16().map(|c| STROKE_KEYS.0 + at(c) as i32).collect()
        };
        let idle = e.press(STROKE, event::CHAR, STROKE_ZERO);
        assert_eq!((text(&idle.commit).as_str(), idle.handled), ("0", true));
        e.codes(STROKE, &stroked("zphzsh"));
        // the second part led by 通配, so that no word is composed
        e.codes(STROKE, &[key(StrokeKeys::SPLIT), key(StrokeKeys::ANY)]);
        assert!(text(&e.codes(STROKE, &stroked("snpzsn")).preedit).contains('\''));
        let ended = e.press(STROKE, event::CHAR, STROKE_ZERO);
        assert_eq!((text(&ended.commit).as_str(), ended.preedit.len(), ended.handled), ("好你0", 0, true));
    });
}

#[test]
fn a_word_remembered_is_the_users_and_its_undo_takes_it_back_even_after_a_switch() {
    let disk = Disk::new();
    let mut w = World::new().on(disk.files());
    w.put(files::STROKE_DATA, strokes(&[("你", "psnpzsn"), ("好", "zphzsh"), ("拟", "hshnpn")]));
    w.run(|e| {
        e.reset(STROKE);
        e.context(STROKE, &Context { started: true, ..Context::of(Vec::new()) }, true);
        e.keys(STROKE, "zphzsh");
        assert_eq!(e.pick(STROKE, "好"), "好");
        e.keys(STROKE, "hshnpn");
        let at = e.at(STROKE, "拟");
        let offer = e.press(STROKE, event::PICK, at).word_offer.expect("offered");
        assert_eq!(offer.words.iter().map(|w| text(&w.text)).collect::<Vec<_>>(), ["好拟"]);
        e.sent(STROKE, REMEMBER, &Action::OfferShown(offer.id));
        let tap = Action::Remember { id: offer.id, index: 0, before: u16s("好拟") };
        assert_eq!(e.sent(STROKE, REMEMBER, &tap).remembered.map(|r| text(&r.text)), Some("好拟".into()));
        let mine = |e: &mut Engines<'_>| e.all_user_words().iter().any(|w| w.text == u16s("好拟"));
        assert!(mine(e));
        assert!(e.afresh(PINYIN, "haoni").contains(&"好拟".to_string()));
        e.reset(PINYIN);
        e.sent(PINYIN, REMEMBER, &Action::Unremember { text: u16s("好拟"), code: offer.words[0].code.clone() });
        assert!(!mine(e));
    });
}

// no prediction shown after the commit, so nothing but the key passed on ends the context
#[test]
fn enter_passed_on_to_the_app_drops_what_was_committed_before() {
    let mut w = World::new();
    w.settings = EngineSettings { prediction: false, ..EngineSettings::default() };
    for (enter, want) in [(false, ["拟", "你"]), (true, ["你", "拟"])] {
        w.run(|e| {
            e.reset(PINYIN);
            e.keys(PINYIN, "hao");
            assert_eq!(text(&e.keys(PINYIN, " ").commit), "好");
            if enter {
                e.press(PINYIN, event::ENTER, 0);
            }
            assert_eq!(listed(&e.keys(PINYIN, "ni")), want, "Enter: {enter}");
        });
    }
}
