// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The tables on keys of several letters, through the engines: every table on every such keyboard.

use crate::small::*;
use youmo_engine::pinyin::NineKeyLetters;
use youmo_engine::runtime::Engines;
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::factory::board_letters;
use youmo_engine::runtime::im::{self, CANGJIE, ERBI, TABLES, TableBoard, WUBI_PINYIN, ZIRANMA};
use youmo_engine::runtime::keyboard::{
    event, filter_key, stroke_key, syllable_key, table_as_itself, table_look_up, table_tap,
};
use youmo_engine::runtime::settings::EngineSettings;
use youmo_engine::session::{Context, GlidePath, Snapshot};
use youmo_engine::stroke::FilterAct;
use youmo_engine::text::u16s;

// 你 shares its keys with 拟 on the 18 keys and OWN, with 事 on the 14 and with 年 on the nine
const CODES: &[(&str, &str)] =
    &[("wqiy", "你"), ("eqiy", "拟"), ("qqiy", "事"), ("xrgy", "年"), ("vbg", "好"), ("kkkk", "叫"), ("nibb", "角")];

const OWN: [&str; 17] = ["q", "we", "rt", "y", "u", "io", "p", "as", "df", "gh", "jk", "l", "z", "x", "cv", "b", "nm"];

fn owned(groups: &[&str]) -> EngineSettings {
    let own_keys = Some(groups.iter().map(|g| (*g).to_string()).collect());
    EngineSettings { own_keys, ..EngineSettings::default() }
}

fn world() -> World {
    let words = pinyin().word("事", -3.0, "shi").word("年", -3.0, "nian");
    let words = words.listed('你', "ni", 3).listed('拟', "ni", 3).listed('事', "shi", 4).listed('年', "nian", 2);
    let mut w = World::of(words);
    w.put(files::STROKE_DATA, strokes(&[("你", "ps"), ("拟", "hs"), ("事", "hh"), ("年", "zp"), ("好", "zp")]));
    for file in ["wbx.data", "cj.data", "zrm.data"] {
        w.put_table(file, wubi(CODES));
    }
    let marks = [CODES, &[(";a", "角色")]].concat();
    w.put_table("erbi.data", table("abcdefghijklmnopqrstuvwxy;", 4, &[], &marks));
    w.put_table("wbpy.data", wubi_pinyin(&[CODES, &[("@ni", "你")]].concat()));
    w.settings = owned(&OWN);
    w
}

struct On<'e, 'd> {
    e: &'e mut Engines<'d>,
    im: &'static str,
    board: TableBoard,
    letters: NineKeyLetters,
}

impl On<'_, '_> {
    fn tap(&mut self, c: char, x: f32) -> Snapshot {
        self.send(table_tap(self.board, self.letters.key(c as u16), x, 0.5))
    }

    fn type_(&mut self, letters: &str) -> Snapshot {
        letters.chars().map(|c| self.tap(c, 0.5)).last().expect("a key")
    }

    fn send(&mut self, code: i32) -> Snapshot {
        self.e.press(self.im, event::CHAR, code)
    }

    fn hold(&mut self, c: u8) -> Snapshot {
        self.send(table_as_itself(self.board, c))
    }

    fn back(&mut self) -> Snapshot {
        self.e.press(self.im, event::BACKSPACE, 0)
    }

    fn afresh(&mut self, letters: &str) -> Snapshot {
        self.e.reset(self.im);
        self.type_(letters)
    }

    // the strip's [letter] tapped
    fn tell(&mut self, s: &Snapshot, letter: char) -> Snapshot {
        let at = s.syllables.iter().position(|l| text(l) == letter.to_string()).expect("on the strip");
        self.send(i32::from(syllable_key(at as i32, s.syllables_id)))
    }

    fn listed(&mut self) -> Vec<String> {
        self.e.listed(self.im)
    }

    fn has(&mut self, text: &str) -> bool {
        self.listed().iter().any(|t| t == text)
    }
}

// [f] for each table on each keyboard, with which of the others are on 你's keys
fn everywhere(f: impl Fn(&mut On<'_, '_>, &str)) {
    let w = world();
    for im in TABLES {
        for (board, beside) in
            [(TableBoard::Keys18, "拟"), (TableBoard::Keys14, "事"), (TableBoard::Nine, "年"), (TableBoard::Own, "拟")]
        {
            w.run(|e| {
                let letters = board_letters(board, e.settings());
                f(&mut On { e, im, board, letters }, beside);
            });
        }
    }
}

#[test]
fn every_table_types_a_character_on_every_keyboard() {
    everywhere(|k, beside| {
        let s = k.type_("wqiy");
        let on = (k.im, k.board);
        assert!(k.has("你") && k.has(beside), "{on:?} {:?}", k.listed());
        assert!(s.commit.is_empty(), "{on:?}");
        assert_eq!(k.e.shown_session(k.im), im::table_on(k.im, k.board).unwrap());
        if k.im != CANGJIE {
            let code = CODES.iter().find(|c| c.1 == k.e.candidates(k.im, 0, 1).first().map(|c| text(&c.text)).unwrap());
            assert_eq!(text(&s.preedit), code.unwrap().0, "{on:?}: the first candidate's code");
        }
        assert_eq!(k.e.pick(k.im, "你"), "你");
        // the next key past a full code tops the first
        k.type_("kkkk");
        assert_eq!(text(&k.type_("v").commit), "叫", "{on:?}");
        // a lone code waits
        k.e.reset(k.im);
        assert!(k.type_("kkkk").commit.is_empty() && k.has("叫"), "{on:?}");
    });
}

#[test]
fn a_letter_told_leaves_its_codes_and_backspace_gives_the_key_back_before_it_deletes_one() {
    everywhere(|k, beside| {
        let on = (k.im, k.board);
        let s = k.type_("wqiy");
        let all = k.listed();
        let mut strip: Vec<String> = s.syllables.iter().map(|l| text(l)).collect();
        strip.sort();
        let other = CODES.iter().find(|c| c.1 == beside).unwrap().0;
        let mut letters = vec!["w".to_string(), other[..1].to_string()];
        letters.sort();
        assert_eq!(strip, letters, "{on:?}: those a word is under alone");
        let told = k.tell(&s, 'w');
        assert!(told.handled && told.commit.is_empty());
        assert_eq!(k.listed(), ["你"], "{on:?}");
        assert!(told.syllables.is_empty(), "{on:?}: no key left that may be another");
        // a tap on the list shown before does nothing
        k.tell(&s, other.chars().next().unwrap());
        assert_eq!(k.listed(), ["你"], "{on:?}");
        let back = k.back();
        assert_eq!((k.listed(), back.syllables.len()), (all, 2), "{on:?}");
        assert_eq!(code_length(k, &k.im.to_string()), 4, "{on:?}");
        k.back();
        assert_eq!(code_length(k, &k.im.to_string()), 3, "{on:?}");
    });
}

fn code_length(k: &mut On<'_, '_>, im: &str) -> usize {
    k.e.press(im, event::CHAR, youmo_engine::runtime::keyboard::RECALL).preedit.len()
}

#[test]
fn pinyin_is_looked_up_on_the_same_keys_and_its_key_gives_the_code_back() {
    everywhere(|k, _| {
        let on = (k.im, k.board);
        let s = k.send(table_look_up(k.board));
        if k.im == WUBI_PINYIN {
            // it reads pinyin as codes
            assert!(!s.looking_up && !k.type_("ni").looking_up);
            return;
        }
        let s = k.type_("ni");
        assert!(s.looking_up && k.has("你"), "{on:?} {:?}", k.listed());
        let at = k.e.at(k.im, "你");
        let hint = text(&k.e.candidates(k.im, at, 1)[0].hint);
        assert_eq!(hint == "wqiy", k.im != CANGJIE, "{on:?} {hint}: its code, 仓颉's in roots");
        assert!(!s.syllables.is_empty(), "{on:?}: the strip has the syllables");
        k.e.reset(k.im);
        k.send(table_look_up(k.board));
        assert!(!k.type_("wqiy").looking_up && k.has("你"), "{on:?}");
        // a code typed goes into a lookup, and what is looked up is a code again
        k.afresh("ni");
        let s = k.send(table_look_up(k.board));
        assert!(s.looking_up && k.has("你"), "{on:?} {:?} {:?}", text(&s.preedit), k.listed());
        assert!(!k.send(table_look_up(k.board)).looking_up && code_length(k, k.im) == 2, "{on:?}");
    });
}

#[test]
fn strokes_and_tones_filter_what_the_keys_may_be() {
    everywhere(|k, beside| {
        let on = (k.im, k.board);
        k.type_("wqiy");
        let all = k.listed();
        assert!(k.send(stroke_key(u16::from(b'p'))).commit.is_empty());
        assert_eq!(k.listed(), ["你"], "{on:?}");
        k.back();
        assert_eq!(k.listed(), all, "{on:?}");
        k.send(filter_key(FilterAct::Tone(3)));
        assert!(k.has("你") && (beside == "拟" || !k.has(beside)), "{on:?}");
    });
}

#[test]
fn a_held_keys_letter_is_a_codes_while_one_is_typed_and_the_fields_otherwise() {
    everywhere(|k, beside| {
        let on = (k.im, k.board);
        let alone = k.hold(b'w');
        assert_eq!((text(&alone.commit).as_str(), alone.handled), ("w", true), "{on:?}");
        k.type_("w");
        k.hold(b'q');
        k.type_("iy");
        assert!(k.has("你"), "{on:?}");
        assert_eq!(k.has(beside), !matches!(k.board, TableBoard::Nine), "{on:?}: 年's second letter is another");
        // no letter told: Backspace deletes it as any key
        k.back();
        k.back();
        k.back();
        assert_eq!(code_length(k, k.im), 1, "{on:?}");
        // a mark no code has ends the input and goes in
        k.afresh("kkkk");
        let s = k.hold(b',');
        assert_eq!((text(&s.commit).as_str(), s.handled), ("叫,", true), "{on:?}");
    });
}

#[test]
fn a_wildcard_is_held_or_the_nine_keys_1_and_the_18_keys_z_still_starts_a_lookup() {
    let w = world();
    let on = |board: TableBoard, f: &dyn Fn(&mut On<'_, '_>)| {
        w.run(|e| {
            let letters = board_letters(board, e.settings());
            f(&mut On { e, im: WUBI, board, letters });
        });
    };
    on(TableBoard::Keys14, &|k| {
        k.type_("w");
        k.hold(b'z');
        k.type_("iy");
        assert!(k.has("你") && k.has("事"), "{:?}", k.listed());
        // z shares its key: no lookup is started by it
        assert!(!k.afresh("z").looking_up);
    });
    on(TableBoard::Nine, &|k| {
        k.type_("k");
        k.hold(b'1');
        k.type_("kk");
        assert!(k.has("叫"), "{:?}", k.listed());
        k.e.reset(WUBI);
        assert_eq!(text(&k.hold(b'1').commit), "1", "no wildcard first");
    });
    on(TableBoard::Keys18, &|k| {
        assert!(k.type_("z").looking_up);
        k.type_("ni");
        assert_eq!(k.e.pick(WUBI, "你"), "你");
    });
}

#[test]
fn erbis_marks_are_its_codes_and_a_tables_l_is_l_alone() {
    let w = world();
    w.run(|e| {
        let letters = board_letters(TableBoard::Keys18, e.settings());
        let k = &mut On { e, im: ERBI, board: TableBoard::Keys18, letters };
        k.hold(b';');
        k.type_("a");
        assert!(k.has("角色"), "{:?}", k.listed());
        k.e.reset(ERBI);
        k.type_("la");
        assert!(!k.has("角色"));
    });
}

#[test]
fn a_tables_keyboards_share_the_field_and_leave_each_other_whole() {
    let w = world();
    w.run(|e| {
        e.context(WUBI, &Context::of(u16s("好")), true);
        // typed on the 26 keys, then the board is another's
        e.keys(WUBI, "vb");
        let letters = board_letters(TableBoard::Keys14, e.settings());
        let k = &mut On { e, im: WUBI, board: TableBoard::Keys14, letters };
        assert_eq!(text(&k.type_("k").commit), "vb", "what was typed goes in as typed");
        k.type_("kkk");
        // a hardware key is the full keyboard's
        assert_eq!(text(&k.e.keys(WUBI, "v").commit), "kkkk");
        assert_eq!(k.e.shown_session(WUBI), WUBI);
        k.e.reset(WUBI);
        assert_eq!(k.e.afresh(WUBI, "wqi"), ["你"]);
    });
}

#[test]
fn a_grouping_edited_takes_effect_at_the_next_key_and_none_reads_no_code() {
    let w = world();
    w.run(|e| {
        let letters = board_letters(TableBoard::Own, e.settings());
        let k = &mut On { e, im: WUBI, board: TableBoard::Own, letters };
        k.type_("wqiy");
        assert!(k.has("拟") && !k.has("事"));
        // w is with q now, and e apart
        let mut groups = OWN;
        (groups[0], groups[1]) = ("e", "qw");
        k.e.set_settings(owned(&groups));
        k.letters = board_letters(TableBoard::Own, k.e.settings());
        assert!(k.type_("w").preedit.len() == 1, "the code typed on the old groups is dropped");
        k.type_("qiy");
        assert!(k.has("事") && !k.has("拟"), "{:?}", k.listed());
        k.e.set_settings(EngineSettings::default());
        let s = k.type_("w");
        assert!(s.handled && s.commit.is_empty() && k.listed().is_empty());
    });
}

#[test]
fn a_tables_keyboard_says_what_it_shows_and_types_every_word() {
    let w = world();
    w.run(|e| {
        for board in TableBoard::ALL {
            for (im, has) in [(WUBI, true), (ZIRANMA, true), (WUBI_PINYIN, false)] {
                let shown = e.table_keyboard(im::table_on(im, board).unwrap()).expect("a table's");
                assert_eq!(shown.look_up_key, has, "{im} {board:?}");
            }
        }
        assert!(!e.table_keyboard(WUBI).unwrap().look_up_key);
        // of 好's code its first keys are 角色's whole one
        let texts = [u16s("好好")];
        assert_eq!(e.same_codes(&texts, &[im::table_on(WUBI, TableBoard::Keys14).unwrap()]).unwrap(), Vec::new());
    });
}

#[test]
fn no_glide_is_read_over_keys_of_several_letters() {
    let w = world();
    w.run(|e| {
        let on = |c: char, x: f32| (c as u16, (x, 0.0));
        let keys = vec![on('w', 0.0), on('q', 0.0), on('i', 5.0), on('y', 9.0)];
        let g = GlidePath { path: vec![0.0, 0.0, 5.0, 0.0, 9.0, 0.0], keys, shift: false, caps_lock: false };
        assert!(e.glide(WUBI, &g).is_none());
    });
}
