// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What keeps the user's learning beyond typing (`LearningFacade`'s backups, `StashIntake.kt`): learning backups made
//! every few typing days and on request, listed and merged on restore; learning a settings restore left while the
//! engine was stopped, taken in at the start.

use super::engines::Engines;
use super::learner::{Learner, OnError, locked};
use super::lexicon::{Lexicon, apostrophed, spaced};
use super::word_import::ImportBatch;
use super::{UserWord, UserWordKind};
use crate::learn::LearnLog;
use crate::learn::backup::backup_control::PutFn;
use crate::learn::backup::backup_control::{BackupControl, LearningBackups};
use crate::learn::backup::backup_merge;
use crate::learn::backup::backups::{self, Backups};
use crate::learn::backup::learn_backup::{AddressData, Backup, ListedWord};
use crate::learn::backup::restore_stash;
use crate::learn::clock::LearnClock;
use crate::learn::control::backup_ops::{BackupOp, BackupResult};
use crate::learn::control::learning_control::Files;
use crate::learn::log::{self, Opened};
use crate::learn::records::FORMAT;
use crate::platform::{LogFile, UserFiles};
use crate::store::{Executor, Writer, check_whole};
use crate::text::lossy;
use crate::user::backup_lists::BackupLists;
use std::cell::{Cell, RefCell};
use std::io;
use std::rc::Rc;
use std::sync::Arc;

/// `MAX_STASH`: larger stashes are set aside unread.
const MAX_STASH: u64 = 256 << 20;

/// What [Engines] start with beyond their data (`Engines`' constructor's `installFile`, `appVersion`, `legacyFiles`,
/// `background`, `simplifier`, `addresses`, `putAddresses`, `unkept`).
#[derive(Default)]
pub struct Start {
    /// Traditional to simplified as learning reads it, asked once at first need; none: text read as it is.
    pub simplifier: Option<super::factory::MakeSimplifier>,
    /// The address bar's learning, carried by backups as is.
    pub addresses: Option<Box<dyn Fn() -> Option<AddressData>>>,
    /// A backup's address book merged into the app's (true) or replacing it (false).
    pub put_addresses: Option<Box<PutFn<'static, AddressData>>>,
    /// Told once per record opened when learning first fails to reach disk.
    pub unkept: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Where this install's id lives, outside backups; none means a new install each start.
    pub install_file: Option<Arc<dyn LogFile>>,
    /// Named in backups.
    pub app_version: String,
    /// libime's own learning files, an older build's: deleted with what the clears clear.
    pub legacy_files: Files,
    /// Where compactions and due backups run; in place without.
    pub background: Option<Arc<dyn Executor>>,
    /// Whether [restore_stash::BROUGHT] is kept, for a host that holds only so many imported words.
    pub notes_restored: bool,
    /// Where what typing learns is written, so no key waits for the disk; in place without.
    pub writer: Option<Arc<dyn Writer>>,
    /// Where a table's index of the merged dictionaries is built (`warmUps`); in place without. Not waited for at
    /// close: a build then stops, writing nothing more.
    pub warm_ups: Option<Arc<dyn Executor>>,
}

/// The backups and what asks the sessions to be remade after one of their acts.
#[derive(Default)]
pub struct Upkeep<'d> {
    backups: Option<BackupControl<'d>>,
    // a restore rewrote the record or the lists: every session remade once the act is done
    drop_asked: Rc<Cell<bool>>,
    // [Start::notes_restored]
    notes_restored: bool,
    pub(super) latin: super::latin_sync::LatinSync,
}

impl<'d> Engines<'d> {
    /// `Engines`' start: the backups set up over this install's id, then learning a settings restore left taken in.
    pub fn started(mut self, start: Start) -> Self {
        let (learner, lexicon) = (self.parts.learner.clone(), self.parts.lexicon.clone());
        let (files, on_error, clock) = {
            let mut l = learner.borrow_mut();
            l.legacy_files = start.legacy_files;
            l.background = start.background.clone();
            l.writer = start.writer.clone();
            l.unkept = start.unkept;
            (l.files().cloned(), l.on_error().clone(), l.clock().clone())
        };
        self.upkeep.notes_restored = start.notes_restored;
        let dir = files.as_ref().map(|d| d.dir(backups::DIR));
        let id = backups::install_id(start.install_file.as_deref(), &|e| on_error(e));
        let made = Backups::new(dir, id, on_error.clone(), start.background, clock.clone());
        let drop = self.upkeep.drop_asked.clone();
        let mut control = control(made, clock, &start.app_version, learner.clone(), lexicon, files.clone(), drop);
        if let Some(dir) = files.clone() {
            control = control.log_bytes(log_bytes(dir, start.writer, learner.borrow().opened.clone()));
        }
        if let (Some(get), Some(put)) = (start.addresses, start.put_addresses) {
            control = control.addresses(get, put);
        }
        if let Some(shelf) = self.parts.assets.shelf() {
            shelf.keep_on(start.warm_ups.clone());
        }
        self.parts.tables.set_warm_ups(start.warm_ups);
        self.parts.assets.simplified.set(start.simplifier);
        let s = self.parts.assets.simplified.clone();
        self.voice = super::voice::VoiceGlue::simplified_by(Box::new(move |t| s.get().simplify(t)));
        let errors = on_error.clone();
        learner.borrow_mut().on_open = Some(Box::new(move |l: &mut LearnLog| {
            if let Err(e) = claim(id, l) {
                errors(e);
            }
        }));
        // before anything is typed here: a 退回 another engine left is finished from the disk
        let reverted = control.finish_left_revert().unwrap_or_else(|e| {
            on_error(e);
            true
        });
        self.upkeep.backups = Some(control);
        if reverted {
            self.dropped_if_asked();
        }
        self.finish_clear();
        self.take_waiting();
        self
    }

    /// Learning a settings restore left taken in: at the start, and once the settings restored with it are told where
    /// it waits for them.
    pub(super) fn take_waiting(&mut self) {
        let (files, on_error) = {
            let l = self.parts.learner.borrow();
            (l.files().cloned(), l.on_error().clone())
        };
        if let Some(dir) = files {
            self.take_stashes(&*dir, &on_error);
        }
    }

    /// A backup op through the management door.
    pub(super) fn backup(&mut self, op: &BackupOp) -> BackupResult {
        let Some(control) = &self.upkeep.backups else { return BackupResult { ok: false, ..BackupResult::default() } };
        let result = control.run(op);
        self.dropped_if_asked();
        // the batches' ids given anew
        if matches!(op, BackupOp::Revert)
            && result.ok
            && let Some(files) = self.parts.learner.borrow().files()
        {
            restore_stash::forget_brought(&**files);
        }
        result
    }

    /// The backups' part in a clear: those holding what it clears deleted first.
    pub(super) fn backups_invalidate(&self, from_minute: i32) {
        if let Some(c) = &self.upkeep.backups {
            c.invalidate(from_minute);
        }
    }

    /// And a fresh one saved after, even if the clear failed.
    pub(super) fn backups_save_if_on(&self) {
        if let Some(c) = &self.upkeep.backups {
            c.save_if_on();
        }
    }

    /// `afterCommit`: an automatic backup if one is due, once a call committed.
    pub(super) fn backup_if_due(&mut self) {
        if !self.parts.learner.borrow().take_committed() {
            return;
        }
        if let Some(c) = &self.upkeep.backups
            && let Err(e) = c.after_commit()
        {
            (self.parts.learner.borrow().on_error())(e);
        }
    }

    fn dropped_if_asked(&mut self) {
        if self.upkeep.drop_asked.replace(false) {
            self.drop_sessions();
        }
        self.forgotten();
    }

    // `StashIntake.takeAll`: each merged as of the time it was left and removed; an unreadable one set aside
    fn take_stashes(&mut self, user_dir: &dyn UserFiles, on_error: &OnError) {
        let root = user_dir.dir(restore_stash::DIR);
        if !root.exists() {
            return;
        }
        for (dir, time) in restore_stash::pending(&*root) {
            // one not merged (disk): it and later ones wait for the next start, in order
            if !self.take(user_dir, &*dir, time, on_error) {
                return;
            }
        }
        if root.files().is_empty() && root.dirs().is_empty() {
            root.delete();
        }
    }

    // `take`: false if left for the next start
    fn take(&mut self, user_dir: &dyn UserFiles, dir: &dyn UserFiles, time: i64, on_error: &OnError) -> bool {
        let unreadable = |e: io::Error| {
            on_error(io::Error::new(
                e.kind(),
                restore_stash::Unreadable(format!("a restored backup's learning does not read: set aside: {e}")),
            ));
            restore_stash::set_aside(user_dir, dir);
            true
        };
        // far beyond a heavy user's learning: never read whole at every start
        if dir.size() > MAX_STASH {
            return unreadable(io::Error::other(format!("{} too large", dir.path())));
        }
        let backup: Backup = match restore_stash::read(dir, &BackupLists, &|e| on_error(e)) {
            Ok(b) => b,
            Err(e) => return unreadable(e),
        };
        let had = self.import_batches();
        let line = |b: &ImportBatch| restore_stash::brings(b.local_day, b.count, &b.file);
        let killed = self.upkeep.notes_restored.then(|| {
            let lines = backup.state.imports.batches();
            let lines = lines.iter().map(|b| restore_stash::brings(b.local_day, b.count, &b.file));
            let had: Vec<String> = had.iter().map(line).collect();
            restore_stash::begin(user_dir, time, lines.filter(|l| !had.contains(l))).unwrap_or_else(|e| {
                on_error(e);
                Vec::new()
            })
        });
        let Some(control) = &self.upkeep.backups else { return false };
        // a 退回恢复前 copy from an earlier killed try is kept: it is the phone's prior state
        let merged = control.restore(backup, Some(time)).and_then(|_| match control.backups.unsaved_restore() {
            Some(_) => Err(io::Error::other("not all of it on the disk")),
            None => Ok(()),
        });
        self.dropped_if_asked();
        if let Some(killed) = killed {
            let now = self.import_batches();
            // the user's own may read the same: then neither
            let alone = |b: &ImportBatch| now.iter().filter(|o| line(o) == line(b)).count() == 1;
            let brought = |b: &&ImportBatch| !had.iter().any(|h| h.id == b.id) || killed.contains(&line(b)) && alone(b);
            // merged but not saved too: it is the phone's as it is typed with
            let rows = now.iter().filter(brought).map(|b| restore_stash::noted(b.id, b.local_day, &lossy(&b.file)));
            if let Err(e) = restore_stash::note(user_dir, rows.collect()) {
                on_error(e);
            }
        }
        if let Err(e) = merged {
            on_error(io::Error::new(e.kind(), format!("a restored backup's learning not merged yet: {e}")));
            return false;
        }
        dir.delete_all();
        true
    }
}

// `BackupControl.claim` for the record as it opens, by the id alone: the hook outlives no engine
fn claim(id: i64, log: &mut LearnLog) -> io::Result<()> {
    if id == 0 || !log.on_disk() || backup_merge::origins(log.state())?.contains_key(&id) {
        return Ok(());
    }
    log.event(|_, _| backup_merge::lineage(id));
    Ok(())
}

// `LearningFacade.backups`: the control over the engine's record and lists
fn control<'d>(
    made: Backups,
    clock: Arc<dyn LearnClock>,
    version: &str,
    learner: Rc<RefCell<Learner>>,
    lexicon: Rc<RefCell<Lexicon<'d>>>,
    files: Option<Arc<dyn UserFiles>>,
    drop: Rc<Cell<bool>>,
) -> BackupControl<'d> {
    let (l1, l2, l3, l4) = (learner.clone(), learner.clone(), learner.clone(), learner.clone());
    let (l5, l6, l7, l8) = (learner.clone(), learner.clone(), learner.clone(), learner.clone());
    let (l9, l10) = (learner.clone(), learner);
    let (x1, x2, x3, x4, x5, x6) =
        (lexicon.clone(), lexicon.clone(), lexicon.clone(), lexicon.clone(), lexicon.clone(), lexicon.clone());
    let (x7, x8) = (lexicon.clone(), lexicon);
    let (d1, d2, d3, d4) = (drop.clone(), drop.clone(), drop.clone(), drop);
    let record = files.clone();
    BackupControl::new(
        made,
        clock,
        crate::text::u16s(version),
        move |f| {
            let log = l1.borrow_mut().log();
            f(locked(&log).state());
        },
        move || {
            let mut learner = l2.borrow_mut();
            let mut lexicon = x1.borrow_mut();
            (
                listed(&mut lexicon, &mut learner, UserWordKind::Added),
                listed(&mut lexicon, &mut learner, UserWordKind::Blocked),
            )
        },
        move |transform| rewrite(&l3, record.as_deref(), &d1, transform),
        move |added, blocked| {
            let pairs = |w: &[ListedWord]| -> Vec<(String, String)> {
                w.iter().map(|w| (lossy(&w.text), lossy(&w.code))).collect()
            };
            x2.borrow_mut().add_listed(&pairs(added), &pairs(blocked));
            d2.set(true);
        },
        move |added, blocked| {
            let words = |words: &[ListedWord], kind| -> Vec<UserWord> {
                words.iter().map(|w| UserWord::new(w.text.clone(), spaced(&w.code), kind)).collect()
            };
            let mut lexicon = x3.borrow_mut();
            lexicon.unlist(&words(added, UserWordKind::Added));
            lexicon.remove_words(&words(blocked, UserWordKind::Blocked), &mut l4.borrow_mut());
            d3.set(true);
        },
        move |lines| {
            let lines: Vec<String> = lines.iter().map(|l| lossy(l)).collect();
            let (_, dropped) = super::word_import::import(&mut x4.borrow_mut(), &mut l5.borrow_mut(), &lines, "");
            if dropped {
                d4.set(true);
            }
            Ok(())
        },
        BackupLists,
    )
    .old_order(move || l8.borrow().old_order())
    .order_changed(
        move |theirs| l9.borrow_mut().order_changed_by(theirs),
        move |ims| l10.borrow_mut().order_changed(ims),
    )
    .voice_always(
        move || x5.borrow().voice_always().iter().map(|t| crate::text::u16s(t)).collect(),
        move |texts, merge| {
            let texts: Vec<String> = texts.iter().map(|t| lossy(t)).collect();
            x6.borrow_mut().put_voice_always(&texts, merge);
        },
    )
    .on_disk(
        move || {
            let log = l6.borrow_mut().log();
            let read = locked(&log).read_whole();
            read && x7.borrow_mut().lists_read()
        },
        move || {
            let log = l7.borrow_mut().log();
            let lists = x8.borrow_mut().save_lists();
            let log = locked(&log);
            lists && log.saving() && log.unwritten() == 0
        },
    )
}

// the record for a backup, once [writer] wrote what was learned before it, with what the disk refused
fn log_bytes(
    dir: Arc<dyn UserFiles>,
    writer: Option<Arc<dyn Writer>>,
    opened: Arc<Opened>,
) -> impl Fn() -> io::Result<Option<Vec<u8>>> + Send + Sync + 'static {
    move || {
        if writer.as_ref().is_some_and(|w| !w.settle(log::SETTLE)) {
            return Err(log::unanswered());
        }
        if let Some(log) = opened.history() {
            return log.map(Some);
        }
        let file = dir.file(log::FILE);
        if !file.exists() {
            return Ok(None);
        }
        let log = file.read()?;
        check_whole(&*file, FORMAT, &log).map(|_| Some(log))
    }
}

// `listed`: a list as backups keep it, syllables apostrophed
fn listed(lexicon: &mut Lexicon, learner: &mut Learner, kind: UserWordKind) -> Vec<ListedWord> {
    lexicon
        .user_words(kind, learner)
        .into_iter()
        .map(|w| ListedWord { text: w.text.clone(), code: apostrophed(&w.pinyin) })
        .collect()
}

// `rewriteLearning`: the record rewritten and sessions remade; a record that never opened learns in memory, where a
// rewrite would not last: an error then. The file is compared with what [transform] wrote
fn rewrite(
    learner: &RefCell<Learner>,
    files: Option<&dyn UserFiles>,
    drop: &Cell<bool>,
    transform: &mut dyn FnMut(&[u8], &mut Vec<u8>) -> bool,
) -> io::Result<bool> {
    let log = learner.borrow_mut().log();
    let mut wrote: Option<Vec<u8>> = None;
    let done = locked(&log).rewrite_whole(&mut |old: &[u8], out: &mut Vec<u8>| {
        let mut bytes = Vec::new();
        let ok = transform(old, &mut bytes);
        if ok {
            out.extend_from_slice(&bytes);
            wrote = Some(bytes);
        }
        ok
    })?;
    if !done {
        return Ok(false);
    }
    drop.set(true);
    let Some(dir) = files else { return Ok(true) };
    let file = dir.file(log::FILE);
    if !file.exists() || file.read().ok() != wrote {
        return Err(io::Error::other("the learning record is not open: learned in memory alone"));
    }
    Ok(true)
}
