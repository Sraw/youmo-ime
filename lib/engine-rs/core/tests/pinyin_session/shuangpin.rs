// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 双拼 on 18, 14 and nine keys: syllables taken off the bar, what Enter puts in; and Latin words typed among it on
//! every keyboard.

use crate::typist::{Learner, Lexicon, Typist, bar, lexicon, shown};
use youmo_engine::pinyin::{
    Fuzzy, GroupedShuangpinSegmenter, LatinSource, LatinWords, NineKeyLetters, ShuangpinScheme, ShuangpinSegmenter,
    UserLatinWords, letter_syllable, syllables,
};
use youmo_engine::session::{Action, Keys, Session, Snapshot};
use youmo_engine::text::{lossy, u16s};
use youmo_engine::user::Entry;

fn scheme(name: &str) -> &'static ShuangpinScheme {
    ShuangpinScheme::named(name).unwrap()
}

fn words() -> Lexicon {
    lexicon(
        &[
            ("西", -2.0, "xi"),
            ("词", -3.0, "ci"),
            ("错", -3.5, "cuo"),
            ("你", -2.0, "ni"),
            ("好", -2.5, "hao"),
            ("你好", -2.5, "ni hao"),
        ],
        &[],
    )
}

fn grouped(l: &Learner, letters: &'static NineKeyLetters, fuzzy: &[Fuzzy], keys_shown: bool) -> Typist {
    l.letters(|p| {
        p.segmenter = Keys::Keyed(Box::new(GroupedShuangpinSegmenter::new(scheme("ZIRANMA"), letters, fuzzy, true)));
        p.spell = true;
        p.keys_shown = keys_shown;
        p.learn_to = l.learn_to("sp:Ziranma");
    })
}

fn on(s: &mut Typist, letters: &NineKeyLetters, keys: &str) -> Snapshot {
    keys.chars().map(|c| s.act(Action::key(letters.key(c as u16)))).last().expect("a key")
}

fn take(s: &mut Typist, page: &Snapshot, syllable: &str) -> Snapshot {
    let all = bar(page);
    let index = all.iter().position(|y| y == syllable).unwrap_or_else(|| panic!("{syllable} in {all:?}"));
    s.act(Action::Syllable { index: index as i32, of: -1 })
}

#[test]
fn an_initial_taken_keeps_the_syllables_of_that_initial() {
    let g18 = NineKeyLetters::g18();
    let mut s = grouped(&Learner::new(words()), g18, &[], false);
    let page = on(&mut s, g18, "xi");
    let all = bar(&page);
    assert_eq!(shown(&page)[0], "西");
    assert!(["xi", "ci", "cuo", "x", "c"].iter().all(|y| all.iter().any(|a| a == y)), "{all:?}");
    let of_c = |page: &Snapshot| {
        let all = shown(page);
        assert!(!all.is_empty() && all.iter().all(|t| t == "词" || t == "错"), "{all:?}");
    };
    let c = take(&mut s, &page, "c");
    of_c(&c);
    let mut left = bar(&c);
    left.sort();
    assert_eq!(left, ["ci", "cuo"]);
    assert_eq!(shown(&take(&mut s, &c, "ci"))[0], "词");
    of_c(&s.act(Action::Backspace));
    assert_eq!(shown(&s.act(Action::Backspace))[0], "西");
}

#[test]
fn syllables_taken_go_back_last_first_and_enter_puts_in_the_reading_shown() {
    let g18 = NineKeyLetters::g18();
    let mut s = grouped(&Learner::new(words()), g18, &[], false);
    let page = on(&mut s, g18, "nihk");
    assert_eq!(shown(&page)[0], "你好");
    let ni = take(&mut s, &page, "ni");
    assert!(lossy(&ni.preedit).starts_with("ni'"));
    assert_eq!(shown(&take(&mut s, &ni, "hao"))[0], "你好");
    assert_eq!(lossy(&s.act(Action::Backspace).preedit), "ni'hao");
    assert!(bar(&s.act(Action::Backspace)).contains(&"ni".to_string()));
    assert_eq!(lossy(&s.act(Action::CommitRaw).commit), "nihao");
}

#[test]
fn on_the_nine_keys_an_apostrophe_separates_while_typing_alone() {
    let nine = NineKeyLetters::nine_sp();
    let l = Learner::new(words());
    let mut s = grouped(&l, nine, &[], false);
    assert!(!s.s.reads('\'' as u16));
    on(&mut s, nine, "ni");
    assert!(s.s.reads('\'' as u16) && s.key('\'').handled);
    assert!(lossy(&on(&mut s, nine, "hk").preedit).contains('\''));
    // learned under a kind of their own, the scheme's keys beside it
    s.first();
    assert_eq!(l.whole().0.split_once(':').unwrap().0, "spk");
    assert!(l.whole().0.starts_with(&format!("spk:Ziranma:{}", nine.tag())), "{}", l.whole().0);
}

/// Shown as its own keys.
#[test]
fn a_syllable_taken_reads_its_fuzzy_partner_too() {
    let g18 = NineKeyLetters::g18();
    let l = Learner::new(lexicon(&[("金", -1.0, "jin"), ("经", -4.0, "jing")], &[]));
    let mut s = grouped(&l, g18, &[Fuzzy::InIng], true);
    let page = on(&mut s, g18, "jy");
    let jing = take(&mut s, &page, "jy");
    assert_eq!((shown(&jing)[0].as_str(), lossy(&jing.preedit)), ("金", "jy".into()));
}

fn letters_of(word: &str) -> String {
    word.to_uppercase().chars().map(String::from).collect::<Vec<_>>().join(" ")
}

fn mixed() -> Lexicon {
    let (iphone, vs, ok) = (letters_of("iphone"), letters_of("vs"), letters_of("ok"));
    lexicon(
        &[
            ("我", -2.0, "wo"),
            ("的", -1.5, "de"),
            ("你好", -3.0, "ni hao"),
            ("中", -2.5, "zhong"),
            ("奥", -3.0, "ao"),
            ("iPhone", -5.0, &iphone),
            ("VS", -5.5, &vs),
            ("OK", -5.0, &ok),
        ],
        &[("我", "的", -0.5)],
    )
}

struct Board {
    scheme: &'static str,
    letters: Option<&'static NineKeyLetters>,
}

impl Board {
    fn name(&self) -> String {
        format!("{} {}", self.scheme, self.letters.map_or("26 keys".into(), NineKeyLetters::tag))
    }

    fn code(&self, pinyin: &str) -> String {
        pinyin.split(' ').map(|s| scheme(self.scheme).encode(syllables().id(s)).unwrap()).collect()
    }

    fn typist(&self, l: &Learner, latin: &[&'static dyn LatinSource], keys_shown: bool) -> Typist {
        let (of, latin) = (scheme(self.scheme), latin.to_vec());
        l.letters(|p| {
            p.segmenter = match self.letters {
                None => Keys::Plain(Box::new(ShuangpinSegmenter::new(of, &[], true, true).with_latin(latin))),
                Some(k) => Keys::Keyed(Box::new(GroupedShuangpinSegmenter::new(of, k, &[], true).with_latin(latin))),
            };
            p.spell = true;
            p.keys_shown = keys_shown;
        })
    }

    fn keys(&self, s: &mut Typist, letters: &str) -> Snapshot {
        match self.letters {
            None => s.keys(letters),
            Some(k) => on(s, k, letters),
        }
    }
}

// 微软's ; is on no 14-key keyboard
fn boards() -> Vec<Board> {
    let (g18, g14, nine) = (NineKeyLetters::g18(), NineKeyLetters::g14(), NineKeyLetters::nine_sp());
    let mut out = Vec::new();
    for scheme in ["XIAOHE", "ZIRANMA", "MICROSOFT"] {
        for letters in [None, Some(g18), Some(g14), Some(nine)] {
            if scheme != "MICROSOFT" || letters != Some(g14) {
                out.push(Board { scheme, letters });
            }
        }
    }
    out
}

fn dictionary_latin(l: Lexicon) -> &'static dyn LatinSource {
    Box::leak(Box::new(LatinWords::of(&l.data.dictionary)))
}

#[test]
fn a_latin_word_is_typed_among_shuangpin_in_every_scheme_on_every_keyboard() {
    let words = mixed();
    let latin = dictionary_latin(words);
    let l = Learner::new(words);
    for b in boards() {
        let name = b.name();
        let typed = |keys: &str| b.keys(&mut b.typist(&l, &[latin], false), keys);
        let sentence = b.code("wo de") + "iphone";
        let page = typed(&sentence);
        assert_eq!((shown(&page)[0].as_str(), lossy(&page.preedit)), ("我的iPhone", "wo de iphone".into()), "{name}");
        assert_eq!(shown(&typed("iphone"))[0], "iPhone", "{name}");
        // keys that read both: the commoner first
        let vs = shown(&typed("vs"));
        assert!(vs[0] == "中" && vs.contains(&"VS".to_string()), "{name} {vs:?}");
        let ok = shown(&typed("ok"));
        let first = if b.scheme == "XIAOHE" { "OK" } else { "奥" };
        assert!(ok[0] == first && ok.contains(&"OK".to_string()), "{name} {ok:?}");
        // 中英混输 off reads none, and a sentence of none reads the same
        let off = |keys: &str| shown(&b.keys(&mut b.typist(&l, &[], false), keys));
        assert!(!off("iphone").contains(&"iPhone".to_string()), "{name}");
        assert_eq!(shown(&typed(&b.code("ni hao"))), off(&b.code("ni hao")), "{name}");
        // a key typed and taken back reads as never typed
        let mut s = b.typist(&l, &[latin], false);
        b.keys(&mut s, &format!("{sentence}x"));
        assert_eq!(shown(&s.act(Action::Backspace)), shown(&page), "{name}");
    }
}

#[test]
fn a_word_english_learned_is_typed_among_shuangpin() {
    let l = Learner::new(mixed());
    let mut learned = UserLatinWords::default();
    learned.set(["youmo".to_string()]);
    let learned: &'static dyn LatinSource = Box::leak(Box::new(learned));
    let syllables: Vec<i32> = "youmo".encode_utf16().map(letter_syllable).collect();
    for b in boards() {
        let offered = |latin: &[&'static dyn LatinSource]| {
            let mut s = b.typist(&l, latin, false);
            s.s.user.as_mut().unwrap().model.own(&Entry::new(u16s("YouMo"), syllables.clone()));
            shown(&b.keys(&mut s, "youmo")).contains(&"YouMo".to_string())
        };
        assert!(offered(&[learned]), "{}", b.name());
        assert!(!offered(&[]), "{}", b.name());
    }
}

#[test]
fn enter_puts_in_the_latin_words_letters_and_the_rest_as_the_code_shows() {
    let words = mixed();
    let latin = dictionary_latin(words);
    let l = Learner::new(words);
    for b in boards() {
        for keys_shown in [false, true] {
            let name = format!("{}, keys shown {keys_shown}", b.name());
            let keys = b.code("ni hao");
            let mut s = b.typist(&l, &[latin], keys_shown);
            let page = b.keys(&mut s, &format!("{keys}iphone"));
            assert_eq!(shown(&page)[0], "你好iPhone", "{name}");
            let code = if keys_shown { format!("{} {}", &keys[..2], &keys[2..]) } else { "ni hao".into() };
            assert_eq!(lossy(&page.preedit), format!("{code} iphone"), "{name}");
            let rest = if b.letters.is_none() || keys_shown { keys.as_str() } else { "nihao" };
            assert_eq!(lossy(&s.act(Action::CommitRaw).commit), format!("{rest}iphone"), "{name}");
        }
    }
}

/// 乱序17's letters: a key is two initials or several finals, and a syllable taken leaves the keys as typed.
fn luan17(l: &Learner, fuzzy: &[Fuzzy], keys_shown: bool) -> Typist {
    l.letters(|p| {
        p.segmenter = Keys::Pinned(Box::new(ShuangpinSegmenter::new(scheme("LUAN17"), fuzzy, true, true)));
        p.spell = true;
        p.keys_shown = keys_shown;
        p.learn_to = l.learn_to("sp:Luan17");
    })
}

fn luan17_words() -> Lexicon {
    lexicon(
        &[
            ("花", -2.0, "hua"),
            ("哈", -3.0, "ha"),
            ("怕", -3.5, "pa"),
            ("你", -2.0, "ni"),
            ("日", -3.0, "ri"),
            ("好", -2.5, "hao"),
            ("跑", -3.5, "pao"),
            ("你好", -2.5, "ni hao"),
            ("啊", -2.0, "a"),
            ("恰", -3.0, "qia"),
            ("才", -2.0, "cai"),
            ("的", -1.0, "de"),
        ],
        &[],
    )
}

fn typed(s: &mut Typist, keys: &str) -> Snapshot {
    keys.chars().map(|c| s.key(c)).last().expect("a key")
}

// @Uat("SP-101")
#[test]
fn luan17_offers_the_syllables_two_keys_make_then_the_keys_initials_as_printed() {
    let l = Learner::new(luan17_words());
    let mut s = luan17(&l, &[], false);
    assert_eq!(bar(&typed(&mut s, "h")), ["h", "p", "H", "P"]);
    let hh = typed(&mut s, "h");
    assert_eq!(lossy(&hh.preedit), "hua");
    assert_eq!(bar(&hh), ["hua", "ha", "pa", "h", "p", "H", "P"]);
    let pa = take(&mut s, &hh, "pa");
    assert_eq!((shown(&pa), lossy(&pa.preedit).as_str(), bar(&pa).len()), (vec!["怕".to_string()], "pa", 0));
    for (keys, initials) in [("qh", "a qia q Q"), ("fl", "cai c f C F"), ("z", "zh"), ("s", "sh")] {
        s.act(Action::Reset);
        assert_eq!(bar(&typed(&mut s, keys)).join(" "), initials, "{keys}");
    }
}

// @Uat("SP-102")
#[test]
fn luan17s_initial_taken_keeps_the_next_key_its_final() {
    let mut s = luan17(&Learner::new(luan17_words()), &[], false);
    let page = typed(&mut s, "njhb");
    assert_eq!(
        (shown(&page)[0].as_str(), bar(&page)),
        ("你好", ["ni", "ri", "n", "r", "N", "R"].map(String::from).into())
    );
    let r = take(&mut s, &page, "r");
    assert_eq!((lossy(&r.preedit).as_str(), bar(&r)), ("ri hao", vec!["ri".to_string()]));
    let ri = take(&mut s, &r, "ri");
    assert_eq!(bar(&ri), ["hao", "pao", "h", "p", "H", "P"]);
    assert_eq!(lossy(&take(&mut s, &ri, "pao").preedit), "ri pao");
    // each one back, last first, no key deleted
    assert_eq!(lossy(&s.act(Action::Backspace).preedit), "ri hao");
    assert_eq!(bar(&s.act(Action::Backspace)), ["ri"]);
    let back = s.act(Action::Backspace);
    assert_eq!((lossy(&back.preedit), bar(&back)), ("ni hao".into(), bar(&page)));
    assert_eq!(lossy(&s.act(Action::Backspace).preedit), "ni h");
    // an initial alone at the end shows as taken, and binds the key typed next
    s.act(Action::Reset);
    let h = typed(&mut s, "h");
    assert_eq!(lossy(&take(&mut s, &h, "p").preedit), "p");
    assert_eq!(shown(&typed(&mut s, "h")), ["怕"]);
}

// @Uat("SP-103")
#[test]
fn luan17s_bar_and_what_is_taken_show_as_pinyin_where_keys_are_shown() {
    let mut s = luan17(&Learner::new(luan17_words()), &[], true);
    let page = typed(&mut s, "hhhb");
    assert!(lossy(&page.preedit) == "hh hb" && bar(&page)[..3] == ["hua", "ha", "pa"], "{:?}", bar(&page));
    assert_eq!(lossy(&take(&mut s, &page, "pa").preedit), "pa hb");
    assert_eq!(lossy(&s.act(Action::CommitRaw).commit), "hhhb", "Enter puts in the keys");
}

// @Uat("SP-104")
#[test]
fn luan17s_keys_learn_as_before_and_count_what_was_taken() {
    let l = Learner::new(luan17_words());
    let mut s = luan17(&l, &[], false);
    let page = typed(&mut s, "hh");
    take(&mut s, &page, "pa");
    s.first();
    assert!(l.whole().0.starts_with("sp:Luan17"), "{}", l.whole().0);
    // the reading first, then the one taken before
    assert_eq!(bar(&typed(&mut s, "hh"))[..3], ["hua", "pa", "ha"]);
}

#[test]
fn luan17s_take_undone_by_an_edit_of_its_keys_is_not_counted() {
    let mut s = luan17(&Learner::new(luan17_words()), &[], false);
    let before = bar(&typed(&mut s, "hh"));
    assert_eq!(before[..3], ["hua", "ha", "pa"]);
    let page = s.act(Action::Cursor(2));
    take(&mut s, &page, "pa");
    s.act(Action::Cursor(1));
    s.act(Action::Backspace);
    assert_eq!(lossy(&s.key('h').preedit), "hua");
    s.first();
    assert_eq!(bar(&typed(&mut s, "hh")), before);
}

#[test]
fn luan17s_take_undone_is_not_counted_for_another_at_its_place() {
    let l = Learner::new(luan17_words());
    let mut s = luan17(&l, &[], false);
    let taken = || l.commits().last().unwrap().takes.iter().map(|t| lossy(&t.syllable)).collect::<Vec<_>>();
    typed(&mut s, "hh");
    let page = s.act(Action::Cursor(2));
    take(&mut s, &page, "pa");
    s.act(Action::Cursor(1));
    s.act(Action::Backspace);
    let page = s.key('h');
    take(&mut s, &page, "hua");
    s.first();
    assert_eq!(taken(), ["hua"]);
    // a syllable over its initial: both stand
    let page = typed(&mut s, "njhb");
    let r = take(&mut s, &page, "r");
    take(&mut s, &r, "ri");
    s.first();
    assert_eq!(taken(), ["r", "ri"]);
}

#[test]
fn luan17s_syllable_taken_reads_its_fuzzy_partner_and_goes_with_an_edit_of_its_keys() {
    let words = lexicon(&[("金", -1.0, "jin"), ("经", -4.0, "jing"), ("能", -3.0, "neng")], &[]);
    let mut s = luan17(&Learner::new(words), &[Fuzzy::InIng], false);
    let page = typed(&mut s, "jy");
    let jing = take(&mut s, &page, "jing");
    let mut all = shown(&jing);
    all.sort();
    assert_eq!(all, ["经", "金"]);
    let mut s = luan17(&Learner::new(luan17_words()), &[], false);
    let page = typed(&mut s, "njhh");
    let n = take(&mut s, &page, "ni");
    take(&mut s, &n, "pa");
    s.act(Action::Cursor(4));
    // a key typed amid them: read anew, what is before kept
    let amid = s.key('b');
    assert!(
        lossy(&amid.preedit).starts_with("ni ") && !lossy(&amid.preedit).contains("pa"),
        "{}",
        lossy(&amid.preedit)
    );
    assert_eq!(lossy(&s.act(Action::Backspace).preedit), "ni hua");
}

#[test]
fn luan17s_letters_are_taken_one_by_one() {
    let mut s = luan17(&Learner::new(luan17_words()), &[], false);
    let page = typed(&mut s, "gdh");
    let g = take(&mut s, &page, "G");
    let d = take(&mut s, &g, "D");
    let p = take(&mut s, &d, "P");
    assert_eq!((shown(&p)[0].as_str(), bar(&p).len(), lossy(&p.preedit).as_str()), ("gdp", 0, "gdp"));
    assert_eq!(lossy(&s.key(' ').commit), "gdp");
    let page = typed(&mut s, "hh");
    take(&mut s, &page, "P");
    assert_eq!(lossy(&s.act(Action::CommitRaw).commit), "ph");
}
