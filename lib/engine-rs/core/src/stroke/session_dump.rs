// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The 笔画 sessions driven by a script (ime-eval's `StrokeSessionDump`, whose doc gives the settings and
//! questions it adds to `SessionDump`'s format): the Kotlin sessions' lines are held to these byte for byte.

use super::filter::{LOOK_AHEAD, SINGLES};
use super::lookup::{BLOCK_TABLE, KEY};
use super::{
    Mainland, ModelWords, StrokeFilter, StrokeFilterSession, StrokeIndex, StrokeLookup, StrokeOptions, StrokeParts,
    StrokeSession, StrokeWords, Strokes,
};
use crate::data::{CharInfo, NO_WORD, PinyinData, WordIndex};
use crate::lattice::{CharReadings, CoarseWords, PREDICTOR_USER_WEIGHT, Predictor, char_readings_of};
use crate::learn::clock::LearnClock;
use crate::learn::habits::{Habits, LogHabits};
use crate::learn::log::{LearnLog, LogOptions};
use crate::learn::record::kinds;
use crate::learn::{Code, LearnRecord, Words, records};
use crate::pinyin::syllables;
use crate::session::dump::write;
use crate::session::script::{action, esc, unesc};
use crate::session::{Action, BlockScope, Choice, Clock, Offer, Offers, Session, Snapshot, UserSide};
use crate::text::{Text, u16s};
use crate::user::UserModel;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

/// What the sessions are made over, made once by the caller (`StrokeSessionDump`'s fields).
pub struct StrokeSessionData<'d> {
    pub data: &'d PinyinData<'d>,
    pub index: &'d WordIndex<'d, 'd>,
    pub strokes: &'d Strokes<'d>,
    pub words: Rc<StrokeWords<'d, 'd>>,
    pub text_words: &'d ModelWords<'d, 'd>,
    /// The index with the mainland's orders, and without.
    pub with_mainland: Rc<StrokeIndex<'d, 'd>>,
    pub without: Rc<StrokeIndex<'d, 'd>>,
    pub char_info: Option<&'d CharInfo<'d>>,
}

/// Runs [script] (`StrokeSessionDump.run`), the lines into [out].
pub fn run<'d>(d: &'d StrokeSessionData<'d>, script: &str, out: &mut String) {
    let mut runner = Runner::new(d);
    for line in script.lines() {
        runner.line(line, out);
    }
}

const ON: [&str; 8] = ["order", "offer", "prediction", "user", "block", "mainland", "strokes", "lookupblock"];

/// `StrokeSessionDump.clock`.
struct LearnAt(AtomicI64);

impl LearnClock for LearnAt {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }

    fn offset(&self, _at: i64) -> i32 {
        8 * 3_600_000
    }
}

/// `StrokeSessionDump.Typed`: a stand-in pinyin under 笔画查字, letters typed as they are (`;` too once one is);
/// its candidates the text, its upper case and it twice; the text a context last went on from as its labels.
struct Typed {
    typed: Text,
    cursor: usize,
    after: Text,
    learning: bool,
}

impl Typed {
    fn new() -> Self {
        Typed { typed: Text::new(), cursor: 0, after: Text::new(), learning: true }
    }

    fn shown(&self) -> Vec<Text> {
        if self.typed.is_empty() {
            return Vec::new();
        }
        let upper = self.typed.iter().map(|&c| if (0x61..=0x7a).contains(&c) { c - 0x20 } else { c }).collect();
        vec![self.typed.clone(), upper, [self.typed.as_slice(), self.typed.as_slice()].concat()]
    }

    fn pick(&mut self, i: i32) -> Snapshot {
        match usize::try_from(i).ok().and_then(|i| self.shown().get(i).cloned()) {
            Some(t) => self.done(t, true),
            None => self.snapshot(Text::new(), true),
        }
    }

    fn done(&mut self, commit: Text, handled: bool) -> Snapshot {
        self.typed.clear();
        self.cursor = 0;
        self.snapshot(commit, handled)
    }

    fn snapshot(&self, commit: Text, handled: bool) -> Snapshot {
        let mut s = Snapshot::new(commit, self.typed.clone(), self.shown(), 0, false, false, handled, false);
        s.cursor = if self.cursor < self.typed.len() { self.cursor as i32 } else { -1 };
        s.labels = self.after.clone();
        s
    }

    fn has(&self, index: i32) -> bool {
        usize::try_from(index).is_ok_and(|i| i < self.shown().len())
    }
}

impl Session for Typed {
    fn apply(&mut self, action: &Action) -> Snapshot {
        match action {
            Action::Key { char, .. } if self.reads(*char) => {
                self.typed.push(*char);
                self.cursor = self.typed.len();
                self.snapshot(Text::new(), true)
            }
            Action::Key { .. } => self.done(self.typed.clone(), false),
            Action::Backspace if self.typed.is_empty() => self.snapshot(Text::new(), false),
            Action::Backspace => {
                self.typed.pop();
                self.cursor = self.typed.len();
                self.snapshot(Text::new(), true)
            }
            Action::Select(i) | Action::Pick(i) => self.pick(*i),
            Action::CommitRaw => self.done(self.typed.clone(), true),
            Action::Reset => self.done(Text::new(), true),
            Action::Context(c) => {
                self.after = c.before.clone();
                self.done(Text::new(), true)
            }
            Action::Step(by) => {
                self.cursor = Action::step_to(*by, self.cursor, self.typed.len());
                self.snapshot(Text::new(), true)
            }
            _ => self.snapshot(Text::new(), true),
        }
    }

    fn reads(&self, c: u16) -> bool {
        (0x61..=0x7a).contains(&c) || c == b';' as u16 && !self.typed.is_empty()
    }

    fn learning(&self) -> bool {
        self.learning
    }

    fn set_learning(&mut self, on: bool) {
        self.learning = on;
    }

    fn candidates(&mut self, from: i32, count: i32) -> Vec<Choice> {
        let all = self.shown();
        let at = |i: i32| (i.max(0) as usize).min(all.len());
        all[at(from)..at(from.wrapping_add(count)).max(at(from))]
            .iter()
            .map(|t| Choice { text: t.clone(), hint: Text::new(), readings: Vec::new() })
            .collect()
    }

    fn offers(&mut self, index: i32) -> Offers {
        if self.has(index) { Offers::of(Offer::Forget) } else { Offers::NONE }
    }

    fn block_scope(&mut self, index: i32) -> Option<BlockScope> {
        self.has(index).then_some(BlockScope::Everywhere)
    }
}

/// The session a `@new` made, as `@wrap` has it.
enum Made<'d> {
    Plain(Box<StrokeSession<'d>>),
    Filter(Box<StrokeFilterSession<'d, 'd, StrokeSession<'d>>>),
    Lookup(Box<StrokeLookup<'d, Typed>>),
}

impl<'d> Made<'d> {
    fn session(&mut self) -> &mut dyn Session {
        match self {
            Made::Plain(s) => s.as_mut(),
            Made::Filter(f) => f.as_mut(),
            Made::Lookup(l) => l.as_mut(),
        }
    }

    // the 笔画 session's hold on the user's model, where it has one
    fn user(&mut self) -> Option<&mut Option<UserSide<'d>>> {
        match self {
            Made::Plain(s) => Some(&mut s.user),
            Made::Filter(f) => Some(&mut f.session.user),
            Made::Lookup(_) => None,
        }
    }
}

// each character's likeliest reading, apostrophed (zhong'guo): the dump's stand-in for the pack's readings
fn pinyin_of(d: &StrokeSessionData, readings: &CharReadings, text: &[u16]) -> Option<Text> {
    if text.is_empty() {
        return None;
    }
    let plain = Predictor {
        model: &d.data.model,
        vocabulary: &d.data.vocabulary,
        dictionary: Some(&d.data.dictionary),
        user: None,
        user_weight: PREDICTOR_USER_WEIGHT,
        coarse: None,
        char_readings: readings,
        after: Text::new(),
    };
    let mut spelt = Vec::new();
    for &c in text {
        let id = d.index.find(&[c]);
        let r = if id == NO_WORD { None } else { plain.reading(id) };
        spelt.push(syllables().spelling(*r?.first()?).to_string());
    }
    Some(u16s(&spelt.join("'")))
}

fn b(v: bool) -> &'static str {
    if v { "1" } else { "0" }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn q(out: &mut String, fields: &[String]) {
    out.push('Q');
    for f in fields {
        out.push('\t');
        out.push_str(f);
    }
    out.push('\n');
}

/// `StrokeSessionDump`'s state: the settings for the next `@new`, the learning record and the session.
struct Runner<'d> {
    d: &'d StrokeSessionData<'d>,
    readings: Rc<CharReadings>,
    flags: HashMap<&'static str, bool>,
    page: usize,
    held: Rc<HashSet<Text>>,
    // the words added by hand and how often they changed, read live by the sessions as the lexicon's are
    added: Rc<RefCell<(i32, Vec<Text>)>>,
    coarse: Vec<String>,
    wrap: String,
    singles: usize,
    look_ahead: usize,
    key: u16,
    learn_at: Arc<LearnAt>,
    habits: Arc<LogHabits>,
    kind: Text,
    clock: Rc<Clock>,
    // the user's model while no session holds it
    user: Option<UserSide<'d>>,
    session: Option<Made<'d>>,
}

impl<'d> Runner<'d> {
    fn new(d: &'d StrokeSessionData<'d>) -> Self {
        let learn_at = Arc::new(LearnAt(AtomicI64::new(1_765_000_000_000)));
        let log = Arc::new(Mutex::new(LearnLog::new(None, learn_at.clone(), LogOptions::default())));
        log.lock().expect("the log").open();
        let habits = Arc::new(LogHabits::new(log.clone(), Arc::new(|_| {})));
        let model = UserModel::new(&d.data.dictionary, &d.data.vocabulary, Some(d.index), None, false);
        let mut flags: HashMap<&'static str, bool> = ON.iter().map(|n| (*n, true)).collect();
        flags.insert("spacepicks", false);
        Runner {
            d,
            readings: Rc::new(char_readings_of(&d.data.dictionary, &d.data.vocabulary)),
            flags,
            page: 5,
            held: Rc::new(HashSet::new()),
            added: Rc::default(),
            coarse: Vec::new(),
            wrap: "-".into(),
            singles: SINGLES,
            look_ahead: LOOK_AHEAD,
            key: KEY,
            learn_at,
            habits,
            kind: kinds::table(&u16s(BLOCK_TABLE)),
            clock: Clock::shared(),
            user: Some(UserSide::learning(model, log)),
            session: None,
        }
    }

    fn on(&self, name: &str) -> bool {
        self.flags[name]
    }

    fn session(&mut self) -> &mut dyn Session {
        self.session.as_mut().expect("@new first").session()
    }

    fn line(&mut self, raw: &str, out: &mut String) {
        if raw.trim().is_empty() {
            return;
        }
        let f: Vec<&str> = raw.split('\t').collect();
        if let Some(name) = f[0].strip_prefix('@') {
            out.push_str(raw);
            out.push('\n');
            self.set(name, f.get(1).copied().unwrap_or(""));
        } else if f[0].starts_with('?') {
            out.push_str(raw);
            out.push('\n');
            self.ask(&f, out);
        } else {
            out.push('>');
            out.push_str(raw);
            out.push('\n');
            let s = self.session().apply(&action(&f));
            write(&s, out);
        }
        // what learning wrote reaches the model at once, as the Kotlin log's listener applies it
        if let Some(u) = self.user.as_mut() {
            u.sync();
        }
        if let Some(Some(u)) = self.session.as_mut().and_then(Made::user) {
            u.sync();
        }
    }

    fn set(&mut self, name: &str, arg: &str) {
        let list = || -> Vec<Text> {
            if arg == "-" || arg.is_empty() { Vec::new() } else { arg.split(',').map(unesc).collect() }
        };
        let count = || -> usize { arg.parse().expect("a number") };
        match name {
            "new" => self.make(),
            "learning" => self.session().set_learning(arg == "on"),
            "uptime" => self.clock.uptime.set(arg.parse().expect("milliseconds")),
            "at" => self.learn_at.0.store(arg.parse().expect("milliseconds"), Ordering::SeqCst),
            "page" => self.page = count(),
            "held" => self.held = Rc::new(list().into_iter().collect()),
            "added" => {
                let mut added = self.added.borrow_mut();
                *added = (added.0 + 1, list());
            }
            "coarse" => self.coarse = list().iter().map(|w| String::from_utf16_lossy(w)).collect(),
            "wrap" => self.wrap = arg.to_string(),
            "singles" => self.singles = count(),
            "lookahead" => self.look_ahead = count(),
            "key" => self.key = unesc(arg)[0],
            _ => {
                let key = ON.iter().chain(["spacepicks"].iter()).find(|n| **n == name);
                self.flags.insert(key.unwrap_or_else(|| panic!("no setting @{name}")), arg == "on");
            }
        }
    }

    fn make(&mut self) {
        if let Some(Some(u)) = self.session.as_mut().and_then(Made::user).map(Option::take) {
            self.user = Some(u);
        }
        self.session = None;
        let made = match self.wrap.as_str() {
            "filter" => {
                let stroke = self.stroke();
                let orders: &'d dyn Mainland = match self.d.char_info {
                    Some(c) if self.on("mainland") => c,
                    _ => &(),
                };
                let filter = self
                    .on("strokes")
                    .then(|| StrokeFilter::new(Some(self.d.strokes), orders, self.look_ahead, self.singles));
                Made::Filter(Box::new(StrokeFilterSession::new(stroke, filter, self.page)))
            }
            "lookup" => Made::Lookup(Box::new(self.lookup())),
            _ => Made::Plain(Box::new(self.stroke())),
        };
        self.session = Some(made);
    }

    fn stroke(&mut self) -> StrokeSession<'d> {
        let d = self.d;
        let user = self.on("user");
        let index = if self.on("mainland") { &d.with_mainland } else { &d.without };
        let habits: Arc<dyn Habits> = self.habits.clone();
        let forgets = self.habits.clone();
        let (held, readings) = (self.held.clone(), self.readings.clone());
        let (texts, changes) = (self.added.clone(), self.added.clone());
        let parts = StrokeParts {
            data: d.data,
            index: d.index,
            words: d.text_words,
            scored_by_user: false,
            strokes: self.on("strokes").then(|| (index.clone(), d.words.clone())),
            options: StrokeOptions {
                page_size: self.page,
                order_by_use: self.on("order"),
                offer_words: self.on("offer"),
                space_picks_prediction: self.on("spacepicks"),
            },
            prediction: self.on("prediction"),
            coarse: CoarseWords::of(&self.coarse, |w| d.index.find(&u16s(w))),
            habits,
            kind: self.kind.clone(),
            // the session's user model only: one it does not hold is not its to block in
            block: (self.on("block") && user).then(|| -> super::BlockWith<'d> {
                Box::new(|m: &mut UserModel<'d>, e| {
                    m.block(e);
                })
            }),
            forgotten: Box::new(move |t: &[u16]| forgets.forget(t)),
            blocked_under: None,
            held: Box::new(move |t: &[u16]| held.contains(t)),
            simplify: Box::new(<[u16]>::to_vec),
            reading_of: Box::new(move |t: &[u16]| pinyin_of(d, &readings, t)),
            clock: self.clock.clone(),
            added_texts: Box::new(move || texts.borrow().1.clone()),
            added_changes: Box::new(move || changes.borrow().0),
        };
        StrokeSession::new(parts, if user { self.user.take() } else { None })
    }

    fn lookup(&self) -> StrokeLookup<'d, Typed> {
        let d = self.d;
        let mut l = StrokeLookup::new(Typed::new(), self.on("strokes").then_some(d.strokes), self.page);
        let (held, readings) = (self.held.clone(), self.readings.clone());
        l.reading = Box::new(move |t: &[u16]| pinyin_of(d, &readings, t).unwrap_or_default());
        l.blocked = Box::new(move |t: &[u16]| held.contains(t));
        let (habits, kind) = (self.habits.clone(), self.kind.clone());
        l.blocked_under =
            Box::new(move |s: &[u16]| habits.blocked_under(&Code { kind: kind.clone(), keys: s.to_vec() }));
        if self.on("lookupblock") {
            let (habits, kind) = (self.habits.clone(), self.kind.clone());
            l.block_under = Some(Box::new(move |s: &[u16], t: &[u16]| {
                habits.block_under(&Code { kind: kind.clone(), keys: s.to_vec() }, t, true)
            }));
        }
        l.key = self.key;
        l
    }

    fn ask(&mut self, f: &[&str], out: &mut String) {
        let int = |k: usize| -> i32 { f[k].parse().expect("a number") };
        let habits = self.habits.clone();
        let kind = self.kind.clone();
        let s = self.session();
        match f[0] {
            "?cand" => {
                for c in s.candidates(int(1), int(2)) {
                    let readings: Vec<String> = c.readings.iter().map(|r| esc(r)).collect();
                    q(out, &[esc(&c.text), esc(&c.hint), readings.join(",")]);
                }
            }
            "?offers" => {
                let names: Vec<&str> = s.offers(int(1)).iter().map(|o| o.name()).collect();
                q(out, &[names.join(",")]);
            }
            "?why" => q(out, &crate::session::script::why_fields(s.why(int(1)).as_ref())),
            "?reading" => match s.reading_of(int(1)) {
                None => q(out, &["-".into()]),
                Some(r) => {
                    let words: Vec<String> = r
                        .iter()
                        .map(|w| {
                            let spelt: Vec<&str> = w.syllables.iter().map(|&y| syllables().spelling(y)).collect();
                            format!("{}:{}:{}", esc(&u16s(&w.text)), w.word, spelt.join(" "))
                        })
                        .collect();
                    q(out, &[words.join("\t")]);
                }
            },
            "?lookedup" => {
                let l = s.looked_up(int(1));
                q(out, &[l.map_or("-".into(), |t| esc(&t))]);
            }
            "?scope" => {
                let scope = s.block_scope(int(1)).map(|b| match b {
                    BlockScope::Everywhere => "EVERYWHERE",
                    BlockScope::UnderCode => "UNDER_CODE",
                });
                q(out, &[scope.unwrap_or("-").into()]);
            }
            "?last" => {
                let last = s.last_commit().map(|c| hex(&records::encode(&LearnRecord::Commit(c))));
                q(out, &[last.unwrap_or_else(|| "-".into())]);
            }
            "?reread" => match s.reread() {
                None => q(out, &["-".into()]),
                Some(snapshot) => write(&snapshot, out),
            },
            "?handback" => {
                let h = s.hand_back();
                let record = h.record.map(|c| hex(&records::encode(&LearnRecord::Commit(c))));
                q(out, &[esc(&h.picked), esc(&h.keys), record.unwrap_or_else(|| "-".into())]);
            }
            "?passedon" => s.passed_on(),
            "?reads" => q(out, &[b(s.reads(unesc(f[1])[0])).into()]),
            "?ends" => q(out, &[b(s.ends_input(unesc(f[1])[0])).into()]),
            "?typed" => s.typed(&unesc(f.get(1).copied().unwrap_or(""))),
            "?props" => {
                let props = [s.takes_every_character(), s.picks_by_digit(), s.rereads(), s.learning()];
                q(out, &props.map(|p| b(p).to_string()));
            }
            "?unblock" => habits.block_under(&Code { kind, keys: u16s(f[1]) }, &unesc(f[2]), false),
            "?habit" => {
                let code = Code { kind, keys: u16s(f[1]) };
                let text = unesc(f[2]);
                let pinned = habits.pinned(&code).map_or("-".into(), |w| esc(&w.text));
                let fields = [
                    habits.uses(&code, &Words::of(text.clone(), Text::new())).to_string(),
                    pinned,
                    b(habits.blocked_under(&code).contains(&text)).into(),
                    b(habits.knows(&text)).into(),
                ];
                q(out, &fields);
            }
            other => panic!("no question {other}"),
        }
    }
}
