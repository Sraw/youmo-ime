// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Whether a candidate reads along the code read with no slip: as each of its words walked on it, on random keys of
//! every keyboard, though only the words over keys read slipped are walked.

use crate::boards::scheme;
use crate::touches::{Keyboard, eighteen, letters};
use crate::typist::{Learner, Lexicon, lexicon};
use std::collections::HashMap;
use youmo_engine::data::{ModelScorer, NO_WORD};
use youmo_engine::lattice::{Candidate, Decoder, DecoderParts};
use youmo_engine::learn::record::kinds;
use youmo_engine::pinyin::{
    GroupedShuangpinSegmenter, NineKeyLetters, PinyinSegmenter, Segmenter, ShuangpinSegmenter, SlipCost, SyllableGraph,
    T9Segmenter, Touch, ZhuyinKeys,
};
use youmo_engine::session::commit_recorder::CommitRecorder;
use youmo_engine::session::habit_order::{Ctx, HabitOrder, Readings};
use youmo_engine::session::reading::reading;
use youmo_engine::session::{Cand, cand};
use youmo_engine::text::{Text, u16s};

fn words() -> Lexicon {
    let words = [
        ("你", -2.0, "ni"),
        ("好", -2.2, "hao"),
        ("你好", -2.5, "ni hao"),
        ("我", -2.0, "wo"),
        ("们", -2.5, "men"),
        ("我们", -2.6, "wo men"),
        ("他", -2.0, "ta"),
        ("的", -1.8, "de"),
        ("是", -2.0, "shi"),
        ("在", -2.1, "zai"),
        ("家", -2.4, "jia"),
        ("里", -2.4, "li"),
        ("家里", -3.0, "jia li"),
        ("击", -3.0, "ji"),
        ("夸", -3.0, "kua"),
        ("了", -2.0, "le"),
        ("击垮了", -4.5, "ji kua le"),
        ("课", -3.0, "ke"),
        ("看", -2.5, "kan"),
        ("完", -2.5, "wan"),
        ("看完", -3.0, "kan wan"),
        ("下", -2.5, "xia"),
        ("面", -2.5, "mian"),
        ("下面", -3.0, "xia mian"),
        ("先", -2.5, "xian"),
        ("吗", -2.5, "ma"),
        ("妈", -3.0, "ma"),
        ("什么", -2.5, "shen me"),
        ("时候", -2.5, "shi hou"),
        ("呀", -2.6, "ya"),
        ("压", -3.0, "ya"),
        ("鸭", -3.2, "ya"),
    ];
    lexicon(&words, &[])
}

const SYMBOLS: &str = "ㄅㄆㄇㄈㄉㄊㄋㄌㄍㄎㄏㄐㄑㄒㄓㄔㄕㄖㄗㄘㄙㄚㄛㄜㄝㄞㄟㄠㄡㄢㄣㄤㄥㄦㄧㄨㄩ";
const GROUPS: [&str; 11] = [
    "ㄅㄉㄚ",
    "ㄍㄐㄞ",
    "ㄓㄗㄢㄦ",
    "ㄆㄊㄛ",
    "ㄎㄑㄟ",
    "ㄔㄘㄣㄧ",
    "ㄇㄋㄜ",
    "ㄏㄒㄠㄡ",
    "ㄕㄙㄤㄨ",
    "ㄈㄌㄝ",
    "ㄖㄥㄩ",
];

struct Order {
    l: Lexicon,
    recorder: CommitRecorder,
}

impl Order {
    fn new() -> Self {
        let l = words();
        Order { l, recorder: CommitRecorder::new(&Learner::new(l).learn_to(kinds::FULL), None) }
    }

    fn reads(&self, graph: &SyllableGraph, whole: &SyllableGraph, c: &Cand, readings: &mut Readings) -> bool {
        let cx = Ctx {
            data: self.l.data,
            index: self.l.index,
            user: None,
            recorder: &self.recorder,
            tone_allows: None,
            added: &Vec::new,
            initials: true,
        };
        HabitOrder::reads_along(&cx, graph, whole, c, readings)
    }

    fn walk(&self, graph: &SyllableGraph, from: usize, to: usize, word: i32) -> Option<bool> {
        reading(graph, from, to, word, &self.l.data.dictionary, None, &mut |_, _| Text::new())
            .map(|r| !r.slips.is_empty())
    }

    // each word walked on [whole] from where the one before ended
    fn walked(&self, whole: &SyllableGraph, c: &Candidate) -> bool {
        let mut from = whole.start;
        c.words.iter().zip(&c.ends).all(|(&word, &to)| {
            let start = std::mem::replace(&mut from, to);
            word == NO_WORD || self.walk(whole, start, to, word).is_some()
        })
    }

    // the same with a word that reads no slip taken to read, past text kept as typed too
    fn trusting(&self, graph: &SyllableGraph, whole: &SyllableGraph, c: &Candidate) -> bool {
        let mut from = whole.start;
        c.words.iter().zip(&c.ends).all(|(&word, &to)| {
            let start = std::mem::replace(&mut from, to);
            word == NO_WORD
                || self
                    .walk(graph, start, to, word)
                    .is_some_and(|slips| !slips || self.walk(whole, start, to, word).is_some())
        })
    }

    fn decoded(&self, graph: &SyllableGraph) -> (Vec<Candidate>, Vec<Candidate>) {
        let scorer = ModelScorer(&self.l.data.model);
        let parts = DecoderParts::new(&self.l.data.dictionary, &self.l.data.vocabulary, &scorer);
        let d = Decoder::new(parts).decode(graph, NO_WORD, NO_WORD);
        (d.sentences, d.words)
    }

    // the decoder's candidates, each cut short after each word and with each word in turn kept as typed
    fn candidates(&self, graph: &SyllableGraph) -> Vec<Cand> {
        let (sentences, words) = self.decoded(graph);
        let mut out = Vec::new();
        for c in sentences.iter().chain(&words) {
            for n in 1..=c.words.len() {
                let (words, ends) = (&c.words[..n], &c.ends[..n]);
                out.push(cand(c.text.clone(), ends[n - 1], c.score, words.into(), ends.into()));
                for j in (0..n).filter(|&j| words[j] != NO_WORD) {
                    let mut kept = words.to_vec();
                    kept[j] = NO_WORD;
                    out.push(cand(c.text.clone(), ends[n - 1], c.score, kept, ends.into()));
                }
            }
        }
        out
    }

    fn id(&self, word: &str) -> i32 {
        self.l.index.find(&u16s(word))
    }
}

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % n
    }

    fn letters(&mut self, n: usize) -> String {
        (0..n).map(|_| (b'a' + self.below(26) as u8) as char).collect()
    }

    // half of them in the middle of their keys
    fn taps(&mut self, board: &Keyboard, keys: &[u16]) -> Vec<Option<Touch>> {
        let off = |r: &mut Random| r.below(1000) as f32 / 1000.0 - 0.5;
        let place = |r: &mut Random| if r.below(2) == 0 { (0.0, 0.0) } else { (off(r), off(r)) };
        keys.iter().map(|&c| (c, place(self))).map(|(c, (dx, dy))| Some(board.tap(c, dx, dy))).collect()
    }
}

fn keyed(letters: &NineKeyLetters, keys: &str) -> Vec<u16> {
    keys.encode_utf16().map(|c| letters.key(c)).collect()
}

fn nine_board(key: impl Fn(u16) -> u16) -> Keyboard {
    let rows = [("23", 3.8), ("456", 1.6), ("789", 1.6)];
    Keyboard::rows(rows.map(|(d, from)| (d.encode_utf16().map(&key).collect(), from, 2.2)).into())
}

fn nine_sp_board() -> Keyboard {
    nine_board(|d| NineKeyLetters::nine_sp().codes[(d - b'2' as u16) as usize])
}

fn fourteen() -> Keyboard {
    let rows = [("qetuo", 0.0), ("adgjl", 0.0), ("zcbm", 1.0)];
    Keyboard::rows(rows.map(|(k, from)| (keyed(NineKeyLetters::g14(), k), from, 2.0)).into())
}

// the number row's tones are no key here
fn dachen() -> Keyboard {
    let rows = [
        ("ㄅㄉ  ㄓ  ㄚㄞㄢㄦ", 10.0 / 11.0),
        ("ㄆㄊㄍㄐㄔㄗㄧㄛㄟㄣ", 1.0),
        ("ㄇㄋㄎㄑㄕㄘㄨㄜㄠㄤ", 1.0),
        ("ㄈㄌㄏㄒㄖㄙㄩㄝㄡㄥ", 0.85),
    ];
    let code = |c: u16| ZhuyinKeys::symbol_code(c).unwrap_or(c);
    Keyboard::lower(rows.map(|(k, width)| (k.encode_utf16().map(code).collect(), 0.0, width)).into())
}

fn zhuyin_nine() -> Keyboard {
    let rows = [0..3, 3..6, 6..9, 9..11];
    Keyboard::lower(rows.map(|r| (r.map(ZhuyinKeys::group_code).collect(), 1.4, 2.4)).into())
}

#[derive(Default)]
struct Counts {
    candidates: usize,
    read: usize,
    past_kept: usize,
    only_walked: usize,
    slipped: HashMap<&'static str, usize>,
}

impl Counts {
    fn check(
        &mut self,
        order: &Order,
        what: &'static str,
        keys: &dyn Segmenter,
        typed: &[u16],
        taps: &[Option<Touch>],
    ) {
        let graph = keys.segment_touched(typed, None, Some(taps));
        let whole = graph.without_slips();
        // one for every candidate, as a list has: a word's place read for one is what the next finds
        let mut readings = Readings::default();
        if (0..graph.edge_count()).any(|e| graph.is_slip(e)) {
            *self.slipped.entry(what).or_default() += 1;
        }
        for c in order.candidates(&graph) {
            let expected = order.walked(&whole, &c);
            let typed = String::from_utf16_lossy(typed);
            assert_eq!(order.reads(&graph, &whole, &c, &mut readings), expected, "{what} {typed} {c:?}");
            self.candidates += 1;
            self.read += usize::from(expected);
            self.past_kept += usize::from(expected && c.words[..c.words.len() - 1].contains(&NO_WORD));
            self.only_walked += usize::from(!expected && order.trusting(&graph, &whole, &c));
        }
    }
}

#[test]
fn a_candidate_reads_along_the_code_as_each_of_its_words_walked_on_it() {
    let order = Order::new();
    let mut r = Random(61);
    let mut counts = Counts::default();
    let said = ["ni", "hao", "wo", "men", "ta", "de", "shi", "zai", "jia", "li"];
    let said = [said, ["ji", "kua", "le", "ke", "kan", "wan", "xia", "mian", "ma", "ya"]].concat();
    // the floor the keyboards that read most slips have: 全拼's own reads too few to hold
    let full = PinyinSegmenter::with(&[], false, true).with_slip_cost(SlipCost::default());
    let schemes = ["XIAOHE", "ZIRANMA"];
    let shuangpin = schemes.map(|s| ShuangpinSegmenter::new(scheme(s), &[], true, true).with_neighbours(true));
    let t9 = |letters: &NineKeyLetters| T9Segmenter::new(&[], false, letters, true);
    let nine = t9(NineKeyLetters::standard());
    let grouped = [
        (NineKeyLetters::g18(), eighteen()),
        (NineKeyLetters::g14(), fourteen()),
        (NineKeyLetters::nine_sp(), nine_sp_board()),
    ]
    .map(|(l, board)| (l, board, GroupedShuangpinSegmenter::new(scheme("XIAOHE"), l, &[], true).with_neighbours(true)));
    let (zhuyin_26, zhuyin_9) = (t9(ZhuyinKeys::dachen()), t9(ZhuyinKeys::nine()));
    let (qwerty, digits, symbols, groups) = (letters(), nine_board(|d| d), dachen(), zhuyin_nine());
    let every: Vec<u16> = u16s(SYMBOLS);
    for _ in 0..400 {
        // syllables, some cut to their initial, now and then a stray letter
        let mut pinyin = String::new();
        for _ in 0..2 + r.below(3) {
            let s = said[r.below(said.len())];
            match r.below(6) {
                0 => pinyin.push_str(&s[..1]),
                1 => pinyin = pinyin + s + &r.letters(1),
                _ => pinyin.push_str(s),
            }
        }
        let typed = u16s(&pinyin);
        counts.check(&order, "全拼", &full, &typed, &r.taps(&qwerty, &typed));
        let typed = keyed(NineKeyLetters::standard(), &pinyin);
        counts.check(&order, "九键", &nine, &typed, &r.taps(&digits, &typed));
        // any letters: nearly every pair a syllable and every key an initial
        let n = 3 + r.below(7);
        let keys = r.letters(n);
        let typed = u16s(&keys);
        for s in &shuangpin {
            counts.check(&order, "双拼", s, &typed, &r.taps(&qwerty, &typed));
        }
        for (letters, board, s) in &grouped {
            let typed = keyed(letters, &keys);
            counts.check(&order, "双拼分组", s, &typed, &r.taps(board, &typed));
        }
        let spoken: Vec<u16> = (0..2 + r.below(6)).map(|_| every[r.below(every.len())]).collect();
        let typed: Vec<u16> = spoken.iter().map(|&y| ZhuyinKeys::symbol_code(y).unwrap()).collect();
        counts.check(&order, "注音", &zhuyin_26, &typed, &r.taps(&symbols, &typed));
        let group = |y: &u16| GROUPS.iter().position(|g| g.encode_utf16().any(|s| s == *y)).expect("a group");
        let typed: Vec<u16> = spoken.iter().map(|y| ZhuyinKeys::group_code(group(y))).collect();
        counts.check(&order, "注音", &zhuyin_9, &typed, &r.taps(&groups, &typed));
    }
    // enough of each kind to hold
    for kind in ["全拼", "九键", "双拼", "双拼分组", "注音"] {
        assert!(counts.slipped[kind] > 100, "{kind} {:?}", counts.slipped);
    }
    assert!(counts.read > 5000 && counts.read < counts.candidates, "{} {}", counts.read, counts.candidates);
    assert!(counts.past_kept > 200, "past text kept as typed: {}", counts.past_kept);
    assert!(counts.only_walked > 40, "told apart by the walk past it: {}", counts.only_walked);
}

// on a long code most words are over keys nothing reads slipped, and walking them all cost most of a key
#[test]
fn only_the_words_over_keys_read_slipped_are_walked() {
    let order = Order::new();
    let mut typed = keyed(NineKeyLetters::standard(), "womenzaijiali");
    typed.extend(u16s("99"));
    let board = nine_board(|d| d);
    let last = typed.len() - 1;
    let tap = |(i, &c): (usize, &u16)| Some(board.tap(c, 0.0, if i == last { -0.42 } else { 0.0 }));
    let taps: Vec<_> = typed.iter().enumerate().map(tap).collect();
    let graph =
        T9Segmenter::new(&[], false, NineKeyLetters::standard(), true).segment_touched(&typed, None, Some(&taps));
    let whole = graph.without_slips();
    assert!(graph.has_slips());
    let mut readings = Readings::default();
    let (mut over, mut not) = (0, 0);
    for c in order.decoded(&graph).0 {
        let c = cand(c.text, c.end, c.score, c.words, c.ends);
        assert_eq!(order.reads(&graph, &whole, &c, &mut readings), order.walked(&whole, &c), "{}", c.text);
        let mut from = graph.start;
        for i in 0..c.words.len() {
            // 的 for a word it does not read as: found out only where the word is walked
            let mut words = c.words[..=i].to_vec();
            words[i] = order.id("的");
            let wrong = cand("的".into(), c.ends[i], 0.0, words, c.ends[..=i].into());
            let slipped = graph.reads_slip_within(from, c.ends[i]);
            if !slipped {
                assert!(!order.walked(&whole, &wrong));
                assert!(order.reads(&graph, &whole, &wrong, &mut readings), "{} {i}", c.text);
            }
            over += usize::from(slipped);
            not += usize::from(!slipped);
            from = c.ends[i];
        }
    }
    assert!(over > 0 && not > 0);
}

// keys read alone are no slips
#[test]
fn keys_read_alone_only_walk_no_candidate() {
    let order = Order::new();
    let letters = NineKeyLetters::nine_sp();
    let keys = GroupedShuangpinSegmenter::new(scheme("XIAOHE"), letters, &[], true).with_neighbours(true);
    let graph = keys.segment_touched(&keyed(letters, "xmwomfzdjxli"), None, None);
    assert!(graph.has_abbreviations() && !graph.has_slips());
    let whole = graph.without_slips();
    let mut readings = Readings::default();
    let alone = cand("下面".into(), 2, 0.0, vec![order.id("下面")], vec![2]);
    assert!(order.walked(&graph, &alone));
    let mut all = order.candidates(&graph);
    all.retain(|c| !c.words.contains(&NO_WORD));
    assert!(all.len() > 5);
    all.push(alone);
    for c in &all {
        assert_eq!(order.reads(&graph, &whole, c, &mut readings), order.walked(&graph, c), "{}", c.text);
    }
    let wrong = cand("的".into(), 2, 0.0, vec![order.id("的")], vec![2]);
    assert!(!order.walked(&graph, &wrong) && order.reads(&graph, &whole, &wrong, &mut readings));
}
