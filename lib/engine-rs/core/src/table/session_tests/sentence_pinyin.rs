// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 整句连打 where pinyin is typed among the codes (五笔拼音).

use super::sentence::{TABLE, first, hold, listed, pick, row};
use super::*;
use crate::pinyin::NineKeyLetters;

const SPELT: [&str; 15] = [
    "@a 阿",
    "@guo 国",
    "@guo 过",
    "@ni 你",
    "@ni 尼",
    "@nihao 你好",
    "@nihaoma 你好吗",
    "@wo 我",
    "@women 我们",
    "@zai 在",
    "@zai 再",
    "@zaijian 再见",
    "@zhong 中",
    "@zhong 重",
    "@zhongguo 中国",
];
const NINE: [&str; 8] = ["abc", "def", "ghi", "jkl", "mno", "pqrs", "tuv", "wxyz"];

fn table() -> Dictionary {
    let meta = format!("header.键码=abcdefghijklmnopqrstuvwxy\nheader.码长=4\nheader.拼音=@\n{RULES}");
    made(&meta, &[&TABLE[..], &SPELT[..]].concat())
}

fn nine() -> NineKeyLetters {
    let mut letters = NineKeyLetters::custom(&NINE);
    letters.separator = Some(u16::from(b'1'));
    letters
}

fn on(options: TableOptions, letters: &Option<NineKeyLetters>) -> TableOptions {
    let grouping = |l: &NineKeyLetters| Arc::new(Grouping { letters: l.clone(), by_place: false, picked_char: None });
    TableOptions { grouping: letters.as_ref().map(grouping), ..options }
}

fn typing(typist: &Typist, letters: &Option<NineKeyLetters>) -> Typing {
    typist.session(&table(), on(TableOptions::wubi_pinyin().in_sentences(), letters))
}

fn press(t: &mut Typing, letters: &Option<NineKeyLetters>, keys: &str) -> Snapshot {
    let key = |c: u16| Action::key(letters.as_ref().map_or(c, |l| if c == CUT { c } else { l.key(c) }));
    u16s(keys).into_iter().map(|c| t.act(key(c))).last().expect("keys")
}

// @Uat("TBL-467")
#[test]
fn codes_and_pinyin_typed_on_end_are_one_sentence() {
    for letters in [None, Some(nine())] {
        let typist = Typist::new();
        let mut t = typing(&typist, &letters);
        let s = press(&mut t, &letters, "wqvbzhongguogkih");
        let shown = (lossy(&s.commit), row(&s), first(&mut t));
        assert_eq!(shown, (String::new(), "wqvb zhongguo gkih".into(), "你好中国事".into()));
        assert_eq!((lossy(&t.act(Action::Select(0)).commit), t.preedit.is_empty()), ("你好中国事".into(), true));
    }
}

// @Uat("TBL-467")
#[test]
fn one_code_or_pinyin_going_on_lists_what_it_lists_with_the_option_off() {
    let off = TableOptions { auto_select: false, top_on_next: false, ..TableOptions::wubi_pinyin() };
    let typist = Typist::new();
    for letters in [None, Some(nine())] {
        let mut on_ = typing(&typist, &letters);
        let mut off = typist.session(&table(), on(off.clone(), &letters));
        let mut codes: Vec<&str> = TABLE.iter().map(|e| e.split_once(' ').unwrap().0).collect();
        codes.extend(SPELT.iter().map(|e| &e.split_once(' ').unwrap().0[1..]));
        codes.extend(["nihaom", "zhongg"]);
        // on the nine keys z is a letter among others, 1 the wildcard
        codes.extend(["gzih", "wz", "z"].iter().filter(|_| letters.is_none()));
        for code in codes {
            on_.act(Action::Reset);
            off.act(Action::Reset);
            for at in 0..code.len() {
                let key = &code[at..=at];
                assert_eq!(press(&mut on_, &letters, key), press(&mut off, &letters, key), "{code}");
                assert_eq!(listed(&mut on_), listed(&mut off), "{code}");
            }
        }
    }
}

// @Uat("TBL-467")
#[test]
fn a_part_lists_its_words_by_the_code_and_by_pinyin() {
    let typist = Typist::new();
    let mut t = typing(&typist, &None);
    t.keys("gkih'a");
    let s = hold(&mut t, 1);
    assert_eq!((s.syllable_listed, &listed(&mut t)[..2]), (1, &["工".to_string(), "阿".to_string()][..]));
    let s = pick(&mut t, "阿");
    assert_eq!((row(&s).as_str(), first(&mut t).as_str()), ("gkih'阿", "事阿"));
}

// @Uat("TBL-467")
#[test]
fn pinyin_not_done_at_the_end_is_a_part_of_its_own() {
    for letters in [None, Some(nine())] {
        let typist = Typist::new();
        let mut t = typing(&typist, &letters);
        // z is no code of any key
        let ends = if letters.is_none() { vec!["z", "zh", "zho", "zhon"] } else { vec!["zho", "zhon"] };
        for end in ends {
            t.act(Action::Reset);
            let s = press(&mut t, &letters, &format!("wqvb{end}"));
            let whole = listed(&mut t).into_iter().find(|l| l.starts_with("你好") && l.chars().count() > 2);
            assert!(whole.is_some(), "{end}: {:?}", listed(&mut t));
            if letters.is_none() {
                assert_eq!((row(&s), Some(first(&mut t))), (format!("wqvb {end}"), whole), "{end}");
            }
        }
    }
    let typist = Typist::new();
    let mut t = typing(&typist, &None);
    let s = t.keys("wqvbzhon");
    assert_eq!((lossy(&s.hints[0]).as_str(), lossy(&t.keys(",").commit).as_str()), ("g", "你好中"));
}

// @Uat("TBL-467")
#[test]
fn a_z_pinyin_starts_with_is_a_letter_and_no_wildcard_past_one_code() {
    let typist = Typist::new();
    let mut t = typing(&typist, &None);
    let s = t.keys("wqzai");
    assert_eq!((row(&s).as_str(), first(&mut t).as_str()), ("wq zai", "你在"));
    // where no pinyin starts with it the code is the word it showed
    t.act(Action::Reset);
    assert_eq!(row(&t.keys("gzihg")), "事 g");
    assert_eq!(row(&t.act(Action::Backspace)), "gzih");
    t.act(Action::Reset);
    assert_eq!(row(&t.keys("zai'wq")), "zai'wq");
    // the nine keys' 1 is no letter
    let letters = Some(nine());
    let mut t = typing(&typist, &letters);
    let s = press(&mut t, &letters, "wqvbgkih");
    let one = t.act(Action::key(u16::from(b'1')));
    assert_eq!((one.handled, one.preedit), (true, s.preedit));
}

// @Uat("TBL-468")
#[test]
fn a_word_picked_in_pinyin_is_learned_under_its_keys_and_read_by_them() {
    for letters in [None, Some(nine())] {
        let typist = Typist::new();
        let mut t = typing(&typist, &letters);
        let alone = |t: &mut Typing| {
            press(t, &letters, "zai");
            let f = first(t);
            t.act(Action::Reset);
            f
        };
        assert_ne!(alone(&mut t), "再");
        for _ in 0..2 {
            press(&mut t, &letters, "gkih'zai");
            hold(&mut t, 1);
            pick(&mut t, "再");
            assert_eq!(lossy(&t.act(Action::Select(0)).commit), "事再");
            t.act(Action::Reset);
        }
        press(&mut t, &letters, "gkihzai");
        assert_eq!(first(&mut t), "事再");
        t.act(Action::Reset);
        press(&mut t, &letters, "gkih");
        t.act(Action::Select(0));
        assert_eq!(alone(&mut t), "再");
    }
}

#[test]
fn whatever_is_typed_no_key_is_lost() {
    let mut random = crate::util::JavaRandom::new(81);
    let mut below = move |n: usize| (random.next_double() * n as f64) as usize;
    for letters in [None, Some(nine())] {
        let typist = Typist::new();
        let mut t = typing(&typist, &letters);
        let mut pressed = Vec::new();
        let mut s = t.act(Action::Reset);
        for step in 0..12_000 {
            if step % 60 == 0 || s.preedit.is_empty() {
                t.act(Action::Reset);
                pressed.clear();
            }
            let c = u16s("wqvbgkihatrzaionhgu")[below(19)];
            let action = match below(20) {
                0..=12 => Action::key(letters.as_ref().map_or(c, |l| l.key(c))),
                13 => Action::key(CUT),
                14 => Action::Step(below(5) as i32 - 2),
                15 if !s.preedit_syllables.is_empty() => {
                    Action::Tap(s.preedit_syllables[below(s.preedit_syllables.len())].0)
                }
                16 if s.total > 0 => Action::Pick(below(s.total.min(5) as usize) as i32),
                17 if !s.syllables.is_empty() => {
                    Action::Syllable { index: below(s.syllables.len()) as i32, of: s.syllables_id }
                }
                18 => Action::key(u16::from(b'1')),
                _ => Action::Backspace,
            };
            if letters.is_none() && action == Action::key(u16::from(b'1')) {
                continue;
            }
            let held = t.session.keys_held();
            // a whole code no word reads, a wildcard in it, gives way to the next key
            let dead = held == 4 && s.total == 0;
            pressed.push(action.clone());
            s = t.act(action.clone());
            let now = t.session.keys_held();
            let types = matches!(action, Action::Key { char, .. } if char != CUT && char != u16::from(b'1'));
            let put = !s.commit.is_empty();
            // a key no code of this small table starts
            let none = held == 0 && now == 0;
            assert!(!types || put || dead || none || now == held + 1 || held == 64, "{held} to {now}: {pressed:?}");
            assert!(types || now <= held + 1, "{pressed:?}");
            let places = &s.preedit_syllables;
            assert!(places.iter().all(|&(a, b)| 0 <= a && a <= b && (b as usize) < s.preedit.len()), "{pressed:?}");
            assert!(s.syllable_listed < places.len() as i32 && s.cursor <= s.preedit.len() as i32, "{pressed:?}");
        }
    }
}

#[test]
fn what_is_put_in_twice_whole_codes_and_pinyin_mixed_is_the_users_word() {
    let typist = Typist::new();
    let mut parts = typist.parts(&table(), TableOptions::wubi_pinyin().in_sentences());
    parts.language.as_mut().unwrap().pinyin = Box::new(|_| Some(u16s("shi zai")));
    let mut t = typist.with(&table(), parts);
    for time in 1..=2 {
        t.keys("gkih'zai");
        hold(&mut t, 1);
        pick(&mut t, "再");
        assert_eq!(lossy(&t.act(Action::Select(0)).commit), "事再");
        t.act(Action::Reset);
        assert_eq!(typist.habits.mine_order(&u16s("事再")) >= 0, time == 2, "{time}");
    }
    // no word is cut out of characters put in one after another
    for keys in ["gkih", "wqvb"] {
        t.keys(keys);
        t.act(Action::Select(0));
        t.act(Action::Reset);
    }
    assert!(typist.habits.mine_order(&u16s("事你好")) < 0);
}
