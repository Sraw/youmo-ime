// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's controls over the learning record (`LearningControl`): an undoable long-press act, 清掉最近 and
//! 清空学到的, each a log rewrite under its compaction lock ([LearnLog::rewrite]). Keeps only the last act, for the
//! chip or the card to take back, whatever is typed after it, till the user does something else to the record.
//! [legacy] are the older builds' learning files, deleted (never read) with what is cleared, so a build put back shows
//! none of it; [copies] (records kept aside whole) go with every clear.

use super::log_rewrites;
use crate::learn::LearnLog;
use crate::learn::clock::{self, LearnClock, MINUTE};
use crate::learn::log::SETTLE;
use crate::learn::record::LearnRecord;
use crate::learn::records::{FORMAT, SnapshotWriter};
use crate::learn::state::{Gone, LearnState};
use crate::platform::{LogFile, UserFiles};
use crate::text::Text;
use std::collections::{HashMap, HashSet};
use std::io;
use std::sync::{Arc, Mutex, MutexGuard};

/// Learned since an epoch minute is gone, or everything with this (`LearningResult.ALL`).
pub const ALL: i32 = i32::MIN;
// a file a clear deletes is renamed to this first
pub const CLEARED: &str = ".cleared";

/// 清掉最近's spans: minutes, or since local midnight for [Span::Today] (`LearningOp.Span`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Span {
    TenMinutes,
    Hour,
    Today,
}

impl Span {
    pub fn minutes(self) -> i32 {
        match self {
            Span::TenMinutes => 10,
            Span::Hour => 60,
            Span::Today => -1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakenBack {
    Done,
    /// Not the last act, the log rewritten since, or not in a file this run; or the file refused others' records
    /// too, which taking it back would lose. Nothing changed.
    Gone,
    /// The rewrite without the act failed (disk failed or full, or writes stopped), or the file did not read:
    /// nothing taken back, [on_error] told.
    Failed,
    /// An import whose words would pass the most asked for. Nothing changed.
    Full,
}

impl TakenBack {
    pub fn name(self) -> &'static str {
        match self {
            TakenBack::Done => "DONE",
            TakenBack::Gone => "GONE",
            TakenBack::Failed => "FAILED",
            TakenBack::Full => "FULL",
        }
    }
}

pub type SharedLog = Arc<Mutex<LearnLog>>;
pub type Files = Vec<Arc<dyn LogFile>>;
type Inverse = Box<dyn FnOnce() + Send>;

// an act that may still be taken back: its records, the log's rewrites then, and its outside undo
struct Act {
    token: i64,
    records: Vec<LearnRecord>,
    rewrites: i64,
    // something was typed after it
    since: bool,
    inverse: Inverse,
}

#[derive(Default)]
struct Acts {
    last: Option<Act>,
    // what the running act wrote; None: none runs, and any record written but of typing cancels the last act's undo
    recording: Option<Vec<LearnRecord>>,
}

pub struct LearningControl {
    log: Box<dyn Fn() -> SharedLog + Send + Sync>,
    clock: Arc<dyn LearnClock>,
    legacy: Box<dyn Fn(bool) -> Files + Send + Sync>,
    copies: Box<dyn Fn() -> Files + Send + Sync>,
    pub on_error: Box<dyn Fn(io::Error) + Send + Sync>,
    acts: Arc<Mutex<Acts>>,
    tokens: i64,
}

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// a commit, one a backspace took back, or a word a table's run of characters made; the user's own acts are not to be mixed up with an undo
fn typing(r: &LearnRecord) -> bool {
    use LearnRecord::*;
    matches!(r, Commit(_) | EnCommit(_) | Undo { .. } | Absorbed { remembered: true, .. })
}

// the running act's recording ended even if it panics
struct Recording<'a>(&'a Mutex<Acts>);

impl Drop for Recording<'_> {
    fn drop(&mut self) {
        locked(self.0).recording = None;
    }
}

// the words [records] deleted that are deleted still
fn deleted(s: &LearnState, records: &[LearnRecord]) -> HashSet<Text> {
    let there = |t: &Text| {
        s.mine.contains_key(t) || !s.imports.places_of(t).is_empty() || s.table_words.keys().any(|k| &k.2 == t)
    };
    let gone = records.iter().filter_map(|r| match r {
        LearnRecord::Forget { text, buries: true, .. } => Some(text),
        _ => None,
    });
    gone.filter(|t| s.buried.contains(*t) && !there(t)).cloned().collect()
}

impl LearningControl {
    pub fn new(log: impl Fn() -> SharedLog + Send + Sync + 'static, clock: Arc<dyn LearnClock>) -> Self {
        LearningControl {
            log: Box::new(log),
            clock,
            legacy: Box::new(|_| Vec::new()),
            copies: Box::new(Vec::new),
            on_error: Box::new(|_| {}),
            acts: Arc::new(Mutex::new(Acts::default())),
            tokens: 0,
        }
    }

    pub fn legacy(mut self, legacy: impl Fn(bool) -> Files + Send + Sync + 'static) -> Self {
        self.legacy = Box::new(legacy);
        self
    }

    pub fn copies(mut self, copies: impl Fn() -> Files + Send + Sync + 'static) -> Self {
        self.copies = Box::new(copies);
        self
    }

    pub fn on_error(mut self, on_error: impl Fn(io::Error) + Send + Sync + 'static) -> Self {
        self.on_error = Box::new(on_error);
        self
    }

    pub fn attach(&self, log: &mut LearnLog) {
        locked(&self.acts).last = None;
        let acts = self.acts.clone();
        log.appended = Some(Box::new(move |r| {
            let mut a = locked(&acts);
            match a.recording.as_mut() {
                Some(written) => written.push(r.clone()),
                None if typing(r) => a.last.iter_mut().for_each(|l| l.since = true),
                None => a.last = None,
            }
        }));
    }

    /// Runs [act] so [undo](Self::undo) with the returned token takes back its log writes as one, running
    /// [inverse] for effects elsewhere; only the last act, while nothing but typing was written after it. [act]
    /// must not hold the log locked past its own writes.
    pub fn undoable(&mut self, inverse: impl FnOnce() + Send + 'static, act: impl FnOnce()) -> i64 {
        let rewrites = {
            let shared = (self.log)();
            let mut log = locked(&shared);
            // else its undo would have to, which ends the undo of what came before
            log.catch_up();
            log.rewrites()
        };
        {
            let mut a = locked(&self.acts);
            a.recording = Some(Vec::new());
            // an act that panics may have written: the act before is no longer the last
            a.last = None;
        }
        let written = {
            let _recording = Recording(&self.acts);
            act();
            locked(&self.acts).recording.take().unwrap_or_default()
        };
        self.tokens += 1;
        let token = self.tokens;
        locked(&self.acts).last =
            Some(Act { token, records: written, rewrites, since: false, inverse: Box::new(inverse) });
        token
    }

    /// Takes back the act [token] names, if still the last: by writing opposites where they exist (pin, prediction
    /// off), else by rewriting the log without it; what was typed since stays learned. Not after a rewrite
    /// (restore, clear): its records may be gone.
    pub fn undo(&mut self, token: i64) -> bool {
        self.take_back(token) == TakenBack::Done
    }

    /// [undo](Self::undo), telling an act no longer undoable apart from one whose rewrite failed.
    pub fn take_back(&mut self, token: i64) -> TakenBack {
        let act = {
            let mut a = locked(&self.acts);
            if a.last.as_ref().is_none_or(|l| l.token != token) {
                return TakenBack::Gone;
            }
            a.last.take().unwrap()
        };
        let shared = (self.log)();
        let mut log = locked(&shared);
        if log.rewrites() != act.rewrites {
            return TakenBack::Gone;
        }
        if !act.records.is_empty() {
            // latest first: a pin that took another's place is off before that one is back
            let opposites: Option<Vec<LearnRecord>> = act.records.iter().rev().map(opposite).collect();
            if let Some(mut opposites) = opposites {
                log.events(|minute, day| {
                    opposites.iter_mut().for_each(|r| stamp(r, minute, day));
                    opposites
                });
            } else {
                match log.rewrite(&mut |bytes, out| match act.since {
                    true => log_rewrites::without_run(bytes, &act.records, out),
                    false => log_rewrites::drop_last(bytes, &act.records, out),
                }) {
                    Err(e) => {
                        drop(log);
                        (self.on_error)(e);
                        return TakenBack::Failed;
                    }
                    Ok(false) => return TakenBack::Gone,
                    Ok(true) => {}
                }
            }
        }
        drop(log);
        (act.inverse)();
        TakenBack::Done
    }

    /// Whether [take_back](Self::take_back) of [token] still can: not where the log was rewritten since, nor where an
    /// act with no opposite may be folded into the snapshot by now.
    pub fn holds(&self, token: i64) -> bool {
        let shared = (self.log)();
        let log = locked(&shared);
        // a fold behind tells nobody: what it may have reached counts as folded
        let cut = log.cut().max(clock::cut(&*self.clock));
        let acts = locked(&self.acts);
        let Some(act) = acts.last.as_ref().filter(|a| a.token == token) else { return false };
        let there = |r: &LearnRecord| opposite(r).is_some() || r.minute().is_none_or(|m| m > cut);
        log.rewrites() == act.rewrites && act.records.iter().all(there)
    }

    /// What the act [token] names, still the last, wrote: for [take_out](Self::take_out) by another control.
    pub fn written(&self, token: i64) -> Option<Vec<LearnRecord>> {
        let acts = locked(&self.acts);
        let act = acts.last.as_ref().filter(|a| a.token == token)?;
        Some(act.records.clone())
    }

    /// The act [token] names, still the last, no longer to be taken back.
    pub fn forget(&mut self, token: i64) {
        locked(&self.acts).last.take_if(|a| a.token == token);
    }

    /// Takes the act that wrote [records] back, made by this control or one of another process, what was learned since
    /// kept. Where a fold took them in, the words still deleted get what [rows_of](Self::rows_of) gave before the act.
    /// [TakenBack::Gone] once cleared, and where each word is there again.
    pub fn take_out(&mut self, records: &[LearnRecord], rows: &[LearnRecord]) -> TakenBack {
        if records.is_empty() {
            return TakenBack::Done;
        }
        let shared = (self.log)();
        let mut log = locked(&shared);
        let words = deleted(log.state(), records);
        let rewritten = log.rewrite(&mut |bytes, out| {
            log_rewrites::without_run(bytes, records, out) || log_rewrites::with_rows(bytes, &words, rows, out)
        });
        drop(log);
        match rewritten {
            Err(e) => {
                (self.on_error)(e);
                TakenBack::Failed
            }
            Ok(false) => TakenBack::Gone,
            Ok(true) => {
                locked(&self.acts).last = None;
                TakenBack::Done
            }
        }
    }

    /// The snapshot rows that go with [texts] deleted.
    pub fn rows_of(&self, texts: HashSet<Text>) -> Vec<LearnRecord> {
        let mut out = Vec::new();
        if !texts.is_empty() {
            let gone = Gone::new(texts);
            locked(&(self.log)()).state().each_row(0, &mut |r| {
                if gone.takes(&r) {
                    out.push(r)
                }
            });
        }
        out
    }

    /// The snapshot rows that go with the English [words] forgotten.
    pub fn english_rows_of(&self, words: &HashSet<Text>) -> Vec<LearnRecord> {
        let mut out = Vec::new();
        locked(&(self.log)()).state().each_row(0, &mut |r| {
            let goes = match &r {
                LearnRecord::EnWordRow { word, .. } | LearnRecord::PinRow { text: word, .. } => words.contains(word),
                LearnRecord::EnPairRow { prev, word, .. } => words.contains(prev) || words.contains(word),
                _ => false,
            };
            if goes {
                out.push(r)
            }
        });
        out
    }

    /// 清掉最近: forgets what was typed in [span], never before the last restore nor inside the snapshot, and
    /// deletes the kept-aside copies; today's, the older builds' files too. [invalidate] runs first so backups since
    /// go before the rewrite (a crash between must not let them bring it back). The epoch minute cleared from, or
    /// None (no log on disk). An error if the disk failed or the record stopped taking writes: nothing cleared.
    pub fn clear_recent(&mut self, span: Span, invalidate: &mut dyn FnMut(i32)) -> io::Result<Option<i32>> {
        let shared = (self.log)();
        let mut log = locked(&shared);
        if !log.on_disk() {
            return Ok(None);
        }
        let clock = &*self.clock;
        let now = clock.now();
        let minute = now.div_euclid(MINUTE) as i32;
        let from = if span == Span::Today {
            clock::midnight(clock, clock::local_day(clock, minute), now)
        } else {
            minute.wrapping_sub(span.minutes())
        };
        // one still to come was written with the clock ahead: what is typed since it was put right is before it
        let passed = |m: i32| if m <= minute { m } else { i32::MIN };
        log.settle(SETTLE);
        let cut = from.max(passed(log.cut())).max(passed(log.state().restored_minute));
        // a rewrite sure to fail must not delete backups first
        log.check_rewrites()?;
        locked(&self.acts).last = None;
        log.clear_beside(false)?;
        invalidate(cut);
        // nothing to take out still clears a session's kept span
        if !log.rewrite_forgetting(&mut |bytes, out| log_rewrites::clear_since(bytes, cut, out))? {
            log.rewritten();
        }
        drop(log);
        if span == Span::Today {
            self.drop_legacy(false);
        } else {
            self.drop_files((self.copies)());
        }
        Ok(Some(cut))
    }

    /// 清空学到的: forgets what was learned, keeping what the user did on purpose ([log_rewrites::cleared]); [all]
    /// clears everything. Made of the state, so of a damaged record too. [invalidate] first, except for a log not on
    /// disk. Whether done; an error if the disk failed, or the record stopped taking writes: nothing cleared.
    pub fn clear_learned(&mut self, all: bool, invalidate: &mut dyn FnMut(i32)) -> io::Result<bool> {
        let shared = (self.log)();
        let mut log = locked(&shared);
        // as [clear_recent]: nothing deleted for a rewrite sure to fail
        log.check_open()?;
        locked(&self.acts).last = None;
        // a damaged record too, which [LearnLog::replace] writes
        if log.read_whole() {
            log.clear_beside(all)?;
        }
        // in memory there are no backups either
        if log.on_disk() {
            invalidate(ALL);
        }
        let rows = log_rewrites::cleared(log.state(), clock::cut(&*self.clock), all);
        let mut out = FORMAT.header();
        let (mut sink, kinds) = (|b: Vec<u8>| out.extend(b), HashMap::new());
        let mut writer = SnapshotWriter::new(&mut sink, &kinds);
        for r in &rows {
            writer.write(r);
        }
        let written = log.replace(out)?;
        drop(log);
        if written {
            self.drop_legacy(all);
        }
        Ok(written)
    }

    // a whole clear sets aside first what only it takes, so [resume_drop] tells it from a partial one; the copies
    // last, so a kill that left them alone aside is finished as a shorter clear, which takes no older file
    fn drop_legacy(&self, all: bool) {
        let partial: HashSet<String> =
            if all { (self.legacy)(false).iter().map(|f| f.name()).collect() } else { HashSet::new() };
        let mut files = (self.legacy)(all);
        files.sort_by_key(|f| partial.contains(&f.name()));
        files.extend((self.copies)());
        self.drop_files(files);
    }

    fn drop_files(&self, files: Files) {
        let aside: Files = files
            .into_iter()
            .filter(|f| f.taken())
            .filter_map(|f| {
                let a = aside(&*f);
                let moved = f.rename_to(&*a);
                if !moved {
                    (self.on_error)(io::Error::other(format!("cannot set {} aside", f.path())));
                }
                moved.then_some(a)
            })
            .collect();
        self.delete_aside(&aside);
    }

    /// A clear killed between setting files aside and deleting them: sets the rest of that clear's aside for
    /// [finish_drop](Self::finish_drop) at open.
    pub fn resume_drop(&self) -> bool {
        let whole = (self.legacy)(true);
        let kept = (self.copies)();
        if whole.iter().all(|f| !aside(&**f).taken()) {
            let any = kept.iter().any(|f| aside(&**f).taken());
            if any {
                self.set_aside(&kept);
            }
            return any;
        }
        // a partial clear must not take a table log not yet read into the record
        let partial = (self.legacy)(false);
        let names: HashSet<String> = partial.iter().map(|f| f.name()).collect();
        let mut files =
            if whole.iter().any(|f| !names.contains(&f.name()) && aside(&**f).taken()) { whole } else { partial };
        files.extend(kept);
        self.set_aside(&files);
        true
    }

    fn set_aside(&self, files: &[Arc<dyn LogFile>]) {
        for f in files {
            if f.taken() && !f.rename_to(&*aside(&**f)) {
                (self.on_error)(io::Error::other(format!("cannot set {} aside", f.path())));
            }
        }
    }

    pub fn finish_drop(&self) {
        let mut files = (self.legacy)(true);
        files.extend((self.copies)());
        let aside: Files = files.iter().map(|f| aside(&**f)).filter(|f| f.taken()).collect();
        self.delete_aside(&aside);
    }

    fn delete_aside(&self, files: &[Arc<dyn LogFile>]) {
        for f in files {
            if !f.delete() {
                (self.on_error)(io::Error::other(format!("cannot delete {}", f.path())));
            }
        }
    }
}

// [r]'s opposite, stamped as it; None if it has none
fn opposite(r: &LearnRecord) -> Option<LearnRecord> {
    let mut r = r.clone();
    match &mut r {
        LearnRecord::Pin { on, .. }
        | LearnRecord::Demote { on, .. }
        | LearnRecord::NoPredict { on, .. }
        | LearnRecord::TableBlock { on, .. } => *on = !*on,
        _ => return None,
    }
    Some(r)
}

fn stamp(r: &mut LearnRecord, now: i32, today: i32) {
    match r {
        LearnRecord::Pin { minute, day, .. } | LearnRecord::Demote { minute, day, .. } => {
            (*minute, *day) = (now, today)
        }
        LearnRecord::NoPredict { minute, .. } | LearnRecord::TableBlock { minute, .. } => *minute = now,
        _ => unreachable!("no opposite"),
    }
}

fn aside(f: &dyn LogFile) -> Arc<dyn LogFile> {
    f.beside(CLEARED)
}

/// The older builds' files in [dir], by name so one set aside is found again: pinyin's, English's, [table_logs] and
/// 0.4's mark beside each.
pub fn retired(dir: &dyn UserFiles, table_logs: &[Arc<dyn LogFile>]) -> Files {
    let mut files: Files = ["pinyin.user", "english.user"].iter().map(|n| dir.file(n)).collect();
    for t in table_logs {
        files.push(t.clone());
        files.push(t.beside(".told"));
    }
    files
}
