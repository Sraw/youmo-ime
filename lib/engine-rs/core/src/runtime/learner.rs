// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The learning record and the habits switch (`LearningFacade.kt`): sole holder of `learn.log`, opened at first use
//! since opening writes; the user's acts on it ([LearningControl]) and what its changes tell the user's words.

use crate::english::EnglishUser;
use crate::learn::clock::LearnClock;
use crate::learn::control::LearningControl;
use crate::learn::control::learning_control::SharedLog;
use crate::learn::log::{self, LearnLog, LogOptions};
use crate::learn::{Changes, Habits, LogHabits, Off};
use crate::platform::UserFiles;
use crate::text::Text;
use crate::user::UserModel;
use std::io;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard};

/// Where errors go: told, never thrown.
pub type OnError = Arc<dyn Fn(io::Error) + Send + Sync>;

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
    english: Option<Rc<EnglishUser>>,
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
            english: None,
        }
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
        let options = LogOptions { on_error: self.on_error.clone(), ..LogOptions::default() };
        let shared = Arc::new(Mutex::new(LearnLog::new(file, self.clock.clone(), options)));
        let for_control = shared.clone();
        let on_error = self.on_error.clone();
        let control =
            LearningControl::new(move || for_control.clone(), self.clock.clone()).on_error(move |e| on_error(e));
        {
            let mut l = locked(&shared);
            if control.resume_drop() {
                control.finish_drop();
            }
            l.open();
            control.attach(&mut l);
        }
        self.habits = Some(Arc::new(LogHabits::new(shared.clone(), self.on_error.clone())));
        self.control = Some(control);
        self.log = Some(shared.clone());
        shared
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
        let mut inner = l.listener.take();
        let queue = self.forgotten.clone();
        l.listener = Some(Box::new(move |c: &Changes| {
            if let Some(f) = inner.as_mut() {
                f(c);
            }
            locked(&queue).extend(c.forgotten.iter().cloned());
        }));
    }

    /// The texts forgotten since last asked.
    pub fn take_forgotten(&self) -> Vec<Text> {
        std::mem::take(&mut *locked(&self.forgotten))
    }

    /// `unpinEverywhere`: blocked texts unpinned under every code, the block wins.
    pub fn unpin_everywhere(&mut self, texts: &[Text]) {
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
}

/// `predictionOff`: whether the user turned predictions off after [prev], as the record says now.
pub fn prediction_off(log: SharedLog) -> crate::user::model::PredictionsOff {
    Box::new(move |prev: &[u16], next: &[u16]| {
        locked(&log).state().no_predict.contains(&(prev.to_vec(), next.to_vec()))
    })
}
