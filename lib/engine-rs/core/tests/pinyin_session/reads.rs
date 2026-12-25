// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What is read and kept: a list read further moves nothing shown, readings kept read as read anew, the word before
//! as the model splits the text.

use crate::touch::Board;
use crate::typist::{Learner, Lexicon, Typist, before, ids, lexicon, shown};
use std::collections::VecDeque;
use youmo_engine::data::PinyinDictionary;
use youmo_engine::lattice::{DEFAULT_WORDS, UserWords};
use youmo_engine::learn::habit_ranker::{ALONE_WORDS, Tier};
use youmo_engine::pinyin::{
    GROUP_SYMBOLS, GroupedShuangpinSegmenter, Near, NineKeyLetters, PinyinSegmenter, Segmenter, ShuangpinScheme,
    ShuangpinSegmenter, T9Segmenter, Touch, ZhuyinKeys, syllables,
};
use youmo_engine::session::reading::reading;
use youmo_engine::session::{Action, Keys, Session, Snapshot};
use youmo_engine::text::{Text, lossy, u16s};

fn listed(s: &mut Typist, count: i32) -> Vec<String> {
    s.s.candidates(0, count).iter().map(|c| lossy(&c.text)).collect()
}

fn pick(s: &mut Typist, keys: &str, text: &str) {
    s.keys(keys);
    let at = listed(s, 200).iter().position(|t| t == text).unwrap_or_else(|| panic!("{text}"));
    s.act(Action::Pick(at as i32));
    s.act(Action::Reset);
}

// read as a host reads: the bar's page, its first chunks, the panel; nothing it was handed moves
fn nothing_moves(s: &mut Typist) {
    let mut had = listed(s, 7);
    for n in [16, 39, 53, 101, 200] {
        let now = listed(s, n);
        assert_eq!(had, now[..had.len()], "read on to {n}");
        had = now;
    }
}

// more words than the decoder's first read
fn many() -> Vec<String> {
    (0..DEFAULT_WORDS as u32 + 16).map(|i| char::from_u32(0x5000 + i).unwrap().to_string()).collect()
}

/// k y in 自然码 is kuai, or 可以 by its initials: the decoder's first read lacks it.
#[test]
fn a_word_typed_once_read_by_its_initials_is_in_the_first_read_and_nothing_moves() {
    let many = many();
    let mut words: Vec<(&str, f32, &str)> =
        many.iter().enumerate().map(|(i, c)| (c.as_str(), -2.0 - i as f32 * 0.01, "kuai")).collect();
    words.extend([("可以", -3.0, "ke yi"), ("先", -2.0, "xian"), ("现", -2.1, "xian")]);
    let mut s = Learner::new(lexicon(&words, &[])).ziranma(|p| p.page_size = 7);
    pick(&mut s, "keyi", "可以");
    s.keys("kyxm");
    assert!(listed(&mut s, 16).contains(&"可以".to_string()));
    nothing_moves(&mut s);
    // a pick is of what the page shows, though read on since
    let page = shown(&s.act(Action::NextPage));
    listed(&mut s, 200);
    assert!(lossy(&s.act(Action::Select(0)).preedit).starts_with(&page[0]));
}

#[test]
fn of_more_words_typed_under_one_code_the_first_read_takes_the_first_few() {
    let typed = ["可以", "克意", "可依", "刻意"];
    let many = many();
    let mut words: Vec<(&str, f32, &str)> =
        many.iter().enumerate().map(|(i, c)| (c.as_str(), -2.0 - i as f32 * 0.01, "kuai")).collect();
    words.extend(typed.iter().enumerate().map(|(i, w)| (*w, -3.0 - i as f32 * 0.1, "ke yi")));
    words.extend([("先", -2.0, "xian"), ("现", -2.1, "xian")]);
    let mut s = Learner::new(lexicon(&words, &[])).ziranma(|p| p.page_size = 7);
    for w in typed {
        pick(&mut s, "keyi", w);
    }
    s.keys("kyxm");
    let first: Vec<String> = listed(&mut s, 16).into_iter().filter(|t| typed.contains(&t.as_str())).collect();
    assert_eq!(first, typed[..ALONE_WORDS]);
    nothing_moves(&mut s);
}

#[test]
fn a_word_lifted_under_its_initials_stays_where_the_first_read_put_it() {
    let many: Vec<String> = many().iter().map(|c| format!("{c}剑")).collect();
    let mut words: Vec<(&str, f32, &str)> = many.iter().map(|w| (w.as_str(), -3.0, "shi jian")).collect();
    words.extend([("剑", -2.0, "jian"), ("时间", -6.0, "shi jian")]);
    let mut s = Learner::new(lexicon(&words, &[])).letters(|p| p.page_size = 7);
    for _ in 0..2 {
        pick(&mut s, "shijian", "时间");
    }
    s.keys("sj");
    assert!(listed(&mut s, 7).contains(&"时间".to_string()));
    nothing_moves(&mut s);
}

fn pieces() -> Lexicon {
    lexicon(
        &[
            ("他", -2.0, "ta"),
            ("点", -3.0, "dian"),
            ("了", -2.0, "le"),
            ("了他", -6.0, "le ta"),
            ("点了", -3.5, "dian le"),
            ("带来", -3.0, "dai lai"),
            ("说", -2.5, "shuo"),
            ("我", -2.0, "wo"),
            ("和", -2.0, "he"),
            ("你", -2.0, "ni"),
            ("我和你", -7.0, "wo he ni"),
            ("好", -2.5, "hao"),
        ],
        &[],
    )
}

// dl after [text]; what it shows
fn dl(s: &mut Typist, text: &str) -> Vec<String> {
    s.act(Action::Reset);
    s.context(before(text));
    shown(&s.keys("dl"))
}

/// Neither 了他 nor 我和你, words of the dictionary the model does not split the text into.
#[test]
fn the_word_before_is_the_last_as_the_model_reads_the_text() {
    let l = Learner::new(pieces());
    let mut s = l.letters(|_| {});
    let pairs = || -> Vec<String> {
        l.log.lock().unwrap().state().pairs.keys().map(|p| lossy(&p.prev) + "|" + &lossy(&p.next)).collect()
    };
    assert_eq!(dl(&mut s, "他点了他")[0], "带来");
    for _ in 0..2 {
        dl(&mut s, "我说他");
        s.take("点了");
    }
    assert_eq!(pairs(), ["他|点了"]);
    assert_eq!(dl(&mut s, "他点了他")[0], "点了");
    assert_eq!(s.s.why(0).unwrap().tier, Some(Tier::FirstHere));
    s.act(Action::Reset);
    s.context(before("我和你"));
    s.keys("hao");
    assert_eq!(s.first(), "好");
    assert!(pairs().contains(&"你|好".to_string()));
}

#[test]
fn a_word_picked_twice_after_an_unpin_is_first() {
    let l = Learner::new(pieces());
    let mut s = l.letters(|_| {});
    for _ in 0..3 {
        dl(&mut s, "我");
        s.act(Action::Pick(0));
    }
    let after_him = |s: &mut Typist| dl(s, "他")[0].clone();
    assert_eq!(after_him(&mut s), "带来");
    s.take("点了");
    after_him(&mut s);
    let at = s.find("点了");
    s.act(Action::Pin(at));
    assert_eq!(listed(&mut s, 1), ["点了"]);
    s.take("带来");
    after_him(&mut s);
    let at = s.find("点了");
    s.act(Action::Unpin(at));
    s.take("点了");
    assert_eq!(after_him(&mut s), "带来");
    s.take("点了");
    assert_eq!(after_him(&mut s), "点了");
}

// the dictionary as a user's words, its nodes numbered from [base]
struct AsOwn<'a> {
    of: &'a PinyinDictionary<'a>,
    base: i32,
}

impl UserWords for AsOwn<'_> {
    fn root(&self) -> i32 {
        self.base
    }
    fn child(&self, node: i32, syllable: i32) -> i32 {
        let at = self.of.child(node - self.base, syllable);
        if at < 0 { at } else { at + self.base }
    }
    fn child_count(&self, node: i32) -> i32 {
        self.of.child_count(node - self.base)
    }
    fn word_count(&self, node: i32) -> i32 {
        self.of.word_count(node - self.base)
    }
    fn word(&self, node: i32, index: i32) -> i32 {
        self.of.word(node - self.base, index)
    }
    fn text(&self, _word: i32) -> Vec<u16> {
        Vec::new()
    }
}

/// A key read alone is an initial, and a key tapped towards its neighbour a slip only where it is read as that one.
#[test]
fn a_word_is_read_over_a_slip_only_where_a_key_reads_as_its_neighbour() {
    let l = lexicon(&[("下面", -3.0, "xia mian"), ("他", -2.0, "ta"), ("呀", -2.0, "ya")], &[]);
    let keys =
        ShuangpinSegmenter::new(ShuangpinScheme::named("ZIRANMA").unwrap(), &[], true, true).with_neighbours(true);
    // the first key tapped at its left edge
    let towards = |left: char, right: char| -> Vec<Option<Touch>> {
        let near = |char: char, nx: f32| Near { char: char as u16, nx, ny: 0.0, nw: 1.0, nh: 1.0, stacked: false };
        let near = vec![near(left, -1.0), near(right, 1.0)];
        vec![Some(Touch { dx: -0.45, dy: 0.0, width_dp: 40.0, height_dp: 56.0, stacked: false, near }), None]
    };
    for (typed, word, touches, slipped) in [
        ("xwmm", "下面", None, false),
        ("xm", "下面", None, false),
        ("ta", "他", Some(towards('r', 'y')), false),
        ("ya", "他", Some(towards('t', 'u')), true),
    ] {
        let graph = keys.segment_touched(&u16s(typed), None, touches.as_deref());
        let id = l.index.find(&u16s(word));
        let r = reading(&graph, graph.start, graph.end(), id, &l.data.dictionary, None, &mut |_, _| Vec::new());
        assert_eq!(r.map(|r| !r.slips.is_empty()), Some(slipped), "{typed} as {word}");
    }
    // a user's word whose nodes lie beyond the dictionary's
    let graph = keys.segment("xm");
    let own = AsOwn { of: &l.data.dictionary, base: 1000 };
    let id = l.index.find(&u16s("下面"));
    let r = reading(&graph, graph.start, graph.end(), id, &l.data.dictionary, Some(&own), &mut |_, _| Vec::new());
    assert_eq!(r.map(|r| r.syllables), Some(ids("xia mian")));
}

/// Down the dictionary's few children, or by asking for each syllable the keys may read: one answer, by the same way.
#[test]
fn a_word_over_keys_alone_is_read_the_same_whichever_way_it_is_walked() {
    let l = lexicon(
        &[
            ("下面", -3.0, "xia mian"),
            ("什么", -2.0, "shen me"),
            ("什么时候", -3.0, "shen me shi hou"),
            ("时候", -2.0, "shi hou"),
            ("你好", -2.0, "ni hao"),
            ("你", -2.0, "ni"),
            ("小明", -3.0, "xiao ming"),
        ],
        &[],
    );
    let dictionary = &l.data.dictionary;
    let own = AsOwn { of: dictionary, base: 0 };
    let ziranma = ShuangpinScheme::named("ZIRANMA").unwrap();
    let mut random = Random(7);
    let mut read = 0;
    for letters in [None, Some(NineKeyLetters::g18()), Some(NineKeyLetters::g14()), Some(NineKeyLetters::nine_sp())] {
        for _ in 0..200 {
            let pieces = ["x", "m", "u", "f", "h", "n", "xw", "mm", "uf", "ui", "hb", "ni", "hk", "xc", "my"];
            let typed: String = (0..=random.next(4)).map(|_| pieces[random.next(pieces.len())]).collect();
            let graph = match letters {
                None => ShuangpinSegmenter::new(ziranma, &[], true, true).segment(&typed),
                Some(k) => {
                    let codes: Text = typed.chars().map(|c| k.key(c as u16)).collect();
                    GroupedShuangpinSegmenter::new(ziranma, k, &[], true).segment(&lossy(&codes))
                }
            };
            for (from, word) in (graph.start..graph.end()).flat_map(|f| (1..8).map(move |w| (f, w))) {
                let of = |own: Option<&dyn UserWords>| {
                    let r = reading(&graph, from, graph.end(), word, dictionary, own, &mut |_, _| Vec::new());
                    r.map(|r| (r.syllables, r.ends, r.exact, r.edges))
                };
                let walked = of(None);
                read += usize::from(walked.as_ref().is_some_and(|r| r.3.iter().any(|&e| graph.is_abbreviation(e))));
                assert_eq!(walked, of(Some(&own)), "{typed} from {from}: {word}");
            }
        }
    }
    assert!(read > 30, "{read} read over keys alone");
}

pub struct Random(pub u64);

impl Random {
    // under [n]
    pub fn next(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    fn part(&mut self) -> f32 {
        self.next(1000) as f32 / 1000.0
    }
}

const WORDS: &[(&str, f32, &str)] = &[
    ("可以", -3.0, "ke yi"),
    ("行", -2.0, "xing/hang"),
    ("银行", -3.0, "yin hang"),
    ("长", -2.0, "chang/zhang"),
    ("行长", -3.5, "hang zhang"),
    ("长安", -3.5, "chang an"),
    ("下面", -3.0, "xia mian"),
    ("先", -2.0, "xian"),
    ("西安", -3.5, "xi an"),
    ("你好", -3.0, "ni hao"),
    ("你", -2.0, "ni"),
    ("好", -2.0, "hao"),
    ("什么", -2.0, "shen me"),
    ("时候", -2.0, "shi hou"),
    ("重", -2.0, "zhong/chong"),
    ("中", -2.0, "zhong"),
    ("了", -1.5, "le/liao"),
    ("和", -2.0, "he/huo"),
    ("我", -2.0, "wo"),
    ("在", -2.0, "zai"),
];

type KeysOf = Box<dyn Fn(&str) -> Text>;

struct On {
    name: &'static str,
    keys: fn() -> Keys<'static>,
    // how a syllable is typed
    typed: KeysOf,
    board: Option<Board>,
    spell: bool,
}

fn boards() -> Vec<On> {
    fn ziranma() -> &'static ShuangpinScheme {
        ShuangpinScheme::named("ZIRANMA").unwrap()
    }
    fn grouped(letters: &'static NineKeyLetters) -> Keys<'static> {
        Keys::Keyed(Box::new(GroupedShuangpinSegmenter::new(ziranma(), letters, &[], true).with_neighbours(true)))
    }
    fn on(letters: &'static NineKeyLetters) -> KeysOf {
        Box::new(|s| {
            let code = ziranma().encode(ids(s)[0]).unwrap();
            code.chars().map(|c| letters.key(c as u16)).collect()
        })
    }
    fn zhuyin(code: fn(char) -> u16) -> KeysOf {
        Box::new(move |s| {
            String::from_utf16(youmo_engine::pinyin::Zhuyin::of_spelling(s).unwrap())
                .unwrap()
                .chars()
                .map(code)
                .collect()
        })
    }
    fn g18() -> &'static NineKeyLetters {
        NineKeyLetters::g18()
    }
    fn g14() -> &'static NineKeyLetters {
        NineKeyLetters::g14()
    }
    fn t9(letters: &'static NineKeyLetters, abbreviations: bool, slips: bool) -> Keys<'static> {
        Keys::Keyed(Box::new(T9Segmenter::new(&[], abbreviations, letters, slips)))
    }
    let standard = NineKeyLetters::standard();
    vec![
        On { name: "18 keys", keys: || grouped(g18()), typed: on(g18()), board: Some(Board::g18()), spell: false },
        On { name: "14 keys", keys: || grouped(g14()), typed: on(g14()), board: Some(Board::g14()), spell: false },
        On {
            name: "nine keys 双拼",
            keys: || grouped(NineKeyLetters::nine_sp()),
            typed: on(NineKeyLetters::nine_sp()),
            board: None,
            spell: false,
        },
        On {
            name: "full pinyin",
            keys: || Keys::Plain(Box::new(PinyinSegmenter::with(&[], true, true))),
            typed: Box::new(u16s),
            board: Some(Board::letters()),
            spell: false,
        },
        On {
            name: "双拼",
            keys: || Keys::Plain(Box::new(ShuangpinSegmenter::new(ziranma(), &[], true, true).with_neighbours(true))),
            typed: Box::new(|s| u16s(&ziranma().encode(ids(s)[0]).unwrap())),
            board: Some(Board::letters()),
            spell: true,
        },
        On {
            name: "nine keys",
            keys: || t9(NineKeyLetters::standard(), true, true),
            typed: Box::new(|s| s.chars().map(|c| standard.key(c as u16)).collect()),
            board: Some(Board::nine()),
            spell: true,
        },
        On {
            name: "大千",
            keys: || t9(ZhuyinKeys::dachen(), false, false),
            typed: zhuyin(|c| ZhuyinKeys::symbol_code(c as u16).unwrap()),
            board: None,
            spell: true,
        },
        On {
            name: "注音九键",
            keys: || t9(ZhuyinKeys::nine(), false, false),
            typed: zhuyin(|c| ZhuyinKeys::group_code(GROUP_SYMBOLS.iter().position(|g| g.contains(c)).unwrap())),
            board: None,
            spell: true,
        },
    ]
}

// what is typed next: mostly a word's keys in turn, whole or their initials, with wrong keys, steps and picks between
fn next(random: &mut Random, on: &On, typing: &mut VecDeque<u16>, page: &Snapshot) -> Action {
    match random.next(100) {
        0..10 => return Action::Backspace,
        10..18 => return Action::Step(-1 - random.next(3) as i32),
        18..21 => return Action::Step(1 + random.next(2) as i32),
        21..29 if !page.candidates.is_empty() => {
            return Action::Select(random.next(page.candidates.len().min(6)) as i32);
        }
        29..31 => return Action::Reset,
        _ => {}
    }
    let syllable = |random: &mut Random| -> Vec<&str> {
        let readings = WORDS[random.next(WORDS.len())].2;
        readings.split('/').nth(random.next(2)).unwrap_or(readings.split('/').next().unwrap()).split(' ').collect()
    };
    if typing.is_empty() {
        let alone = random.next(4) == 0;
        for s in syllable(random) {
            let keys = (on.typed)(s);
            typing.extend(if alone { &keys[..1] } else { &keys });
        }
    }
    let wrong = random.next(6) == 0;
    let char = if wrong { (on.typed)(syllable(random)[0])[0] } else { typing.pop_front().unwrap() };
    let at = if random.next(2) == 0 { random.part() } else { f32::NAN };
    let touched = random.next(3) == 0;
    let (dx, dy) = (random.part() - 0.5, random.part() - 0.5);
    let touch = on.board.as_ref().filter(|_| touched).map(|b| b.tap(char, dx, dy));
    Action::Key { char, glided: false, at, touch, caps_lock: false }
}

// how each of the first few reads
fn readings(s: &mut Typist, page: &Snapshot) -> Vec<Option<Vec<(String, String)>>> {
    let spelled = |ids: &[i32]| ids.iter().map(|&i| syllables().spelling(i)).collect::<Vec<_>>().join(" ");
    (0..page.candidates.len().min(6) as i32)
        .map(|i| Some(s.s.reading_of(i)?.iter().map(|w| (w.text.clone(), spelled(&w.syllables))).collect()))
        .collect()
}

#[test]
fn readings_kept_from_key_to_key_read_as_read_anew() {
    let words = lexicon(WORDS, &[]);
    for on in boards() {
        for seed in 1..=3 {
            let typist = |keeps: bool| {
                let l = Learner::new(words);
                let mut s = l.letters(|p| {
                    p.segmenter = (on.keys)();
                    p.spell = on.spell;
                    p.keys_shown = !on.spell;
                });
                s.s.set_keeps_readings(keeps);
                s
            };
            let (mut kept, mut anew) = (typist(true), typist(false));
            let mut random = Random(seed << 32 | 0x9E37_79B9);
            let mut typing = VecDeque::new();
            let mut page = anew.act(Action::Reset);
            kept.act(Action::Reset);
            for n in 0..300 {
                let action = next(&mut random, &on, &mut typing, &page);
                page = anew.act(action.clone());
                assert_eq!(kept.act(action), page, "{} seed {seed} act {n}", on.name);
                let (a, k) = (readings(&mut anew, &page), readings(&mut kept, &page));
                assert_eq!(k, a, "{} seed {seed} act {n}", on.name);
            }
            let (k, a) = (kept.s.readings_walked(), anew.s.readings_walked());
            assert!(k < a, "{} seed {seed}: {k} walked of {a}", on.name);
        }
    }
}
