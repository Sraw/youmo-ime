// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Pinyin on keys of several letters: what the digits read as, the bar's syllables taken and given back, 连按.

use crate::typist::{Learner, Lexicon, Typist, bar, event, lexicon, shown};
use youmo_engine::lattice::CoarseWords;
use youmo_engine::learn::LearnRecord;
use youmo_engine::pinyin::{Fuzzy, NineKeyLetters, PinyinSegmenter, T9Segmenter};
use youmo_engine::runtime::keyboard::{self, Keyboard, event as to};
use youmo_engine::session::{Action, Keys, Session, Snapshot};
use youmo_engine::text::{Text, lossy, u16s};

fn words() -> Lexicon {
    lexicon(
        &[
            ("你", -2.0, "ni"),
            ("米", -3.0, "mi"),
            ("哦", -4.0, "o"),
            ("好", -2.5, "hao"),
            ("高", -3.0, "gao"),
            ("你好", -2.5, "ni hao"),
            ("米糕", -5.0, "mi gao"),
            ("爸爸", -4.0, "ba ba"),
        ],
        &[],
    )
}

fn nine() -> Typist {
    over(words())
}

fn over(l: Lexicon) -> Typist {
    Learner::new(l).nine_keys(|_| {})
}

fn letters_on(l: &Learner, letters: &NineKeyLetters, fuzzy: &[Fuzzy]) -> Typist {
    let keys = T9Segmenter::new(fuzzy, false, letters, false);
    l.nine_keys(|p| p.segmenter = Keys::Keyed(Box::new(keys)))
}

fn preedit(s: &Snapshot) -> String {
    lossy(&s.preedit)
}

fn has(all: &[String], text: &str) -> bool {
    all.iter().any(|t| t == text)
}

fn letter(s: &mut Typist, c: char, again: bool) -> Snapshot {
    s.act(Action::Letter { letter: c as u16, again, glided: false })
}

// [digit] pressed [times] fast, as the keyboard sends it: the key, then each press again its next letter
fn press(s: &mut Typist, digit: char, times: usize, keys: &NineKeyLetters) -> Snapshot {
    let mut page = s.key(digit);
    let on = keys.letters(digit as u16).to_vec();
    for n in 1..times {
        page = s.act(Action::Letter { letter: on[n % on.len()], again: true, glided: false });
    }
    page
}

fn take(s: &mut Typist, page: &Snapshot, syllable: &str) -> Snapshot {
    let all = bar(page);
    let index = all.iter().position(|y| y == syllable).unwrap_or_else(|| panic!("{syllable} in {all:?}"));
    s.act(Action::Syllable { index: index as i32, of: -1 })
}

const NI_BAR: [&str; 8] = ["ni", "mi", "o", "m", "n", "M", "N", "O"];

#[test]
fn digits_show_as_the_pinyin_of_the_best_reading() {
    let mut s = nine();
    let page = s.keys("64426");
    assert_eq!((shown(&page)[0].as_str(), preedit(&page)), ("你好", "ni hao".into()));
    // the first digits' syllables, the best reading's first, the initials of 6, then its letters
    assert_eq!(bar(&page), NI_BAR);
    // the syllables with their id: a pick from the list shown names it
    assert_eq!(nine().s.type_all(&u16s("64426")), page);
}

#[test]
fn the_letters_and_the_bar_follow_the_first_as_habits_rank_it() {
    let mut s = nine();
    assert_eq!(shown(&s.keys("64426"))[0], "你好");
    s.act(Action::Reset);
    for _ in 0..2 {
        s.pick("64426", "米糕");
        s.act(Action::Reset);
    }
    let page = s.keys("64426");
    assert_eq!((shown(&page)[0].as_str(), preedit(&page), bar(&page)[0].as_str()), ("米糕", "mi gao".into(), "mi"));
}

#[test]
fn a_syllable_taken_is_counted_and_the_first_candidates_heads_the_bar() {
    let l = Learner::new(lexicon(
        &[("先", -2.0, "xian"), ("一", -1.0, "yi"), ("西", -3.0, "xi"), ("安", -3.0, "an"), ("西安", -4.0, "xi an")],
        &[],
    ));
    let mut s = l.nine_keys(|_| {});
    let at = |all: &[String], y: &str| all.iter().position(|t| t == y).unwrap();
    let fresh = bar(&s.keys("9426"));
    assert!(fresh[0] == "xian" && at(&fresh, "yi") < at(&fresh, "xi"), "{fresh:?}");
    s.act(Action::Reset);
    for _ in 0..2 {
        let page = s.keys("9426");
        let xi = take(&mut s, &page, "xi");
        s.tap(&xi, "西安");
        s.act(Action::Reset);
    }
    let taken: Vec<i32> = l
        .log
        .lock()
        .unwrap()
        .state()
        .bars
        .iter()
        .filter(|(t, _)| t.syllable == u16s("xi"))
        .map(|(_, c)| c.count)
        .collect();
    assert_eq!(taken, [2]);
    let page = s.keys("9426");
    let learned = bar(&page);
    assert_eq!(preedit(&page), "xi an");
    assert_eq!(learned[..2], ["xi", "xian"]);
    assert!(at(&learned, "xian") < at(&learned, "yi"), "{learned:?}");
}

#[test]
fn a_syllable_taken_narrows_the_readings_and_backspace_gives_back_the_last() {
    let mut s = nine();
    s.keys("64426");
    let taken = s.act(Action::Syllable { index: 1, of: -1 });
    assert_eq!((shown(&taken)[0].as_str(), preedit(&taken)), ("米糕", "mi'gao".into()));
    assert!(has(&bar(&taken), "gao") && has(&bar(&taken), "hao"));
    let back = s.act(Action::Backspace);
    assert_eq!((shown(&back)[0].as_str(), bar(&back)), ("你好", NI_BAR.map(String::from).to_vec()));
    assert_eq!(preedit(&s.act(Action::Backspace)), "ni ha");
    s.act(Action::Reset);
    let page = s.keys("64426");
    let first = take(&mut s, &page, "ni");
    let both = take(&mut s, &first, "hao");
    assert_eq!((shown(&both)[0].as_str(), bar(&both).len()), ("你好", 0));
    let back = s.act(Action::Backspace);
    assert_eq!(preedit(&back), "ni'hao");
    assert!(has(&bar(&back), "hao"));
}

#[test]
fn a_pin_is_kept_after_a_syllable_taken() {
    let mut s = nine();
    s.keys("64426");
    let at = s.find("米糕");
    s.act(Action::Pin(at));
    s.act(Action::Reset);
    let page = s.keys("6464426");
    let ni = take(&mut s, &page, "ni");
    assert!(preedit(&ni).starts_with("ni'"));
    assert_eq!(shown(&ni)[0], "你米糕");
}

// the kind the one pin written is filed under
fn pinned_kind(l: &Learner) -> String {
    let [LearnRecord::Pin { code, on: true, .. }] = &l.heard()[..] else { panic!("{:?}", l.heard()) };
    lossy(&code.kind)
}

/// Letters typed as themselves are the nine keys' still; a glide's are full pinyin's, the cursor moved or not.
#[test]
fn a_word_is_pinned_under_the_keyboard_it_was_typed_on() {
    let l = Learner::new(words());
    let mut s = l.nine_keys(|_| {});
    letter(&mut s, 'm', false);
    assert_eq!(shown(&letter(&mut s, 'i', false))[0], "米");
    s.act(Action::Pin(0));
    assert_eq!(pinned_kind(&l), l.nine_kind());

    let l = Learner::new(words());
    let mut s = l.nine_keys(|_| {});
    s.act(Action::Cursor(0));
    let m = s.act(Action::Letter { letter: 'm' as u16, again: false, glided: true });
    assert!(!m.candidates.is_empty());
    s.act(Action::Pin(0));
    assert_eq!(pinned_kind(&l), "qp");

    let l = Learner::new(words());
    let g14 = NineKeyLetters::g14();
    let mut s = letters_on(&l, g14, &[]);
    s.keys(&lossy(&g14.typings(&u16s("nihao"))[0]));
    s.act(Action::Pin(0));
    assert_eq!(pinned_kind(&l), format!("qk:{}", g14.tag()));
}

#[test]
fn a_key_pressed_again_is_the_letter_it_came_to_and_nothing_else() {
    let standard = NineKeyLetters::standard();
    let mut s = nine();
    let m = press(&mut s, '6', 4, standard);
    assert_eq!(preedit(&m), "m");
    assert!(has(&bar(&m), "m"));
    let page = s.keys("4426");
    assert_eq!((shown(&page)[0].as_str(), preedit(&page)), ("米糕", "mi gao".into()));
    // 2 four times fast is a, as the key's preview showed: not baba
    let a = press(&mut nine(), '2', 4, standard);
    assert_eq!(preedit(&a), "a");
    assert!(!has(&shown(&a), "爸爸"));
    let mut s = nine();
    assert_eq!(shown(&press(&mut s, '9', 2, standard))[0], "x");
    assert_eq!(lossy(&s.act(Action::CommitRaw).commit), "x");
}

/// Read as keys too, a learned 广告 would override the h the key's preview showed.
#[test]
fn four_twice_fast_is_h_even_with_a_word_of_the_keys_learned() {
    let l = Learner::new(lexicon(
        &[("广告", -2.0, "guang gao"), ("哈哈", -2.0, "ha ha"), ("和", -3.0, "he"), ("会", -3.0, "hui")],
        &[],
    ));
    let mut s = l.nine_keys(|_| {});
    s.pick("44", "广告");
    s.act(Action::Reset);
    let h = press(&mut s, '4', 2, NineKeyLetters::standard());
    let all = shown(&h);
    assert_eq!(preedit(&h), "h");
    assert!(has(&all, "和") && has(&all, "会") && !has(&all, "广告") && !has(&all, "哈哈"), "{all:?}");
}

#[test]
fn a_key_then_another_pressed_for_its_letter_are_two_letters() {
    let l = lexicon(&[("是", -2.0, "shi"), ("啥", -3.0, "sha"), ("撕", -1.0, "si"), ("皮", -1.0, "pi")], &[]);
    let mut s = over(l);
    s.key('7');
    let sh = press(&mut s, '4', 2, NineKeyLetters::standard());
    assert_eq!(shown(&sh)[0], "是");
    assert!(has(&shown(&sh), "啥"));
    // not 744 as keys, which is shi typed whole: two letters on the way to shi, sha
    assert_eq!(preedit(&sh), "sh");
    assert_eq!(preedit(&over(l).keys("744")), "shi");
    assert_eq!(preedit(&s.act(Action::Backspace)), preedit(&over(l).key('7')));
}

/// A letter pressed again where the key before is another's or none is the key, any of its letters.
#[test]
fn a_letter_chosen_goes_after_the_last_and_one_with_no_key_of_its_own_before_is_the_key() {
    let mut s = nine();
    s.key('6');
    assert_eq!(preedit(&letter(&mut s, 'h', true)), preedit(&nine().keys("64")));
    s.act(Action::Backspace);
    // chosen from the long press, after the last key though of the same
    let h = preedit(&letter(&mut s, 'h', false));
    assert!(h.ends_with('h') && h == h.to_lowercase(), "{h}");
    letter(&mut s, 'i', false);
    assert_eq!(preedit(&s.act(Action::Backspace)), h);
    let (again, four) = (letter(&mut nine(), 'h', true), nine().key('4'));
    assert_eq!((preedit(&again), bar(&again)), (preedit(&four), bar(&four)));
}

#[test]
fn a_letter_typed_as_itself_shows_in_lower_case() {
    let mut s = nine();
    s.key('8');
    let u = letter(&mut s, 'u', true);
    assert!(!shown(&u).concat().contains(char::is_uppercase) && !preedit(&u).contains(char::is_uppercase));
}

#[test]
fn a_syllable_taken_over_a_letter_pressed_for_gives_it_back() {
    let mut s = nine();
    press(&mut s, '6', 4, NineKeyLetters::standard());
    let page = s.key('4');
    let taken = take(&mut s, &page, "mi");
    assert_eq!((preedit(&taken), bar(&taken).len()), ("mi".into(), 0));
    let back = bar(&s.act(Action::Backspace));
    assert!(back[0] == "mi" && !has(&back, "ni"), "{back:?}");
    // 3 3 fast is E, one char of the input: taking e takes it alone, not the 4 after it
    let mut s = over(lexicon(&[("鹅", -2.0, "e"), ("点", -2.0, "dian"), ("的", -5.0, "de"), ("好", -5.0, "hao")], &[]));
    press(&mut s, '3', 2, NineKeyLetters::standard());
    let page = s.keys("426");
    assert_eq!((shown(&page)[0].as_str(), bar(&page)[0].as_str()), ("鹅好", "e"));
    assert_eq!(preedit(&take(&mut s, &page, "e")), "e'hao");
    assert_eq!(bar(&s.act(Action::Backspace))[0], "e");
}

/// The letters a press again showed win, though a candidate picked on the bar left no key before it.
#[test]
fn a_press_again_after_a_pick_is_the_letter_it_showed() {
    let l = lexicon(&[("不", -2.0, "bu"), ("啊", -4.0, "a"), ("出", -3.0, "chu")], &[]);
    let mut s = over(l);
    letter(&mut s, 'b', true);
    letter(&mut s, 'c', true);
    let page = s.key('8');
    let mut c = over(l);
    letter(&mut c, 'c', false);
    let expected = c.key('8');
    assert_eq!((shown(&page), preedit(&page)), (shown(&expected), preedit(&expected)));
    assert!(!has(&shown(&page), "不"));
}

#[test]
fn a_letter_taken_is_an_initial() {
    let mut s = nine();
    let page = s.keys("64426");
    let m = take(&mut s, &page, "m");
    // 米 its likeliest character, the rest read on
    assert!(preedit(&m).starts_with("m'") && shown(&m)[0].starts_with('米'));
}

// @Uat("T9-120")
#[test]
fn a_z_taken_reads_zh_too_as_a_typed_one_does() {
    let l = || {
        lexicon(
            &[
                ("中国", -3.0, "zhong guo"),
                ("在", -2.0, "zai"),
                ("中", -2.0, "zhong"),
                ("怎", -2.5, "zen"),
                ("国", -2.5, "guo"),
            ],
            &[],
        )
    };
    let mut s = over(l());
    let page = s.keys("9");
    let page = take(&mut s, &page, "z");
    assert_eq!((preedit(&page), shown(&page).contains(&"中".to_string())), ("z".into(), true));
    let page = s.keys("4");
    assert_eq!((preedit(&page), shown(&page)[0].clone()), ("z'g".into(), "中国".into()));
}

#[test]
fn enter_puts_in_the_pinyin_shown_and_not_the_digits() {
    let mut s = nine();
    let raw = |s: &mut Typist| lossy(&s.act(Action::CommitRaw).commit);
    s.keys("64426");
    assert_eq!(raw(&mut s), "nihao");
    s.keys("64426");
    s.act(Action::Syllable { index: 1, of: -1 });
    assert_eq!(raw(&mut s), "migao");
    s.keys("64");
    s.act(Action::Syllable { index: 0, of: -1 });
    s.keys("9999");
    assert_eq!(raw(&mut s), "ni9999");
}

/// 9664 types zong, and z stands for zh: zhong, not its first four letters.
#[test]
fn a_fuzzy_reading_shows_and_commits_its_whole_syllable() {
    let l = Learner::new(lexicon(&[("中", -3.5, "zhong")], &[]));
    let mut s = letters_on(&l, NineKeyLetters::standard(), &[Fuzzy::ZZh]);
    let page = s.keys("9664");
    assert_eq!((shown(&page)[0].as_str(), preedit(&page)), ("中", "zhong".into()));
    assert_eq!(lossy(&s.act(Action::CommitRaw).commit), "zhong");
}

#[test]
fn a_separator_typed_shows_once_and_is_deleted_before_a_syllable_taken_is_given_back() {
    let mut s = nine();
    let read = preedit(&s.keys("64"));
    assert_eq!(preedit(&s.key('1')), format!("{read}'"));
    assert_eq!(preedit(&s.key('1')), format!("{read}'"));
    assert_eq!(preedit(&s.act(Action::Backspace)), read);
    // typed before the syllable is taken: what is typed after goes first, then the syllable
    s.act(Action::Reset);
    s.keys("641");
    s.act(Action::Syllable { index: 0, of: -1 });
    s.keys("426");
    for _ in 0..2 {
        s.act(Action::Backspace);
    }
    assert_eq!(preedit(&s.act(Action::Backspace)), "ni'");
    assert_eq!(preedit(&s.act(Action::Backspace)), "ni");
    let back = s.act(Action::Backspace);
    assert_eq!((preedit(&back), bar(&back)), ("ni".into(), NI_BAR.map(String::from).to_vec()));
    // pressed for after: the syllable's own unseen one shows, the user's from now on
    s.act(Action::Reset);
    s.keys("64");
    assert_eq!(preedit(&s.act(Action::Syllable { index: 0, of: -1 })), "ni");
    assert_eq!(preedit(&s.key('1')), "ni'");
    assert_eq!(preedit(&s.key('1')), "ni'");
    assert_eq!(preedit(&s.act(Action::Backspace)), "ni");
    let back = s.act(Action::Backspace);
    assert_eq!((preedit(&back), bar(&back)), ("ni".into(), NI_BAR.map(String::from).to_vec()));
}

#[test]
fn a_tap_on_a_bar_a_key_replaced_is_dropped() {
    let mut s = nine();
    let old = s.key('6');
    assert_eq!(bar(&old)[0], "o");
    let page = s.key('4');
    assert_ne!(page.syllables_id, old.syllables_id);
    let stale = s.act(Action::Syllable { index: 0, of: old.syllables_id });
    assert_eq!((preedit(&stale), bar(&stale)), ("ni".into(), bar(&page)));
    assert_eq!(preedit(&s.act(Action::Syllable { index: 0, of: page.syllables_id })), "ni");
    assert!(s.act(Action::Syllable { index: 0, of: page.syllables_id }).syllables.is_empty());
    // the same list keeps its id: a forget reads the input again and stales no tap
    let mut s = nine();
    s.keys("64");
    s.first();
    let first = s.keys("64");
    let forgotten = s.act(Action::Forget(0));
    assert_eq!((bar(&forgotten), forgotten.syllables_id), (bar(&first), first.syllables_id));
}

#[test]
fn the_keys_type_the_letters_the_user_put_on_them() {
    let keys = NineKeyLetters::of(&["abc", "def", "gi", "jkli", "mnoh", "pqrs", "tuv", "wxyz"]);
    let l = Learner::new(words());
    let page = letters_on(&l, &keys, &[]).keys("65626");
    assert_eq!(shown(&page)[0], "你好");
    assert!(["m", "n", "h"].iter().all(|y| has(&bar(&page), y)));
    // round to h
    assert_eq!(preedit(&press(&mut letters_on(&l, &keys, &[]), '6', 4, &keys)), "h");
    // a on 2 and on 5: which was pressed is not told, so not 2's letters for it
    let two = NineKeyLetters::of(&["abc", "def", "ghi", "jkla"]);
    assert_eq!(preedit(&letter(&mut letters_on(&l, &two, &[]), 'a', true)), "a");
    let mut s = letters_on(&l, &two, &[]);
    letter(&mut s, 'h', true);
    assert!(!s.key('4').candidates.is_empty());
}

/// The likeliest readings are of words held past the first page: the code goes by the candidate shown first.
#[test]
fn the_code_goes_by_the_candidate_shown_first_and_not_a_coarse_one_held_back() {
    const HELD: [&str; 5] = ["甲", "乙", "丙", "丁", "戊"];
    let held: Vec<(&str, f32, &str)> = HELD.iter().zip(1..).map(|(w, i)| (*w, -0.1 * i as f32, "bi")).collect();
    for (held, after, code, raw) in [
        (&held[..1], ("爱", -6.0, "ai"), "ai", "ai"),
        // no reading of all of it is left
        (&held, ("啊", -2.0, "a"), "a 4", "a4"),
    ] {
        let mut s = Learner::new(lexicon(&[held, &[after]].concat(), &[])).nine_keys(|p| {
            p.coarse = CoarseWords::of(&HELD.map(String::from), |w| p.index.find(&u16s(w)));
        });
        let page = s.keys("24");
        assert_eq!((shown(&page)[0].as_str(), preedit(&page)), (after.0, code.into()));
        assert_eq!(bar(&page)[0], after.2);
        assert_eq!(lossy(&s.act(Action::CommitRaw).commit), raw);
    }
}

// 33644 and 3364482, or f e n g h (u a) each pressed for
fn feng_hua(s: &mut Typist, digits: bool, whole: bool) -> Snapshot {
    if digits {
        return s.keys(if whole { "3364482" } else { "33644" });
    }
    let mut page = None;
    for &(digit, times) in
        &[('3', 3), ('3', 2), ('6', 2), ('4', 1), ('4', 2), ('8', 2), ('2', 1)][..if whole { 7 } else { 5 }]
    {
        page = Some(press(s, digit, times, NineKeyLetters::standard()));
    }
    page.unwrap()
}

#[test]
fn a_word_used_twice_in_full_goes_third_under_a_part_of_it_digits_or_letters_pressed_for() {
    let l = lexicon(
        &[
            ("风格", -1.5, "feng ge"),
            ("风光", -1.6, "feng guang"),
            ("丰厚", -1.7, "feng hou"),
            ("凤凰", -1.8, "feng huang"),
            ("风化", -1.9, "feng hua"),
            ("奉化", -6.0, "feng hua"),
            ("风", -2.0, "feng"),
        ],
        &[],
    );
    for (learnt, asked) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut s = over(l);
        let at = |s: &mut Typist| {
            let page = feng_hua(s, asked, false);
            s.act(Action::Reset);
            shown(&page).iter().position(|t| t == "奉化")
        };
        assert!(at(&mut s).is_none_or(|i| i > 2));
        for _ in 0..2 {
            let page = feng_hua(&mut s, learnt, true);
            s.tap(&page, "奉化");
            s.act(Action::Reset);
        }
        assert_eq!(at(&mut s), Some(2), "learnt by digits {learnt}, asked by digits {asked}");
    }
}

/// Under the part the decoder has more words before it than it reads.
#[test]
fn a_word_the_decoder_leaves_off_a_part_goes_third_there_too() {
    let mut words: Vec<(String, f32, &str)> = Vec::new();
    for (r, reading) in
        ["feng hou", "feng huang", "feng hui", "feng huo", "feng hong", "feng hun"].into_iter().enumerate()
    {
        for i in 0..14 {
            let c = char::from_u32((0x4E00 + r * 20 + i) as u32).unwrap();
            words.push((format!("{c}风"), -1.0 - i as f32 * 0.01, reading));
        }
    }
    let mut all: Vec<(&str, f32, &str)> = words.iter().map(|(w, p, r)| (w.as_str(), *p, *r)).collect();
    all.extend([("奉化", -6.0, "feng hua"), ("风", -2.0, "feng")]);
    let mut s = over(lexicon(&all, &[]));
    assert!(!has(&shown(&s.keys("33644")), "奉化"));
    s.act(Action::Reset);
    for _ in 0..2 {
        s.pick("3364482", "奉化");
        s.act(Action::Reset);
    }
    assert_eq!(shown(&s.keys("33644"))[2], "奉化");
}

fn g14(keys: &str) -> String {
    lossy(&keys.chars().map(|c| NineKeyLetters::g14().key(c as u16)).collect::<Text>())
}

#[test]
fn on_the_14_keys_a_sentence_reads_and_syllables_taken_go_back_last_first() {
    let mut s = letters_on(&Learner::new(words()), NineKeyLetters::g14(), &[]);
    let page = s.keys(&g14("nihao"));
    assert_eq!((shown(&page)[0].as_str(), preedit(&page)), ("你好", "ni hao".into()));
    assert!(bar(&page)[0] == "ni" && has(&bar(&page), "bu"));
    let ni = take(&mut s, &page, "ni");
    assert_eq!(preedit(&ni), "ni'hao");
    assert!(has(&bar(&ni), "gao"));
    let both = take(&mut s, &ni, "hao");
    assert_eq!((shown(&both)[0].as_str(), bar(&both).len()), ("你好", 0));
    let back = bar(&s.act(Action::Backspace));
    assert!(has(&back, "hao") && !has(&back, "ni"), "{back:?}");
    assert_eq!(bar(&s.act(Action::Backspace)), bar(&page));
}

#[test]
fn on_the_14_keys_the_apostrophe_separates_and_one_is_no_key() {
    let mut s = letters_on(&Learner::new(words()), NineKeyLetters::g14(), &[]);
    let page = s.keys(&format!("{}'{}", g14("ni"), g14("hao")));
    assert_eq!(preedit(&page), "ni'hao");
    assert!(!s.s.reads('1' as u16));
    assert_eq!(lossy(&s.act(Action::CommitRaw).commit), "nihao");
}

/// Never its code, a character no app can draw.
#[test]
fn a_key_that_reads_nothing_shows_and_commits_as_its_first_letter() {
    let l = Learner::new(words());
    let mut s = letters_on(&l, NineKeyLetters::g14(), &[]);
    let page = s.keys(&g14("u"));
    assert_eq!(preedit(&page), "u");
    let code = |t: &str| t.encode_utf16().any(|c| NineKeyLetters::g14().is_code(c));
    assert!(!shown(&page).iter().any(|t| code(t)), "{:?}", shown(&page));
    assert_eq!(lossy(&s.act(Action::CommitRaw).commit), "u");
    s.keys(&g14("ub"));
    assert_eq!(lossy(&s.act(Action::CommitRaw).commit), "un");
}

/// jing taken reads jin's 金 as well.
#[test]
fn a_syllable_taken_reads_its_fuzzy_partner_too_and_the_word_is_learned_as_read() {
    let l = Learner::new(lexicon(
        &[("金", -2.5, "jin"), ("经", -3.0, "jing"), ("鱼", -3.0, "yu"), ("金鱼", -4.0, "jin yu")],
        &[],
    ));
    let jing = |fuzzy: &[Fuzzy]| {
        let mut s = letters_on(&l, NineKeyLetters::standard(), fuzzy);
        let page = s.keys("5464");
        let taken = shown(&take(&mut s, &page, "jing"));
        (s, taken)
    };
    assert!(!has(&jing(&[]).1, "金"));
    let (mut s, taken) = jing(&[Fuzzy::InIng]);
    assert!(has(&taken, "金") && has(&taken, "经"));
    assert_eq!(shown(&s.keys("98"))[0], "金鱼");
    s.first();
    let row = l.rows().into_iter().find(|r| r.contains("|金鱼(")).unwrap();
    assert!(row.starts_with(&l.nine_kind()) && row.contains("金鱼(jin yu)"), "{row}");
}

// a key's code as the app sends it
fn send(k: &mut Keyboard, s: &mut Typist, c: i32) -> Snapshot {
    event(k, s, to::CHAR, c)
}

#[test]
fn the_keyboard_sends_letters_and_syllables_as_codes_of_their_own() {
    let (mut k, mut s) = (Keyboard::new(true), nine());
    send(&mut k, &mut s, '6' as i32);
    let n = send(&mut k, &mut s, keyboard::letter_key('n' as u16, true));
    assert!(n.handled && has(&bar(&n), "n"));
    assert_eq!(preedit(&n), "n");
    let (mut k, mut s) = (Keyboard::new(true), nine());
    let mut page = None;
    for c in "64426".chars() {
        page = Some(send(&mut k, &mut s, c as i32));
    }
    let code = keyboard::syllable_key(1, page.unwrap().syllables_id);
    assert_eq!(shown(&send(&mut k, &mut s, i32::from(code)))[0], "米糕");
    // 0 is the space
    assert_eq!(lossy(&send(&mut k, &mut s, '0' as i32).commit), "米糕");
    // the letter keys have neither
    let l = Learner::new(words());
    let (mut k, mut s) =
        (Keyboard::new(false), l.letters(|p| p.segmenter = Keys::Plain(Box::new(PinyinSegmenter::new()))));
    assert!(!send(&mut k, &mut s, keyboard::letter_key('m' as u16, false)).handled);
    assert!(!send(&mut k, &mut s, i32::from(keyboard::syllable_key(0, 0))).handled);
}

#[test]
fn one_separates_while_typing_and_is_the_apps_otherwise() {
    let (mut k, mut s) = (Keyboard::new(true), nine());
    assert!(!send(&mut k, &mut s, '1' as i32).handled);
    let mut page = None;
    for c in "641426".chars() {
        page = Some(send(&mut k, &mut s, c as i32));
        assert!(page.as_ref().unwrap().handled, "{c}");
    }
    assert_eq!(preedit(&page.unwrap()), "ni'hao");
}

/// 重输 with nothing typed is the nine keys' own key, and Escape elsewhere the app's.
#[test]
fn starting_over_with_nothing_typed_is_not_the_apps() {
    assert!(event(&mut Keyboard::new(true), &mut nine(), to::ESCAPE, 0).handled);
    let mut letters = Learner::new(words()).letters(|_| {});
    assert!(!event(&mut Keyboard::new(false), &mut letters, to::ESCAPE, 0).handled);
}

/// The keyboard counts presses unaware of a tap on the preedit: n is the key 6 again, not the letter the first came to.
#[test]
fn a_press_after_the_cursor_moved_is_a_press_of_its_own() {
    let mut s = nine();
    s.keys("64");
    s.act(Action::Cursor(1));
    let page = letter(&mut s, 'n', true);
    let mut typed = nine();
    let expected = typed.keys("664");
    assert_eq!((preedit(&page), shown(&page)), (preedit(&expected), shown(&expected)));
}

#[test]
fn a_syllable_taken_leaves_the_cursor_after_it() {
    let mut s = nine();
    let page = s.keys("64426");
    s.act(Action::Cursor(2));
    take(&mut s, &page, "ni");
    let page = s.key('6');
    let mut typed = nine();
    let all = typed.keys("646426");
    let expected = take(&mut typed, &all, "ni");
    assert_eq!(preedit(&page), preedit(&expected));
}
