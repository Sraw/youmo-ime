// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Pinyin typed in zhuyin: 大千's keys and 注音九键, shown in zhuyin, and a tone typed or not.

use crate::typist::{Learner, Lexicon, Typist, bar, event, few_words, ids, lexicon, shown};
use youmo_engine::learn::spelled_form::SpelledForm;
use youmo_engine::learn::{Code, LearnRecord, Row, Words};
use youmo_engine::pinyin::{GROUP_SYMBOLS, T9Segmenter, ZhuyinKeys};
use youmo_engine::runtime::keyboard::{self, Keyboard, event as to};
use youmo_engine::session::{Action, Keys, Snapshot};
use youmo_engine::text::{Text, lossy, u16s};

// whether a character read so may have the tone
type Allows = fn(u32, i32, i32) -> bool;

const NINE: &str = "zy:nine";
const DACHEN: &str = "zy:dachen";

fn kind(nine: bool) -> &'static str {
    if nine { NINE } else { DACHEN }
}

fn zhuyin(l: &Learner, nine: bool, allows: Option<Allows>) -> Typist {
    let keys = if nine { ZhuyinKeys::nine() } else { ZhuyinKeys::dachen() };
    l.letters(|p| {
        p.segmenter = Keys::Keyed(Box::new(T9Segmenter::new(&[], false, keys, false)));
        p.spell = true;
        p.tone_allows = allows.map(|a| Box::new(a) as _);
        p.learn_to = l.learn_to(kind(nine));
    })
}

fn over_few(nine: bool) -> Typist {
    zhuyin(&Learner::new(few_words()), nine, None)
}

// symbols and tone marks as the keys' codes: 九键 the group a symbol is in
fn codes(nine: bool, typed: &str) -> Text {
    let code = |c: char| match "ˉˊˇˋ˙".chars().position(|m| m == c) {
        Some(tone) => ZhuyinKeys::tone_code(tone as i32 + 1),
        None if nine => ZhuyinKeys::group_code(GROUP_SYMBOLS.iter().position(|g| g.contains(c)).unwrap()),
        None => ZhuyinKeys::symbol_code(c as u16).unwrap(),
    };
    typed.chars().map(code).collect()
}

fn spell(s: &mut Typist, nine: bool, typed: &str) -> Snapshot {
    codes(nine, typed).into_iter().map(|c| s.act(Action::key(c))).last().expect("a key")
}

// the first for a fresh input, left empty again
fn first_for(s: &mut Typist, nine: bool, typed: &str) -> String {
    let first = shown(&spell(s, nine, typed)).remove(0);
    s.act(Action::Reset);
    first
}

// each in a field of its own: none follows another
fn pick(s: &mut Typist, nine: bool, typed: &str, text: &str) {
    spell(s, nine, typed);
    s.take(text);
    s.act(Action::Reset);
}

#[test]
fn a_word_typed_by_its_symbols_or_their_groups_shows_in_zhuyin() {
    for (nine, typed, code) in [(false, "ㄋㄧˇㄏㄠˇ", "ㄋㄧˇ ㄏㄠˇ"), (true, "ㄋㄧㄏㄠ", "ㄋㄧ ㄏㄠ")]
    {
        let page = spell(&mut over_few(nine), nine, typed);
        assert_eq!((shown(&page)[0].as_str(), lossy(&page.preedit)), ("你好", code.into()));
    }
}

/// Never pinyin's letters, one taken too.
#[test]
fn the_nine_keys_offer_the_syllables_in_zhuyin() {
    let mut s = over_few(true);
    let page = spell(&mut s, true, "ㄋㄧㄏㄠ");
    let all = bar(&page);
    assert_eq!(all[0], "ㄋㄧ");
    assert!(all.iter().all(|y| y.chars().all(|c| ZhuyinKeys::symbol_code(c as u16).is_some())), "{all:?}");
    let code = lossy(&take(&mut s, &page, "ㄇㄧ").preedit);
    assert!(code.starts_with("ㄇㄧ") && code.ends_with("ㄏㄠ"), "{code}");
    assert!(!code.contains(|c: char| c.is_ascii_lowercase()), "{code}");
}

fn take(s: &mut Typist, page: &Snapshot, syllable: &str) -> Snapshot {
    let all = bar(page);
    let index = all.iter().position(|y| y == syllable).unwrap_or_else(|| panic!("{syllable} in {all:?}"));
    s.act(Action::Syllable { index: index as i32, of: page.syllables_id })
}

#[test]
fn on_dachen_the_space_is_the_first_tone_and_then_the_pick() {
    let (mut k, mut s) = (Keyboard::new(true), over_few(false));
    for c in "ㄓㄨㄥ".chars() {
        let place = codes(false, &c.to_string())[0] - codes(false, "ㄅ")[0];
        event(&mut k, &mut s, to::CHAR, keyboard::ZHUYIN_FULL.0 + i32::from(place));
    }
    let toned = event(&mut k, &mut s, to::CHAR, ' ' as i32);
    assert_eq!((lossy(&toned.preedit), shown(&toned)[0].as_str()), ("ㄓㄨㄥˉ".into(), "中"));
    assert_eq!(lossy(&event(&mut k, &mut s, to::CHAR, ' ' as i32).commit), "中");
}

#[test]
fn a_tone_with_nothing_typed_is_not_typed() {
    for nine in [false, true] {
        let mut s = over_few(nine);
        let page = spell(&mut s, nine, "ˇ");
        assert!(page.preedit.is_empty() && page.commit.is_empty());
        assert_eq!(lossy(&spell(&mut s, nine, "ㄋㄧ").preedit), "ㄋㄧ");
    }
}

/// 注音文: never the keys' codes, which no app can draw.
#[test]
fn enter_puts_in_the_zhuyin_shown() {
    let mut s = over_few(false);
    spell(&mut s, false, "ㄅˇ");
    assert_eq!(lossy(&s.act(Action::CommitRaw).commit), "ㄅˇ");
}

#[test]
fn a_tone_the_reading_has_not_puts_the_word_after_and_never_out() {
    // 你 and 𠀀 have the third tone alone; 𠀀's is asked by its code point, not half of it
    let ni: Allows = |c, syllable, tone| !(c == '你' as u32 && syllable == ids("ni")[0] && tone != 3);
    let wide: Allows = |c, _, tone| !(c == 0x20000 && tone != 3);
    let beyond = lexicon(
        &[
            ("𠀀", -1.0, "ni"),
            ("你", -2.0, "ni"),
            ("𠀀好", -1.0, "ni hao"),
            ("你好", -2.0, "ni hao"),
            ("好", -2.5, "hao"),
        ],
        &[],
    );
    for (words, allows, typed, first, after) in [
        (few_words(), ni, "ㄋㄧ", "你", None),
        (few_words(), ni, "ㄋㄧˇ", "你", None),
        (few_words(), ni, "ㄋㄧˊ", "拟", Some("你")),
        (beyond, wide, "ㄋㄧˇ", "𠀀", None),
        (beyond, wide, "ㄋㄧˊ", "你", Some("𠀀")),
        (beyond, wide, "ㄋㄧˇㄏㄠˇ", "𠀀好", None),
        (beyond, wide, "ㄋㄧˊㄏㄠˇ", "你好", Some("𠀀好")),
    ] {
        let all = shown(&spell(&mut zhuyin(&Learner::new(words), false, Some(allows)), false, typed));
        assert_eq!(all[0], first, "{typed}");
        assert!(after.is_none_or(|a| all.iter().any(|t| t == a)), "{typed} {all:?}");
    }
}

#[test]
fn a_pin_is_filed_under_the_zhuyin_keyboard_and_links_no_spelling() {
    for nine in [false, true] {
        let l = Learner::new(few_words());
        let mut s = zhuyin(&l, nine, None);
        spell(&mut s, nine, "ㄋㄧ");
        s.act(Action::Pin(0));
        let [LearnRecord::Pin { code, .. }] = &l.heard()[..] else { panic!("{:?}", l.heard()) };
        assert_eq!(lossy(&code.kind), kind(nine));
    }
    // their keys are no letters of the reading
    assert!(SpelledForm::of(&u16s(DACHEN), &u16s("abcd"), &u16s("ni hao")).is_none());
    assert_eq!(SpelledForm::filed_under(&u16s(NINE), &u16s("ab"), &u16s("ni hao")), Some('a' as u16));
}

#[test]
fn a_whole_syllable_shown_as_its_initial_is_on_the_bar_once() {
    for symbol in ["ㄓ", "ㄔ", "ㄕ", "ㄖ", "ㄗ", "ㄘ", "ㄙ"] {
        let mut s = over_few(true);
        let page = spell(&mut s, true, symbol);
        assert_eq!(bar(&page).iter().filter(|y| *y == symbol).count(), 1, "{symbol}");
        let taken = take(&mut s, &page, symbol);
        assert_eq!(lossy(&taken.preedit), symbol);
        // taken again it is the key it is already, and one ⌫ still gives the group's key back
        assert_eq!(lossy(&take(&mut s, &taken, symbol).preedit), symbol);
        assert_eq!(bar(&s.act(Action::Backspace)), bar(&page), "{symbol}");
    }
}

#[test]
fn an_initial_taken_goes_on_into_the_final_or_is_its_whole_syllable() {
    for (initial, rest, first) in
        [("ㄓ", "ㄨㄥ", "中"), ("ㄖ", "ㄑㄧ", "日期"), ("ㄋ", "ㄧㄏㄠ", "你好"), ("ㄋ", "ㄏ", "ㄋㄏ")]
    {
        let mut s = over_few(true);
        let page = spell(&mut s, true, initial);
        assert_eq!(lossy(&take(&mut s, &page, initial).preedit), initial);
        assert_eq!(shown(&spell(&mut s, true, rest))[0], first);
    }
    // given back it is the group's key, not the initial alone
    let mut s = over_few(true);
    let page = spell(&mut s, true, "ㄓ");
    take(&mut s, &page, "ㄓ");
    let back = s.act(Action::Backspace);
    assert_eq!(back.preedit, page.preedit);
    assert!(bar(&back).iter().any(|y| y == "ㄗ"));
}

#[test]
fn a_word_typed_with_a_tone_and_without_is_learned_as_one() {
    for nine in [false, true] {
        let l = Learner::new(few_words());
        let mut s = zhuyin(&l, nine, None);
        assert_ne!(first_for(&mut s, nine, "ㄋㄧ"), "拟");
        pick(&mut s, nine, "ㄋㄧˇ", "拟");
        pick(&mut s, nine, "ㄋㄧ", "拟");
        assert_eq!([first_for(&mut s, nine, "ㄋㄧ"), first_for(&mut s, nine, "ㄋㄧˇ")], ["拟", "拟"]);
        let code = |c: &youmo_engine::learn::Commit| c.rows.iter().find(|r| r.whole()).unwrap().code.clone();
        let commits = l.commits();
        assert_eq!(code(&commits[0]), code(&commits[1]));
        assert_eq!(code(&commits[0]), Code::new(u16s(kind(nine)), codes(nine, "ㄋㄧ")));
        // undone and forgotten from the one record
        pick(&mut s, nine, "ㄋㄧˇ", "拟");
        for c in l.commits() {
            assert!(l.log.lock().unwrap().undo(c.seq));
        }
        assert_ne!(first_for(&mut s, nine, "ㄋㄧ"), "拟");
        pick(&mut s, nine, "ㄋㄧˇ", "拟");
        l.log.lock().unwrap().forget(&u16s("拟"));
        assert_eq!(l.uses(kind(nine), &lossy(&codes(nine, "ㄋㄧ")), "拟", "ni"), 0);
    }
}

/// Written before tones were dropped from codes: read no more, and kept until forgotten.
#[test]
fn an_old_record_under_a_tone_is_kept_and_not_read() {
    for nine in [false, true] {
        let l = Learner::new(few_words());
        let mut s = zhuyin(&l, nine, None);
        let toned = |mark: &str| Code::new(u16s(kind(nine)), codes(nine, &format!("ㄋㄧ{mark}")));
        let row = || Row {
            flags: Row::PICK | Row::WHOLE | Row::CORRECTED,
            code: toned("ˇ"),
            prev: Text::new(),
            words: Words::of(u16s("拟"), u16s("ni")),
            how: b'B' as u16,
            origin: Row::DICTIONARY,
            shown: u16s("你"),
        };
        for _ in 0..2 {
            l.log.lock().unwrap().record(vec![row()], &[], &[]);
        }
        l.log.lock().unwrap().pin(&toned("ˋ"), &u16s("逆"), &u16s("ni"), true);
        for typed in ["ㄋㄧ", "ㄋㄧˇ", "ㄋㄧˋ"] {
            assert_eq!(first_for(&mut s, nine, typed), "你");
        }
        let kept = || l.uses(kind(nine), &lossy(&toned("ˇ").keys), "拟", "ni");
        assert_eq!(kept(), 2);
        l.log.lock().unwrap().forget(&u16s("拟"));
        assert_eq!(kept(), 0);
    }
}

// 妈 mā, 马 mǎ, 吗 ma; any other character any tone
fn ma() -> (Lexicon, Allows) {
    let words = lexicon(
        &[
            ("妈", -2.0, "ma"),
            ("马", -3.0, "ma"),
            ("吗", -3.5, "ma"),
            ("好", -2.5, "hao"),
            ("你", -2.0, "ni"),
            ("好马", -6.0, "hao ma"),
        ],
        &[],
    );
    let tones: Allows = |c, _, tone| match char::from_u32(c) {
        Some('妈') => tone == 1,
        Some('马') => tone == 3,
        Some('吗') => tone == 5,
        _ => true,
    };
    (words, tones)
}

/// Learned or pinned, it is first with no tone typed or its own.
#[test]
fn a_word_put_first_gives_way_to_a_tone_it_has_not() {
    let (words, tones) = ma();
    for (nine, pinned) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut s = zhuyin(&Learner::new(words), nine, Some(tones));
        assert_eq!(first_for(&mut s, nine, "ㄇㄚ"), "妈");
        if pinned {
            spell(&mut s, nine, "ㄇㄚ");
            let at = s.find("马");
            s.act(Action::Pin(at));
            s.act(Action::Reset);
        } else {
            pick(&mut s, nine, "ㄇㄚ", "马");
            pick(&mut s, nine, "ㄇㄚ", "马");
        }
        for (typed, first) in [("ㄇㄚ", "马"), ("ㄇㄚˇ", "马"), ("ㄇㄚˉ", "妈")] {
            assert_eq!(first_for(&mut s, nine, typed), first, "nine {nine}, pinned {pinned}, {typed}");
        }
    }
}

#[test]
fn a_pinned_word_goes_into_a_sentence_only_where_no_tone_disagrees() {
    let (words, tones) = ma();
    for nine in [false, true] {
        let mut s = zhuyin(&Learner::new(words), nine, Some(tones));
        for (typed, word) in [("ㄇㄚ", "马"), ("ㄏㄠㄇㄚ", "好马")] {
            spell(&mut s, nine, typed);
            let at = s.find(word);
            s.act(Action::Pin(at));
            s.act(Action::Reset);
        }
        for (typed, first) in [("ㄏㄠˇㄇㄚˉㄋㄧˇ", "好妈你"), ("ㄏㄠㄇㄚㄋㄧ", "好马你"), ("ㄏㄠˇㄇㄚˇㄋㄧˇ", "好马你")]
        {
            assert_eq!(first_for(&mut s, nine, typed), first, "nine {nine}, {typed}");
        }
    }
}
