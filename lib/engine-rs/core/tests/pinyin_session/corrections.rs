// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A key pressed twice, left out or swapped with the next: read, shown, picked, offered and learned as meant, on every
//! keyboard and with no word of where a key was touched.

use crate::typist::{Learner, Lexicon, Typist, bar, lexicon, shown};
use youmo_engine::pinyin::{
    Corrections, GroupedShuangpinSegmenter, NineKeyLetters, PinyinSegmenter, ShuangpinScheme, ShuangpinSegmenter,
    T9Segmenter, ZhuyinKeys,
};
use youmo_engine::session::{Action, Keys, Snapshot};
use youmo_engine::text::{lossy, u16s};

const ALL: Corrections = Corrections { twice: true, missed: true, swapped: true };

/// A keyboard: each key as sent, and its reading.
type Sent = Box<dyn Fn(char) -> u16>;
type OnBoard = (&'static str, Sent, fn() -> Keys<'static>);

fn own() -> &'static NineKeyLetters {
    const GROUPS: [&str; 17] =
        ["q", "we", "rt", "y", "u", "io", "p", "a", "sd", "fg", "hjk", "l", "z", "xc", "v", "bn", "m"];
    static OWN: std::sync::OnceLock<NineKeyLetters> = std::sync::OnceLock::new();
    OWN.get_or_init(|| NineKeyLetters::custom(&GROUPS))
}

fn sent(letters: &'static NineKeyLetters) -> Sent {
    Box::new(|c| letters.key(c as u16))
}

fn xiaohe() -> &'static ShuangpinScheme {
    ShuangpinScheme::named("XIAOHE").unwrap()
}

/// 小鹤 on the letter keys, the 18, 14 and nine keys and a layout's own 17, and 乱序17.
fn shuangpin() -> Vec<OnBoard> {
    fn on(letters: &'static NineKeyLetters) -> Keys<'static> {
        Keys::Keyed(Box::new(GroupedShuangpinSegmenter::new(xiaohe(), letters, &[], true).with_corrections(ALL)))
    }
    fn plain() -> Keys<'static> {
        Keys::Plain(Box::new(ShuangpinSegmenter::new(xiaohe(), &[], true, true).with_corrections(ALL)))
    }
    fn luan17() -> Keys<'static> {
        let scheme = ShuangpinScheme::named("LUAN17").unwrap();
        Keys::Pinned(Box::new(ShuangpinSegmenter::new(scheme, &[], true, true).with_corrections(ALL)))
    }
    vec![
        ("双拼26", Box::new(|c| c as u16), plain),
        ("双拼18", sent(NineKeyLetters::g18()), || on(NineKeyLetters::g18())),
        ("双拼14", sent(NineKeyLetters::g14()), || on(NineKeyLetters::g14())),
        ("双拼九键", sent(NineKeyLetters::nine_sp()), || on(NineKeyLetters::nine_sp())),
        ("双拼17", sent(own()), || on(own())),
        ("乱序17", Box::new(luan17_key), luan17),
    ]
}

// 小鹤's key for each of nihcma as 乱序17's
fn luan17_key(c: char) -> u16 {
    let scheme = ShuangpinScheme::named("LUAN17").unwrap();
    let of = |s: &str| scheme.encode(youmo_engine::pinyin::syllables().id(s)).unwrap();
    let keys = of("ni") + &of("hao") + &of("ma");
    keys.as_bytes()["nihcma".find(c).unwrap()] as u16
}

fn t9(letters: &'static NineKeyLetters) -> Keys<'static> {
    Keys::Keyed(Box::new(T9Segmenter::new(&[], false, letters, false).with_corrections(ALL).with_initials_alone(false)))
}

/// 全拼 on the same.
fn full() -> Vec<OnBoard> {
    let plain = || {
        Keys::Plain(Box::new(PinyinSegmenter::with(&[], false, false).with_corrections(ALL).with_initials_alone(false)))
    };
    vec![
        (FULL26, Box::new(|c| c as u16), plain),
        ("全拼18", sent(NineKeyLetters::g18()), || t9(NineKeyLetters::g18())),
        ("全拼14", sent(NineKeyLetters::g14()), || t9(NineKeyLetters::g14())),
        ("全拼九键", sent(NineKeyLetters::standard()), || t9(NineKeyLetters::standard())),
        ("全拼17", sent(own()), || t9(own())),
    ]
}

fn zhuyin() -> Vec<OnBoard> {
    let on_nine = |c: char| {
        let holds = |&k: &u16| ZhuyinKeys::nine().letters(k).contains(&(c as u16));
        (0..11).map(ZhuyinKeys::group_code).find(holds).expect("a symbol")
    };
    vec![
        ("注音九键", Box::new(on_nine), || t9(ZhuyinKeys::nine())),
        ("大千", Box::new(|c| ZhuyinKeys::symbol_code(c as u16).unwrap()), || t9(ZhuyinKeys::dachen())),
    ]
}

fn greetings() -> Lexicon {
    let words =
        [("你", -2.5, "ni"), ("你好", -2.0, "ni hao"), ("好", -2.5, "hao"), ("吗", -2.0, "ma"), ("像", -2.0, "xiang")];
    lexicon(&words, &[("你好", "吗", -0.3), ("你", "好", -0.5)])
}

const FULL26: &str = "全拼26";

fn typist(l: &Learner, name: &str, keys: Keys<'static>, keys_shown: bool) -> Typist {
    l.letters(|p| {
        p.spell = name != FULL26;
        p.segmenter = keys;
        p.keys_shown = keys_shown;
    })
}

fn type_on(s: &mut Typist, sent: &Sent, keys: &str) -> Snapshot {
    keys.chars().map(|c| s.act(Action::key(sent(c)))).last().expect("a key")
}

// the keys every row of every commit is filed under
fn filed(l: &Learner) -> Vec<String> {
    l.commits().iter().flat_map(|c| c.rows.iter().map(|r| lossy(&r.code.keys))).collect()
}

// typed and as meant, over two syllables the last ones
const FULL: [(&str, &str); 7] = [
    ("nnihaoma", "nihaoma"),
    ("nihhaoma", "nihaoma"),
    ("nihaooma", "nihaoma"),
    ("nihoma", "nihaoma"),
    ("inhaoma", "nihaoma"),
    ("nihoama", "nihaoma"),
    ("nhiaoma", "nihaoma"),
];
const SHUANGPIN: [(&str, &str); 8] = [
    ("nnihcma", "nihcma"),
    ("nihccma", "nihcma"),
    ("nihma", "nihcma"),
    ("nicma", "nihcma"),
    ("ihcma", "nihcma"),
    ("inhcma", "nihcma"),
    ("nichma", "nihcma"),
    ("nhicma", "nihcma"),
];
const ZHUYIN: [(&str, &str); 5] = [
    ("ㄋㄋㄧㄏㄠㄇㄚ", "ㄋㄧㄏㄠㄇㄚ"),
    ("ㄋㄧㄏㄠㄠㄇㄚ", "ㄋㄧㄏㄠㄇㄚ"),
    ("ㄋㄧㄠㄏㄇㄚ", "ㄋㄧㄏㄠㄇㄚ"),
    ("ㄋㄏㄧㄠㄇㄚ", "ㄋㄧㄏㄠㄇㄚ"),
    ("ㄒㄤㄇㄚ", "ㄒㄧㄤㄇㄚ"),
];

// whether the keys swapped are of two syllables
fn crosses(typed: &str) -> bool {
    typed.starts_with("nhi") || typed.starts_with("ㄋㄏ")
}

fn all() -> Vec<(OnBoard, &'static [(&'static str, &'static str)])> {
    let on = |boards: Vec<OnBoard>, rows: &'static [(&str, &str)]| boards.into_iter().map(move |b| (b, rows));
    on(full(), &FULL).chain(on(shuangpin(), &SHUANGPIN)).chain(on(zhuyin(), &ZHUYIN)).collect()
}

// @Uat("SP-127")
#[test]
fn keys_pressed_twice_left_out_and_swapped_show_and_are_learned_as_meant() {
    for ((name, sent, keys), rows) in all() {
        for (typed, meant) in rows {
            let read = |typed: &str| {
                let l = Learner::new(greetings());
                let mut s = typist(&l, name, keys(), false);
                let page = type_on(&mut s, &sent, typed);
                let first = shown(&page)[0].clone();
                s.take(&first);
                (first, page, filed(&l))
            };
            let ((first, page, learned), (as_meant, right, filed)) = (read(typed), read(meant));
            assert_eq!((&first, lossy(&page.preedit)), (&as_meant, lossy(&right.preedit)), "{name} {typed}");
            assert_eq!(learned, filed, "{name} {typed}");
            // over the syllable between two both
            let as_sent = |keys: &str| keys.chars().map(&sent).collect::<Vec<_>>();
            let marks = match crosses(typed) {
                _ if as_sent(typed) == as_sent(meant) => 0,
                true => 2,
                false => 1,
            };
            assert_eq!((page.preedit_marks.len(), right.preedit_marks.len()), (marks, 0), "{name} {typed}");
        }
    }
}

// @Uat("SP-127")
#[test]
fn a_word_picked_first_takes_all_the_keys_it_is_shown_for() {
    for ((name, sent, keys), rows) in all() {
        for (typed, meant) in rows.iter().filter(|(_, m)| !m.starts_with('ㄒ')) {
            // the first of two with keys swapped between them is listed only where its own keys read it
            for word in ["你", "你好"].into_iter().filter(|w| *w == "你好" || !crosses(typed)) {
                let picked = |typed: &str| {
                    let l = Learner::new(greetings());
                    let mut s = typist(&l, name, keys(), false);
                    type_on(&mut s, &sent, typed);
                    let rest = s.take(word);
                    let first = shown(&rest)[0].clone();
                    s.take(&first);
                    (lossy(&rest.preedit), first, filed(&l))
                };
                assert_eq!(picked(typed), picked(meant), "{name} {typed} {word}");
            }
        }
    }
}

// @Uat("SP-127")
#[test]
fn a_character_picked_whose_last_key_is_after_the_next_ones_first_leaves_the_next_whole() {
    let l = Learner::new(greetings());
    let keys = || Keys::Plain(Box::new(PinyinSegmenter::with(&[], false, false).with_corrections(ALL)));
    let mut s = typist(&l, FULL26, keys(), false);
    assert_eq!(lossy(&s.keys("nhiaoma").preedit), "ni hao ma");
    let rest = s.take("你");
    assert_eq!((lossy(&rest.preedit), shown(&rest)[0].as_str()), ("你hao ma".into(), "好吗"));
    s.take("好吗");
    assert_eq!(filed(&l)[..2], ["ni", "haoma"]);
}

// @Uat("SP-127")
#[test]
fn the_syllable_bar_offers_the_syllables_shown_over_all_their_keys() {
    for ((name, sent, keys), rows) in all().into_iter().filter(|((name, ..), _)| !name.ends_with("26")) {
        for (typed, meant) in rows {
            let l = Learner::new(greetings());
            let mut s = typist(&l, name, keys(), false);
            let was = type_on(&mut s, &sent, typed);
            let pressed = s.s.keys_pressed();
            let n = if meant.starts_with('ㄒ') { 2 } else { 3 };
            assert!(!bar(&was).is_empty(), "{name} {typed}");
            let first = shown(&was)[0].clone();
            let mut page = was.clone();
            for left in (0..n).rev() {
                page = s.act(Action::Syllable { index: 0, of: Action::ANY });
                assert_eq!((shown(&page).first(), bar(&page).is_empty()), (Some(&first), left == 0), "{name} {typed}");
            }
            assert!(page.preedit_marks.is_empty(), "{name} {typed}");
            // given back with its keys as they were pressed
            for _ in 0..n {
                page = s.act(Action::Backspace);
            }
            assert_eq!((lossy(&page.preedit), bar(&page)), (lossy(&was.preedit), bar(&was)), "{name} {typed}");
            assert_eq!(s.s.keys_pressed(), pressed, "{name} {typed}");
        }
    }
}

// @Uat("SP-127")
#[test]
fn a_syllable_tapped_is_changed_alone_over_keys_swapped_with_the_next() {
    let words = [
        ("你", -2.5, "ni"),
        ("你好", -2.0, "ni hao"),
        ("好", -2.5, "hao"),
        ("号", -3.0, "hao"),
        ("泥", -3.0, "ni"),
        ("吗", -2.0, "ma"),
    ];
    let shuangpin = shuangpin().into_iter().map(|b| (b, ["nhicma", "nihma", "nihccma"]));
    for ((name, sent, keys), rows) in
        full().into_iter().map(|b| (b, ["nhiaoma", "nihoma", "nihaooma"])).chain(shuangpin)
    {
        for typed in rows {
            for (at, other, want) in [(0, "泥", "泥好吗"), (3, "号", "你号吗")] {
                let l = Learner::new(lexicon(&words, &[]));
                let mut s = typist(&l, name, keys(), false);
                let was = type_on(&mut s, &sent, typed);
                assert_eq!(lossy(&was.preedit), "ni hao ma", "{name} {typed}");
                let listed = s.act(Action::Tap(at));
                assert!(shown(&listed).contains(&other.to_string()), "{name} {typed} {other}: {:?}", shown(&listed));
                let i = shown(&listed).iter().position(|t| t == other).unwrap();
                assert_eq!(shown(&s.act(Action::Pick(i as i32)))[0], want, "{name} {typed}");
                let back = s.act(Action::Backspace);
                assert_eq!((&shown(&back)[0], &back.preedit), (&shown(&was)[0], &was.preedit), "{name} {typed}");
                assert_eq!(s.s.keys_pressed(), typed.chars().map(&sent).collect::<Vec<_>>(), "{name} {typed}");
                // let go, as it was
                s.act(Action::Tap(at));
                s.act(Action::Cursor(was.preedit.len() as i32));
                assert_eq!(s.s.keys_pressed(), typed.chars().map(&sent).collect::<Vec<_>>(), "{name} {typed}");
            }
        }
    }
}

// the code line with the cursor drawn in
fn drawn(s: &Snapshot) -> String {
    let (a, b) = s.preedit.split_at(s.cursor as usize);
    lossy(a) + "|" + &lossy(b)
}

// every place Left stops at from the end
fn stops(s: &mut Typist) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    loop {
        let now = drawn(&s.act(Action::Step(-1)));
        if out.last() == Some(&now) {
            return out;
        }
        out.push(now);
    }
}

// @Uat("SP-127")
#[test]
fn the_cursor_in_a_shuangpin_syllable_is_where_a_key_can_go_in() {
    let (name, sent, keys) = shuangpin().remove(0);
    for (typed, spelt, as_keys) in [
        ("hccma", vec!["hao| ma", "h|ao ma", "|hao ma"], vec!["hc| ma", "h|c ma", "|hc ma"]),
        ("hhcma", vec!["hao| ma", "h|ao ma", "|hao ma"], vec!["hc| ma", "h|c ma", "|hc ma"]),
        // the key left out goes in after the one typed
        ("nihma", vec!["ni h|ao ma", "ni| hao ma"], vec!["ni h|c ma", "ni| hc ma"]),
        ("nicma", vec!["ni hao| ma", "ni| hao ma"], vec!["ni hc| ma", "ni| hc ma"]),
        ("chma", vec!["hao| ma", "|hao ma"], vec!["hc| ma", "|hc ma"]),
        ("nhic", vec!["ni| hao", "|ni hao"], vec!["ni| hc", "|ni hc"]),
    ] {
        for (keys_shown, want) in [(false, spelt), (true, as_keys)] {
            let l = Learner::new(greetings());
            let mut s = typist(&l, name, keys(), keys_shown);
            type_on(&mut s, &sent, typed);
            let stops: Vec<String> = stops(&mut s).into_iter().filter(|p| !p.contains("m|")).collect();
            assert!(stops.windows(want.len()).any(|w| w == want), "{typed}: {stops:?}");
        }
    }
}

// @Uat("SP-127")
#[test]
fn keys_go_in_and_out_at_the_cursor_as_they_were_pressed() {
    let (name, sent, keys) = shuangpin().remove(0);
    for (typed, lefts, action, want) in [
        ("hcc", 1, Action::Backspace, "cc"),
        ("hhc", 1, Action::Backspace, "hc"),
        ("hcc", 1, Action::key(u16::from(b'm')), "hmcc"),
        ("hhc", 1, Action::key(u16::from(b'm')), "hhmc"),
        // 你好吗's c put in where it was left out
        ("nihma", 2, Action::key(u16::from(b'c')), "nihcma"),
        // the key pressed last
        ("nhic", 0, Action::Backspace, "nhi"),
    ] {
        let l = Learner::new(greetings());
        let mut s = typist(&l, name, keys(), false);
        type_on(&mut s, &sent, typed);
        for _ in 0..lefts {
            s.act(Action::Step(-1));
        }
        s.act(action);
        assert_eq!(lossy(&s.act(Action::CommitRaw).commit), want, "{typed}");
    }
}

// @Uat("SP-127")
#[test]
fn letters_glided_or_chosen_are_read_as_they_are() {
    let l = Learner::new(greetings());
    let glided = |c: char| Action::Key { char: c as u16, glided: true, at: f32::NAN, touch: None, caps_lock: false };
    let (name, _, keys) = full().remove(0);
    let mut s = typist(&l, name, keys(), false);
    let page = "nnihao".chars().map(|c| s.act(glided(c))).last().unwrap();
    assert_ne!(lossy(&page.preedit), "ni hao");
    s.act(Action::Reset);
    assert_eq!(lossy(&s.keys("nnihao").preedit), "ni hao");
    assert_eq!(s.s.keys_pressed(), u16s("nnihao"));
}
