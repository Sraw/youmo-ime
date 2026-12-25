// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 笔画筛选 逐字 and the bar's tones, one a character, under a pick of the start of what is typed.

use crate::small::*;
use youmo_engine::pinyin::NineKeyLetters;
use youmo_engine::runtime::Engines;
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::im::SHUANGPIN;
use youmo_engine::runtime::keyboard::{INK, PINYIN_18, SHUANGPIN_14, event, filter_key, pinyin_nine_key, stroke_key};
use youmo_engine::runtime::settings::{LUAN17, XIAOHE, ZIRANMA};
use youmo_engine::session::{Action, InkReading, Snapshot};
use youmo_engine::stroke::aux_code::AuxScheme;
use youmo_engine::stroke::{FilterAct, StrokeMode};
use youmo_engine::text::u16s;

// 段长室: 丿 丿 丶, tones 4 3 4
fn world() -> World {
    let data = Pinyin::new()
        .word("段长", -2.0, "duan zhang")
        .word("段", -2.5, "duan")
        .word("短", -2.6, "duan")
        .word("长", -2.5, "zhang")
        .word("张", -2.4, "zhang")
        .word("是", -1.5, "shi")
        .word("室", -2.5, "shi")
        .word("使", -2.6, "shi")
        .tone('段', "duan", 4)
        .tone('短', "duan", 3)
        .tone('长', "zhang", 3)
        .tone('张', "zhang", 1)
        .tone('是', "shi", 4)
        .tone('室', "shi", 4)
        .tone('使', "shi", 3);
    let mut w = World::of(data);
    let orders =
        [("段", "psh"), ("短", "phh"), ("长", "phz"), ("张", "zhz"), ("是", "szh"), ("室", "nnz"), ("使", "psh")];
    w.put(files::STROKE_DATA, strokes(&orders));
    w.settings.stroke_mode = StrokeMode::PerChar;
    w.settings.prediction = false;
    w
}

const FULL: &str = "duanzhangshi";

fn strike(e: &mut Engines<'_>, im: &str, strokes: &str) -> Snapshot {
    strokes.encode_utf16().map(|c| e.press(im, event::CHAR, stroke_key(c))).last().expect("a stroke")
}

fn act(e: &mut Engines<'_>, act: FilterAct) -> Snapshot {
    e.press(PINYIN, event::CHAR, filter_key(act))
}

fn pick(e: &mut Engines<'_>, im: &str, word: &str) -> Snapshot {
    let at = e.at(im, word);
    e.press(im, event::PICK, at)
}

fn back(e: &mut Engines<'_>) -> Snapshot {
    e.press(PINYIN, event::BACKSPACE, 0)
}

fn typed(e: &mut Engines<'_>, strokes: &str) -> Snapshot {
    e.reset(PINYIN);
    e.keys(PINYIN, FULL);
    strike(e, PINYIN, strokes)
}

fn code(s: &Snapshot) -> String {
    text(&s.preedit)
}

// @Uat("PY-347")
#[test]
fn a_pick_uses_a_stroke_a_character_and_the_rest_filter_what_is_left_to_the_end() {
    world().run(|e| {
        let s = typed(e, "ppn");
        assert_eq!((code(&s).as_str(), listed(&s)[0].as_str()), ("duan zhang shi 丿丿丶", "段长室"));
        let s = pick(e, PINYIN, "段长");
        assert_eq!((code(&s).as_str(), listed(&s)), ("段长shi 丶", vec!["室".to_string()]));
        let s = pick(e, PINYIN, "室");
        assert_eq!((text(&s.commit).as_str(), code(&s).as_str()), ("段长室", ""));
        let s = e.keys(PINYIN, "shi");
        assert_eq!((code(&s).as_str(), listed(&s)[0].as_str()), ("shi", "是"), "the next input starts with none");

        typed(e, "ppn");
        let s = pick(e, PINYIN, "短");
        assert_eq!(code(&s), "短zhang shi 丿丶");
        assert!(listed(&s).iter().all(|c| c.starts_with('长')), "{:?}", listed(&s));
        let s = pick(e, PINYIN, "长");
        assert_eq!((code(&s).as_str(), listed(&s)), ("短长shi 丶", vec!["室".to_string()]));
        assert_eq!(text(&pick(e, PINYIN, "室").commit), "短长室");
    });
}

#[test]
fn a_pick_of_more_characters_than_strokes_leaves_none() {
    world().run(|e| {
        typed(e, "p");
        let s = pick(e, PINYIN, "段长");
        assert_eq!((code(&s).as_str(), listed(&s)[0].as_str()), ("段长shi", "是"));
        e.reset(PINYIN);
        typed(e, "ppn");
        assert_eq!(text(&pick(e, PINYIN, "段长室").commit), "段长室");
        assert_eq!(code(&e.keys(PINYIN, "shi")), "shi");
    });
}

#[test]
fn space_a_digit_a_tap_and_a_key_that_ends_the_input_all_leave_the_rest_their_strokes() {
    let mut w = world();
    // the sentence goes: 段长 is the first kept
    w.put(files::STROKE_DATA, strokes(&[("段", "p"), ("长", "p"), ("短", "p"), ("室", "n")]));
    w.run(|e| {
        for key in [' ', ','] {
            e.reset(PINYIN);
            e.keys(PINYIN, "duanzhang");
            strike(e, PINYIN, "pp");
            // a lone character first, so that a key ending the input reads only the start
            act(e, FilterAct::Singles(true));
            let s = e.press(PINYIN, event::CHAR, key as i32);
            assert_eq!((code(&s).as_str(), s.handled, text(&s.commit).as_str()), ("段zhang 丿", true, ""), "{key:?}");
            assert!(s.singles_only, "单 lasts as long as the input");
        }
        typed(e, "ppn");
        act(e, FilterAct::Singles(true));
        // the second shown by its digit
        let second = e.listed(PINYIN)[1].clone();
        let s = e.press(PINYIN, event::CHAR, '2' as i32);
        assert_eq!(code(&s), format!("{second}zhang shi 丿丶"));
    });
}

// @Uat("PY-347")
#[test]
fn backspace_takes_the_kept_strokes_then_the_keys_and_the_used_return_with_the_pick() {
    world().run(|e| {
        typed(e, "ppn");
        pick(e, PINYIN, "段");
        pick(e, PINYIN, "长");
        let shown: Vec<String> = (0..9).map(|_| code(&back(e))).collect();
        let want = ["段长shi", "段长sh", "段长s", "段zhang 丿", "段zhang", "段zhan", "段zha", "段zh", "段z"];
        assert_eq!(shown, want);
        assert_eq!(code(&back(e)), "duan 丿", "the first's own stroke, none of the others'");
        assert!(e.listed(PINYIN).iter().all(|c| ["段", "短"].contains(&c.as_str())));
        assert_eq!(code(&back(e)), "duan");
        assert_eq!(code(&back(e)), "dua");
    });
}

// @Uat("PY-353")
#[test]
fn a_pick_gone_back_to_and_taken_back_returns_what_it_used() {
    world().run(|e| {
        typed(e, "ppn");
        assert_eq!(code(&pick(e, PINYIN, "段长")), "段长shi 丶");
        let back_to = e.press(PINYIN, event::CURSOR, 1);
        assert_eq!(back_to.cursor, 2, "{}", code(&back_to));
        assert_eq!(code(&back(e)), "duan zhang shi 丿丿", "the 丶 kept for shi goes as the cursor moves");
    });
}

#[test]
fn the_used_do_not_return_after_a_key_or_the_bars_clear() {
    world().run(|e| {
        for dropped in ["key", "clear"] {
            typed(e, "pp");
            pick(e, PINYIN, "段长");
            let keys = if dropped == "key" {
                assert_eq!(code(&e.keys(PINYIN, "s")), "段长shi s");
                4
            } else {
                assert_eq!(code(&act(e, FilterAct::Clear)), "段长shi");
                3
            };
            let s = (0..keys).map(|_| back(e)).last().unwrap();
            assert_eq!(code(&s), "duan zhang", "{dropped}");
        }
        // a stroke kept past the pick goes with the key too
        typed(e, "ppn");
        pick(e, PINYIN, "段长");
        assert_eq!(code(&e.keys(PINYIN, "s")), "段长shi s");
    });
}

// @Uat("PY-347")
#[test]
fn tones_go_a_character_each_in_either_mode_and_the_last_chosen_first() {
    for mode in [StrokeMode::PerChar, StrokeMode::Head] {
        let mut w = world();
        w.settings.stroke_mode = mode;
        w.run(|e| {
            typed(e, "p");
            for tone in [4, 3, 4] {
                act(e, FilterAct::Tone(tone));
            }
            let s = pick(e, PINYIN, "段");
            assert_eq!(code(&s), "段zhang shi ˇˋ", "{mode:?}: the first character's stroke and tone go");
            let s = pick(e, PINYIN, "长");
            assert_eq!(code(&s), "段长shi ˋ");
            assert!(!listed(&s).contains(&"使".to_string()), "{:?}", listed(&s));
            act(e, FilterAct::Stroke(b'n' as u16));
            assert_eq!(e.listed(PINYIN), ["室"]);
            assert_eq!(code(&back(e)), "段长shi ˋ");
            assert_eq!(code(&back(e)), "段长shi");
        });
    }
}

#[test]
fn chosen_in_turn_strokes_and_tones_kept_past_a_pick_go_back_in_turn() {
    world().run(|e| {
        typed(e, "p");
        act(e, FilterAct::Tone(4));
        act(e, FilterAct::Tone(3));
        strike(e, PINYIN, "p");
        act(e, FilterAct::Tone(4));
        strike(e, PINYIN, "n");
        assert_eq!(code(&pick(e, PINYIN, "段")), "段zhang shi 丿丶ˇˋ");
        let shown: Vec<String> = (0..4).map(|_| code(&back(e))).collect();
        assert_eq!(shown, ["段zhang shi 丿ˇˋ", "段zhang shi 丿ˇ", "段zhang shi ˇ", "段zhang shi"]);
    });
}

#[test]
fn the_first_characters_strokes_all_go_with_it_and_stay_gone() {
    let mut w = world();
    w.settings.stroke_mode = StrokeMode::Head;
    w.run(|e| {
        typed(e, "ps");
        assert_eq!(code(&pick(e, PINYIN, "段长")), "段长shi");
        let s = (0..3).map(|_| back(e)).last().unwrap();
        assert_eq!(code(&s), "duan zhang");
    });
}

#[test]
fn strokes_nothing_left_matches_leave_the_bar_empty_till_backspace() {
    world().run(|e| {
        typed(e, "pp");
        // past the last character: nothing can match it there, and 横 starts none of shi's
        strike(e, PINYIN, "n");
        back(e);
        strike(e, PINYIN, "h");
        // 段长 is still offered, shorter than the strokes
        let s = pick(e, PINYIN, "段长");
        assert_eq!((code(&s).as_str(), s.candidates.len()), ("段长shi 一", 0));
        let s = back(e);
        assert_eq!((code(&s).as_str(), listed(&s)[0].as_str()), ("段长shi", "是"));
    });
}

// what is listed beside the readings is of all that is left, whatever its length
#[test]
fn an_emoji_picked_ends_the_input_and_its_strokes() {
    let mut w = world();
    w.put(files::EMOJI_DATA, "段长\t👮\tduan'zhang\n".as_bytes().to_vec());
    w.run(|e| {
        e.keys(PINYIN, "duanzhang");
        strike(e, PINYIN, "p");
        assert_eq!(text(&pick(e, PINYIN, "👮").commit), "👮");
        assert_eq!(code(&e.keys(PINYIN, "shi")), "shi");
        // after a pick too
        e.reset(PINYIN);
        e.keys(PINYIN, "shiduanzhang");
        strike(e, PINYIN, "np");
        assert_eq!(code(&pick(e, PINYIN, "室")), "室duan zhang 丿");
        assert_eq!(text(&pick(e, PINYIN, "👮").commit), "室👮");
        assert_eq!(code(&e.keys(PINYIN, "shi")), "shi");
    });
}

// @Uat("PY-347")
#[test]
fn every_keyboard_keeps_the_rest_strokes() {
    let grouped = |first: i32, letters: &NineKeyLetters, keys: &str| -> Vec<i32> {
        codes(letters, keys).into_iter().map(|c| first + c - letters.key('a' as u16) as i32).collect()
    };
    let (g14, g18) = (NineKeyLetters::g14(), NineKeyLetters::g18());
    let letters = |keys: &str| keys.chars().map(|c| c as i32).collect::<Vec<i32>>();
    let rows = [
        (PINYIN, ZIRANMA, "382694264744".chars().map(|c| pinyin_nine_key(c as u16)).collect()),
        (PINYIN, ZIRANMA, codes(g14, FULL)),
        (PINYIN, ZIRANMA, grouped(PINYIN_18.0, g18, FULL)),
        (SHUANGPIN, ZIRANMA, letters("drvhui")),
        (SHUANGPIN, XIAOHE, letters("drvhui")),
        (SHUANGPIN, ZIRANMA, grouped(SHUANGPIN_14.0, g14, "drvhui")),
        (SHUANGPIN, ZIRANMA, codes(g18, "drvhui")),
        (SHUANGPIN, LUAN17, letters("dxzzsj")),
    ];
    for (im, scheme, keys) in rows {
        let mut w = world();
        w.settings.shuangpin = scheme.to_string();
        w.run(|e| {
            let what = format!("{im} {scheme}");
            e.codes(im, &keys);
            let s = strike(e, im, "ppn");
            assert_eq!(listed(&s)[0], "段长室", "{what}");
            let s = pick(e, im, "段长");
            assert!(code(&s).starts_with("段长") && code(&s).ends_with(" 丶"), "{what}: {}", code(&s));
            assert_eq!(listed(&s), ["室"], "{what}");
            assert_eq!(text(&pick(e, im, "室").commit), "段长室", "{what}");
        });
    }
}

#[test]
fn a_tables_pinyin_lookup_keeps_them_as_pinyin_does() {
    world().run(|e| {
        e.keys(WUBI, &format!("z{FULL}"));
        for c in "ppn".encode_utf16() {
            e.press(WUBI, event::CHAR, filter_key(FilterAct::Stroke(c)));
        }
        let s = pick(e, WUBI, "段长");
        assert!(code(&s).ends_with("段长shi 丶"), "{}", code(&s));
        assert_eq!(listed(&s), ["室"]);
        let s = (0..4).map(|_| e.press(WUBI, event::BACKSPACE, 0)).last().unwrap();
        assert!(code(&s).ends_with("duan zhang 丿丿"), "{}", code(&s));
    });
}

// 逐字: the word the second letter is for is listed past the first page, on the full keys and the nine
// @Uat("PY-385")
#[test]
fn a_letter_each_goes_on_for_a_word_past_the_first_page() {
    let mut data = Pinyin::new().word("西安", -9.0, "xi an").word("西", -6.0, "xi").word("安", -6.0, "an");
    let lone = ["先", "线", "县", "现", "险", "限", "鲜", "仙", "闲", "显"];
    for (k, c) in lone.into_iter().enumerate() {
        data = data.word(c, -2.0 - k as f32 / 10.0, "xian");
    }
    let mut w = World::of(data);
    w.put(files::AUX_CODE_DATA, "先=ab\n县=ax\n西=ac\n安=bq\n".into());
    w.settings.aux_code = AuxScheme::Ziranma;
    w.settings.aux_mode = StrokeMode::PerChar;
    w.settings.page_size = 3;
    let keys = |on: &str| -> Vec<i32> { on.encode_utf16().map(i32::from).collect() };
    let nine = |on: &str| -> Vec<i32> { on.encode_utf16().map(pinyin_nine_key).collect() };
    for (typed, a, b) in [(keys("xian"), keys("a"), keys("b")), (nine("9426"), nine("2"), nine("2"))] {
        w.run(|e| {
            let press = |e: &mut Engines<'_>, k: &[i32]| {
                k.iter().map(|&c| e.press(PINYIN, event::CHAR, c)).last().expect("a key")
            };
            let s = press(e, &typed);
            assert!(!listed(&s).contains(&"西安".to_string()) && e.at(PINYIN, "西安") >= 3, "{:?}", listed(&s));
            act(e, FilterAct::Aux);
            press(e, &a);
            let both = press(e, &b);
            assert_eq!(listed(&both)[0], "西安", "{both:?}");
            let past = press(e, &b);
            assert_eq!(code(&past), code(&both), "none has a third character");
        });
    }
}

// the code of a table is the first character's: it ends with the pick, the strokes after stay
#[test]
fn an_aux_code_ends_with_the_pick_and_the_rest_strokes_stay() {
    let mut w = world();
    w.put(files::AUX_CODE_DATA, "段=ab\n短=cd\n长=ef\n".as_bytes().to_vec());
    w.settings.aux_code = AuxScheme::Ziranma;
    w.run(|e| {
        typed(e, "ppn");
        assert!(act(e, FilterAct::Aux).aux_code_on);
        e.keys(PINYIN, "c");
        let s = pick(e, PINYIN, "短");
        assert_eq!((code(&s).as_str(), s.aux_code_on), ("短zhang shi 丿丶", false));
        // a code begun with no letter, and what was used before it still returns
        act(e, FilterAct::Clear);
        strike(e, PINYIN, "p");
        pick(e, PINYIN, "长");
        act(e, FilterAct::Aux);
        let s = (0..4).map(|_| back(e)).last().unwrap();
        assert_eq!(code(&s), "短zhang 丿");
    });
}

// what is typed goes in before the character written over it: the first candidate, then what is left
#[test]
fn a_first_stroke_written_puts_every_character_in() {
    for (strokes, put) in [("ppz", "段长是"), ("pz", "段张是"), ("p", "段长是")] {
        world().run(|e| {
            typed(e, strokes);
            let reading = InkReading::new(vec![u16s("好")], vec![0.0]);
            let ink = Action::Ink { piece: e.ink_ended() + 1, reading: Some(reading) };
            assert_eq!(text(&e.sent(PINYIN, INK, &ink).commit), put, "{strokes}");
        });
    }
}

#[test]
fn a_commit_for_the_user_never_loses_what_was_picked() {
    let commit = |e: &mut Engines<'_>, im: &str| {
        let s = e.press(im, event::COMMIT_FIRST, 0);
        (text(&s.commit), code(&s))
    };
    world().run(|e| {
        // strokes that keep some of the rest, then none of it: dropped alone
        for (strokes, put) in [("ppn", "段长室"), ("ppz", "段长是"), ("pphhh", "段长是")] {
            typed(e, strokes);
            pick(e, PINYIN, "段长");
            assert_eq!(commit(e, PINYIN), (put.into(), "".into()), "{strokes}");
        }
        // a first candidate of the start alone goes on to the end, whatever was picked before it
        typed(e, "pzz");
        assert_eq!(commit(e, PINYIN), ("段张是".into(), "".into()));
        typed(e, "pzz");
        pick(e, PINYIN, "段");
        assert_eq!(commit(e, PINYIN), ("段张是".into(), "".into()));
        e.reset(PINYIN);
        e.keys(PINYIN, FULL);
        for t in [4, 3, 2] {
            act(e, FilterAct::Tone(t));
        }
        pick(e, PINYIN, "段长");
        assert_eq!(commit(e, PINYIN), ("段长是".into(), "".into()), "a tone");
        // a rest no word reads goes in as typed
        e.reset(PINYIN);
        e.keys(PINYIN, "duanv");
        pick(e, PINYIN, "段");
        assert_eq!(commit(e, PINYIN), ("段v".into(), "".into()));
        // nothing picked and none listed: nothing, the reset after it drops it
        let s = typed(e, "zzz");
        assert!(s.candidates.is_empty(), "{:?}", listed(&s));
        assert_eq!(commit(e, PINYIN), ("".into(), "duan zhang shi 乛乛乛".into()));
        e.keys(WUBI, &format!("z{FULL}"));
        for c in "ppz".encode_utf16() {
            e.press(WUBI, event::CHAR, filter_key(FilterAct::Stroke(c)));
        }
        pick(e, WUBI, "段长");
        assert_eq!(commit(e, WUBI).0, "段长是");
    });
}

#[test]
fn a_pick_gone_back_to_and_made_again_does_not_return_what_the_old_one_used() {
    world().run(|e| {
        typed(e, "ppn");
        pick(e, PINYIN, "段长");
        let back_to = e.press(PINYIN, event::CURSOR, 1);
        let other = back_to
            .candidates
            .iter()
            .map(|c| youmo_engine::text::lossy(c))
            .find(|t| t.chars().count() == 2 && t != "段长");
        let other = other.expect("another of two characters");
        assert_eq!(code(&pick(e, PINYIN, &other)), format!("{other}shi"));
        let s = (0..3).map(|_| back(e)).last().unwrap();
        assert_eq!(code(&s), "duan zhang", "段长's 丿丿 went with it");
    });
}

#[test]
fn the_strokes_drawn_for_a_syllable_listed_are_all_its_character() {
    let w = world();
    w.run(|e| {
        e.reset(PINYIN);
        assert_eq!(code(&e.keys(PINYIN, FULL)), "duan zhang shi");
        let listed = e.press(PINYIN, event::TAP, 5);
        assert_eq!(listed.syllable_listed, 1);
        assert!(strike(e, PINYIN, "pz").candidates.is_empty());
        act(e, FilterAct::Clear);
        let kept = strike(e, PINYIN, "ph");
        assert_eq!(kept.candidates.iter().map(|c| text(c)).collect::<Vec<_>>(), ["长"]);
        let picked = pick(e, PINYIN, "长");
        assert_eq!((code(&picked), picked.syllable_listed), ("duan 长 shi".into(), -1));
    });
}

// @Uat("PY-436")
#[test]
fn a_tone_keeps_what_a_look_up_by_strokes_found_that_is_read_in_it() {
    let data = Pinyin::new().word("段", -2.5, "duan").word("使", -2.6, "shi");
    let mut w = World::of(data.listed('段', "duan", 4).listed('使', "shi", 3));
    w.put(files::STROKE_DATA, strokes(&[("段", "psh"), ("使", "psh")]));
    w.run(|e| {
        for (tone, kept) in [(4, "段"), (3, "使")] {
            e.reset(PINYIN);
            let all = e.keys(PINYIN, "upsh");
            assert_eq!(listed(&all), ["段", "使"]);
            assert_eq!(listed(&act(e, FilterAct::Tone(tone))), [kept]);
        }
    });
}
