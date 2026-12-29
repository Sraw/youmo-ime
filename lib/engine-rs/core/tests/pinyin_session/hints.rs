// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the session says of how the keys were read: a misread word's true reading, the preedit's syllables read
//! other than as typed.

use crate::pinyin::PinyinBuilder;
use crate::touch::Board;
use crate::typist::{Learner, Lexicon, Typist, agree, ids, lexicon, open, shown};
use youmo_engine::data::Misreading;
use youmo_engine::pinyin::{Fuzzy, PinyinSegmenter, ShuangpinScheme, ShuangpinSegmenter};
use youmo_engine::session::{Action, Keys, Session, Snapshot};
use youmo_engine::text::{lossy, u16s};

// each word's true reading, as written, and its misreading
const MISREAD: [(&str, &str, &str, &str); 5] = [
    ("般若", "bo re", "bō rě", "ban ruo"),
    ("莘莘学子", "shen shen xue zi", "shēn shēn xué zǐ", "xin xin xue zi"),
    ("说服", "shuo fu", "shuō fú", "shui fu"),
    ("暴露", "bao lu", "bào lù", "pu lu"),
    ("嘞", "lei", "lei", "le"),
];

fn misread(hints: bool) -> Lexicon {
    let mut b = PinyinBuilder::new(&["base".into()]).unwrap();
    b.model.unigram("<unk>", -7.0, 0.0).unwrap();
    b.model.unigram("般", -4.0, 0.0).unwrap();
    b.entry("般", ids("ban"), 0.0, 0).unwrap();
    let mut meta = Vec::new();
    for (word, reading, written, misread) in MISREAD {
        b.model.unigram(word, -4.0, 0.0).unwrap();
        b.entry(word, ids(reading), 0.0, 0).unwrap();
        b.entry(word, ids(misread), -1.0, 0).unwrap();
        let key = format!("{}{word}", Misreading::META_PREFIX);
        meta.push((key, format!("{written}\t{}", misread.replace(' ', "'"))));
    }
    open(b, if hints { &meta } else { &[] })
}

// [word]'s hint for [keys], None if it is not offered
fn hint(s: &mut Typist, keys: &str, word: &str) -> Option<String> {
    s.act(Action::Reset);
    s.keys(keys);
    s.s.candidates(0, 50).iter().find(|c| c.text == u16s(word)).map(|c| lossy(&c.hint))
}

#[test]
fn a_word_typed_by_its_misreading_shows_its_reading() {
    let mut s = Learner::new(misread(true)).letters(|_| {});
    let page = s.keys("banruo");
    assert_eq!((shown(&page)[0].as_str(), lossy(&page.hints[0])), ("般若", "bō rě".into()));
    let rows = [
        ("般若", "banruo", Some("bō rě")),
        ("般若", "banr", Some("bō rě")),
        ("般若", "bore", Some("")),
        ("般若", "bo're", Some("")),
        // each syllable may be typed by its start, the last by less than its start
        ("莘莘学子", "xinxinxuezi", Some("shēn shēn xué zǐ")),
        ("莘莘学子", "xinxinxuez", Some("shēn shēn xué zǐ")),
        ("莘莘学子", "xxxuez", Some("shēn shēn xué zǐ")),
        ("莘莘学子", "xxxz", Some("shēn shēn xué zǐ")),
        // keys that do not type it
        ("莘莘学子", "xinxinxue", None),
        ("般若", "bx", None),
        ("说服", "shu", None),
        ("说服", "shuifu", Some("shuō fú")),
        ("暴露", "pulu", Some("bào lù")),
        // a start both readings share claims no misreading
        ("般若", "br", Some("")),
        ("般若", "bor", Some("")),
        ("说服", "sf", Some("")),
        ("说服", "shf", Some("")),
        ("说服", "shuof", Some("")),
        // the misreading whole, though a start of the reading too
        ("嘞", "le", Some("lei")),
        ("嘞", "l", Some("")),
        ("嘞", "lei", Some("")),
    ];
    agree(rows.map(|(word, keys, expected)| (keys, hint(&mut s, keys, word), expected.map(String::from))));
}

#[test]
fn the_hint_of_a_misreading_ranks_nothing() {
    let mut with = Learner::new(misread(true)).letters(|_| {});
    let mut without = Learner::new(misread(false)).letters(|_| {});
    for keys in ["xxxz", "xxxuez", "xinxinxuez"] {
        assert_eq!(shown(&with.keys(keys)), shown(&without.keys(keys)), "{keys}");
        with.act(Action::Reset);
        without.act(Action::Reset);
    }
}

#[test]
fn after_a_piece_taken_the_rest_is_what_was_misread() {
    let mut s = Learner::new(misread(true)).letters(|_| {});
    s.keys("banbanruo");
    let rest = s.take("般");
    assert_eq!((shown(&rest)[0].as_str(), lossy(&rest.hints[0])), ("般若", "bō rě".into()));
}

/// 双拼's keys spell no reading to compare.
#[test]
fn shuangpin_claims_no_misreading() {
    let mut s = Learner::new(misread(true)).ziranma(|_| {});
    assert_eq!(hint(&mut s, "bjro", "般若"), Some(String::new()));
    // keys whose letters are the misreading's too
    assert_eq!(hint(&mut s, "pulu", "暴露"), Some(String::new()));
}

fn sounds() -> Lexicon {
    lexicon(
        &[
            ("你好", -3.0, "ni hao"),
            ("你", -2.5, "ni"),
            ("好", -2.5, "hao"),
            ("谢谢", -3.0, "xie xie"),
            ("句", -3.0, "ju"),
            ("中国", -3.0, "zhong guo"),
            ("那", -3.0, "na"),
        ],
        &[],
    )
}

// the preedit's syllables drawn as read other than typed
fn marked(s: &Snapshot) -> Vec<String> {
    s.preedit_marks.iter().map(|&(a, b)| lossy(&s.preedit[a as usize..=b as usize])).collect()
}

#[test]
fn a_key_read_as_the_one_beside_it_marks_its_syllable() {
    let keys = PinyinSegmenter::with(&[], true, true);
    let mut s = Learner::new(sounds()).letters(|p| p.segmenter = Keys::Plain(Box::new(keys)));
    let page = Board::letters().type_slipped(&mut s, &u16s("nihso"), (3, -0.45, 0.0));
    assert_eq!((lossy(&page.preedit), marked(&page)), ("ni hao".into(), vec!["hao".into()]));
    // a part taken, the mark moves with its syllable
    let rest = s.take("你");
    assert_eq!((lossy(&rest.preedit), marked(&rest)), ("你hao".into(), vec!["hao".into()]));
    s.act(Action::Reset);
    let as_meant = Board::letters().type_slipped(&mut s, &u16s("nihao"), (0, 0.0, 0.0));
    assert!(marked(&as_meant).is_empty());
}

#[test]
fn a_misspelling_is_marked_as_typed_and_a_fuzzy_sound_is_not() {
    let l = Learner::new(sounds());
    assert_eq!(marked(&l.letters(|_| {}).keys("zhonguo")), ["zhon"]);
    let fuzzy = PinyinSegmenter::with(&[Fuzzy::LN], true, false);
    let page = l.letters(|p| p.segmenter = Keys::Plain(Box::new(fuzzy))).keys("la");
    assert_eq!((shown(&page)[0].as_str(), marked(&page).len()), ("那", 0));
}

#[test]
fn shuangpins_slip_and_its_u_typed_as_v_are_marked() {
    let l = Learner::new(sounds());
    let xiaohe = || ShuangpinSegmenter::new(ShuangpinScheme::named("XIAOHE").unwrap(), &[], true, true);
    let slips = xiaohe().with_neighbours(true).with_initials_alone(false, true);
    let mut s = l.ziranma(|p| p.segmenter = Keys::Plain(Box::new(slips)));
    let page = Board::letters().type_slipped(&mut s, &u16s("xoxp"), (0, 0.0, 0.0));
    assert_eq!((shown(&page)[0].as_str(), lossy(&page.preedit)), ("谢谢", "xie xie".into()));
    assert_eq!(page.preedit_marks, [(0, 2)]);
    let page = l.ziranma(|p| p.segmenter = Keys::Plain(Box::new(xiaohe()))).keys("jv");
    assert_eq!((shown(&page)[0].as_str(), marked(&page)), ("句", vec![lossy(&page.preedit)]));
}
