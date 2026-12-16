// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A pinyin session driven by a script, each step's [Snapshot] and answers written as lines (ime-eval's
//! `SessionDump` at the tag v0.7.3, whose doc gives the format): the Kotlin session's are held to these byte for byte.

use super::script::{action, esc, unesc};
use super::{Clock, Keys, PinyinParts, PinyinSession, Session, Snapshot, UserSide};
use crate::data::{PinyinData, WordIndex};
use crate::dump::keyboard;
use crate::lattice::{CoarseWords, LayerPrior};
use crate::learn::clock::LearnClock;
use crate::learn::habits::{Habits, LogHabits};
use crate::learn::log::{LearnLog, LogOptions};
use crate::learn::record::kinds;
use crate::learn::{LearnRecord, LearnTo, records};
use crate::phrase::{Chaizi, CommonWordBook, CommonWords, CustomPhrases, PartsLookup, PhraseBook, Spelling};
use crate::pinyin::{
    Fuzzy, GroupedShuangpinSegmenter, LatinSource, LatinWords, NineKeyLetters, PinyinSegmenter, ShuangpinScheme,
    ShuangpinSegmenter, T9Segmenter, syllables,
};
use crate::reading::{CandidateReadings, ReadingStyle};
use crate::rerank::reranker::{LIMIT, WEIGHT};
use crate::rerank::{GatedPicker, Reranker, SentenceModel, SentencePicker};
use crate::text::{Text, lossy, u16s};
use crate::user::UserModel;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

/// Runs [script] over [data], the lines into [out] (`SessionDump.run`), files named relative to the working
/// directory.
pub fn run<'d>(data: &'d PinyinData<'d>, script: &str, out: &mut String) {
    run_in(data, script, Path::new("."), out);
}

/// [run] with files named relative to [base].
pub fn run_in<'d>(data: &'d PinyinData<'d>, script: &str, base: &Path, out: &mut String) {
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let latin = OnceCell::new();
    // every model the script names, read before the sessions that borrow them
    let files = model_files(script, base);
    let models: HashMap<&str, SentenceModel> = files
        .iter()
        .map(|(name, bytes)| (name.as_str(), SentenceModel::load(bytes, false).expect("a sentence model")))
        .collect();
    let readings = CandidateReadings::new(data, &index, &data.tones, Box::new(str::to_string));
    let mut runner = Runner::new(data, &index, &latin);
    runner.models = Some(&models);
    runner.readings = Some(&readings);
    for line in script.lines() {
        runner.line(line, out);
    }
}

// the `@rerank` lines' files by name, each read once
fn model_files(script: &str, base: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    for line in script.lines().filter(|l| l.starts_with("@rerank\t")) {
        for name in line.split('\t').skip(1).filter(|n| *n != "-") {
            if !out.iter().any(|(n, _)| n == name) {
                let bytes = std::fs::read(base.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
                out.push((name.to_string(), bytes));
            }
        }
    }
    out
}

/// `SessionDump.Config`: what the next `@new` session is made with.
struct Config {
    keys: Option<String>,
    shuangpin: Option<String>,
    fuzzy: Vec<Fuzzy>,
    flags: HashMap<&'static str, bool>,
    page: usize,
    coarse: Vec<String>,
    added: Vec<Text>,
    phrases: String,
    common: String,
    chaizi: String,
    emoji: HashMap<String, Vec<String>>,
    // Rust's alone: no golden names it
    symbols: HashMap<String, Vec<String>>,
    prior: Option<String>,
    rerank: Vec<String>,
    readings: Option<ReadingStyle>,
}

const ON: [&str; 7] = ["typos", "abbreviations", "prediction", "builtins", "long", "block", "user"];
const OFF: [&str; 6] = ["neighbours", "latin", "tones", "spell", "keysshown", "spacepicks"];

impl Config {
    fn new() -> Self {
        let flags = ON.iter().map(|n| (*n, true)).chain(OFF.iter().map(|n| (*n, false))).collect();
        Config {
            keys: None,
            shuangpin: None,
            fuzzy: Vec::new(),
            flags,
            page: super::DEFAULT_PAGE_SIZE,
            coarse: Vec::new(),
            added: Vec::new(),
            phrases: String::new(),
            common: String::new(),
            chaizi: String::new(),
            emoji: HashMap::new(),
            symbols: HashMap::new(),
            prior: None,
            rerank: Vec::new(),
            readings: None,
        }
    }

    fn on(&self, name: &str) -> bool {
        self.flags[name]
    }

    fn set(&mut self, name: &str, args: &[&str]) {
        let arg = args.first().copied().unwrap_or("");
        let list = || -> Vec<String> {
            if arg == "-" || arg.is_empty() { Vec::new() } else { arg.split(',').map(str::to_string).collect() }
        };
        let text = || String::from_utf16_lossy(&unesc(arg));
        match name {
            "keys" => self.keys = (arg != "-").then(|| arg.to_string()),
            "shuangpin" => self.shuangpin = (arg != "-").then(|| arg.to_string()),
            "fuzzy" => self.fuzzy = list().iter().map(|f| Fuzzy::of_name(f).expect("a fuzzy pair")).collect(),
            "page" => self.page = arg.parse().expect("a page size"),
            "prior" => self.prior = (arg != "-").then(|| arg.to_string()),
            "rerank" => {
                self.rerank = if arg == "-" { Vec::new() } else { args.iter().map(|a| a.to_string()).collect() }
            }
            "readings" => {
                self.readings = match arg {
                    "-" => None,
                    "off" => Some(ReadingStyle::Off),
                    "pinyin" => Some(ReadingStyle::Pinyin),
                    "zhuyin" => Some(ReadingStyle::Zhuyin),
                    other => panic!("no reading style {other}"),
                }
            }
            "coarse" => self.coarse = list(),
            "added" => {
                // a set in list order, as Kotlin's
                self.added.clear();
                for w in list() {
                    let w = u16s(&w);
                    if !self.added.contains(&w) {
                        self.added.push(w);
                    }
                }
            }
            "phrases" => self.phrases = text(),
            "common" => self.common = text(),
            "chaizi" => self.chaizi = text(),
            "emoji" | "symbols" => {
                let map = if arg == "-" {
                    HashMap::new()
                } else {
                    arg.split(';')
                        .map(|p| {
                            let (w, es) = p.split_once('=').unwrap_or((p, p));
                            (w.to_string(), es.split(',').map(|e| String::from_utf16_lossy(&unesc(e))).collect())
                        })
                        .collect()
                };
                if name == "emoji" { self.emoji = map } else { self.symbols = map }
            }
            _ => {
                let key =
                    ON.iter().chain(OFF.iter()).find(|n| **n == name).unwrap_or_else(|| panic!("no setting @{name}"));
                self.flags.insert(key, arg == "on");
            }
        }
    }
}

/// `SessionDump.Clock`: the learning clock the script sets.
struct LearnAt(AtomicI64);

impl LearnClock for LearnAt {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }

    fn offset(&self, _at: i64) -> i32 {
        8 * 3_600_000
    }
}

/// `Chaizi.of` as a lookup, each character hinted by the letters typed (the dump's own).
struct ChaiziParts(Chaizi);

impl PartsLookup for ChaiziParts {
    fn of(&self, letters: &str) -> Vec<(String, String)> {
        self.0.of(letters).into_iter().map(|c| (c, letters.to_string())).collect()
    }
}

// the decode dump's made-up rule, as the zhuyin keyboards' readings would answer
fn tone_allows(code_point: u32, syllable: i32, tone: i32) -> bool {
    (code_point as i64 + syllable as i64 + tone as i64) % 3 != 0
}

const IMPORT_DAY: i32 = 20_428;

fn b(v: bool) -> &'static str {
    if v { "1" } else { "0" }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `SessionDump.Runner`.
struct Runner<'d> {
    data: &'d PinyinData<'d>,
    index: &'d WordIndex<'d, 'd>,
    latin: &'d OnceCell<LatinWords<'d, 'd>>,
    config: Config,
    learn_at: Arc<LearnAt>,
    log: Arc<Mutex<LearnLog>>,
    habits: Arc<LogHabits>,
    clock: Rc<Clock>,
    // the user's model while no session holds it
    user: Option<UserSide<'d>>,
    session: Option<PinyinSession<'d>>,
    models: Option<&'d HashMap<&'d str, SentenceModel<'d>>>,
    readings: Option<&'d CandidateReadings<'d>>,
    // candidates' texts and readings kept for an import
    marked: Vec<(Text, Text)>,
}

impl<'d> Runner<'d> {
    fn new(data: &'d PinyinData<'d>, index: &'d WordIndex<'d, 'd>, latin: &'d OnceCell<LatinWords<'d, 'd>>) -> Self {
        let learn_at = Arc::new(LearnAt(AtomicI64::new(1_765_000_000_000)));
        let log = Arc::new(Mutex::new(LearnLog::new(None, learn_at.clone(), LogOptions::default())));
        crate::learn::habits::lock(&log).open();
        let habits = Arc::new(LogHabits::new(log.clone(), Arc::new(|_| {})));
        let model = UserModel::new(&data.dictionary, &data.vocabulary, Some(index), None, false);
        Runner {
            data,
            index,
            latin,
            config: Config::new(),
            learn_at,
            log: log.clone(),
            habits,
            clock: Clock::shared(),
            user: Some(UserSide::learning(model, log)),
            session: None,
            models: None,
            readings: None,
            marked: Vec::new(),
        }
    }

    fn session(&mut self) -> &mut PinyinSession<'d> {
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
                "mark" => self.mark(arg.parse().expect("an index")),
                "import" => self.import(arg.parse().expect("a batch")),
                "unimport" => {
                    let batch = arg.parse().expect("a batch");
                    crate::learn::habits::lock(&self.log).imports(vec![LearnRecord::ImportUndo { batch }]);
                }
                _ => self.config.set(name, &f[1..]),
            }
        } else if f[0].starts_with('?') {
            out.push_str(raw);
            out.push('\n');
            self.ask(&f, out);
        } else {
            out.push('>');
            out.push_str(raw);
            out.push('\n');
            let a = action(&f);
            let s = self.session().apply(&a);
            self.write(s, out);
        }
        if let Some(u) = self.user.as_mut() {
            u.sync();
        }
    }

    /// `mark`: a candidate's words as one, at their syllables (spelt, a space apart).
    fn mark(&mut self, index: i32) {
        let Some(words) = self.session().reading_of(index) else { return };
        let text: String = words.iter().map(|w| w.text.as_str()).collect();
        let spelt: Vec<&str> =
            words.iter().flat_map(|w| w.syllables.iter().map(|&y| syllables().spelling(y))).collect();
        self.marked.push((u16s(&text), u16s(&spelt.join(" "))));
    }

    /// `import`: the marked words written as an import batch.
    fn import(&mut self, batch: i32) {
        if self.marked.is_empty() {
            return;
        }
        let count = self.marked.len() as i32;
        let mut records =
            vec![LearnRecord::ImportBatch { id: batch, file: u16s("dump"), local_day: IMPORT_DAY, count }];
        for (order, (text, reading)) in std::mem::take(&mut self.marked).into_iter().enumerate() {
            records.push(LearnRecord::Imported { batch, order: order as i32, text, reading });
        }
        crate::learn::habits::lock(&self.log).imports(records);
    }

    fn make(&mut self) {
        if let Some(mut old) = self.session.take()
            && old.user.is_some()
        {
            self.user = old.user.take();
        }
        let parts = self.parts();
        let user = if self.config.on("user") { self.user.take() } else { None };
        self.session = Some(PinyinSession::new(parts, user));
    }

    fn segmenter(&self, keys: Option<&NineKeyLetters>) -> Keys<'d> {
        let c = &self.config;
        let latin: Vec<&'d dyn LatinSource> = if c.on("latin") {
            let data = self.data;
            vec![self.latin.get_or_init(|| LatinWords::of(&data.dictionary)) as &dyn LatinSource]
        } else {
            Vec::new()
        };
        let scheme = c.shuangpin.as_deref().map(|n| ShuangpinScheme::named(n).expect("a 双拼 scheme"));
        let (abbreviations, neighbours, typos) = (c.on("abbreviations"), c.on("neighbours"), c.on("typos"));
        match (scheme, keys) {
            (None, Some(k)) => {
                Keys::Keyed(Box::new(T9Segmenter::new(&c.fuzzy, abbreviations, k, neighbours).with_latin(latin)))
            }
            (None, None) => Keys::Plain(Box::new(PinyinSegmenter::with(&c.fuzzy, typos, neighbours).with_latin(latin))),
            (Some(s), Some(k)) => Keys::Keyed(Box::new(
                GroupedShuangpinSegmenter::new(s, k, &c.fuzzy, abbreviations)
                    .with_neighbours(neighbours)
                    .with_latin(latin),
            )),
            (Some(s), None) => Keys::Plain(Box::new(
                ShuangpinSegmenter::new(s, &c.fuzzy, typos, abbreviations)
                    .with_neighbours(neighbours)
                    .with_latin(latin),
            )),
        }
    }

    fn parts(&self) -> PinyinParts<'d> {
        let c = &self.config;
        let keys = c.keys.as_deref().map(keyboard);
        let mut p = PinyinParts::new(self.data, self.index, self.segmenter(keys.as_ref()));
        let kind = match c.keys.as_deref() {
            Some("zhuyin") => u16s(kinds::ZHUYIN_NINE),
            Some("dachen") => u16s(kinds::ZHUYIN_DACHEN),
            _ => match &c.shuangpin {
                Some(s) => kinds::shuangpin(&u16s(s)),
                None => u16s(kinds::FULL),
            },
        };
        if let Some(s) = &c.shuangpin {
            p.spelling = Spelling::Scheme(s.clone());
        }
        if c.on("tones") && keys.is_some() && c.shuangpin.is_none() {
            p.tone_allows = Some(Box::new(tone_allows));
        }
        p.spell = c.on("spell");
        p.keys_shown = c.on("keysshown");
        p.page_size = c.page;
        p.prediction = c.on("prediction");
        p.space_picks_prediction = c.on("spacepicks");
        p.clock = self.clock.clone();
        p.phrase_book = PhraseBook::new(CustomPhrases::parse(&c.phrases), CustomPhrases::empty(), Box::new(|_| Ok(())));
        p.built_in_phrases = c.on("builtins");
        p.long_phrases = c.on("long");
        let common = CommonWords::parse(&c.common, &|_| HashMap::new()).words;
        p.common_words = CommonWordBook::new(common, Box::new(|_| Ok(())));
        let emoji = c.emoji.clone();
        p.emoji = Box::new(move |w: &str| emoji.get(w).cloned().unwrap_or_default());
        let symbols = c.symbols.clone();
        p.symbols = Box::new(move |w: &str| symbols.get(w).cloned().unwrap_or_default());
        p.chaizi = Box::new(ChaiziParts(Chaizi::read(&c.chaizi)));
        if c.on("block") {
            p.block = Some(Box::new(|m: &mut UserModel<'d>, e| {
                m.block(e);
            }));
        }
        let added = c.added.clone();
        p.added_words = Box::new(move || added.clone());
        let index = self.index;
        p.coarse = CoarseWords::of(&c.coarse, |w| index.find(&u16s(w)));
        let habits: Arc<dyn Habits> = self.habits.clone();
        p.learn_to = LearnTo { habits, kind, ..LearnTo::default() };
        if let Some(spec) = &c.prior {
            let prior = LayerPrior::parse(&self.data.layers, spec, &[], None).expect("a prior");
            p.prior = Some((0..prior.count()).map(|i| prior.get(i)).collect());
        }
        p.reranker = self.picker(p.segmenter.keyed().is_some());
        p
    }

    /// `picker`: the small model alone, or the gate before the large one, each session its own.
    fn picker(&self, nine_keys: bool) -> Option<Box<dyn SentencePicker + 'd>> {
        let names = &self.config.rerank;
        let models = self.models.expect("the models");
        let model = |n: &String| &models[n.as_str()];
        let small = Reranker::new(model(names.first()?), WEIGHT, LIMIT);
        Some(match names.get(1) {
            None => Box::new(small),
            Some(large) => {
                Box::new(GatedPicker::of(small, Some(Reranker::new(model(large), WEIGHT, LIMIT)), nine_keys))
            }
        })
    }

    /// [s] annotated (`annotated`), then written.
    fn write(&mut self, s: Snapshot, out: &mut String) {
        let s = self.annotated(s);
        write(&s, out);
    }

    /// `annotated`: 候选词注音's readings and the hints drawn above, as Engines has them for pinyin.
    fn annotated(&mut self, s: Snapshot) -> Snapshot {
        let Some(style) = self.config.readings else { return s };
        let off = style == ReadingStyle::Off;
        if off && s.hints.iter().all(|h| h.is_empty()) || s.candidates.is_empty() {
            return s;
        }
        let both: Vec<(Vec<String>, Text)> = (0..s.candidates.len())
            .map(|i| {
                let hint = s.hints.get(i).cloned().unwrap_or_default();
                self.reading_and_hint(s.first + i as i32, &s.candidates[i], hint, style)
            })
            .collect();
        let hints: Vec<Text> = (0..s.hints.len()).map(|i| both[i].1.clone()).collect();
        let readings = both.into_iter().map(|(r, _)| r.iter().map(|t| u16s(t)).collect()).collect();
        let hints = if !off && hints.iter().all(|h| h.is_empty()) { Vec::new() } else { hints };
        Snapshot { readings, hints, ..s }
    }

    fn reading_and_hint(&mut self, index: i32, text: &[u16], hint: Text, style: ReadingStyle) -> (Vec<String>, Text) {
        let readings = self.readings.expect("the readings");
        let (text, hint_s) = (lossy(text), lossy(&hint));
        // a several-readings hint is drawn as it reads after what was put before it (CandidateReadings.SEPARATOR)
        let before = if hint_s.contains('/') { self.session().looked_up(index).map(|t| lossy(&t)) } else { None };
        let off = style == ReadingStyle::Off;
        let above_style = if off { ReadingStyle::Pinyin } else { style };
        let above = if hint.is_empty() {
            Vec::new()
        } else {
            readings.of_hint(&text, &hint_s, above_style, before.as_deref().unwrap_or(""))
        };
        if !above.is_empty() {
            return (above, Text::new());
        }
        if off {
            return (Vec::new(), hint);
        }
        let words = self.session().reading_of(index);
        (readings.of(&text, style, words.as_deref()), hint)
    }

    fn ask(&mut self, f: &[&str], out: &mut String) {
        let int = |k: usize| -> i32 { f[k].parse().expect("a number") };
        // Rust's alone, no golden asks it: the next record's number, to see a pick learn nothing
        if f[0] == "?learned" {
            let seq = crate::learn::habits::lock(&self.log).state().next_seq;
            return q(out, &[seq.to_string()]);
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
                    super::BlockScope::Everywhere => "EVERYWHERE",
                    super::BlockScope::UnderCode => "UNDER_CODE",
                });
                q(out, &[scope.unwrap_or("-").into()]);
            }
            "?last" => {
                let last = s.last_commit().map(|c| hex(&records::encode(&LearnRecord::Commit(c))));
                q(out, &[last.unwrap_or_else(|| "-".into())]);
            }
            "?reread" => match s.reread() {
                None => q(out, &["-".into()]),
                Some(snapshot) => self.write(snapshot, out),
            },
            "?handback" => {
                let h = s.hand_back();
                let record = h.record.map(|c| hex(&records::encode(&LearnRecord::Commit(c))));
                q(out, &[esc(&h.picked), esc(&h.keys), record.unwrap_or_else(|| "-".into())]);
            }
            "?follow" => {
                let snapshot = s.follow(&unesc(f[1]));
                self.write(snapshot, out)
            }
            "?typeall" => {
                let snapshot = s.type_all(&unesc(f[1]));
                self.write(snapshot, out)
            }
            "?passedon" => s.passed_on(),
            "?reads" => q(out, &[b(s.reads(unesc(f[1])[0])).into()]),
            "?ends" => q(out, &[b(s.ends_input(unesc(f[1])[0])).into()]),
            "?typed" => s.typed(&unesc(f.get(1).copied().unwrap_or(""))),
            "?props" => {
                let props = [s.takes_every_character(), s.picks_by_digit(), s.rereads(), s.learning()];
                q(out, &props.map(|p| b(p).to_string()));
            }
            other => panic!("no question {other}"),
        }
    }
}

fn q(out: &mut String, fields: &[String]) {
    out.push('Q');
    for f in fields {
        out.push('\t');
        out.push_str(f);
    }
    out.push('\n');
}

fn list(out: &mut String, tag: &str, items: &[Text]) {
    if items.is_empty() {
        return;
    }
    out.push_str(tag);
    for i in items {
        out.push('\t');
        out.push_str(&esc(i));
    }
    out.push('\n');
}

/// `SessionDump.write`: a snapshot's every field.
pub fn write(s: &Snapshot, out: &mut String) {
    let fields = [
        esc(&s.commit),
        esc(&s.preedit),
        s.page.to_string(),
        b(s.has_previous_page).into(),
        b(s.has_next_page).into(),
        b(s.handled).into(),
        b(s.predicting).into(),
        s.total.to_string(),
        s.first.to_string(),
        b(s.actionable).into(),
        esc(&s.labels),
        s.syllables_id.to_string(),
        s.delete_before.to_string(),
        s.cursor.to_string(),
        b(s.looking_up).into(),
        b(s.picked).into(),
        s.space_picks.to_string(),
        b(s.space_marks).into(),
        s.space_picks_in.to_string(),
    ];
    out.push('=');
    out.push('\t');
    out.push_str(&fields.join("\t"));
    out.push('\n');
    list(out, "c", &s.candidates);
    list(out, "h", &s.hints);
    list(out, "y", &s.syllables);
    list(out, "ys", &s.syllables_said);
    for r in &s.readings {
        out.push('r');
        for t in r {
            out.push('\t');
            out.push_str(&esc(t));
        }
        out.push('\n');
    }
    if let Some(o) = &s.word_offer {
        out.push_str(&format!("wo\t{}", o.id));
        for w in &o.words {
            out.push_str(&format!("\t{}\t{}", esc(&w.text), esc(&w.code)));
        }
        out.push('\n');
    }
    // the preedit's places read other than as typed, as `from-to`
    if !s.preedit_marks.is_empty() {
        out.push_str("pm");
        for (a, b) in &s.preedit_marks {
            out.push_str(&format!("\t{a}-{b}"));
        }
        out.push('\n');
    }
    if let Some(r) = &s.remembered {
        out.push_str(&format!("rm\t{}\t{}\n", esc(&r.text), esc(&r.code)));
    }
}
