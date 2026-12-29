// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A dictionary of a few words, and someone typing over it who learns into a record in memory.

use crate::pinyin::PinyinBuilder;
use std::cell::RefCell;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use youmo_engine::PinyinData;
use youmo_engine::data::WordIndex;
use youmo_engine::learn::clock::LearnClock;
use youmo_engine::learn::habits::{Habits, LearnTo, LogHabits};
use youmo_engine::learn::log::{LearnLog, LogOptions};
use youmo_engine::learn::record::kinds;
use youmo_engine::learn::{Code, Commit, LearnRecord, Row, Words};
use youmo_engine::pinyin::{
    NineKeyLetters, PinyinSegmenter, ShuangpinScheme, ShuangpinSegmenter, T9Segmenter, syllables,
};
use youmo_engine::runtime::EngineSession;
use youmo_engine::runtime::keyboard::Keyboard;
use youmo_engine::session::{
    Action, Choice, Context, Keys, Offers, PinyinParts, PinyinSession, Session, Snapshot, UserSide,
};
use youmo_engine::text::{Text, lossy, u16s};
use youmo_engine::user::{Entry, UserModel};

pub fn ids(pinyin: &str) -> Vec<i32> {
    pinyin.split(' ').map(|s| syllables().id(s)).collect()
}

fn written(w: &Words) -> String {
    let (text, reading) = (lossy(&w.text), lossy(&w.reading));
    if reading.is_empty() { text } else { format!("{text}({reading})") }
}

/// The words most tests type over: 你 before 拟, 在 before 再; 再 follows 我, 见 follows 再.
pub fn few_words() -> Lexicon {
    let mut b = PinyinBuilder::new(&["base".into()]).unwrap();
    b.model.unigram("<unk>", -7.0, 0.0).unwrap();
    let words = [
        ("你", -2.0, "ni"),
        ("好", -2.5, "hao"),
        ("你好", -3.0, "ni hao"),
        ("吗", -3.5, "ma"),
        ("拟", -5.0, "ni"),
        ("在", -2.0, "zai"),
        ("再", -2.5, "zai"),
        ("见", -3.0, "jian"),
        ("我", -2.0, "wo"),
        ("西安", -4.0, "xi an"),
        ("先", -3.0, "xian"),
        ("中", -3.5, "zhong"),
        ("星", -4.0, "xing"),
        ("蓝", -4.0, "lan"),
        ("日期", -4.0, "ri qi"),
    ];
    for (w, p, reading) in words {
        b.model.unigram(w, p, if w == "我" { -1.0 } else { 0.0 }).unwrap();
        b.entry(w, ids(reading), 0.0, 0).unwrap();
    }
    for (a, w, p) in
        [("你", "好", -0.75), ("你好", "吗", -0.5), ("再", "见", -0.5), ("我", "再", -0.5), ("拟", "再", -0.1)]
    {
        b.model.ngram(&[a, w], p, 0.0).unwrap();
    }
    open(b, &[])
}

#[derive(Clone, Copy)]
pub struct Lexicon {
    pub data: &'static PinyinData<'static>,
    pub index: &'static WordIndex<'static, 'static>,
}

/// [words]: text, log10 probability, its readings apart by `/`; [pairs]: a word's probability after another.
pub fn lexicon(words: &[(&str, f32, &str)], pairs: &[(&str, &str, f32)]) -> Lexicon {
    let mut b = PinyinBuilder::new(&["base".into()]).unwrap();
    b.model.unigram("<unk>", -7.0, 0.0).unwrap();
    for (w, p, _) in words {
        b.model.unigram(w, *p, 0.0).unwrap();
    }
    for (a, w, p) in pairs {
        b.model.ngram(&[a, w], *p, 0.0).unwrap();
    }
    for (w, _, readings) in words {
        for r in readings.split('/') {
            b.entry(w, ids(r), 0.0, 0).unwrap();
        }
    }
    open(b, &[])
}

// the data borrows its bytes, a session the data: a test's few hundred bytes live as long as the run
pub fn open(b: PinyinBuilder, meta: &[(String, String)]) -> Lexicon {
    let bytes: &'static [u8] = Vec::leak(b.build(meta).unwrap());
    let data: &'static PinyinData = Box::leak(Box::new(PinyinData::open(bytes, true).unwrap()));
    let index = Box::leak(Box::new(WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize)));
    Lexicon { data, index }
}

/// 2026-10-20 10:00 in UTC+8, until a test moves it.
pub struct TestClock(AtomicI64);

impl LearnClock for TestClock {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }

    fn offset(&self, _at: i64) -> i32 {
        8 * 3_600_000
    }
}

impl TestClock {
    pub fn minutes(&self, n: i64) {
        self.0.fetch_add(n * 60_000, Ordering::SeqCst);
    }
}

/// The user's record and what it says.
#[derive(Clone)]
pub struct Learner {
    pub lexicon: Lexicon,
    pub clock: Arc<TestClock>,
    pub log: Arc<Mutex<LearnLog>>,
    pub habits: Arc<LogHabits>,
    heard: Arc<Mutex<Vec<LearnRecord>>>,
}

impl Learner {
    pub fn new(lexicon: Lexicon) -> Self {
        let clock = Arc::new(TestClock(AtomicI64::new(1_792_461_600_000)));
        let mut log = LearnLog::new(None, clock.clone(), LogOptions::default());
        log.open();
        let heard: Arc<Mutex<Vec<LearnRecord>>> = Arc::default();
        let to = heard.clone();
        log.appended = Some(Box::new(move |r| to.lock().unwrap().push(r.clone())));
        let log = Arc::new(Mutex::new(log));
        let habits = Arc::new(LogHabits::new(log.clone(), Arc::new(|e| panic!("{e}"))));
        Learner { lexicon, clock, habits, log, heard }
    }

    /// What was written to the record, in turn.
    pub fn heard(&self) -> Vec<LearnRecord> {
        self.heard.lock().unwrap().clone()
    }

    pub fn commits(&self) -> Vec<Commit> {
        self.heard().into_iter().filter_map(|r| if let LearnRecord::Commit(c) = r { Some(c) } else { None }).collect()
    }

    /// The last commit's rows: `kind:keys|word before|words(reading)|how, * if corrected|levels`.
    pub fn rows(&self) -> Vec<String> {
        let commit = self.commits().pop().expect("a commit");
        commit
            .rows
            .iter()
            .map(|r| {
                let how = r.how as u8 as char;
                let corrected = if r.corrected() { "*" } else { "" };
                let (kind, keys, prev) = (lossy(&r.code.kind), lossy(&r.code.keys), lossy(&r.prev));
                format!("{kind}:{keys}|{prev}|{}|{how}{corrected}|{}", written(&r.words), r.flags & Row::LEVELS)
            })
            .collect()
    }

    /// The last commit's row for all of it: its code and the word before.
    pub fn whole(&self) -> (String, String) {
        let commit = self.commits().pop().expect("a commit");
        let row = commit.rows.iter().find(|r| r.whole()).expect("a whole row");
        (format!("{}:{}", lossy(&row.code.kind), lossy(&row.code.keys)), lossy(&row.prev))
    }

    pub fn learn_to(&self, kind: &str) -> LearnTo {
        LearnTo { habits: self.habits.clone(), kind: u16s(kind), ..LearnTo::default() }
    }

    fn parts(&self, keys: Keys<'static>, kind: &str) -> PinyinParts<'static> {
        let mut p = PinyinParts::new(self.lexicon.data, self.lexicon.index, keys);
        p.page_size = 20;
        p.prediction = false;
        p.learn_to = self.learn_to(kind);
        p
    }

    /// Full pinyin on letter keys: twenty candidates a page, no 联想, [set] changing what a test is about.
    pub fn letters(&self, set: impl FnOnce(&mut PinyinParts<'static>)) -> Typist {
        let mut p = self.parts(Keys::Plain(Box::new(PinyinSegmenter::new())), kinds::FULL);
        set(&mut p);
        self.typist(p)
    }

    /// The nine keys, the preedit spelling the first candidate.
    pub fn nine_keys(&self, set: impl FnOnce(&mut PinyinParts<'static>)) -> Typist {
        let keys = T9Segmenter::new(&[], false, NineKeyLetters::standard(), false);
        let mut p = self.parts(Keys::Keyed(Box::new(keys)), kinds::FULL);
        p.spell = true;
        set(&mut p);
        self.typist(p)
    }

    pub fn nine_kind(&self) -> String {
        lossy(&kinds::nine_keys(&u16s(&NineKeyLetters::standard().tag())))
    }

    /// 双拼 自然码 on letter keys.
    pub fn ziranma(&self, set: impl FnOnce(&mut PinyinParts<'static>)) -> Typist {
        let scheme = ShuangpinScheme::named("ZIRANMA").unwrap();
        let keys = ShuangpinSegmenter::new(scheme, &[], true, true);
        let mut p = self.parts(Keys::Plain(Box::new(keys)), "sp:Ziranma");
        p.spell = true;
        set(&mut p);
        self.typist(p)
    }

    pub fn typist(&self, parts: PinyinParts<'static>) -> Typist {
        let l = self.lexicon;
        let model = UserModel::new(&l.data.dictionary, &l.data.vocabulary, Some(l.index), None, false);
        let user = UserSide::learning(model, self.log.clone());
        Typist { s: PinyinSession::new(parts, Some(user)) }
    }

    pub fn uses(&self, kind: &str, keys: &str, text: &str, reading: &str) -> i32 {
        self.habits.uses(&Code::new(u16s(kind), u16s(keys)), &Words::of(u16s(text), u16s(reading)))
    }

    pub fn corrections(&self, kind: &str, keys: &str, text: &str, reading: &str) -> i32 {
        self.habits.corrections(&Code::new(u16s(kind), u16s(keys)), &Words::of(u16s(text), u16s(reading)))
    }
}

pub struct Typist {
    pub s: PinyinSession<'static>,
}

/// Every row's (why, got, expected) that differs, at once.
#[track_caller]
pub fn agree<W: std::fmt::Display, T: PartialEq + std::fmt::Debug>(rows: impl IntoIterator<Item = (W, T, T)>) {
    let differ = rows.into_iter().filter(|(_, got, expected)| got != expected);
    let wrong: Vec<String> = differ.map(|(why, got, e)| format!("{why}: {got:?}, not {e:?}")).collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

pub fn strings(list: &[Text]) -> Vec<String> {
    list.iter().map(|t| lossy(t)).collect()
}

pub fn shown(s: &Snapshot) -> Vec<String> {
    strings(&s.candidates)
}

/// The nine keys' bar.
pub fn bar(s: &Snapshot) -> Vec<String> {
    strings(&s.syllables)
}

/// The field's text before the cursor as the app says it.
pub fn before(text: &str) -> Context {
    Context { host: true, ..Context::of(u16s(text)) }
}

// the session as a keyboard is handed one
struct Held<'a>(&'a mut PinyinSession<'static>);

impl Session for Held<'_> {
    fn apply(&mut self, action: &Action) -> Snapshot {
        self.0.apply(action)
    }
    fn reads(&self, c: u16) -> bool {
        self.0.reads(c)
    }
    fn learning(&self) -> bool {
        self.0.learning()
    }
    fn set_learning(&mut self, on: bool) {
        self.0.set_learning(on);
    }
    fn candidates(&mut self, from: i32, count: i32) -> Vec<Choice> {
        self.0.candidates(from, count)
    }
    fn offers(&mut self, index: i32) -> Offers {
        self.0.offers(index)
    }
}

impl EngineSession for Held<'_> {}

/// What [k] does with the app's event, learning on.
pub fn event(k: &mut Keyboard, s: &mut Typist, event: i32, arg: i32) -> Snapshot {
    k.on_event(&mut Held(&mut s.s), event, arg, true, None)
}

impl Typist {
    pub fn act(&mut self, action: Action) -> Snapshot {
        self.s.apply(&action)
    }

    /// The user's model, all learned so far counted.
    pub fn model(&mut self) -> &mut UserModel<'static> {
        let user = self.s.user.as_mut().expect("a user");
        user.settle();
        &mut user.model
    }

    /// The words the decoder counts, `text(reading)`, and the pairs, two apart by a space, in order of text.
    pub fn counted(&mut self) -> Vec<String> {
        let name = |e: &Entry| format!("{}({})", lossy(&e.text), lossy(&e.spelled()));
        let out = RefCell::new(Vec::new());
        self.model().for_each_count(&mut |e, _| out.borrow_mut().push(name(e)), &mut |a, b, _| {
            out.borrow_mut().push(format!("{} {}", name(a), name(b)))
        });
        let mut out = out.into_inner();
        out.sort();
        out
    }

    /// How often [next] was put in after [prev], as 联想 counts it.
    pub fn predicted(&mut self, prev: &str, next: &str) -> f32 {
        let ids = |m: &UserModel, t: &str| m.ids_of_text(&u16s(t))[0];
        let model = self.model();
        let (prev, next) = (ids(model, prev), ids(model, next));
        let mut count = 0.0;
        model.for_each_predicted(prev, &mut |w, c| {
            if w == next {
                count = c;
            }
        });
        count
    }

    pub fn key(&mut self, c: char) -> Snapshot {
        self.act(Action::key(c as u16))
    }

    pub fn keys(&mut self, keys: &str) -> Snapshot {
        keys.chars().map(|c| self.key(c)).last().expect("a key")
    }

    /// It once [keys] are typed.
    pub fn typed(mut self, keys: &str) -> Self {
        self.keys(keys);
        self
    }

    pub fn context(&mut self, context: Context) -> Snapshot {
        self.act(Action::Context(context))
    }

    /// Types [keys] and taps [text] among what they show; what it commits.
    pub fn pick(&mut self, keys: &str, text: &str) -> String {
        let s = self.keys(keys);
        self.tap(&s, text)
    }

    /// Where [text] is among all candidates, not the page's alone.
    pub fn find(&mut self, text: &str) -> i32 {
        let all: Vec<String> = self.s.candidates(0, 50).iter().map(|c| lossy(&c.text)).collect();
        all.iter().position(|c| c == text).unwrap_or_else(|| panic!("{text} in {all:?}")) as i32
    }

    /// Takes [text] wherever the list has it.
    pub fn take(&mut self, text: &str) -> Snapshot {
        let at = self.find(text);
        self.act(Action::Pick(at))
    }

    pub fn first(&mut self) -> String {
        lossy(&self.act(Action::Select(0)).commit)
    }

    pub fn tap(&mut self, s: &Snapshot, text: &str) -> String {
        let all = shown(s);
        let at = all.iter().position(|c| c == text).unwrap_or_else(|| panic!("{text} in {all:?}"));
        lossy(&self.act(Action::Select(at as i32)).commit)
    }

    /// [n] Backspaces the app takes, then another act: what they deleted whole is taken back as it comes.
    pub fn delete(&mut self, n: usize) {
        for _ in 0..n {
            assert!(!self.act(Action::Backspace).handled);
        }
        self.settle();
    }

    pub fn settle(&mut self) {
        self.act(Action::Ink { piece: -1, reading: None });
    }
}
