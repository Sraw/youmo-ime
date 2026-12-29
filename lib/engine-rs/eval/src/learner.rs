// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A user typing through the app's sessions: keys a character costs (`ksc`), and what learning gains (`learn`).

use crate::args::Options;
use crate::engine::{self, Data, Models};
use crate::metrics::{ALL, percent};
use crate::pinyin::{compile, list, pack};
use crate::sets::{self, HALVES, Sample, grouped, of_half};
use crate::{Result, fail, read, write_lines};
use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};
use youmo_engine::data::{ModelScorer, NO_WORD, WordIndex};
use youmo_engine::lattice::WordScorer;
use youmo_engine::learn::clock::{DAY, LearnClock};
use youmo_engine::learn::habits::{LearnTo, LogHabits};
use youmo_engine::learn::imported::{Incoming, plan};
use youmo_engine::learn::log::{LearnLog, LogOptions};
use youmo_engine::learn::record::kinds;
use youmo_engine::learn::record::{LearnRecord, Row};
use youmo_engine::pinyin::syllables;
use youmo_engine::platform::{LogFile, StdFile};
use youmo_engine::runtime::learner::OnError;
use youmo_engine::session::{Action, Context, Keys, PinyinParts, PinyinSession, Session, Snapshot, UserSide};
use youmo_engine::text::{Text, u16s};
use youmo_engine::user::dictionary_file::DictionaryFile;
use youmo_engine::user::learning_use::Counts;
use youmo_engine::user::word_pack::WordPack;
use youmo_engine::user::{Entry, LearningUse, UserModel, habit_counts, history_lines};

/// A clock standing still till a day passes, in UTC.
pub struct StepClock(pub AtomicI64);

impl LearnClock for StepClock {
    fn now(&self) -> i64 {
        self.0.load(Ordering::Relaxed)
    }

    fn offset(&self, _at: i64) -> i32 {
        0
    }
}

/// A user learning as the app's does: a learning record, its habits, and the model they count in.
pub struct EvalUser {
    /// None while a session has it.
    pub side: Option<UserSide<'static>>,
    log: Arc<Mutex<LearnLog>>,
    pub habits: Arc<LogHabits>,
    clock: Arc<StepClock>,
    /// The words added by hand, in the order added.
    pub added: Arc<Mutex<Vec<Text>>>,
}

pub fn silent() -> OnError {
    Arc::new(|_| {})
}

impl EvalUser {
    pub fn new(data: Data, index: &'static WordIndex<'static, 'static>) -> Self {
        Self::over(UserModel::new(&data.dictionary, &data.vocabulary, Some(index), None, false))
    }

    pub fn over(model: UserModel<'static>) -> Self {
        Self::kept(model, None)
    }

    /// With its record in [file].
    pub fn kept(model: UserModel<'static>, file: Option<Arc<dyn LogFile>>) -> Self {
        // 2026-10-01 12:00 UTC: midday, so no stamp is near a calendar day's end
        let clock = Arc::new(StepClock(AtomicI64::new(1_790_856_000_000)));
        let mut log = LearnLog::new(file, clock.clone(), LogOptions { fold_daily: false, ..LogOptions::default() });
        log.open();
        let log = Arc::new(Mutex::new(log));
        let habits = Arc::new(LogHabits::new(log.clone(), silent()));
        EvalUser { side: Some(UserSide::learning(model, log.clone())), log, habits, clock, added: Arc::default() }
    }

    pub fn side(&mut self) -> &mut UserSide<'static> {
        self.side.as_mut().expect("the user's side, lent to no session")
    }

    pub fn log(&self) -> MutexGuard<'_, LearnLog> {
        self.log.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn habits(&self) -> &LogHabits {
        &self.habits
    }

    /// How a session of [kind] learns into this record.
    pub fn learn_to(&self, kind: Text) -> LearnTo {
        LearnTo { habits: self.habits.clone(), kind, ..LearnTo::default() }
    }

    pub fn next_day(&self) {
        self.clock.0.fetch_add(DAY, Ordering::Relaxed);
    }

    /// Counts [text]'s words (`text` or `text<TAB>reading` a line) as typed once each, today.
    pub fn history(&mut self, data: Data, text: &str) {
        let lines: Vec<&str> = text.lines().collect();
        for row in history_lines::rows(&mut self.side().model, data, &lines) {
            self.log().record(vec![row], &[], &[]);
            self.side().settle();
        }
    }

    /// [text], read [reading] (syllables apart by spaces), added by hand as the word list adds it.
    pub fn add(&mut self, text: &str, reading: &str) {
        let ids = reading.split(' ').map(|s| syllables().id(s)).collect();
        self.side().model.list_by_hand(&Entry::new(u16s(text), ids));
        let mut added = self.added.lock().unwrap_or_else(|e| e.into_inner());
        if !added.contains(&u16s(text)) {
            added.push(u16s(text));
        }
    }

    /// Imports a word as a list of its own, if neither the model nor the user has it; whether it went in.
    pub fn import(&mut self, text: &str, reading: Text) -> bool {
        self.import_list(&[Incoming { text: u16s(text), reading, frequency: None }])
    }

    /// Imports [words] as one list, those neither the model nor the user has; whether any went in.
    pub fn import_list(&mut self, words: &[Incoming]) -> bool {
        let records = self.planned(words);
        self.import_records(records)
    }

    fn planned(&self, words: &[Incoming]) -> Vec<LearnRecord> {
        let side = self.side.as_ref().expect("the user's side, lent to no session");
        let log = self.log.lock().unwrap_or_else(|e| e.into_inner());
        let (state, model) = (log.state(), &side.model);
        let mut known = |text: &[u16], reading: &[u16]| {
            if state.mine.contains_key(text) || state.imports.has_reading(text, reading) || model.knows_text(text) {
                return true;
            }
            // a reading not of syllables cannot be typed: left out as a known one is
            let Some(entry) = habit_counts::entry(text, reading) else { return true };
            model.origin(&entry) != Row::NONE || model.knows(&entry)
        };
        plan(state.imports.last_id + 1, &u16s("learn-ux"), state.local_day, words, &mut known)
    }

    fn import_records(&mut self, records: Vec<LearnRecord>) -> bool {
        let went = records.len() > 1;
        self.log().imports(records);
        self.side().sync();
        went
    }

    /// Undoes the last list imported; false if there is none.
    pub fn unimport(&mut self) -> bool {
        let Some(last) = self.log().state().imports.batches().last().map(|b| b.id) else { return false };
        self.log().imports(vec![LearnRecord::ImportUndo { batch: last }]);
        self.side().sync();
        true
    }
}

pub fn nothing_shown() -> Snapshot {
    Snapshot::new(Text::new(), Text::new(), Vec::new(), 0, false, false, false, false)
}

/// What typing [sample] took: [keys] pressed; [reached] false if its text could not be picked, [first] if it came first.
#[derive(Clone)]
pub struct Outcome {
    pub sample: Sample,
    pub keys: usize,
    pub reached: bool,
    pub first: bool,
    /// Where it was on the page shown once typed, from 0.
    pub place: Option<usize>,
}

/// [sample] typed into [session], then its text picked, a page turn and a pick a key each.
pub fn type_out(session: &mut dyn Session, sample: &Sample) -> Outcome {
    const MAX_PAGES: usize = 10;
    let expected = u16s(&sample.expected);
    let context = u16s(&sample.context);
    session.apply(&if context.is_empty() { Action::Reset } else { Action::Context(Context::of(context)) });
    let mut shown = nothing_shown();
    for c in u16s(&sample.input) {
        shown = session.apply(&Action::key(c));
    }
    let mut keys = sample.input.chars().count();
    let place = shown.candidates.iter().position(|c| *c == expected);
    let outcome = |keys, reached| Outcome { sample: sample.clone(), keys, reached, first: place == Some(0), place };
    let mut picked = 0;
    let mut page = 0;
    while shown.commit.is_empty() && !sample.input.is_empty() {
        let rest = &expected[picked.min(expected.len())..];
        if let Some(index) = choose(&shown.candidates, rest) {
            picked += shown.candidates[index].len();
            shown = session.apply(&Action::Select(index as i32));
            keys += 1;
            page = 0;
        } else if shown.has_next_page && page + 1 < MAX_PAGES {
            shown = session.apply(&Action::NextPage);
            keys += 1;
            page += 1;
        } else {
            return outcome(keys, false);
        }
    }
    outcome(keys, shown.commit == expected)
}

/// The whole of [rest] if shown, else the longest candidate [rest] starts with, the first of those as long.
pub fn choose(candidates: &[Text], rest: &[u16]) -> Option<usize> {
    let starts = |i: &usize| !candidates[*i].is_empty() && rest.starts_with(&candidates[*i]);
    let whole = candidates.iter().position(|c| c == rest);
    whole.or_else(|| (0..candidates.len()).filter(starts).rev().max_by_key(|&i| candidates[i].len()))
}

fn header() -> String {
    format!("{:<28} {:>6} {:>8} {:>7} {:>7} {:>7} {:>6}", "group", "n", "reached", "top1", "top3", "page", "KSC")
}

/// KSC, the keys a character cost, over those reached; `-` when nothing was.
fn row(label: &str, outcomes: &[Outcome]) -> String {
    let reached: Vec<&Outcome> = outcomes.iter().filter(|o| o.reached).collect();
    let chars: usize = reached.iter().map(|o| o.sample.expected.chars().count()).sum();
    let keys: usize = reached.iter().map(|o| o.keys).sum();
    let ksc = if chars == 0 { "-".into() } else { format!("{:.3}", keys as f64 / chars as f64) };
    let within = |n| percent(outcomes.iter().filter(|o| o.place.is_some_and(|p| p < n)).count(), outcomes.len(), 1);
    let (top1, top3, page) = (within(1), within(3), within(usize::MAX));
    format!("{label:<28} {:>6} {:>8} {top1:>7} {top3:>7} {page:>7} {ksc:>6}", outcomes.len(), reached.len())
}

/// `ksc <pinyin.data> <set.tsv>`.
pub fn ksc(operands: &[String], o: &Options) -> Result<i32> {
    let samples = of_half(sets::parse(&read(&operands[1])?)?, o.get("half"));
    let models = Models::new(o);
    models.check()?;
    let with = o.has("user") || o.has("merged") || o.has("imports");
    let merged = o.get("merged").map(|source| compile(source, engine::data(&operands[0])?)).transpose()?;
    let imports = o.get("imports").map(|path| read(path).and_then(|text| incoming(&text))).transpose()?;
    let outcomes = engine::dealt(&samples, o.threads()?, |hand| {
        let data = engine::data(&operands[0])?;
        let index = engine::index(data);
        let merged = merged.map(|bytes| DictionaryFile::open(bytes, false).map(Arc::new));
        let merged = merged.transpose().or_else(|e| fail(e.to_string()))?;
        let user =
            || EvalUser::over(UserModel::new(&data.dictionary, &data.vocabulary, Some(index), merged.clone(), false));
        // each sample's user is new: the words planned once, as none has any of them
        let records = imports.as_ref().map(|words| user().planned(words));
        if let Some(r) = records.as_ref().filter(|_| hand.first().is_some_and(|s| s.input == samples[0].input)) {
            eprintln!("imports: {} words not the dictionary's", r.len() - 1);
        }
        // one engine a sample: a reranker keeps what it read
        let typed = |s: &&Sample| {
            let mut parts = parts(data, index, engine::segmenter(o, data), &models);
            parts.spell = o.has("scheme") && o.get("scheme") != Some(engine::NO_LATIN);
            let side = with.then(|| {
                let mut user = user();
                if let Some(r) = &records {
                    user.import_records(r.clone());
                }
                parts.learn_to = user.learn_to(u16s(kinds::FULL));
                user.side
            });
            type_out(&mut PinyinSession::new(parts, side.flatten()), s)
        };
        Ok(hand.iter().map(typed).collect())
    })?;
    println!("{}", header());
    for (tag, members) in grouped(outcomes.clone(), |o| o.sample.tag.clone()) {
        println!("{}", row(&tag, &members));
    }
    println!("{}", row(ALL, &outcomes));
    // a line a sample, for two runs to be compared on the samples both reached
    if let Some(path) = o.get("outcomes") {
        let line = |o: &Outcome| {
            format!(
                "{}\t{}\t{}\t{}\t{}\t{}",
                o.sample.input,
                o.sample.expected,
                o.keys,
                o.reached,
                o.first,
                o.place.map_or(-1, |p| p as i32)
            )
        };
        write_lines(path, outcomes.iter().map(line))?;
    }
    Ok(0)
}

/// A list's words: `text<TAB>reading[<TAB>frequency]` a line, the reading's syllables apart by spaces.
fn incoming(text: &str) -> Result<Vec<Incoming>> {
    let word = |line: &str| {
        let mut parts = line.split('\t');
        let (text, reading) = (u16s(parts.next()?), u16s(parts.next()?));
        Some(Incoming { text, reading, frequency: parts.next().and_then(|f| f.parse().ok()) })
    };
    let words = text.lines().filter(|l| !l.is_empty() && !l.starts_with('#'));
    words.map(|l| word(l).ok_or(()).or_else(|()| fail(format!("an import's line with no tab: {l}")))).collect()
}

/// A session that offers no 联想, which `type_out` reads none of.
fn parts<'m>(
    data: Data,
    index: &'static WordIndex<'static, 'static>,
    keys: Keys<'static>,
    models: &'m Models,
) -> PinyinParts<'m> {
    let nine_keys = crate::pinyin::nine_keys(&keys);
    let mut parts = engine::pinyin_parts(data, index, keys);
    parts.prediction = false;
    parts.reranker = models.picker(nine_keys).map(|p| Box::new(p) as _);
    parts
}

/// `--user-counts` and `--short-guard`: how learning reaches the scores; the app's where not given.
pub fn learning_use(o: &Options) -> Result<LearningUse> {
    let counts = match o.one_of("user-counts", &["full", "none", "multi"])? {
        Some("full") => Counts::Full,
        Some("none") => Counts::None,
        Some(_) => Counts::Multi,
        None => LearningUse::DEFAULT.counts,
    };
    Ok(LearningUse { counts, short_guard: o.on("short-guard", true)? })
}

/// `learn <pinyin.data> <set.tsv>`: the tune half typed three times, then the held-out one, each against an engine that
/// learns nothing.
pub fn learn(operands: &[String], o: &Options) -> Result<i32> {
    let data = engine::data(&operands[0])?;
    let samples = sets::parse(&read(&operands[1])?)?;
    let [tune, held_out] = HALVES.map(|h| of_half(samples.clone(), Some(h)));
    let use_ = learning_use(o)?;
    let pack: Option<WordPack> = o.get("pack").map(pack).transpose()?;
    let models = Models::new(o);
    models.check()?;
    let index = engine::index(data);
    // each engine with the pack's words listed as the user's
    let engine = |learns: bool| {
        let mut parts = parts(data, index, engine::segmenter(o, data), &models);
        parts.use_ = use_;
        let mut user = EvalUser::new(data, index);
        if let Some(p) = &pack {
            list(&mut user.side().model, p, 1, data);
        }
        if learns {
            parts.learn_to = user.learn_to(u16s(kinds::FULL));
        }
        let side = (learns || pack.is_some()).then_some(user.side).flatten();
        PinyinSession::new(parts, side)
    };
    let (mut alone, mut fresh, mut tuned) = (engine(false), engine(true), engine(true));
    let all = |engine: &mut PinyinSession, set: &[Sample]| set.iter().map(|s| type_out(engine, s)).collect::<Vec<_>>();
    let rows = [
        ("tune, learning nothing", all(&mut alone, &tune)),
        ("tune, typed once", all(&mut tuned, &tune)),
        ("tune, typed again", all(&mut tuned, &tune)),
        ("tune, typed a third time", all(&mut tuned, &tune)),
        ("held-out, learning nothing", all(&mut alone, &held_out)),
        ("held-out, learning", all(&mut fresh, &held_out)),
        ("held-out, tune learned", all(&mut tuned, &held_out)),
    ];
    println!("{}", header());
    rows.iter().for_each(|(label, outcomes)| println!("{}", row(label, outcomes)));
    // each row's samples not first once typed: the row, the keys, what was meant
    if let Some(path) = o.get("misses") {
        let missed = rows.iter().flat_map(|(label, of)| of.iter().filter(|o| !o.first).map(move |o| (label, o)));
        write_lines(path, missed.map(|(label, o)| format!("{label}\t{}\t{}", o.sample.input, o.sample.expected)))?;
    }
    Ok(0)
}

/// `history <pinyin.data> <words> <out>`: the likeliest words by the model's score of each alone and its reading's weight.
pub fn history(operands: &[String], _: &Options) -> Result<i32> {
    let data = engine::data(&operands[0])?;
    let Some(n) = operands[1].parse::<usize>().ok().filter(|n| *n > 0) else { return fail("no count of words".into()) };
    write_lines(&operands[2], likeliest(data, n))?;
    Ok(0)
}

/// `history-log <pinyin.data> <history.txt> <learn.log>`: the history as a phone's learning record, typed today, for
/// run-on-device.sh's HISTORY.
pub fn history_log(operands: &[String], _: &Options) -> Result<i32> {
    let data = engine::data(&operands[0])?;
    let (text, out) = (read(&operands[1])?, Path::new(&operands[2]));
    if out.exists() {
        return fail(format!("{} is there already", out.display()));
    }
    let today = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let clock = Arc::new(StepClock(AtomicI64::new(today)));
    let mut log = LearnLog::new(Some(Arc::new(StdFile::new(out))), clock, LogOptions::default());
    log.open();
    let mut model = UserModel::new(&data.dictionary, &data.vocabulary, Some(engine::index(data)), None, false);
    let rows = history_lines::rows(&mut model, data, &text.lines().collect::<Vec<_>>());
    println!("{} words of {} lines", rows.len(), text.lines().filter(|l| !l.trim().is_empty()).count());
    for row in rows {
        log.record(vec![row], &[], &[]);
    }
    log.close();
    Ok(0)
}

/// The [n] likeliest words, as a history's lines.
pub fn likeliest(data: Data, n: usize) -> Vec<String> {
    let mut scored = Vec::new();
    history_lines::for_each_word(data, &mut |word, reading, weight| {
        let score = ModelScorer(&data.model).score(NO_WORD, NO_WORD, word) + weight;
        scored.push((score, format!("{}\t{reading}", data.vocabulary.word(word as usize))));
    });
    // by the line too, so the same on every machine
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.encode_utf16().cmp(b.1.encode_utf16())));
    scored.into_iter().take(n).map(|s| s.1).collect()
}
