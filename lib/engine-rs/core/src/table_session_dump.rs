// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A table session driven by a script, in the pinyin session dump's format (ime-eval's `TableSessionDump`, whose doc
//! gives the settings and questions): the Kotlin session's lines are held to these byte for byte
//! (`parity/table-session/`, specs/rust-engine.md).

use crate::PinyinData;
use crate::data::{NO_WORD, WordIndex};
use crate::lattice::{CharReadings, CoarseWords, ModelScores, TextWords, char_readings_of};
use crate::learn::clock::LearnClock;
use crate::learn::habits::{Habits, LogHabits, Off};
use crate::learn::log::{LearnLog, LogOptions};
use crate::learn::record::kinds;
use crate::learn::{LearnRecord, LearnTo, records};
use crate::phrase::{CustomPhrases, PhraseBook};
use crate::pinyin::{PinyinSegmenter, SlipCost};
use crate::reading::WordReading;
use crate::rerank::SentencePicker;
use crate::session::dump::write;
use crate::session::predictions::ModelWords;
use crate::session::script::{action, esc, unesc};
use crate::session::{
    Action, BlockScope, Choice, Clock, HandedBack, Keys, Offers, PinyinParts, PinyinSession, Session, Snapshot,
    UserSide, Why,
};
use crate::table::{
    CodedWords, KeyLabels, SLIPS, SavedPhrases, SharedWords, SlipCosts, TableDictionary, TableLanguage, TableOptions,
    TableParts, TablePredictor, TableSession, code_point_count,
};
use crate::text::{Text, u16s};
use crate::user::UserModel;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

/// Runs [script] over [table] with [data] as the language (`TableSessionDump.run`), the lines into [out].
pub fn run<'d>(table: &'d TableDictionary<'d>, data: &'d PinyinData<'d>, script: &str, out: &mut String) {
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let words = TextWords::new(&data.model, &index, ModelScores(&data.model));
    let model = UserModel::new(&data.dictionary, &data.vocabulary, Some(&index), None, false);
    let readings = char_readings_of(&data.dictionary, &data.vocabulary);
    let lexicon = Lexicon { table, data, index: &index, words: &words, model: &model, readings: &readings };
    let mut runner = Runner::new(&lexicon);
    for line in script.lines() {
        runner.line(line, out);
    }
}

/// `pick`: a made-up sentence picker: the text with the greatest last unit after the context's length in units,
/// ties the first.
pub fn pick(context: &[u16], texts: &[Text]) -> usize {
    let key = |t: &Text| (t.last().map_or(0, |&c| c as i64) + context.len() as i64 * 7) % 101;
    let mut best = 0;
    for i in 0..texts.len() {
        if key(&texts[i]) > key(&texts[best]) {
            best = i;
        }
    }
    best
}

struct Picker;

impl SentencePicker for Picker {
    fn pick(&mut self, context: &[u16], readings: &[Text], _scores: &[f32]) -> usize {
        pick(context, readings)
    }
}

/// `TableDump`'s stand-in for a user's lexicon (`TableSessionDump.Shared`); a word of two or more is blockable.
struct Shared {
    coded: CodedWords,
    mine: HashSet<Text>,
    blocked: HashSet<Text>,
    merged: Vec<(Text, Text)>,
}

impl Shared {
    fn new(table: &TableDictionary, shared: &[Text], merged: &[Text]) -> Self {
        let strip = |t: &Text, mark: u8| t.first().is_some_and(|&c| c == mark as u16).then(|| t[1..].to_vec());
        let texts: Vec<Text> =
            shared.iter().map(|t| strip(t, b'*').or_else(|| strip(t, b'!')).unwrap_or(t.clone())).collect();
        let mut coded_merged: Vec<(Text, Text)> = Vec::new();
        for t in merged.iter().filter(|t| code_point_count(t) >= 2) {
            if let Some(code) = table.encode(t).filter(|c| !table.contains(c, t))
                && !coded_merged.iter().any(|(c, x)| *c == code && x == t)
            {
                coded_merged.push((code, t.clone()));
            }
        }
        Shared {
            coded: CodedWords::new(table, texts.iter().map(Vec::as_slice)),
            mine: shared.iter().filter_map(|t| strip(t, b'*')).collect(),
            blocked: shared.iter().filter_map(|t| strip(t, b'!')).collect(),
            merged: coded_merged,
        }
    }
}

impl SharedWords for Shared {
    fn words(&self, prefix: &[u16]) -> Vec<(Text, Text)> {
        self.coded.words(prefix)
    }

    fn mine(&self, code: &[u16]) -> Vec<(Text, Text)> {
        self.coded.words(code).into_iter().filter(|(c, t)| c == code && self.mine.contains(t)).collect()
    }

    fn longer<'s>(&'s self, prefix: &[u16], by_length: bool) -> Box<dyn Iterator<Item = (Text, Text)> + 's> {
        let mut under: Vec<(Text, Text)> =
            self.merged.iter().filter(|(c, _)| c.len() > prefix.len() && c.starts_with(prefix)).cloned().collect();
        if by_length {
            under.sort_by(|a, b| a.0.len().cmp(&b.0.len()).then_with(|| a.0.cmp(&b.0)));
        } else {
            under.sort_by(|a, b| a.0.cmp(&b.0));
        }
        Box::new(under.into_iter())
    }

    fn leads_anywhere(&self, prefix: &[u16]) -> bool {
        self.coded.leads_anywhere(prefix)
            || (!prefix.is_empty() && self.merged.iter().any(|(c, _)| c.starts_with(prefix)))
    }

    fn blocked(&self, text: &[u16]) -> bool {
        self.blocked.contains(text)
    }

    fn blockable(&self, text: &[u16]) -> bool {
        code_point_count(text) >= 2
    }
}

/// `TableSessionDump.Config`: what the next `@new` session is made with.
struct Config {
    options: TableOptions,
    im: Text,
    flags: HashMap<&'static str, bool>,
    slips: Option<SlipCosts>,
    shared: Vec<Text>,
    merged: Vec<Text>,
    held: HashSet<Text>,
    emoji: HashMap<String, Vec<String>>,
    wphrases: HashMap<String, Vec<String>>,
    phrases: String,
}

const FLAGS: [&str; 6] = ["language", "habits", "predictor", "lookup", "saved", "picker"];

impl Config {
    fn new() -> Self {
        Config {
            options: TableOptions::default(),
            im: u16s("t"),
            flags: FLAGS.iter().map(|f| (*f, *f != "picker")).collect(),
            slips: None,
            shared: Vec::new(),
            merged: Vec::new(),
            held: HashSet::new(),
            emoji: HashMap::new(),
            wphrases: HashMap::new(),
            phrases: String::new(),
        }
    }

    fn on(&self, name: &str) -> bool {
        self.flags[name]
    }

    fn set(&mut self, name: &str, arg: &str) {
        let list = || -> Vec<Text> {
            if arg == "-" || arg.is_empty() { Vec::new() } else { arg.split(',').map(unesc).collect() }
        };
        let text = |t: &str| String::from_utf16_lossy(&unesc(t));
        let map = || -> HashMap<String, Vec<String>> {
            if arg == "-" || arg.is_empty() {
                return HashMap::new();
            }
            arg.split(';')
                .map(|p| {
                    let (w, l) = p.split_once('=').unwrap_or((p, p));
                    (text(w), l.split(',').map(text).collect())
                })
                .collect()
        };
        match name {
            "preset" => self.options = TableOptions::preset(arg).expect("a preset"),
            "opt" => option(&mut self.options, arg),
            "im" => self.im = u16s(arg),
            "slips" => {
                self.slips = match arg {
                    "off" => None,
                    "-" => Some(SLIPS),
                    _ => {
                        let (f, t) = arg.split_once(',').expect("floor,toppingFloor");
                        Some(SlipCosts {
                            cost: SlipCost { floor: f.parse().expect("a floor"), ..SlipCost::default() },
                            topping_floor: t.parse().expect("a floor"),
                        })
                    }
                }
            }
            "shared" => self.shared = list(),
            "merged" => self.merged = list(),
            "held" => self.held = list().into_iter().collect(),
            "emoji" => self.emoji = map(),
            "wphrases" => self.wphrases = map(),
            "phrases" => self.phrases = text(arg),
            _ => {
                let key = FLAGS.iter().find(|f| **f == name).unwrap_or_else(|| panic!("no setting @{name}"));
                self.flags.insert(key, arg == "on");
            }
        }
    }
}

// `TableSessionDump.option`: [TableDump]'s options and the session's own
fn option(o: &mut TableOptions, arg: &str) {
    let (name, value) = arg.split_once('=').expect("name=value");
    let on = value == "on";
    let key = || if value == "-" { None } else { Some(u16s(value)[0]) };
    let keys = || if value == "-" { Vec::new() } else { u16s(value) };
    let int = || value.parse::<i32>().expect("a number");
    match name {
        "autoSelect" => o.auto_select = on,
        "sortByCodeLength" => o.sort_by_code_length = on,
        "orderByUse" => o.order_by_use = on,
        "hint" => o.hint = on,
        "autoSelectLength" => o.auto_select_length = int(),
        "noMatchAutoSelectLength" => o.no_match_auto_select_length = int(),
        "noSortInputLength" => o.no_sort_input_length = int(),
        "matchingKey" => o.matching_key = key(),
        "pinyinKey" => o.pinyin_key = key(),
        "endKeys" => o.end_keys = keys(),
        "selectionKeys" => o.selection_keys = keys(),
        "pageSize" => o.page_size = int() as usize,
        "lookUpKey" => o.look_up_key = on,
        "offerWords" => o.offer_words = on,
        "spacePicks" => o.space_picks_prediction = on,
        "keyLabels" => o.key_labels = KeyLabels::named(value).expect("a KeyLabels"),
        _ => panic!("no option {name}"),
    }
}

/// `TableSessionDump.Clock`: the learning clock the script sets.
struct LearnAt(AtomicI64);

impl LearnClock for LearnAt {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }

    fn offset(&self, _at: i64) -> i32 {
        8 * 3_600_000
    }
}

/// The lookup's pinyin session, kept by the runner too: its user model goes on to the next session.
struct SharedPinyin<'d>(Rc<RefCell<PinyinSession<'d>>>);

impl Session for SharedPinyin<'_> {
    fn apply(&mut self, action: &Action) -> Snapshot {
        self.0.borrow_mut().apply(action)
    }
    fn reads(&self, c: u16) -> bool {
        self.0.borrow().reads(c)
    }
    fn ends_input(&self, c: u16) -> bool {
        self.0.borrow().ends_input(c)
    }
    fn learning(&self) -> bool {
        self.0.borrow().learning()
    }
    fn set_learning(&mut self, on: bool) {
        self.0.borrow_mut().set_learning(on)
    }
    fn candidates(&mut self, from: i32, count: i32) -> Vec<Choice> {
        self.0.borrow_mut().candidates(from, count)
    }
    fn offers(&mut self, index: i32) -> Offers {
        self.0.borrow_mut().offers(index)
    }
    fn why(&mut self, index: i32) -> Option<Why> {
        self.0.borrow_mut().why(index)
    }
    fn reading_of(&mut self, index: i32) -> Option<Vec<WordReading>> {
        self.0.borrow_mut().reading_of(index)
    }
    fn block_scope(&mut self, index: i32) -> Option<BlockScope> {
        self.0.borrow_mut().block_scope(index)
    }
    fn reread(&mut self) -> Option<Snapshot> {
        self.0.borrow_mut().reread()
    }
    fn rereads(&self) -> bool {
        self.0.borrow().rereads()
    }
    fn passed_on(&mut self) {
        self.0.borrow_mut().passed_on()
    }
    fn last_commit(&self) -> Option<crate::learn::Commit> {
        self.0.borrow().last_commit()
    }
    fn hand_back(&mut self) -> HandedBack {
        self.0.borrow_mut().hand_back()
    }
}

/// What the runner reads, made once by [run].
struct Lexicon<'d> {
    table: &'d TableDictionary<'d>,
    data: &'d PinyinData<'d>,
    index: &'d WordIndex<'d, 'd>,
    words: &'d ModelWords<'d>,
    model: &'d UserModel<'d>,
    readings: &'d CharReadings,
}

/// `TableSessionDump.Runner`.
struct Runner<'l, 'd> {
    x: &'l Lexicon<'d>,
    config: Config,
    learn_at: Arc<LearnAt>,
    log: Arc<Mutex<LearnLog>>,
    habits: Arc<LogHabits>,
    // the lookup's pinyin model while no session holds it
    pinyin_user: Option<UserSide<'d>>,
    pinyin: Option<Rc<RefCell<PinyinSession<'d>>>>,
    look_up_mode: Rc<Cell<bool>>,
    told: Rc<RefCell<Vec<Text>>>,
    clock: Rc<Clock>,
    session: Option<TableSession<'l>>,
}

fn b(v: bool) -> &'static str {
    if v { "1" } else { "0" }
}

fn q(out: &mut String, fields: &[String]) {
    out.push('Q');
    for f in fields {
        out.push('\t');
        out.push_str(f);
    }
    out.push('\n');
}

impl<'l, 'd: 'l> Runner<'l, 'd> {
    fn new(x: &'l Lexicon<'d>) -> Self {
        let learn_at = Arc::new(LearnAt(AtomicI64::new(1_765_000_000_000)));
        let log = Arc::new(Mutex::new(LearnLog::new(None, learn_at.clone(), LogOptions::default())));
        log.lock().expect("the log").open();
        let habits = Arc::new(LogHabits::new(log.clone(), Arc::new(|_| {})));
        // the lookup's pinyin learns into this one, as the record's listener counts it
        let model = UserModel::new(&x.data.dictionary, &x.data.vocabulary, Some(x.index), None, false);
        Runner {
            x,
            config: Config::new(),
            learn_at,
            pinyin_user: Some(UserSide::learning(model, log.clone())),
            log,
            habits,
            pinyin: None,
            look_up_mode: Rc::new(Cell::new(false)),
            told: Rc::default(),
            clock: Clock::shared(),
            session: None,
        }
    }

    fn session(&mut self) -> &mut TableSession<'l> {
        self.session.as_mut().expect("@new first")
    }

    fn line(&mut self, raw: &str, out: &mut String) {
        if raw.trim().is_empty() {
            return;
        }
        let f: Vec<&str> = raw.split('\t').collect();
        if let Some(name) = f[0].strip_prefix('@') {
            out.push_str(raw);
            out.push('\n');
            let arg = f.get(1).copied().unwrap_or("");
            match name {
                "new" => self.make(),
                "learning" => self.session().set_learning(arg == "on"),
                "uptime" => self.clock.uptime.set(arg.parse().expect("milliseconds")),
                "now" => {
                    let v: Vec<i32> = arg.split(',').map(|n| n.parse().expect("a number")).collect();
                    self.clock.now.set([v[0], v[1], v[2], v[3], v[4], v[5]]);
                }
                "at" => self.learn_at.0.store(arg.parse().expect("milliseconds"), Ordering::SeqCst),
                _ => self.config.set(name, arg),
            }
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
        self.sync();
    }

    fn sync(&mut self) {
        match &self.pinyin {
            Some(p) => {
                if let Some(u) = p.borrow_mut().user.as_mut() {
                    u.sync();
                }
            }
            None => {
                if let Some(u) = self.pinyin_user.as_mut() {
                    u.sync();
                }
            }
        }
    }

    fn habits(&self) -> Arc<dyn Habits> {
        if self.config.on("habits") { self.habits.clone() } else { Arc::new(Off) }
    }

    fn make(&mut self) {
        self.session = None;
        if let Some(p) = self.pinyin.take() {
            self.pinyin_user = p.borrow_mut().user.take();
        }
        let c = &self.config;
        let x = self.x;
        let language = c.on("language").then(|| self.language());
        let log = c.on("saved").then(|| self.log.clone());
        let saved = SavedPhrases::new(x.table, c.im.clone(), log);
        let pinyin: Option<Box<dyn Session + 'l>> = if c.on("lookup") {
            let p = Rc::new(RefCell::new(PinyinSession::new(self.pinyin_parts(), self.pinyin_user.take())));
            self.pinyin = Some(p.clone());
            Some(Box::new(SharedPinyin(p)))
        } else {
            None
        };
        // the shared words live as long as the runner's lexicon: leaked per session, as a script makes few
        let shared: &'l Shared = Box::leak(Box::new(Shared::new(x.table, &c.shared, &c.merged)));
        let phrases = PhraseBook::new(CustomPhrases::parse(&c.phrases), CustomPhrases::empty(), Box::new(|_| Ok(())));
        let parts = TableParts {
            options: c.options.clone(),
            pinyin,
            saved,
            shared,
            language,
            clock: self.clock.clone(),
            phrases,
            look_up_mode: self.look_up_mode.clone(),
            slips: c.slips,
        };
        self.session = Some(TableSession::new(x.table, parts));
    }

    fn language(&self) -> TableLanguage<'l> {
        let (c, x) = (&self.config, self.x);
        let predictor = || TablePredictor {
            model: &x.data.model,
            vocabulary: &x.data.vocabulary,
            dictionary: Some(&x.data.dictionary),
            user: Some(x.model),
            char_readings: x.readings,
        };
        let reading_predictor = predictor();
        let (emoji, wphrases, held) = (c.emoji.clone(), c.wphrases.clone(), c.held.clone());
        let (blocks, forgets) = (self.told.clone(), self.told.clone());
        let log_habits = self.habits.clone();
        let mut l = TableLanguage::of(x.words);
        l.user = Some(x.model);
        l.reading = Box::new(move |t: &[u16]| {
            let id = x.index.find(t);
            if id == NO_WORD { None } else { reading_predictor.make(Text::new()).reading(id) }
        });
        l.predictor = c.on("predictor").then(predictor);
        if c.on("picker") {
            l.reranker = Some(Box::new(Picker));
        }
        l.block = Some(Box::new(move |e| blocks.borrow_mut().push([u16s("block:"), e.text.clone()].concat())));
        l.forgotten = Box::new(move |t| forgets.borrow_mut().push([u16s("forgot:"), t.to_vec()].concat()));
        l.emoji = Box::new(move |w| emoji.get(w).cloned().unwrap_or_default());
        l.phrases = Box::new(move |w| wphrases.get(w).cloned().unwrap_or_default());
        l.habits = self.habits();
        l.kind = kinds::table(&c.im);
        l.blocked_under = Box::new(move |code| log_habits.blocked_under(code));
        l.held = Box::new(move |t| held.contains(t));
        l
    }

    fn pinyin_parts(&self) -> PinyinParts<'d> {
        let x = self.x;
        let mut p = PinyinParts::new(x.data, x.index, Keys::Plain(Box::new(PinyinSegmenter::new())));
        p.prediction = false;
        p.built_in_phrases = false;
        p.long_phrases = false;
        p.clock = self.clock.clone();
        let index = x.index;
        p.coarse = CoarseWords::of(&[], |w| index.find(&u16s(w)));
        p.learn_to = LearnTo { habits: self.habits(), kind: u16s(kinds::FULL), ..LearnTo::default() };
        p
    }

    fn ask(&mut self, f: &[&str], out: &mut String) {
        let int = |k: usize| -> i32 { f[k].parse().expect("a number") };
        match f[0] {
            "?saved" => {
                let all: Vec<String> =
                    self.session().saved().all().iter().map(|(c, t)| format!("{}:{}", esc(c), esc(t))).collect();
                return q(out, &[all.join(",")]);
            }
            "?state" => {
                let l = self.log.lock().expect("the log");
                let s = l.state();
                let fields = [s.version, s.table_words_version, s.table_blocks_version];
                let mut v: Vec<String> = fields.iter().map(|n| n.to_string()).collect();
                v.push(s.pins.len().to_string());
                v.push(s.table_words.len().to_string());
                return q(out, &v);
            }
            "?told" => {
                let told: Vec<String> = self.told.borrow().iter().map(|t| esc(t)).collect();
                self.told.borrow_mut().clear();
                return q(out, &[told.join(",")]);
            }
            _ => {}
        }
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
            "?why" => match s.why(int(1)) {
                None => q(out, &["-".into()]),
                Some(w) => q(
                    out,
                    &[
                        w.tier.map_or("-", |t| t.name()).into(),
                        w.uses.to_string(),
                        w.code.as_ref().map_or("-".into(), |c| esc(&c.kind)),
                        w.code.as_ref().map_or("-".into(), |c| esc(&c.keys)),
                        esc(&w.whole),
                        b(w.remembered).into(),
                        b(w.long).into(),
                    ],
                ),
            },
            "?reading" => match s.reading_of(int(1)) {
                None => q(out, &["-".into()]),
                Some(r) => {
                    let words: Vec<String> = r
                        .iter()
                        .map(|w| {
                            let spelt: Vec<&str> =
                                w.syllables.iter().map(|&y| crate::pinyin::syllables().spelling(y)).collect();
                            format!("{}:{}:{}", esc(&u16s(&w.text)), w.word, spelt.join(" "))
                        })
                        .collect();
                    q(out, &[words.join("\t")]);
                }
            },
            "?scope" => {
                let scope = s.block_scope(int(1)).map(|b| match b {
                    BlockScope::Everywhere => "EVERYWHERE",
                    BlockScope::UnderCode => "UNDER_CODE",
                });
                q(out, &[scope.unwrap_or("-").into()]);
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
            "?props" => {
                let props = [s.takes_every_character(), s.picks_by_digit(), s.rereads(), s.learning()];
                q(out, &props.map(|p| b(p).to_string()));
            }
            "?heldback" => s.held_back(&unesc(f[1])),
            other => panic!("no question {other}"),
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
