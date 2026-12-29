// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What typing shows and commits, the text before it is read after, the pages, and the keys that are the app's.

use crate::typist::{Learner, Lexicon, Typist, before, few_words, lexicon, shown};
use std::cell::RefCell;
use std::rc::Rc;
use youmo_engine::learn::{Code, Row, Words};
use youmo_engine::phrase::{CustomPhrases, PhraseBook};
use youmo_engine::pinyin::{Fuzzy, PinyinSegmenter, ShuangpinScheme, ShuangpinSegmenter};
use youmo_engine::rerank::SentencePicker;
use youmo_engine::session::{Action, Context, Keys, Offer, PinyinParts, Session};
use youmo_engine::text::{Text, lossy, u16s};

fn typing() -> Typist {
    sized(20)
}

fn sized(page_size: usize) -> Typist {
    Learner::new(few_words()).letters(|p| p.page_size = page_size)
}

fn microsoft(l: &Learner) -> Typist {
    l.letters(|p| {
        let scheme = ShuangpinScheme::named("MICROSOFT").unwrap();
        p.segmenter = Keys::Plain(Box::new(ShuangpinSegmenter::new(scheme, &[], true, true)));
        p.spell = true;
    })
}

fn context(s: &mut Typist, text: &str) {
    s.act(Action::Context(Context::of(u16s(text))));
}

fn committed(s: &mut Typist, keys: &str) -> String {
    s.keys(keys);
    s.first()
}

// 再 is first after 我, 在 in an empty field
fn zai(s: &mut Typist) -> String {
    let page = s.keys("zai");
    s.act(Action::Reset);
    shown(&page)[0].clone()
}

type Pick = Box<dyn Fn(&[Text]) -> usize>;

// a reranker that keeps the texts it was told are before, and picks as [pick] says
struct Picker {
    told: Rc<RefCell<Vec<String>>>,
    read: Rc<RefCell<Vec<String>>>,
    pick: Pick,
}

impl SentencePicker for Picker {
    fn pick(&mut self, context: &[u16], readings: &[Text], scores: &[f32]) -> usize {
        assert_eq!(readings.len(), scores.len());
        self.told.borrow_mut().push(lossy(context));
        (self.pick)(readings)
    }

    fn prewarm(&mut self, context: &[u16]) {
        self.read.borrow_mut().push(lossy(context));
    }
}

struct Told(Rc<RefCell<Vec<String>>>);

impl Told {
    fn last(&self) -> String {
        self.0.borrow().last().expect("told").clone()
    }

    fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.0.borrow_mut())
    }
}

fn reranked(p: &mut PinyinParts, pick: impl Fn(&[Text]) -> usize + 'static) -> Told {
    let told = Rc::new(RefCell::new(Vec::new()));
    p.reranker = Some(Box::new(Picker { told: told.clone(), read: Rc::default(), pick: Box::new(pick) }));
    Told(told)
}

fn telling(l: &Learner, pick: impl Fn(&[Text]) -> usize + 'static) -> (Typist, Told) {
    let mut told = None;
    let s = l.letters(|p| told = Some(reranked(p, pick)));
    (s, told.unwrap())
}

#[test]
fn the_whole_input_is_read_first_keys_handed_over_together_as_one_by_one() {
    let mut s = typing();
    let page = s.keys("nihaoma");
    assert_eq!((shown(&page)[0].as_str(), lossy(&page.preedit), page.commit.len()), ("你好吗", "ni hao ma".into(), 0));
    assert!(page.handled && !page.predicting);
    let (mut each, mut at_once) = (typing(), typing());
    for keys in ["nihao", "xi'an"] {
        assert_eq!(at_once.s.type_all(&u16s(keys)), each.keys(keys));
        assert_eq!(at_once.act(Action::Select(0)), each.act(Action::Select(0)));
    }
}

/// The reranker's choice is the same whether the keys before it were read in between or not.
#[test]
fn keys_handed_over_together_are_reranked_as_typed_one_by_one() {
    let picked = |together: bool| {
        let l = Learner::new(few_words());
        let seen = Rc::new(RefCell::new(Vec::new()));
        let to = seen.clone();
        let (mut s, told) = telling(&l, move |readings| {
            *to.borrow_mut() = readings.to_vec();
            readings.len() - 1
        });
        let page = if together { s.s.type_all(&u16s("nizai")) } else { s.keys("nizai") };
        (page, seen.take(), told.last())
    };
    assert_eq!(picked(true), picked(false));
}

fn predicting(l: Lexicon) -> Typist {
    Learner::new(l).letters(|p| p.prediction = true)
}

#[test]
fn committing_everything_offers_what_follows() {
    let mut s = predicting(few_words());
    s.keys("wo");
    let page = s.act(Action::Select(0));
    assert_eq!((lossy(&page.commit), page.preedit.len(), page.predicting), ("我".into(), 0, true));
    assert_eq!(shown(&page), ["再"]);
    let next = s.act(Action::Select(0));
    assert_eq!((lossy(&next.commit), shown(&next)), ("再".into(), vec!["见".to_string()]));
    // switched off: nothing is offered
    let mut s = typing();
    s.keys("wo");
    let page = s.act(Action::Select(0));
    assert!(!page.predicting && page.candidates.is_empty());
}

/// 拟再 as a compiled word pack has it: a word with nothing seen after it.
#[test]
fn a_word_nothing_was_seen_after_offers_what_follows_its_end() {
    let l = lexicon(&[("再", -2.5, "zai"), ("见", -3.0, "jian"), ("拟再", -2.0, "ni zai")], &[("再", "见", -0.5)]);
    let mut s = predicting(l);
    s.keys("nizai");
    let page = s.take("拟再");
    assert_eq!((page.predicting, shown(&page)), (true, vec!["见".to_string()]));
}

#[test]
fn text_is_read_after_what_was_committed_until_the_context_ends() {
    let mut s = typing();
    assert_eq!(zai(&mut s), "在");
    committed(&mut s, "wo");
    assert_eq!(shown(&s.keys("zai"))[0], "再");
    s.act(Action::Reset);
    assert_eq!(zai(&mut s), "在");
    // a key the app took
    committed(&mut s, "wo");
    s.s.passed_on();
    assert_eq!(zai(&mut s), "在");
    // the app's Backspace erased 我, learning or not
    for learning in [false, true] {
        s.s.set_learning(learning);
        committed(&mut s, "wo");
        assert!(!s.act(Action::Backspace).handled);
        assert_eq!(zai(&mut s), "在", "learning {learning}");
        committed(&mut s, "wo");
        assert_eq!(zai(&mut s), "再", "learning {learning}");
    }
    // 再 of 我再 erased: 我 is left
    committed(&mut s, "wo");
    committed(&mut s, "zai");
    s.act(Action::Backspace);
    assert_eq!(zai(&mut s), "再");
}

/// 𠀀 after 我: a Backspace takes both halves, and no lone surrogate is left to end the context.
#[test]
fn a_character_past_the_first_plane_is_erased_whole() {
    let l = lexicon(
        &[("我", -2.0, "wo"), ("𠀀", -2.0, "ke"), ("在", -2.0, "zai"), ("再", -2.5, "zai")],
        &[("我", "再", -0.5)],
    );
    let mut s = Learner::new(l).letters(|_| {});
    committed(&mut s, "wo");
    assert_eq!(committed(&mut s, "ke"), "𠀀");
    s.act(Action::Backspace);
    assert_eq!(zai(&mut s), "再");
}

#[test]
fn the_fields_text_is_what_is_typed_reads_after() {
    let mut s = predicting(few_words());
    // nothing is offered for it, as after a commit
    assert!(s.act(Action::Context(Context::of(u16s("他说我")))).candidates.is_empty());
    assert_eq!(zai(&mut s), "再");
    for (text, then_reset, first) in [("我", false, "再"), ("我 ", false, "在"), ("我", true, "在")] {
        context(&mut s, text);
        if then_reset {
            s.act(Action::Reset);
        }
        assert_eq!(zai(&mut s), first, "{text:?}, reset {then_reset}");
    }
}

#[test]
fn what_the_reranker_picks_goes_first_after_what_was_committed() {
    let l = Learner::new(few_words());
    let plain = shown(&l.letters(|_| {}).keys("nizai"));
    let (mut s, told) = telling(&l, |readings| readings.len() - 1);
    let sentences: Vec<String> = plain.iter().take_while(|t| t.chars().count() == 2).cloned().collect();
    let n = sentences.len();
    assert!(n > 1);
    let page = shown(&s.keys("nizai"));
    assert_eq!(page[0], sentences[n - 1]);
    assert_eq!(page[1..n], sentences[..n - 1]);
    assert_eq!(page[n..], plain[n..]);
    assert_eq!(told.take(), [""; 5]);
    // what follows reads after it and the piece picked
    assert_eq!(s.first(), sentences[n - 1]);
    s.keys("nizai");
    assert_eq!(told.take(), vec![sentences[n - 1].clone(); 5]);
    s.take("拟");
    assert_eq!(told.last(), format!("{}拟", sentences[n - 1]));
    s.act(Action::Reset);
    told.take();
    s.keys("ni");
    assert_eq!(told.take(), ["", ""]);
}

#[test]
fn what_the_reranker_put_first_is_used_as_shown_and_twice_the_users_word() {
    let l = Learner::new(few_words());
    let chosen: Rc<RefCell<Option<Text>>> = Rc::default();
    let pick = chosen.clone();
    let (mut s, _told) = telling(&l, move |readings| {
        let at = pick.borrow().as_ref().and_then(|c| readings.iter().position(|r| r == c));
        at.unwrap_or(readings.len() - 1)
    });
    assert_eq!(shown(&s.keys("nizai"))[1], "你在");
    s.act(Action::Select(1));
    let picked = shown(&s.keys("nizai"))[0].clone();
    *chosen.borrow_mut() = Some(u16s(&picked));
    for _ in 0..2 {
        assert_eq!(s.first(), picked);
        s.act(Action::Reset);
        s.keys("nizai");
    }
    // no correction: the first shown was put in
    assert_eq!(l.corrections("qp", "nizai", &picked, "ni zai"), 0);
    assert!(s.model().own_words().iter().any(|(e, _)| lossy(&e.text) == picked));
    // without the reranker the decoder's first stays first, the text used there next
    assert_eq!(shown(&l.letters(|_| {}).keys("nizai"))[1], picked);
}

#[test]
fn the_fields_text_ending_with_what_was_committed_keeps_the_context_committed() {
    let (mut s, told) = telling(&Learner::new(few_words()), |_| 0);
    let after = |s: &mut Typist, text: &str| {
        context(s, text);
        s.keys("zai");
        told.last()
    };
    committed(&mut s, "wo");
    assert_eq!(after(&mut s, "他说我"), "我");
    s.act(Action::Reset);
    assert_eq!(after(&mut s, "他说你"), "他说你");
    s.act(Action::Reset);
    // more committed than the host reads of the text: its text ends what was
    let long = "我".repeat(70);
    after(&mut s, &long);
    assert_eq!(s.first(), "再");
    let tail = format!("{}再", "我".repeat(63));
    assert_eq!(after(&mut s, &tail), format!("{long}再"));
    assert_eq!(after(&mut s, "他说再"), "他说再");
}

fn pairs(l: &Learner) -> Vec<String> {
    let log = l.log.lock().unwrap();
    let mut all: Vec<String> = log.state().pairs.keys().map(|p| lossy(&p.prev) + &lossy(&p.next)).collect();
    all.sort();
    all
}

#[test]
fn a_pick_is_learned_after_the_fields_last_word() {
    let l = Learner::new(few_words());
    let mut s = l.letters(|_| {});
    s.context(before("他说我"));
    assert_eq!(shown(&s.keys("zai"))[0], "再");
    s.take("在");
    assert_eq!(pairs(&l), ["我在"]);
    committed(&mut s, "jian");
    assert_eq!(pairs(&l), ["在见", "我在"]);
}

#[test]
fn nothing_is_learned_after_text_ending_in_no_word_or_cleared_or_deleted() {
    let l = Learner::new(few_words());
    let mut s = l.letters(|_| {});
    for text in ["我。", "我123"] {
        s.context(before(text));
        s.pick("zai", "在");
        assert_eq!(pairs(&l), [""; 0], "{text}");
    }
    // a message sent: its text scores, and is no word before
    s.context(Context { cleared: true, ..before("他说我") });
    s.pick("zai", "在");
    assert_eq!(pairs(&l), [""; 0]);
    committed(&mut s, "jian");
    assert_eq!(pairs(&l), ["在见"]);
    s.act(Action::Reset);
    committed(&mut s, "wo");
    s.act(Action::Backspace);
    s.pick("zai", "在");
    assert_eq!(pairs(&l), ["在见"]);
}

#[test]
fn while_learning_is_off_the_fields_text_is_read_by_nothing() {
    let (mut s, told) = telling(&Learner::new(few_words()), |_| 0);
    s.s.set_learning(false);
    context(&mut s, "我");
    assert_eq!(zai(&mut s), "在");
    committed(&mut s, "nizai");
    // nor once learning is on again
    s.s.set_learning(true);
    s.keys("nizai");
    assert!(told.take().iter().all(String::is_empty));
    s.act(Action::Reset);
    context(&mut s, "我");
    assert_eq!(zai(&mut s), "再");
    assert_eq!(told.last(), "我");
    committed(&mut s, "nizai");
    s.s.set_learning(false);
    s.keys("nizai");
    assert_eq!(told.last(), "");
}

// @Uat("PY-432")
#[test]
fn a_space_after_chinese_is_read_as_a_comma() {
    let l = lexicon(
        &[("我", -2.0, "wo"), ("，", -2.0, "o"), ("在", -2.0, "zai"), ("再", -2.5, "zai"), ("宰", -4.0, "zai")],
        &[("，", "再", -0.5)],
    );
    let (mut s, told) = telling(&Learner::new(l), |_| 0);
    for (text, first, read) in [("我，", "再", "我，"), ("我 ", "再", "我，"), ("我", "在", "我"), ("a ", "在", "")]
    {
        context(&mut s, text);
        assert_eq!(zai(&mut s), first, "{text:?}");
        assert_eq!(told.last(), read, "{text:?}");
    }
    // the space stays what the app's text is known by, and a Backspace leaves the word before it
    context(&mut s, "我 ");
    committed(&mut s, "wo");
    context(&mut s, "我 我");
    s.keys("zai");
    assert_eq!(told.last(), "我，我");
}

#[test]
fn text_ending_in_no_word_is_told_to_no_reranker() {
    let (mut s, told) = telling(&Learner::new(few_words()), |_| 0);
    context(&mut s, "我，");
    s.keys("nizai");
    assert_eq!(told.last(), "");
}

#[test]
fn the_reranker_is_told_more_than_it_reads() {
    let (mut s, told) = telling(&Learner::new(few_words()), |_| 0);
    let mut all = String::new();
    for _ in 0..40 {
        all += &committed(&mut s, "nizai");
    }
    s.keys("nizai");
    assert!(all.chars().count() > 64);
    assert_eq!(told.last(), all);
    // the last 128 characters, an emoji one
    s.act(Action::Reset);
    context(&mut s, &format!("{}我", "😂".repeat(200)));
    committed(&mut s, "nihao");
    s.keys("ni");
    assert_eq!(told.last(), format!("{}我你好", "😂".repeat(125)));
}

/// What the reranker reads ahead is what it is told at the next key, so a commit reads only what it added.
#[test]
fn the_reranker_reads_the_text_before_ahead_of_the_next_key() {
    let (told, read) = (Rc::new(RefCell::new(Vec::new())), Rc::new(RefCell::new(Vec::new())));
    let mut s = Learner::new(few_words()).letters(|p| {
        p.reranker = Some(Box::new(Picker { told: told.clone(), read: read.clone(), pick: Box::new(|_| 0) }));
    });
    context(&mut s, &format!("{}我", "😂".repeat(31)));
    assert!(read.borrow().last().expect("the field's text read ahead").ends_with('我'));
    for _ in 0..3 {
        committed(&mut s, "nihao");
        let ahead = read.borrow().last().expect("read ahead").clone();
        assert!(ahead.ends_with("你好"), "{ahead}");
        s.key('n');
        assert_eq!(told.borrow().last(), Some(&ahead));
        s.act(Action::Backspace);
    }
}

#[test]
fn a_piece_picked_is_the_context_of_the_rest() {
    let mut s = typing();
    s.keys("nizai");
    let rest = s.take("拟");
    assert_eq!((rest.commit.len(), lossy(&rest.preedit), shown(&rest)[0].as_str()), (0, "拟zai".into(), "再"));
    assert_eq!(s.first(), "拟再");
    // a key that is no pinyin puts in the rest as the first reads it
    s.keys("nizai");
    s.take("拟");
    assert_eq!(lossy(&s.key('.').commit), "拟再");
    assert!(!s.key('\'').handled);
}

#[test]
fn backspace_deletes_a_key_and_then_gives_back_the_piece_it_emptied() {
    let mut s = typing();
    s.keys("nihao");
    let mut codes = vec![lossy(&s.take("你").preedit)];
    for _ in 0..5 {
        codes.push(lossy(&s.act(Action::Backspace).preedit));
    }
    assert_eq!(codes, ["你hao", "你ha", "你h", "ni", "n", ""]);
    assert!(!s.act(Action::Backspace).handled);
}

#[test]
fn pages_turn_within_the_candidates() {
    let mut s = sized(1);
    let first = s.keys("ni");
    assert_eq!((first.page, first.has_previous_page, first.has_next_page), (0, false, true));
    assert_eq!(first.candidates.len(), 1);
    let mut page = s.act(Action::NextPage);
    assert_eq!((page.page, page.has_previous_page), (1, true));
    while page.has_next_page {
        page = s.act(Action::NextPage);
    }
    assert_eq!(s.act(Action::NextPage), page);
    assert_eq!(s.first(), shown(&page)[0]);
    s.keys("ni");
    assert_eq!(s.act(Action::PreviousPage).page, 0);
    // past the page: nothing picked, though the key was for the candidates
    let past = s.act(Action::Select(1));
    assert_eq!((past.commit.len(), past.handled), (0, true));
    s.act(Action::Reset);
    assert!(!s.act(Action::Select(0)).handled);
}

#[test]
fn a_host_lists_and_picks_among_all_candidates_whatever_the_page() {
    let mut s = sized(1);
    let total = s.keys("ni").total;
    let mut list =
        |from, count| -> Vec<String> { s.s.candidates(from, count).iter().map(|c| lossy(&c.text)).collect() };
    let all = list(0, 100);
    assert_eq!((all.len() as i32, all.len() > 1), (total, true));
    assert_eq!(list(1, 1), all[1..2]);
    assert!(list(total, 5).is_empty());
    assert_eq!(lossy(&s.act(Action::Pick(1)).commit), all[1]);
    s.keys("ni");
    assert!(s.act(Action::Pick(total)).handled);
    s.act(Action::Reset);
    assert!(!s.act(Action::Pick(0)).handled);
}

#[test]
fn the_keys_read_are_the_layouts_and_a_separator_within_input() {
    let mut s = typing();
    let reads = |s: &Typist, c: char| s.s.reads(c as u16);
    assert!(reads(&s, 'a') && !reads(&s, '1') && !reads(&s, ',') && !reads(&s, ';') && !reads(&s, '\''));
    s.keys("xi");
    assert!(reads(&s, '\''));
    assert!(reads(&microsoft(&Learner::new(few_words())), ';'));
}

/// 微软双拼's ; is ing after an initial, and else the app's ；, the first candidate before it.
#[test]
fn shuangpins_semicolon_is_a_final_only_after_an_initial() {
    let mut s = microsoft(&Learner::new(few_words()));
    let empty = s.key(';');
    assert!(!empty.handled && empty.preedit.is_empty());
    // lan whole too, though l and j alone would read ;
    for (keys, first) in [("ni", Some("你")), ("lj", Some("蓝")), ("woxm", None)] {
        let page = s.keys(keys);
        let after = s.key(';');
        assert!(!after.handled && after.preedit.is_empty(), "{keys}");
        assert_eq!(lossy(&after.commit), shown(&page)[0], "{keys}");
        assert!(first.is_none_or(|f| f == shown(&page)[0]), "{keys}");
    }
    let xing = s.keys("x;");
    assert!(xing.handled);
    assert_eq!((lossy(&xing.preedit), shown(&xing)[0].as_str()), ("xing".into(), "星"));
    // no word reads xing: as typed
    let l = Learner::new(lexicon(&[("先", -3.0, "xian")], &[]));
    let typed = microsoft(&l).keys("x;");
    assert!(typed.handled);
    assert_eq!(lossy(&typed.preedit), "x;");
}

#[test]
fn enter_commits_what_was_typed_after_the_piece_picked() {
    let mut s = predicting(few_words());
    s.keys("nihao");
    s.take("你");
    let raw = s.act(Action::CommitRaw);
    assert_eq!((lossy(&raw.commit), raw.preedit.len(), raw.predicting), ("你hao".into(), 0, false));
    assert!(!s.act(Action::CommitRaw).handled);
}

#[test]
fn the_code_shows_as_it_is_read() {
    let mut s = predicting(few_words());
    assert_eq!(lossy(&s.keys("xi'an").preedit), "xi'an");
    s.act(Action::Reset);
    let xian = s.keys("xian");
    assert_eq!((shown(&xian)[0].as_str(), lossy(&xian.preedit)), ("先", "xian".into()));
    s.act(Action::Reset);
    assert!(!s.key('\'').handled);
    // over a prediction a separator is the app's and ends it
    assert!({
        s.keys("wo");
        s.act(Action::Select(0)).predicting
    });
    let separator = s.key('\'');
    assert!(!separator.handled && !separator.predicting && separator.candidates.is_empty());
    assert_eq!(lossy(&s.keys("vvv").preedit), "vvv");

    let l = Learner::new(few_words());
    let mut xiaohe = l.letters(|p| {
        let scheme = ShuangpinScheme::named("XIAOHE").unwrap();
        p.segmenter = Keys::Plain(Box::new(ShuangpinSegmenter::new(scheme, &[], true, true)));
        p.spell = true;
    });
    let page = xiaohe.keys("nihc");
    assert_eq!((shown(&page)[0].as_str(), lossy(&page.preedit)), ("你好", "ni hao".into()));
    xiaohe.act(Action::Reset);
    assert_eq!(lossy(&xiaohe.keys("nih").preedit), "ni h");
    // full pinyin shows a fuzzy reading as typed
    let keys = PinyinSegmenter::with(&[Fuzzy::ZZh], true, false);
    let page = l.letters(|p| p.segmenter = Keys::Plain(Box::new(keys))).keys("zong");
    assert_eq!((shown(&page)[0].as_str(), lossy(&page.preedit)), ("中", "zong".into()));
}

#[test]
fn a_key_not_read_commits_the_first_candidate_and_ends_the_context() {
    let mut s = predicting(few_words());
    s.keys("nihao");
    let page = s.key(',');
    assert_eq!((lossy(&page.commit), page.handled, page.predicting), ("你好".into(), false, false));
    assert!(page.candidates.is_empty());
    committed(&mut s, "wo");
    assert!(!s.key(' ').handled);
    assert_eq!(zai(&mut s), "在");
}

// a hundred characters of shi, likeliest first: more than are read at first
fn many() -> (Vec<String>, Lexicon) {
    let chars: Vec<String> = (0..100).map(|i| char::from_u32(0x4E00 + i).unwrap().to_string()).collect();
    let words: Vec<(&str, f32, &str)> =
        chars.iter().enumerate().map(|(i, c)| (c.as_str(), -2.0 - i as f32 / 64.0, "shi")).collect();
    let l = lexicon(&words, &[]);
    (chars, l)
}

fn listed(s: &mut Typist, from: i32, count: i32) -> Vec<String> {
    s.s.candidates(from, count).iter().map(|c| lossy(&c.text)).collect()
}

fn pages_on(s: &mut Typist, n: usize) -> youmo_engine::session::Snapshot {
    (0..n).map(|_| s.act(Action::NextPage)).last().expect("a page")
}

#[test]
fn words_past_the_first_are_read_as_the_list_is_shown_that_far() {
    let (chars, l) = many();
    let l = Learner::new(l);
    let ten = || l.letters(|p| p.page_size = 10);
    let mut s = ten();
    let page = s.keys("shi");
    // not counted yet
    assert_eq!((page.total, page.has_next_page), (-1, true));
    assert_eq!(listed(&mut s, 90, 5), chars[90..95]);
    assert_eq!(listed(&mut s, 0, 200), chars);
    let page = pages_on(&mut s, 9);
    assert_eq!((page.total, page.has_next_page), (100, false));
    assert_eq!(shown(&page), chars[90..]);
    // turned to a page at a time, none listed ahead
    let mut s = ten();
    s.keys("shi");
    assert_eq!(shown(&pages_on(&mut s, 6)), chars[60..70]);
    assert_eq!(shown(&pages_on(&mut s, 1)), chars[70..80]);
    assert_eq!(s.first(), chars[70]);
}

/// There from the start, so it does not move as the rest are read.
#[test]
fn a_phrase_placed_past_the_first_words_stays_where_it_is() {
    let (_, l) = many();
    let mut s = Learner::new(l).letters(|p| {
        let mine = CustomPhrases::parse("shi,70=短语");
        p.phrase_book = PhraseBook::new(mine, CustomPhrases::empty(), Box::new(|_| Ok(())));
        p.page_size = 10;
    });
    s.keys("shi");
    let first = listed(&mut s, 0, 80);
    assert_eq!(first[69], "短语");
    assert_eq!(listed(&mut s, 0, 200)[..80], first);
}

#[test]
fn a_word_forgotten_past_the_first_words_leaves_the_page_shown() {
    let (chars, words) = many();
    let l = Learner::new(words);
    let mut s = l.letters(|p| p.page_size = 10);
    let there = |s: &mut Typist| {
        s.act(Action::Reset);
        s.keys("shi");
        pages_on(s, 7);
        s.s.offers(72).has(Offer::Forget)
    };
    assert!(!there(&mut s));
    // learned only as the word before another: something to forget, its place not moved
    let word = listed(&mut s, 72, 1).remove(0);
    let row = Row {
        flags: Row::PICK | Row::WHOLE,
        code: Code::new(u16s("qp"), u16s("shi")),
        prev: u16s(&word),
        words: Words::of(u16s(&chars[0]), u16s("shi")),
        how: b'A' as u16,
        origin: Row::DICTIONARY,
        shown: u16s(&chars[0]),
    };
    l.log.lock().unwrap().record(vec![row], &[], &[]);
    assert!(there(&mut s));
    assert_eq!(listed(&mut s, 72, 1), [word.as_str()]);
    assert_eq!(s.act(Action::Forget(72)).page, 7);
    assert!(!there(&mut s));
}
