// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The engine driven through its doors by a script, each answer written as lines (ime-eval's `EngineDump` at the tag
//! v0.7.3, whose doc gives the format): the golden files are held to these byte for byte.

use super::assets::{Blobs, EngineAssets, Lazy};
use super::dump_more::{More, Remake};
use super::engines::{EngineHost, Engines};
use super::factory::NoSeams;
use super::keyboard;
use super::latin_sync::UserLatin;
use super::settings::EngineSettings;
use super::upkeep::Start;
use super::{UserWord, UserWordKind};
use crate::data::{CharInfo, CodeTable, PinyinData, WordIndex};
use crate::english::EnglishData;
use crate::glide::ROW_HEIGHT;
use crate::learn::clock::LearnClock;
use crate::learn::control::learning_control::Span;
use crate::learn::control::learning_op::{
    BlockScope, CandidateAct, LearningOp, LearningResult, Listed, ListedItem, MenuItem, OnCandidate, Why, WordKind,
};
use crate::pinyin::{Corrections, Fuzzy, LatinWords, NineKeyLetters};
use crate::platform::{LogFile, StdFile, StdFiles, UserFiles};
use crate::reading::ReadingStyle;
use crate::rerank::SentenceModel;
use crate::session::dump::write;
use crate::session::script::{action, esc, unesc};
use crate::session::{Action, Clock, Context};
use crate::stroke::Strokes;
use crate::stroke::dump::char_score;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, AtomicI64, Ordering};

/// Runs [script] on an engine over [data] and [blobs], the lines into [out] (`EngineDump.run`).
pub fn run<'d>(data: &'d PinyinData<'d>, blobs: &'d dyn Blobs, script: &str, out: &mut String) {
    run_each(data, blobs, std::iter::once(script.to_string()), |_, lines| out.push_str(&lines));
}

/// [run] over each of [scripts] in turn, each on an engine of its own, the data read once; each one's lines to [done]
/// with its place among them.
pub fn run_each<'d>(
    data: &'d PinyinData<'d>,
    blobs: &'d dyn Blobs,
    scripts: impl IntoIterator<Item = String>,
    mut done: impl FnMut(usize, String),
) {
    let scripts: Vec<String> = scripts.into_iter().collect();
    let merged = DumpMerged { blobs, read: Default::default() };
    read(data, blobs, |d| {
        for (n, script) in scripts.into_iter().enumerate() {
            let mut out = String::new();
            // a panic ends this script's lines, marked, and the next script runs
            let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let user_latin = UserLatin::default();
                let assets = d.assets(&user_latin, Some(&merged as &dyn super::assets::MergedFiles));
                let learn_at = Arc::new(LearnAt(AtomicI64::new(1_765_000_000_000), AtomicI32::new(8 * 3_600_000)));
                let clock = Clock::shared();
                let engines = Engines::new(
                    assets.clone(),
                    None,
                    None,
                    learn_at.clone(),
                    clock.clone(),
                    Arc::new(|_| {}),
                    Box::new(NoSeams),
                );
                let mut r = Runner {
                    engines,
                    settings: dump_settings(),
                    learn_at,
                    clock,
                    last_undo: 0,
                    simplifier: None,
                    assets,
                    more: More::default(),
                };
                r.at(1_765_000_000_000);
                for line in script.lines() {
                    r.line(line, &mut out);
                }
                r.more.clean();
            }));
            if ran.is_err() {
                out.push_str("#panic\n");
            }
            done(n, out);
        }
    })
}

/// [f] on an engine as the dumps make one over [data] and [blobs], learning in memory, with the dumps' settings.
pub fn with_engines<R>(data: &PinyinData<'_>, blobs: &dyn Blobs, f: impl FnOnce(&mut Engines<'_>) -> R) -> R {
    with_engines_over(data, blobs, None, f)
}

/// [with_engines] with [merged] mapping the additions' merged dictionaries.
pub fn with_engines_over<R>(
    data: &PinyinData<'_>,
    blobs: &dyn Blobs,
    merged: Option<&dyn super::assets::MergedFiles>,
    f: impl FnOnce(&mut Engines<'_>) -> R,
) -> R {
    let learn_at = Arc::new(LearnAt(AtomicI64::new(1_765_000_000_000), AtomicI32::new(8 * 3_600_000)));
    with_engines_timed(data, blobs, merged, learn_at, Clock::shared(), f)
}

/// [with_engines_over] on the caller's clocks, which it moves as a host does (the host dump's virtual time).
pub fn with_engines_timed<R>(
    data: &PinyinData<'_>,
    blobs: &dyn Blobs,
    merged: Option<&dyn super::assets::MergedFiles>,
    learn_clock: Arc<dyn LearnClock>,
    clock: Rc<Clock>,
    f: impl FnOnce(&mut Engines<'_>) -> R,
) -> R {
    with_engines_on(data, blobs, merged, None, learn_clock, clock, f)
}

/// [with_engines] learning in [files], as an app's engine does.
#[cfg(test)]
pub(crate) fn with_engines_in<R>(
    data: &PinyinData<'_>,
    blobs: &dyn Blobs,
    files: Arc<dyn UserFiles>,
    f: impl FnOnce(&mut Engines<'_>) -> R,
) -> R {
    let learn_at = Arc::new(LearnAt(AtomicI64::new(1_765_000_000_000), AtomicI32::new(8 * 3_600_000)));
    with_engines_on(data, blobs, None, Some(files), learn_at, Clock::shared(), f)
}

// [with_engines_timed] learning in [files], None in memory
fn with_engines_on<R>(
    data: &PinyinData<'_>,
    blobs: &dyn Blobs,
    merged: Option<&dyn super::assets::MergedFiles>,
    files: Option<Arc<dyn UserFiles>>,
    learn_clock: Arc<dyn LearnClock>,
    clock: Rc<Clock>,
    f: impl FnOnce(&mut Engines<'_>) -> R,
) -> R {
    read(data, blobs, |d| {
        let user_latin = UserLatin::default();
        let mut engines = Engines::new(
            d.assets(&user_latin, merged),
            files,
            None,
            learn_clock,
            clock,
            Arc::new(|_| {}),
            Box::new(NoSeams),
        );
        engines.set_settings(dump_settings());
        f(&mut engines)
    })
}

/// `@dictionary`'s file: a path, or relative, one of the files.
pub(super) fn merged_bytes(path: &str, blobs: &dyn Blobs) -> Option<super::assets::Bytes> {
    if std::path::Path::new(path).is_absolute() {
        std::fs::read(path).ok().map(Into::into)
    } else {
        blobs.load(path).ok()
    }
}

/// The merged dictionaries `@dictionary` lines name, read when an engine asks, as Kotlin's dump reads them: a file
/// changed under the same path is read anew, as the app makes its merged file again under the same name.
struct DumpMerged<'b> {
    blobs: &'b dyn Blobs,
    read: super::assets::Mappings<String>,
}

impl super::assets::MergedFiles for DumpMerged<'_> {
    fn map(&self, path: &str) -> std::io::Result<&super::assets::Bytes> {
        let now = merged_bytes(path, self.blobs)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, path.to_string()))?;
        self.read.get_or_add(|p, b| p == path && b[..] == now[..], || Ok((path.to_string(), now.clone())))
    }
}

/// What the dumps' engines are made over, read once.
struct Read<'d> {
    data: &'d PinyinData<'d>,
    blobs: &'d dyn Blobs,
    index: &'d WordIndex<'d, 'd>,
    latin: &'d LatinWords<'d, 'd>,
    words: &'d crate::session::predictions::ModelWords<'d>,
    english: Option<&'d EnglishData<'d>>,
    strokes: Option<&'d Strokes<'d>>,
    char_info: Option<&'d CharInfo<'d>>,
    small: Option<&'d SentenceModel<'d>>,
    large: Option<&'d SentenceModel<'d>>,
}

impl<'d> Read<'d> {
    fn assets(
        &self,
        user_latin: &'d UserLatin,
        merged: Option<&'d dyn super::assets::MergedFiles>,
    ) -> Rc<EngineAssets<'d>> {
        let shelf = super::shelf::Shelf::new(self.data, self.index, self.blobs, self.strokes, self.words);
        let assets = EngineAssets::new(self.data, self.index, self.latin, self.blobs, Box::new(|_| {}))
            .with_english(Lazy::of(self.english))
            .with_strokes(self.strokes)
            .with_char_info(Lazy::of(self.char_info))
            .with_models(Lazy::of(self.small), Lazy::of(self.large))
            .with_user_latin(user_latin)
            .with_shelf(Some(shelf))
            .with_merged_files(merged);
        Rc::new(assets)
    }
}

fn read<R>(data: &PinyinData<'_>, blobs: &dyn Blobs, f: impl FnOnce(&Read<'_>) -> R) -> R {
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let latin = LatinWords::of(&data.dictionary);
    let words = super::shelf::Shelf::words_of(data, &index);
    // English's data when the files hold it, as the Kotlin assets read it
    let english_buf = blobs.load(super::assets::files::ENGLISH_DATA).ok();
    let english = english_buf.as_deref().and_then(|b| EnglishData::open(b, false).ok());
    let stroke_buf = blobs.load(super::assets::files::STROKE_DATA).ok();
    let strokes = stroke_buf
        .as_deref()
        .and_then(|b| CodeTable::open(b, false).ok())
        .and_then(|t| Strokes::new(t, char_score(data, &index)).ok());
    let info_buf = blobs.load(super::assets::files::CHAR_INFO_DATA).ok();
    let char_info = info_buf.as_deref().and_then(|b| CharInfo::open(b, false).ok());
    // the sentence models where the files hold them, as the Kotlin assets read them
    let small_buf = blobs.load(super::assets::files::SENTENCE_MODEL).ok();
    let large_buf = blobs.load(super::assets::files::LARGE_MODEL).ok();
    let small = small_buf.as_deref().and_then(|b| SentenceModel::load(b, false).ok());
    let large = large_buf.as_deref().and_then(|b| SentenceModel::load(b, false).ok());
    f(&Read {
        data,
        blobs,
        index: &index,
        latin: &latin,
        words: &words,
        english: english.as_ref(),
        strokes: strokes.as_ref(),
        char_info: char_info.as_ref(),
        small: small.as_ref(),
        large: large.as_ref(),
    })
}

// OpenCC's tables as the files lay them out (the app's assets' `learn/`)
const TRADITIONAL: &str = "learn/TSCharacters.txt";
const SIMPLIFIED: &str = "learn/STCharacters.txt";

/// The dumps' optional files: under a directory laid out as the text pack, or none (pinyin's data the caller maps).
pub struct DumpBlobs(pub Option<std::path::PathBuf>);

impl Blobs for DumpBlobs {
    fn load(&self, name: &str) -> std::io::Result<super::assets::Bytes> {
        match &self.0 {
            Some(dir) => std::fs::read(dir.join(name)).map(Into::into),
            None => Err(std::io::Error::new(std::io::ErrorKind::NotFound, name.to_string())),
        }
    }
}

/// The settings a dump starts from: the default, with no sentence model (none is ported to run here).
pub fn dump_settings() -> EngineSettings {
    EngineSettings { model_level: super::settings::ModelLevel::Low, ..EngineSettings::default() }
}

/// `EngineDump.Clock`'s learning half: the time and the zone's offset.
struct LearnAt(AtomicI64, AtomicI32);

impl LearnClock for LearnAt {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }

    fn offset(&self, _at: i64) -> i32 {
        self.1.load(Ordering::SeqCst)
    }
}

struct Runner<'d> {
    engines: Engines<'d>,
    assets: Rc<EngineAssets<'d>>,
    more: More,
    settings: EngineSettings,
    learn_at: Arc<LearnAt>,
    clock: Rc<Clock>,
    // the last undo a Done answered, for `!undo`
    last_undo: i64,
    // `@simplifier opencc`: OpenCC's two tables, for the engines remade next
    simplifier: Option<(super::assets::Bytes, super::assets::Bytes)>,
}

fn b(v: bool) -> &'static str {
    if v { "1" } else { "0" }
}

fn on(arg: &str) -> bool {
    arg == "on" || arg == "1"
}

fn q(out: &mut String, fields: &[String]) {
    out.push('Q');
    for f in fields {
        out.push('\t');
        out.push_str(f);
    }
    out.push('\n');
}

impl Runner<'_> {
    // the learning clock, and the phrases' wall time read off it as Kotlin's `LearnClock.calendar` does
    fn at(&mut self, ms: i64) {
        self.learn_at.0.store(ms, Ordering::SeqCst);
        self.clock.now.set(crate::learn::clock::wall_time(ms + i64::from(self.learn_at.offset(ms))));
    }

    fn line(&mut self, raw: &str, out: &mut String) {
        if raw.trim().is_empty() {
            return;
        }
        let f: Vec<&str> = raw.split('\t').collect();
        out.push_str(raw);
        out.push('\n');
        match f[0].chars().next() {
            Some('@') => self.set(&f, out),
            Some('?') => self.ask(&f, out),
            Some('!') => self.op(&f, out),
            Some('g') => self.glide(&f, out),
            Some('i') => self.ink(&f, out),
            _ => self.event(&f, out),
        }
    }

    // `e im event arg learning [action...]`
    fn event(&mut self, f: &[&str], out: &mut String) {
        assert_eq!(f[0], "e", "no line {}", f[0]);
        let int = |k: usize| -> i32 { f[k].parse().expect("a number") };
        let payload = (f.len() > 5).then(|| action(&f[5..]));
        let s = self.engines.event(f[1], int(2), int(3), f[4] == "1", payload.as_ref());
        self.more.committed(&s.commit);
        write(&s, out);
    }

    // `g im path keys shift caps`: read as the host asks before its key, answered `Q readings`, then sent with it
    fn glide(&mut self, f: &[&str], out: &mut String) {
        let keys = match f[3] {
            "@" => Some(crate::glide::dump::qwerty()),
            "#" => Some(nine_keys()),
            _ => None,
        };
        let a = ["glide", f[2], if keys.is_some() { "a:0,0" } else { f[3] }, f[4], f[5]];
        let Action::Glide { glide: Some(mut g), .. } = action(&a) else { panic!("a glide") };
        if let Some(k) = keys {
            g.keys = k;
        }
        let Some(read) = self.engines.glide(f[1], &g) else {
            q(out, &["none".into()]);
            return;
        };
        let readings = match &read {
            Action::Glide { readings: Some(r), .. } => r
                .iter()
                .map(|r| format!("{}|{}|{}|{}", esc(&r.keys), esc(&r.word), r.score.to_bits() as i32, esc(&r.pinyin)))
                .collect::<Vec<_>>()
                .join(";"),
            _ => "-".into(),
        };
        q(out, &[readings]);
        let s = self.engines.event(f[1], keyboard::event::CHAR, keyboard::GLIDE, true, Some(&read));
        write(&s, out);
    }

    // `i im shown piece [text score]...`: told the engine, and sent with its key if shown
    fn ink(&mut self, f: &[&str], out: &mut String) {
        let mut a = vec!["ink"];
        a.extend_from_slice(&f[3..]);
        let ink = action(&a);
        let shown = on(f[2]);
        self.engines.ink(&ink, shown, f[1]);
        if shown {
            let s = self.engines.event(f[1], keyboard::event::CHAR, keyboard::INK, true, Some(&ink));
            write(&s, out);
            self.engines.ink_sent(&ink, f[1]);
        }
    }

    fn set(&mut self, f: &[&str], out: &mut String) {
        let arg = f.get(1).copied().unwrap_or("");
        match &f[0][1..] {
            "settings" => self.engines.set_settings(self.settings.clone()),
            "uptime" => self.clock.uptime.set(arg.parse().expect("milliseconds")),
            "at" => self.at(arg.parse().expect("milliseconds")),
            "zone" => {
                self.learn_at.1.store(arg.parse().expect("milliseconds"), Ordering::SeqCst);
                self.at(self.learn_at.0.load(Ordering::SeqCst));
            }
            "habits" => self.engines.set_use_habits(on(arg)),
            "context" => {
                let offers = self.engines.context(f[1], &context(f), on(f[2]));
                q(out, &[b(offers).into()]);
            }
            "addword" => q(out, &[b(self.engines.add_word(f[1], f[2])).into()]),
            "blockword" => q(out, &[b(self.engines.block_word(f[1], f[2])).into()]),
            "make" => drop(self.engines.make(arg)),
            "simplifier" => {
                let load = |n: &str| self.assets.blobs().load(n).expect("OpenCC's table");
                self.simplifier = (arg == "opencc").then(|| (load(TRADITIONAL), load(SIMPLIFIED)));
            }
            "model" => self.settings.model_level = super::dump_more::model(arg),
            name => match self.more.set(&mut self.engines, name, f, out) {
                Some(Some(remake)) => self.remake(remake),
                Some(None) => {}
                None => set_setting(&mut self.settings, name, arg),
            },
        }
    }

    // `remake`: the engine over a user directory, an install file and 生僻字屏蔽's choice; settings handed over
    fn remake(&mut self, r: Remake) {
        self.engines.close();
        let files = r.user_dir.map(|d| {
            std::fs::create_dir_all(&d).expect("the user directory");
            Arc::new(StdFiles::new(d)) as Arc<dyn UserFiles>
        });
        let install = r.install.map(|f| Arc::new(StdFile::new(f)) as Arc<dyn LogFile>);
        let additions = r.additions;
        let (learn_at, clock) = (self.learn_at.clone(), self.clock.clone());
        let simplifier = self
            .simplifier
            .clone()
            .map(|(t, s)| Box::new(move || crate::learn::Simplifier::read(&t, &s)) as super::factory::MakeSimplifier);
        let start = Start { install_file: install, app_version: "0.7.0".into(), simplifier, ..Start::default() };
        let seams = Box::new(NoSeams);
        self.engines =
            Engines::unstarted(self.assets.clone(), files, Some(additions), learn_at, clock, Arc::new(|_| {}), seams)
                .started(start);
        self.engines.set_settings(self.settings.clone());
    }

    fn ask(&mut self, f: &[&str], out: &mut String) {
        let int = |k: usize| -> i32 { f[k].parse().expect("a number") };
        match f[0] {
            "?cand" => {
                for c in self.engines.candidates(f[1], int(2), int(3)) {
                    let readings: Vec<String> = c.readings.iter().map(|r| esc(r)).collect();
                    q(out, &[esc(&c.text), esc(&c.hint), readings.join(",")]);
                }
            }
            "?offers" => {
                let names: Vec<&str> = self.engines.offers(f[1], int(2)).iter().map(|o| o.name()).collect();
                q(out, &[names.join(",")]);
            }
            "?words" => {
                let kind = word_kind(f[1]);
                for w in self.engines.user_words(kind) {
                    q(out, &word(&w));
                }
            }
            "?inkended" => q(out, &[self.engines.ink_ended().to_string()]),
            "?withheld" => {
                let w = self.engines.withheld(&unesc(f[1]));
                q(out, &[b(w).into()])
            }
            "?counts" => {
                let c = self.engines.user_word_counts();
                let n = |k| c.get(&k).copied().unwrap_or(0).to_string();
                q(out, &[n(UserWordKind::Added), n(UserWordKind::Learned), n(UserWordKind::Blocked)]);
            }
            _ => assert!(self.more.ask(&mut self.engines, f, out), "no question {}", f[0]),
        }
    }

    fn op(&mut self, f: &[&str], out: &mut String) {
        let im = |k: usize| -> Option<&str> { f.get(k).copied().filter(|i| *i != "-") };
        let more = self.more.op(&mut self.engines, f);
        let (target, op) = if let Some(op) = more {
            (None, op)
        } else {
            match f[0] {
                "!page" => (im(2), LearningOp::OnPage(self.candidate(act(f[1]), f[2], &f[3..]))),
                "!undo" => (im(1), LearningOp::Undo(self.last_undo)),
                "!habits" => (None, LearningOp::UseHabits(on(f[1]))),
                "!clearrecent" => (None, LearningOp::ClearRecent(span(f[1]))),
                "!clearlearned" => (None, LearningOp::ClearLearned(on(f[1]))),
                "!overview" => (None, LearningOp::Overview),
                "!saving" => (None, LearningOp::Saving),
                "!list" => (None, LearningOp::ListItems(listed(f[1]))),
                "!removeitems" => {
                    let what = listed(f[1]);
                    let items = match self.engines.learning(None, &LearningOp::ListItems(what)) {
                        LearningResult::Listed(items) => items,
                        _ => Vec::new(),
                    };
                    (None, LearningOp::RemoveItems(items))
                }
                "!voicealways" => (None, LearningOp::VoiceAlways { text: unesc(f[1]), on: on(f[2]) }),
                other => (im(1), LearningOp::OnCandidate(self.candidate(act(&other[1..]), f[1], &f[2..]))),
            }
        };
        let result = self.engines.learning(target, &op);
        if let LearningResult::Done(token) = result
            && token != 0
        {
            self.last_undo = token;
        }
        match &result {
            LearningResult::Backup(r) => self.more.backup(r, out),
            _ => answer(&result, out),
        }
    }

    // `index text`; `*`: the engine's own text at index, as the host would have shown it
    fn candidate(&mut self, act: CandidateAct, im: &str, f: &[&str]) -> OnCandidate {
        let index = f[0].parse().expect("an index");
        let text = match f.get(1).copied().unwrap_or("") {
            "*" => self.engines.candidates(im, index, 1).into_iter().next().map(|c| c.text).unwrap_or_default(),
            arg => unesc(arg),
        };
        OnCandidate::new(act, index, text)
    }
}

// `GlideLayout.nineKeys()`'s letters, as a glide's keys
fn nine_keys() -> Vec<(u16, (f32, f32))> {
    let letters = NineKeyLetters::standard();
    let mut keys = Vec::new();
    for d in b'2'..=b'9' {
        let k = i32::from(d - b'1');
        for &c in letters.letters(u16::from(d)) {
            keys.push((c, ((k % 3) as f32 + 0.5, ROW_HEIGHT * ((k / 3) as f32 + 0.5))));
        }
    }
    keys
}

fn act(name: &str) -> CandidateAct {
    match name {
        "menu" => CandidateAct::Menu,
        "delete" => CandidateAct::Delete,
        "block" => CandidateAct::Block,
        "pin" => CandidateAct::Pin,
        "unpin" => CandidateAct::Unpin,
        "demote" => CandidateAct::Demote,
        "undemote" => CandidateAct::Undemote,
        "nopredict" => CandidateAct::NoPredict,
        "report" => CandidateAct::Report,
        other => panic!("no learning op {other}"),
    }
}

fn span(name: &str) -> Span {
    match name {
        "TEN_MINUTES" => Span::TenMinutes,
        "HOUR" => Span::Hour,
        "TODAY" => Span::Today,
        other => panic!("no span {other}"),
    }
}

fn listed(name: &str) -> Listed {
    match name {
        "PINS" => Listed::Pins,
        "NO_PREDICT" => Listed::NoPredict,
        "TABLE_BLOCKS" => Listed::TableBlocks,
        "DEMOTED" => Listed::Demoted,
        other => panic!("no list {other}"),
    }
}

fn word_kind(name: &str) -> UserWordKind {
    match name {
        "ADDED" => UserWordKind::Added,
        "LEARNED" => UserWordKind::Learned,
        "BLOCKED" => UserWordKind::Blocked,
        other => panic!("no word kind {other}"),
    }
}

// `@context im learning before flags|- after|-`: flags `c` cleared, `s` started, `x` selected, `y` said
fn context(f: &[&str]) -> Context {
    let flags = f.get(4).copied().filter(|x| *x != "-").unwrap_or("");
    let mut c = Context::of(unesc(f.get(3).copied().unwrap_or("")));
    c.cleared = flags.contains('c');
    c.started = flags.contains('s');
    c.selected = flags.contains('x');
    c.said = flags.contains('y');
    c.after = f.get(5).copied().filter(|x| *x != "-").map(unesc);
    c
}

// one setting by its dump name; read at the next `@settings`
fn set_setting(s: &mut EngineSettings, name: &str, arg: &str) {
    let list = || -> Vec<String> {
        if arg == "-" || arg.is_empty() { Vec::new() } else { arg.split(',').map(str::to_string).collect() }
    };
    match name {
        "shuangpin" => s.shuangpin = arg.to_string(),
        "keysshown" => s.shuangpin_keys_shown = on(arg),
        "fuzzy" => {
            let mut all: Vec<Fuzzy> = list().iter().map(|f| Fuzzy::of_name(f).expect("a fuzzy pair")).collect();
            all.dedup();
            s.fuzzy = all;
        }
        "fuzzyeven" => s.fuzzy_even = on(arg),
        "typos" => s.typos = on(arg),
        "corrections" => {
            let has = |f: &str| arg.split(',').any(|a| a == f);
            s.corrections = Corrections { twice: has("twice"), missed: has("missed"), swapped: has("swapped") };
        }
        "prediction" => s.prediction = on(arg),
        "spacepicks" => s.space_picks_prediction = on(arg),
        "emoji" => s.emoji = on(arg),
        "symbols" => s.symbols = on(arg),
        "chaizi" => s.chaizi = on(arg),
        "builtins" => s.built_in_phrases = on(arg),
        "page" => s.page_size = arg.parse().expect("a page size"),
        "latin" => s.latin_words = on(arg),
        "nine" => {
            s.nine_keys = if arg == "-" { NineKeyLetters::standard().clone() } else { crate::dump::keyboard(arg) }
        }
        "own" => s.own_keys = (arg != "-").then(|| list().iter().map(|g| g.replace('_', " ")).collect()),
        "englishsuggest" => s.english_suggest = on(arg),
        "autospace" => s.english_auto_space = on(arg),
        "sentencecaps" => s.english_sentence_caps = on(arg),
        "singles" => s.stroke_singles = arg.parse().expect("a count"),
        "abbrev" => s.abbreviations = on(arg),
        "unpairedslips" => s.shuangpin_unpaired_slips = on(arg),
        "wubi98" => s.wubi98 = on(arg),
        "reading" => {
            s.candidate_reading = match arg {
                "OFF" => ReadingStyle::Off,
                "PINYIN" => ReadingStyle::Pinyin,
                "ZHUYIN" => ReadingStyle::Zhuyin,
                other => panic!("no reading style {other}"),
            }
        }
        "table" if arg == "-" => s.tables.clear(),
        "table" => {
            let (group, rest) = arg.split_once(':').expect("Group:settings");
            let mut t = super::settings::TableSettings::default();
            for kv in rest.split(',').filter(|kv| !kv.is_empty()) {
                let (k, v) = kv.split_once('=').expect("key=value");
                match k {
                    "auto" => t.auto_select = Some(on(v)),
                    "top" => t.top_on_next = Some(on(v)),
                    "hint" => t.hint = Some(on(v)),
                    "order" => t.order_by_use = Some(on(v)),
                    "labels" => t.key_labels = Some(v.to_string()),
                    other => panic!("no table setting {other}"),
                }
            }
            s.tables.insert(group.to_string(), t);
        }
        other => panic!("no setting @{other}"),
    }
}

fn word(w: &UserWord) -> Vec<String> {
    vec![
        esc(&w.text),
        esc(&w.pinyin),
        b(w.voice_always).into(),
        w.last_used.to_string(),
        w.idle.to_string(),
        w.order.to_string(),
    ]
}

fn kind_name(k: WordKind) -> &'static str {
    match k {
        WordKind::Dictionary => "DICTIONARY",
        WordKind::Mine => "MINE",
        WordKind::Added => "ADDED",
        WordKind::Imported => "IMPORTED",
    }
}

fn item_name(m: MenuItem) -> &'static str {
    match m {
        MenuItem::Delete => "DELETE",
        MenuItem::Block => "BLOCK",
        MenuItem::Pin => "PIN",
        MenuItem::Unpin => "UNPIN",
        MenuItem::Demote => "DEMOTE",
        MenuItem::Undemote => "UNDEMOTE",
        MenuItem::DeletePhrase => "DELETE_PHRASE",
        MenuItem::DeleteCommonWord => "DELETE_COMMON_WORD",
        MenuItem::NoPredict => "NO_PREDICT",
        MenuItem::Why => "WHY",
    }
}

fn why(w: &Option<Why>) -> Vec<String> {
    crate::session::script::why_fields(w.as_ref())
}

fn line(out: &mut String, tag: &str, fields: &[String]) {
    out.push_str(tag);
    for f in fields {
        out.push('\t');
        out.push_str(f);
    }
    out.push('\n');
}

fn item(i: &ListedItem) -> Vec<String> {
    let mut out = vec![
        i.code.as_ref().map_or("-".into(), |c| esc(&c.kind)),
        i.code.as_ref().map_or("-".into(), |c| esc(&c.keys)),
        esc(&i.prev),
        esc(&i.text),
        esc(&i.reading),
        b(i.blocked).into(),
    ];
    if i.demoted {
        out.push("demoted".into());
    }
    out
}

/// `EngineDump.answer`: an op's result as `L` lines, a menu's reason `W`, a list's items `I`.
fn answer(r: &LearningResult, out: &mut String) {
    let s = |v: &str| v.to_string();
    match r {
        LearningResult::Unavailable => line(out, "L", &[s("Unavailable")]),
        LearningResult::Done(t) => line(out, "L", &[s("Done"), t.to_string()]),
        LearningResult::Failed => line(out, "L", &[s("Failed")]),
        LearningResult::Cleared(m) => line(out, "L", &[s("Cleared"), m.to_string()]),
        LearningResult::Text(t) => line(out, "L", &[s("Text"), esc(t)]),
        LearningResult::Menu(m) => {
            let items: Vec<&str> = m.items.iter().map(|i| item_name(*i)).collect();
            let scope = match m.scope {
                BlockScope::Everywhere => "EVERYWHERE",
                BlockScope::UnderCode => "UNDER_CODE",
            };
            line(out, "L", &[s("Menu"), esc(&m.text), s(kind_name(m.kind)), items.join(","), s(scope)]);
            line(out, "W", &why(&m.why));
        }
        LearningResult::Overview(o) => line(
            out,
            "L",
            &[
                s("Overview"),
                o.mine.to_string(),
                o.added.to_string(),
                o.pinned.to_string(),
                o.blocked.to_string(),
                o.no_predict.to_string(),
                s(b(o.habits)),
                s(b(o.saving)),
            ]
            .into_iter()
            .chain((o.demoted > 0).then(|| o.demoted.to_string()))
            .collect::<Vec<_>>(),
        ),
        LearningResult::Saving { saving, rewrites, .. } => {
            line(out, "L", &[s("Saving"), s(b(*saving)), s(b(*rewrites))])
        }
        LearningResult::Listed(items) => {
            line(out, "L", &[s("Listed"), items.len().to_string()]);
            for i in items {
                line(out, "I", &item(i));
            }
        }
        LearningResult::Backup(_) => line(out, "L", &[s("Backup")]),
    }
}
