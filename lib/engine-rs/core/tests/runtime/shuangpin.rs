// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 双拼 through the engines: 拆字 and 笔画查字 after a capital U, and the 18 keys and nine keys beside the full ones.

use crate::small::*;
use youmo_engine::learn::control::learning_op::{CandidateAct, LearningResult};
use youmo_engine::learn::record::kinds;
use youmo_engine::pinyin::{NineKeyLetters, ShuangpinScheme, syllables};
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::im::{PINYIN, SHUANGPIN};
use youmo_engine::runtime::keyboard::{CHAIZI_KEYBOARDS, CHAIZI_U, event, keyboard_of_code};
use youmo_engine::runtime::settings::{EngineSettings, SCHEMES};
use youmo_engine::session::Action;
use youmo_engine::text::u16s;

fn world(settings: EngineSettings) -> World {
    let mut w = World::new();
    w.put(files::CHAIZI_DATA, "niuniuniu\t你\nhaohao\t好\npingdao\t渆\n".into());
    w.settings = settings;
    w
}

fn scheme(name: &str) -> EngineSettings {
    EngineSettings { shuangpin: name.into(), ..EngineSettings::default() }
}

// @Uat("SP-81")
#[test]
fn after_a_capital_u_only_a_word_the_dictionary_has_is_learned() {
    let words = || {
        Pinyin::new().word("你", -2.0, "ni").word("好", -2.5, "hao").word("盘", -3.0, "pan").word("U盘", -3.0, "U pan")
    };
    for (keys, pick, learned) in [("Upj", "U盘", true), ("Unihk", "U你好", false), ("nihk", "你好", true)] {
        let disk = Disk::new();
        World::of(words()).on(disk.files()).run(|e| {
            e.reset(SHUANGPIN);
            e.keys(SHUANGPIN, keys);
            assert_eq!(e.pick(SHUANGPIN, pick), pick);
        });
        let records = format!("{:?}", disk.records());
        let shown = if learned { pick } else { "U你" };
        assert_eq!(records.contains(&format!("{:?}", u16s(shown))[1..].replace(']', "")), learned, "{pick}: {records}");
    }
}

#[test]
fn a_capital_u_reads_the_parts_in_the_schemes_keys_or_full_pinyin() {
    world(EngineSettings::default()).run(|e| {
        assert_eq!(e.afresh(SHUANGPIN, "Unqnqnq")[0], "你");
        e.reset(SHUANGPIN);
        assert_eq!(text(&e.keys(SHUANGPIN, "Uhkhk").preedit), "U hao hao");
        e.reset(SHUANGPIN);
        // read so by full pinyin alone: shown as spelt, not as 双拼 cuts the keys
        let spelt = e.keys(SHUANGPIN, "Uniuniuniu");
        assert_eq!((listed(&spelt)[0].as_str(), text(&spelt.preedit).as_str()), ("你", "U niu niu niu"));
        assert_eq!(text(&e.press(SHUANGPIN, event::ENTER, 0).commit), "Uniuniuniu", "the keys pressed");
    });
    world(EngineSettings { shuangpin_keys_shown: true, ..EngineSettings::default() }).run(|e| {
        assert_eq!(text(&e.keys(SHUANGPIN, "Uhkhk").preedit), "U hk hk");
        e.reset(SHUANGPIN);
        assert_eq!(text(&e.keys(SHUANGPIN, "Uniuniuniu").preedit), "U niu niu niu");
    });
}

// @Uat("SP-81")
#[test]
fn a_space_or_digit_right_after_the_capital_goes_in_after_it() {
    for name in ["Ziranma", "Luan17"] {
        world(scheme(name)).run(|e| {
            for c in [' ', '1', '2'] {
                assert_eq!(text(&e.keys(SHUANGPIN, "U").preedit), "U");
                let after = e.press(SHUANGPIN, event::CHAR, c as i32);
                assert_eq!(
                    (text(&after.commit).as_str(), after.handled, after.preedit.len()),
                    ("U", false, 0),
                    "{name} {c}"
                );
            }
        });
    }
}

// @Uat("SP-81")
#[test]
fn the_capital_goes_in_before_what_a_long_press_or_a_paste_puts_after_it() {
    world(scheme("Ziranma")).run(|e| {
        // the capital alone, and strokes no character has; 全拼's u alike
        for (im, keys) in
            [(SHUANGPIN, "U"), (SHUANGPIN, "Uhhhhhhhhhhhhhhhh"), (PINYIN, "u"), (PINYIN, "uhhhhhhhhhhhhhhhh")]
        {
            assert!(!e.keys(im, keys).preedit.is_empty(), "{keys}");
            let after = e.press(im, event::COMMIT_FIRST, 0);
            assert_eq!((text(&after.commit).as_str(), after.preedit.len()), (keys, 0));
        }
    });
    // the other keyboards' U, which find no strokes
    let keys = CHAIZI_KEYBOARDS.iter().enumerate().map(|(at, k)| ("Ziranma", k.1, k.0, CHAIZI_U.0 + at as i32));
    for (name, im, keyboard, key) in keys.chain([("Luan17", SHUANGPIN, SHUANGPIN, 'U' as i32)]) {
        world(scheme(name)).run(|e| {
            let before = e.press(im, event::CHAR, key);
            assert_eq!(text(&before.preedit), "U", "{keyboard}");
            let after = e.press(im, event::COMMIT_FIRST, 0);
            assert_eq!((text(&after.commit).as_str(), after.preedit.len()), ("U", 0), "{name} {keyboard}");
        });
    }
}

// @Uat("SP-81")
#[test]
fn a_space_or_digit_with_no_stroke_found_leaves_the_code() {
    world(scheme("Ziranma")).run(|e| {
        let none = "h".repeat(16);
        for (im, keys) in [(PINYIN, "u".into()), (PINYIN, format!("u{none}")), (SHUANGPIN, format!("U{none}"))] {
            let typed = text(&e.keys(im, &keys).preedit);
            assert!(!typed.is_empty(), "{keys}");
            for c in [' ', '1', '2'] {
                let after = e.press(im, event::CHAR, c as i32);
                assert_eq!(
                    (text(&after.commit).as_str(), text(&after.preedit)),
                    ("", typed.clone()),
                    "{im} {keys} {c}"
                );
            }
            e.reset(im);
        }
    });
}

// @Uat("SP-82")
#[test]
fn microsofts_semicolon_goes_on_in_the_parts() {
    world(scheme("MS")).run(|e| {
        for c in "Up;dk".chars() {
            let s = e.press(SHUANGPIN, event::CHAR, c as i32);
            assert!(s.commit.is_empty() && s.handled, "{c}");
        }
        assert_eq!(e.listed(SHUANGPIN)[0], "渆");
    });
}

// @Uat("SP-82")
#[test]
fn a_character_of_its_parts_is_not_learned_and_once_blocked_not_offered() {
    let disk = Disk::new();
    world(EngineSettings::default()).on(disk.files()).run(|e| {
        e.reset(SHUANGPIN);
        e.keys(SHUANGPIN, "Unqnqnq");
        assert_eq!(e.pick(SHUANGPIN, "你"), "你");
        assert!(e.all_user_words().is_empty());
        assert_eq!(e.afresh(SHUANGPIN, "Unqnqnq")[0], "你");
        e.press(SHUANGPIN, event::BLOCK, 0);
        assert!(!e.afresh(SHUANGPIN, "Unqnqnq").contains(&"你".to_string()));
    });
}

#[test]
fn every_scheme_takes_the_capital_u() {
    let hao = syllables().id("hao");
    for (name, own) in SCHEMES {
        let hao = ShuangpinScheme::named(own).unwrap().encode(hao).unwrap();
        world(scheme(name)).run(|e| {
            let u = e.keys(SHUANGPIN, "U");
            assert_eq!((u.handled, text(&u.preedit).as_str()), (true, "U"), "{name}");
            assert_eq!(listed(&e.keys(SHUANGPIN, &format!("{hao}{hao}")))[0], "好", "{name}");
        });
    }
}

// 乱序17's screen has no p, so no stroke goes after its U
// @Uat("SP-82")
#[test]
fn luan17s_u_reads_parts_but_no_strokes() {
    let with = |name: &str| {
        let mut w = world(scheme(name));
        w.put(files::STROKE_DATA, strokes(&[("乙", "z")]));
        w
    };
    with("Ziranma").run(|e| assert_eq!(e.afresh(SHUANGPIN, "Uz")[0], "乙"));
    with("Luan17").run(|e| {
        let niu = ShuangpinScheme::named("LUAN17").unwrap().encode(syllables().id("niu")).unwrap();
        assert_eq!(e.afresh(SHUANGPIN, &format!("U{niu}{niu}{niu}"))[0], "你");
        e.reset(SHUANGPIN);
        let z = e.keys(SHUANGPIN, "Uz");
        assert!(text(&z.preedit).starts_with('U') && !listed(&z).contains(&"乙".to_string()), "{:?}", listed(&z));
    });
}

// @Uat("SP-81", "SP-82")
#[test]
fn a_capital_u_then_no_parts_is_the_capital_and_then_strokes_finds_by_strokes() {
    world(EngineSettings::default()).run(|e| {
        // n is a stroke: the lookup hands the keys back at i
        let s = e.keys(SHUANGPIN, "Unihk");
        assert_eq!(text(&s.preedit), "U ni hao");
        assert!(listed(&s).contains(&"U你好".to_string()) && listed(&s)[0] != "你", "{:?}", listed(&s));
        e.reset(SHUANGPIN);
        let s = e.keys(SHUANGPIN, "Upsnpzsn");
        assert_eq!(listed(&s)[0], "你");
        assert!(text(&s.preedit).starts_with('U'));
        assert_eq!(text(&e.press(SHUANGPIN, event::PICK, 0).commit), "你");
    });
}

#[test]
fn caps_lock_or_the_switch_off_leave_the_capital_to_the_app() {
    world(EngineSettings::default()).run(|e| {
        let locked = Action::Key { char: 'U' as u16, glided: false, at: 0.0, touch: None, caps_lock: true };
        let s = e.sent(SHUANGPIN, 'U' as i32, &locked);
        assert!(!s.handled && s.preedit.is_empty());
        // while typing it ends the input as any capital does
        e.keys(SHUANGPIN, "ni");
        let mid = e.keys(SHUANGPIN, "U");
        assert!(!mid.handled && mid.preedit.is_empty() && !mid.commit.is_empty());
    });
    world(EngineSettings { chaizi: false, ..EngineSettings::default() }).run(|e| {
        let s = e.keys(SHUANGPIN, "U");
        assert!(!s.handled && s.preedit.is_empty());
    });
}

// 自然码, the default: nihk is ni hao
#[test]
fn the_eighteen_keys_read_each_group_and_are_learned_apart() {
    let g18 = NineKeyLetters::g18();
    World::new().on(Disk::new().files()).run(|e| {
        e.reset(SHUANGPIN);
        let s = e.codes(SHUANGPIN, &codes(g18, "nihk"));
        assert!(listed(&s).iter().take(3).any(|t| t == "你好"), "{:?}", listed(&s));
        assert!(s.syllables.contains(&u16s("ni")));
        for _ in 0..2 {
            e.reset(SHUANGPIN);
            e.codes(SHUANGPIN, &codes(g18, "ni"));
            e.pick(SHUANGPIN, "拟");
        }
        e.reset(SHUANGPIN);
        e.before(SHUANGPIN, "");
        e.codes(SHUANGPIN, &codes(g18, "ni"));
        let at = e.at(SHUANGPIN, "拟");
        let LearningResult::Menu(menu) = e.act(SHUANGPIN, CandidateAct::Menu, at, "拟") else { panic!() };
        let tag = u16s(&g18.tag());
        assert_eq!(menu.why.unwrap().code.unwrap().kind, kinds::shuangpin_keys(&u16s("Ziranma"), &tag));
        assert_eq!(e.afresh(SHUANGPIN, "ni")[0], "你", "not learned on the 26 keys");
    });
}

#[test]
fn a_hardware_letter_or_another_keyboards_code_turns_to_its_session() {
    World::new().run(|e| {
        e.reset(SHUANGPIN);
        e.codes(SHUANGPIN, &codes(NineKeyLetters::g18(), "ni"));
        let n = e.keys(SHUANGPIN, "n");
        assert!(!n.commit.is_empty() && n.commit.iter().all(|&c| keyboard_of_code(c as i32, None).is_none()));
        assert!(listed(&e.keys(SHUANGPIN, "i")).contains(&"你".to_string()));
        let nine = e.codes(SHUANGPIN, &codes(NineKeyLetters::nine_sp(), "n"));
        assert_eq!(text(&nine.commit), "ni");
        e.codes(SHUANGPIN, &codes(NineKeyLetters::nine_sp(), "ihk"));
        e.at(SHUANGPIN, "你好");
    });
}

// the hardware keyboard's ; is a key of 微软's; the screen's, and one the scheme does not type, a mark after what the 18
// keys typed: 你；, never ni；
// @Uat("HK-45")
#[test]
fn a_semicolon_is_a_key_only_where_the_scheme_types_it_on_a_hardware_keyboard() {
    let ni = codes(NineKeyLetters::g18(), "ni");
    world(scheme("MS")).run(|e| {
        e.reset(SHUANGPIN);
        e.codes(SHUANGPIN, &ni);
        assert!(!e.keys(SHUANGPIN, "d").commit.is_empty());
        let ding = e.press(SHUANGPIN, event::HARD_CHAR, ';' as i32);
        assert_eq!((text(&ding.commit).as_str(), text(&ding.preedit).replace(' ', "").as_str()), ("", "d;"));
    });
    for (name, event) in [("MS", event::CHAR), ("Ziranma", event::HARD_CHAR)] {
        world(scheme(name)).run(|e| {
            e.reset(SHUANGPIN);
            let first = listed(&e.codes(SHUANGPIN, &ni))[0].clone();
            let s = text(&e.press(SHUANGPIN, event, ';' as i32).commit);
            assert!(s.starts_with(&first) && !s.starts_with("ni"), "{name}: {s}");
        });
    }
}
