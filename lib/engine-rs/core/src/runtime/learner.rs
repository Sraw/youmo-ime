// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The learning record and the habits switch (`LearningFacade.kt`): sole holder of `learn.log`, opened at first use
//! since opening writes; the user's acts on it ([LearningControl]) and what its changes tell the user's words.

use super::im;
use super::settings::{EngineSettings, STROKE_GROUP};
use super::shelf::{TABLES, TableMethod};
use crate::english::EnglishUser;
use crate::learn::DayCounts;
use crate::learn::clock::LearnClock;
use crate::learn::control::LearningControl;
use crate::learn::control::learning_control::{self, CLEARED, Files, SharedLog};
use crate::learn::log::{self, LearnLog, LogOptions, Opened};
use crate::learn::record::{LearnRecord, Mine, kinds};
use crate::learn::state::{LearnState, OldOrder};
use crate::learn::{Changes, Habits, LogHabits, Off};
use crate::platform::{self, LogFile, UserFiles};
use crate::store::{Executor, Writer, delete_replaced, is_aside, replace_file};
use crate::stroke::lookup::BLOCK_TABLE;
use crate::text::{Text, u16s};
use crate::user::{Entry, UserModel};
use std::collections::HashSet;
use std::io;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// Where errors go: told, never thrown.
pub type OnError = Arc<dyn Fn(io::Error) + Send + Sync>;

/// `Engines.TABLE_LOGS_READ`: marks the old table logs read into the record; the clears and backups go by it.
pub const TABLE_LOGS_READ: &str = "learn.table-logs-read";

/// Told the record as it first opens, before anything is learned in it (`backups.claim`).
pub type OnOpen = Box<dyn FnMut(&mut LearnLog)>;

/// `LearningFacade`: the record, its habits and controls; on the engine's thread.
pub struct Learner {
    files: Option<Arc<dyn UserFiles>>,
    clock: Arc<dyn LearnClock>,
    on_error: OnError,
    log: Option<SharedLog>,
    habits: Option<Arc<LogHabits>>,
    control: Option<LearningControl>,
    /// 「用我的输入习惯」.
    pub use_habits: bool,
    /// Texts a record forgot, for the lexicon to take off the added words (`changed`'s `unAdd`).
    forgotten: Arc<Mutex<Vec<Text>>>,
    // a commit since last asked: an automatic backup may be due (`changed`'s `afterCommit`)
    committed: Arc<AtomicBool>,
    english: Option<Rc<EnglishUser>>,
    /// Where compactions run (`compactions`); in place without.
    pub background: Option<Arc<dyn Executor>>,
    /// Where the record writes what typing learns ([LogOptions::writer]).
    pub writer: Option<Arc<dyn Writer>>,
    pub(super) opened: Arc<Opened>,
    /// libime's own learning files, an older build's: deleted with what the clears clear (`legacyFiles`).
    pub legacy_files: Files,
    /// Told the record as it opens.
    pub on_open: Option<OnOpen>,
    /// Told once per record opened when learning first fails to reach disk (`unkept`).
    pub unkept: Option<Arc<dyn Fn() + Send + Sync>>,
    // None till the user's settings are told: moved by defaults, a 调频 left on would lose its firsts for good
    old_order: Option<OldSettings>,
    // the input methods whose user is yet to be told their order changed, as [ORDER_NOTICE] has them; None till read
    order_notice: Option<Vec<String>>,
}

/// 0.7.3's 调频: what the tables' old firsts move by, and the input methods it was off for, 笔画 too.
pub struct OldSettings {
    firsts: OldOrder,
    off: Vec<&'static str>,
}

/// The input methods, a line each, whose order changed for their user with the upgrade from 0.7.3 and who was not told
/// yet. This phone's alone, in no backup.
const ORDER_NOTICE: &str = "learn.order-notice";

/// 0.7.3's 调频 as [s] has it; None before the tables' settings are given, or while they are not the user's.
pub fn old_order(s: &EngineSettings) -> Option<OldSettings> {
    if s.stand_in || !TABLES.iter().any(|m| s.tables.contains_key(m.group)) {
        return None;
    }
    let on = |m: &&TableMethod| s.tables.get(m.group).and_then(|t| t.order_by_use) == Some(true);
    let kept = TABLES.iter().filter(on).map(|m| (kind_of(m), (m.options)().no_sort_input_length + 1)).collect();
    let firsts = (TABLES.iter().map(kind_of).collect(), kept);
    let was_off = |group: &str| s.tables.get(group).and_then(|t| t.order_by_use) == Some(false);
    let groups = TABLES.iter().map(|m| (m.im, m.group)).chain([(im::STROKE, STROKE_GROUP)]);
    Some(OldSettings { firsts, off: groups.filter(|(_, g)| was_off(g)).map(|(im, _)| im).collect() })
}

fn used_in(state: &LearnState, im: &str) -> bool {
    state.learned_under(&kinds::table(&u16s(if im == im::STROKE { BLOCK_TABLE } else { im })))
}

fn kind_of(m: &TableMethod) -> Text {
    kinds::table(&u16s(m.im))
}

pub(super) fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Learner {
    pub fn new(files: Option<Arc<dyn UserFiles>>, clock: Arc<dyn LearnClock>, on_error: OnError) -> Self {
        Learner {
            files,
            clock,
            on_error,
            log: None,
            habits: None,
            control: None,
            use_habits: true,
            forgotten: Arc::default(),
            committed: Arc::default(),
            english: None,
            background: None,
            writer: None,
            opened: Arc::default(),
            legacy_files: Vec::new(),
            on_open: None,
            unkept: None,
            old_order: None,
            order_notice: None,
        }
    }

    /// 0.7.3's 调频 as the settings now have it: the record's old firsts move by it once both are there. One once known
    /// stays, whatever stand-ins come after. Whether it is known only now.
    pub fn set_old_order(&mut self, order: Option<OldSettings>) -> bool {
        let first = self.old_order.is_none() && order.is_some();
        if order.is_some() {
            self.old_order = order;
        }
        if let Some(log) = self.log.clone() {
            self.upgraded(&mut locked(&log));
        }
        first
    }

    // the record [log] of a 0.7.3 taken over, once and when the user's settings are known: whom to tell is written
    // first, as the moved firsts are what says it was done
    fn upgraded(&mut self, log: &mut LearnLog) {
        let Some(order) = &self.old_order else { return };
        if log.state().firsts_moved {
            return;
        }
        let due = order.off.iter().filter(|im| used_in(log.state(), im)).map(|im| im.to_string()).collect();
        let untold = self.write_notice(due);
        log.move_firsts(&order.firsts);
        if untold.is_some() {
            self.order_notice = untold;
        }
    }

    // [due] back where it is not written: told in this run, then
    fn write_notice(&self, due: Vec<String>) -> Option<Vec<String>> {
        let f = self.files.as_ref().filter(|_| !due.is_empty())?.file(ORDER_NOTICE);
        let e = replace_file(&*f, &*f.beside(".new"), |t| platform::write(t, due.join("\n").as_bytes())).err()?;
        (self.on_error)(e);
        Some(due)
    }

    /// The input methods [theirs], a record 0.7.3 backed up, was used with and 调频 off, but this phone never was: its
    /// user knows the order otherwise. With those still untold; none where it adds none.
    pub fn order_changed_by(&mut self, theirs: &LearnState) -> Vec<String> {
        let log = self.log();
        let mut due = self.untold().to_vec();
        let here = locked(&log);
        let off = self.old_order.iter().flat_map(|o| &o.off);
        let new = off.filter(|im| used_in(theirs, im) && !used_in(here.state(), im) && !due.iter().any(|d| d == *im));
        let new: Vec<String> = new.map(|im| im.to_string()).collect();
        if new.is_empty() {
            return new;
        }
        due.extend(new);
        due
    }

    /// The users of [ims] alone are to be told, as after an upgrade; whose it was before.
    pub fn order_changed(&mut self, ims: Vec<String>) -> Vec<String> {
        let before = self.untold().to_vec();
        if ims.is_empty() {
            self.order_notice_told();
        } else {
            self.write_notice(ims.clone());
            self.order_notice = Some(ims);
        }
        before
    }

    fn untold(&mut self) -> &[String] {
        let f = self.files.as_ref().map(|d| d.file(ORDER_NOTICE));
        self.order_notice.get_or_insert_with(|| {
            let bytes = f.filter(|f| f.exists()).and_then(|f| f.read().ok()).unwrap_or_default();
            String::from_utf8_lossy(&bytes).lines().map(str::to_string).collect()
        })
    }

    /// Whether the user of [im], a table as it learns or 笔画, is to be told that its candidates follow their picks: it
    /// was used before the upgrade from 0.7.3, or in a backup of it restored here, with 调频 off, and their habits are on. Till
    /// [told](Self::order_notice_told).
    pub fn order_notice_due(&mut self, im: &str) -> bool {
        if !self.use_habits || self.old_order.is_none() {
            return false;
        }
        // the upgrade writes it as the record opens
        self.log();
        self.untold().iter().any(|d| d == im)
    }

    /// Told of one input method, the user is told of none again.
    pub fn order_notice_told(&mut self) {
        self.order_notice = Some(Vec::new());
        let Some(f) = self.files.as_ref().map(|d| d.file(ORDER_NOTICE)) else { return };
        if let Err(e) = delete_replaced(&*f) {
            (self.on_error)(e);
        }
    }

    /// The tables' kinds, and what [set_old_order](Self::set_old_order) keeps of their old firsts: None where it is not
    /// known yet.
    pub fn old_order(&self) -> (Vec<Text>, Option<Vec<(Text, i32)>>) {
        (TABLES.iter().map(kind_of).collect(), self.old_order.as_ref().map(|o| o.firsts.1.clone()))
    }

    pub fn files(&self) -> Option<&Arc<dyn UserFiles>> {
        self.files.as_ref()
    }

    pub fn clock(&self) -> &Arc<dyn LearnClock> {
        &self.clock
    }

    pub fn on_error(&self) -> &OnError {
        &self.on_error
    }

    /// `EnglishLexicon.user`: English's words in the record, made at first need.
    pub fn english_user(&mut self) -> Rc<EnglishUser> {
        if let Some(u) = &self.english {
            return u.clone();
        }
        let user = Rc::new(EnglishUser::new(Some(self.log())));
        self.english = Some(user.clone());
        user
    }

    /// `learnLog`: opened at first use, its acts' recording attached.
    pub fn log(&mut self) -> SharedLog {
        if let Some(l) = &self.log {
            return l.clone();
        }
        let file = self.files.as_ref().map(|d| d.file(log::FILE));
        let options = LogOptions {
            on_error: self.on_error.clone(),
            background: self.background.clone(),
            writer: self.writer.clone(),
            opened: self.opened.clone(),
            unkept: match self.unkept.clone() {
                Some(u) => Box::new(move || u()),
                None => Box::new(|| {}),
            },
            ..LogOptions::default()
        };
        let shared = Arc::new(Mutex::new(LearnLog::new(file, self.clock.clone(), options)));
        let control = self.control_of(shared.clone());
        {
            let mut l = locked(&shared);
            if control.resume_drop() {
                control.finish_drop();
            }
            l.open();
            self.upgraded(&mut l);
            l.listener = Some(self.recorder(None));
            control.attach(&mut l);
            if let Some(f) = self.on_open.as_mut() {
                f(&mut l);
            }
        }
        self.habits = Some(Arc::new(LogHabits::new(shared.clone(), self.on_error.clone())));
        self.control = Some(control);
        self.log = Some(shared.clone());
        shared
    }

    // `control`: the user's acts, the older builds' files and the record's set-aside copies cleared with it
    fn control_of(&self, shared: SharedLog) -> LearningControl {
        let on_error = self.on_error.clone();
        let mut control =
            LearningControl::new(move || shared.clone(), self.clock.clone()).on_error(move |e| on_error(e));
        let legacy = self.legacy_files.clone();
        match self.files.clone() {
            Some(dir) => {
                let aside = dir.clone();
                control = control.legacy(move |all| retired(&*dir, all, &legacy)).copies(move || kept_aside(&*aside));
            }
            None => control = control.legacy(move |_| legacy.clone()),
        }
        control
    }

    // what every change tells beside the model's own listener: forgotten texts, commits
    fn recorder(&self, mut inner: Option<log::Listener>) -> log::Listener {
        let (queue, committed) = (self.forgotten.clone(), self.committed.clone());
        Box::new(move |c: &Changes| {
            if let Some(f) = inner.as_mut() {
                f(c);
            }
            locked(&queue).extend(c.forgotten.iter().cloned());
            if !c.commits.is_empty() {
                committed.store(true, Ordering::SeqCst);
            }
        })
    }

    /// `openHabits`: the record's, opened first.
    pub fn habits(&mut self) -> Arc<LogHabits> {
        self.log();
        self.habits.clone().expect("opened with the log")
    }

    /// `habitsNow`: none while the user turns them off.
    pub fn habits_now(&mut self) -> Arc<dyn Habits> {
        if self.use_habits { self.habits() } else { Arc::new(Off) }
    }

    pub fn control(&mut self) -> &mut LearningControl {
        self.log();
        self.control.as_mut().expect("opened with the log")
    }

    /// The controls lent out for an act that may reach the learner again (a block unpins).
    pub fn take_control(&mut self) -> LearningControl {
        self.log();
        self.control.take().expect("not lent twice")
    }

    pub fn put_control(&mut self, control: LearningControl) {
        self.control = Some(control);
    }

    /// `attach`: a new model's words and counts are the record's, its listener chained so a forgotten text leaves
    /// the added words too; the model told which predictions the user turned off.
    pub fn attach(&mut self, model: &mut UserModel) {
        let log = self.log();
        model.set_predictions_off(prediction_off(log));
    }

    /// Chains the record's listener (set by `UserSide::learning`) with the lexicon's queue of forgotten texts.
    pub fn chain_listener(&mut self) {
        let log = self.log();
        let mut l = locked(&log);
        let inner = l.listener.take();
        l.listener = Some(self.recorder(inner));
    }

    /// The texts forgotten since last asked.
    pub fn take_forgotten(&self) -> Vec<Text> {
        std::mem::take(&mut *locked(&self.forgotten))
    }

    /// Whether anything was committed since last asked.
    pub fn take_committed(&self) -> bool {
        self.committed.swap(false, Ordering::SeqCst)
    }

    /// `unpinEverywhere`: blocked texts unpinned under every code, the block wins.
    pub fn unpin_everywhere(&mut self, texts: &[Text]) {
        let texts: HashSet<&Text> = texts.iter().collect();
        let log = self.log();
        let pins: Vec<_> = {
            let l = locked(&log);
            l.state()
                .pins
                .iter()
                .filter(|(_, w)| texts.contains(&w.text))
                .map(|(c, w)| (c.clone(), w.clone()))
                .collect()
        };
        let habits = self.habits();
        for (code, words) in pins {
            habits.pin(&code, &words.text, &words.reading, false);
        }
    }

    /// Whether the record was opened: a field's start settles counts only then.
    pub fn is_open(&self) -> bool {
        self.log.is_some()
    }

    /// `own`: makes words the user's own where not yet, an export's count as today's uses where none: how many were
    /// new.
    pub fn own(&mut self, words: &[(Entry, f32)]) -> usize {
        let log = self.log();
        let mut l = locked(&log);
        let state = l.state();
        let mut rows = Vec::new();
        let mut owned = 0;
        let mut seen: HashSet<&Text> = HashSet::new();
        for (e, count) in words {
            if !seen.insert(&e.text) || state.mine.contains_key(&e.text) {
                continue;
            }
            let reading = e.spelled();
            let value = Mine {
                reading: reading.clone(),
                how: Mine::TAKEN_IN,
                since: state.day,
                since_seq: state.next_seq + owned as i64,
                last_used_day: state.day,
                last_used_local_day: state.local_day,
                last_by: 0,
            };
            owned += 1;
            rows.push(LearnRecord::MineRow { text: e.text.clone(), value });
            let used = state.word_uses.get(&e.text).and_then(|r| r.get(&reading)).is_some();
            if *count > 0.0 && !used {
                let uses = DayCounts::of(&[(state.day, crate::user::dictionary_compiler::java_round(*count).max(1))]);
                rows.push(LearnRecord::WordUseRow { text: e.text.clone(), reading, uses, last: 0 });
            }
        }
        let taken = l.absorb_most(&rows);
        rows[..taken].iter().filter(|r| matches!(r, LearnRecord::MineRow { .. })).count()
    }

    /// `close`: reopened at its next use.
    pub fn close(&mut self) {
        if let Some(l) = self.log.take() {
            locked(&l).close();
        }
        self.habits = None;
        self.control = None;
        self.english = None;
    }
}

/// `predictionOff`: whether the user turned predictions off after [prev], as the record says now.
pub fn prediction_off(log: SharedLog) -> crate::user::model::PredictionsOff {
    Box::new(move |prev: &[u16], next: &[u16]| {
        locked(&log).state().no_predict.contains(&(prev.to_vec(), next.to_vec()))
    })
}

// `retired`: a table's 0.4 log only with a clear of everything or once read into the record
fn retired(dir: &dyn UserFiles, all: bool, legacy: &Files) -> Files {
    let tables: Vec<Arc<dyn LogFile>> = if all || dir.file(TABLE_LOGS_READ).taken() {
        im::TABLES.iter().map(|t| dir.file(&format!("{}.user", t.trim_start_matches("engine-")))).collect()
    } else {
        Vec::new()
    };
    let mut files = learning_control::retired(dir, &tables);
    files.extend(legacy.iter().cloned());
    files
}

// `keptAside`: the record's whole set-aside copies, by the name a clear renames from
fn kept_aside(dir: &dyn UserFiles) -> Files {
    let mut names: Vec<String> = Vec::new();
    for f in dir.files() {
        let name = f.strip_suffix(CLEARED).unwrap_or(&f).to_string();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names.into_iter().filter(|n| is_aside(log::FILE, n)).map(|n| dir.file(&n)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::learn::clock::SystemClock;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn learning_that_reaches_no_disk_is_told_once_per_record() {
        let told = Arc::new(AtomicUsize::new(0));
        let t = told.clone();
        let mut learner = Learner::new(None, Arc::new(SystemClock { offset: 0 }), Arc::new(|_| {}));
        learner.unkept = Some(Arc::new(move || {
            t.fetch_add(1, Ordering::SeqCst);
        }));
        let log = learner.log();
        locked(&log).add_english(&crate::text::u16s("hello"), true);
        locked(&log).add_english(&crate::text::u16s("world"), true);
        assert_eq!(told.load(Ordering::SeqCst), 1);
    }
}
