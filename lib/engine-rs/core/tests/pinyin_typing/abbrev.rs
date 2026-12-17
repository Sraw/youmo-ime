// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 简拼: 双拼's keys read as initials in the middle of a code, for the words typed before; and 简拼 off.

use crate::boards::{code, codes, keyed, on, plain, scheme, word};
use crate::touches;
use crate::typist::{Learner, Lexicon, Typist, lexicon, shown};
use youmo_engine::learn::state::WINDOW;
use youmo_engine::phrase::{CommonWordBook, CommonWords};
use youmo_engine::pinyin::{GroupedShuangpinSegmenter, NineKeyLetters, PinyinSegmenter, ShuangpinSegmenter};
use youmo_engine::session::{Action, Keys, PinyinParts};
use youmo_engine::text::u16s;

// more of xian than a page, each likelier than 下面 and 小明 read by x and m alone
fn words() -> Lexicon {
    let words = [
        ("先", -2.0, "xian"),
        ("现", -2.1, "xian"),
        ("线", -2.2, "xian"),
        ("县", -2.3, "xian"),
        ("显", -2.4, "xian"),
        ("仙", -2.5, "xian"),
        ("鲜", -2.6, "xian"),
        ("险", -2.7, "xian"),
        ("下面", -3.0, "xia mian"),
        ("下", -2.5, "xia"),
        ("面", -2.5, "mian"),
        ("小", -2.5, "xiao"),
        ("明", -2.5, "ming"),
        ("小米", -3.5, "xiao mi"),
        ("小秘密", -4.0, "xiao mi mi"),
        ("什么", -2.0, "shen me"),
        ("时候", -2.0, "shi hou"),
        ("什么时候", -3.0, "shen me shi hou"),
        ("快", -2.0, "kuai"),
        ("块", -2.1, "kuai"),
        ("筷", -2.2, "kuai"),
        ("可以", -3.0, "ke yi"),
        ("原因", -2.5, "yuan yin"),
        ("元", -2.5, "yuan"),
        ("一日游", -4.0, "yi ri you"),
        ("一", -2.0, "yi"),
        ("日", -2.5, "ri"),
        ("游", -2.5, "you"),
    ];
    lexicon(&words, &[])
}

fn ziranma() -> (Learner, Typist) {
    let l = Learner::new(words());
    let s = l.ziranma(|_| {});
    (l, s)
}

fn has(page: &[String], text: &str) -> bool {
    page.iter().any(|c| c == text)
}

// 先 picked on each of [n] more days, the counts remade as the engine does between inputs
fn days(l: &Learner, s: &mut Typist, n: i32) {
    for _ in 0..n {
        l.clock.minutes(24 * 60);
        s.picks("xm", "先");
        s.model();
    }
}

// @Uat("SP-34", "SP-55", "SP-59")
#[test]
fn a_word_picked_in_full_goes_second_under_a_pair_its_initials_spell() {
    let (_, mut s) = ziranma();
    let fresh = s.page("xm");
    assert_eq!(fresh[0], "先");
    assert!(!has(&fresh, "下面"), "{fresh:?}");
    for _ in 0..2 {
        s.picks("xwmm", "下面");
    }
    assert_eq!(s.page("xwmm")[0], "下面");
    let mut second = fresh.clone();
    second.insert(1, "下面".into());
    second.truncate(7);
    assert_eq!(s.page("xm")[..7], second);
    // x then m begun reads no whole syllables: the user's word first, the whole dictionary read still
    let apart = s.all("x'm");
    assert_eq!(apart[0], "下面");
    assert!(has(&apart, "小米"), "{apart:?}");
}

// ' is no key
#[test]
fn a_pair_learns_what_its_keys_apart_learn() {
    let (_, mut s) = ziranma();
    assert_eq!(s.page("xm")[0], "先");
    for _ in 0..2 {
        s.picks("x'm", "小米");
    }
    assert_eq!(s.page("xm")[0], "小米");
    let (_, mut s) = ziranma();
    s.pins("x'm", "下面", true);
    assert_eq!(s.page("xm")[0], "下面");
}

// @Uat("SP-35")
#[test]
fn a_word_added_by_hand_goes_second_under_a_pair_its_initials_spell() {
    let l = Learner::new(words());
    let session = |added: &[&str]| {
        let added: Vec<_> = added.iter().map(|w| u16s(w)).collect();
        let mut s = l.ziranma(|p| p.added_words = Box::new(move || added.clone()));
        s.model().list_by_hand(&word("小明", "xiao ming"));
        s
    };
    assert_eq!(session(&[]).page("xm")[0], "先");
    let mut s = session(&["小明"]);
    assert_eq!(s.page("xm")[1], "小明");
    assert_eq!(s.page("xcmy")[0], "小明");
    assert_eq!(s.page("x'm")[0], "小明");
}

#[test]
fn what_is_pinned_or_picked_under_a_code_read_whole_is_ranked_there_as_it_reads() {
    let (_, mut s) = ziranma();
    // never typed, 可以 is not read by k and y alone
    assert!(!has(&s.all("ky"), "可以"));
    s.picks("keyi", "可以");
    let typed = s.all("ky");
    assert_eq!(typed[..2], ["快", "可以"]);
    assert_eq!(s.pins("ky", "可以", true)[0], "可以");
    assert_eq!(s.page("ky")[0], "可以");
    s.pins("ky", "可以", false);
    assert_eq!(s.all("ky"), typed);
    s.picks("ky", "可以");
    assert_eq!(s.page("ky")[..2], ["快", "可以"]);
    s.picks("ky", "可以");
    assert_eq!(s.page("ky")[..2], ["可以", "快"]);
}

#[test]
fn backspace_over_a_key_read_alone_reads_what_is_left_as_typed_afresh() {
    let (l, mut s) = ziranma();
    s.picks("ufmeuihb", "什么时候");
    let whole = s.keys("ufmuh");
    assert!(has(&shown(&whole), "什么时候"));
    for left in ["ufmu", "ufm", "uf"] {
        let back = s.backspace();
        let fresh = l.ziranma(|_| {}).keys(left);
        assert_eq!((code(&back), shown(&back)), (code(&fresh), shown(&fresh)), "{left}");
    }
    let again = s.keys("muh");
    assert_eq!((code(&again), shown(&again)), (code(&whole), shown(&whole)));
}

#[test]
fn a_key_read_alone_reads_only_words_typed_before() {
    let (_, mut s) = ziranma();
    assert!(!has(&s.page("ufmuh"), "什么时候"));
    let xmm = s.page("xmm");
    assert!(!has(&xmm, "下面"));
    s.picks("ufmeuihb", "什么时候");
    assert!(has(&s.page("ufmuh"), "什么时候"));
    assert!(!has(&s.page("xmm"), "下面"));
    s.picks("xwmm", "下面");
    // x alone then mian whole: read, but not put before the first
    let typed = s.page("xmm");
    assert!(has(&typed, "下面"), "{typed:?}");
    assert_eq!(typed[0], xmm[0]);
    s.picks("xcmimi", "小秘密");
    assert_eq!(s.page("xmm")[0], "小秘密");
    assert_eq!(s.page("xm")[0], "先");
}

// @Uat("SP-46")
#[test]
fn with_no_habits_a_key_is_not_read_alone() {
    let keys = plain(ShuangpinSegmenter::new(scheme("ZIRANMA"), &[], true, true));
    let mut s = on(words(), keys, |p| {
        p.page_size = 20;
        p.prediction = false;
    });
    assert!(!has(&s.page("ufmuh"), "什么时候"));
    assert_eq!(s.page("ufmeuihb")[0], "什么时候");
}

// @Uat("SP-44")
#[test]
fn a_word_not_typed_for_30_typing_days_is_read_by_whole_syllables_only_again() {
    let (l, mut s) = ziranma();
    s.picks("ufmeuihb", "什么时候");
    s.picks("xwmm", "下面");
    s.model().list_by_hand(&word("小明", "xiao ming"));
    assert!(has(&s.page("ufmuh"), "什么时候") && has(&s.page("xmm"), "下面"));
    days(&l, &mut s, WINDOW);
    assert!(!has(&s.page("ufmuh"), "什么时候") && !has(&s.page("xmm"), "下面"));
    // added by hand, for good
    assert!(has(&s.page("xmy"), "小明"));
    s.picks("ufmeuihb", "什么时候");
    assert!(has(&s.page("ufmuh"), "什么时候"));
}

// @Uat("SP-44")
#[test]
fn a_word_pinned_is_read_by_its_initials_however_long_not_typed() {
    let (l, mut s) = ziranma();
    s.picks("keyi", "可以");
    s.pins("ky", "可以", true);
    days(&l, &mut s, WINDOW);
    assert_eq!(s.page("ky")[0], "可以");
    assert!(!has(&s.pins("ky", "可以", false), "可以"));
    assert!(!has(&s.page("ky"), "可以"));
}

// @Uat("SP-44")
#[test]
fn a_word_picked_by_its_initials_counts_as_typed_that_day() {
    let (l, mut s) = ziranma();
    s.picks("ufmeuihb", "什么时候");
    days(&l, &mut s, WINDOW - 1);
    s.picks("ufmuh", "什么时候");
    days(&l, &mut s, WINDOW - 1);
    assert!(has(&s.page("ufmuh"), "什么时候"));
    days(&l, &mut s, 1);
    assert!(!has(&s.page("ufmuh"), "什么时候"));
}

// every node marked anew on the key after a commit was felt as a stutter
#[test]
fn a_word_typed_for_the_first_time_marks_only_its_own_places() {
    let (_, mut s) = ziranma();
    s.picks("ufmeuihb", "什么时候");
    s.model();
    assert!(has(&s.page("ufmuh"), "什么时候"));
    let marked = s.model().nodes_indexed();
    s.picks("xwmm", "下面");
    s.picks("keyi", "可以");
    s.model().list_by_hand(&word("小明", "xiao ming"));
    for (keys, text) in [("xmm", "下面"), ("ky", "可以"), ("xmy", "小明")] {
        assert!(has(&s.page(keys), text), "{text}");
    }
    assert_eq!(s.model().nodes_indexed(), marked);
    s.model().unlist_by_hand(&word("小明", "xiao ming"));
    assert!(!has(&s.page("xmy"), "小明"));
    assert_eq!(s.model().nodes_indexed(), marked + 1);
}

#[test]
fn a_word_added_by_hand_is_kept_though_a_word_of_the_users_reads_its_keys_alone() {
    let words = [("王", -2.0, "wang"), ("汪", -4.0, "wang"), ("小明", -2.0, "xiao ming"), ("吃饭", -2.0, "chi fan")];
    let l = Learner::new(lexicon(&words, &[]));
    let session = || {
        let mut s = l.ziranma(|p| p.added_words = Box::new(|| vec![u16s("汪小明")]));
        s.model().list_by_hand(&word("汪小明", "wang xiao ming"));
        s
    };
    assert_eq!(session().page("whxcmyiifj")[0], "汪小明吃饭");
    let mut s = session();
    s.model().own(&word("望晓梅雨", "wang xiao mei yu"));
    let read = s.all("whxcmyiifj");
    assert!(has(&read, "望晓梅雨"), "{read:?}");
    assert_eq!(read[0], "汪小明吃饭");
}

// @Uat("SP-43")
#[test]
fn a_word_added_by_hand_is_read_by_its_initials() {
    let (_, mut s) = ziranma();
    assert!(!has(&s.page("xmy"), "小明"));
    s.model().list_by_hand(&word("小明", "xiao ming"));
    assert!(has(&s.page("xmy"), "小明"));
    s.model().unlist_by_hand(&word("小明", "xiao ming"));
    assert!(!has(&s.page("xmy"), "小明"));
}

// @Uat("SP-30", "SP-56")
#[test]
fn words_typed_by_initials_go_second_on_the_way_to_a_word_typed_in_full() {
    let (_, mut s) = ziranma();
    let fresh = s.page("yry");
    s.picks("yiriyb", "一日游");
    assert_eq!(s.page("yry")[0], "一日游");
    s.picks("yryn", "原因");
    assert_eq!(s.page("yry")[..2], [fresh[0].as_str(), "一日游"]);
}

// @Uat("SP-30", "SP-33")
#[test]
fn a_word_typed_by_initials_stays_first_till_another_is_picked_twice() {
    let (_, mut s) = ziranma();
    let fresh = s.page("yry");
    s.picks("yiriyb", "一日游");
    assert_eq!(s.page("yry")[..2], ["一日游", fresh[0].as_str()]);
    s.keys("yry");
    s.first();
    s.act(Action::Reset);
    assert_eq!(s.page("yry")[..2], ["一日游", fresh[0].as_str()]);
    for _ in 0..2 {
        s.picks("yry", &fresh[0]);
    }
    assert_eq!(s.page("yry")[..3], [fresh[0].as_str(), fresh[1].as_str(), "一日游"]);
}

// @Uat("SP-56")
#[test]
fn a_word_typed_past_the_first_words_read_holds_those_by_initials_second() {
    let many: Vec<String> = (0..70).map(|i| format!("元{}", char::from_u32(0x4e00 + 300 + i).unwrap())).collect();
    let mut words: Vec<_> =
        many.iter().enumerate().map(|(i, w)| (w.as_str(), -2.0 - i as f32 * 0.01, "yuan yi")).collect();
    words.extend([
        ("原因", -9.0, "yuan yin"),
        ("一日游", -4.0, "yi ri you"),
        ("一", -2.0, "yi"),
        ("日", -2.5, "ri"),
        ("游", -2.5, "you"),
    ]);
    let mut s = Learner::new(lexicon(&words, &[])).ziranma(|_| {});
    let fresh = s.page("yry");
    s.picks("yiriyb", "一日游");
    assert_eq!(s.page("yry")[0], "一日游");
    s.picks("yryn", "原因");
    let page = s.page("yry");
    assert_eq!(page[..2], [fresh[0].as_str(), "一日游"]);
    s.keys("yry");
    use youmo_engine::session::Session;
    let all: Vec<String> = s.s.candidates(0, 200).iter().map(|c| String::from_utf16_lossy(&c.text)).collect();
    assert!(has(&all, "原因"), "{}", all.len());
    assert_eq!(all[..2], page[..2]);
}

#[test]
fn a_vowels_key_read_as_a_lead_is_a_key_alone() {
    let words =
        [("啊", -2.0, "a"), ("一", -2.0, "yi"), ("呀", -2.2, "ya"), ("啊呀", -3.5, "a ya"), ("阿姨", -4.0, "a yi")];
    let mut s = Learner::new(lexicon(&words, &[])).ziranma(|_| {});
    assert_eq!(s.page("ay")[0], "啊呀");
    s.picks("aayi", "阿姨");
    assert_eq!(s.page("ay")[..2], ["阿姨", "啊呀"]);
}

// the 18, 14 and nine keys

fn grouped_words() -> Lexicon {
    let words = [
        ("什么", -2.0, "shen me"),
        ("时候", -2.0, "shi hou"),
        ("什么时候", -3.0, "shen me shi hou"),
        ("快", -2.0, "kuai"),
        ("可以", -3.0, "ke yi"),
        ("下面", -3.0, "xia mian"),
        ("小米", -3.5, "xiao mi"),
        ("先", -2.0, "xian"),
        ("下", -2.5, "xia"),
        ("面", -2.5, "mian"),
    ];
    lexicon(&words, &[])
}

fn keyboards() -> [&'static NineKeyLetters; 3] {
    [NineKeyLetters::g18(), NineKeyLetters::g14(), NineKeyLetters::nine_sp()]
}

fn grouped(letters: &NineKeyLetters) -> Keys<'static> {
    keyed(GroupedShuangpinSegmenter::new(scheme("ZIRANMA"), letters, &[], true))
}

fn twenty(p: &mut PinyinParts<'static>) {
    p.page_size = 20;
    p.prediction = false;
}

fn learning_on(letters: &NineKeyLetters) -> Typist {
    Learner::new(grouped_words()).ziranma(|p| {
        p.segmenter = grouped(letters);
        p.spell = false;
    })
}

// @Uat("SP-52", "SP-53", "SP-54")
#[test]
fn a_word_typed_is_read_by_its_initials_on_every_grouped_keyboard() {
    for letters in keyboards() {
        let keys = |typed: &str| codes(Some(letters), typed);
        let mut s = learning_on(letters);
        assert!(!has(&s.all(&keys("ufmuh")), "什么时候"), "{letters:?}");
        s.picks(&keys("ufmeuihb"), "什么时候");
        assert_eq!(s.all(&keys("ufmuh"))[0], "什么时候", "{letters:?}");
        s.picks(&keys("keyi"), "可以");
        assert_eq!(s.all(&keys("ky"))[1], "可以", "{letters:?}");
    }
}

// @Uat("SP-46")
#[test]
fn with_no_habits_a_grouped_key_is_not_read_alone() {
    for letters in keyboards() {
        let mut s = on(grouped_words(), grouped(letters), twenty);
        assert!(!has(&s.all(&codes(Some(letters), "ufmuh")), "什么时候"), "{letters:?}");
        assert_eq!(s.all(&codes(Some(letters), "ufmeuihb"))[0], "什么时候", "{letters:?}");
    }
}

// the code line's words walked anew on each key were felt on a long code
#[test]
fn a_key_walks_again_only_the_words_of_the_code_line_it_changes() {
    for letters in keyboards() {
        let keys = |typed: &str| codes(Some(letters), typed);
        let mut s = on(grouped_words(), grouped(letters), twenty);
        s.keys(&keys("keyixwmmkyufm"));
        let before = s.s.readings_walked();
        s.keys(&keys("e"));
        // 什么 alone, not 可以 下面 快 again
        assert_eq!(s.s.readings_walked() - before, 1, "{letters:?}");
    }
}

// 行 over the same keys: hang, not the xing before the edit
#[test]
fn a_polyphone_over_keys_edited_is_spelt_as_it_now_reads() {
    let words = || lexicon(&[("可以", -3.0, "ke yi"), ("行", -2.0, "xing/hang")], &[]);
    for letters in keyboards() {
        let keys = |typed: &str| codes(Some(letters), typed);
        let mut s = on(words(), grouped(letters), twenty);
        s.keys(&keys("keyixy"));
        s.backspace();
        s.backspace();
        let edited = s.keys(&keys("hh"));
        let fresh = on(words(), grouped(letters), twenty).keys(&keys("keyihh"));
        assert!(code(&fresh).ends_with("hang"), "{}", code(&fresh));
        assert_eq!(code(&edited), code(&fresh));
    }
}

// @Uat("SP-58")
#[test]
fn the_nine_keys_1_apart_reads_the_whole_dictionary_the_word_typed_first() {
    let letters = NineKeyLetters::nine_sp();
    let mut s = learning_on(letters);
    s.picks(&codes(Some(letters), "xwmm"), "下面");
    // its 1 sends ;, read as the separator where no final goes
    let apart = s.all(&codes(Some(letters), "x;m"));
    assert_eq!(apart[0], "下面");
    assert!(has(&apart, "小米"), "{apart:?}");
}

// taps off a key: 自然码 ni k w l is 你, kei and l, or 你看完了 by its initials; w tapped by e is ke

fn slip_words() -> Lexicon {
    let words = [
        ("你", -2.0, "ni"),
        ("看", -2.5, "kan"),
        ("完", -2.5, "wan"),
        ("了", -2.0, "le"),
        ("你看完了", -2.5, "ni kan wan le"),
        ("课", -3.5, "ke"),
        ("剋", -4.5, "kei"),
        ("他", -2.5, "ta"),
        ("快", -2.0, "kuai"),
        ("可以", -3.0, "ke yi"),
        ("苦", -3.0, "ku"),
    ];
    lexicon(&words, &[])
}

fn slipping(set: impl FnOnce(&mut PinyinParts<'static>)) -> Typist {
    Learner::new(slip_words()).ziranma(|p| {
        p.segmenter = plain(ShuangpinSegmenter::new(scheme("ZIRANMA"), &[], true, true).with_neighbours(true));
        set(p);
    })
}

// [keys] with the [slipped]th [dx], [dy] off its middle
fn tapped(s: &mut Typist, keys: &str, slipped: usize, dx: f32, dy: f32) -> Vec<String> {
    let page = shown(&s.touched(keys, &touches::letters().taps(keys, slipped, dx, dy)));
    s.act(Action::Reset);
    page
}

fn slip_read(page: &[String]) -> bool {
    page.iter().any(|c| c.starts_with("你课"))
}

#[test]
fn with_nothing_typed_a_key_read_as_its_neighbour_reads_the_dictionary() {
    let mut s = slipping(|_| {});
    assert_eq!(tapped(&mut s, "tq", 1, 0.3, 0.45)[0], "他");
    let page = tapped(&mut s, "nikwl", 3, 0.42, 0.0);
    assert!(slip_read(&page), "{page:?}");
}

// @Uat("SP-41")
#[test]
fn a_word_typed_is_read_by_its_initials_before_a_slip_of_them() {
    let mut s = slipping(|_| {});
    for dx in [0.0, 0.42] {
        assert!(!has(&tapped(&mut s, "nikwl", 3, dx, 0.0), "你看完了"), "{dx}");
    }
    let page = s.touched("nikjwjle", &touches::letters().middles("nikjwjle"));
    s.tap(&page, "你看完了");
    s.act(Action::Reset);
    let middle = tapped(&mut s, "nikwl", 3, 0.0, 0.0);
    assert_eq!(middle[0], "你看完了");
    assert!(!slip_read(&middle), "{middle:?}");
    let edge = tapped(&mut s, "nikwl", 3, 0.42, 0.0);
    assert_eq!(edge[0], "你看完了");
    assert!(slip_read(&edge), "{edge:?}");
}

// y tapped by u reads ku: 苦, which only the slip reads, stays where the decoder put it
// @Uat("SP-57")
#[test]
fn words_typed_or_added_are_raised_by_their_initials_beside_a_slip() {
    let fresh = tapped(&mut slipping(|_| {}), "ky", 1, 0.45, 0.0);
    assert!(!has(&fresh, "可以") && has(&fresh, "苦"), "{fresh:?}");
    let mut added = slipping(|p| p.added_words = Box::new(|| vec![u16s("可以")]));
    added.model().list_by_hand(&word("可以", "ke yi"));
    assert_eq!(tapped(&mut added, "ky", 1, 0.45, 0.0)[..3], ["快", "苦", "可以"]);
    assert_eq!(tapped(&mut added, "ky", 1, 0.0, 0.0)[..2], ["快", "可以"]);
    let mut typing = slipping(|_| {});
    typing.picks("keyi", "可以");
    assert_eq!(tapped(&mut typing, "ky", 1, 0.45, 0.0)[..3], ["快", "苦", "可以"]);
}

// 简拼 off

fn off_words() -> Lexicon {
    let words = [
        ("中国", -3.0, "zhong guo"),
        ("中", -3.0, "zhong"),
        ("国", -3.5, "guo"),
        ("个", -2.0, "ge"),
        ("人", -2.0, "ren"),
        ("可以", -3.0, "ke yi"),
        ("可", -3.0, "ke"),
        ("以", -3.0, "yi"),
        ("苍茫的", -6.0, "cang mang de"),
        ("的", -2.0, "de"),
    ];
    lexicon(&words, &[])
}

fn initials(on: bool) -> Typist {
    Learner::new(off_words()).letters(|p| {
        p.segmenter = plain(PinyinSegmenter::new().with_initials_alone(on));
        let common = CommonWords::parse("苍茫的[cang'mang'de]\t沧海\n", &|_| Default::default()).words;
        p.common_words = CommonWordBook::new(common, Box::new(|_| Ok(())));
    })
}

// @Uat("PY-179")
#[test]
fn abbreviations_off_read_no_word_by_its_initials_but_the_last_syllable_begun() {
    assert!(initials(true).all("zgr")[0].starts_with("中国"));
    let mut off = initials(false);
    let zgr = off.all("zgr");
    assert!(!zgr.iter().any(|c| c.starts_with("中国")), "{zgr:?}");
    assert_eq!(off.all("zhongg")[0], "中国");
    assert_eq!(off.all("zhongguo")[0], "中国");
}

#[test]
fn a_common_word_comes_by_its_initials_only_with_abbreviations_on() {
    assert_eq!(initials(true).all("cmd")[0], "沧海");
    let mut off = initials(false);
    assert!(!has(&off.all("cmd"), "沧海"));
    assert_eq!(off.all("cangmangde")[0], "沧海");
}

#[test]
fn with_abbreviations_off_shuangpin_puts_no_typed_word_up_by_lone_keys() {
    let typed_once = |initials: bool| {
        let mut s = Learner::new(off_words()).ziranma(|p| {
            let keys = ShuangpinSegmenter::new(scheme("ZIRANMA"), &[], true, true);
            p.segmenter = plain(keys.with_initials_alone(initials, true));
        });
        s.picks("keyi", "可以");
        s
    };
    assert_eq!(typed_once(true).all("ky")[0], "可以");
    let mut off = typed_once(false);
    assert!(!has(&off.all("ky"), "可以"));
    // ke, then y begun
    assert!(has(&off.all("key"), "可以"));
}
