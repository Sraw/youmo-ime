// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A [HandwritingSession], alone or under an [InkOver] over a [StandInSession], driven by a script (ime-eval's
//! `HandwritingSessionDump` at the tag v0.7.3, whose doc gives the format): the recognizer's readings come in the Ink actions. The
//! Kotlin dump's lines are held to these byte for byte.

use super::session::{DEFAULT_PAGE_SIZE, NO_PIECE};
use super::{HandwritingParts, HandwritingSession, InkOver, InkReading};
use crate::data::{PinyinData, WordIndex};
use crate::lattice::CoarseWords;
use crate::learn::clock::LearnClock;
use crate::learn::habits::{Habits, LogHabits};
use crate::learn::log::{LearnLog, LogOptions};
use crate::rerank::SentencePicker;
use crate::session::dump::write;
use crate::session::script::{action as script_action, esc, unesc};
use crate::session::{Action, Session, Snapshot, UserSide};
use crate::stand_in::{self, Events, Options, StandInSession, q};
use crate::text::{Text, code_point_count, offset_back_by_code_points, u16s};
use crate::user::{Entry, UserModel, word_lists};
use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

/// Runs [script] over [data], the lines into [out] (`HandwritingSessionDump.run`).
pub fn run(data: &PinyinData, script: &str, out: &mut String) {
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let mut runner = Runner::new(data, &index);
    for line in script.lines() {
        runner.line(line, out);
    }
}

/// `HandwritingSessionDump.action`: `ink piece -` an empty reading.
pub fn action(f: &[&str]) -> Action {
    if f[0] == "ink" && f.get(2) == Some(&"-") {
        return Action::Ink {
            piece: f[1].parse().expect("a piece"),
            reading: Some(InkReading { texts: Vec::new(), scores: Vec::new() }),
        };
    }
    script_action(f)
}

/// `HandwritingSessionDump.Config`.
#[derive(Clone)]
struct Config {
    over: bool,
    decoder: bool,
    prediction: bool,
    user: bool,
    block: bool,
    page: usize,
    held: Rc<HashSet<Text>>,
    coarse: Vec<String>,
    picker: Option<usize>,
    ended: i32,
    predict: Vec<Text>,
    words: HashMap<Text, Vec<Text>>,
}

fn list(s: &str) -> Vec<Text> {
    if s == "-" || s.is_empty() { Vec::new() } else { s.split(',').map(unesc).collect() }
}

impl Config {
    fn new() -> Self {
        Config {
            over: false,
            decoder: true,
            prediction: true,
            user: true,
            block: true,
            page: DEFAULT_PAGE_SIZE,
            held: Rc::default(),
            coarse: Vec::new(),
            picker: None,
            ended: NO_PIECE,
            predict: Vec::new(),
            words: HashMap::new(),
        }
    }

    fn set(&mut self, name: &str, f: &[&str]) {
        let arg = f.get(1).copied().unwrap_or("");
        match name {
            "page" => self.page = arg.parse().expect("a size"),
            "held" => self.held = Rc::new(list(arg).into_iter().collect()),
            "coarse" => self.coarse = list(arg).iter().map(|t| String::from_utf16_lossy(t)).collect(),
            "picker" => self.picker = (arg != "-").then(|| arg.parse().expect("an index")),
            "ended" => self.ended = arg.parse().expect("a piece"),
            "predict" => self.predict = list(arg),
            "words" => {
                self.words.insert(unesc(arg), list(f.get(2).copied().unwrap_or("-")));
            }
            "over" => self.over = arg == "on",
            "decoder" => self.decoder = arg == "on",
            "prediction" => self.prediction = arg == "on",
            "user" => self.user = arg == "on",
            "block" => self.block = arg == "on",
            _ => panic!("no setting @{name}"),
        }
    }
}

/// `HandwritingSessionDump.Clock`.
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

/// The user's model while no session holds it.
type Slot<'d> = Rc<RefCell<Option<UserSide<'d>>>>;

/// The dump's sentence picker: the [n]th first, each call told.
struct Picker {
    n: usize,
    events: Events,
}

impl SentencePicker for Picker {
    fn pick(&mut self, context: &[u16], readings: &[Text], _scores: &[f32]) -> usize {
        self.events.borrow_mut().push(format!("picker\t{}\t{}", esc(context), readings.len()));
        self.n
    }
}

/// What makes a handwriting session as at `@new` (the Kotlin dump's `handwriting(c)`).
#[derive(Clone)]
struct Maker<'d> {
    data: &'d PinyinData<'d>,
    index: &'d WordIndex<'d, 'd>,
    habits: Arc<LogHabits>,
    events: Events,
    user: Slot<'d>,
    c: Config,
}

impl<'d> Maker<'d> {
    fn make(&self) -> HandwritingSession<'d> {
        let c = &self.c;
        let mut p = HandwritingParts::new(self.data, self.index);
        p.decoder = c.decoder;
        p.prediction = c.prediction;
        p.page_size = c.page;
        let held = c.held.clone();
        p.held = Rc::new(move |t| held.contains(t));
        let index = self.index;
        p.coarse = CoarseWords::of(&c.coarse, |w| index.find(&u16s(w)));
        p.reranker = c.picker.map(|n| Box::new(Picker { n, events: self.events.clone() }) as Box<dyn SentencePicker>);
        if c.block {
            let (events, slot) = (self.events.clone(), self.user.clone());
            p.block = Some(Box::new(move |m: Option<&mut UserModel<'d>>, e: &Entry| {
                let blocked = match m {
                    Some(m) => m.block(e),
                    None => slot.borrow_mut().as_mut().expect("the user").model.block(e),
                };
                events.borrow_mut().push(format!("block\t{}\t{}", esc(&e.text), b(blocked)));
            }));
        }
        let (events, habits) = (self.events.clone(), self.habits.clone());
        p.forgotten = Box::new(move |t| {
            events.borrow_mut().push(format!("forgot\t{}", esc(t)));
            habits.forget(t);
        });
        p.ended = c.ended;
        p.habits = self.habits.clone();
        let user = if c.user { self.user.borrow_mut().take() } else { None };
        HandwritingSession::new(p, user)
    }
}

/// The session a script drives.
enum Made<'d> {
    Alone(Box<HandwritingSession<'d>>),
    Over(Box<InkOver<'d, StandInSession<'d>>>),
}

impl<'d> Made<'d> {
    fn session(&mut self) -> &mut dyn Session {
        match self {
            Made::Alone(h) => h.as_mut(),
            Made::Over(o) => o.as_mut(),
        }
    }

    /// `written()`: the handwriting session, if made.
    fn written(&mut self) -> Option<&mut HandwritingSession<'d>> {
        match self {
            Made::Alone(h) => Some(h),
            Made::Over(o) => o.handwriting_made_mut(),
        }
    }

    fn over(&mut self) -> &mut InkOver<'d, StandInSession<'d>> {
        match self {
            Made::Over(o) => o,
            Made::Alone(_) => panic!("not under an InkOver"),
        }
    }
}

/// `HandwritingSessionDump.Runner`.
struct Runner<'d> {
    data: &'d PinyinData<'d>,
    index: &'d WordIndex<'d, 'd>,
    config: Config,
    learn_at: Arc<LearnAt>,
    log: Arc<Mutex<LearnLog>>,
    habits: Arc<LogHabits>,
    events: Events,
    user: Slot<'d>,
    spelled: Rc<OnceCell<stand_in::Spelled>>,
    session: Option<Made<'d>>,
    field: Text,
}

impl<'d> Runner<'d> {
    fn new(data: &'d PinyinData<'d>, index: &'d WordIndex<'d, 'd>) -> Self {
        let learn_at = Arc::new(LearnAt(AtomicI64::new(1_765_000_000_000)));
        let log = Arc::new(Mutex::new(LearnLog::new(None, learn_at.clone(), LogOptions::default())));
        log.lock().expect("the log").open();
        let habits = Arc::new(LogHabits::new(log.clone(), Arc::new(|_| {})));
        let model = UserModel::new(&data.dictionary, &data.vocabulary, Some(index), None, false);
        let user = UserSide::learning(model, log.clone());
        Runner {
            data,
            index,
            config: Config::new(),
            learn_at,
            log,
            habits,
            events: Events::default(),
            user: Rc::new(RefCell::new(Some(user))),
            spelled: Rc::new(OnceCell::new()),
            session: None,
            field: Text::new(),
        }
    }

    fn made(&mut self) -> &mut Made<'d> {
        self.session.as_mut().expect("@new first")
    }

    /// The user's model wherever it is, its changes applied: the Kotlin log's listener applies them at once.
    fn sync(&mut self) {
        if let Some(u) = self.user.borrow_mut().as_mut() {
            u.sync();
        }
        if let Some(u) = self.session.as_mut().and_then(|m| m.written()).and_then(|h| h.user.as_mut()) {
            u.sync();
        }
    }

    fn with_model<T>(&mut self, f: impl FnOnce(&mut UserModel<'d>) -> T) -> T {
        if let Some(u) = self.session.as_mut().and_then(|m| m.written()).and_then(|h| h.user.as_mut()) {
            return f(&mut u.model);
        }
        f(&mut self.user.borrow_mut().as_mut().expect("the user").model)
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
            let a = if f[0] == "field" { self.host(&f) } else { action(&f) };
            let s = self.made().session().apply(&a);
            self.put(&s);
            write(&s, out);
        }
        self.sync();
        for e in self.events.borrow_mut().drain(..) {
            out.push_str("e\t");
            out.push_str(&e);
            out.push('\n');
        }
    }

    fn setting(&mut self, name: &str, f: &[&str]) {
        match name {
            "new" => self.make(),
            "learning" => self.made().session().set_learning(f[1] == "on"),
            "at" => self.learn_at.0.store(f[1].parse().expect("milliseconds"), Ordering::SeqCst),
            "undo" => {
                let undone = {
                    let mut log = self.log.lock().expect("the log");
                    let seq = log.state().next_seq - 1;
                    log.undo(seq)
                };
                self.sync();
                self.events.borrow_mut().push(format!("undo\t{}", b(undone)));
            }
            "unblock" => {
                if let Some(e) = word_lists::entry(&String::from_utf16_lossy(&unesc(f[1])), f[2]) {
                    self.with_model(|m| m.unblock(&e));
                    self.events.borrow_mut().push("unblocked".into());
                }
            }
            _ => self.config.set(name, f),
        }
    }

    /// The `field n flags` action: the host's context, the field's last n characters deleted.
    fn host(&mut self, f: &[&str]) -> Action {
        let n = f[1].parse::<usize>().expect("a count").min(code_point_count(&self.field));
        let at = offset_back_by_code_points(&self.field, self.field.len(), n);
        self.field.truncate(at);
        let flags = format!("h{}", f.get(2).copied().unwrap_or("").replace('-', ""));
        script_action(&["context", &esc(&self.field), &flags])
    }

    /// The snapshot's commit put in the field.
    fn put(&mut self, s: &Snapshot) {
        let gone = (s.delete_before.max(0) as usize).min(self.field.len());
        self.field.truncate(self.field.len() - gone);
        self.field.extend_from_slice(&s.commit);
    }

    fn make(&mut self) {
        let back = self.session.take().and_then(|mut m| m.written().and_then(|h| h.user.take()));
        if let Some(u) = back {
            *self.user.borrow_mut() = Some(u);
        }
        let maker = Maker {
            data: self.data,
            index: self.index,
            habits: self.habits.clone(),
            events: self.events.clone(),
            user: self.user.clone(),
            c: self.config.clone(),
        };
        if !maker.c.over {
            self.session = Some(Made::Alone(Box::new(maker.make())));
            return;
        }
        let c = &maker.c;
        let options = Options { page: c.page as i32, predict: c.predict.clone(), ..Options::default() };
        let (words, spelled, data) = (c.words.clone(), self.spelled.clone(), self.data);
        let source = Box::new(move |input: &[u16]| {
            if let Some(w) = words.get(input) {
                return w.iter().map(|t| (t.clone(), Text::new())).collect();
            }
            let key: Text = input.iter().copied().filter(|&c| c != u16::from(b'\'')).collect();
            spelled.get_or_init(|| stand_in::spelled(data)).get(&key).cloned().unwrap_or_default()
        });
        let inner = StandInSession::new(source, options, self.events.clone(), Box::new(|_, _, _, _| {}));
        self.session = Some(Made::Over(Box::new(InkOver::new(inner, Box::new(move || maker.make())))));
    }

    fn ask(&mut self, f: &[&str], out: &mut String) {
        match f[0] {
            "?hold" => {
                let mut ink = vec!["ink"];
                ink.extend_from_slice(&f[1..]);
                if let (Some(h), Action::Ink { piece, reading }) = (self.made().written(), action(&ink)) {
                    h.hold(piece, reading.as_ref());
                }
            }
            "?pieces" => {
                let w = self.made().written();
                let ended = w.as_ref().map_or("-".into(), |h| h.ended().to_string());
                let latest = w.map_or("-".into(), |h| h.latest_piece().to_string());
                q(out, &[ended, latest]);
            }
            "?inking" => {
                let inking = self.made().over().inking();
                q(out, &[b(inking).into()]);
            }
            "?end" => {
                let s = self.made().over().end_input();
                write(&s, out);
            }
            _ => {
                let s = self.made().session();
                assert!(stand_in::ask(s, f, out), "no question {}", f[0]);
            }
        }
    }
}
