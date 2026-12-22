// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A syllable tapped in the code line: its characters and readings listed, and it alone changed.

use crate::boards::{code, first, nine, nine_on, on, plain, scheme, shuangpin};
use crate::typist::{Lexicon, Typist, bar, lexicon, shown};
use youmo_engine::pinyin::{NineKeyLetters, PinyinSegmenter, ShuangpinSegmenter, ZhuyinKeys};
use youmo_engine::session::{Action, Keys, Session, Snapshot};
use youmo_engine::text::lossy;

fn words() -> Lexicon {
    lexicon(
        &[
            ("你", -2.0, "ni"),
            ("米", -3.0, "mi"),
            ("泥", -4.0, "ni"),
            ("好", -2.5, "hao"),
            ("号", -3.0, "hao"),
            ("高", -3.0, "gao"),
            ("搞", -3.5, "gao"),
            ("干", -3.5, "gan"),
            ("韩", -4.0, "han"),
            ("哈", -4.0, "ha"),
            ("哦", -4.0, "o"),
            ("吗", -3.0, "ma"),
            ("妈", -3.5, "ma"),
            ("那", -3.5, "na"),
            ("你好", -3.0, "ni hao"),
            ("号码", -3.5, "hao ma"),
            ("方", -3.0, "fang"),
            ("案", -3.0, "an"),
            ("按", -3.5, "an"),
            ("反", -3.0, "fan"),
            ("感", -3.2, "gan"),
        ],
        &[("你好", "吗", -0.5)],
    )
}

fn nine_keys() -> Typist {
    on(words(), nine(), |p| {
        p.spell = true;
        p.prediction = false;
    })
}

fn full() -> Typist {
    on(words(), plain(PinyinSegmenter::new()), |p| p.prediction = false)
}

// what is listed for the syllable: its place in the code line, the characters, the readings
fn listed(s: &Snapshot) -> (String, Vec<String>, Vec<String>) {
    let (a, b) = s.preedit_syllables[usize::try_from(s.syllable_listed).expect("a syllable listed")];
    (String::from_utf16_lossy(&s.preedit[a as usize..=b as usize]), shown(s), bar(s))
}

fn strings(all: &[&str]) -> Vec<String> {
    all.iter().map(|s| s.to_string()).collect()
}

// @Uat("PY-420")
#[test]
fn a_tap_lists_the_syllable_it_falls_in_and_puts_the_cursor_there() {
    let mut s = nine_keys();
    let typed = s.keys("6442662");
    assert_eq!((code(&typed), first(&typed), typed.syllable_listed), ("ni hao ma".into(), "你好吗".into(), -1));
    let tapped = s.mark(4);
    assert_eq!(listed(&tapped), ("hao".into(), strings(&["好", "号"]), strings(&["hao", "gao", "gan", "han"])));
    assert_eq!((code(&tapped), tapped.cursor), (code(&typed), 4));
    // each of the others too, the last at its end
    assert_eq!(listed(&s.mark(0)).1, ["你", "泥"]);
    let last = s.mark(9);
    assert_eq!((listed(&last), last.cursor), (("ma".into(), strings(&["吗", "妈"]), strings(&["ma", "na"])), 9));
}

// @Uat("PY-420")
#[test]
fn the_same_tap_again_or_the_end_is_the_whole_sentence_again() {
    let mut s = nine_keys();
    let typed = s.keys("6442662");
    for back in [|s: &mut Typist| s.mark(5), |s: &mut Typist| s.end()] {
        s.mark(4);
        let whole = back(&mut s);
        assert_eq!((shown(&whole), bar(&whole)), (shown(&typed), bar(&typed)));
        assert_eq!((whole.cursor, whole.syllable_listed), (-1, -1));
    }
}

// @Uat("PY-421")
#[test]
fn a_reading_changes_its_own_syllable_alone() {
    let mut s = nine_keys();
    s.keys("6442662");
    let tapped = s.mark(4);
    let gao = s.bar(&tapped, "gao");
    assert_eq!((code(&gao), gao.syllable_listed, gao.cursor), ("ni gao'ma".into(), -1, -1));
    assert_eq!(first(&gao), "你高吗");
    // it may be changed again, on the same keys
    let again = s.mark(4);
    assert_eq!(listed(&again), ("gao".into(), strings(&["高", "搞"]), strings(&["gao", "hao", "gan", "han"])));
    let han = s.bar(&again, "han");
    assert_eq!((code(&han), first(&han)), ("ni han'ma".into(), "你韩吗".into()));
    assert_eq!([code(&s.backspace()), code(&s.backspace())], ["ni gao'ma", "ni hao ma"]);
    assert_eq!(code(&s.backspace()), "ni hao m");
}

// @Uat("PY-420")
#[test]
fn a_character_changes_its_own_syllable_alone() {
    let mut s = nine_keys();
    s.keys("6442662");
    s.mark(4);
    s.take("号");
    let chosen = s.end();
    assert_eq!((code(&chosen), first(&chosen)), ("ni 号 ma".into(), "你号码".into()));
    assert!(shown(&chosen).iter().all(|c| c.chars().count() < 2 || c.contains('号')), "{:?}", shown(&chosen));
    let back = s.backspace();
    assert_eq!((code(&back), first(&back)), ("ni hao ma".into(), "你好吗".into()));
    s.mark(4);
    s.take("号");
    assert_eq!(s.raw(), "ni号ma");
}

#[test]
fn a_word_with_the_character_in_its_place_still_stands() {
    let mut s = full();
    s.keys("nihaoma");
    s.mark(4);
    s.take("好");
    let chosen = s.end();
    assert_eq!((code(&chosen), first(&chosen)), ("ni 好 ma".into(), "你好吗".into()));
    assert_eq!(s.first(), "你好吗");
    assert_eq!(code(&s.keys("ni")), "ni");
}

#[test]
fn the_syllables_beside_it_keep_their_bounds() {
    let mut s = full();
    let typed = s.keys("fangan");
    assert_eq!(code(&typed), "fang an");
    let tapped = s.mark(6);
    assert_eq!(listed(&tapped), ("an".into(), strings(&["案", "按"]), vec![]));
    s.take("按");
    let chosen = s.end();
    assert_eq!((code(&chosen), first(&chosen)), ("fang 按".into(), "方按".into()));
    // typed on: a new syllable
    assert_eq!(code(&s.keys("ma")), "fang 按 ma");
}

#[test]
fn typing_and_backspace_at_the_tap_are_as_before_and_list_the_whole_again() {
    let mut s = full();
    s.keys("nihoma");
    s.mark(4);
    let typed = s.key('a');
    assert_eq!((code(&typed), typed.cursor, typed.syllable_listed), ("ni hao ma".into(), 5, -1));
    s.mark(5);
    let deleted = s.backspace();
    assert_eq!((deleted.cursor, deleted.syllable_listed), (4, -1));
    assert_eq!(String::from_utf16_lossy(&deleted.preedit).replace(' ', ""), "nihoma");
}

// @Uat("PY-421")
#[test]
fn backspace_right_after_a_chosen_character_takes_it_back_and_deletes_nothing() {
    let mut s = nine_keys();
    s.keys("6442662");
    s.mark(4);
    s.take("号");
    s.keys("62");
    s.mark(3);
    let back = s.backspace();
    assert!(code(&back).starts_with("ni hao "), "{}", code(&back));
    assert_eq!(s.s.keys_held(), 9);
}

#[test]
fn keys_typed_on_read_the_last_syllable_again() {
    let mut s = nine_keys();
    s.keys("6442646");
    s.mark(4);
    let tapped = s.act(Action::Step(0));
    assert_eq!(tapped.syllable_listed, -1);
    let mut s = nine_keys();
    s.keys("644264");
    let tapped = s.mark(1);
    s.bar(&tapped, "mi");
    // 426 whole once its last key is typed
    assert_eq!(code(&s.keys("26")).split(' ').next(), Some("mi'hao"));
}

#[test]
fn a_piece_picked_stands_and_the_rest_is_changed_after_it() {
    let mut s = nine_keys();
    s.keys("6442662");
    s.take("你");
    let tapped = s.mark(6);
    assert_eq!(listed(&tapped).0, "ma");
    let na = s.bar(&tapped, "na");
    assert_eq!((code(&na), first(&na)), ("你hao na".into(), "好那".into()));
    s.mark(2);
    s.take("号");
    assert_eq!(code(&s.end()), "你号 na");
    assert_eq!([code(&s.backspace()), code(&s.backspace())], ["你hao na", "你hao ma"]);
    assert_eq!(s.s.picks_held(), 1);
}

#[test]
fn every_grouped_keyboard_changes_one_syllable() {
    let fourteen = NineKeyLetters::g14();
    let eighteen = NineKeyLetters::g18();
    for (name, keys, typed) in [
        ("14", nine_on(fourteen), crate::boards::codes(Some(fourteen), "nihaoma")),
        ("18", nine_on(eighteen), crate::boards::codes(Some(eighteen), "nihaoma")),
        ("xiaohe 18", shuangpin("XIAOHE", Some(eighteen), &[]), crate::boards::codes(Some(eighteen), "nihcma")),
    ] {
        let mut s = on(words(), keys, |p| {
            p.spell = true;
            p.prediction = false;
        });
        let row = s.keys(&typed);
        assert_eq!(code(&row), "ni hao ma", "{name}");
        let tapped = s.mark(4);
        assert_eq!(listed(&tapped).1, ["好", "号"], "{name}");
        let other = bar(&tapped).into_iter().nth(1);
        if let Some(other) = other {
            let taken = s.bar(&tapped, &other);
            assert_eq!(code(&taken), format!("ni {other}'ma"), "{name}");
            assert_eq!(code(&s.backspace()), "ni hao ma", "{name}");
            s.mark(4);
        }
        s.take("号");
        let chosen = s.end();
        assert_eq!((code(&chosen), first(&chosen)), ("ni 号 ma".into(), "你号码".into()), "{name}");
        assert_eq!(code(&s.backspace()), "ni hao ma", "{name}");
    }
}

// whether every key shown is of a syllable: these few words have none for some
fn read_whole(s: &Snapshot) -> bool {
    let covered = |i: usize| s.preedit_syllables.iter().any(|&(a, b)| (a..=b).contains(&(i as i32)));
    let symbol = |c: u16| (0x3100..0x3130).contains(&c);
    let read = |(i, &c): (usize, &u16)| c == b'\'' as u16 || c == b' ' as u16 || c > 127 && !symbol(c) || covered(i);
    s.preedit.iter().enumerate().all(read)
}

// whatever is typed and picked before: a syllable changed and Backspace leave all as it was, and changing one leaves
// the rest of the code line as it was
// @Uat("PY-421")
#[test]
fn a_change_is_one_syllables_and_one_backspace_takes_it_back_on_every_keyboard() {
    let (g14, g18, sp9) = (NineKeyLetters::g14(), NineKeyLetters::g18(), NineKeyLetters::nine_sp());
    // 注音's groups, and its third tone; more of the groups than of the tone
    let groups: Vec<u16> = (0..9).chain(0..9).map(ZhuyinKeys::group_code).chain([ZhuyinKeys::tone_code(3)]).collect();
    let groups = lossy(&groups);
    type Board<'a> = (&'a str, fn() -> Keys<'static>, Option<&'a NineKeyLetters>, &'a str);
    let boards: [Board; 9] = [
        ("26", || plain(PinyinSegmenter::new()), None, "nihaomgfzy"),
        ("9", nine, None, "2466423"),
        ("14", || nine_on(NineKeyLetters::g14()), Some(g14), "nihaomgfzy"),
        ("18", || nine_on(NineKeyLetters::g18()), Some(g18), "nihaomgfzy"),
        (
            "luan17",
            || Keys::Pinned(Box::new(ShuangpinSegmenter::new(scheme("LUAN17"), &[], true, true))),
            None,
            "njhbmhqh",
        ),
        ("zhuyin 9", || nine_on(ZhuyinKeys::nine()), None, &groups),
        ("xiaohe 26", || shuangpin("XIAOHE", None, &[]), None, "nihcmaghfj"),
        ("xiaohe 18", || shuangpin("XIAOHE", Some(NineKeyLetters::g18()), &[]), Some(g18), "nihcmaghfj"),
        ("xiaohe 9", || shuangpin("XIAOHE", Some(NineKeyLetters::nine_sp()), &[]), Some(sp9), "nihcmaghfj"),
    ];
    let mut changed = 0;
    for (name, keys, letters, alphabet) in boards {
        for seed in 0..60u64 {
            let mut x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
            let mut next = |n: usize| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 20) as usize % n
            };
            let mut s = on(words(), keys(), |p| {
                p.spell = name != "26";
                p.prediction = false;
            });
            for step in 0..40 {
                let c = alphabet.chars().nth(next(alphabet.chars().count())).unwrap();
                let typed = crate::boards::codes(letters, &c.to_string());
                let page = match next(12) {
                    0 => s.backspace(),
                    1 if step > 4 => s.act(Action::Pick(1)),
                    2 => s.step(-1),
                    _ => {
                        s.end();
                        s.keys(&typed)
                    }
                };
                let at = |s: &Snapshot| (code(s), shown(s), s.cursor, s.syllables.clone());
                if page.preedit.is_empty() || page.predicting {
                    continue;
                }
                let before = s.end();
                // what is read as nothing is read again as it may
                if !read_whole(&before) {
                    continue;
                }
                let tapped = s.mark(next(before.preedit.len() + 1) as i32);
                let Some(&(a, b)) = usize::try_from(tapped.syllable_listed).ok().map(|i| &tapped.preedit_syllables[i])
                else {
                    s.end();
                    continue;
                };
                assert_eq!(code(&tapped), code(&before), "{name} {seed}");
                let count = before.preedit_syllables.len();
                let keys_held = s.s.keys_held();
                let after = if !tapped.syllables.is_empty() && next(2) == 0 {
                    let index = next(tapped.syllables.len()) as i32;
                    s.act(Action::Syllable { index, of: tapped.syllables_id })
                } else if tapped.candidates.is_empty() {
                    s.end();
                    continue;
                } else if count == 1 {
                    // a lone syllable's pick is the pick it always was
                    continue;
                } else {
                    s.act(Action::Pick(next(tapped.candidates.len()) as i32))
                };
                assert!(after.commit.is_empty(), "{name} {seed}");
                let letters_of = |x: &[u16]| lossy(x).replace(['\'', ' '], "");
                let (was, now) = (&before.preedit, letters_of(&after.preedit));
                let (head, tail) = (letters_of(&was[..a as usize]), letters_of(&was[b as usize + 1..]));
                assert!(
                    !read_whole(&after) || now.starts_with(&head) && now.ends_with(&tail),
                    "{name} {seed}: {} {now}",
                    lossy(was)
                );
                if next(2) == 0 {
                    let back = s.backspace();
                    assert_eq!(at(&back), at(&before), "{name} {seed}: after {}", code(&after));
                    assert_eq!(s.s.keys_held(), keys_held, "{name} {seed}");
                }
                changed += 1;
            }
            // nothing left that Backspace cannot take away
            s.end();
            let mut left = 400;
            while s.s.keys_held() > 0 {
                s.backspace();
                left -= 1;
                assert!(left > 0, "{name} {seed}");
            }
        }
    }
    assert!(changed > 1500, "{changed}");
}

// where a word picked and the pinyin after it meet, the tap is the word's, as before
#[test]
fn a_tap_where_a_pick_ends_goes_back_to_the_pick() {
    let mut s = nine_keys();
    s.keys("6442662");
    s.take("你");
    let back = s.mark(1);
    assert_eq!((code(&back), back.cursor, back.syllable_listed), ("你hao ma".into(), 1, -1));
    assert_eq!(first(&back), "你");
    assert_eq!(listed(&s.mark(2)).0, "hao");
}
