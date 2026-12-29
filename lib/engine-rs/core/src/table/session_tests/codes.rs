// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Which keys a code takes, what ends or commits it, and the pinyin lookup its keys turn to.

use super::*;
use crate::session::Choice;
use crate::table::{HandedBack, LookUpSession};

const LETTERS: &str = "abcdefghijklmnopqrstuvwxyz";

fn bare(table: &Dictionary, options: TableOptions, pinyin: Option<Pinyin>) -> Typing {
    let typist = Typist::new();
    let pinyin = pinyin.map(|p| Box::new(p) as Box<dyn LookUpSession>);
    typist.with(table, TableParts { language: None, pinyin, ..typist.parts(table, options) })
}

fn cangjie(entries: &[&str]) -> Dictionary {
    made(&format!("header.键码={LETTERS}\nheader.码长=5\n"), entries)
}

fn spelling(keys: &str, entries: &[&str]) -> Dictionary {
    made(&format!("header.键码={keys}\nheader.码长=4\nheader.拼音=@\n{RULES}"), entries)
}

fn shown(s: &Snapshot) -> (String, String) {
    (lossy(&s.commit), lossy(&s.preedit))
}

fn pair(commit: &str, preedit: &str) -> (String, String) {
    (commit.into(), preedit.into())
}

#[test]
fn a_table_without_a_code_length_or_keys_is_refused() {
    for meta in ["header.键码=abc\nheader.码长=0\n", "header.键码=\nheader.码长=4\n", "header.键码=abc\n"] {
        let table = CodeTable::owning(table(meta, &[("a", "工")]), false).expect("a table");
        assert!(TableDictionary::new(table).is_err(), "{meta}");
    }
}

#[test]
fn a_code_starting_with_an_avoided_key_is_no_characters_code() {
    let d = made(&format!("header.键码={LETTERS}\nheader.码长=4\nheader.规避字符=w\n{RULES}"), &["wqiy 你", "un 们"]);
    assert_eq!((d.code_of(&u16s("你")), d.encode(&u16s("你们"))), (None, None));
    assert_eq!(d.code_of(&u16s("们")), Some(u16s("un")));
}

#[test]
fn with_auto_commit_off_a_lone_whole_code_waits_for_the_next_codes_first_key() {
    let options = TableOptions { auto_select: false, ..TableOptions::cangjie() };
    let mut t = bare(&cangjie(&["ab 明", "abc 易", "a 日", "d 木"]), options, None);
    assert_eq!(t.keys("abc").commit.len(), 0);
    let topped = t.keys("d");
    assert_eq!((lossy(&topped.commit), texts(&topped.candidates)), ("易".into(), vec!["木".into()]));
}

#[test]
fn pinyin_the_table_spells_has_no_length_limit_and_waits_to_be_picked() {
    let table = spelling("aiy", &["a 工", "@ni 你", "@zhong 中", "@zhongguo 中国"]);
    let mut t = bare(&table, TableOptions::wubi_pinyin(), None);
    let s = t.keys("zhongguo");
    assert_eq!((shown(&s), texts(&s.candidates)), (pair("", "zhongguo"), vec!["中国".into()]));
    assert_eq!(lossy(&t.act(Action::Select(0)).commit), "中国");
    let s = t.keys("ni");
    assert_eq!((shown(&s), texts(&s.candidates)), (pair("", "ni"), vec!["你".into()]));
    // mended past its length too
    t.act(Action::Reset);
    t.keys("zhongguo");
    t.act(Action::Cursor(5));
    assert_eq!(shown(&t.act(Action::Backspace)), pair("", "zhonguo"));
    assert_eq!(shown(&t.keys("g")), pair("", "zhongguo"));
}

#[test]
fn a_selection_key_picks_before_it_types_and_tops_nothing() {
    let table = dictionary(&["a 工", "a 式", "aa 戈", "s 木", "ss 林"]);
    let options = TableOptions { selection_keys: u16s("as"), ..TableOptions::wubi() };
    let mut t = bare(&table, options, None);
    t.keys("a");
    assert!(!t.session.tops(b's' as u16));
    assert_eq!(lossy(&t.keys("s").commit), "式");
}

#[test]
fn a_custom_phrase_is_committed_by_a_tap_alone() {
    type End = fn(&mut Typing) -> Snapshot;
    let digits = TableOptions { selection_keys: u16s("123"), ..TableOptions::wubi() };
    let phrases = "qm,1=张三\nqmqm,1=李四\nwqiy,1=王五\n";
    // (why, options, the code, what ends it, what is committed, whether the key is taken)
    let rows: Vec<(&str, TableOptions, &str, End, &str, bool)> = vec![
        ("space drops the code", TableOptions::wubi(), "qm", |t| t.act(Action::Select(0)), "", true),
        ("a selection key drops it, then the app's", digits, "qm", |t| t.keys("1"), "", false),
        ("a mark drops it, then the app's", TableOptions::wubi(), "qm", |t| t.keys(","), "", false),
        ("a tap takes it", TableOptions::wubi(), "qm", |t| t.act(Action::Pick(0)), "张三", true),
        ("a full code of a phrase alone waits", TableOptions::wubi(), "qmq", |t| t.keys("m"), "", true),
        ("a lone code commits itself as ever", TableOptions::wubi(), "wqi", |t| t.keys("y"), "你", true),
    ];
    let table = dictionary(&["w 人", "wqiy 你"]);
    agree(rows.into_iter().map(|(why, options, code, end, commit, handled)| {
        let typist = Typist::new();
        let book = PhraseBook::new(CustomPhrases::parse(phrases), CustomPhrases::empty(), Box::new(|_| Ok(())));
        let mut t = typist.with(&table, TableParts { phrases: book, ..typist.parts(&table, options) });
        t.keys(code);
        let s = end(&mut t);
        (why, (lossy(&s.commit), s.handled), (commit.to_string(), handled))
    }));
}

#[test]
fn the_code_is_shown_in_roots_only_where_the_keys_are_labelled_with_one_each() {
    let unlabelled = |o: TableOptions| TableOptions { key_labels: KeyLabels::None, ..o };
    let roots = TableOptions { key_labels: KeyLabels::Roots, ..TableOptions::wubi() };
    let ab = u16s("ab");
    agree([
        ("仓颉", lossy(&TableOptions::cangjie().shown(&ab)), "日月".to_string()),
        ("仓颉, its keys unlabelled", lossy(&unlabelled(TableOptions::cangjie()).shown(&ab)), "ab".into()),
        ("五笔, several roots a key", lossy(&roots.shown(&ab)), "ab".into()),
    ]);
}

// @Uat("QU-340")
#[test]
fn a_tables_phrase_of_variables_is_typed_as_at_the_pick() {
    let typist = Typist::new();
    typist.clock.now.set([2026, 12, 25, 14, 5, 59]);
    let book =
        PhraseBook::new(CustomPhrases::parse("qm,1=#$minute:$second"), CustomPhrases::empty(), Box::new(|_| Ok(())));
    let table = dictionary(&["w 人"]);
    let mut t = typist.with(&table, TableParts { phrases: book, ..typist.parts(&table, TableOptions::wubi()) });
    let page = t.keys("qm");
    let at = page.candidates.iter().position(|c| lossy(c) == "05:59").expect("listed") as i32;
    assert_eq!(t.session.template(at).as_deref(), Some("$minute:$second"));
    typist.clock.now.set([2026, 12, 25, 14, 6, 1]);
    assert_eq!(lossy(&t.act(Action::Pick(at)).commit), "06:01");
}

/// Pinyin as far as a lookup sees it: 我 for wo, 你 for ni, the start of longer keys picked as a piece; keys go in at
/// the cursor, Enter gives them, a ' first is refused.
#[derive(Default)]
struct Pinyin {
    typed: Text,
    pieces: Text,
    at: Option<usize>,
    told: Rc<RefCell<Vec<Action>>>,
}

impl Pinyin {
    fn word(&self) -> Option<&'static str> {
        [("wo", "我"), ("ni", "你")].iter().find(|(k, _)| u16s(k) == self.typed).map(|(_, w)| *w)
    }

    fn snapshot(&self, commit: Text, handled: bool) -> Snapshot {
        let candidates = self.word().map(u16s).into_iter().collect();
        let preedit = [&self.pieces[..], &self.typed[..]].concat();
        let s = Snapshot::new(commit, preedit, candidates, 0, false, false, handled, false);
        Snapshot { cursor: self.at.map_or(-1, |a| a as i32), ..s }
    }

    fn clear(&mut self) -> Text {
        self.at = None;
        self.typed.clear();
        std::mem::take(&mut self.pieces)
    }
}

impl Session for Pinyin {
    fn apply(&mut self, action: &Action) -> Snapshot {
        self.told.borrow_mut().push(action.clone());
        let end = self.at.unwrap_or(self.typed.len());
        let mut commit = Text::new();
        match action {
            Action::Key { char, .. } if *char == b'\'' as u16 && self.typed.is_empty() => {
                return self.snapshot(commit, false);
            }
            Action::Key { char, .. } => {
                self.typed.insert(end, *char);
                self.at = self.at.map(|a| a + 1);
            }
            Action::Backspace if end > 0 => {
                self.typed.remove(end - 1);
                self.at = self.at.map(|a| a - 1);
            }
            Action::Cursor(to) => self.at = Some(*to as usize),
            Action::Select(_) => {
                if let Some(w) = self.word() {
                    commit = [self.clear(), u16s(w)].concat();
                } else if self.typed.starts_with(&u16s("ni")) {
                    self.pieces = u16s("你");
                    self.typed.drain(..2);
                }
            }
            Action::CommitRaw => {
                let typed = self.typed.clone();
                commit = [self.clear(), typed].concat();
            }
            Action::Reset => {
                self.clear();
            }
            _ => {}
        }
        self.snapshot(commit, true)
    }

    fn reads(&self, c: u16) -> bool {
        (b'a' as u16..=b'z' as u16).contains(&c)
    }

    fn learning(&self) -> bool {
        true
    }

    fn set_learning(&mut self, _on: bool) {}

    fn candidates(&mut self, _from: i32, _count: i32) -> Vec<Choice> {
        Vec::new()
    }

    fn offers(&mut self, _index: i32) -> Offers {
        Offers::NONE
    }

    // a piece is 你's two
    fn keys_held(&self) -> usize {
        self.typed.len() + 2 * self.pieces.len()
    }
}

impl LookUpSession for Pinyin {
    fn hand_back(&mut self) -> HandedBack {
        let keys = self.typed.clone();
        HandedBack { picked: self.clear(), record: None, keys }
    }
}

fn looking(table: &Dictionary, options: TableOptions) -> (Typing, Rc<RefCell<Vec<Action>>>) {
    let pinyin = Pinyin::default();
    let told = pinyin.told.clone();
    (bare(table, options, Some(pinyin)), told)
}

fn wubi() -> Dictionary {
    dictionary(&["trnt 我", "wqiy 你", "aawt 工作", "haob 好", "xiab 系"])
}

fn with_key() -> TableOptions {
    TableOptions { look_up_key: true, ..TableOptions::wubi() }
}

#[test]
fn keys_go_over_to_a_lookup_and_back_as_its_key_is_pressed() {
    let erbi = || made(&format!("header.键码={LETTERS};',./\nheader.码长=4\n"), &["xian 先", "x'an 某"]);
    // (why, the table, its options, pressed first, typed, what the key then leaves: committed, shown, looking up)
    type Row<'a> = (&'a str, Dictionary, TableOptions, bool, &'a str, (&'a str, &'a str, bool));
    let rows: Vec<Row> = vec![
        ("a code goes over", wubi(), with_key(), false, "wq", ("", "wq", true)),
        ("and back, a whole one waiting for its pick", wubi(), with_key(), true, "aawt", ("", "aawt", false)),
        ("only as much as a code takes", wubi(), with_key(), true, "aawtwq", ("", "aawt", false)),
        ("pinyin's separator is no key of a code", wubi(), with_key(), true, "xi'a", ("", "xia", false)),
        ("nor where the codes have a '", erbi(), TableOptions::erbi(), true, "xi'an", ("", "xian", false)),
        ("五笔's wildcard past the first key is a code's", wubi(), with_key(), false, "tz", ("", "tz", false)),
        (
            "a letter the codes lack is left out",
            made("header.键码=ahinx\nheader.码长=4\n", &["xian 先"]),
            TableOptions::default(),
            true,
            "xgi",
            ("", "xi", false),
        ),
        (
            "仓颉's * too",
            cangjie(&["ab 明", "a 日"]),
            TableOptions { auto_select: false, ..TableOptions::cangjie() },
            false,
            "a*",
            ("", "日*", false),
        ),
        (
            "where the table spells pinyin it is a letter",
            spelling(LETTERS, &["trnt 我", "@wo 我"]),
            TableOptions { look_up_key: true, ..TableOptions::wubi_pinyin() },
            false,
            "tz",
            ("", "tz", true),
        ),
    ];
    agree(rows.into_iter().map(|(why, table, options, first, keys, (commit, preedit, up))| {
        let (mut t, _) = looking(&table, options);
        if first {
            t.act(Action::LookUp);
        }
        t.keys(keys);
        let s = t.act(Action::LookUp);
        (why, (shown(&s), s.looking_up), (pair(commit, preedit), up))
    }));
}

// @Uat("TBL-464")
#[test]
fn a_lookup_left_gives_a_sentence_all_of_its_keys() {
    let typist = Typist::new();
    // (why, pressed first, typed, what the key then leaves: shown, looking up)
    let rows = [
        ("every key", true, "aawthaob", ("aawt haob", false)),
        ("a sentence has no wildcard", true, "aawtzhaob", ("aawt haob", false)),
        ("one code has", true, "tzn", ("tzn", false)),
        ("and all go over", false, "aawthaob", ("aawthaob", true)),
    ];
    agree(rows.map(|(why, first, keys, (preedit, up))| {
        let pinyin: Option<Box<dyn LookUpSession>> = Some(Box::new(Pinyin::default()));
        let parts = TableParts { pinyin, ..typist.parts(&wubi(), with_key().in_sentences()) };
        let mut t = typist.with(&wubi(), parts);
        if first {
            t.act(Action::LookUp);
        }
        t.keys(keys);
        let s = t.act(Action::LookUp);
        (why, (shown(&s), s.looking_up), (pair("", preedit), up))
    }));
}

#[test]
fn a_word_picked_of_a_lookup_left_is_put_in_and_the_rest_is_a_code() {
    let (mut t, _) = looking(&wubi(), with_key());
    t.act(Action::LookUp);
    t.keys("nihao");
    assert_eq!(shown(&t.act(Action::Select(0))), pair("", "你hao"));
    assert_eq!(shown(&t.act(Action::LookUp)), pair("你", "hao"));
    // 你 is what the field has: deleted, nothing before it goes
    t.act(Action::Reset);
    t.delete(1);
}

#[test]
fn a_lookups_cursor_is_the_pinyins_and_at_its_start_a_backspace_deletes_nothing() {
    let (mut t, told) = looking(&wubi(), TableOptions::wubi());
    t.keys("zwo");
    let tapped = t.act(Action::Cursor(0));
    assert_eq!((tapped.handled, tapped.cursor), (true, 0));
    assert_eq!(shown(&t.act(Action::Backspace)), pair("", "wo"));
    assert!(!told.borrow().contains(&Action::Backspace));
    // the keys as the pinyin has them, the key that started it before them
    assert_eq!(shown(&t.keys("n")), pair("", "nwo"));
    assert_eq!(lossy(&t.act(Action::CommitRaw).commit), "znwo");
}

#[test]
fn the_keys_held_are_the_codes_or_the_lookups_pinyins() {
    let (mut t, _) = looking(&wubi(), TableOptions::wubi());
    t.keys("wq");
    assert_eq!(t.session.keys_held(), 2);
    t.act(Action::Reset);
    t.keys("zwod");
    assert_eq!(t.session.keys_held(), 3, "without the key that started it");
}

#[test]
fn a_key_the_pinyin_refuses_is_swallowed_and_each_lookup_starts_afresh() {
    let (mut t, told) = looking(&wubi(), TableOptions::wubi());
    t.keys("z");
    let refused = t.keys("'");
    assert_eq!((refused.handled, shown(&refused)), (true, pair("", "z")));
    assert_eq!(shown(&t.act(Action::Backspace)), pair("", ""));
    told.borrow_mut().clear();
    t.keys("zwo");
    assert_eq!(lossy(&t.act(Action::Select(0)).commit), "我");
    assert_eq!(told.borrow().last(), Some(&Action::Reset));
}

// @Uat("TBL-52")
#[test]
fn a_word_looked_up_is_blocked_by_the_pinyin_that_found_it() {
    let (mut t, told) = looking(&wubi(), TableOptions::wubi());
    t.keys("zwo");
    let s = t.act(Action::Block(0));
    assert_eq!((told.borrow().last(), shown(&s)), (Some(&Action::Block(0)), pair("", "wo")));
    let before = told.borrow().len();
    assert_eq!(shown(&t.act(Action::Pin(0))), pair("", "wo"));
    assert_eq!(told.borrow().len(), before);
}

#[test]
fn what_a_lookup_put_in_is_what_a_backspace_deletes() {
    type LookedUp = fn(&mut Typing);
    // (why, what is looked up after 叫 is picked, Backspaces): 叫 is still before what is left, so still learned
    let rows: Vec<(&str, LookedUp, usize)> = vec![
        (
            "ended by a mark: the mark and the word",
            |t| {
                t.keys("zwo,");
            },
            2,
        ),
        (
            "left with a word picked of it",
            |t| {
                t.act(Action::LookUp);
                t.keys("nihao");
                t.act(Action::Select(0));
                t.act(Action::LookUp);
                t.act(Action::CommitRaw);
            },
            4,
        ),
    ];
    let table = dictionary(&["kkkk 叫", "kkkk 员", "wqiy 你", "haob 好"]);
    agree(rows.into_iter().map(|(why, look_up, deletes)| {
        let typist = Typist::new();
        let pinyin: Option<Box<dyn LookUpSession>> = Some(Box::new(Pinyin::default()));
        let mut t = typist.with(&table, TableParts { pinyin, ..typist.parts(&table, with_key()) });
        t.keys("kkkk ");
        look_up(&mut t);
        t.delete(deletes);
        t.act(Action::Ink { piece: -1, reading: None });
        (why, typist.uses("kkkk", "叫"), 1)
    }));
}

#[test]
fn a_lookup_follows_what_was_typed_since_a_text_read() {
    let table = dictionary(&["g 亾", "abcd 丨"]);
    // a phone's field told as cleared, a computer's text read
    for read_to in [0, 1] {
        let (mut t, told) = looking(&table, TableOptions { pinyin_key: Some(b'z' as u16), ..TableOptions::wubi() });
        t.act(Action::Context(Context { cleared: true, read_to, ..Context::of(u16s("万")) }));
        let looked = |t: &mut Typing| {
            told.borrow_mut().clear();
            t.keys("zwo");
            let contexts: Vec<Context> = told
                .borrow()
                .iter()
                .filter_map(|a| if let Action::Context(c) = a { Some(c.clone()) } else { None })
                .collect();
            for _ in 0..3 {
                t.act(Action::Backspace);
            }
            contexts.into_iter().map(|c| (lossy(&c.before), c.cleared, c.read_to)).collect::<Vec<_>>()
        };
        assert_eq!(looked(&mut t), [("万".to_owned(), true, read_to)]);
        t.keys("g ");
        assert_eq!(looked(&mut t), [("万亾".to_owned(), false, read_to)]);
    }
}
