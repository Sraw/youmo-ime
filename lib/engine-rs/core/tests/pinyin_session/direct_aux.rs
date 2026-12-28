// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 辅助码直接接着打: the last keys read as the aux code of the last character, beside the pinyin they also are.

use crate::typist::{Learner, Lexicon, Typist, bar, lexicon, shown, strings};
use std::cell::RefCell;
use std::rc::Rc;
use youmo_engine::lattice::{Candidate, Decoder, DecoderParts, DecoderState, ModelScores};
use youmo_engine::pinyin::{
    Corrections, NineKeyLetters, PinyinSegmenter, Segmenter, ShuangpinScheme, ShuangpinSegmenter, Typed,
};
use youmo_engine::rerank::SentencePicker;
use youmo_engine::session::{Action, DirectParts, Keys, Session, Snapshot};
use youmo_engine::stroke::aux_code::{AuxKeys, AuxTable};
use youmo_engine::text::{Text, lossy, u16s};

fn words() -> Lexicon {
    lexicon(
        &[
            ("双", -3.0, "shuang"),
            ("霜", -4.0, "shuang"),
            ("拼", -3.0, "pin"),
            ("频", -3.5, "pin"),
            ("品", -4.0, "pin"),
            ("双拼", -4.0, "shuang pin"),
            ("双频", -4.5, "shuang pin"),
            ("法", -2.5, "fa"),
            ("发", -2.0, "fa"),
            ("分", -3.0, "fen"),
            ("的", -1.0, "de"),
        ],
        &[("双拼", "法", -0.5), ("双拼", "的", -0.1)],
    )
}

const CODES: &str = "双=yy\n霜=yx\n拼=fk\n频=dy\n品=kk\n法=dt\n发=ff\n分=bd\n";

fn learner() -> Learner {
    Learner::new(words())
}

fn typist(l: &Learner, direct: bool) -> Typist {
    l.letters(|p| {
        let scheme = ShuangpinScheme::named("XIAOHE").unwrap();
        p.segmenter = Keys::Plain(Box::new(ShuangpinSegmenter::new(scheme, &[], true, true)));
        p.spell = true;
        p.learn_to = l.learn_to("sp:Xiaohe");
        p.direct = direct.then(|| {
            let table = Rc::new(AuxTable::parse(CODES.as_bytes()).unwrap().table);
            DirectParts {
                table: Box::new(move || Some(table.clone())),
                keys: AuxKeys::Letters,
                rerankers: [None, None],
            }
        });
    })
}

fn on() -> Typist {
    typist(&learner(), true)
}

fn row(s: &Snapshot) -> String {
    lossy(&s.preedit)
}

fn hint(s: &Snapshot, text: &str) -> String {
    let at = shown(s).iter().position(|t| t == text).unwrap_or_else(|| panic!("{text} in {:?}", shown(s)));
    strings(&s.hints).get(at).cloned().unwrap_or_default()
}

// @Uat("SP-131")
#[test]
fn a_letter_after_the_syllables_is_the_last_characters_code() {
    let mut s = on();
    let page = s.keys("ulpbf");
    assert_eq!((shown(&page)[0].as_str(), row(&page).as_str()), ("双拼", "shuang pin ·f"));
    assert_eq!(hint(&page, "双拼"), "fk");
    assert_eq!(shown(&page).iter().filter(|t| *t == "双拼").count(), 1);
    assert_eq!(s.take("双拼").commit, "双拼".encode_utf16().collect::<Vec<_>>());
    assert!(s.act(Action::Reset).preedit.is_empty(), "the code is used up");
}

// @Uat("SP-131")
#[test]
fn the_characters_shown_stay_and_another_waits_in_second_place() {
    // d is 频's, and 的's first key as likely
    let page = on().keys("ulpbd");
    let all = shown(&page);
    assert_eq!(all.iter().position(|t| t == "双频"), Some(1), "{all:?}");
    assert!(!row(&page).contains('·'), "{}", row(&page));
}

// @Uat("SP-132")
#[test]
fn two_letters_are_the_code_where_they_read_no_worse_as_pinyin() {
    let page = on().keys("ulpbkk");
    assert_eq!(shown(&page)[0], "双品");
    assert_eq!(row(&page), "shuang pin ·kk");
    // fa is a syllable too, and the better sentence stays
    let page = on().keys("ulpbfa");
    assert_eq!(shown(&page)[0], "双拼法");
}

// @Uat("SP-131")
#[test]
fn a_code_no_character_has_changes_nothing() {
    for keys in ["ulpbq", "ulpbqq", "ul", "ulp", "ulpb"] {
        let (off, on) = (typist(&learner(), false).keys(keys), on().keys(keys));
        assert_eq!((shown(&on), row(&on), &on.hints), (shown(&off), row(&off), &off.hints), "{keys}");
    }
}

// @Uat("SP-132")
#[test]
fn backspace_takes_the_last_key_and_the_next_syllable_goes_on() {
    let mut s = on();
    s.keys("ulpbf");
    assert_eq!(row(&s.act(Action::Backspace)), "shuang pin");
    s.key('f');
    let page = s.key('a');
    assert_eq!((shown(&page)[0].as_str(), row(&page).as_str()), ("双拼法", "shuang pin fa"));
    assert_eq!(row(&s.act(Action::Backspace)), "shuang pin ·f");
}

#[test]
fn enter_puts_in_what_it_does_without() {
    let of = |direct| {
        let mut s = typist(&learner(), direct);
        s.keys("ulpbf");
        lossy(&s.act(Action::CommitRaw).commit)
    };
    assert_eq!(of(true), of(false));
}

// @Uat("SP-132")
#[test]
fn the_cursor_in_the_row_reads_the_keys_as_pinyin() {
    let mut s = on();
    s.keys("ulpbf");
    let page = s.act(Action::Step(-1));
    assert!(!row(&page).contains('·') && hint(&page, "双拼").is_empty(), "{}", row(&page));
    assert_eq!(row(&s.act(Action::Step(1))), "shuang pin ·f", "back at the end");
    let page = s.act(Action::Cursor(2));
    assert!(!row(&page).contains('·'), "{}", row(&page));
}

// @Uat("SP-132")
#[test]
fn the_separator_ends_the_code() {
    assert!(!row(&on().keys("ulpb'f")).contains('·'));
    assert_eq!(row(&on().keys("ul'pbf")), "shuang'pin ·f");
}

// @Uat("SP-132")
#[test]
fn a_piece_picked_leaves_the_rest_with_its_code() {
    let mut s = on();
    s.keys("ulpbf");
    let page = s.take("霜");
    assert_eq!((shown(&page)[0].as_str(), row(&page).as_str()), ("拼", "霜pin ·f"));
    assert_eq!(lossy(&s.take("拼").commit), "霜拼");
}

// @Uat("SP-131")
#[test]
fn what_is_learned_is_the_pinyins_without_the_code() {
    let l = learner();
    let mut s = typist(&l, true);
    s.keys("ulpbf");
    s.take("双拼");
    s.act(Action::Reset);
    assert_eq!(l.whole().0, "sp:Xiaohe:ulpb");
    let plain = learner();
    let mut s = typist(&plain, false);
    s.keys("ulpb");
    s.take("双拼");
    s.act(Action::Reset);
    assert_eq!(l.rows(), plain.rows());
}

#[test]
fn what_the_user_pins_is_pinned_for_the_pinyin() {
    let l = learner();
    let mut s = typist(&l, true);
    s.keys("ulpbd");
    let at = s.find("双频");
    s.act(Action::Pin(at));
    s.act(Action::Reset);
    assert_eq!(shown(&s.keys("ulpb"))[0], "双频");
}

#[test]
fn while_the_form_key_is_lit_the_keys_are_pinyin() {
    let mut s = on();
    s.keys("ulpbf");
    let page = s.s.aux_by_key(true).expect("read again");
    assert!(!row(&page).contains('·'), "{}", row(&page));
    assert_eq!(row(&s.s.aux_by_key(false).expect("read again")), "shuang pin ·f");
}

#[test]
fn a_character_chosen_for_a_syllable_tapped_holds_and_the_code_after_it_is_of_that_one() {
    for (key, first, code) in [('d', "双频", true), ('k', "双频k", false)] {
        let mut s = on();
        s.keys("ulpb");
        let listed = s.act(Action::Tap(8));
        let at = shown(&listed).iter().position(|t| t == "频").unwrap_or_else(|| panic!("{:?}", shown(&listed)));
        assert_eq!(shown(&s.act(Action::Pick(at as i32)))[0], "双频");
        s.act(Action::Cursor(i32::MAX));
        let page = s.key(key);
        assert_eq!((shown(&page)[0].as_str(), row(&page).contains('·')), (first, code), "{:?}", shown(&page));
    }
}

// key to key the decoder keeps what the keys before read, and the code after them changes with none of them
#[test]
fn the_last_characters_asked_of_give_what_a_decode_from_nothing_does_key_after_key() {
    let l = words();
    let scorer = ModelScores(&l.data.model);
    let tables = ["yfkdtb", "fk", "d", "", "yk", "kdf"].map(|codes| {
        let of = |c: &char| CODES.lines().any(|l| l.starts_with(*c) && codes.contains(l.chars().nth(2).unwrap()));
        "双霜拼频品法发分的".chars().filter(of).map(u32::from).collect::<Vec<u32>>()
    });
    let fixes = Corrections { twice: true, missed: true, swapped: true };
    let scheme = ShuangpinScheme::named("XIAOHE").unwrap();
    let segmenter = ShuangpinSegmenter::new(scheme, &[], true, true).with_neighbours(true).with_corrections(fixes);
    let typed = ["ulpb", "ulpb", "ulpbfa", "ulpb", "ulpbdt", "ulpbfafa", "ul", "ulpbfg", "ulpbfgde", "ulpbf", "ulpbfg"];
    let mut kept: Option<DecoderState> = None;
    for (step, keys) in typed.iter().cycle().take(tables.len() * typed.len()).enumerate() {
        let may = &tables[step % tables.len()];
        let fits = |c: u32| may.contains(&c);
        let graph = segmenter.segment_typed(
            &u16s(keys),
            &Typed { goes_on: true, by_hand: Some(&[true; 8][..keys.len()]), ..Typed::default() },
        );
        let decode = |state: Option<DecoderState>| {
            let mut parts = DecoderParts::new(&l.data.dictionary, &l.data.vocabulary, &scorer);
            parts.last_fits = Some(&fits);
            let mut decoder = match state {
                Some(s) => Decoder::with_state(parts, s),
                None => Decoder::new(parts),
            };
            let d = decoder.decode(&graph, -1, -1);
            let said =
                |c: &[Candidate]| c.iter().map(|c| format!("{} {} {}", c.text, c.end, c.score)).collect::<Vec<_>>();
            ((said(&d.sentences), said(&d.words)), decoder.into_state())
        };
        let (anew, _) = decode(None);
        let (on, state) = decode(kept.take());
        assert_eq!(on, anew, "step {step}: {keys}");
        kept = Some(state);
    }
}

const ALL: Corrections = Corrections { twice: true, missed: true, swapped: true };

// slips read, over words whose keys and codes are each other's
fn corrected(direct: bool) -> Typist {
    const WORDS: &str = "容 rong bk\n冰 bing ds\n多 duo xx\n下 xia au\n吃 chi iy\n春 chun dy\n盾 dun tr\n双 shuang pb\n拼 pin fk\n品 pin kk\n\
        你 ni rx\n我 wo pg\n能 neng sy\n睡 shui mi\n觉 jiao wj\n吗 ma km";
    let rows: Vec<Vec<&str>> = WORDS.lines().map(|l| l.split(' ').collect()).collect();
    // keys are read as swapped between two syllables of a word
    let mut words: Vec<_> = rows.iter().map(|r| (r[0], -4.0, r[1])).collect();
    words.extend([
        ("容冰", -2.0, "rong bing"),
        ("多下", -2.0, "duo xia"),
        ("吃春", -2.0, "chi chun"),
        ("春盾", -2.0, "chun dun"),
        ("双拼", -2.0, "shuang pin"),
        ("睡觉", -2.0, "shui jiao"),
    ]);
    let codes: String = rows.iter().map(|r| format!("{}={}\n", r[0], r[2])).collect();
    Learner::new(lexicon(&words, &[])).letters(|p| {
        let scheme = ShuangpinScheme::named("XIAOHE").unwrap();
        p.segmenter = Keys::Plain(Box::new(ShuangpinSegmenter::new(scheme, &[], true, true).with_corrections(ALL)));
        p.spell = true;
        p.direct = direct.then(|| {
            let table = Rc::new(AuxTable::parse(codes.as_bytes()).unwrap().table);
            DirectParts {
                table: Box::new(move || Some(table.clone())),
                keys: AuxKeys::Letters,
                rerankers: [None, None],
            }
        });
    })
}

/// What [text] picked puts in, or the row it leaves and what Enter then puts in.
fn picked(s: &mut Typist, text: &str) -> (String, String) {
    let page = s.take(text);
    if page.commit.is_empty() {
        (row(&page), lossy(&s.act(Action::CommitRaw).commit))
    } else {
        (String::new(), lossy(&page.commit))
    }
}

#[test]
fn a_character_picked_over_keys_swapped_leaves_the_keys_after_it() {
    // 容 is rs and its code bk, 多 do and xx: the keys left are a code of the one picked as well
    for (keys, text) in [("rbsk", "容"), ("dxox", "多")] {
        let mut s = corrected(true);
        let page = s.keys(keys);
        assert_eq!(hint(&page, text), "", "{keys}: listed without its code");
        let (off, on) = (picked(&mut corrected(false).typed(keys), text), picked(&mut s, text));
        assert!(off.1.len() > text.len(), "{keys}: {off:?}");
        assert_eq!(on.1, off.1, "{keys}");
    }
}

// a word or two with a slip in the first and a key or two after, the same at every run
fn at_random(n: usize) -> impl Iterator<Item = String> {
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move |of: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 32) as usize % of
    };
    const WORDS: [&str; 5] = ["rsbk", "doxx", "iiiy", "iydy", "ulpb"];
    const CODES: [&str; 8] = ["", "", "", "b", "bk", "x", "xx", "tr"];
    (0..n).map(move |_| {
        let mut keys: Vec<u8> = (0..1 + next(2)).flat_map(|_| WORDS[next(WORDS.len())].bytes()).collect();
        let at = next(4);
        match next(4) {
            0 => keys.insert(at, keys[at]),
            1 => drop(keys.remove(at)),
            // the last key of one syllable and the first of the next
            _ => keys.swap(1, 2),
        }
        String::from_utf8(keys).unwrap() + CODES[next(CODES.len())]
    })
}

// a slip in the last syllable and a code: read as pinyin alone, most are other syllables before the code's keys
fn read_otherwise() -> impl Iterator<Item = String> {
    ["rs", "bk", "ii", "ul", "ng", "do"].into_iter().flat_map(|a| ["ydtr", "ydt", "bpf"].map(|b| format!("{a}{b}")))
}

#[test]
fn a_candidate_without_its_code_takes_the_keys_it_does_with_the_setting_off() {
    let (mut picks, mut over_two) = (0, 0);
    for keys in at_random(150) {
        let page = corrected(true).keys(&keys);
        let off = shown(&corrected(false).keys(&keys));
        for text in shown(&page).iter().filter(|t| hint(&page, t).is_empty() && off.contains(t)) {
            let [on, off] = [true, false].map(|direct| picked(&mut corrected(direct).typed(&keys), text));
            assert_eq!(on.1, off.1, "{keys}: {text}, {on:?}, {off:?}");
            picks += 1;
            over_two += usize::from(page.preedit_marks.len() == 2);
        }
    }
    assert!(picks > 150 && over_two > 20, "{picks} {over_two}");
}

#[test]
fn a_syllable_tapped_lists_its_own_characters_or_none() {
    let said = |s: &Snapshot, i: usize| {
        let (from, to) = s.preedit_syllables[i];
        lossy(&s.preedit[from as usize..=to as usize])
    };
    let mut listed = [0; 2];
    for keys in ["doiiiydytr".to_owned()].into_iter().chain(read_otherwise()).chain(at_random(150)) {
        let page = corrected(true).keys(&keys);
        for i in 0..page.preedit_syllables.len() {
            let after = corrected(true).typed(&keys).act(Action::Tap(page.preedit_syllables[i].0 + 1));
            let at = after.syllable_listed;
            if at >= 0 {
                assert_eq!(said(&after, at as usize), said(&page, i), "{keys}: {} and {}", row(&page), row(&after));
            }
            listed[usize::from(at >= 0)] += 1;
        }
        if row(&page).contains('·') {
            let on_code = page.preedit.len() as i32 - 1;
            assert_eq!(corrected(true).typed(&keys).act(Action::Tap(on_code)).syllable_listed, -1, "{}", row(&page));
        }
    }
    assert!(listed[1] > 50, "{listed:?}");
}

#[test]
fn a_tap_goes_back_to_the_piece_it_is_on_and_to_none_from_the_pinyin() {
    let typed = |keys: &str, direct: bool| {
        let mut s = corrected(direct).typed(&format!("niwo{keys}"));
        s.take("你");
        let page = s.take("我");
        (s, page)
    };
    let mut other = 0;
    for keys in ["doiiiydytr", "gnuvjnmakm"].map(str::to_owned).into_iter().chain(read_otherwise()).chain(at_random(50))
    {
        let (_, page) = typed(&keys, true);
        assert!(row(&page).starts_with("你我"), "{keys}: {}", row(&page));
        let off = row(&typed(&keys, false).1);
        other += usize::from(row(&page).split_once(" ·").is_some_and(|(before, _)| !off.starts_with(before)));
        for at in 0..=page.preedit.len() as i32 {
            for action in [Action::Tap(at), Action::Cursor(at)] {
                let after = typed(&keys, true).0.act(action.clone());
                let back = shown(&after).into_iter().next().filter(|t| t == "你" || t == "我");
                // a piece's end is its own
                let on = ["你", "你", "我"].get(at as usize).map(|&t| t.to_owned());
                assert_eq!(back, on, "{keys}: {action:?} in {}, then {}", row(&page), row(&after));
                if at <= 2 {
                    let off = typed(&keys, false).0.act(action);
                    assert_eq!((row(&after), after.cursor), (row(&off), off.cursor), "{keys}: {at}");
                }
            }
        }
    }
    assert!(other > 5, "{other}");
}

fn direct(codes: &str, keys: AuxKeys) -> DirectParts<'static> {
    let table = Rc::new(AuxTable::parse(codes.as_bytes()).unwrap().table);
    DirectParts { table: Box::new(move || Some(table.clone())), keys, rerankers: [None, None] }
}

// @Uat("SP-141")
#[test]
fn in_full_pinyin_the_keys_are_the_code_at_the_end_alone() {
    let l = learner();
    let mut s = l.letters(|p| p.direct = Some(direct(CODES, AuxKeys::Letters)));
    assert_eq!(row(&s.keys("shuangpinf")), "shuang pin ·f");
    assert!(!row(&s.act(Action::Step(-1))).contains('·'), "the cursor in the row");
    assert_eq!(row(&s.act(Action::Step(1))), "shuang pin ·f");
    assert!(!row(&s.s.aux_by_key(true).expect("read again")).contains('·'), "形 lit");
    assert_eq!(row(&s.s.aux_by_key(false).expect("read again")), "shuang pin ·f");
    assert_eq!(row(&s.key('k')), "shuang pin ·fk");
    assert_eq!(row(&s.act(Action::Backspace)), "shuang pin ·f");
    assert_eq!(row(&s.act(Action::Backspace)), "shuang pin");
    assert!(!row(&s.keys("'f")).contains('·'), "分词");
    s.act(Action::Reset);
    s.keys("shuangpinf");
    assert_eq!(s.take("双拼").commit, u16s("双拼"));
    s.act(Action::Reset);
    assert_eq!(l.whole().0, "qp:shuangpin", "learned without the code");
}

// @Uat("SP-141")
#[test]
fn after_a_syllable_taken_off_the_bar_a_key_is_pinyin() {
    let nine = NineKeyLetters::standard();
    let l = Learner::new(lexicon(&[("你", -3.0, "ni"), ("你好", -2.0, "ni hao"), ("好", -3.0, "hao")], &[]));
    let keys = AuxKeys::Nine(nine.clone());
    // 你's code is h, on 好's first key
    let mut s = l.nine_keys(|p| p.direct = Some(direct("你=h\n", keys)));
    assert_eq!(row(&s.keys("644")), "ni ·h");
    let taken = |s: &mut Typist, page: &Snapshot, text: &str| {
        let at = bar(page).iter().position(|t| t == text).unwrap_or_else(|| panic!("{text} in {:?}", bar(page)));
        s.act(Action::Syllable { index: at as i32, of: -1 })
    };
    let page = s.act(Action::Backspace);
    assert_eq!(row(&taken(&mut s, &page, "ni")), "ni");
    // taken as by 分词: what follows is the next syllable's
    assert_eq!(row(&s.key('4')), "ni'h");
}

// @Uat("SP-141")
#[test]
fn a_syllable_a_key_short_before_the_code_is_learned_as_without_it() {
    let words = [("中", -3.0, "zhong"), ("国", -3.0, "guo"), ("中国", -2.0, "zhong guo")];
    // one letter left out of the last syllable: only the code after it says there is more
    for (keys, text, read) in
        [("zhogk", "中", "中(zhong)"), ("zhogkk", "中", "中(zhong)"), ("zhonggok", "中国", "中国(zhong guo)")]
    {
        let l = Learner::new(lexicon(&words, &[]));
        let mut s = l.letters(|p| {
            let seg = PinyinSegmenter::with(&[], false, false).with_corrections(ALL).with_initials_alone(false);
            p.segmenter = Keys::Plain(Box::new(seg));
            p.direct = Some(direct("中=kk\n国=ky\n", AuxKeys::Letters));
        });
        let page = s.keys(keys);
        assert!(!hint(&page, text).is_empty(), "{keys}: {:?} by its code", shown(&page));
        assert_eq!(s.take(text).commit, u16s(text));
        s.act(Action::Reset);
        assert!(l.rows()[0].contains(read), "{keys}: {:?}", l.rows());
    }
}

type Picks = Rc<RefCell<Vec<(usize, Vec<String>)>>>;

/// Keeps what the reading of [letters] of a code gives the sentence model.
struct Seen {
    letters: usize,
    picks: Picks,
}

impl SentencePicker for Seen {
    fn pick(&mut self, _: &[u16], readings: &[Text], _: &[f32]) -> usize {
        self.picks.borrow_mut().push((self.letters, readings.iter().map(|t| lossy(t)).collect()));
        0
    }
}

// @Uat("SP-141")
#[test]
fn the_sentence_model_reads_only_the_sentences_that_fit_the_code() {
    let picks = Picks::default();
    let l = learner();
    let mut s = l.letters(|p| {
        let seen = |letters| Some(Box::new(Seen { letters, picks: picks.clone() }) as Box<dyn SentencePicker>);
        p.direct = Some(DirectParts { rerankers: [seen(1), seen(2)], ..direct(CODES, AuxKeys::Letters) });
    });
    // no character has a code from q
    let mut wrong = Vec::new();
    for (typed, reads) in [("shuangpinfk", true), ("pinshuangyx", true), ("shuangpinqq", false)] {
        s.act(Action::Reset);
        let mut read = false;
        for (i, key) in typed.char_indices() {
            s.key(key);
            for (letters, texts) in picks.borrow_mut().drain(..) {
                let code = &typed[i + 1 - letters..=i];
                let fits = |t: &String| CODES.contains(&format!("{}={code}", t.chars().next_back().unwrap()));
                if !texts.iter().all(fits) {
                    wrong.push(format!("{} with {code}: {texts:?}", &typed[..=i]));
                }
                read = true;
            }
        }
        if read != reads {
            wrong.push(format!("{typed}: asked {read}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
