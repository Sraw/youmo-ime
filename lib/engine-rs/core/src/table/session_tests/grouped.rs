// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A table on keys of several letters: what is found, its order, and what commits when.

use super::*;
use crate::learn::log::replay;
use crate::learn::testing::GROUPED_BY_080;
use crate::pinyin::{Near, NineKeyLetters, Touch, place};
use std::collections::{BTreeMap, HashSet};

const FOURTEEN: [&str; 14] = ["qw", "er", "ty", "ui", "op", "as", "df", "gh", "jk", "l", "zx", "cv", "bn", "m"];
const EIGHTEEN: [&str; 18] =
    ["q", "we", "rt", "y", "u", "io", "p", "a", "sd", "fg", "h", "jk", "l", "z", "xc", "v", "bn", "m"];

fn grouping(groups: &[&str]) -> Grouping {
    Grouping { letters: NineKeyLetters::custom(groups), by_place: false, picked_char: None }
}

fn on(groups: &[&str], options: TableOptions) -> TableOptions {
    TableOptions { grouping: Some(Arc::new(grouping(groups))), ..options }
}

fn pressed(groups: &[&str], letters: &str) -> Text {
    let keys = NineKeyLetters::custom(groups);
    u16s(letters).into_iter().map(|c| keys.key(c)).collect()
}

/// [letters]' keys pressed.
fn press(t: &mut Typing, groups: &[&str], letters: &str) -> Snapshot {
    let shown = pressed(groups, letters).into_iter().map(|c| t.act(Action::key(c))).last();
    shown.expect("keys")
}

fn listed(t: &mut Typing) -> Vec<String> {
    t.session.candidates(0, 10_000).into_iter().map(|c| lossy(&c.text)).collect()
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// The table's words with those from outside it.
struct Everything {
    table: Vec<(Text, Text)>,
    outside: Vec<(Text, Text)>,
}

/// The texts [keys] may be, each by its shortest code, as a plain scan of [all] finds them.
fn scanned(all: &Everything, letters: &NineKeyLetters, keys: &[u16]) -> BTreeMap<String, usize> {
    let wild = u16::from(b'z');
    let reads = |key: u16, c: u16| match letters.letters(key) {
        [] => key == wild || key == c,
        [one] => *one == wild || *one == c,
        several => several.contains(&c),
    };
    let guessed = keys.iter().any(|&k| k == wild || letters.letters(k) == [wild]);
    let mut found = BTreeMap::new();
    let outside = all.outside.iter().filter(|_| !guessed);
    for (code, text) in all.table.iter().chain(outside) {
        let long = if guessed { code.len() == keys.len() } else { code.len() >= keys.len() };
        if long && keys.iter().zip(code).all(|(&k, &c)| reads(k, c)) {
            let n = found.entry(lossy(text)).or_insert(code.len());
            *n = code.len().min(*n);
        }
    }
    found
}

#[test]
fn what_is_found_is_what_a_scan_of_the_whole_table_finds() {
    let typist = Typist::new();
    let mut dice = Dice(20_261_224);
    for round in 0..60 {
        let code = |d: &mut Dice| -> String { (0..1 + d.roll(4)).map(|_| char::from(b"abcdefg"[d.roll(7)])).collect() };
        let text =
            |d: &mut Dice, from: u32| char::from_u32(from + d.roll(150) as u32).expect("a character").to_string();
        let mut entries: Vec<(String, String)> =
            (0..20 + dice.roll(300)).map(|_| (code(&mut dice), text(&mut dice, 0x4e00))).collect();
        entries.sort();
        entries.dedup();
        let lines: Vec<String> = entries.iter().map(|(c, t)| format!("{c} {t}")).collect();
        let table = made("header.键码=abcdefg\nheader.码长=4\n", &lines.iter().map(String::as_str).collect::<Vec<_>>());
        let words = |d: &mut Dice, from: u32| -> Vec<(&'static str, &'static str)> {
            let word = |d: &mut Dice| {
                let (c, t): (&str, &str) = (code(d).leak(), text(d, from).leak());
                (c, t)
            };
            (0..d.roll(30)).map(|_| word(d)).collect()
        };
        let shared = Given { words: words(&mut dice, 0x5000), longer: Vec::new(), ..Given::default() };
        let outside = shared.words.iter().map(|(c, t)| (u16s(c), u16s(t))).collect();
        let shared = Rc::new(shared);
        let all = Everything { table: entries.iter().map(|(c, t)| (u16s(c), u16s(t))).collect(), outside };

        let mut left: Vec<char> = "abcdefgz".chars().collect();
        let mut groups: Vec<String> = Vec::new();
        while !left.is_empty() {
            let n = (1 + dice.roll(3)).min(left.len());
            groups.push((0..n).map(|_| left.remove(dice.roll(left.len()))).collect());
        }
        let groups: Vec<&str> = groups.iter().map(String::as_str).collect();
        let letters = NineKeyLetters::custom(&groups);
        let options = || TableOptions { pinyin_key: None, roots: None, ..on(&groups, TableOptions::wubi()) };
        let session = || typist.with(&table, TableParts { shared: shared.clone(), ..typist.parts(&table, options()) });
        for _ in 0..25 {
            let mut t = session();
            let mut keys = Text::new();
            for _ in 0..1 + dice.roll(8) {
                // the engine takes a Backspace or a key anywhere in the code; one a code leads nowhere from commits
                if !keys.is_empty() && dice.roll(4) == 0 {
                    let at = dice.roll(keys.len());
                    t.act(Action::Cursor(at as i32 + 1));
                    t.act(Action::Backspace);
                    keys.remove(at);
                } else {
                    let c = u16::from(b"abcdefgz"[dice.roll(8)]);
                    // a letter itself now and then, as one fixed
                    let key = if c != u16::from(b'z') && dice.roll(8) == 0 { c } else { letters.key(c) };
                    let mut next = keys.clone();
                    next.push(key);
                    if keys.len() == 4 || scanned_start(&all, &letters, &next) == 0 {
                        continue;
                    }
                    t.act(Action::Cursor(keys.len() as i32));
                    t.act(Action::key(key));
                    keys = next;
                }
                if keys.is_empty() {
                    continue;
                }
                let expected = scanned(&all, &letters, &keys);
                let got = listed(&mut t);
                let why = format!("round {round}: {groups:?} {:?}", letters.as_typed(&keys));
                assert_eq!(got.iter().cloned().collect::<std::collections::BTreeSet<_>>().len(), got.len(), "{why}");
                let mut sorted: Vec<&String> = got.iter().collect();
                sorted.sort();
                assert_eq!(sorted, expected.keys().collect::<Vec<_>>(), "{why}");
                let lengths: Vec<usize> = got.iter().map(|t| expected[t]).collect();
                assert!(lengths.is_sorted(), "{why}: {lengths:?}");
            }
        }
    }
}

/// How many codes start as [keys] may.
fn scanned_start(all: &Everything, letters: &NineKeyLetters, keys: &[u16]) -> usize {
    let wild = u16::from(b'z');
    let is_wild = |k: u16| k == wild || letters.letters(k) == [wild];
    let guessed = keys.iter().any(|&k| is_wild(k));
    let on = |k: u16, c: u16| is_wild(k) || k == c || letters.letters(k).contains(&c);
    let words = all.table.iter().chain(all.outside.iter().filter(|_| !guessed));
    words.filter(|(code, _)| code.len() >= keys.len() && keys.iter().zip(code).all(|(&k, &c)| on(k, c))).count()
}

#[test]
fn short_codes_keep_their_tables_order_and_whole_ones_go_by_frequency_the_shorter_first() {
    let typist = Typist::new();
    // 事 is the model's most frequent of these, 亇 one of its rare ones
    let table = dictionary(&["q 亇", "q 事", "w 是", "qqqq 亇", "wqqq 事", "qwqqa 好"]);
    let mut t = typist.session(&table, on(&FOURTEEN, kept()));
    let shown = texts(&press(&mut t, &FOURTEEN, "q").candidates);
    let place = |t: &str| shown.iter().position(|s| s == t).expect("listed");
    assert!(place("亇") < place("事"), "the code's own order: {shown:?}");
    press(&mut t, &FOURTEEN, "qqq");
    assert_eq!(listed(&mut t), ["事", "亇", "好"]);
}

#[test]
fn of_more_words_than_are_weighed_after_the_text_the_frequent_ones_lead_and_all_are_listed() {
    let typist = Typist::new();
    let rare: Vec<String> = (0..300).filter_map(|i| char::from_u32(0x6000 + i)).map(String::from).collect();
    let mut entries: Vec<String> = rare.iter().map(|w| format!("qqqq {w}")).collect();
    // last in the table
    entries.extend(["wqqq 亇".into(), "wwqq 事".into()]);
    let table = dictionary(&entries.iter().map(String::as_str).collect::<Vec<_>>());
    let mut t = typist.session(&table, on(&FOURTEEN, kept()));
    press(&mut t, &FOURTEEN, "qqqq");
    let shown = listed(&mut t);
    let place = |t: &str| shown.iter().position(|s| s == t).expect("listed");
    assert_eq!(shown[0], "事");
    assert!(place("亇") < 128);
    let (once, all): (HashSet<&String>, _) = (shown.iter().collect(), rare.len() + 2);
    assert_eq!((once.len(), shown.len()), (all, all));
}

#[test]
fn nothing_commits_itself_and_a_key_past_a_full_code_or_leading_nowhere_tops_the_first() {
    let typist = Typist::new();
    let table = dictionary(&["qqqq 你", "aaaa 工", "ggd 天"]);
    let mut t = typist.session(&table, on(&FOURTEEN, TableOptions::wubi()));
    let s = press(&mut t, &FOURTEEN, "wwww");
    assert_eq!(
        (lossy(&s.commit), lossy(&s.preedit), texts(&s.candidates)),
        ("".into(), t_roots("qqqq"), vec!["你".into()])
    );
    assert!(t.session.tops(pressed(&FOURTEEN, "a")[0]));
    let s = press(&mut t, &FOURTEEN, "a");
    assert_eq!((lossy(&s.commit), lossy(&s.preedit)), ("你".into(), t_roots("a")));
    press(&mut t, &FOURTEEN, "aaa");
    let s = t.act(Action::Select(0));
    assert_eq!(lossy(&s.commit), "工");
    // nothing starts gga or gha
    let s = press(&mut t, &FOURTEEN, "gga");
    assert_eq!((lossy(&s.commit), lossy(&s.preedit)), ("天".into(), t_roots("a")));
}

fn t_roots(code: &str) -> String {
    lossy(&TableOptions::wubi().shown(&u16s(code)))
}

#[test]
fn a_code_leading_nowhere_stays_where_the_table_tops_nothing_by_it() {
    let typist = Typist::new();
    let table = made("header.键码=abcdefghijklmnopqrstuvwxyz\nheader.码长=5\n", &["ab 甲", "abcde 乙", "k 丙"]);
    let mut t = typist.session(&table, on(&FOURTEEN, TableOptions::cangjie()));
    let s = press(&mut t, &FOURTEEN, "abk");
    assert_eq!(
        (lossy(&s.commit), s.candidates.len(), s.preedit),
        ("".into(), 0, shown_of(&TableOptions::cangjie(), "abj"))
    );
    t.act(Action::Backspace);
    let s = press(&mut t, &FOURTEEN, "cde");
    assert_eq!(texts(&s.candidates), ["乙"], "五码");
    assert_eq!(lossy(&press(&mut t, &FOURTEEN, "k").commit), "乙");
}

fn shown_of(options: &TableOptions, code: &str) -> Text {
    options.shown(&u16s(code))
}

#[test]
fn the_code_row_reads_as_the_first_candidate_and_a_hint_is_its_whole_code() {
    let typist = Typist::new();
    let table = dictionary(&["wsaa 事", "qsab 好"]);
    let options = TableOptions { roots: None, ..on(&FOURTEEN, kept()) };
    let mut t = typist.session(&table, options.clone());
    let s = press(&mut t, &FOURTEEN, "qa");
    let first = lossy(&s.candidates[0]);
    let code = if first == "事" { "wsaa" } else { "qsab" };
    assert_eq!((lossy(&s.preedit), lossy(&s.hints[0])), (code[..2].to_string(), code.to_string()));
    assert_eq!(lossy(&t.act(Action::CommitRaw).commit), code[..2]);

    // 好's letter fixed, and an empty code
    let mut t = typist.session(&table, TableOptions { no_match_auto_select_length: 0, ..options });
    press(&mut t, &FOURTEEN, "qa");
    assert!(t.session.fix_letter(u16::from(b'q')) && !t.session.fix_letter(u16::from(b'q')));
    assert_eq!(listed(&mut t), ["好"]);
    let s = press(&mut t, &FOURTEEN, "m");
    assert_eq!((lossy(&s.preedit), s.candidates.len()), ("qam".into(), 0));
}

#[test]
fn a_wildcard_is_one_only_on_a_key_of_its_own() {
    let typist = Typist::new();
    let table = dictionary(&["qa 事", "qx 好", "qxa 是"]);
    let of = |groups: &[&str], keys: &[u16]| {
        let mut t = typist.session(&table, TableOptions { pinyin_key: None, ..on(groups, kept()) });
        keys.iter().for_each(|&k| drop(t.act(Action::key(k))));
        let mut l = listed(&mut t);
        l.sort();
        l
    };
    assert_eq!(of(&EIGHTEEN, &pressed(&EIGHTEEN, "qz")), ["事", "好"]);
    assert_eq!(of(&FOURTEEN, &pressed(&FOURTEEN, "qz")), ["好", "是"], "zx is x");
    let mut held = pressed(&FOURTEEN, "q");
    held.push(u16::from(b'z'));
    assert_eq!(of(&FOURTEEN, &held), ["事", "好"], "z itself held");
}

#[test]
fn a_symbols_key_stands_for_itself() {
    let typist = Typist::new();
    let table = made("header.键码=abcdefghijklmnopqrstuvwxyz;'\nheader.码长=4\n", &["a; 甲", "s' 乙", "ab 丙"]);
    let mut t = typist.session(&table, on(&FOURTEEN, TableOptions::erbi()));
    press(&mut t, &FOURTEEN, "a;");
    assert_eq!(listed(&mut t), ["甲"]);
}

// @Uat("TBL-460")
#[test]
fn what_is_picked_is_learned_under_the_keys_and_goes_first_there_alone() {
    let typist = Typist::new();
    let table = dictionary(&["wqiy 你", "qqiy 事", "wwiy 是"]);
    let grouped = || typist.session(&table, on(&FOURTEEN, kept()));
    let mut t = grouped();
    press(&mut t, &FOURTEEN, "wqiy");
    let last = listed(&mut t)[2].clone();
    t.act(Action::Pick(2));
    press(&mut t, &FOURTEEN, "wqiy");
    let at = listed(&mut t).iter().position(|t| *t == last).expect("listed");
    t.act(Action::Pick(at as i32));
    let mut t = grouped();
    press(&mut t, &FOURTEEN, "wqiy");
    assert_eq!(listed(&mut t)[0], last);
    assert!(t.session.offers(0).has(Offer::Forget));
    // a letter fixed is the same keys, and what was learned under them
    t.act(Action::Reset);
    press(&mut t, &FOURTEEN, "wqi");
    t.act(Action::Pin(0));
    let pinned = listed(&mut t)[0].clone();
    let mut t = grouped();
    press(&mut t, &FOURTEEN, "wqi");
    assert_eq!(listed(&mut t)[0], pinned);
    // on the 26 keys nothing is
    let code = lossy(&table.code_of(&u16s(&last)).expect("a code"));
    assert_eq!(typist.uses(&code, &last), 0);
    assert_eq!(typist.uses(&lossy(&pressed(&FOURTEEN, "wqiy")), &last), 0);
    assert_eq!(uses_on(&typist, &FOURTEEN, "wqiy", &last), 2);
}

fn uses_on(typist: &Typist, groups: &[&str], letters: &str, text: &str) -> i32 {
    let kind = kinds::table_keys(&kinds::table(&u16s("wubi")), &u16s(&grouping(groups).letters.tag()));
    let keys = grouping(groups).filed(&u16s(letters), None);
    typist.habits.uses(&Code::new(kind, keys), &Words::of(u16s(text), Text::new()))
}

// @Uat("TBL-460")
#[test]
fn what_is_learned_on_one_keyboard_is_of_its_groups_alone() {
    let typist = Typist::new();
    // each on a key of its own on the 18 keys, so its keys are the 26 keys' code
    let table = dictionary(&["qyuh 你", "qyuh 事", "qyuh 是"]);
    let own = ["qy", "uh", "we"];
    let shifted = ["we", "qy", "uh"];
    let top_third = |options: TableOptions, keys: &dyn Fn(&str) -> Text| {
        let mut t = typist.session(&table, options);
        for _ in 0..2 {
            keys("qyuh").into_iter().for_each(|k| drop(t.act(Action::key(k))));
            let at = listed(&mut t).iter().position(|w| w == "是").expect("listed");
            t.act(Action::Pick(at as i32));
        }
    };
    top_third(on(&EIGHTEEN, kept()), &|l| pressed(&EIGHTEEN, l));
    assert_eq!((typist.uses("qyuh", "是"), uses_on(&typist, &EIGHTEEN, "qyuh", "是")), (0, 2));
    top_third(on(&own, kept()), &|l| pressed(&own, l));
    assert_eq!((uses_on(&typist, &own, "qyuh", "是"), uses_on(&typist, &shifted, "qyuh", "是")), (2, 0));
    let first = |options: TableOptions, keys: Text| {
        let mut t = typist.session(&table, options);
        keys.into_iter().for_each(|k| drop(t.act(Action::key(k))));
        listed(&mut t)[0].clone()
    };
    assert_ne!(first(kept(), u16s("qyuh")), "是");
    assert_ne!(first(on(&shifted, kept()), pressed(&shifted, "qyuh")), "是");
    assert_eq!(first(on(&EIGHTEEN, kept()), pressed(&EIGHTEEN, "qyuh")), "是");
}

#[test]
fn the_users_words_go_before_what_the_table_has_second_and_a_custom_phrase_never_first() {
    let typist = Typist::new();
    let table = dictionary(&["wqiy 你", "qqiy 事"]);
    let shared = Rc::new(Given { words: vec![("wwiy", "你你")], own: true, ..Given::default() });
    let own = CustomPhrases::parse("qw,1=谢谢\nqe,1=不是\n");
    let phrases = PhraseBook::new(own, CustomPhrases::empty(), Box::new(|_| Ok(())));
    let parts = TableParts { shared, phrases, ..typist.parts(&table, on(&FOURTEEN, kept())) };
    let mut t = typist.with(&table, parts);
    press(&mut t, &FOURTEEN, "qq");
    let l = listed(&mut t);
    assert_eq!((l.iter().position(|t| t == "谢谢"), l.contains(&"不是".to_string())), (Some(1), false), "{l:?}");
    press(&mut t, &FOURTEEN, "iy");
    assert_eq!(listed(&mut t), ["事", "你你", "你"], "a learned word's place, as on the 26 keys");
}

#[test]
fn a_taps_side_weighs_the_letters_where_it_is_asked_to() {
    let typist = Typist::new();
    let table = dictionary(&["qaaa 囗", "waaa 囝"]);
    let first = |by_place: bool, at: f32| {
        let g = Grouping { by_place, ..grouping(&FOURTEEN) };
        let options = TableOptions { grouping: Some(Arc::new(g)), ..kept() };
        let mut t = typist.session(&table, options);
        let touch = Touch { dx: at - 0.5, dy: 0.0, width_dp: 80.0, height_dp: 56.0, stacked: false, near: Vec::new() };
        let char = pressed(&FOURTEEN, "q")[0];
        t.act(Action::Key { char, glided: false, at: place(at, 0.5), touch: Some(touch), caps_lock: false });
        press(&mut t, &FOURTEEN, "aaa");
        listed(&mut t)[0].clone()
    };
    let plain = first(false, 0.0);
    assert_eq!(first(false, 1.0), plain);
    assert_eq!([first(true, 0.0), first(true, 1.0)], ["囗", "囝"]);
}

#[test]
fn a_tap_by_a_groups_edge_reads_as_the_group_beside_it_where_its_own_leads_nowhere() {
    let typist = Typist::new();
    let table = dictionary(&["qa 是", "qaaa 事"]);
    let options = on(&FOURTEEN, kept());
    let mut t = typist.with(&table, TableParts { slips: Some(SLIPS), ..typist.parts(&table, options) });
    press(&mut t, &FOURTEEN, "qa");
    let near = Near { char: pressed(&FOURTEEN, "a")[0], nx: -1.0, ny: 0.0, nw: 1.0, nh: 1.0, stacked: false };
    let touch = Touch { dx: -0.49, dy: 0.0, width_dp: 80.0, height_dp: 56.0, stacked: false, near: vec![near] };
    let char = pressed(&FOURTEEN, "d")[0];
    t.act(Action::Key { char, glided: false, at: f32::NAN, touch: Some(touch), caps_lock: false });
    assert_eq!(listed(&mut t), ["事"]);
}

#[test]
fn a_pinyin_entry_is_read_by_the_same_keys_after_the_codes() {
    let typist = Typist::new();
    // z is on no code's key, and is pinyin's
    let meta = "header.键码=abcdefghijklmnopqrstuvwxy\nheader.码长=4\nheader.拼音=@\n";
    let table = made(meta, &["@zai 在", "@xai 再", "@ma 吗", "xs 甲", "cs 乙"]);
    let mut t = typist.session(&table, on(&FOURTEEN, TableOptions::wubi_pinyin()));
    press(&mut t, &FOURTEEN, "xa");
    assert_eq!(listed(&mut t), ["甲", "再", "在"]);
    press(&mut t, &FOURTEEN, "i");
    let mut both = listed(&mut t);
    both.sort();
    assert_eq!(both, ["再", "在"]);
}

#[test]
fn a_fifth_key_pinyin_reads_on_goes_on_as_pinyin() {
    let typist = Typist::new();
    let meta = "header.键码=abcdefghijklmnopqrstuvwxy\nheader.码长=4\nheader.拼音=@\n";
    let table = made(meta, &["@shuang 双", "@zhong 中", "naaa 工", "shua 刷"]);
    let mut t = typist.session(&table, on(&FOURTEEN, TableOptions::wubi_pinyin()));
    let s = press(&mut t, &FOURTEEN, "shuang");
    assert_eq!((lossy(&s.commit), listed(&mut t)), (String::new(), vec!["双".to_string()]));
    t.act(Action::Reset);
    // no pinyin goes on from shua by a
    let s = press(&mut t, &FOURTEEN, "shuaa");
    assert_eq!(lossy(&s.commit), "刷");
}

#[test]
fn a_z_alone_on_its_key_starts_pinyin_too() {
    let typist = Typist::new();
    let meta = "header.键码=abcdefghijklmnopqrstuvwxy\nheader.码长=4\nheader.拼音=@\n";
    let table = made(meta, &["@zhong 中", "@zhou 州", "ahog 甲"]);
    let mut t = typist.session(&table, on(&EIGHTEEN, TableOptions::wubi_pinyin()));
    for keys in ["zh", "o"] {
        press(&mut t, &EIGHTEEN, keys);
        let mut both = listed(&mut t);
        both.sort();
        assert_eq!(both, ["中", "州"]);
    }
}

#[test]
fn a_z_is_told_to_no_key_where_it_would_be_the_wildcard() {
    let typist = Typist::new();
    let table = dictionary(&["xqqq 你", "cqqq 事"]);
    let groups = ["zxc", "qw"];
    let mut t = typist.session(&table, on(&groups, kept()));
    press(&mut t, &groups, "xq");
    assert_eq!(t.session.open_key(), Some((0, u16s("xc"))));
    assert!(!t.session.fix_letter(u16::from(b'z')));
    assert!(t.session.fix_letter(u16::from(b'x')));
    assert_eq!(listed(&mut t), ["你"]);
}

#[test]
fn a_dictionary_loaded_mid_code_is_read_from_the_next_key() {
    #[derive(Default)]
    struct Late(Cell<bool>);
    impl SharedWords for Late {
        fn words(&self, prefix: &[u16]) -> Vec<(Text, Text)> {
            let word = (u16s("eaag"), u16s("你你"));
            Some(word).filter(|w| self.0.get() && w.0.starts_with(prefix)).into_iter().collect()
        }
        fn held(&self) -> usize {
            usize::from(self.0.get())
        }
        fn leads_anywhere(&self, prefix: &[u16]) -> bool {
            !self.words(prefix).is_empty()
        }
        fn blocked(&self, _: &[u16]) -> bool {
            false
        }
        fn blockable(&self, _: &[u16]) -> bool {
            false
        }
    }
    let typist = Typist::new();
    let table = dictionary(&["raag 你"]);
    let shared = Rc::new(Late::default());
    let parts = TableParts { shared: shared.clone(), ..typist.parts(&table, on(&FOURTEEN, kept())) };
    let mut t = typist.with(&table, parts);
    press(&mut t, &FOURTEEN, "ea");
    shared.0.set(true);
    press(&mut t, &FOURTEEN, "ag");
    let mut both = listed(&mut t);
    both.sort();
    assert_eq!(both, ["你", "你你"]);
}

#[test]
fn two_of_the_users_own_words_go_before_the_tables_second() {
    let typist = Typist::new();
    let table = dictionary(&["wqiy 你", "qqiy 事"]);
    let words = vec![("qwiy", "你你"), ("wwiy", "事事"), ("wqiy", "是是"), ("qqiy", "你是")];
    let shared = Rc::new(Given { words, own: true, ..Given::default() });
    let parts = TableParts { shared, ..typist.parts(&table, on(&FOURTEEN, kept())) };
    let mut t = typist.with(&table, parts);
    press(&mut t, &FOURTEEN, "wqiy");
    let l = listed(&mut t);
    let of = |w: &str| l.iter().position(|t| t == w).expect("listed");
    let second = of("你").max(of("事"));
    let mine = ["你你", "事事", "是是", "你是"].iter().filter(|w| of(w) < second).count();
    assert_eq!((mine, l.len()), (2, 6), "{l:?}");
}

#[test]
fn of_words_the_record_has_two_go_before_the_tables_second_too() {
    let typist = Typist::new();
    let table = dictionary(&["wqiy 你", "qqiy 事"]);
    let words = ["你你", "事事", "是是", "你是"];
    words.iter().for_each(|w| typist.log.lock().unwrap().make_mine(&u16s(w), &u16s("ni ni")));
    let coded = vec![("qwiy", "你你"), ("wwiy", "事事"), ("wqiy", "是是"), ("qqiy", "你是")];
    let shared = Rc::new(Given { words: coded, own: true, ..Given::default() });
    let parts = TableParts { shared, ..typist.parts(&table, on(&FOURTEEN, kept())) };
    let mut t = typist.with(&table, parts);
    press(&mut t, &FOURTEEN, "wqiy");
    let l = listed(&mut t);
    let second = l.iter().rposition(|w| ["你", "事"].contains(&w.as_str())).expect("listed");
    assert_eq!((l[..second].iter().filter(|w| words.contains(&w.as_str())).count(), l.len()), (2, 6), "{l:?}");
}

// @Uat("TBL-460")
#[test]
fn the_nine_keys_and_the_same_groups_of_a_layouts_own_read_one_record() {
    let typist = Typist::new();
    let table = dictionary(&["qyuh 你", "qyuh 事", "qyuh 是"]);
    let nine = ["abc", "def", "ghi", "jkl", "mno", "pqrs", "tuv", "wxyz"];
    let digits = Grouping { letters: NineKeyLetters::standard().clone(), ..grouping(&nine) };
    let digits = TableOptions { grouping: Some(Arc::new(digits)), ..kept() };
    let mut t = typist.session(&table, digits.clone());
    let digit = |t: &mut Typing| u16s("7984").into_iter().for_each(|k| drop(t.act(Action::key(k))));
    for _ in 0..2 {
        digit(&mut t);
        let at = listed(&mut t).iter().position(|w| w == "是").expect("listed");
        t.act(Action::Pick(at as i32));
    }
    assert_eq!(uses_on(&typist, &nine, "qyuh", "是"), 2);
    let mut own = typist.session(&table, on(&nine, kept()));
    press(&mut own, &nine, "qyuh");
    assert_eq!(listed(&mut own)[0], "是");
}

// 乵交 and 乵亵 are the model's words, on the same keys and 乵交 the likelier; [listed]: the table has 乵交 too
fn characters(listed: bool) -> Dictionary {
    let mut entries = vec!["wa 乵", "vb 交", "ps 人", "qavb 天", "qavb 事", "wacb 是", "cb 亵", "wacb 乵亵"];
    entries.extend(listed.then_some("wavb 乵交"));
    dictionary(&entries)
}

// each character's keys and a pick of it, then the run ended
fn typed_apart(t: &mut Typing, groups: &[&str], characters: &[(&str, &str)]) {
    for (letters, text) in characters {
        press(t, groups, letters);
        let at = listed(t).iter().position(|w| w == text).expect("listed");
        t.act(Action::Pick(at as i32));
    }
    t.act(Action::Reset);
}

// @Uat("TBL-460")
#[test]
fn a_word_typed_a_character_at_a_time_on_the_keys_is_typed_on_every_keyboard() {
    let typist = Typist::new();
    let table = characters(false);
    let mut parts = typist.parts(&table, on(&FOURTEEN, kept()));
    parts.language.as_mut().unwrap().pinyin = Box::new(|_| Some(u16s("ren ren")));
    typed_apart(&mut typist.with(&table, parts), &FOURTEEN, &[("wa", "乵"), ("vb", "交")]);
    assert!(typist.habits.mine_order(&u16s("乵交")) >= 0);
    let code = table.encode(&u16s("乵交")).expect("a code");
    assert_eq!(lossy(&code), "wavb", "the rules', whatever keys it was learned on");
}

// @Uat("TBL-460")
#[test]
fn a_word_the_table_has_typed_so_is_used_under_the_keys_against_what_they_list_first() {
    let typist = Typist::new();
    let table = characters(true);
    let mut t = typist.session(&table, on(&FOURTEEN, kept()));
    press(&mut t, &FOURTEEN, "wavb");
    let first = listed(&mut t)[0].clone();
    assert_eq!(first, "乵交");
    t.act(Action::Reset);
    typed_apart(&mut t, &FOURTEEN, &[("wa", "乵"), ("cb", "亵")]);
    assert_eq!((uses_on(&typist, &FOURTEEN, "wacb", "乵亵"), typist.uses("wacb", "乵亵")), (1, 0));
    assert_eq!(t.session.grouped_own_first(&pressed(&FOURTEEN, "wavb"), &[]), Some(u16s(&first)));
}

// @Uat("TBL-460")
#[test]
fn a_wrong_word_a_next_key_topped_in_deleted_at_once_is_not_learned() {
    let typist = Typist::new();
    let table = characters(true);
    let mut t = typist.session(&table, on(&FOURTEEN, kept()));
    let topped = |t: &mut Typing| {
        press(t, &FOURTEEN, "wavb");
        let first = listed(t)[0].clone();
        assert_eq!(lossy(&press(t, &FOURTEEN, "p").commit), first);
        first
    };
    let first = topped(&mut t);
    assert_eq!(uses_on(&typist, &FOURTEEN, "wavb", &first), 1);
    t.act(Action::Backspace);
    t.delete(first.chars().count());
    t.act(Action::Ink { piece: -1, reading: None });
    assert_eq!(uses_on(&typist, &FOURTEEN, "wavb", &first), 0);
}

#[test]
fn a_letter_told_that_leaves_one_is_no_choice_made_against_the_first() {
    let typist = Typist::new();
    let table = characters(true);
    let mut t = typist.session(&table, on(&FOURTEEN, kept()));
    press(&mut t, &FOURTEEN, "wavb");
    assert!(t.session.fix_letter(u16::from(b'w')));
    // the next key may be a alone
    assert!(!t.session.fix_letter(u16::from(b'a')));
    assert!(t.session.fix_letter(u16::from(b'v')));
    assert_eq!(listed(&mut t), ["乵交"]);
    t.act(Action::Select(0));
    assert_eq!(uses_on(&typist, &FOURTEEN, "wavb", "乵交"), 1);
}

#[test]
fn a_version_that_knows_no_grouped_table_keeps_what_was_learned_on_one() {
    let state = replay(GROUPED_BY_080);
    let table = kinds::table(&u16s("wubi"));
    let grouped = kinds::table_keys(&table, &u16s(&NineKeyLetters::g18().tag()));
    let first = |kind: &Text, t: &str| {
        let code = Code::new(kind.clone(), u16s("qyuh"));
        state.firsts.iter().find(|(k, _)| k.code == code).and_then(|(_, f)| f.first.clone()).map(|w| w.text == u16s(t))
    };
    assert_eq!((first(&table, "事"), first(&grouped, "是")), (Some(true), Some(true)));
    assert!(state.table_blocks[&(kinds::table_of(&grouped), u16s("qyuh"))].contains(&u16s("坏")));
    assert_eq!((kinds::table_im(&grouped), kinds::by_text(&grouped)), (u16s("wubi"), true));
}

fn strip(s: &Snapshot) -> Vec<String> {
    s.syllables.iter().map(|l| lossy(l)).collect()
}

fn told(t: &mut Typing, s: &Snapshot, letter: &str) -> Snapshot {
    let index = strip(s).iter().position(|l| l == letter).expect("on the strip") as i32;
    t.act(Action::Syllable { index, of: s.syllables_id })
}

#[test]
fn the_strip_has_the_letters_the_first_open_key_may_be_and_skips_a_key_of_one() {
    let typist = Typist::new();
    let table = dictionary(&["wqiy 你", "qqiy 事", "wqut 是", "wsiy 天"]);
    let mut t = typist.session(&table, on(&FOURTEEN, kept()));
    let s = press(&mut t, &FOURTEEN, "wqiy");
    assert_eq!(strip(&s), ["q", "w"]);
    // 你 and 是 are left: the second key is q in both, so the third is next
    let after = told(&mut t, &s, "w");
    assert_eq!(strip(&after), ["u", "i"]);
    // two taps on the first list: the second is not one on what is shown now
    assert_eq!(strip(&told(&mut t, &s, "q")), ["u", "i"]);
    let done = told(&mut t, &after, "i");
    assert_eq!((strip(&done), listed(&mut t)), (Vec::new(), vec!["你".to_string()]));
    // the last told is the first given back, then keys go
    assert_eq!(strip(&t.act(Action::Backspace)), ["u", "i"]);
    assert_eq!(strip(&t.act(Action::Backspace)), ["q", "w"]);
    assert_eq!(t.act(Action::Backspace).preedit.len(), 3);
    // the same letters of the same key stay the same list as keys follow, so a tap made meanwhile counts
    let three = t.act(Action::key(pressed(&FOURTEEN, "y")[0]));
    assert_eq!((strip(&three), three.syllables_id), (strip(&s), t.act(Action::Cursor(1)).syllables_id));
}

#[test]
fn a_letter_a_custom_phrase_alone_has_is_on_the_strip() {
    let typist = Typist::new();
    let table = dictionary(&["qqiy 事"]);
    let phrases = |own: &str| PhraseBook::new(CustomPhrases::parse(own), CustomPhrases::empty(), Box::new(|_| Ok(())));
    for (own, letters) in [("", vec![]), ("wq,1=谢谢\n", vec!["q", "w"])] {
        let parts = TableParts { phrases: phrases(own), ..typist.parts(&table, on(&FOURTEEN, kept())) };
        let mut t = typist.with(&table, parts);
        assert_eq!(strip(&press(&mut t, &FOURTEEN, "wq")), letters);
    }
}

#[test]
fn past_a_wildcard_the_strip_has_what_the_keys_after_it_leave() {
    let typist = Typist::new();
    let table = dictionary(&["wqiy 你", "qaiy 事", "wqty 是"]);
    let mut t = typist.session(&table, on(&FOURTEEN, TableOptions { pinyin_key: None, ..TableOptions::wubi() }));
    press(&mut t, &FOURTEEN, "w");
    t.act(Action::key(u16::from(b'z')));
    // 是's third key is another
    let s = press(&mut t, &FOURTEEN, "iy");
    let mut both = listed(&mut t);
    both.sort();
    assert_eq!((strip(&s), both), (vec!["q".to_string(), "w".into()], vec!["事".to_string(), "你".into()]));
    assert!(told(&mut t, &s, "w").syllables.is_empty());
    assert_eq!(listed(&mut t), ["你"]);
}

#[test]
fn amid_the_code_backspace_deletes_the_key_and_the_letters_told_stay_with_theirs() {
    let typist = Typist::new();
    let table = dictionary(&["wqiy 你", "qqiy 事", "wiy 是", "qiy 天", "wiyy 人"]);
    let mut t = typist.session(&table, on(&FOURTEEN, kept()));
    press(&mut t, &FOURTEEN, "wqiy");
    assert!(t.session.fix_letter(u16::from(b'w')));
    t.act(Action::Cursor(2));
    t.act(Action::Backspace);
    assert_eq!(listed(&mut t), ["是", "人"], "w still, a key shorter");
    t.act(Action::Cursor(1));
    t.act(Action::Backspace);
    // its letter went with its key: nothing to give back
    t.act(Action::Cursor(2));
    assert_eq!(t.act(Action::Backspace).preedit.len(), 1);
}

#[test]
fn a_letter_on_two_keys_is_learned_under_the_one_pressed() {
    let typist = Typist::new();
    let table = dictionary(&["eqiy 你", "rqiy 事", "eqiy 是", "wqiy 天"]);
    let groups = ["we", "er", "q", "i", "y"];
    let mut t = typist.session(&table, on(&groups, kept()));
    let keys: Text = [1, 2, 3, 4].map(|k| grouping(&groups).letters.codes[k]).to_vec();
    keys.iter().for_each(|&k| drop(t.act(Action::key(k))));
    assert!(t.session.fix_letter(u16::from(b'e')));
    let at = listed(&mut t).iter().position(|w| w == "是").expect("listed");
    t.act(Action::Pick(at as i32));
    let kind = kinds::table_keys(&kinds::table(&u16s("wubi")), &u16s(&grouping(&groups).letters.tag()));
    let filed = [vec![keys[0]], u16s("qiy")].concat();
    let one_of = |keys: Text| typist.habits.uses(&Code::new(kind.clone(), keys), &Words::of(u16s("是"), Text::new()));
    let codes = grouping(&groups).filed(&filed, None);
    assert_eq!(one_of(codes), 1);
}

#[test]
fn what_a_runs_keys_list_first_is_told_by_the_word_before_the_run_not_by_the_text_now() {
    let typist = Typist::new();
    let table = dictionary(&["abcd 丨", "abcd 亇"]);
    let mut t = typist.session(&table, on(&FOURTEEN, kept()));
    let keys = pressed(&FOURTEEN, "abcd");
    let mut first = |before: &str, prev: &str| {
        t.act(Action::Context(Context::of(u16s(before))));
        t.session.grouped_own_first(&keys, &u16s(prev)).map(|t| lossy(&t))
    };
    // the model weighs 亇 after 事
    let (alone, after) = (first("天", ""), first("天", "事"));
    assert_eq!(after.as_deref(), Some("亇"));
    assert_eq!((alone.as_deref(), first("事", "")), (Some("丨"), alone.clone()));
}

#[test]
fn eighteen_keys_are_one_record_whichever_way_the_layout_writes_l() {
    let typist = Typist::new();
    let table = dictionary(&["wlio 你", "elio 事", "wliy 是"]);
    let built_in = NineKeyLetters::g18().for_table();
    assert!(built_in.letters(built_in.key(u16::from(b'l'))) == u16s("l") && built_in.key(u16::from(b';')) == 0x3b);
    let mut reordered = EIGHTEEN.to_vec();
    reordered.reverse();
    let own = NineKeyLetters::custom(&reordered).for_table();
    let on = |letters: &NineKeyLetters| {
        let grouping = Grouping { letters: letters.clone(), by_place: false, picked_char: None };
        TableOptions { grouping: Some(Arc::new(grouping)), ..kept() }
    };
    assert_eq!((own.tag(), built_in.tag()), (NineKeyLetters::g18().tag(), NineKeyLetters::g18().tag()));
    let type_on = |t: &mut Typing, letters: &NineKeyLetters| {
        u16s("wlio").into_iter().for_each(|c| drop(t.act(Action::key(letters.key(c)))));
        listed(t)
    };
    let mut t = typist.session(&table, on(&own));
    let second = type_on(&mut t, &own)[1].clone();
    t.act(Action::Pin(1));
    assert_eq!(type_on(&mut typist.session(&table, on(&built_in)), &built_in)[0], second);
}
