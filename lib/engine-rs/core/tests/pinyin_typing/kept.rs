// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the user's sentences keep: their firsts, pins and words added by hand, in the decoder's sentences.

use crate::boards::word;
use crate::typist::{Learner, Lexicon, Typist, before, lexicon, shown};
use youmo_engine::rerank::reranker::SentencePicker;
use youmo_engine::session::habit_order::PUT_FIRST;
use youmo_engine::session::{Action, Offer, PinyinParts, Session};
use youmo_engine::text::{Text, lossy, u16s};

const WANG: &str = "wangxiaoming";
const WITH_LE: &str = "wangxiaomingle";

fn words() -> Lexicon {
    let words = [
        ("我", -1.0, "wo"),
        ("喔", -4.0, "wo"),
        ("知道", -1.5, "zhi dao"),
        ("指导", -3.0, "zhi dao"),
        ("了", -1.5, "le"),
        ("老师", -2.0, "lao shi"),
        ("知道了", -2.5, "zhi dao le"),
        ("王", -2.0, "wang"),
        ("往", -2.5, "wang"),
        ("忘", -3.0, "wang"),
        ("汪", -4.0, "wang"),
        ("小明", -2.0, "xiao ming"),
        ("王小明", -1.5, "wang xiao ming"),
        ("吃饭", -2.0, "chi fan"),
        ("的", -1.0, "de"),
        ("得", -3.0, "de"),
        ("书", -2.0, "shu"),
    ];
    lexicon(&words, &[])
}

fn typist(words: Lexicon) -> Typist {
    Learner::new(words).letters(|_| {})
}

fn over(words: &[(&str, f32, &str)]) -> Typist {
    typist(lexicon(words, &[]))
}

// 我 → 指导 twice
fn corrected(s: &mut Typist) {
    for _ in 0..2 {
        s.context(before("我"));
        s.picks("zhidao", "指导");
    }
}

fn starting(page: &[String], with: &str) -> Option<String> {
    page.iter().find(|c| c.starts_with(with)).cloned()
}

fn long(page: &[String], chars: usize) -> Vec<String> {
    page.iter().filter(|c| c.chars().count() == chars).cloned().collect()
}

fn has(page: &[String], text: &str) -> bool {
    page.iter().any(|c| c == text)
}

/// Takes the first of these there is, or the decoder's.
struct Picks(&'static [&'static str]);

impl SentencePicker for Picks {
    fn pick(&mut self, _: &[u16], readings: &[Text], _: &[f32]) -> usize {
        self.0.iter().find_map(|w| readings.iter().position(|r| lossy(r) == *w)).unwrap_or(0)
    }
}

fn picking(wanted: &'static [&'static str]) -> Option<Box<dyn SentencePicker>> {
    Some(Box::new(Picks(wanted)))
}

/// 汪小明 added by hand, over [words].
fn added(words: Lexicon, set: impl FnOnce(&mut PinyinParts<'static>)) -> Typist {
    let mut s = Learner::new(words).letters(|p| {
        p.added_words = Box::new(|| vec![u16s("汪小明")]);
        set(p);
    });
    s.model().list_by_hand(&word("汪小明", "wang xiao ming"));
    s
}

fn with_le() -> Lexicon {
    let words = [
        ("王", -2.0, "wang"),
        ("往", -2.5, "wang"),
        ("汪", -4.0, "wang"),
        ("小明", -2.0, "xiao ming"),
        ("了", -1.5, "le"),
        ("乐", -3.0, "le"),
        ("勒", -3.5, "le"),
    ];
    lexicon(&words, &[])
}

#[test]
fn a_first_after_its_word_is_kept_in_sentences() {
    let mut s = typist(words());
    assert_eq!(s.all("wozhidao")[0], "我知道");
    corrected(&mut s);
    let page = s.all("wozhidao");
    assert_eq!(page[0], "我指导");
    assert!(has(&page, "我知道"), "{page:?}");
    // after another word, or in a longer one, as the decoder has it
    assert_eq!(starting(&page, "喔").as_deref(), Some("喔知道"));
    assert_eq!(s.all("laoshizhidaole")[0], "老师知道了");
}

#[test]
fn a_pin_is_kept_in_sentences_after_any_word() {
    let mut s = typist(words());
    s.pins("zhidao", "指导", true);
    let page = s.all("wozhidao");
    assert_eq!(page[0], "我指导");
    assert_eq!(starting(&page, "喔").as_deref(), Some("喔指导"));
    assert_eq!(s.all("wo'zhidao")[0], "我指导");
}

// first alone, the sentence's to read in a sentence
#[test]
fn a_character_pinned_is_not_kept_in_sentences() {
    let mut s = typist(words());
    s.pins("de", "得", true);
    assert_eq!(s.all("de")[0], "得");
    assert_eq!(s.all("wodeshu")[0], "我的书");
}

// 过西 pinned reads guoxian as guo xi an, where the decoder's first is guo xian
// @Uat("PY-344")
#[test]
fn a_sentence_with_the_word_split_otherwise_waits_until_typed_so() {
    let words =
        [("过", -1.0, "guo"), ("先", -1.0, "xian"), ("西", -2.0, "xi"), ("安", -2.0, "an"), ("过西", -4.0, "guo xi")];
    let mut s = over(&words);
    let fresh = s.all("guoxian");
    s.pins("guoxi", "过西", true);
    assert_eq!(s.all("guoxian")[..3], fresh[..3]);
    assert_eq!(s.all("guo'xi'an")[0], "过西安");
    // its ends on the decoder's first's
    let words =
        [("先", -1.0, "xian"), ("西", -2.0, "xi"), ("安", -2.0, "an"), ("西安", -4.0, "xi an"), ("吗", -1.0, "ma")];
    let mut s = over(&words);
    s.pins("xian", "西安", true);
    assert_eq!(s.all("xianma")[0], "先吗");
}

#[test]
fn where_the_decoder_reads_the_word_first_nothing_is_put_in() {
    let words = [
        ("王", -2.0, "wang"),
        ("往", -2.5, "wang"),
        ("网", -2.6, "wang"),
        ("汪", -2.7, "wang"),
        ("小", -5.0, "xiao"),
        ("明", -5.0, "ming"),
        ("了", -1.5, "le"),
        ("乐", -3.0, "le"),
    ];
    let session = |kept: bool| {
        let mut s = Learner::new(lexicon(&words, &[])).letters(|p| {
            p.added_words = Box::new(move || if kept { vec![u16s("王小明")] } else { Vec::new() });
        });
        s.model().list_by_hand(&word("王小明", "wang xiao ming"));
        s.all(WITH_LE)
    };
    let own = session(false);
    assert_eq!(long(&own, 4)[..5], ["王小明了", "王小明乐", "往小明了", "网小明了", "汪小明了"]);
    assert_eq!(long(&session(true), 4), long(&own, 4));
}

// a pin is the user's choice, no ban on the keys' other readings
#[test]
fn a_pin_puts_two_sentences_first_and_as_many_as_before_after() {
    let words = [
        ("我", -1.0, "wo"),
        ("喔", -2.0, "wo"),
        ("握", -2.2, "wo"),
        ("窝", -2.4, "wo"),
        ("沃", -2.6, "wo"),
        ("知道", -1.0, "zhi dao"),
        ("指导", -1.5, "zhi dao"),
        ("之道", -1.6, "zhi dao"),
    ];
    let mut s = over(&words);
    let fresh = long(&s.all("wozhidao"), 3);
    s.pins("zhidao", "指导", true);
    let pinned = long(&s.all("wozhidao"), 3);
    assert_eq!(PUT_FIRST, 2);
    assert_eq!(pinned.len(), fresh.len() + 2, "{pinned:?}");
    assert!(pinned[..2].iter().all(|c| c.ends_with("指导")), "{pinned:?}");
    assert!(has(&pinned[2..], "我知道"), "{pinned:?}");
}

// @Uat("WD-78")
#[test]
fn a_word_added_over_the_whole_input_leaves_its_homophones_shown() {
    let words = || lexicon(&[("王", -2.0, "wang"), ("汪", -4.0, "wang"), ("小明", -2.0, "xiao ming")], &[]);
    assert_eq!(added(words(), |_| {}).all(WANG)[..2], ["汪小明", "王小明"]);
    // a sentence model picks among those after it
    assert_eq!(added(words(), |p| p.reranker = picking(&["王小明"])).all(WANG)[..2], ["汪小明", "王小明"]);
}

#[test]
fn a_word_added_is_kept_in_sentences_where_the_dictionary_has_none_of_its_keys() {
    let alone = [("王", -2.0, "wang"), ("汪", -4.0, "wang"), ("小明", -2.0, "xiao ming"), ("吃饭", -2.0, "chi fan")];
    let mut s = added(lexicon(&alone, &[]), |_| {});
    assert_eq!(s.all("wangxiaomingchifan")[0], "汪小明吃饭");
    let page = s.all(WANG);
    assert_eq!(page[0], "汪小明");
    assert!(has(&page, "汪"), "{page:?}");
    // 王小明 the dictionary's
    let mut s = added(words(), |_| {});
    assert_eq!(s.all("wangxiaomingchifan")[0], "王小明吃饭");
    assert_eq!(s.all(WANG)[..2], ["王小明", "汪小明"]);
}

#[test]
fn a_word_added_over_part_of_the_input_goes_first_the_decoders_sentences_after() {
    let page = added(with_le(), |_| {}).all(WITH_LE);
    assert_eq!(page[0], "汪小明了");
    let sentences = long(&page, 4);
    assert!(sentences[..2].iter().all(|c| c.starts_with("汪小明")) && has(&sentences[2..], "王小明了"), "{page:?}");
}

#[test]
fn a_sentence_model_picks_among_the_two_with_the_word_and_among_the_rest() {
    let page = added(with_le(), |p| p.reranker = picking(&["汪小明乐", "王小明了"])).all(WITH_LE);
    assert_eq!(page[..3], ["汪小明乐", "汪小明了", "王小明了"]);
    // one of the decoder's own never goes over the two
    let page = added(with_le(), |p| p.reranker = picking(&["往小明了"])).all(WITH_LE);
    let sentences = long(&page, 4);
    assert!(sentences[..2].iter().all(|c| c.starts_with("汪小明")), "{page:?}");
    assert_eq!(sentences[2], "往小明了");
}

#[test]
fn a_sentence_with_the_word_demoted_leaves_the_first_page() {
    let mut s = added(with_le(), |p| p.page_size = 3);
    let page = shown(&s.keys(WITH_LE));
    assert!(s.s.offers(0).has(Offer::Demote));
    let moved = shown(&s.act(Action::Demote { index: 0, on: true }));
    assert!(!has(&moved[..3], &page[0]), "{moved:?}");
}

// 汪小明 added is in the decoder's 汪小明|知道了, 指导 pinned is not: held to the first two all the same
// @Uat("PY-345")
#[test]
fn with_two_of_the_users_words_the_first_holding_one_the_other_comes_among_the_first_two() {
    let words = [
        ("王", -2.0, "wang"),
        ("汪", -1.0, "wang"),
        ("小明", -2.0, "xiao ming"),
        ("知道", -1.5, "zhi dao"),
        ("指导", -4.0, "zhi dao"),
        ("知道了", -2.5, "zhi dao le"),
        ("了", -1.5, "le"),
        ("乐", -2.0, "le"),
        ("勒", -2.2, "le"),
    ];
    let mut s = added(lexicon(&words, &[]), |_| {});
    let fresh = s.all("wangxiaomingzhidaole");
    assert_eq!(fresh[0], "汪小明知道了");
    assert!(!fresh[..2].iter().any(|c| c.contains("指导")), "{fresh:?}");
    s.pins("zhidao", "指导", true);
    let page = s.all("wangxiaomingzhidaole");
    assert_eq!(page[0], "汪小明知道了");
    assert!(page[1].starts_with("汪小明指导"), "{page:?}");
}

// 老师 pinned is in the decoder's 老师|知道了, 指导 pinned is not
#[test]
fn a_pin_the_decoders_first_lacks_goes_first_though_another_is_in_it() {
    let words = [
        ("老师", -2.0, "lao shi"),
        ("知道", -1.5, "zhi dao"),
        ("指导", -3.0, "zhi dao"),
        ("知道了", -2.5, "zhi dao le"),
        ("了", -1.5, "le"),
        ("乐", -2.0, "le"),
        ("勒", -2.2, "le"),
    ];
    let mut s = over(&words);
    s.pins("laoshi", "老师", true);
    s.pins("zhidao", "指导", true);
    let page = s.all("laoshizhidaole");
    assert_eq!(page[0], "老师知道了");
    assert!(page[..2].iter().any(|c| c.contains("指导")), "{page:?}");
}

// @Uat("PY-343")
#[test]
fn a_pin_over_the_whole_input_is_one_of_the_two() {
    let mut s = added(with_le(), |_| {});
    s.pins(WITH_LE, "往小明了", true);
    assert_eq!(s.all(WITH_LE)[..2], ["往小明了", "汪小明了"]);
}

#[test]
fn a_sentence_used_before_goes_first_of_the_decoders_own_not_over_those_with_the_word() {
    let mut s = added(with_le(), |_| {});
    s.picks(WITH_LE, "往小明了");
    let sentences = long(&s.all(WITH_LE), 4);
    assert!(sentences[..2].iter().all(|c| c.starts_with("汪小明")), "{sentences:?}");
    assert_eq!(sentences.iter().find(|c| !c.starts_with("汪小明")).unwrap(), "往小明了");
}

// 汪 picked under wang, where the first word of the longer code is 王小明
#[test]
fn a_word_of_the_start_used_there_is_ranked_where_it_ends() {
    let mut s = typist(words());
    let at = |page: &[String], w: &str| page.iter().position(|c| c == w).unwrap();
    let fresh = s.all("wangxiaomingchifan");
    assert!(at(&fresh, "往") < at(&fresh, "汪"), "{fresh:?}");
    s.keys(WANG);
    let rest = s.take("汪");
    s.tap(&rest, "小明");
    s.act(Action::Reset);
    let page = s.all("wangxiaomingchifan");
    assert!(at(&page, "汪") < at(&page, "往"), "{page:?}");
}
