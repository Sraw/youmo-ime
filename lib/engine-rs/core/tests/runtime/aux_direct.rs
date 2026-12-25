// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The two ways into the aux code through the engines, 形 and 双拼直接接着打, each switched for itself.

use crate::small::*;
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::im::{PINYIN, SHUANGPIN};
use youmo_engine::runtime::keyboard::{event, filter_key};
use youmo_engine::runtime::settings::LUAN17;
use youmo_engine::stroke::FilterAct;
use youmo_engine::stroke::aux_code::AuxScheme;

fn world(button: bool, direct: bool) -> World {
    let words = Pinyin::new()
        .word("双", -3.0, "shuang")
        .word("拼", -3.0, "pin")
        .word("品", -3.5, "pin")
        .word("双拼", -4.0, "shuang pin")
        .word("发", -2.0, "fa");
    let mut w = World::of(words);
    w.settings.shuangpin = "Xiaohe".into();
    w.put(files::AUX_CODE_DATA, "双=yy\n拼=fk\n品=kk\n发=ff\n".into());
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

// @Uat("SP-133")
#[test]
fn without_a_table_or_on_other_keyboards_the_keys_are_pinyin() {
    let off = |w: &mut World| w.settings.aux_code = AuxScheme::Off;
    let luan17 = |w: &mut World| w.settings.shuangpin = LUAN17.into();
    type Set<'a> = &'a dyn Fn(&mut World);
    let all: [(Set, &str, &str); 3] =
        [(&off, SHUANGPIN, "ulpbf"), (&luan17, SHUANGPIN, "hhh"), (&|_| (), PINYIN, "shuangpinp")];
    for (set, im, keys) in all {
        let of = |direct| {
            let mut w = world(true, direct);
            set(&mut w);
            w.run(|e| e.keys(im, keys))
        };
        assert_eq!(of(true), of(false), "{im} {keys}");
    }
}
