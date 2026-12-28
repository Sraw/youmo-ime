// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The bar of syllables over the grouped keys: its order, what is taken off it, the keys' own letters last, and 1 as
//! 微软's ing.

use crate::boards::{code, codes, first, nine, nine_on, on, scheme, shuangpin};
use crate::typist::{Learner, Lexicon, Typist, lexicon, shown, strings};
use std::collections::{BTreeMap, HashMap};
use youmo_engine::learn::record::kinds;
use youmo_engine::pinyin::{
    GroupedShuangpinSegmenter, Keyed, NineKeyLetters, Segmenter, T9Segmenter, place, syllables,
};
use youmo_engine::session::nine_keys::{Given, NineKeys};
use youmo_engine::session::{Action, Keys, Offer, PressedKeys, Session, Snapshot};
use youmo_engine::text::{Text, lossy, u16s};

fn letter_words() -> Lexicon {
    lexicon(
        &[("啊", -2.0, "a"), ("吧", -2.5, "ba"), ("才", -3.0, "cai"), ("你好", -2.5, "ni hao"), ("英", -3.0, "ying")],
        &[],
    )
}

fn spelt(keys: Keys<'static>) -> Typist {
    on(letter_words(), keys, |p| {
        p.spell = true;
        p.prediction = false;
    })
}

fn take(s: &mut Typist, mut shown: Snapshot, letters: &str) -> Snapshot {
    for l in letters.chars() {
        shown = s.bar(&shown, &format!("字母 {l}"));
    }
    shown
}

#[track_caller]
fn ends(s: &Snapshot, letters: &str) {
    let bar = strings(&s.syllables);
    assert_eq!(bar[bar.len() - letters.len()..].concat(), letters, "{bar:?}");
}

// @Uat("T9-112")
#[test]
fn the_nine_keys_letters_are_offered_last_and_taken_one_by_one() {
    let mut s = spelt(nine());
    let typed = s.keys("223");
    ends(&typed, "ABC");
    let bar = strings(&typed.syllables);
    let before = &bar[..bar.len() - 3];
    assert!(!before.iter().any(|t| t.len() == 1 && t.chars().all(char::is_uppercase)), "{bar:?}");
    // a screen reader says each as a letter, the syllables as they show
    let said = [before, &["字母 A", "字母 B", "字母 C"].map(String::from)].concat();
    assert_eq!(strings(&typed.syllables_said), said);
    let a = take(&mut s, typed, "A");
    ends(&a, "ABC");
    let b = take(&mut s, a, "B");
    ends(&b, "DEF");
    assert_ne!(first(&b), "ab", "3 is still any of its letters");
    let abd = take(&mut s, b, "D");
    assert_eq!(first(&abd), "abd");
    assert!(abd.syllables.is_empty());
    assert_eq!(lossy(&s.key(' ').commit), "abd");
}

// @Uat("T9-113")
#[test]
fn ing_and_vb_are_typed_a_letter_at_a_time() {
    let mut s = spelt(nine());
    let typed = s.keys("464");
    let ing = take(&mut s, typed, "ING");
    assert_eq!((first(&ing), code(&ing), s.raw()), ("ing".into(), "ing".into(), "ing".into()));
    let typed = s.keys("82");
    let vb = take(&mut s, typed, "VB");
    assert_eq!((first(&vb), lossy(&s.key(' ').commit)), ("vb".into(), "vb".into()));
}

// they are no word
// @Uat("T9-112")
#[test]
fn the_letters_spelt_offer_no_block_or_forget() {
    let mut s = Learner::new(letter_words()).nine_keys(|p| p.block = Some(Box::new(|_, _| {})));
    let typed = s.keys("223");
    let abd = take(&mut s, typed, "ABD");
    assert_eq!(first(&abd), "abd");
    let offers = s.s.offers(0);
    assert!(!offers.has(Offer::Block) && !offers.has(Offer::Forget));
}

// @Uat("T9-114")
#[test]
fn backspace_gives_a_letter_back_and_none_is_learned() {
    let l = Learner::new(letter_words());
    let nine_keys = || {
        let kind = l.nine_kind();
        let to = l.learn_to(&kind);
        l.nine_keys(move |p| p.learn_to = to)
    };
    let mut s = nine_keys();
    let typed = s.keys("22");
    take(&mut s, typed, "A");
    let back = s.backspace();
    ends(&back, "ABC");
    take(&mut s, back, "AB");
    assert_eq!(lossy(&s.key(' ').commit), "ab");
    // neither the bar's habit nor a word: the syllables first again
    let again = nine_keys().keys("22");
    assert_eq!(strings(&again.syllables)[0], "ba");
    assert!(!shown(&again).contains(&"ab".into()));
}

#[test]
fn letters_pressed_again_on_a_key_alone_are_no_letter_string() {
    let mut s = spelt(nine());
    s.key('2');
    let b = s.act(Action::Letter { letter: 'b' as u16, again: true, glided: false });
    assert_ne!(shown(&b).first().map(String::as_str), Some("b"));
}

// @Uat("PY-313")
#[test]
fn the_fourteen_keys_offer_their_letters_too() {
    let g14 = NineKeyLetters::g14();
    let mut s = spelt(nine_on(g14));
    let typed = s.keys(&codes(Some(g14), "u"));
    ends(&typed, "UI");
    take(&mut s, typed, "I");
    let typed = s.keys(&codes(Some(g14), "bg"));
    assert_eq!(first(&take(&mut s, typed, "NG")), "ing");
}

// @Uat("SP-100")
#[test]
fn shuangpins_nine_keys_take_letters_too() {
    let nine_sp = NineKeyLetters::nine_sp();
    let mut s = spelt(shuangpin("XIAOHE", Some(nine_sp), &[]));
    let typed = s.keys(&codes(Some(nine_sp), "abd"));
    assert_eq!(first(&take(&mut s, typed, "ABD")), "abd");
    assert_eq!(lossy(&s.key(' ').commit), "abd");
}

/// The bar's order alone, over the keys pressed and a habit made up.
struct Bar {
    segmenter: Box<dyn Keyed>,
    input: Text,
    pressed: PressedKeys,
    keys: NineKeys,
}

impl Bar {
    /// [input] of [segmenter]'s keys, those in [taps] tapped at their place.
    fn new(segmenter: impl Keyed + 'static, input: &[u16], taps: &[(usize, f32)]) -> Self {
        let letters = segmenter.letters().clone();
        let mut pressed = PressedKeys::default();
        for (k, &c) in input.iter().enumerate() {
            let tap = taps.iter().find(|t| t.0 == k).map_or(f32::NAN, |t| t.1);
            pressed.insert(k, &[c], false, tap, Some(&input[..k]), Some(&letters), None);
        }
        Bar { segmenter: Box::new(segmenter), input: input.to_vec(), pressed, keys: NineKeys::new(&letters) }
    }

    // [taken]: how often each syllable was taken for some digits
    fn offer(&mut self, words: Lexicon, taken: &BTreeMap<&str, (&str, i32)>) -> Vec<String> {
        let graph = self.segmenter.segment_touched(&self.input, None, None);
        let habit = |digits: &[u16]| -> HashMap<Text, i32> {
            taken.get(lossy(digits).as_str()).map(|(s, n)| (u16s(s), *n)).into_iter().collect()
        };
        self.keys.offer(&self.input, 0, &graph, &self.pressed, &*self.segmenter, &habit, words.data, &[]);
        strings(&self.keys.offered)
    }

    fn offered(mut self, words: Lexicon) -> Vec<String> {
        self.offer(words, &BTreeMap::new())
    }
}

fn digits(typed: &str) -> Bar {
    Bar::new(T9Segmenter::new(&[], false, NineKeyLetters::standard(), false), &u16s(typed), &[])
}

// the bar for [typed], [best] the best reading's first syllable
fn bar_of(
    words: Lexicon,
    typed: &str,
    taken: &[(&'static str, (&'static str, i32))],
    best: Option<&str>,
) -> Vec<String> {
    let mut bar = digits(typed);
    if let Some(b) = best {
        bar.keys.note(0, &[b.len()], &[syllables().id(b)]);
    }
    bar.offer(words, &taken.iter().copied().collect())
}

/// Digits, the syllable taken for them off the bar, how often.
type Takes = &'static [(&'static str, (&'static str, i32))];

// 646 reads min and nin, 您 the commoner
fn nin_min() -> Lexicon {
    lexicon(&[("您", -2.0, "nin"), ("民", -3.0, "min")], &[])
}

#[test]
fn the_best_readings_syllable_goes_first_then_of_a_length_the_most_taken() {
    let rows: [(&str, Takes, _, _); 5] = [
        ("the commoner", &[], None, ["nin", "min"]),
        ("the one taken", &[("646", ("min", 2))], None, ["min", "nin"]),
        ("the best reading's over it", &[("646", ("min", 2))], Some("nin"), ["nin", "min"]),
        ("the best reading's over the commoner", &[], Some("min"), ["min", "nin"]),
        ("taken for other digits", &[("64", ("min", 2))], None, ["nin", "min"]),
    ];
    for (why, taken, best, want) in rows {
        let bar = bar_of(nin_min(), "646", taken, best);
        assert_eq!(bar.into_iter().filter(|s| s.len() == 3).collect::<Vec<_>>(), want, "{why}");
    }
}

// 94664 reads zhong and xiong whole, xin and yin on three keys, xi, yi and zi on two; 一 the commonest
fn zhong_xiong() -> Lexicon {
    let words = [
        ("中", -3.0, "zhong"),
        ("兄", -4.0, "xiong"),
        ("新", -2.2, "xin"),
        ("音", -2.8, "yin"),
        ("一", -1.0, "yi"),
        ("西", -2.0, "xi"),
        ("字", -2.5, "zi"),
    ];
    lexicon(&words, &[])
}

#[test]
fn the_longer_syllables_go_before_the_shorter_whatever_was_taken_or_is_commoner() {
    let rows: [(&str, Takes, _, &str); 4] = [
        ("by length, then the commoner", &[], None, "zhong xiong xin yin yi xi zi"),
        ("taken 5 times: first of its length", &[("94", ("zi", 5))], None, "zhong xiong xin yin zi yi xi"),
        ("taken for all five", &[("94664", ("xiong", 1))], None, "xiong zhong xin yin yi xi zi"),
        ("the best reading's shorter leads", &[], Some("xi"), "xi zhong xiong xin yin yi zi"),
    ];
    for (why, taken, best, want) in rows {
        let bar = bar_of(zhong_xiong(), "94664", taken, best);
        let whole = bar.into_iter().filter(|s| s.len() > 1).collect::<Vec<_>>();
        assert_eq!(whole.join(" "), want, "{why}");
    }
}

#[test]
fn the_first_keys_initials_then_its_letters_come_last() {
    let bar = bar_of(zhong_xiong(), "94664", &[], None);
    let single = bar.iter().position(|s| s.len() == 1).expect("a letter");
    let (initials, own) = bar[single..].split_at(bar.len() - single - 4);
    assert!(!initials.is_empty() && initials.iter().all(|i| "wxyz".contains(i.as_str())), "{bar:?}");
    assert_eq!(own, ["W", "X", "Y", "Z"]);
}

fn fourteen(typed: &str, taps: &[(usize, f32)]) -> Bar {
    let g14 = NineKeyLetters::g14();
    Bar::new(T9Segmenter::new(&[], false, g14, false), &g14.typings(&u16s(typed))[0], taps)
}

// BN UI BN is nin or bin, not min: M is a key of its own
#[test]
fn on_the_fourteen_keys_a_syllable_is_taken_for_its_keys_and_given_back() {
    let mut bar = fourteen("nin", &[]);
    let typed = bar.input.clone();
    let offered = bar.offer(nin_min(), &BTreeMap::new());
    assert_eq!(offered[0], "nin");
    assert!(offered.contains(&"bin".into()) && !offered.contains(&"min".into()), "{offered:?}");
    assert_eq!(offered[offered.len() - 4..], ["b", "n", "B", "N"]);
    let (id, cursor) = (bar.keys.id, bar.input.len());
    let at = bar.keys.take(&mut bar.input, 0, id, cursor, &mut bar.pressed, &*bar.segmenter);
    assert_eq!((lossy(&bar.input).as_str(), at), ("nin'", Some(4)));
    let given = bar.keys.give_back(&mut bar.input, 0, 4, &mut bar.pressed);
    assert_eq!(given, Some(Given { at: 0, had: 4, keys: 3, swapped: false }));
    assert_eq!(bar.input, typed);
}

fn only(bar: Vec<String>, of: [&str; 2]) -> Vec<String> {
    bar.into_iter().filter(|s| of.contains(&s.as_str())).collect()
}

#[test]
fn a_syllable_a_tap_goes_clearly_against_comes_after_the_rest() {
    let tapped = |at: f32| only(fourteen("nin", &[(0, at)]).offered(nin_min()), ["nin", "bin"]);
    for at in [f32::NAN, 7.0 / 16.0, 0.5, 9.0 / 16.0, 0.75] {
        assert_eq!(tapped(at), ["nin", "bin"], "{at}");
    }
    for at in [0.25, 0.0] {
        assert_eq!(tapped(at), ["bin", "nin"], "{at}");
    }
}

// a layout's own key of two rows, pq over rs: a tap low on its left is r's
#[test]
fn a_tap_across_and_down_a_layouts_own_key_weighs_the_letter_tapped_on() {
    let groups = ["qw", "er", "ty", "ui", "op", "as", "df", "gh", "jk", "l", "zx", "cv", "bn", "m", "pq rs"];
    let letters = NineKeyLetters::custom(&groups);
    let t9 = || T9Segmenter::new(&[], false, &letters, false);
    // the second of s's keys, pq rs
    let input = [*letters.keys_of('s' as u16).last().unwrap(), letters.key('i' as u16)];
    let words = || lexicon(&[("皮", -2.0, "pi"), ("日", -3.0, "ri")], &[]);
    let bar = |tap| only(Bar::new(t9(), &input, &[(0, tap)]).offered(words()), ["pi", "ri"]);
    let low = place(0.125, 0.875);
    assert_eq!(bar(f32::NAN), ["pi", "ri"]);
    assert_eq!(bar(place(0.125, 0.125)), ["pi", "ri"]);
    assert_eq!(bar(low), ["ri", "pi"]);
    let graph = t9().segment_touched(&input, Some(&[low, f32::NAN]), None);
    let against = |spelling: &str| {
        let of = syllables().id(spelling);
        (0..graph.edge_count())
            .flat_map(|e| (0..graph.matches(e).len()).map(move |i| (e, i)))
            .find(|&(e, i)| graph.matches(e).syllables[i] == of)
            .map(|(e, i)| graph.against(e, i))
            .expect("an edge")
    };
    assert_eq!(against("ri"), 0.0);
    assert!(against("pi") > 0.5);
}

#[test]
fn a_tap_is_weighed_only_against_the_syllables_own_presses() {
    let words = || lexicon(&[("中", -2.0, "zhong"), ("吃", -3.0, "chi")], &[]);
    let g18 = NineKeyLetters::g18();
    let typed = u16s(&codes(Some(g18), "vsii"));
    // 双拼's zhong is 2 keys and 5 letters, chi's IO after it tapped on i's side
    let eighteen = |taps: &[(usize, f32)]| {
        Bar::new(GroupedShuangpinSegmenter::new(scheme("ZIRANMA"), g18, &[], true), &typed, taps).offered(words())
    };
    let untapped = eighteen(&[]);
    assert!(untapped.contains(&"zhong".into()), "{untapped:?}");
    assert_eq!(eighteen(&[(2, 0.0)]), untapped);
    // on the 14 keys zhong is 5, chi's CV after it tapped on v's side
    let untapped = fourteen("zhongchi", &[]).offered(words());
    assert!(untapped.contains(&"zhong".into()), "{untapped:?}");
    assert_eq!(fourteen("zhongchi", &[(5, 1.0)]).offered(words()), untapped);
}

// 自然码's hao is H K, han H J: on a key of both, the end tapped says which
// @Uat("SP-126")
#[test]
fn a_tap_on_shuangpins_groups_is_weighed_by_the_schemes_letters() {
    let words = || lexicon(&[("好", -2.0, "hao"), ("汉", -3.0, "han")], &[]);
    let own = NineKeyLetters::custom(&["qwe", "rty", "uio", "pas", "dfg", "h", "jk", "lzx", "cvb", "nm"]);
    for (keys, middle, left) in
        [(&own, place(0.5, 0.5), place(0.0, 0.5)), (NineKeyLetters::g14(), 0.5, 0.0), (NineKeyLetters::g18(), 0.5, 0.0)]
    {
        let typed = [keys.key('h' as u16), keys.key('j' as u16)];
        let bar = |tap| {
            let s = GroupedShuangpinSegmenter::new(scheme("ZIRANMA"), keys, &[], true);
            only(Bar::new(s, &typed, &[(1, tap)]).offered(words()), ["hao", "han"])
        };
        assert_eq!(bar(middle), ["hao", "han"], "{}", keys.tag());
        assert_eq!(bar(left), ["han", "hao"], "{}", keys.tag());
    }
}

// üe typed ue (L UI ER): UI tapped on i's side goes against lve as against u
#[test]
fn a_tap_on_the_u_of_ue_is_weighed_as_on_u() {
    let lve = || lexicon(&[("略", -2.0, "lve"), ("列", -3.0, "lie")], &[]);
    let bar = |taps: &[(usize, f32)]| only(fourteen("lue", taps).offered(lve()), ["lve", "lie"]);
    assert_eq!(bar(&[]), ["lve", "lie"]);
    assert_eq!(bar(&[(1, 1.0)]), ["lie", "lve"]);
}

fn ing_words() -> Lexicon {
    lexicon(&[("应", -2.0, "ying"), ("一", -2.0, "yi"), ("你", -2.0, "ni")], &[])
}

fn shuangpin_nine(scheme: &str) -> Typist {
    on(ing_words(), shuangpin(scheme, Some(NineKeyLetters::nine_sp()), &[]), |p| {
        p.spell = true;
        p.prediction = false;
    })
}

// 1 as the keyboard sends it on 微软's keys while typing
const ONE: char = '\u{F8FC}';

fn nine_sp(typed: &str) -> String {
    typed.split('1').map(|t| codes(Some(NineKeyLetters::nine_sp()), t)).collect::<Vec<_>>().join(&ONE.to_string())
}

fn offers_ying(s: &Snapshot) -> bool {
    strings(&s.syllables).contains(&"ying".into())
}

#[test]
fn on_microsofts_nine_keys_1_after_an_initial_is_ing() {
    let mut s = shuangpin_nine("MICROSOFT");
    let typed = s.keys(&nine_sp("y1"));
    assert_eq!(first(&typed), "应");
    assert!(offers_ying(&typed) && !code(&typed).contains('\''), "{}", code(&typed));
    // its initial back, then 1 again
    assert!(!offers_ying(&s.backspace()));
    assert_eq!(first(&s.key(ONE)), "应");
}

#[test]
fn where_an_initial_goes_1_separates() {
    let mut s = shuangpin_nine("MICROSOFT");
    assert_eq!(first(&s.keys(&nine_sp("yi1"))), "一");
    // an initial again after it, and 1 its ing
    assert_eq!(first(&s.keys(&nine_sp("y1"))), "一应");
}

#[test]
fn an_initial_taken_binds_1_as_its_final() {
    let mut s = shuangpin_nine("MICROSOFT");
    let typed = s.keys(&nine_sp("y"));
    assert_eq!(code(&s.bar(&typed, "y")), "y");
    assert_eq!(first(&s.key(ONE)), "应");
}

// 自然码's ing is y: its keyboard sends 1 as the separator
#[test]
fn other_schemes_have_no_ing_on_1() {
    let mut s = shuangpin_nine("ZIRANMA");
    s.keys(&nine_sp("y"));
    let cut = s.key('\'');
    assert!(!offers_ying(&cut));
    assert_eq!(code(&cut), "y'");
    assert_eq!(first(&s.keys(&nine_sp("yi"))), "一一");
    assert_eq!(s.raw(), "yyi");
}

// 4 (GHI) then 1: g;, h; and i; are no syllables
#[test]
fn where_1_makes_no_syllable_with_the_key_or_the_initial_taken_it_separates() {
    let mut s = shuangpin_nine("MICROSOFT");
    s.keys(&nine_sp("g1"));
    assert!(!s.raw().contains(';'));
    let typed = s.keys(&nine_sp("g"));
    s.bar(&typed, "g");
    s.key(ONE);
    assert!(!s.raw().contains(';'));
}

// the record files what was learned under the tag the nine keys had with ; on 5
#[test]
fn shuangpins_nine_keys_file_under_the_tag_they_had() {
    let old = "abc,def,ghi,jkl;,mno,pqrs,tuv,wxyz";
    let nine_sp = NineKeyLetters::nine_sp();
    assert_eq!(nine_sp.tag(), old);
    assert_eq!(lossy(nine_sp.letters(0xF8F7)), "jkl");
    assert_eq!(nine_sp.key(';' as u16), ONE as u16);
    assert_eq!(codes(Some(nine_sp), "adgjmptw"), "\u{F8F4}\u{F8F5}\u{F8F6}\u{F8F7}\u{F8F8}\u{F8F9}\u{F8FA}\u{F8FB}");
    assert!(!nine_sp.is_code(0xF8FD));
    assert_eq!(lossy(&kinds::shuangpin_keys(&u16s("ms"), &u16s(&nine_sp.tag()))), format!("spk:ms:{old}"));
}
