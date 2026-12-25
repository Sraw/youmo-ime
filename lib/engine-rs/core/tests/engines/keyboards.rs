// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A pinyin's other keyboards: the nine, 14 and 18 keys and a layout's own groups, each learning apart.

use crate::fixture::{Dir, Files, With, World, run, shown, strings};
use crate::ink::ink;
use youmo_engine::glide::GlideLayout;
use youmo_engine::learn::control::LearningResult;
use youmo_engine::learn::control::learning_op::CandidateAct;
use youmo_engine::learn::record::kinds;
use youmo_engine::pinyin::NineKeyLetters;
use youmo_engine::runtime::im::{PINYIN, SHUANGPIN, WUBI};
use youmo_engine::runtime::keyboard::{
    CUSTOM_BLOCK, G14_FIRST, G18_FIRST, INK, NINE_SP_FIRST, PINYIN_18, PLACES, SHUANGPIN_14, SHUANGPIN_OWN,
    SHUANGPIN_PLACES, SHUANGPIN_TAPS, SHUANGPIN_TAPS_18, SHUANGPIN_TAPS_NINE, TAP_ROWS, TAP_STEPS, TAPS_18, event,
    pinyin_nine_key,
};
use youmo_engine::runtime::settings::EngineSettings;
use youmo_engine::session::Snapshot;
use youmo_engine::text::{lossy, u16s};

fn nine(digits: &str) -> Vec<i32> {
    digits.encode_utf16().map(pinyin_nine_key).collect()
}

pub(super) fn eighteen(letters: &str) -> Vec<i32> {
    letters.encode_utf16().map(|c| PINYIN_18.0 + i32::from(NineKeyLetters::g18().key(c)) - G18_FIRST).collect()
}

pub(super) fn shuangpin14(keys: &str) -> Vec<i32> {
    keys.encode_utf16().map(|c| SHUANGPIN_14.0 + i32::from(NineKeyLetters::g14().key(c)) - G14_FIRST).collect()
}

impl World<'_, '_> {
    fn codes(&mut self, im: &str, codes: &[i32]) -> Snapshot {
        codes.iter().map(|&c| self.event(im, event::CHAR, c)).last().expect("a key")
    }

    /// The candidates [codes] show after nothing.
    pub(super) fn coded(&mut self, im: &str, codes: &[i32]) -> Vec<String> {
        self.afresh(im);
        strings(&self.codes(im, codes).candidates)
    }

    /// 拟 picked twice after [codes]: the kind it is then learned under.
    fn learned_under(&mut self, im: &str, codes: &[i32]) -> String {
        for _ in 0..2 {
            self.coded(im, codes);
            let at = self.at(im, "拟");
            self.pick(im, at);
        }
        self.coded(im, codes);
        lossy(&self.menu(im, "拟").why.unwrap().code.unwrap().kind)
    }
}

#[test]
fn the_nine_keys_type_in_pinyin_and_hand_back_to_its_letters() {
    run(&Files::default(), With::default(), |w| {
        let s = w.codes(PINYIN, &nine("64426"));
        assert!(strings(&s.candidates).iter().take(3).any(|c| c == "你好"));
        assert!(strings(&s.syllables).contains(&"ni".to_string()));
        // 1 while typing is the separator
        assert!(w.event(PINYIN, event::CHAR, nine("1")[0]).handled);
        // a hardware 1 picks the first
        let first = w.coded(PINYIN, &nine("64"))[0].clone();
        assert_eq!(lossy(&w.event(PINYIN, event::CHAR, '1' as i32).commit), first);
        // a letter puts in what the nine keys show, and begins anew
        w.coded(PINYIN, &nine("64"));
        assert!(!w.event(PINYIN, event::CHAR, 'n' as i32).commit.is_empty());
        assert_eq!(w.typed(PINYIN, "i")[0], "你");
    });
}

// never the tenth picked
#[test]
fn the_nine_keys_zero_while_typing_puts_in_the_first_then_a_zero() {
    run(&Files::default(), With::default(), |w| {
        let first = w.coded(PINYIN, &nine("64"))[0].clone();
        let out = w.event(PINYIN, event::CHAR, nine("0")[0]);
        assert!(out.handled && out.preedit.is_empty());
        assert_eq!(lossy(&out.commit), first + "0");
        assert_eq!(lossy(&w.event(PINYIN, event::CHAR, nine("0")[0]).commit), "0");
    });
}

#[test]
fn the_eighteen_and_fourteen_keys_learn_under_their_own_kinds() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        let s = w.codes(PINYIN, &eighteen("nihao"));
        assert!(strings(&s.candidates).iter().take(3).any(|c| c == "你好"));
        assert!(strings(&s.syllables).contains(&"ni".to_string()));
        assert_eq!(w.learned_under(PINYIN, &eighteen("ni")), lossy(&kinds::keys(&u16s(&NineKeyLetters::g18().tag()))),);
        // the letters' own pinyin learned nothing of it
        w.afresh(PINYIN);
        assert_eq!(w.typed(PINYIN, "ni")[0], "你");
        // 自然码's nihk is ni hao
        assert!(w.coded(SHUANGPIN, &shuangpin14("nihk")).iter().take(3).any(|c| c == "你好"));
        let g14 = u16s(&NineKeyLetters::g14().tag());
        assert_eq!(
            w.learned_under(SHUANGPIN, &shuangpin14("ni")),
            lossy(&kinds::shuangpin_keys(&u16s("Ziranma"), &g14)),
        );
    });
}

#[test]
fn a_tap_on_the_eighteen_keys_goes_with_the_side_it_fell() {
    let g18 = NineKeyLetters::g18();
    let tap = |c: char, at: f32| {
        TAPS_18.0 + (i32::from(g18.key(c as u16)) - G18_FIRST) * TAP_STEPS + (at * (TAP_STEPS - 1) as f32) as i32
    };
    run(&Files::with_words(&[("你", -3.0, "ni"), ("比", -2.5, "bi")]), With::default(), |w| {
        assert_eq!(w.coded(PINYIN, &eighteen("bi"))[0], "比");
        for (b, i, first) in [(0.5, 0.5, "比"), (0.0, 0.0, "比"), (1.0, 0.0, "你")] {
            assert_eq!(w.coded(PINYIN, &[tap('b', b), tap('i', i)])[0], first, "{b} {i}");
        }
    });
}

#[test]
fn a_glide_goes_to_the_nine_keys_only_over_letters_sharing_keys() {
    run(&Files::default(), With::default(), |w| {
        for (layout, nine) in
            [(GlideLayout::nine_keys(NineKeyLetters::standard()), true), (GlideLayout::qwerty(), false)]
        {
            w.afresh(PINYIN);
            let s = w.glided_on(PINYIN, "ni", &layout);
            assert_eq!(s.candidates[0], u16s("你"));
            // only the nine keys' own session shows the syllables to choose from
            assert_eq!(!s.syllables.is_empty(), nine);
        }
    });
}

#[test]
fn the_fourteen_keys_are_told_the_text_before_and_what_they_typed_is_left_as_typed() {
    let ni = String::from_utf16(&NineKeyLetters::g14().typings(&u16s("ni"))[0]).unwrap();
    run(&Files::default(), With::default(), |w| {
        // full pinyin typed with, so told the text too
        w.keys(PINYIN, "ni");
        w.reset(PINYIN);
        w.context(PINYIN, "好");
        assert_eq!(w.typed(PINYIN, &ni), ["拟", "你"]);
        assert_eq!(w.all(PINYIN), ["拟", "你"]);
        // a hardware keyboard's letter
        assert_eq!(lossy(&w.event(PINYIN, event::CHAR, 'n' as i32).commit), "ni");
        // 好 is not before it now
        assert_eq!(w.typed(PINYIN, "i"), ["你", "拟"]);
    });
}

#[test]
fn the_first_escape_closes_the_fourteen_keys_predictions_the_second_is_the_apps() {
    let hao = String::from_utf16(&NineKeyLetters::g14().typings(&u16s("hao"))[0]).unwrap();
    run(&Files::default(), With::default(), |w| {
        w.reset(PINYIN);
        w.keys(PINYIN, &hao);
        let after = w.event(PINYIN, event::CHAR, ' ' as i32);
        assert!(after.predicting && !after.candidates.is_empty());
        let first = w.event(PINYIN, event::ESCAPE, 0);
        assert!(first.handled && first.candidates.is_empty());
        assert!(!w.event(PINYIN, event::ESCAPE, 0).handled);
    });
}

// none of the built-in keyboards': l with j and k
const OWN: [&str; 13] = ["m", "bn", "cv", "zx", "jkl", "gh", "df", "as", "op", "ui", "ty", "er", "qw"];

/// [groups] as a layout's own keyboard.
struct Own(NineKeyLetters);

impl Own {
    fn of(groups: &[&str]) -> Own {
        Own(NineKeyLetters::custom(groups))
    }

    fn code(&self, group: &str) -> u16 {
        self.0.codes[self.0.tag().split(',').position(|g| g == group).unwrap()]
    }

    fn codes(&self, groups: &[&str]) -> Vec<i32> {
        groups.iter().map(|g| i32::from(self.code(g))).collect()
    }

    fn tap(&self, group: &str, across: f32) -> i32 {
        let step = (across * (TAP_STEPS - 1) as f32).round() as i32;
        PLACES.0 + ((i32::from(self.code(group)) - CUSTOM_BLOCK.0) * TAP_STEPS + step) * TAP_ROWS + TAP_ROWS / 2
    }
}

fn told(groups: &[&str]) -> EngineSettings {
    EngineSettings { own_keys: Some(groups.iter().map(|g| g.to_string()).collect()), ..shown() }
}

const NI_HAO: [&str; 5] = ["bn", "ui", "gh", "as", "op"];
const NI: [&str; 2] = ["bn", "ui"];

#[test]
fn a_layouts_own_groups_type_pinyin_by_key_and_by_where_a_tap_fell() {
    let own = Own::of(&OWN);
    run(&Files::default(), With::settings(told(&OWN)), |w| {
        assert!(w.coded(PINYIN, &own.codes(&NI_HAO)).iter().take(3).any(|c| c == "你好"));
        // leaning to n i h a o
        let taps: Vec<i32> = NI_HAO.iter().zip([0.9, 0.9, 0.9, 0.1, 0.1]).map(|(g, x)| own.tap(g, x)).collect();
        assert_eq!(w.coded(PINYIN, &taps)[0], "你好");
        assert_eq!(w.pick(PINYIN, 0), "你好");
    });
}

#[test]
fn what_is_picked_on_a_layouts_own_groups_is_learned_under_them_and_told_by_their_letters() {
    let (dir, own) = (Dir::new(), Own::of(&OWN));
    run(&Files::default(), With { settings: Some(told(&OWN)), ..With::dir(&dir) }, |w| {
        assert_eq!(w.learned_under(PINYIN, &own.codes(&NI)), lossy(&kinds::keys(&u16s(&own.0.tag()))));
        let LearningResult::Text(report) = w.press(PINYIN, CandidateAct::Report, "拟") else { panic!() };
        assert!(lossy(&report).contains(" bn ui\n"), "{}", lossy(&report));
        assert!(!report.iter().any(|&c| CUSTOM_BLOCK.has(i32::from(c))));
        // the built-in 14 keys learn apart, though their n and i are on the same letters
        let g14 = NineKeyLetters::g14();
        let on14 = w.coded(PINYIN, &[i32::from(g14.key(u16::from(b'n'))), i32::from(g14.key(u16::from(b'i')))]);
        assert_ne!(on14[0], "拟");
    });
}

fn shuangpin_own(own: &Own, groups: &[&str]) -> Vec<i32> {
    own.codes(groups).into_iter().map(|c| SHUANGPIN_OWN.0 + c - CUSTOM_BLOCK.0).collect()
}

const XIAOHE17: [&str; 17] =
    ["qw", "er", "ty", "u", "i", "op", "as", "d", "fg", "h", "jk", "l", "z", "xc", "vb", "n", "m"];

// 自然码's nihk on [OWN]
const NI_HK: [&str; 4] = ["bn", "ui", "gh", "jkl"];

// @Uat("SP-109")
#[test]
fn a_layouts_own_groups_type_shuangpin_and_learn_apart() {
    let (dir, own) = (Dir::new(), Own::of(&OWN));
    run(&Files::default(), With { settings: Some(told(&OWN)), ..With::dir(&dir) }, |w| {
        assert!(w.coded(SHUANGPIN, &shuangpin_own(&own, &NI_HK)).iter().take(3).any(|c| c == "你好"));
        w.afresh(SHUANGPIN);
        let kind = lossy(&kinds::shuangpin_keys(&u16s("Ziranma"), &u16s(&own.0.tag())));
        assert_eq!(w.learned_under(SHUANGPIN, &shuangpin_own(&own, &NI)), kind);
        let LearningResult::Text(report) = w.press(SHUANGPIN, CandidateAct::Report, "拟") else { panic!() };
        assert!(lossy(&report).contains(" bn ui\n"), "{}", lossy(&report));
        // pinyin on the same keys learned nothing of it, nor 双拼's 14 keys
        w.afresh(PINYIN);
        assert_ne!(w.coded(PINYIN, &own.codes(&NI))[0], "拟");
        w.afresh(SHUANGPIN);
        assert_ne!(w.coded(SHUANGPIN, &shuangpin14("ni"))[0], "拟");
        w.afresh(SHUANGPIN);
        assert_eq!(w.coded(SHUANGPIN, &shuangpin_own(&own, &NI))[0], "拟");
    });
}

// @Uat("SP-126")
#[test]
fn where_a_shuangpin_tap_fell_on_a_layouts_own_key_picks_the_letter() {
    let own = Own::of(&OWN);
    let words = Files::with_words(&[("你", -2.0, "ni"), ("不", -2.0, "bu")]);
    run(&words, With::settings(told(&OWN)), |w| {
        let mut tapped = |x: f32| {
            let taps: Vec<i32> = NI.iter().map(|g| SHUANGPIN_PLACES.0 + own.tap(g, x) - PLACES.0).collect();
            let shown = w.coded(SHUANGPIN, &taps);
            w.afresh(SHUANGPIN);
            shown
        };
        assert_eq!(tapped(0.0)[0], "不");
        assert_eq!(tapped(1.0)[0], "你");
        let middle = tapped(0.5);
        assert_eq!(middle, w.coded(SHUANGPIN, &shuangpin_own(&own, &NI)));
    });
}

// @Uat("SP-126")
#[test]
fn where_a_shuangpin_tap_fell_on_the_apps_grouped_keys_picks_the_letter() {
    let words = [("你", "ni"), ("比", "bi"), ("不", "bu"), ("诺", "nuo"), ("屋", "wu"), ("租", "zu")];
    let words = Files::with_words(&words.map(|(word, syllable)| (word, -2.0, syllable)));
    let (left, middle, right) = (0, TAP_STEPS / 2, TAP_STEPS - 1);
    // UI's left is u, IO's is i
    let ni14 = (['n', 'i'], [([left, left], "不"), ([right, right], "你")]);
    let ni18 = (['n', 'i'], [([left, left], "比"), ([right, right], "诺")]);
    // WXYZ, TUV
    let wu = (['w', 'u'], [([left, middle], "屋"), ([right, middle], "租")]);
    run(&words, With::default(), |w| {
        for (keys, taps, alone, first, (typed, sides)) in [
            (NineKeyLetters::g14(), SHUANGPIN_TAPS, SHUANGPIN_14.0, G14_FIRST, ni14),
            (NineKeyLetters::g18(), SHUANGPIN_TAPS_18, G18_FIRST, G18_FIRST, ni18),
            (NineKeyLetters::nine_sp(), SHUANGPIN_TAPS_NINE, NINE_SP_FIRST, NINE_SP_FIRST, wu),
        ] {
            let key = typed.map(|c| i32::from(keys.key(c as u16)) - first);
            let mut tapped = |at: [i32; 2]| w.coded(SHUANGPIN, &[0, 1].map(|n| taps.0 + key[n] * TAP_STEPS + at[n]));
            for (at, word) in sides {
                assert_eq!(tapped(at)[0], word, "{} {at:?}", keys.tag());
            }
            assert_eq!(tapped([middle; 2]), w.coded(SHUANGPIN, &key.map(|n| alone + n)), "{}", keys.tag());
        }
    });
}

// @Uat("SP-109")
#[test]
fn other_groups_make_shuangpins_own_keyboard_anew_and_none_swallow_its_keys() {
    let own = Own::of(&OWN);
    run(&Files::default(), With::settings(told(&OWN)), |w| {
        assert!(!w.codes(SHUANGPIN, &shuangpin_own(&own, &NI)).preedit.is_empty());
        w.engines.set_settings(shown());
        assert!(w.codes(SHUANGPIN, &shuangpin_own(&own, &NI)).candidates.is_empty(), "no layout of the kind in use");
        w.engines.set_settings(told(&XIAOHE17));
        let xiaohe17 = Own::of(&XIAOHE17);
        assert_eq!(w.coded(SHUANGPIN, &shuangpin_own(&xiaohe17, &["n", "i"]))[0], "你");
    });
}

// m on no key: its words are not typed there, what is typed of them kept as typed
#[test]
fn a_layout_lacking_a_letter_types_the_others() {
    let groups = &OWN[1..];
    let own = Own::of(groups);
    run(&Files::default(), With::settings(told(groups)), |w| {
        assert!(w.coded(PINYIN, &own.codes(&NI_HAO)).iter().take(3).any(|c| c == "你好"));
        w.afresh(PINYIN);
        assert_eq!(w.typed(PINYIN, "ni")[0], "你");
        w.afresh(PINYIN);
        let s = w.keys(PINYIN, "mama");
        assert_eq!((lossy(&s.preedit), strings(&s.candidates)), ("mama".into(), vec!["mama".into()]));
        assert_eq!(w.pick(PINYIN, 0), "mama");
    });
    assert!(own.0.typings(&u16s("mama")).is_empty());
}

#[test]
fn a_layouts_key_told_of_no_groups_types_nothing_and_leaves_what_is_shown() {
    let own = Own::of(&OWN);
    let codes = [i32::from(own.code("bn")), own.tap("gh", 0.5)];
    run(&Files::default(), With::default(), |w| {
        let alone = w.event(PINYIN, event::CHAR, codes[0]);
        assert!(alone.handled && alone.commit.is_empty() && alone.preedit.is_empty());
        let ni = w.keys(PINYIN, "ni");
        for c in codes {
            let out = w.event(PINYIN, event::CHAR, c);
            assert!(out.handled && out.commit.is_empty());
            assert_eq!((out.preedit, out.candidates), (ni.preedit.clone(), ni.candidates.clone()));
        }
        // the pick before is not this key's
        assert!(w.event(PINYIN, event::CHAR, ' ' as i32).picked);
        let after = w.event(PINYIN, event::CHAR, codes[0]);
        assert!(after.handled && after.commit.is_empty() && !after.picked);
    });
}

#[test]
fn other_groups_told_make_their_keyboard_anew_and_keep_the_rest() {
    let reversed: Vec<&str> = OWN.iter().rev().copied().collect();
    let (own, other) = (Own::of(&OWN), Own::of(&reversed));
    run(&Files::default(), With::settings(told(&OWN)), |w| {
        w.codes(PINYIN, &own.codes(&["bn"]));
        w.reset(PINYIN);
        w.context(PINYIN, "好");
        let wubi = w.keys(WUBI, "vb");
        w.engines.set_settings(told(&reversed));
        // each code another group's now, the text before still known
        let ni = w.codes(PINYIN, &other.codes(&NI));
        assert_eq!(strings(&ni.candidates)[..2], ["拟", "你"]);
        assert!(w.coded(PINYIN, &other.codes(&NI_HAO)).iter().take(3).any(|c| c == "你好"));
        assert_eq!(lossy(&w.keys(WUBI, "g").preedit).replace(' ', ""), lossy(&wubi.preedit) + "g");
    });
}

// a reading late for a piece on the old session is not let into the new one
#[test]
fn other_groups_told_end_the_piece_being_written() {
    let reversed: Vec<&str> = OWN.iter().rev().copied().collect();
    let (own, other) = (Own::of(&OWN), Own::of(&reversed));
    run(&Files::default(), With::settings(told(&OWN)), |w| {
        let write = |w: &mut World, piece, text: &str| {
            lossy(&w.engines.on_event(PINYIN, event::CHAR, INK, true, Some(&ink(piece, &[text]))).preedit)
        };
        // their keyboard shown with nothing typed on it: written on over its keys
        w.codes(PINYIN, &own.codes(&["bn"]));
        w.event(PINYIN, event::BACKSPACE, 0);
        assert_eq!(write(w, 0, "好"), "好");
        write(w, 1, "你");
        w.engines.set_settings(told(&reversed));
        assert_eq!(w.engines.ink_ended(), 1);
        w.codes(PINYIN, &other.codes(&["bn"]));
        w.event(PINYIN, event::BACKSPACE, 0);
        assert_eq!(write(w, 1, "好"), "");
        assert_ne!(write(w, 2, "好"), "");
    });
}
