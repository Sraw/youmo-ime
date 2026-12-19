// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A [GlideSession] over a [StandInSession] driven by a script (ime-eval's `GlideSessionDump` at the tag v0.7.3, whose doc gives the
//! format): the glides read by a real [PinyinGlide] or [TableGlide] over the user's model and learning record, picks
//! of the stand-in learned there. The Kotlin dump's lines are held to these byte for byte.

use super::pinyin_glide::{SEPARATOR, WEIGHTS};
use super::session::READINGS;
use super::{GlideLayout, GlideSession, GlideUser, PinyinGlide, Spelling, TableGlide, TableGlideUser};
use crate::data::{NO_WORD, PinyinData, WordIndex};
use crate::lattice::{ModelScores, Penalties, TextWords, UserWords, WordScorer};
use crate::learn::clock::LearnClock;
use crate::learn::habits::{Habits, LogHabits};
use crate::learn::log::{LearnLog, LogOptions};
use crate::learn::record::kinds;
use crate::learn::{Code, Commit, Row, Words};
use crate::pinyin::ShuangpinScheme;
use crate::session::dump::write;
use crate::session::script::{action as script_action, esc, unesc};
use crate::session::{Action, BlockScope, GlideReading, Session, UserSide};
use crate::stand_in::{self, Events, Options, StandInSession, q};
use crate::table::TableDictionary;
use crate::text::{Text, u16s};
use crate::user::scorer::DEFAULT_WEIGHT;
use crate::user::{UserModel, UserScorer, word_lists};
use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

/// Runs [script] over [data] and, for table glides, [table] of the input method [table_name]
/// (`GlideSessionDump.run`).
pub fn run(data: &PinyinData, table: Option<Rc<TableDictionary>>, table_name: &str, script: &str, out: &mut String) {
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let mut runner = Runner::new(data, &index, table, table_name);
    for line in script.lines() {
        runner.line(line, out);
    }
}

/// `GlideSessionDump.QWERTY`: the QWERTY letters as a glide's keys.
pub fn qwerty() -> Vec<(u16, (f32, f32))> {
    let layout = GlideLayout::qwerty();
    (b'a'..=b'z').map(|c| (u16::from(c), layout.centre(u16::from(c)))).collect()
}

/// `GlideSessionDump.action`: [f]'s action, a glide's keys `@` the QWERTY letters.
pub fn action(f: &[&str]) -> Action {
    if f[0] != "glide" || f.get(2) != Some(&"@") {
        return script_action(f);
    }
    let mut g = f.to_vec();
    g[2] = "a:0,0";
    match script_action(&g) {
        Action::Glide { glide: Some(mut path), readings } => {
            path.keys = qwerty();
            Action::Glide { glide: Some(path), readings }
        }
        other => other,
    }
}

/// `GlideSessionDump.Config`.
#[derive(Clone)]
struct Config {
    table: bool,
    spelling: Option<String>,
    readings: usize,
    between: Option<Action>,
    letters: bool,
    withheld: HashSet<Text>,
    block_other: bool,
    user: bool,
    options: Options,
    words: HashMap<Text, Vec<Text>>,
}

fn list(s: &str) -> Vec<Text> {
    if s == "-" || s.is_empty() { Vec::new() } else { s.split(',').map(unesc).collect() }
}

impl Config {
    fn new() -> Self {
        Config {
            table: false,
            spelling: None,
            readings: READINGS,
            between: None,
            letters: false,
            withheld: HashSet::new(),
            block_other: true,
            user: true,
            options: Options::default(),
            words: HashMap::new(),
        }
    }

    fn set(&mut self, name: &str, f: &[&str]) {
        let arg = f.get(1).copied().unwrap_or("");
        let o = &mut self.options;
        match name {
            "mode" => self.table = arg == "table",
            "spelling" => self.spelling = (arg != "full").then(|| arg.to_string()),
            "readings" => self.readings = arg.parse().expect("a count"),
            "between" => {
                self.between = Some(if arg == "pick" {
                    Action::Pick(f[2].parse().expect("an index"))
                } else {
                    Action::key(unesc(f[2])[0])
                })
            }
            "typed" => self.letters = arg == "letter",
            "withheld" => self.withheld = list(arg).into_iter().collect(),
            "blockother" => self.block_other = arg == "on",
            "user" => self.user = arg == "on",
            "page" => o.page = arg.parse().expect("a size"),
            "hints" => o.hints = arg == "on",
            "labels" => o.labels = arg == "on",
            "total" => o.unknown_total = arg != "on",
            "predict" => o.predict = list(arg),
            "words" => {
                self.words.insert(unesc(arg), list(f.get(2).copied().unwrap_or("-")));
            }
            _ => panic!("no setting @{name}"),
        }
    }
}

/// `GlideSessionDump.Clock`.
struct LearnAt(AtomicI64);

impl LearnClock for LearnAt {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }

    fn offset(&self, _at: i64) -> i32 {
        8 * 3_600_000
    }
}

fn b(v: bool) -> &'static str {
    if v { "1" } else { "0" }
}

fn text(t: &[u16]) -> String {
    String::from_utf16_lossy(t)
}

/// What the runner and its sessions' hooks share: the user's model and the picks learned, last last.
struct Shared<'d> {
    user: UserSide<'d>,
    commits: Vec<Commit>,
}

type ModelText<'d> = TextWords<'d, 'd, ModelScores<'d, 'd>>;

/// The table glide's part of the user (`TableGlide`'s lambdas in the Kotlin dump).
struct TableUser<'a, 'd> {
    words: &'a ModelText<'d>,
    on: bool,
    model: &'a UserModel<'d>,
    blocks: i64,
    habits: &'a LogHabits,
    kind: &'a [u16],
}

impl TableGlideUser for TableUser<'_, '_> {
    fn score(&self, text: &[u16]) -> f32 {
        self.words.log_prob_after(text, &[])
    }

    fn version(&self) -> Option<Vec<i64>> {
        self.on.then(|| vec![i64::from(self.model.changes), self.blocks])
    }

    fn learned(&self, text: &[u16]) -> bool {
        self.on && self.model.typed_text(text)
    }

    fn blocked(&self, code: &[u16], text: &[u16]) -> bool {
        self.habits.blocked_under(&Code { kind: self.kind.to_vec(), keys: code.to_vec() }).contains(text)
    }
}

/// `GlideSessionDump.Runner`.
struct Runner<'d> {
    data: &'d PinyinData<'d>,
    table: Option<Rc<TableDictionary<'d>>>,
    config: Config,
    learn_at: Arc<LearnAt>,
    log: Arc<Mutex<LearnLog>>,
    habits: Arc<LogHabits>,
    shared: Rc<RefCell<Shared<'d>>>,
    events: Events,
    spelled: Rc<OnceCell<stand_in::Spelled>>,
    words: Rc<ModelText<'d>>,
    table_kind: Text,
    // kept across sessions, as the app keeps its decoders
    pinyin_glide: Rc<RefCell<PinyinGlide<'d>>>,
    table_glide: Option<Rc<RefCell<TableGlide<'d>>>>,
    session: Option<GlideSession<'d, StandInSession<'d>>>,
}

impl<'d> Runner<'d> {
    fn new(
        data: &'d PinyinData<'d>,
        index: &'d WordIndex<'d, 'd>,
        table: Option<Rc<TableDictionary<'d>>>,
        table_name: &str,
    ) -> Self {
        let learn_at = Arc::new(LearnAt(AtomicI64::new(1_765_000_000_000)));
        let log = Arc::new(Mutex::new(LearnLog::new(None, learn_at.clone(), LogOptions::default())));
        log.lock().expect("the log").open();
        let habits = Arc::new(LogHabits::new(log.clone(), Arc::new(|_| {})));
        let model = UserModel::new(&data.dictionary, &data.vocabulary, Some(index), None, false);
        let user = UserSide::learning(model, log.clone());
        Runner {
            data,
            table: table.clone(),
            config: Config::new(),
            learn_at,
            log,
            habits,
            shared: Rc::new(RefCell::new(Shared { user, commits: Vec::new() })),
            events: Events::default(),
            spelled: Rc::new(OnceCell::new()),
            words: Rc::new(TextWords::new(&data.model, index, ModelScores(&data.model))),
            table_kind: kinds::table(&u16s(table_name)),
            pinyin_glide: Rc::new(RefCell::new(PinyinGlide::new(data, index, WEIGHTS, Penalties::default()))),
            table_glide: table.map(|t| Rc::new(RefCell::new(TableGlide::new(t, WEIGHTS)))),
            session: None,
        }
    }

    fn session(&mut self) -> &mut GlideSession<'d, StandInSession<'d>> {
        self.session.as_mut().expect("@new first")
    }

    fn event(&self, e: String) {
        self.events.borrow_mut().push(e);
    }

    fn line(&mut self, raw: &str, out: &mut String) {
        if raw.trim().is_empty() {
            return;
        }
        let f: Vec<&str> = raw.split('\t').collect();
        out.push_str(if f[0].starts_with(['@', '?']) { "" } else { ">" });
        out.push_str(raw);
        out.push('\n');
        if let Some(name) = f[0].strip_prefix('@') {
            self.setting(name, &f);
        } else if f[0].starts_with('?') {
            self.ask(&f, out);
        } else {
            let a = action(&f);
            let s = self.session().apply(&a);
            write(&s, out);
        }
        self.shared.borrow_mut().user.sync();
        for e in self.events.borrow_mut().drain(..) {
            out.push_str("e\t");
            out.push_str(&e);
            out.push('\n');
        }
    }

    fn setting(&mut self, name: &str, f: &[&str]) {
        match name {
            "new" => self.session = Some(self.make()),
            "learning" => self.session().set_learning(f[1] == "on"),
            "at" => self.learn_at.0.store(f[1].parse().expect("milliseconds"), Ordering::SeqCst),
            "undo" => {
                let last = self.shared.borrow_mut().commits.pop();
                if let Some(c) = last {
                    let undone = self.habits.undo(&c);
                    self.shared.borrow_mut().user.sync();
                    self.event(format!("undo\t{}", b(undone)));
                }
            }
            "block" => {
                if let Some(e) = word_lists::entry(&text(&unesc(f[1])), f[2]) {
                    let blocked = self.shared.borrow_mut().user.model.block(&e);
                    self.event(format!("block\t{}", b(blocked)));
                }
            }
            _ => self.config.set(name, f),
        }
    }

    fn kind(&self, c: &Config) -> Text {
        match (&c.spelling, c.table) {
            (_, true) => self.table_kind.clone(),
            (Some(s), false) => kinds::shuangpin(&u16s(s)),
            (None, false) => u16s(kinds::FULL),
        }
    }

    /// `learned`: a pick of the stand-in recorded as a whole pick of the dictionary's.
    fn learned(&self, kind: Text) -> stand_in::Learned<'d> {
        let (habits, shared) = (self.habits.clone(), self.shared.clone());
        Box::new(move |input, text, reading, first| {
            let row = Row {
                flags: Row::PICK | Row::WHOLE,
                code: Code { kind: kind.clone(), keys: input.to_vec() },
                prev: Text::new(),
                words: Words::of(text.to_vec(), reading.to_vec()),
                how: u16::from(b'A'),
                origin: Row::DICTIONARY,
                shown: first.to_vec(),
            };
            if let Some(c) = habits.record(vec![row], &[]) {
                shared.borrow_mut().commits.push(c);
            }
            shared.borrow_mut().user.sync();
        })
    }

    fn source(&self, c: &Config) -> stand_in::Words<'d> {
        let words = c.words.clone();
        let coded = self.table.clone().filter(|_| c.table);
        let (spelled, data) = (self.spelled.clone(), self.data);
        Box::new(move |input| {
            if let Some(w) = words.get(input) {
                return w.iter().map(|t| (t.clone(), Text::new())).collect();
            }
            if let Some(t) = &coded {
                return stand_in::coded(t, input);
            }
            let key: Text = input.iter().copied().filter(|&c| c != SEPARATOR).collect();
            spelled.get_or_init(|| stand_in::spelled(data)).get(&key).cloned().unwrap_or_default()
        })
    }

    fn read(&self, c: &Config) -> super::session::Read<'d> {
        let on = c.user;
        if c.table {
            let glide = self.table_glide.clone().expect("a table");
            let (words, shared, habits, log) =
                (self.words.clone(), self.shared.clone(), self.habits.clone(), self.log.clone());
            let kind = self.table_kind.clone();
            return Box::new(move |g, n| {
                let s = shared.borrow();
                let blocks = log.lock().expect("the log").state().table_blocks_version;
                let user = TableUser { words: &words, on, model: &s.user.model, blocks, habits: &habits, kind: &kind };
                glide.borrow_mut().decode(&g.path, &GlideLayout::new(&g.keys), n, &user)
            });
        }
        let spelling = match &c.spelling {
            Some(s) => Spelling::shuangpin(ShuangpinScheme::named(s).expect("a 双拼 scheme")),
            None => Spelling::full(),
        };
        let (glide, shared, data) = (self.pinyin_glide.clone(), self.shared.clone(), self.data);
        Box::new(move |g, n| {
            let s = shared.borrow();
            let layout = GlideLayout::new(&g.keys);
            let mut glide = glide.borrow_mut();
            if !on {
                return glide.decode(&g.path, &layout, n, &spelling, &GlideUser::none());
            }
            let model = &s.user.model;
            let scorer = UserScorer::new(&data.model, model, DEFAULT_WEIGHT);
            let context = scorer.context(NO_WORD, NO_WORD);
            let trigrams = scorer.trigrams(context);
            let unigram = |w: i32| scorer.score_after(context, trigrams, w);
            let learned = |w: i32| model.count(w) > 0.0;
            let blocked = |w: i32, node: i32| model.blocked_at(w, node);
            let user = GlideUser {
                version: Some(vec![i64::from(model.changes)]),
                unigram: Some(&unigram),
                words: Some(model as &dyn UserWords),
                learned: Some(&learned),
                blocked: &blocked,
            };
            glide.decode(&g.path, &layout, n, &spelling, &user)
        })
    }

    fn block_other(&self, table: bool) -> super::session::BlockOther<'d> {
        let events = self.events.clone();
        if table {
            let (habits, shared, kind) = (self.habits.clone(), self.shared.clone(), self.table_kind.clone());
            return Box::new(move |r: &GlideReading, act| {
                if act {
                    events.borrow_mut().push(format!("blockunder\t{}\t{}", esc(&r.keys), esc(&r.word)));
                    habits.block_under(&Code { kind: kind.clone(), keys: r.keys.clone() }, &r.word, true);
                    shared.borrow_mut().user.sync();
                }
                Some(BlockScope::UnderCode)
            });
        }
        let shared = self.shared.clone();
        Box::new(move |r: &GlideReading, act| {
            let Some(e) = word_lists::entry(&text(&r.word), &text(&r.pinyin)) else { return None };
            if act {
                let blocked = shared.borrow_mut().user.model.block(&e);
                events.borrow_mut().push(format!("blockother\t{}\t{}", esc(&r.word), b(blocked)));
            }
            Some(BlockScope::Everywhere)
        })
    }

    fn make(&mut self) -> GlideSession<'d, StandInSession<'d>> {
        let c = self.config.clone();
        let inner =
            StandInSession::new(self.source(&c), c.options.clone(), self.events.clone(), self.learned(self.kind(&c)));
        let between = c.between.clone().unwrap_or(if c.table { Action::Pick(0) } else { Action::key(SEPARATOR) });
        let withheld = c.withheld.clone();
        let events = self.events.clone();
        let typed: Box<dyn Fn(u16) -> Action> = if c.letters {
            Box::new(|ch| {
                if ch == SEPARATOR {
                    super::session::glided_key(ch)
                } else {
                    Action::Letter { letter: ch, again: false, glided: true }
                }
            })
        } else {
            Box::new(super::session::glided_key)
        };
        let session = GlideSession::new(inner, between, self.read(&c))
            .blocked(Box::new(move |w| withheld.contains(w)))
            .typed(typed)
            .readings(c.readings)
            .held_back(Box::new(move |s: &mut StandInSession<'d>, r: &GlideReading| {
                let first = s.candidates(0, 1).into_iter().next().map(|c| c.text).unwrap_or_default();
                events.borrow_mut().push(format!("held\t{}\t{}\t{}", esc(&r.word), esc(&r.pinyin), esc(&first)));
            }));
        if c.block_other { session.block_other(self.block_other(c.table)) } else { session }
    }

    fn ask(&mut self, f: &[&str], out: &mut String) {
        if f[0] == "?read" {
            let mut g = vec!["glide"];
            g.extend_from_slice(&f[1..]);
            let Action::Glide { glide: Some(path), .. } = action(&g) else { panic!("a glide") };
            if let Action::Glide { readings: Some(readings), .. } = self.session().read_glide(path) {
                for r in readings {
                    let bits = format!("{:08x}", r.score.to_bits());
                    q(out, &[esc(&r.keys), esc(&r.word), bits, esc(&r.pinyin)]);
                }
            }
            return;
        }
        let s = self.session();
        assert!(stand_in::ask(s, f, out), "no question {}", f[0]);
    }
}
