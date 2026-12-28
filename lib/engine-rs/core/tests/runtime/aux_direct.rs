// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The two ways into the aux code through the engines, 形 and 辅助码直接接着打, each switched for itself.

use crate::small::*;
use youmo_engine::pinyin::NineKeyLetters;
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::im::{
    PINYIN, PINYIN_KEYS, PINYIN_KEYS_OWN, PINYIN_KEYS18, SHUANGPIN, SHUANGPIN_KEYS_OWN, SHUANGPIN_KEYS14,
    SHUANGPIN_KEYS18, SHUANGPIN_NINE, T9, ZHUYIN, ZHUYIN_NINE,
};
use youmo_engine::runtime::keyboard::{event, filter_key};
use youmo_engine::runtime::settings::{LUAN17, own_of};
use youmo_engine::session::Snapshot;
use youmo_engine::stroke::FilterAct;
use youmo_engine::stroke::aux_code::{AuxScheme, IMPORTED};

fn world(button: bool, direct: bool) -> World {
    let words = Pinyin::new()
        .word("双", -3.0, "shuang")
        .word("拼", -3.0, "pin")
        .word("平", -2.5, "ping")
        .word("品", -3.5, "pin")
        .word("双拼", -4.0, "shuang pin")
        .word("发", -2.0, "fa");
    let mut w = World::of(words);
    w.settings.shuangpin = "Xiaohe".into();
    w.put(files::AUX_CODE_DATA, "双=yy\n拼=fk\n拼=gv\n品=kk\n发=ff\n".into());
    w.settings.aux_code = AuxScheme::Ziranma;
    w.settings.aux_button = button;
    w.settings.aux_direct = direct;
    w
}

const TILDE: i32 = b'`' as i32;

// @Uat("SP-133", "HK-70")
#[test]
fn each_way_into_the_code_is_switched_for_itself() {
    for (button, direct) in [(true, true), (true, false), (false, true), (false, false)] {
        world(button, direct).run(|e| {
            let s = e.keys(SHUANGPIN, "ulpbf");
            assert_eq!(text(&s.preedit).contains('·'), direct, "{button} {direct}: {}", text(&s.preedit));
            assert_eq!(s.aux_code_offered, button);
            e.press(SHUANGPIN, event::BACKSPACE, 0);
            // the key of 形 goes with it, and is the mark it is elsewhere
            let s = e.press(SHUANGPIN, event::CHAR, TILDE);
            assert_eq!(s.aux_code_on, button);
        });
    }
}

// @Uat("SP-133")
#[test]
fn while_the_form_key_is_lit_the_code_is_typed_there() {
    world(true, true).run(|e| {
        e.keys(SHUANGPIN, "ulpb");
        assert!(e.press(SHUANGPIN, event::CHAR, filter_key(FilterAct::Aux)).aux_code_on);
        assert_eq!(listed(&e.keys(SHUANGPIN, "y"))[0], "双拼", "the first character's");
    });
}

// each keyboard that types 双拼 (shuangpin) and then 拼's f: the session, whether 双拼's, and its keys, none a letter each
type Board = (&'static str, bool, Option<NineKeyLetters>);

const OWN: [&str; 12] = ["qw", "er", "ty", "ui", "op", "as", "df", "gh", "jkl", "zxcv", "bn", "m"];

fn boards() -> Vec<Board> {
    let own = own_of(&OWN);
    let (g14, g18) = (NineKeyLetters::g14(), NineKeyLetters::g18());
    vec![
        (PINYIN, false, None),
        (PINYIN_KEYS18, false, Some(g18.clone())),
        (PINYIN_KEYS, false, Some(g14.clone())),
        (PINYIN_KEYS_OWN, false, own.clone()),
        (T9, false, Some(NineKeyLetters::standard().clone())),
        (SHUANGPIN, true, None),
        (SHUANGPIN_KEYS18, true, Some(g18.clone())),
        (SHUANGPIN_KEYS14, true, Some(g14.clone())),
        (SHUANGPIN_KEYS_OWN, true, own),
        (SHUANGPIN_NINE, true, Some(NineKeyLetters::nine_sp().clone())),
    ]
}

fn on_board(mut w: World) -> World {
    w.settings.own_keys = Some(OWN.map(String::from).to_vec());
    w
}

/// [full] or [double], as the board is, typed key by key and two ⌫: every snapshot.
fn typed(w: &World, (im, sp, letters): &Board, full: &str, double: &str) -> Vec<Snapshot> {
    let keys = if *sp { double } else { full };
    let keys = letters.as_ref().map_or_else(|| keys.chars().map(|c| c as i32).collect(), |l| codes(l, keys));
    w.run(|e| {
        let mut all: Vec<Snapshot> = keys.iter().map(|&c| e.press(im, event::CHAR, c)).collect();
        all.extend((0..2).map(|_| e.press(im, event::BACKSPACE, 0)));
        all
    })
}

// @Uat("SP-140")
#[test]
fn the_code_is_typed_straight_on_wherever_there_is_an_aux_code() {
    let mut wrong = Vec::new();
    for board in boards() {
        let all = typed(&on_board(world(false, true)), &board, "shuangpinf", "ulpbf");
        let [.., page, back, _] = &all[..] else { panic!() };
        let row = text(&page.preedit);
        // one key of ⌫ takes the code
        if listed(page)[0] != "双拼" || !row.ends_with(" ·f") || text(&back.preedit).contains('·') {
            wrong.push(format!("{}: {row} {:?}, then {}", board.0, listed(page), text(&back.preedit)));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// @Uat("SP-140")
#[test]
fn a_table_imported_is_read_too() {
    for board in boards() {
        for button in [true, false] {
            let disk = Disk::new();
            let mut w = on_board(world(button, true)).on(disk.files());
            w.settings.aux_code = AuxScheme::Imported;
            std::fs::write(disk.dir.join(IMPORTED), "双=yy\n拼=fk\n").unwrap();
            let all = typed(&w, &board, "shuangpinf", "ulpbf");
            let row = text(&all[all.len() - 3].preedit);
            assert!(row.ends_with(" ·f"), "{} {button}: {row}", board.0);
        }
    }
}

// @Uat("SP-140")
#[test]
fn on_luan17_the_code_goes_by_the_initials_on_the_keys() {
    let mut w = world(false, true);
    w.settings.shuangpin = LUAN17.into();
    let scheme = w.settings.scheme();
    let keys: String = ["shuang", "pin"].map(|s| scheme.encode(ids(s)[0]).unwrap()).concat();
    w.run(|e| {
        let s = e.keys(SHUANGPIN, &format!("{keys}f"));
        assert_eq!(
            (listed(&s)[0].as_str(), text(&s.preedit).ends_with(" ·CF")),
            ("双拼", true),
            "{}",
            text(&s.preedit)
        );
        assert_eq!(text(&s.readings[0][1]), "CFJK", "the keys to press");
    });
    // a code of shapes is typed on none of them, as with 形
    let codes = "林=ss\n校=uq\n江=ia\n说=yu\n灯=os\n地=fb\n钱=qg\n花=aw\n笑=tt\n轻=lc\n双=cc\n拼=fk\n好=vb\n";
    w.put(files::AUX_CODE_DATA, codes.into());
    w.run(|e| assert!(!text(&e.keys(SHUANGPIN, &format!("{keys}f")).preedit).contains('·')));
}

// @Uat("SP-141")
#[test]
fn a_key_that_makes_a_longer_syllable_is_that_first_and_the_code_second() {
    world(false, true).run(|e| {
        let s = e.keys(PINYIN, "ping");
        assert_eq!(listed(&s)[..2], ["平", "拼"], "{}", text(&s.preedit));
        assert_eq!((text(&s.preedit).as_str(), text(&s.readings[1][0]).as_str()), ("ping", "gv"));
        assert_eq!(e.pick(PINYIN, "拼"), "拼", "with its code");
        let s = e.keys(PINYIN, "pingv");
        assert_eq!((listed(&s)[0].as_str(), text(&s.preedit).as_str()), ("拼", "pin ·gv"));
    });
}

// @Uat("SP-133")
#[test]
fn zhuyin_has_no_code() {
    for im in [ZHUYIN, ZHUYIN_NINE] {
        let of = |direct| world(false, direct).run(|e| e.keys(im, "hhhh"));
        assert_eq!(of(true), of(false), "{im}");
    }
}

// @Uat("SP-133")
#[test]
fn off_every_keyboard_shows_what_it_does_without_a_table() {
    for board in boards() {
        let mut none = on_board(world(false, true));
        none.settings.aux_code = AuxScheme::Off;
        let off = on_board(world(false, false));
        for (full, double) in [("shuangpinf", "ulpbf"), ("pingv", "pbfk")] {
            assert_eq!(typed(&off, &board, full, double), typed(&none, &board, full, double), "{}", board.0);
        }
    }
}
