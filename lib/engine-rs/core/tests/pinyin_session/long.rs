// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 长句联想: a sentence of the user's dictionary offered whole once the input reads its first syllables.

use crate::typist::{Learner, Lexicon, Typist, ids, lexicon, shown};
use youmo_engine::learn::LearnRecord;
use youmo_engine::learn::control::learning_menu::{Reason, reason};
use youmo_engine::learn::imported::spelled;
use youmo_engine::learn::record::kinds;
use youmo_engine::phrase::{CommonWordBook, CommonWords, CustomPhrases, PhraseBook};
use youmo_engine::pinyin::{
    Fuzzy, NineKeyLetters, PinyinSegmenter, ShuangpinScheme, ShuangpinSegmenter, T9Segmenter, ZhuyinKeys,
};
use youmo_engine::session::{Action, Keys, Offer, PinyinParts, Session};
use youmo_engine::text::{lossy, u16s};
use youmo_engine::user::long_words::{MAX_WALKED, MIN};
use youmo_engine::user::{Entry, UserModel};

const SONG: &str = "苍茫的天涯是我的爱";
const SUNG: &str = "cang mang de tian ya shi wo de ai";
const CLOUD: &str = "苍茫的天空飘着云";
const CLOUDY: &str = "cang mang de tian kong piao zhe yun";

fn words() -> Lexicon {
    lexicon(
        &[
            ("苍茫", -4.0, "cang mang"),
            ("苍", -5.0, "cang"),
            ("茫", -5.0, "mang"),
            ("的", -2.0, "de"),
            ("得", -3.0, "de"),
            ("天", -3.0, "tian"),
            ("天涯", -4.0, "tian ya"),
            ("涯", -5.0, "ya"),
            ("是", -2.0, "shi"),
            ("我", -2.0, "wo"),
            ("爱", -3.0, "ai"),
            ("觉得", -3.0, "jue de"),
            ("我觉得", -3.5, "wo jue de"),
            ("空", -4.0, "kong"),
            ("地", -3.0, "di"),
            // the dictionary's own long word: no one's sentence
            ("苍茫的天地之间", -9.0, "cang mang de tian di zhi jian"),
        ],
        &[],
    )
}

fn entry(text: &str, reading: &str) -> Entry {
    Entry::new(u16s(text), ids(reading))
}

// what is added by hand, in the list as in the model
fn adding(p: &mut PinyinParts<'static>) {
    p.added_words = Box::new(|| vec![u16s(SONG)]);
    p.block = Some(Box::new(|m: &mut UserModel, e: &Entry| {
        m.block(e);
    }));
}

fn added(l: &Learner, set: impl FnOnce(&mut PinyinParts<'static>)) -> Typist {
    let mut s = l.letters(|p| {
        adding(p);
        set(p);
    });
    s.model().list_by_hand(&entry(SONG, SUNG));
    s
}

fn with_song() -> Typist {
    added(&Learner::new(words()), |_| {})
}

fn import(l: &Learner, batch: i32, text: &str, reading: &str) {
    l.log.lock().unwrap().imports(vec![
        LearnRecord::ImportBatch { id: batch, file: u16s("f"), local_day: 20_000, count: 1 },
        LearnRecord::Imported { batch, order: 0, text: u16s(text), reading: u16s(reading) },
    ]);
}

fn page(s: &mut Typist, keys: &str) -> Vec<String> {
    let all = list(s, keys);
    s.act(Action::Reset);
    all
}

fn list(s: &mut Typist, keys: &str) -> Vec<String> {
    s.keys(keys);
    s.s.candidates(0, 20).iter().map(|c| lossy(&c.text)).collect()
}

fn has(all: &[String], text: &str) -> bool {
    all.iter().any(|t| t == text)
}

#[test]
fn a_sentence_added_by_hand_is_second_once_three_syllables_are_typed() {
    let mut s = with_song();
    // two syllables are too common a start; by initials alone it takes four
    for keys in ["cangmang", "cmd"] {
        assert!(!has(&page(&mut s, keys), SONG), "{keys}");
    }
    // the last one may be only begun
    for keys in ["cangmangde", "cangmangdeti", "cangmangdetianyashi", "cmdt", "cangmangd"] {
        assert_eq!(page(&mut s, keys)[1], SONG, "{keys}");
    }
    // typed whole it is the decoder's, once
    assert_eq!(page(&mut s, "cangmangdetianyashiwodeai").iter().filter(|t| *t == SONG).count(), 1);
    assert!(!has(&page(&mut s, "cangmangdeti"), "苍茫的天地之间"));
}

/// 简拼 off.
#[test]
fn with_initials_alone_off_only_the_last_syllable_may_be_one() {
    let keys = PinyinSegmenter::new().with_initials_alone(false);
    let mut s = added(&Learner::new(words()), |p| p.segmenter = Keys::Plain(Box::new(keys)));
    assert!(!has(&page(&mut s, "cmdt"), SONG));
    assert_eq!(page(&mut s, "cangmangd")[1], SONG);
}

#[test]
fn four_characters_are_no_sentence_and_a_dictionary_word_added_by_hand_is_the_users() {
    let l = Learner::new(words());
    for (text, reading, offered) in
        [("苍茫的天", "cang mang de tian", false), ("苍茫的天地之间", "cang mang de tian di zhi jian", true)]
    {
        let mut s = l.letters(adding);
        s.model().list_by_hand(&entry(text, reading));
        assert_eq!(page(&mut s, "cangmangde").get(1).is_some_and(|t| t == text), offered, "{text}");
    }
}

#[test]
fn glided_letters_start_no_sentence() {
    let mut s = with_song();
    for c in "cangmangde".chars() {
        s.act(Action::Key { char: c as u16, glided: true, at: f32::NAN, touch: None, caps_lock: false });
    }
    assert!(s.s.candidates(0, 20).iter().all(|c| c.text != u16s(SONG)));
}

#[test]
fn a_sentences_start_may_be_fuzzy_as_set_and_not_slipped() {
    let l = Learner::new(words());
    let fuzzy = PinyinSegmenter::with(&[Fuzzy::AnAng], true, false);
    assert_eq!(page(&mut added(&l, |p| p.segmenter = Keys::Plain(Box::new(fuzzy))), "canmangde")[1], SONG);
    assert!(!has(&page(&mut added(&l, |_| {}), "canmangde"), SONG));
    let slips = PinyinSegmenter::with(&[], true, true);
    let mut s = added(&l, |p| p.segmenter = Keys::Plain(Box::new(slips)));
    assert_eq!(page(&mut s, "cangmangdeti")[1], SONG);
    assert!(!has(&page(&mut s, "cangmangfeti"), SONG));
}

#[test]
fn a_sentence_is_not_offered_in_a_password_nor_blocked_deleted_or_turned_off() {
    let l = Learner::new(words());
    let mut s = added(&l, |_| {});
    s.s.set_learning(false);
    assert!(!has(&page(&mut s, "cangmangde"), SONG));
    s.s.set_learning(true);
    assert_eq!(page(&mut s, "cangmangde")[1], SONG);
    s.model().block(&entry(SONG, SUNG));
    assert!(!has(&page(&mut s, "cangmangde"), SONG));
    let mut s = added(&l, |_| {});
    s.model().unlist(&entry(SONG, SUNG));
    assert!(!has(&page(&mut s, "cangmangde"), SONG));
    // a table's pinyin lookup offers none
    assert!(!has(&page(&mut added(&l, |p| p.long_phrases = false), "cangmangde"), SONG));
}

// @Uat("PY-173")
#[test]
fn imported_sentences_come_after_the_users_own() {
    let l = Learner::new(words());
    import(&l, 1, CLOUD, CLOUDY);
    assert_eq!(page(&mut added(&l, |_| {}), "cangmangdeti")[1..3], [SONG, CLOUD]);
    assert_eq!(page(&mut l.letters(|_| {}), "cangmangde")[1], CLOUD);
}

/// Before the imports, and over initials alone.
// @Uat("PY-173")
#[test]
fn an_imported_sentence_taken_twice_is_the_users_till_forgotten() {
    let l = Learner::new(words());
    import(&l, 1, CLOUD, CLOUDY);
    let mut s = added(&l, |_| {});
    assert!(!has(&page(&mut s, "cmdt"), CLOUD));
    for _ in 0..2 {
        s.keys("cangmangdeti");
        assert_eq!(lossy(&s.act(Action::Pick(2)).commit), CLOUD);
        s.act(Action::Reset);
    }
    assert!(has(&page(&mut s, "cmdt"), CLOUD));
    s.model().disown(&entry(CLOUD, CLOUDY));
    assert!(!has(&page(&mut s, "cmdt"), CLOUD));
    assert!(has(&page(&mut s, "cangmangdeti"), CLOUD));
}

/// 撤掉这批, then 撤销 of it or the file imported anew; or forgotten, then imported anew.
#[test]
fn an_import_undone_takes_its_sentence_away_and_restored_brings_it_back() {
    let undo = |l: &Learner| assert!(l.log.lock().unwrap().imports(vec![LearnRecord::ImportUndo { batch: 1 }]));
    let forget = |l: &Learner| l.log.lock().unwrap().forget(&u16s(CLOUD));
    let restore = |l: &Learner| {
        let mut log = l.log.lock().unwrap();
        let back = log.state().imports.restore(1);
        log.imports(back);
    };
    let again = |l: &Learner| import(l, 2, CLOUD, CLOUDY);
    type Step<'a> = &'a dyn Fn(&Learner);
    let rows: [(&str, Step, Step); 3] =
        [("undone, restored", &undo, &restore), ("undone, anew", &undo, &again), ("forgotten, anew", &forget, &again)];
    for (name, drop, back) in rows {
        let l = Learner::new(words());
        import(&l, 1, CLOUD, CLOUDY);
        let mut s = l.letters(|_| {});
        assert_eq!(page(&mut s, "cangmangde")[1], CLOUD, "{name}");
        drop(&l);
        assert!(!has(&page(&mut s, "cangmangde"), CLOUD), "{name}");
        back(&l);
        assert_eq!(page(&mut s, "cangmangde")[1], CLOUD, "{name}");
    }
}

/// In two readings, and imported as well.
// @Uat("PY-173")
#[test]
fn one_text_is_offered_once() {
    let l = Learner::new(words());
    import(&l, 1, SONG, SUNG);
    let mut s = added(&l, |_| {});
    s.model().list_by_hand(&entry(SONG, "cang mang de tian ya shi wo di ai"));
    assert_eq!(page(&mut s, "cangmangde").iter().filter(|t| *t == SONG).count(), 1);
}

#[test]
fn a_common_words_replacement_stays_ahead_of_the_sentence() {
    let common = CommonWords::parse("苍茫的[cang'mang'de]\t沧海\n", &|_| Default::default()).words;
    let mut s = added(&Learner::new(words()), |p| p.common_words = CommonWordBook::new(common, Box::new(|_| Ok(()))));
    assert_eq!(page(&mut s, "cangmangde")[..3], ["沧海", "苍茫的", SONG]);
}

#[test]
fn a_sentence_taken_goes_in_whole_and_twice_goes_first_under_those_keys_alone() {
    let longer = ["cangmangdetianyashi", "cangmangdetiandi", "cangmangdekong", "cangmangdeti"];
    let mut s = with_song();
    let fresh: Vec<String> = longer.iter().map(|k| page(&mut s, k)[0].clone()).collect();
    s.keys("cangmangde");
    let reading = s.s.reading_of(1).unwrap();
    assert_eq!((reading.len(), lossy(&spelled(&reading[0].syllables))), (1, SUNG.into()));
    assert_eq!(reason(s.s.why(1).as_ref()), Reason::Long);
    let offers = s.s.offers(1);
    assert!([Offer::Forget, Offer::Block, Offer::Pin].into_iter().all(|o| offers.has(o)));
    assert_eq!(lossy(&s.act(Action::Pick(1)).commit), SONG);
    s.act(Action::Reset);
    assert_eq!(page(&mut s, "cangmangde")[1], SONG);
    s.keys("cangmangde");
    s.act(Action::Pick(1));
    s.act(Action::Reset);
    assert_eq!(list(&mut s, "cangmangde")[0], SONG);
    assert_eq!(reason(s.s.why(0).as_ref()), Reason::FirstHere);
    s.act(Action::Reset);
    assert_eq!(page(&mut s, "cangmangdeti")[1], SONG);
    assert_eq!(longer.iter().map(|k| page(&mut s, k)[0].clone()).collect::<Vec<_>>(), fresh);
}

// @Uat("PY-173")
#[test]
fn a_sentence_is_offered_on_shuangpin_and_the_grouped_keys() {
    let l = Learner::new(words());
    let grouped = |letters| Keys::Keyed(Box::new(T9Segmenter::new(&[], false, letters, false)));
    let shuangpin =
        |name| Keys::Plain(Box::new(ShuangpinSegmenter::new(ShuangpinScheme::named(name).unwrap(), &[], true, true)));
    let g14 = NineKeyLetters::g14();
    let g14_keys = lossy(&g14.typings(&u16s("cangmangde"))[0]);
    for (kind, segmenter, keys) in [
        ("sp:Ziranma", shuangpin("ZIRANMA"), "chmhde"),
        ("sp:Xiaohe", shuangpin("XIAOHE"), "chmhde"),
        (kinds::FULL, grouped(NineKeyLetters::standard()), "226462643384"),
        (kinds::FULL, grouped(g14), &g14_keys),
    ] {
        let mut s = added(&l, |p| {
            p.segmenter = segmenter;
            p.spell = true;
            p.learn_to = l.learn_to(kind);
        });
        assert_eq!(page(&mut s, keys)[1], SONG, "{kind} {keys}");
    }
}

// 大千's keys: a symbol each, a digit the tone
fn zhuyin(typed: &str) -> String {
    let code = |c: char| match c.to_digit(10) {
        Some(tone) => ZhuyinKeys::tone_code(tone as i32),
        None => ZhuyinKeys::symbol_code(c as u16).unwrap(),
    };
    lossy(&typed.chars().map(code).collect::<Vec<u16>>())
}

// @Uat("PY-173")
#[test]
fn a_sentence_is_offered_on_zhuyin_with_or_without_the_tones() {
    let l = Learner::new(words());
    let dachen = |p: &mut PinyinParts<'static>| {
        p.segmenter = Keys::Keyed(Box::new(T9Segmenter::new(&[], false, ZhuyinKeys::dachen(), false)));
        p.spell = true;
    };
    let mut s = added(&l, |p| {
        dachen(p);
        p.learn_to = l.learn_to(kinds::ZHUYIN_DACHEN);
    });
    for keys in ["ㄘㄤㄇㄤㄉㄜ", "ㄘㄤ1ㄇㄤ2ㄉㄜ", "ㄘㄤ1ㄇㄤ2ㄉㄜ5ㄊㄧㄢ"] {
        assert_eq!(page(&mut s, &zhuyin(keys))[1], SONG, "{keys}");
    }
    // a key is one symbol: an import's start takes three syllables, as on letters
    import(&l, 1, CLOUD, CLOUDY);
    let mut s = added(&l, |p| {
        dachen(p);
        p.learn_to = l.learn_to(kinds::ZHUYIN_DACHEN);
    });
    assert_eq!(page(&mut s, &zhuyin("ㄘㄤㄇㄤㄉㄜ"))[1..3], [SONG, CLOUD]);
}

/// On the nine keys a digit is several letters: an import's start takes four syllables there.
// @Uat("PY-173")
#[test]
fn over_fewer_syllables_only_the_users_own_sentences_are_offered() {
    let l = Learner::new(words());
    import(&l, 1, CLOUD, CLOUDY);
    let mut letters = added(&l, |_| {});
    let mut nine = added(&l, |p| {
        p.segmenter = Keys::Keyed(Box::new(T9Segmenter::new(&[], false, NineKeyLetters::standard(), false)));
        p.spell = true;
    });
    for (s, keys) in [
        (&mut letters, [("cangmangde", true), ("cmdt", false)]),
        (&mut nine, [("2264626433", false), ("226462643384", true)]),
    ] {
        for (typed, imported) in keys {
            let all = page(s, typed);
            assert_eq!((all[1].as_str(), has(&all, CLOUD)), (SONG, imported), "{typed}");
        }
    }
}

#[test]
fn a_phrase_keeps_the_place_its_order_says_and_an_emoji_comes_after_the_sentence() {
    let shown = |phrases: &str| {
        let book = PhraseBook::new(CustomPhrases::parse(phrases), CustomPhrases::empty(), Box::new(|_| Ok(())));
        let mut s = added(&Learner::new(words()), |p| {
            p.phrase_book = book;
            p.emoji = Box::new(|_| vec!["🌊".into()]);
        });
        page(&mut s, "cangmangde")
    };
    assert_eq!(shown("cangmangde,2=短语")[1..3], ["短语", SONG]);
    assert_eq!(shown("cangmangde,3=短语")[1..3], [SONG, "短语"]);
    let first = shown("cangmangde,1=短语");
    assert_eq!([&first[0], &first[2]], ["短语", SONG]);
    let emoji = shown("x,1=y");
    assert_eq!(emoji[1], SONG);
    assert!(emoji.iter().position(|t| t == "🌊").unwrap() > 1, "{emoji:?}");
}

#[test]
fn a_sentence_pinned_goes_first() {
    let mut s = with_song();
    s.keys("cangmangde");
    assert_eq!(shown(&s.act(Action::Pin(1)))[0], SONG);
    s.act(Action::Reset);
    assert_eq!(page(&mut s, "cangmangde")[0], SONG);
}

#[test]
fn after_a_piece_taken_the_rest_starts_a_sentence() {
    let mut s = with_song();
    s.keys("wojuedecangmangde");
    s.take("我觉得");
    assert_eq!(lossy(&s.s.candidates(1, 1)[0].text), SONG);
    assert_eq!(lossy(&s.act(Action::Pick(1)).commit), format!("我觉得{SONG}"));
}

/// 2 000 sentences added and 20 000 imported: a key's walk is bounded whatever is typed, and finds the user's own.
#[test]
fn a_keys_search_for_a_sentence_is_bounded() {
    let spellings: Vec<i32> = ids("de shi wo ni ta zai you le bu ren yi ge zhong guo da xiao tian di shang xia");
    let mut seed = 7u64;
    let mut random = |n: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize % n
    };
    let mut sentence = || {
        let n = MIN + random(8);
        let reading: Vec<i32> = (0..n).map(|_| spellings[random(spellings.len())]).collect();
        let text: String = (0..n).map(|_| char::from_u32('一' as u32 + random(2000) as u32).unwrap()).collect();
        (text, reading)
    };
    let l = Learner::new(words());
    let mut records = vec![LearnRecord::ImportBatch { id: 1, file: u16s("f"), local_day: 20_000, count: 20_000 }];
    records.extend((0..20_000).map(|order| {
        let (text, reading) = sentence();
        LearnRecord::Imported { batch: 1, order, text: u16s(&text), reading: spelled(&reading) }
    }));
    l.log.lock().unwrap().imports(records);
    let mut s = l.letters(|_| {});
    let own: Vec<Entry> = (0..2000).map(|_| sentence()).map(|(t, r)| Entry::new(u16s(&t), r)).collect();
    for e in &own {
        s.model().list_by_hand(e);
    }
    let segmenter = PinyinSegmenter::new();
    let mut found = 0;
    for keys in ["deshiwo", "dswn", "zhongguoda", "nitazaiyou", "shangxiadi"] {
        found += s.model().completions(&segmenter.segment_utf16(&u16s(keys), None), 2, 3).len();
        let (walked, _) = s.model().long_work();
        assert!(walked <= 2 * (MAX_WALKED + 1), "{keys}: {walked}");
    }
    assert!(found > 0);
    let alone = |e: &&Entry| own.iter().filter(|o| o.syllables[..4] == e.syllables[..4]).count() == 1;
    let typed = own.iter().find(alone).unwrap();
    let start = lossy(&spelled(&typed.syllables[..4])).replace(' ', "'");
    let shown = s.model().completions(&segmenter.segment_utf16(&u16s(&start), None), 2, 3);
    assert!(shown.iter().any(|c| c.entry.text == typed.text));
}

#[test]
fn initials_that_start_hundreds_of_sentences_are_read_only_so_far() {
    let d = ids("da dai dan dang dao de deng di dian diao die ding diu dong dou du duan dui dun duo");
    let l = Learner::new(words());
    let mut s = l.letters(|_| {});
    for (i, (&a, &b)) in d.iter().flat_map(|a| d.iter().map(move |b| (a, b))).enumerate() {
        let text: String =
            [0, 1, 2, 3, 4].iter().map(|k| char::from_u32(0x4E00 + (i * 5 + k) as u32).unwrap()).collect();
        s.model().list_by_hand(&Entry::new(u16s(&text), vec![a, b, a, b, a]));
    }
    s.model().completions(&PinyinSegmenter::new().segment_utf16(&u16s("dddd"), None), 2, 3);
    assert_eq!(s.model().long_work().0, MAX_WALKED + 1);
}
