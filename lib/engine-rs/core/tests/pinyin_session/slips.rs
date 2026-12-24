// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A slipped key: the word is learned under the keys meant, and the keys as typed are not raised; the 14 keys read
//! where each was tapped.

use crate::touch::Board;
use crate::typist::{Learner, Lexicon, Typist, bar, lexicon, shown};
use youmo_engine::learn::{Code, LearnRecord};
use youmo_engine::pinyin::{
    Fuzzy, GroupedShuangpinSegmenter, NineKeyLetters, PinyinSegmenter, ShuangpinScheme, ShuangpinSegmenter, SlipCost,
    T9Segmenter, Touch, ZhuyinKeys,
};
use youmo_engine::session::{Action, Keys, Offer, Session, Snapshot};
use youmo_engine::text::{Text, lossy, u16s};

fn words() -> Lexicon {
    lexicon(
        &[
            ("你好", -3.0, "ni hao"),
            ("他", -2.5, "ta"),
            ("呀", -3.0, "ya"),
            ("吗", -2.5, "ma"),
            ("们", -3.0, "men"),
            ("本", -3.5, "ben"),
            ("我", -2.0, "wo"),
        ],
        &[],
    )
}

fn typing(l: &Learner, keys: Keys<'static>) -> Typist {
    l.letters(|p| p.segmenter = keys)
}

fn plain(cost: Option<SlipCost>) -> Keys<'static> {
    let keys = PinyinSegmenter::with(&[], true, true);
    Keys::Plain(Box::new(if let Some(c) = cost { keys.with_slip_cost(c) } else { keys }))
}

// read over -4, as 双拼's grouped keys do; full pinyin's own floor reads no slip that spells too
fn loose() -> Keys<'static> {
    plain(Some(SlipCost::default()))
}

fn xiaohe() -> &'static ShuangpinScheme {
    ShuangpinScheme::named("XIAOHE").unwrap()
}

fn slipping_xiaohe() -> Keys<'static> {
    Keys::Plain(Box::new(ShuangpinSegmenter::new(xiaohe(), &[], true, true).with_neighbours(true)))
}

// tama with the t tapped toward y
const TOWARD_Y: (usize, f32, f32) = (0, 0.35, 0.0);

fn tama(s: &mut Typist) -> Vec<String> {
    shown(&Board::letters().type_slipped(s, &u16s("tama"), TOWARD_Y))
}

// the keys every row of every commit is filed under
fn filed(l: &Learner) -> Vec<String> {
    l.commits().iter().flat_map(|c| c.rows.iter().map(|r| lossy(&r.code.keys))).collect()
}

#[test]
fn a_word_read_through_a_slip_is_learned_under_the_key_meant() {
    let l = Learner::new(words());
    let mut s = typing(&l, plain(None));
    let page = Board::letters().type_slipped(&mut s, &u16s("nihso"), (3, -0.45, 0.0));
    assert_eq!((shown(&page)[0].as_str(), lossy(&page.preedit)), ("你好", "ni hao".into()));
    s.take("你好");
    assert_eq!(filed(&l), ["nihao"]);
    // where the finger fell is not known
    s.act(Action::Reset);
    s.pick("nihso", "你好");
    assert_eq!(filed(&l), ["nihao", "nihao"]);
}

// @Uat("SP-127")
#[test]
fn a_word_read_through_a_key_pressed_twice_is_learned_without_it() {
    let nowhere = (usize::MAX, 0.0, 0.0);
    for typed in ["nnihc", "niihc", "nihhc", "nihcc"] {
        let l = Learner::new(words());
        let mut s = l.letters(|p| {
            p.segmenter = slipping_xiaohe();
            p.spell = true;
        });
        let page = Board::letters().type_slipped(&mut s, &u16s(typed), nowhere);
        assert_eq!((shown(&page)[0].as_str(), lossy(&page.preedit)), ("你好", "ni hao".into()), "{typed}");
        assert_eq!(page.preedit_marks.len(), 1, "{typed}");
        s.take("你好");
        assert_eq!(filed(&l), ["nihc"], "{typed}");
        // with no touch there is no telling
        s.act(Action::Reset);
        assert_ne!(s.keys(typed).preedit, u16s("ni hao"), "{typed}");
    }
}

/// 他吗 is what the keys typed spell too: 呀吗 is filed under yama, and under tama 他 stays ahead of 呀.
#[test]
fn a_slip_over_keys_that_spell_raises_nothing_under_them() {
    let l = Learner::new(words());
    let mut s = typing(&l, slipping_xiaohe());
    let ordered = |all: &[String]| {
        let at = |t| all.iter().position(|c| c == t).unwrap_or_else(|| panic!("{t} in {all:?}"));
        at("他") < at("呀")
    };
    assert!(ordered(&tama(&mut s)));
    for _ in 0..2 {
        s.take("呀");
        assert_eq!(s.first(), "呀吗");
        s.act(Action::Reset);
        assert!(ordered(&tama(&mut s)));
    }
    let filed = filed(&l);
    assert!(filed.iter().any(|k| k == "yama") && !filed.iter().any(|k| k.starts_with('t')), "{filed:?}");
}

#[test]
fn a_fuzzy_reading_is_still_learned_under_the_keys_typed() {
    let l = Learner::new(words());
    let mut s = typing(&l, Keys::Plain(Box::new(PinyinSegmenter::with(&[Fuzzy::LN], true, true))));
    Board::letters().type_slipped(&mut s, &u16s("lihao"), (0, 0.0, 0.0));
    s.take("你好");
    assert_eq!(filed(&l), ["lihao"]);
}

fn symbols(zhuyin: &str) -> Text {
    zhuyin.chars().map(|c| ZhuyinKeys::symbol_code(c as u16).unwrap()).collect()
}

/// On grouped keys the key meant is its code.
#[test]
fn on_grouped_keys_the_key_meant_is_learned_as_its_code() {
    let coded =
        |letters: &NineKeyLetters, keys: &str| -> Text { keys.chars().map(|c| letters.key(c as u16)).collect() };
    let (g14, g18) = (NineKeyLetters::g14(), NineKeyLetters::g18());
    let t9 = |letters| T9Segmenter::new(&[], false, letters, true);
    let shuangpin = GroupedShuangpinSegmenter::new(xiaohe(), g18, &[], true).with_neighbours(true);
    let rows = [
        // B tapped toward M
        (Keys::Keyed(Box::new(t9(g14))), Board::g14(), coded(g14, "beb"), "们", coded(g14, "meb")),
        (Keys::Keyed(Box::new(shuangpin)), Board::g18(), coded(g18, "bf"), "们", coded(g18, "mf")),
        // ㄘ tapped toward ㄨ: ㄘㄛ spells nothing
        (Keys::Keyed(Box::new(t9(ZhuyinKeys::dachen()))), Board::dachen(), symbols("ㄘㄛ"), "我", symbols("ㄨㄛ")),
    ];
    for (keys, board, typed, word, meant) in rows {
        let l = Learner::new(words());
        let mut s = l.letters(|p| {
            p.segmenter = keys;
            p.spell = true;
        });
        board.type_slipped(&mut s, &typed, (0, 0.45, 0.0));
        s.take(word);
        assert_eq!(filed(&l), [lossy(&meant)], "{word}");
    }
}

/// 小鹤 tq with q tapped by a; 九键 99 with the second tapped by 6.
#[test]
fn the_code_shows_the_syllable_as_meant() {
    let l = Learner::new(words());
    let mut s = typing(&l, slipping_xiaohe());
    let page = Board::letters().type_slipped(&mut s, &u16s("tq"), (1, 0.3, 0.45));
    assert_eq!((shown(&page)[0].as_str(), lossy(&page.preedit)), ("他", "ta".into()));
    let nine = T9Segmenter::new(&[], false, NineKeyLetters::standard(), true);
    let mut s = l.nine_keys(|p| p.segmenter = Keys::Keyed(Box::new(nine)));
    let page = Board::nine().type_slipped(&mut s, &u16s("99"), (1, 0.0, -0.4));
    assert_eq!((shown(&page)[0].as_str(), lossy(&page.preedit)), ("我", "wo".into()));
}

// typed, where its slip fell, the parts picked and each one's code
type Parts<'a> = (&'a str, (usize, f32, f32), &'a [&'a str], &'a [&'a str]);

#[test]
fn each_part_of_a_commit_has_its_own_slip_in_its_own_code() {
    let rows: [Parts; 2] = [
        ("tama", TOWARD_Y, &["呀", "吗"], &["ya", "ma"]),
        // the second part's n tapped toward m
        ("tanama", (2, 0.45, 0.0), &["他", "吗", "吗"], &["ta", "ma", "ma"]),
    ];
    for (typed, slip, picks, codes) in rows {
        let l = Learner::new(words());
        let mut s = typing(&l, loose());
        Board::letters().type_slipped(&mut s, &u16s(typed), slip);
        for text in picks {
            s.take(text);
        }
        let each: Vec<String> = filed(&l).into_iter().filter(|k| k.len() == 2).collect();
        assert_eq!(each, codes, "{typed}");
    }
}

#[test]
fn a_word_read_through_a_slip_is_pinned_under_the_keys_meant() {
    let l = Learner::new(words());
    let mut s = typing(&l, loose());
    let at = tama(&mut s).iter().position(|c| c == "呀").unwrap();
    s.act(Action::Pin(at as i32));
    let LearnRecord::Pin { code, on: true, .. } = &l.heard()[0] else { panic!("{:?}", l.heard()) };
    assert_eq!(lossy(&code.keys), "ya");
}

/// Pinned under yama, put past the first page under tama as typed: the order keeps the pin, as the menu does.
#[test]
fn a_word_pinned_through_a_slip_is_not_demoted_under_the_keys_typed() {
    let demote = |l: &Learner| {
        let code = Code::new(u16s("qp"), u16s("tama"));
        l.log.lock().unwrap().demote(&code, &u16s("呀吗"), &u16s("ya ma"), true);
    };
    let two = |l: &Learner| {
        l.letters(|p| {
            p.segmenter = loose();
            p.page_size = 2;
        })
    };
    let l = Learner::new(words());
    let mut s = two(&l);
    assert_eq!(tama(&mut s)[1], "呀吗");
    s.act(Action::Reset);
    demote(&l);
    assert!(!tama(&mut s).contains(&"呀吗".to_string()));

    let l = Learner::new(words());
    let mut s = two(&l);
    tama(&mut s);
    s.act(Action::Pin(1));
    s.act(Action::Reset);
    let pinned = tama(&mut s);
    assert_eq!(pinned[1], "呀吗");
    s.act(Action::Reset);
    demote(&l);
    assert_eq!(tama(&mut s), pinned);
    assert!(s.s.offers(1).has(Offer::Unpin) && !s.s.offers(1).has(Offer::Undemote));
    assert!(!s.s.why(1).is_some_and(|w| w.demoted));
}

/// 呀呀吗 is the user's under yayama: under tatama, read only through two slips, it stays where the decoder has it.
#[test]
fn a_users_word_read_only_through_slips_over_keys_that_spell_is_not_raised() {
    let l = Learner::new(words());
    let mut s = typing(&l, loose());
    for _ in 0..2 {
        s.keys("yayama");
        for text in ["呀", "呀", "吗"] {
            s.take(text);
        }
        s.act(Action::Reset);
    }
    assert_eq!(shown(&s.keys("yayama"))[0], "呀呀吗");
    s.act(Action::Reset);
    let board = Board::letters();
    let mut page = None;
    for (i, c) in "tatama".chars().enumerate() {
        let touch = Some(board.tap(c as u16, if matches!(i, 0 | 2) { 0.35 } else { 0.0 }, 0.0));
        page = Some(s.act(Action::Key { char: c as u16, glided: false, at: f32::NAN, touch, caps_lock: false }));
    }
    let all = shown(&page.unwrap());
    assert_eq!(all.iter().position(|t| t == "呀呀吗"), Some(3), "{all:?}");
}

// 不好 is above 你好, as the model has them, on the same 14 keys
fn bu_hao() -> (Learner, Typist) {
    let l = Learner::new(lexicon(
        &[
            ("你", -2.5, "ni"),
            ("不", -2.5, "bu"),
            ("好", -2.5, "hao"),
            ("不好", -3.0, "bu hao"),
            ("你好", -3.75, "ni hao"),
        ],
        &[],
    ));
    let s = tapping(&l);
    (l, s)
}

fn tapping(l: &Learner) -> Typist {
    let keys = T9Segmenter::new(&[], false, NineKeyLetters::g14(), false);
    l.nine_keys(|p| p.segmenter = Keys::Keyed(Box::new(keys)))
}

const NI_HAO: [(char, f32); 5] = [('n', 0.75), ('i', 0.75), ('h', 0.75), ('a', 0.25), ('o', 0.25)];
const BU_HAO: [(char, f32); 5] = [('b', 0.25), ('u', 0.25), ('h', 0.75), ('a', 0.25), ('o', 0.25)];

// each key tapped so far across it (NaN: not known)
fn tapped(s: &mut Typist, keys: &[(char, f32)]) -> (String, Vec<String>) {
    let mut page = None;
    for &(c, at) in keys {
        let char = NineKeyLetters::g14().key(c as u16);
        page = Some(s.act(Action::Key { char, glided: false, at, touch: None, caps_lock: false }));
    }
    let page = page.unwrap();
    (shown(&page)[0].clone(), page.syllables.iter().map(|t| lossy(t)).collect())
}

#[test]
fn taps_on_the_letters_of_a_key_read_as_they_fell() {
    for (name, keys, first, bar) in [
        ("on the centres", NI_HAO.map(|(c, _)| (c, 0.5)), "不好", "bu"),
        ("not known", NI_HAO.map(|(c, _)| (c, f32::NAN)), "不好", "bu"),
        ("on n i", NI_HAO, "你好", "ni"),
        ("on b u", BU_HAO, "不好", "bu"),
    ] {
        let (_, mut s) = bu_hao();
        let (top, syllables) = tapped(&mut s, &keys);
        assert_eq!((top.as_str(), syllables[0].as_str()), (first, bar), "{name}");
    }
}

#[test]
fn where_the_keys_were_tapped_follows_edits_before_and_among_them() {
    let (l, mut s) = bu_hao();
    tapped(&mut s, &NI_HAO);
    for _ in 0..3 {
        s.act(Action::Backspace);
    }
    assert_eq!(tapped(&mut s, &NI_HAO[2..]).0, "你好");
    // h typed in between, then n before all
    let mut s = tapping(&l);
    tapped(&mut s, &[NI_HAO[0], NI_HAO[1], NI_HAO[3], NI_HAO[4]]);
    for _ in 0..2 {
        s.act(Action::Step(-1));
    }
    assert_eq!(tapped(&mut s, &NI_HAO[2..3]).0, "你好");
    let mut s = tapping(&l);
    tapped(&mut s, &[('i', 1.0), NI_HAO[2], NI_HAO[3], NI_HAO[4]]);
    for _ in 0..4 {
        s.act(Action::Step(-1));
    }
    assert_eq!(tapped(&mut s, &[('n', 0.5)]).0, "你好");
}

#[test]
fn where_the_keys_were_tapped_is_kept_past_a_piece_and_a_syllable_given_back() {
    let (l, mut s) = bu_hao();
    tapped(&mut s, &[BU_HAO[0], BU_HAO[1], NI_HAO[0], NI_HAO[1]]);
    assert_eq!(shown(&s.take("不"))[0], "你");
    let mut s = tapping(&l);
    let (_, bar) = tapped(&mut s, &NI_HAO);
    let bu = bar.iter().position(|y| y == "bu").unwrap();
    assert_eq!(shown(&s.act(Action::Syllable { index: bu as i32, of: -1 }))[0], "不好");
    assert_eq!(shown(&s.act(Action::Backspace))[0], "你好");
}

#[test]
fn a_word_is_filed_under_its_keys_wherever_they_were_tapped() {
    let code = |at: [f32; 5]| {
        let (l, mut s) = bu_hao();
        let keys: Vec<(char, f32)> = NI_HAO.iter().zip(at).map(|(&(c, _), at)| (c, at)).collect();
        tapped(&mut s, &keys);
        s.take("你好");
        assert!(l.commits()[0].takes.is_empty());
        l.whole().0
    };
    let right = code(NI_HAO.map(|(_, at)| at));
    assert!(right.contains(&NineKeyLetters::g14().tag()), "{right}");
    assert_eq!(code([1.0, 1.0, 0.9, 0.0, 1.0]), right);
    assert_eq!(code([f32::NAN; 5]), right);
    assert_eq!(code(BU_HAO.map(|(_, at)| at)), right);
}

/// 小鹤 on the letter keys, the 18, 14 and nine keys and a layout's own 17, and 乱序17: each key as sent, and its reading.
type Sent = Box<dyn Fn(char) -> u16>;
type OnBoard = (&'static str, Sent, fn() -> Keys<'static>);

fn shuangpin_boards() -> Vec<OnBoard> {
    fn own() -> &'static NineKeyLetters {
        const GROUPS: [&str; 17] =
            ["q", "we", "rt", "y", "u", "io", "p", "a", "sd", "fg", "hjk", "l", "z", "xc", "v", "bn", "m"];
        static OWN: std::sync::OnceLock<NineKeyLetters> = std::sync::OnceLock::new();
        OWN.get_or_init(|| NineKeyLetters::custom(&GROUPS))
    }
    fn on(letters: &'static NineKeyLetters) -> Keys<'static> {
        Keys::Keyed(Box::new(GroupedShuangpinSegmenter::new(xiaohe(), letters, &[], true).with_neighbours(true)))
    }
    fn luan17() -> Keys<'static> {
        let scheme = ShuangpinScheme::named("LUAN17").unwrap();
        Keys::Pinned(Box::new(ShuangpinSegmenter::new(scheme, &[], true, true).with_neighbours(true)))
    }
    let sent = |letters: &'static NineKeyLetters| -> Sent { Box::new(|c| letters.key(c as u16)) };
    vec![
        ("26", Box::new(|c| c as u16), slipping_xiaohe),
        ("18", sent(NineKeyLetters::g18()), || on(NineKeyLetters::g18())),
        ("14", sent(NineKeyLetters::g14()), || on(NineKeyLetters::g14())),
        ("nine", sent(NineKeyLetters::nine_sp()), || on(NineKeyLetters::nine_sp())),
        ("own", sent(own()), || on(own())),
        // its keys for ni, hao, ma
        ("luan17", Box::new(luan17_key), luan17),
    ]
}

// 小鹤's key for each of nihcma as 乱序17's
fn luan17_key(c: char) -> u16 {
    let scheme = ShuangpinScheme::named("LUAN17").unwrap();
    let of = |s: &str| scheme.encode(youmo_engine::pinyin::syllables().id(s)).unwrap();
    let keys = of("ni") + &of("hao") + &of("ma");
    keys.as_bytes()["nihcma".find(c).unwrap()] as u16
}

// [keys] each tapped in its middle, no key beside it
fn mid_key(s: &mut Typist, sent: &Sent, keys: &str) -> Snapshot {
    let touch = Touch { dx: 0.0, dy: 0.0, width_dp: 54.0, height_dp: 56.0, stacked: false, near: Vec::new() };
    let key =
        |c| Action::Key { char: sent(c), glided: false, at: f32::NAN, touch: Some(touch.clone()), caps_lock: false };
    keys.chars().map(|c| s.act(key(c))).last().expect("a key")
}

fn greetings() -> Lexicon {
    let words = [("你", -2.5, "ni"), ("你好", -2.0, "ni hao"), ("好", -2.5, "hao"), ("吗", -2.0, "ma")];
    lexicon(&words, &[("你好", "吗", -0.3), ("你", "好", -0.5)])
}

// @Uat("SP-127")
#[test]
fn a_word_picked_first_takes_the_second_press_of_its_last_key() {
    for (name, sent, keys) in shuangpin_boards() {
        for (typed, once, word, left) in [
            ("nihccma", "nihcma", "你好", "你好ma"),
            ("niihcma", "nihcma", "你", "你hao ma"),
            ("nnihcma", "nihcma", "你", "你hao ma"),
            ("nihcc", "nihc", "你好", ""),
        ] {
            let picked = |typed: &str| {
                let l = Learner::new(greetings());
                let mut s = l.letters(|p| {
                    p.segmenter = keys();
                    p.spell = true;
                });
                mid_key(&mut s, &sent, typed);
                let rest = s.take(word);
                if !rest.preedit.is_empty() {
                    let first = shown(&rest)[0].clone();
                    s.take(&first);
                }
                (lossy(&rest.preedit), filed(&l))
            };
            let (rest, learned) = picked(typed);
            assert_eq!(rest, left, "{name} {typed}");
            assert_eq!(learned, picked(once).1, "{name} {typed}");
        }
    }
}

// @Uat("SP-127")
#[test]
fn the_syllable_bar_offers_the_syllable_shown_with_both_presses() {
    for (name, sent, keys) in shuangpin_boards().into_iter().skip(1) {
        for typed in ["nnihc", "niihc", "nihhc", "nihcc"] {
            let l = Learner::new(greetings());
            let mut s = l.letters(|p| {
                p.segmenter = keys();
                p.spell = true;
            });
            let page = mid_key(&mut s, &sent, typed);
            assert_eq!((lossy(&page.preedit), bar(&page)[0].as_str()), ("ni hao".into(), "ni"), "{name} {typed}");
            let first = || Action::Syllable { index: 0, of: Action::ANY };
            let page = s.act(first());
            assert_eq!(bar(&page)[0], "hao", "{name} {typed}");
            let page = s.act(first());
            assert_eq!((shown(&page)[0].as_str(), bar(&page).len()), ("你好", 0), "{name} {typed}");
            // given back with its keys
            s.act(Action::Backspace);
            let page = s.act(Action::Backspace);
            assert_eq!((lossy(&page.preedit), bar(&page)[0].as_str()), ("ni hao".into(), "ni"), "{name} {typed}");
        }
    }
}
