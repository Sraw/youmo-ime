// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A syllable tapped on keys of several letters: the characters of every reading of its keys, and one of another
//! reading chosen.

use crate::boards::{code, codes, first, nine, nine_on, on, plain, scheme, shuangpin};
use crate::marked::{Random, boards};
use crate::typist::{Learner, Lexicon, Typist, bar, lexicon, shown};
use std::collections::BTreeSet;
use youmo_engine::lattice::CoarseWords;
use youmo_engine::pinyin::{
    Fuzzy, GROUP_SYMBOLS, NineKeyLetters, PinyinSegmenter, ShuangpinSegmenter, T9Segmenter, ZhuyinKeys,
};
use youmo_engine::rerank::reranker::SentencePicker;
use youmo_engine::session::{Action, Keys, PinyinParts, Session, Snapshot};
use youmo_engine::text::{Text, lossy, u16s};

const WORDS: [(&str, f32, &str); 19] = [
    ("你", -2.0, "ni"),
    ("米", -3.0, "mi"),
    ("好", -2.5, "hao"),
    ("号", -3.1, "hao"),
    ("高", -3.0, "gao"),
    ("搞", -3.6, "gao"),
    ("给", -3.0, "gei"),
    ("干", -3.5, "gan"),
    ("韩", -4.0, "han"),
    ("哈", -4.0, "ha"),
    ("哦", -4.0, "o"),
    ("还", -3.4, "hai"),
    ("跑", -4.0, "pao"),
    ("和", -3.0, "he"),
    ("合", -3.2, "he/ge"),
    ("个", -3.0, "ge"),
    ("吗", -3.0, "ma"),
    ("妈", -3.5, "ma"),
    ("你好", -3.0, "ni hao"),
];

fn words() -> Lexicon {
    lexicon(&WORDS, &[("你好", "吗", -0.5), ("搞", "吗", -0.1)])
}

/// The small model there, content with the first it is given; what it was given last.
struct First(std::rc::Rc<std::cell::RefCell<Vec<Text>>>);

impl SentencePicker for First {
    fn pick(&mut self, _: &[u16], readings: &[Text], _: &[f32]) -> usize {
        *self.0.borrow_mut() = readings.to_vec();
        0
    }
}

fn typing(keys: Keys<'static>, set: impl FnOnce(&mut PinyinParts<'static>)) -> Typist {
    on(words(), keys, |p| {
        p.spell = true;
        p.prediction = false;
        p.page_size = 9;
        set(p);
    })
}

fn weighing(keys: Keys<'static>) -> (Typist, std::rc::Rc<std::cell::RefCell<Vec<Text>>>) {
    let given = std::rc::Rc::default();
    let s = typing(keys, |p| p.reranker = Some(Box::new(First(std::rc::Rc::clone(&given)))));
    (s, given)
}

fn all(s: &Snapshot) -> BTreeSet<String> {
    shown(s).into_iter().collect()
}

fn of(all: &[&str]) -> BTreeSet<String> {
    all.iter().map(|s| s.to_string()).collect()
}

// @Uat("PY-437")
#[test]
fn a_tap_lists_the_characters_of_every_reading_of_the_keys_the_one_shown_first() {
    let mut s = typing(nine(), |_| ());
    s.keys("6442662");
    let tapped = s.mark(4);
    assert_eq!(shown(&tapped), ["好", "高", "号", "干", "搞", "韩"]);
    assert_eq!(bar(&tapped), ["hao", "gao", "gan", "han"]);
    // as the keys alone give them
    let mut alone = typing(nine(), |_| ());
    assert!(all(&alone.keys("426")).is_superset(&all(&tapped)));
}

// @Uat("PY-437")
#[test]
fn a_character_of_another_reading_changes_that_syllables_reading_alone() {
    let mut s = typing(nine(), |_| ());
    s.keys("6442662");
    s.mark(4);
    s.take("高");
    let chosen = s.end();
    assert_eq!((code(&chosen), first(&chosen)), ("ni 高 ma".into(), "你高吗".into()));
    // tapped again it reads as gao, and all are there still
    let again = s.mark(4);
    assert_eq!((shown(&again)[0].as_str(), bar(&again)[0].as_str()), ("高", "gao"));
    assert!(all(&again).contains("好"));
    s.end();
    let back = s.backspace();
    assert_eq!((code(&back), first(&back)), ("ni hao ma".into(), "你好吗".into()));
}

// @Uat("PY-437")
#[test]
fn the_reading_shown_tapped_at_the_left_lists_its_characters_and_changes_nothing() {
    for (name, keys, letters, typed, at) in [
        ("9", nine as fn() -> Keys<'static>, NineKeyLetters::standard(), "nihaoma", 4),
        ("14", || nine_on(NineKeyLetters::g14()), NineKeyLetters::g14(), "nihaoma", 4),
        (
            "xiaohe 9",
            || shuangpin("XIAOHE", Some(NineKeyLetters::nine_sp()), &[]),
            NineKeyLetters::nine_sp(),
            "nihcma",
            4,
        ),
    ] {
        let mut s = typing(keys(), |_| ());
        s.keys(&codes(Some(letters), typed));
        let tapped = s.mark(at);
        assert!(all(&tapped).contains("高"), "{name}: {:?}", shown(&tapped));
        let own = s.bar(&tapped, "hao");
        assert_eq!(own.syllable_listed, tapped.syllable_listed, "{name}");
        assert_eq!(
            (code(&own), bar(&own), shown(&own)),
            (code(&tapped), bar(&tapped), vec!["好".into(), "号".into()]),
            "{name}"
        );
        // again, the same, and with the cursor moved in it
        assert_eq!(shown(&s.bar(&own, "hao")), ["好", "号"], "{name}");
        // (one key's letters are one place)
        let moved = if name == "xiaohe 9" { own } else { s.mark(at + 1) };
        assert_eq!((shown(&moved), moved.syllable_listed), (vec!["好".into(), "号".into()], 1), "{name}");
        // another as ever
        let gao = s.bar(&moved, "gao");
        assert_eq!((code(&gao), gao.syllable_listed), ("ni gao'ma".into(), -1), "{name}");
        assert_eq!(shown(&s.mark(at)), ["搞", "高"], "{name}: a reading taken is what its keys read");
        s.end();
        assert_eq!(code(&s.backspace()), "ni hao ma", "{name}");
        // let go, it was no change: Backspace deletes, and all are listed again
        let tapped = s.mark(at);
        s.bar(&tapped, "hao");
        assert_eq!(first(&s.end()), "你好吗", "{name}");
        assert!(all(&s.mark(at)).contains("高"), "{name}");
        s.end();
        assert_eq!(code(&s.backspace()), "ni hao m", "{name}");
    }
}

#[test]
fn a_character_the_shown_reading_has_too_keeps_it_else_the_first_of_its_own() {
    // 43: he, ge
    for (tapped_as, want) in [("和", "he"), ("个", "ge")] {
        let mut s = typing(nine(), |_| ());
        s.keys("64432");
        s.mark(3);
        s.take(tapped_as);
        s.mark(3);
        s.take("合");
        assert_eq!(bar(&s.mark(3))[0], want);
    }
}

#[test]
fn letters_read_one_way_and_a_syllable_begun_list_what_they_did() {
    let mut s = typing(plain(PinyinSegmenter::new()), |_| ());
    s.keys("nihaoma");
    assert_eq!(shown(&s.mark(4)), ["好", "号"]);
    // ni, and the start of a syllable shown as h
    let mut s = typing(nine(), |_| ());
    assert_eq!(code(&s.keys("644")), "ni h");
    let tapped = s.mark(4);
    assert!(all(&tapped).contains("好") && !all(&tapped).contains("高"), "{:?}", shown(&tapped));
}

#[test]
fn every_keyboard_of_several_letters_a_key_lists_them() {
    let luan17 = || Keys::Pinned(Box::new(ShuangpinSegmenter::new(scheme("LUAN17"), &[], true, true)));
    let own = NineKeyLetters::nine_sp();
    let boards: [(&str, Keys<'static>, String); 4] = [
        ("18", nine_on(NineKeyLetters::g18()), codes(Some(NineKeyLetters::g18()), "nihaoma")),
        ("14", nine_on(NineKeyLetters::g14()), codes(Some(NineKeyLetters::g14()), "nihaoma")),
        ("luan17", luan17(), "njhbmh".into()),
        ("xiaohe 9", shuangpin("XIAOHE", Some(own), &[]), codes(Some(own), "nihcma")),
    ];
    for (name, keys, typed) in boards {
        let mut s = typing(keys, |_| ());
        let row = s.keys(&typed);
        assert_eq!(code(&row), "ni hao ma", "{name}");
        let tapped = s.mark(4);
        let c = shown(&tapped).into_iter().find(|c| !["好", "号"].contains(&c.as_str()));
        let c = c.unwrap_or_else(|| panic!("{name}: {:?}", bar(&tapped)));
        s.take(&c);
        let chosen = s.end();
        assert_eq!(code(&chosen), format!("ni {c} ma"), "{name}");
        assert_eq!(code(&s.backspace()), "ni hao ma", "{name}");
    }
}

#[test]
fn where_the_small_model_is_what_stands_behind_counts_too() {
    let (mut s, given) = weighing(nine());
    s.keys("6442662");
    assert_eq!(shown(&s.mark(4))[..3], ["好", "搞", "高"]);
    // the first five but the one shown, each with all that stands behind it
    assert_eq!(given.borrow()[0], u16s("搞吗"));
    // its own alone in the same order
    let tapped = s.mark(5);
    assert_eq!(shown(&s.bar(&tapped, "hao")), ["好", "号"]);
    let mut s = typing(nine(), |_| ());
    s.keys("6442662");
    assert_eq!(shown(&s.mark(4))[..3], ["好", "高", "号"], "no small model: what stands before alone");
}

#[test]
fn where_the_finger_fell_on_the_key_counts_with_both_sides() {
    // h and g are one key's
    let letters = NineKeyLetters::g14();
    let at = |x: f32| {
        let (mut s, _) = weighing(nine_on(letters));
        for (i, c) in codes(Some(letters), "nihaoma").encode_utf16().enumerate() {
            s.act(Action::Key {
                char: c,
                glided: false,
                at: if i == 2 { x } else { f32::NAN },
                touch: None,
                caps_lock: false,
            });
        }
        let listed = shown(&s.mark(4));
        listed.iter().position(|c| c == "高").unwrap() < listed.iter().position(|c| c == "号").unwrap()
    };
    let (g, h) = (at(0.05), at(0.95));
    assert!(g && !h, "on g's side 高 before 号: {g}, on h's: {h}");
}

// a list longer than what is weighed keeps what was shown where it was as it is read on
#[test]
fn a_long_list_read_on_keeps_what_was_listed() {
    let mut all = WORDS.to_vec();
    let more: Vec<String> = (0..300).map(|i| char::from_u32(0x5200 + i).unwrap().to_string()).collect();
    all.extend(
        more.iter().enumerate().map(|(i, c)| (c.as_str(), -4.0 - i as f32 / 100.0, ["gao", "han", "gan"][i % 3])),
    );
    let l = lexicon(&all, &[]);
    let mut s = on(l, nine(), |p| {
        p.prediction = false;
        p.page_size = 9;
        p.reranker = Some(Box::new(First(std::rc::Rc::default())));
    });
    s.keys("6442662");
    s.mark(4);
    let texts = |s: &mut Typist, n: i32| s.s.candidates(0, n).iter().map(|c| lossy(&c.text)).collect::<Vec<_>>();
    let page = texts(&mut s, 9);
    let long = texts(&mut s, 200);
    assert_eq!(page, long[..9]);
    let whole = texts(&mut s, 1000);
    assert_eq!(long, whole[..200]);
    assert_eq!((whole.len(), whole.iter().collect::<BTreeSet<_>>().len()), (306, 306));
}

#[test]
fn a_fuzzy_sound_is_listed_with_every_reading_and_goes_with_its_own_alone() {
    let l = lexicon(
        &[
            ("你", -2.0, "ni"),
            ("字", -3.0, "zi"),
            ("只", -2.0, "zhi"),
            ("系", -3.5, "xi"),
            ("一", -3.2, "yi"),
            ("吗", -3.0, "ma"),
        ],
        &[],
    );
    let fuzzy = [Fuzzy::ALL.into_iter().find(|f| f.name().eq_ignore_ascii_case("z_zh")).expect("z as zh")];
    let keys = Keys::Keyed(Box::new(T9Segmenter::new(&fuzzy, false, NineKeyLetters::standard(), false)));
    let mut s = on(l, keys, |p| {
        p.spell = true;
        p.prediction = false;
    });
    let typed = s.keys("649462");
    let at = code(&typed).find(' ').unwrap() as i32 + 1;
    let before = first(&typed);
    let tapped = s.mark(at);
    assert_eq!(all(&tapped), of(&["字", "只", "系", "一"]), "{before}");
    // the reading typed is the first at the left, though what is shown reads zhi
    assert_eq!(bar(&tapped)[0], "zi", "{before}");
    let own = s.bar(&tapped, "zi");
    assert_eq!((all(&own), own.syllable_listed), (of(&["字", "只"]), 1));
    s.end();
    s.mark(at);
    s.take("系");
    assert!(code(&s.end()).contains('系'));
    assert_eq!(code(&s.backspace()), code(&typed));
}

#[test]
fn what_is_learned_is_the_reading_of_the_character_chosen() {
    let l = Learner::new(words());
    let open = |l: &Learner| {
        let mut p = PinyinParts::new(l.lexicon.data, l.lexicon.index, nine());
        p.spell = true;
        p.prediction = false;
        p.page_size = 9;
        p.learn_to = l.learn_to("qp");
        p.reranker = Some(Box::new(First(std::rc::Rc::default())));
        l.typist(p)
    };
    for _ in 0..2 {
        let mut s = open(&l);
        s.keys("6442662");
        s.mark(4);
        s.take("高");
        s.end();
        assert_eq!(s.first(), "你高吗");
        let rows = l.rows();
        assert!(rows.iter().any(|r| r.contains("你高吗(ni gao ma)")), "{rows:?}");
        assert!(rows.iter().all(|r| !r.contains("hao")), "{rows:?}");
    }
    // the sentence is theirs for these keys
    assert_eq!(first(&open(&l).keys("6442662")), "你高吗");
    // what they pinned or set back for these keys is so where the syllable is tapped, of whatever reading
    let mut s = open(&l);
    s.keys("426");
    let i = s.find("韩");
    s.act(Action::Pin(i));
    let i = s.find("高");
    s.act(Action::Demote { index: i, on: true });
    let mut s = open(&l);
    s.keys("42662");
    let listed = shown(&s.mark(0));
    assert_eq!((listed[0].as_str(), listed[1].as_str()), ("搞", "韩"), "{listed:?}");
    assert_eq!(listed.last().unwrap(), "高", "{listed:?}");
}

// one no first page offers unasked: chosen, every sentence has it, and the rest still reads as syllables
// @Uat("PY-438")
#[test]
fn a_character_held_off_the_first_page_chosen_leaves_the_rest_as_it_reads() {
    // one that only makes a coarse word with those beside it, whatever they are
    let l = lexicon(&[("你", -2.0, "ni"), ("好", -2.5, "hao"), ("号", -3.0, "hao"), ("吗", -3.0, "ma")], &[]);
    let mut s = on(l, nine(), |p| {
        p.spell = true;
        p.prediction = false;
        p.coarse = CoarseWords::of(&["号吗".into()], |w| l.index.find(&u16s(w)));
    });
    s.keys("6442662");
    s.mark(4);
    s.take("号");
    let chosen = s.end();
    assert_eq!((code(&chosen), first(&chosen)), ("ni 号 ma".into(), "你号吗".into()));
    for (keys, typed) in [(nine as fn() -> Keys<'static>, "6442662"), (|| plain(PinyinSegmenter::new()), "nihaoma")] {
        let l = words();
        let mut s = on(l, keys(), |p| {
            p.spell = true;
            p.prediction = false;
            p.page_size = 9;
            p.coarse = CoarseWords::of(&["号".into(), "号吗".into()], |w| l.index.find(&u16s(w)));
        });
        s.keys(typed);
        s.mark(4);
        s.take("号");
        let chosen = s.end();
        assert_eq!((code(&chosen), first(&chosen)), ("ni 号 ma".into(), "你号妈".into()));
        assert_eq!(chosen.preedit_syllables.len(), 3);
    }
}

#[test]
fn an_innocent_character_chosen_brings_no_coarse_word_forward() {
    let l = lexicon(
        &[("操", -2.0, "cao"), ("曹", -3.5, "cao"), ("你", -2.0, "ni"), ("妈", -2.5, "ma"), ("吗", -3.5, "ma")],
        &[("操", "你", -0.1), ("你", "妈", -0.1)],
    );
    for (keys, typed) in [(nine as fn() -> Keys<'static>, "2266462"), (|| plain(PinyinSegmenter::new()), "caonima")] {
        for (at, picked) in [(4, "你"), (7, "妈")] {
            let mut s = on(l, keys(), |p| {
                p.spell = true;
                p.prediction = false;
                p.coarse = CoarseWords::of(&["操你妈".into()], |w| l.index.find(&u16s(w)));
            });
            let before = s.keys(typed);
            assert_ne!(first(&before), "操你妈");
            s.mark(at);
            s.take(picked);
            let chosen = s.end();
            assert_ne!(first(&chosen), "操你妈");
            assert!(first(&chosen).contains(picked), "{:?}", shown(&chosen));
        }
    }
}

// the character shown is the first listed however rare, and what is around it stays, on every keyboard
// @Uat("PY-437")
#[test]
fn what_is_shown_is_listed_first_and_a_space_changes_nothing() {
    let mut all = WORDS.to_vec();
    let rare: Vec<String> = (0..700).map(|i| char::from_u32(0x5200 + i).unwrap().to_string()).collect();
    let readings = ["gao", "han", "ni", "ma", "hao", "an", "fang"];
    let add = |(i, c): (usize, &'static String)| (c.as_str(), -4.0 - i as f32 / 100.0, readings[i % 7]);
    let rare: &'static [String] = Vec::leak(rare);
    all.extend(rare.iter().enumerate().map(add).filter(|(c, ..)| WORDS.iter().all(|w| w.0 != *c)));
    let l = lexicon(&all, &[]);
    const GROUPS: [&str; 10] = ["qw", "er", "tyu", "iop", "as", "dfg", "hjkl", "zxc", "vb", "nm"];
    static OWN: std::sync::OnceLock<NineKeyLetters> = std::sync::OnceLock::new();
    let own = OWN.get_or_init(|| NineKeyLetters::custom(&GROUPS));
    let mut far = 0;
    let own_board = ("own", (|| nine_on(OWN.get().unwrap())) as fn() -> Keys<'static>, Some(own), "nihaomgfzy".into());
    for (name, keys, letters, alphabet) in boards().into_iter().chain([own_board]) {
        for small in [false, true] {
            for seed in 1..12u64 {
                let mut random = Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
                let mut s = on(l, keys(), |p| {
                    p.spell = true;
                    p.prediction = false;
                    p.page_size = 9;
                    if small {
                        p.reranker = Some(Box::new(First(std::rc::Rc::default())));
                    }
                });
                let count = alphabet.chars().count();
                let typed: String = (0..9).map(|_| alphabet.chars().nth(random.below(count)).unwrap()).collect();
                s.keys(&codes(letters, &typed));
                for _ in 0..6 {
                    let before = s.end();
                    let syllables = s.s.syllables_shown();
                    if syllables.is_empty() {
                        break;
                    }
                    let at = random.below(syllables.len());
                    let tapped = s.mark(syllables[at].place as i32);
                    if tapped.syllable_listed < 0 || syllables[at].text.is_empty() {
                        continue;
                    }
                    let now = lossy(&syllables[at].text);
                    assert_eq!(first(&tapped), now, "{name} {seed}: {}", code(&before));
                    assert_eq!(code(&tapped), code(&before), "{name} {seed}");
                    s.act(Action::Pick(0));
                    let same = s.end();
                    if same.preedit.is_empty() || syllables.len() == 1 {
                        break;
                    }
                    let kept = s.s.syllables_shown().iter().any(|x| x.at == syllables[at].at && lossy(&x.text) == now);
                    assert!(kept || lossy(&same.preedit).contains(&now), "{name} {seed}: {}", code(&same));
                    s.mark(syllables[at].place as i32);
                    let listed = s.s.candidates(0, 400);
                    let n = random.below(listed.len());
                    let text = lossy(&listed[n].text);
                    far += usize::from(n > 64);
                    s.act(Action::Pick(n as i32));
                    assert!(code(&s.end()).contains(&text), "{name} {seed}: {text}");
                }
            }
        }
    }
    assert!(far > 100, "{far}");
}

#[test]
fn a_syllable_of_one_zhuyin_key_is_the_first_at_the_left_and_stays_when_tapped() {
    let l = lexicon(
        &[("你", -2.0, "ni"), ("是", -2.0, "shi"), ("时", -2.5, "shi"), ("四", -3.0, "si"), ("谁", -3.0, "shei")],
        &[],
    );
    let mut s = on(l, nine_on(ZhuyinKeys::nine()), |p| {
        p.spell = true;
        p.prediction = false;
    });
    let group = |c: char| GROUP_SYMBOLS.iter().position(|g| g.contains(c)).unwrap();
    for c in "ㄋㄧㄕㄕㄟ".chars() {
        s.act(Action::key(ZhuyinKeys::group_code(group(c))));
    }
    let shi = s.s.syllables_shown()[1].clone();
    assert_eq!(lossy(&shi.text), "是");
    let tapped = s.mark(shi.place as i32 + 1);
    assert_eq!(bar(&tapped)[0], "ㄕ", "{:?}", bar(&tapped));
    assert_eq!(bar(&tapped).iter().filter(|b| *b == "ㄕ").count(), 1);
    assert!(all(&tapped).contains("四"), "{:?}", shown(&tapped));
    let own = s.bar(&tapped, "ㄕ");
    assert_eq!((shown(&own), own.syllable_listed), (vec!["是".into(), "时".into()], 1));
    assert_eq!(code(&own), code(&tapped));
}

#[test]
fn a_word_blocked_is_not_listed_of_another_reading_either() {
    let l = Learner::new(words());
    let mut p = PinyinParts::new(l.lexicon.data, l.lexicon.index, nine());
    p.spell = true;
    p.prediction = false;
    p.learn_to = l.learn_to("qp");
    p.block = Some(Box::new(|m, e| {
        m.block(e);
    }));
    let mut s = l.typist(p);
    s.keys("426");
    let i = s.find("高");
    s.act(Action::Block(i));
    s.act(Action::Reset);
    s.keys("6442662");
    let listed = all(&s.mark(4));
    assert!(!listed.contains("高") && listed.contains("搞"), "{listed:?}");
}
