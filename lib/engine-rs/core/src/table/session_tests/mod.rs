// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A table session over tables made here: what typing commits, shows and offers.

use super::merged::Coded;
mod codes;
mod following;
mod learning;
mod slips;
mod word_offers;

use super::*;
use crate::data::code_table::tests::{table, utf16};
use crate::data::{CodeTable, NO_WORD, PinyinData, WordIndex};
use crate::lattice::{CharReadings, ModelScores, TextWords, char_readings_of};
use crate::learn::habits::{Habits, LogHabits};
use crate::learn::log::{LearnLog, LogOptions};
use crate::learn::record::kinds;
use crate::learn::{Code, Words};
use crate::phrase::{CustomPhrases, PhraseBook};
use crate::session::predictions::ModelWords;
use crate::session::{Action, Clock, Context, Offer, Offers, Session, Snapshot, UserSide, WordOffer};
use crate::text::{Text, lossy, u16s};
use crate::user::UserModel;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

const WUBI: &str = "engine-wubi";
const RULES: &str = "rule.e2=p11+p12+p21+p22\nrule.e3=p11+p21+p31+p32\nrule.a4=p11+p21+p31+n11\n";

type Dictionary = Rc<TableDictionary<'static>>;

// [entries] as "code text", under 五笔's 组词规则
fn dictionary(entries: &[&str]) -> Dictionary {
    made(&format!("header.键码=abcdefghijklmnopqrstuvwxy\nheader.码长=4\n{RULES}"), entries)
}

fn made(meta: &str, entries: &[&str]) -> Dictionary {
    let entries: Vec<(&str, &str)> = entries.iter().map(|e| e.split_once(' ').expect("code text")).collect();
    let table = CodeTable::owning(table(meta, &entries), false).expect("a table");
    Rc::new(TableDictionary::new(table).expect("its dictionary"))
}

/// The decoder's fixture as the sentence model: its words are made up, 事 is followed by 亇.
pub(crate) struct Model {
    pub(crate) data: &'static PinyinData<'static>,
    pub(crate) index: &'static WordIndex<'static, 'static>,
    pub(crate) words: &'static ModelWords<'static>,
    pub(crate) readings: Rc<CharReadings>,
}

pub(crate) fn model() -> Model {
    let bytes: &'static [u8] = Box::leak(Box::new(include_bytes!("../../../../parity/fixture.data").to_vec()));
    let data: &'static PinyinData = Box::leak(Box::new(PinyinData::open(bytes, false).expect("the fixture")));
    let index: &'static WordIndex =
        Box::leak(Box::new(WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize)));
    let words = Box::leak(Box::new(TextWords::new(&data.model, index, ModelScores(&data.model))));
    let readings = Rc::new(char_readings_of(&data.dictionary, &data.vocabulary));
    Model { data, index, words, readings }
}

/// Who types: the record, kept from session to session, and the clock.
pub(crate) struct Typist {
    pub(crate) model: Model,
    pub(crate) log: Arc<Mutex<LearnLog>>,
    pub(crate) habits: Arc<LogHabits>,
    pub(crate) user: Rc<RefCell<Option<UserSide<'static>>>>,
    pub(crate) clock: Rc<Clock>,
}

impl Typist {
    pub(crate) fn new() -> Self {
        let log = Arc::new(Mutex::new(LearnLog::new(None, Arc::new(At), LogOptions::default())));
        log.lock().unwrap().open();
        let habits = Arc::new(LogHabits::new(log.clone(), Arc::new(|_| {})));
        let m = model();
        let user = UserModel::new(&m.data.dictionary, &m.data.vocabulary, Some(m.index), None, false);
        let user = Rc::new(RefCell::new(Some(UserSide::learning(user, log.clone()))));
        Typist { model: m, log, habits, user, clock: Clock::shared() }
    }

    fn language(&self) -> TableLanguage<'static> {
        let m = &self.model;
        let predictor = || TablePredictor {
            model: &m.data.model,
            vocabulary: &m.data.vocabulary,
            dictionary: Some(&m.data.dictionary),
            coarse: None,
            char_readings: m.readings.clone(),
        };
        let (index, readings, habits) = (m.index, predictor(), self.habits.clone());
        let mut l = TableLanguage::of(m.words);
        l.user = TableUser::Lent(self.user.clone());
        l.reading = Box::new(move |t: &[u16], user| {
            let id = index.find(t);
            if id == NO_WORD { None } else { readings.make(Text::new(), user).reading(id) }
        });
        l.predictor = Some(predictor());
        l.habits = self.habits.clone();
        l.kind = kinds::table(&u16s("wubi"));
        l.blocked_under = Box::new(move |code| habits.blocked_under(code));
        l
    }

    fn parts(&self, table: &Dictionary, options: TableOptions) -> TableParts<'static> {
        TableParts {
            options,
            pinyin: None,
            saved: Rc::new(SavedPhrases::new(table.clone(), u16s(WUBI), Some(self.log.clone()))),
            shared: Rc::new(NoShared),
            language: Some(self.language()),
            clock: self.clock.clone(),
            phrases: PhraseBook::new(CustomPhrases::empty(), CustomPhrases::empty(), Box::new(|_| Ok(()))),
            look_up_mode: Rc::new(Cell::new(false)),
            slips: None,
        }
    }

    fn session(&self, table: &Dictionary, options: TableOptions) -> Typing {
        self.with(table, self.parts(table, options))
    }

    fn with(&self, table: &Dictionary, parts: TableParts<'static>) -> Typing {
        Typing { clock: self.clock.clone(), session: TableSession::new(table.clone(), parts), preedit: Text::new() }
    }

    fn uses(&self, keys: &str, text: &str) -> i32 {
        self.habits.uses(&Code::new(kinds::table(&u16s("wubi")), u16s(keys)), &Words::of(u16s(text), Text::new()))
    }

    fn pair(&self, prev: &str, next: &str) -> bool {
        let log = self.log.lock().unwrap();
        log.state().pairs.keys().any(|p| p.prev == u16s(prev) && p.next == u16s(next))
    }

    fn remembered(&self) -> Vec<(String, String)> {
        let log = self.log.lock().unwrap();
        log.state().table_words.keys().map(|(_, code, text)| (lossy(code), lossy(text))).collect()
    }
}

struct At;

impl crate::learn::clock::LearnClock for At {
    fn now(&self) -> i64 {
        1_765_000_000_000
    }

    fn offset(&self, _at: i64) -> i32 {
        0
    }
}

/// A session with the keys sent as the keyboard sends them, each a second after the last.
struct Typing {
    clock: Rc<Clock>,
    session: TableSession<'static>,
    preedit: Text,
}

impl Typing {
    fn wait(&self, ms: i64) {
        self.clock.uptime.set(self.clock.uptime.get() + ms);
    }

    fn act(&mut self, action: Action) -> Snapshot {
        let s = self.session.apply(&action);
        self.preedit = s.preedit.clone();
        s
    }

    // a space picks while a code is shown
    fn keys(&mut self, keys: &str) -> Snapshot {
        let mut last = None;
        for c in utf16(keys) {
            self.wait(1000);
            let picks = c == b' ' as u16 && !self.preedit.is_empty() && !self.session.reads(c);
            last = Some(self.act(if picks { Action::Select(0) } else { Action::key(c) }));
        }
        last.expect("keys")
    }

    fn glided(&mut self, keys: &str) -> Snapshot {
        let mut last = None;
        for char in utf16(keys) {
            self.wait(1000);
            last = Some(self.act(Action::Key { char, glided: true, at: f32::NAN, touch: None, caps_lock: false }));
        }
        last.expect("keys")
    }

    /// [n] Backspaces the app takes.
    fn delete(&mut self, n: usize) {
        (0..n).for_each(|_| assert!(!self.act(Action::Backspace).handled));
    }

    fn remember(&mut self, offer: &WordOffer, before: &str) -> Snapshot {
        self.act(Action::Remember { id: offer.id, index: 0, before: u16s(before) })
    }

    fn unremember(&mut self, text: &str, code: &str) -> Snapshot {
        self.act(Action::Unremember { text: u16s(text), code: u16s(code) })
    }
}

/// Every row's (why, got, expected) that differs, at once.
pub(crate) fn agree<T: PartialEq + std::fmt::Debug>(rows: impl IntoIterator<Item = (&'static str, T, T)>) {
    let failed: Vec<String> = rows
        .into_iter()
        .filter(|(_, got, expected)| got != expected)
        .map(|(why, got, expected)| format!("{why}: {got:?}, not {expected:?}"))
        .collect();
    assert!(failed.is_empty(), "{failed:#?}");
}

pub(crate) fn texts(t: &[Text]) -> Vec<String> {
    t.iter().map(|t| lossy(t)).collect()
}

fn marks(s: &Snapshot) -> (i32, bool) {
    (s.space_picks, s.space_marks)
}

// a 仓颉 table's words are traditional, what is learned of them simplified: 說 stands for 说, 亊 for 事, which 亇 follows
fn converting(typist: &Typist, options: TableOptions) -> Typing {
    let table = dictionary(&["kkkk 說", "kkkk 訂", "g 亊"]);
    let mut parts = typist.parts(&table, TableOptions { auto_select: false, ..options });
    parts.language.as_mut().unwrap().simplify = Box::new(|t| u16s(&lossy(t).replace('說', "说").replace('亊', "事")));
    typist.with(&table, parts)
}

#[test]
fn a_converted_words_pick_is_taken_back_as_it_is_deleted_from_the_field() {
    let typist = Typist::new();
    let mut t = converting(&typist, TableOptions::wubi());
    assert_eq!(lossy(&t.keys("kkkk ").commit), "說");
    assert_eq!(typist.uses("kkkk", "說"), 1);
    let mut read = Context::of(u16s("說"));
    read.host = true;
    t.act(Action::Context(read));
    assert!(!t.act(Action::Backspace).handled);
    t.act(Action::Ink { piece: -1, reading: None });
    assert_eq!(typist.uses("kkkk", "說"), 0);
}

#[test]
fn what_follows_a_converted_word_is_what_follows_it_simplified() {
    let typist = Typist::new();
    let s = converting(&typist, TableOptions::wubi()).keys("g ");
    assert_eq!((lossy(&s.commit), s.predicting, texts(&s.candidates)[0].as_str()), ("亊".into(), true, "亇"));
}

#[test]
fn a_converted_word_demoted_goes_last_till_put_back() {
    let typist = Typist::new();
    let mut t = converting(&typist, TableOptions::wubi());
    let shown = texts(&t.keys("kkkk").candidates);
    assert_eq!(shown[0], "說");
    assert_eq!(texts(&t.act(Action::Demote { index: 0, on: true }).candidates), ["訂", "說"]);
    assert!(t.session.offers(1).has(Offer::Undemote));
    assert_eq!(texts(&t.act(Action::Demote { index: 1, on: false }).candidates), ["說", "訂"]);
}

/// The user's words of other input methods as a test has them: under their codes, [own] those that are the user's own.
#[derive(Default)]
struct Given {
    words: Vec<(&'static str, &'static str)>,
    own: bool,
    /// Merged dictionaries' words, read under the codes they go on from.
    longer: Vec<(&'static str, &'static str)>,
    blocked: Vec<&'static str>,
    blockable: bool,
    asked_to_forget: RefCell<Vec<String>>,
}

impl SharedWords for Given {
    fn words(&self, prefix: &[u16]) -> Vec<Coded> {
        let all = self.words.iter().map(|(c, t)| (u16s(c), u16s(t)));
        all.filter(|(c, _)| c.starts_with(prefix)).collect()
    }

    fn mine(&self, code: &[u16]) -> Vec<Coded> {
        self.words(code).into_iter().filter(|(c, _)| self.own && c == code).collect()
    }

    fn longer<'a>(&self, prefix: &[u16], _by_length: bool) -> Box<dyn Iterator<Item = Coded> + 'a>
    where
        Self: 'a,
    {
        let all: Vec<Coded> = self.longer.iter().map(|(c, t)| (u16s(c), u16s(t))).collect();
        let prefix = prefix.to_vec();
        Box::new(all.into_iter().filter(move |(c, _)| c.len() > prefix.len() && c.starts_with(&prefix)))
    }

    fn leads_anywhere(&self, prefix: &[u16]) -> bool {
        !self.words(prefix).is_empty()
    }

    fn blocked(&self, text: &[u16]) -> bool {
        self.blocked.contains(&lossy(text).as_str())
    }

    fn blockable(&self, _text: &[u16]) -> bool {
        self.blockable
    }

    fn forget(&self, text: &[u16]) {
        self.asked_to_forget.borrow_mut().push(lossy(text));
    }
}

fn kept() -> TableOptions {
    TableOptions { auto_select: false, ..TableOptions::wubi() }
}

#[test]
fn the_users_words_are_coded_by_the_rules_none_the_table_has_so() {
    let wubi = dictionary(&["wqiy 你", "vbg 好", "wqvb 你好", "trnt 我", "wu 们", "wuyy 门", "wqwu 你们"]);
    let words = ["你好", "我们", "们", "好你", "我们", "x你"].map(u16s);
    let coded = CodedWords::new(&wubi, words.iter().map(|t| &t[..]));
    let pairs = |l: Vec<Coded>| l.iter().map(|(c, t)| (lossy(c), lossy(t))).collect::<Vec<_>>();
    assert_eq!(pairs(coded.words(&u16s("tr"))), [("trwu".into(), "我们".into())]);
    assert_eq!(pairs(coded.words(&u16s("vbw"))), [("vbwq".into(), "好你".into())]);
    assert_eq!((coded.size(), coded.leads_anywhere(&u16s("t")), coded.words(&[]).len()), (2, true, 0));
}

#[test]
fn saved_words_are_one_tables_those_it_lacks_by_their_whole_code() {
    let wubi = dictionary(&["a 工", "aaaa 工", "aaaa 恭恭敬敬", "wqiy 你", "wun 们", "vbg 好"]);
    let typist = Typist::new();
    let saved = |table: &Dictionary, im| SavedPhrases::new(table.clone(), u16s(im), Some(typist.log.clone()));
    let words = saved(&wubi, WUBI);
    for (code, text) in [("wqwu", "你们"), ("wuwq", "们你"), ("wqvb", "你好"), ("aaaa", "恭恭敬敬")] {
        assert_eq!(words.remember(&u16s(code), &u16s(text), None), Some(true));
    }
    assert_eq!(saved(&wubi, "engine-cangjie").remember(&u16s("abcd"), &u16s("你我"), None), Some(true));
    let pairs = |l: Vec<Coded>| l.iter().map(|(c, t)| format!("{} {}", lossy(c), lossy(t))).collect::<Vec<_>>();
    assert_eq!(pairs(words.all()), ["wqvb 你好", "wqwu 你们", "wuwq 们你"]);
    assert_eq!(
        (pairs(words.saved(&u16s("wq"))).len(), pairs(words.saved(&u16s("wqwu")))),
        (0, vec!["wqwu 你们".into()])
    );
    assert_eq!((words.has_text(&u16s("们你")), words.has_text(&u16s("你"))), (true, false));
    assert_eq!(["", "wu", "wv", "wqwuw"].map(|p| words.leads_anywhere(&u16s(p))), [true, true, false, false]);
    // a later table without it, left out as rare: the user picked it, it stays theirs
    let later = dictionary(&["aaaa 工", "aaaa 敬", "wqiy 你"]);
    assert!(saved(&later, WUBI).is_saved(&u16s("aaaa"), &u16s("恭恭敬敬")));

    assert!(words.forget(&u16s("wqwu"), &u16s("你们")) && !words.forget(&u16s("aaaa"), &u16s("工")));
    assert_eq!(pairs(words.all()), ["wqvb 你好", "wuwq 们你"]);

    let off = SavedPhrases::new(wubi, u16s(WUBI), None);
    assert!(
        off.remember(&u16s("wqwu"), &u16s("你们"), None).is_none() && !off.leads_anywhere(&[]) && off.all().is_empty()
    );
}

#[test]
fn another_input_methods_word_comes_after_the_tables_own_and_is_blocked_here_under_its_code_alone() {
    let typist = Typist::new();
    let wubi = dictionary(&["wqiy 你", "wu 们", "wuyy 门", "wqwu 你们"]);
    let shared = Rc::new(Given { words: vec![("wqwu", "你门")], ..Given::default() });
    let mut t = typist.with(&wubi, TableParts { shared: shared.clone(), ..typist.parts(&wubi, kept()) });
    assert_eq!(texts(&t.keys("wqwu").candidates), ["你们", "你门"]);
    assert!(t.session.offers(1).has(Offer::Block) && !t.session.offers(1).has(Offer::Forget));
    assert_eq!(texts(&t.act(Action::Block(1)).candidates), ["你们"]);
    assert_eq!(texts(&t.act(Action::Backspace).candidates), ["你们", "你门"]);
    t.act(Action::Reset);
    assert_eq!(texts(&t.keys("wqwu").candidates), ["你们"]);
    assert_eq!(shared.asked_to_forget.borrow().len(), 0);
}

#[test]
fn a_tables_own_word_forgotten_loses_its_order_here_and_stays_pinyins() {
    let typist = Typist::new();
    let wubi = dictionary(&["wqwu 你们"]);
    let shared = Rc::new(Given { words: vec![("wqwu", "你门")], ..Given::default() });
    let mut t = typist.with(&wubi, TableParts { shared: shared.clone(), ..typist.parts(&wubi, kept()) });
    t.keys("wqwu");
    assert!(!t.session.offers(0).has(Offer::Forget));
    t.act(Action::Select(0));
    t.keys("wqwu");
    assert!(t.session.offers(0).has(Offer::Forget));
    t.act(Action::Forget(0));
    assert!(!t.session.offers(0).has(Offer::Forget));
    assert_eq!(texts(&t.act(Action::Forget(1)).candidates), ["你们", "你门"]);
    assert_eq!(shared.asked_to_forget.borrow().len(), 0);
}

#[test]
fn a_saved_word_another_input_method_has_too_shows_once_and_forgotten_goes_from_both() {
    let typist = Typist::new();
    let wubi = dictionary(&["wqiy 你", "wqwu 他们"]);
    let shared =
        Given {
            words: vec![("wqwu", "你们")], longer: vec![("wqwu", "你们"), ("wqwu", "我们")], ..Given::default()
        };
    let shared = Rc::new(shared);
    let parts = TableParts { shared, ..typist.parts(&wubi, kept()) };
    parts.saved.remember(&u16s("wqwu"), &u16s("你们"), None);
    let saved = parts.saved.clone();
    let mut t = typist.with(&wubi, parts);
    // not on its code's start
    assert_eq!(texts(&t.keys("wqw").candidates), ["他们", "我们"]);
    assert_eq!(texts(&t.keys("u").candidates), ["他们", "你们"]);
    t.act(Action::Forget(1));
    // one copy of the user's words: forgotten by its text, which empties pinyin's list too (`Given` stays)
    assert!(saved.all().is_empty());
    assert!(t.session.habits().buried(&u16s("你们")));
}

#[test]
fn only_the_first_page_offers_demoting_which_goes_to_the_second() {
    let typist = Typist::new();
    let table = dictionary(&["a 工", "a 戈", "a 匚", "aa 式"]);
    let mut t = typist.session(&table, TableOptions { page_size: 1, ..kept() });
    t.keys("a");
    let all = |t: &mut Typing| t.session.candidates(0, 100).iter().map(|c| lossy(&c.text)).collect::<Vec<_>>();
    let shown = all(&mut t);
    assert_eq!((shown.len(), shown[0].as_str()), (4, "工"));
    assert!(t.session.offers(0).has(Offer::Demote) && !t.session.offers(1).has(Offer::Demote));
    t.act(Action::Demote { index: 1, on: true });
    assert_eq!(all(&mut t), shown);
    t.act(Action::Demote { index: 0, on: true });
    assert_eq!(all(&mut t), [&shown[1], "工", &shown[2], &shown[3]]);
    t.act(Action::Demote { index: 1, on: false });
    assert_eq!(all(&mut t), shown);
}

#[test]
fn a_pinned_word_is_not_demoted() {
    let typist = Typist::new();
    let table = dictionary(&["kkkk 叫", "kkkk 员", "g 高"]);
    let mut t = typist.session(&table, kept());
    t.keys("kkkk");
    t.act(Action::Pin(1));
    assert!(!t.session.offers(0).has(Offer::Demote));
    assert_eq!(texts(&t.act(Action::Demote { index: 0, on: true }).candidates), ["员", "叫"]);
    assert!(typist.log.lock().unwrap().state().demoted.is_empty());
}

#[test]
fn the_merged_words_read_as_far_as_shown_are_in_the_order_they_have_with_all_of_them_read() {
    /// The same words, those of longer codes read only as asked for.
    struct Lazy(Given);

    impl SharedWords for Lazy {
        fn words(&self, code: &[u16]) -> Vec<Coded> {
            self.0.words(code).into_iter().filter(|(c, _)| c == code).collect()
        }

        fn longer<'a>(&self, prefix: &[u16], _by_length: bool) -> Box<dyn Iterator<Item = Coded> + 'a>
        where
            Self: 'a,
        {
            let mut all: Vec<Coded> = self.0.words(prefix).into_iter().filter(|(c, _)| c != prefix).collect();
            all.sort_by_key(|(c, _)| c.len());
            Box::new(all.into_iter())
        }

        fn leads_anywhere(&self, prefix: &[u16]) -> bool {
            self.0.leads_anywhere(prefix)
        }

        fn blocked(&self, _text: &[u16]) -> bool {
            false
        }

        fn blockable(&self, _text: &[u16]) -> bool {
            false
        }
    }

    let table = dictionary(&["wqiy 你", "vbg 好", "trnt 我", "wu 们", "wuyy 门", "ww 冈", "wwvt 网"]);
    let given = || Given {
        words: vec![
            ("ww", "你们"),
            ("ww", "们你"),
            ("wv", "你好"),
            ("wv", "门好"),
            ("wwv", "你们好"),
            ("wwvt", "你们好我"),
            ("tw", "我们"),
            ("vw", "好你"),
            ("wt", "你我"),
        ],
        ..Given::default()
    };
    let typist = Typist::new();
    let over = |shared: Rc<dyn SharedWords>| typist.with(&table, TableParts { shared, ..typist.parts(&table, kept()) });
    let (mut read, mut lazy) = (over(Rc::new(given())), over(Rc::new(Lazy(given()))));
    let mut both = |code: &str| {
        let shown = [&mut read, &mut lazy].map(|t| {
            t.act(Action::Reset);
            t.keys(code);
            t.session.candidates(0, 50).iter().map(|c| lossy(&c.text)).collect::<Vec<_>>()
        });
        assert_eq!(shown[0], shown[1], "{code}");
        shown[0].clone()
    };
    assert_eq!(both("ww"), ["冈", "你们", "们你", "你们好", "网", "你们好我"]);
    for code in ["w", "wv", "wq", "v", "t"] {
        both(code);
    }
}
