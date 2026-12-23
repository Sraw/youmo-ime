// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Restores and makes learning backups over the engine's state and lists (`BackupControl`). A restore merges
//! ([backup_merge]) after saving the phone's learning to disk for 退回恢复前, transforming the log as on disk (not
//! the state) so what is written is what a restart reads.

use super::backup_merge;
use super::backups::{Backups, REVERT_LISTS, REVERTING};
use super::learn_backup::{self, AddressData, Backup, BackupHead, ListedWord};
use crate::learn::LearnLog;
use crate::learn::clock::{LearnClock, MINUTE};
use crate::learn::control::backup_ops::{BackupOp, BackupResult};
use crate::learn::record::{Head, LearnRecord};
use crate::learn::state::LearnState;
use crate::text::Text;
use std::cell::Cell;
use std::collections::HashSet;
use std::io;
use std::sync::Arc;

// enough of a file to tell an export from another list
const EXPORT_HEAD: usize = 4096;

/// The backups' part in a clear (`LearningOps.Backups`): [invalidate](Self::invalidate) those saved at or after a
/// minute (`ALL`: all of this install's) before the rewrite, [save_if_on](Self::save_if_on) a fresh one after.
pub trait LearningBackups {
    fn invalidate(&self, from_minute: i32);
    fn save_if_on(&self);
}

/// The word lists' text, from the user model's word list files (`WordLists.decode`, `WordListFiles.isUserExport`),
/// whose port is not this one's.
pub trait WordListText: Send + Sync {
    /// Whether [head], a file's first bytes, is the user dictionary's export.
    fn is_user_export(&self, head: &[u8]) -> bool;
    /// A word list's lines, as others write theirs (UTF-8, UTF-16 by BOM, else GB18030), split as Kotlin's `lines`.
    fn decode_lines(&self, bytes: &[u8]) -> Vec<Text>;
}

/// Hands the learning's state to a reader (`state`).
pub type StateFn<'a> = dyn Fn(&mut dyn FnMut(&LearnState)) + 'a;
/// The learning rewritten whole as a transform makes it from the log's bytes (`rewrite`): false, nothing written.
pub type RewriteFn<'a> = dyn Fn(&mut dyn FnMut(&[u8], &mut Vec<u8>) -> bool) -> io::Result<bool> + 'a;
/// The added and the blocked words.
pub type ListsFn<'a> = dyn Fn() -> (Vec<ListedWord>, Vec<ListedWord>) + 'a;
pub type PutListsFn<'a> = dyn Fn(&[ListedWord], &[ListedWord]) + 'a;
/// The log as on disk, read off the keyboard thread; None if there is none.
pub type LogBytesFn = dyn Fn() -> io::Result<Option<Vec<u8>>> + Send + Sync;
/// Address data or texts put in, merged (true) or as the only ones (false).
pub type PutFn<'a, T> = dyn Fn(&T, bool) + 'a;
/// Every table's kind, and those 0.7.3's 调频 was on for with the shortest code it sorted, as the settings restored
/// before the learning have it (a backup's old firsts move by it): None while the user's settings are not told.
pub type OldOrderFn<'a> = dyn Fn() -> (Vec<Text>, Option<Vec<(Text, i32)>>) + 'a;

/// The input methods whose order changes for the user of an old backup's record, those still untold with them; none where it adds none.
pub type OrderChangedFn<'a> = dyn Fn(&LearnState) -> Vec<String> + 'a;

/// Restores and makes learning backups (`BackupControl`); its callbacks run on the owner's thread, only the log's
/// read goes to the background.
pub struct BackupControl<'a> {
    pub backups: Backups,
    clock: Arc<dyn LearnClock>,
    version: Text,
    state: Box<StateFn<'a>>,
    lists: Box<ListsFn<'a>>,
    rewrite: Box<RewriteFn<'a>>,
    add_lists: Box<PutListsFn<'a>>,
    remove_lists: Box<PutListsFn<'a>>,
    import_lines: Box<dyn Fn(Vec<Text>) -> io::Result<()> + 'a>,
    words: Box<dyn WordListText>,
    log_bytes: Option<Arc<LogBytesFn>>,
    addresses: Box<dyn Fn() -> Option<AddressData> + 'a>,
    /// Merge (true) or replace (false, 退回恢复前) the app's address book.
    put_addresses: Box<PutFn<'a, AddressData>>,
    /// The added words voice always puts in, in their order.
    voice_always: Box<dyn Fn() -> Vec<Text> + 'a>,
    /// Marked on top (true) or as the only ones (false, 退回恢复前).
    put_voice_always: Box<PutFn<'a, [Text]>>,
    old_order: Box<OldOrderFn<'a>>,
    order_changed_by: Box<OrderChangedFn<'a>>,
    /// Those are to be told so; whom it was before, put back where nothing is restored.
    order_changed: Box<dyn Fn(Vec<String>) -> Vec<String> + 'a>,
    /// Whether the lists and the record were read: else a copy would hold them as empty, and going back to it lose
    /// them.
    read: Box<dyn Fn() -> bool + 'a>,
    /// Writes again what the disk refused; whether the lists and the record are all on it.
    saved: Box<dyn Fn() -> bool + 'a>,
    /// Whether what is unsaved of a restore or 退回 is all in this engine's memory, so writing is all that is left of it.
    left: Cell<bool>,
    /// Whether the 退回 under way was carried out in this engine's memory: a restore's `left` beside a plan it did not
    /// carry out (one given up whose plan was not deleted) is not that.
    reverted: Cell<bool>,
}

/// The pre-restore copy as a restore finds it, put back where nothing is restored.
struct Before {
    copy: Option<Vec<u8>>,
    stashes: Vec<i64>,
    unsaved: Option<String>,
}

impl<'a> BackupControl<'a> {
    pub fn new(
        backups: Backups,
        clock: Arc<dyn LearnClock>,
        version: Text,
        state: impl Fn(&mut dyn FnMut(&LearnState)) + 'a,
        lists: impl Fn() -> (Vec<ListedWord>, Vec<ListedWord>) + 'a,
        rewrite: impl Fn(&mut dyn FnMut(&[u8], &mut Vec<u8>) -> bool) -> io::Result<bool> + 'a,
        add_lists: impl Fn(&[ListedWord], &[ListedWord]) + 'a,
        remove_lists: impl Fn(&[ListedWord], &[ListedWord]) + 'a,
        import_lines: impl Fn(Vec<Text>) -> io::Result<()> + 'a,
        words: impl WordListText + 'static,
    ) -> Self {
        BackupControl {
            backups,
            clock,
            version,
            state: Box::new(state),
            lists: Box::new(lists),
            rewrite: Box::new(rewrite),
            add_lists: Box::new(add_lists),
            remove_lists: Box::new(remove_lists),
            import_lines: Box::new(import_lines),
            words: Box::new(words),
            log_bytes: None,
            addresses: Box::new(|| None),
            put_addresses: Box::new(|_, _| {}),
            voice_always: Box::new(Vec::new),
            put_voice_always: Box::new(|_, _| {}),
            old_order: Box::new(|| (Vec::new(), Some(Vec::new()))),
            order_changed_by: Box::new(|_| Vec::new()),
            order_changed: Box::new(|_| Vec::new()),
            read: Box::new(|| true),
            saved: Box::new(|| true),
            left: Cell::new(false),
            reverted: Cell::new(false),
        }
    }

    pub fn on_disk(mut self, read: impl Fn() -> bool + 'a, saved: impl Fn() -> bool + 'a) -> Self {
        self.read = Box::new(read);
        self.saved = Box::new(saved);
        self
    }

    fn check_read(&self) -> io::Result<()> {
        if (self.read)() { Ok(()) } else { Err(io::Error::other("the user's words did not read")) }
    }

    fn before(&self) -> io::Result<Before> {
        Ok(Before {
            copy: self.backups.before_restore()?,
            stashes: self.backups.before_restore_stashes(),
            unsaved: self.backups.unsaved_restore(),
        })
    }

    // nothing restored: the old 退回恢复前 target again, [copied] over or not
    fn put_back(&self, before: &Before, copied: bool) -> io::Result<()> {
        let Some(copy) = &before.copy else { return self.backups.drop_before_restore() };
        if copied {
            self.backups.save_before_restore(copy)?;
        }
        self.backups.set_before_restore_stashes(&before.stashes);
        self.backups.set_unsaved_restore(before.unsaved.as_deref())
    }

    /// The copy a restore [of] a backup goes back to, on disk and marked unsaved; whether it was made now. One kept
    /// from an earlier try is the phone before that: made by a try of [of] not all saved with nothing typed since, or
    /// at or after [since] likewise. Typed since, going back to it would lose that: the half-done merge is then kept.
    fn copy_for(&self, of: &str, since: Option<i64>, before: &Before) -> io::Result<bool> {
        let unsaved = before.unsaved.as_deref();
        let kept = unsaved == Some(of) && self.untyped_since_copy(i64::MIN)
            || since.is_some_and(|s| self.untyped_since_copy(s));
        if kept && since.is_none() {
            // no stash's alone any more
            self.backups.set_before_restore_stashes(&[]);
        }
        let marked =
            if kept { Ok(()) } else { self.backups.save_before_restore(&self.bytes(BackupHead::BEFORE_RESTORE)?) }
                .and_then(|_| if unsaved == Some(of) { Ok(()) } else { self.backups.set_unsaved_restore(Some(of)) });
        if let Err(e) = marked {
            _ = self.put_back(before, !kept);
            return Err(e);
        }
        Ok(!kept)
    }

    /// Done but for what the disk refused, which another try of it writes; once all of it is on the disk, a restore's
    /// mark goes, and a 退回恢复前's copy with it.
    fn settle(&self) -> io::Result<()> {
        if !(self.saved)() {
            return Ok(());
        }
        self.left.set(false);
        self.reverted.set(false);
        if matches!(self.backups.unsaved_restore().as_deref(), Some(REVERTING | REVERT_LISTS)) {
            return self.backups.drop_before_restore();
        }
        self.backups.set_unsaved_restore(None)
    }

    // left by the op just run: the pages' 没全存下
    fn pending(&self) -> bool {
        let left = self.backups.unsaved_restore().is_some();
        self.left.set(left);
        left
    }

    /// The log as on disk, for an automatic backup off the keyboard thread; without, made here from the state.
    pub fn log_bytes(mut self, read: impl Fn() -> io::Result<Option<Vec<u8>>> + Send + Sync + 'static) -> Self {
        self.log_bytes = Some(Arc::new(read));
        self
    }

    pub fn addresses(
        mut self,
        get: impl Fn() -> Option<AddressData> + 'a,
        put: impl Fn(&AddressData, bool) + 'a,
    ) -> Self {
        self.addresses = Box::new(get);
        self.put_addresses = Box::new(put);
        self
    }

    pub fn voice_always(mut self, get: impl Fn() -> Vec<Text> + 'a, put: impl Fn(&[Text], bool) + 'a) -> Self {
        self.voice_always = Box::new(get);
        self.put_voice_always = Box::new(put);
        self
    }

    pub fn old_order(mut self, get: impl Fn() -> (Vec<Text>, Option<Vec<(Text, i32)>>) + 'a) -> Self {
        self.old_order = Box::new(get);
        self
    }

    pub fn order_changed(
        mut self,
        by: impl Fn(&LearnState) -> Vec<String> + 'a,
        tell: impl Fn(Vec<String>) -> Vec<String> + 'a,
    ) -> Self {
        self.order_changed_by = Box::new(by);
        self.order_changed = Box::new(tell);
        self
    }

    fn with_state<R>(&self, read: impl FnOnce(&LearnState) -> R) -> R {
        let mut read = Some(read);
        let mut out = None;
        (self.state)(&mut |s| {
            if let Some(r) = read.take() {
                out = Some(r(s));
            }
        });
        out.expect("the learning's state")
    }

    /// Does [op]; an unreadable file or a failed disk is a result with `ok` false.
    pub fn run(&self, op: &BackupOp) -> BackupResult {
        let done = (|| -> io::Result<BackupResult> {
            Ok(match op {
                BackupOp::Kept => {
                    let can_revert = self.backups.has_before_restore();
                    BackupResult {
                        backups: self.backups.list(),
                        can_revert,
                        revert_time: can_revert.then(|| self.backups.before_restore_time().unwrap_or(0)),
                        ..BackupResult::default()
                    }
                }
                BackupOp::Delete(name) => BackupResult { ok: self.backups.delete(name), ..BackupResult::default() },
                BackupOp::Peek(bytes) => self.peek(bytes)?,
                BackupOp::Restore(bytes) => {
                    let head = self.restore_bytes(bytes)?;
                    BackupResult { head, pending: self.pending(), ..BackupResult::default() }
                }
                BackupOp::RestoreKept(name) => {
                    let bytes =
                        self.backups.read(name)?.ok_or_else(|| io::Error::other(format!("no backup {name}")))?;
                    let head = self.restore_bytes(&bytes)?;
                    BackupResult { head, pending: self.pending(), ..BackupResult::default() }
                }
                BackupOp::Revert => {
                    let ok = self.revert()?;
                    BackupResult { ok, pending: self.pending(), ..BackupResult::default() }
                }
                BackupOp::Copy => {
                    BackupResult { bytes: Some(self.bytes(BackupHead::SAVED)?), ..BackupResult::default() }
                }
                BackupOp::SetAuto(on) => {
                    self.backups.set_auto(*on);
                    BackupResult::default()
                }
            })
        })();
        done.unwrap_or_else(|e| BackupResult { ok: false, error: message(&e), ..BackupResult::default() })
    }

    fn peek(&self, bytes: &[u8]) -> io::Result<BackupResult> {
        if self.is_export(bytes) {
            return Ok(BackupResult::default());
        }
        let head = learn_backup::read(bytes)?.head;
        let own = self.is_own(head.as_ref());
        Ok(BackupResult { head, own, ..BackupResult::default() })
    }

    /// Marks [log]'s days as this install's, so a backup made by it is restored on the log's own day line, not
    /// shifted and counted twice (`claim`).
    pub fn claim(&self, log: &mut LearnLog) -> io::Result<()> {
        let id = self.backups.install_id();
        if id == 0 || !log.on_disk() || backup_merge::origins(log.state())?.contains_key(&id) {
            return Ok(());
        }
        log.event(|_, _| backup_merge::lineage(id));
        Ok(())
    }

    fn is_own(&self, head: Option<&BackupHead>) -> bool {
        let id = self.backups.install_id();
        head.is_some_and(|h| id != 0 && h.install_id == id)
    }

    // the user dictionary's export: restored by its import
    fn is_export(&self, bytes: &[u8]) -> bool {
        !learn_backup::is_backup(bytes) && self.words.is_user_export(&bytes[..bytes.len().min(EXPORT_HEAD)])
    }

    /// The phone's learning as a backup of [kind] (`bytes`).
    pub fn bytes(&self, kind: i32) -> io::Result<Vec<u8>> {
        self.check_read()?;
        let (added, blocked) = (self.lists)();
        let (book, always) = ((self.addresses)(), (self.voice_always)());
        let now = self.clock.now();
        self.with_state(|s| {
            backup_bytes(
                kind,
                s,
                &added,
                &blocked,
                now,
                book.as_ref(),
                &always,
                self.backups.install_id(),
                &self.version,
            )
        })
    }

    /// Merges in a backup, a bare log or the user dictionary's export; returns its head (`restore`).
    pub fn restore_bytes(&self, bytes: &[u8]) -> io::Result<Option<BackupHead>> {
        let of = learn_backup::origin(&[bytes]).to_string();
        if !self.is_export(bytes) {
            return self.merge(learn_backup::read(bytes)?, None, &of);
        }
        self.check_read()?;
        self.reverted_first()?;
        let before = self.before()?;
        let copied = self.copy_for(&of, None, &before)?;
        let lists = (self.lists)();
        // the log too: an import writes learning lines after its words
        let learned = self.with_state(|s| (s.id, s.version));
        let imported = (self.import_lines)(self.words.decode_lines(bytes));
        // nothing restored: keep the old 退回恢复前 target, unless a partial import must stay undoable
        if imported.is_err() && (self.lists)() == lists && self.with_state(|s| (s.id, s.version)) == learned {
            self.put_back(&before, copied)?;
        } else if imported.is_err() {
            // as Kotlin leaves it; the engine's own import does not fail
            self.backups.set_unsaved_restore(None)?;
        }
        imported?;
        self.settle()?;
        Ok(None)
    }

    /// Merges [backup] into the phone's learning, in an order a kill at any point leaves whole: copy for 退回恢复前 on
    /// disk, log rewritten, lists merged. A copy made at or after [since] with nothing learned since is from an
    /// earlier try of this restore, and kept (`restore`).
    pub fn restore(&self, backup: Backup, since: Option<i64>) -> io::Result<Option<BackupHead>> {
        self.merge(backup, since, &format!("{since:?}"))
    }

    // [of]: what names this backup in another try
    fn merge(&self, mut backup: Backup, since: Option<i64>, of: &str) -> io::Result<Option<BackupHead>> {
        // a phone not moved yet moves the backup's with its own, once it knows how; merged with one moved already, the
        // old firsts of the other would never move
        let (tables, kept) = (self.old_order)();
        let (moved, theirs) = (self.with_state(|s| s.firsts_moved), backup.state.firsts_moved);
        if kept.is_none() && moved != theirs {
            let old = |s: &LearnState| s.has_old_firsts(&tables);
            if old(&backup.state) || self.with_state(old) {
                return Err(io::Error::other("the tables' old order waits for the user's settings"));
            }
        }
        let mut order_changed = Vec::new();
        if moved && !theirs {
            order_changed = (self.order_changed_by)(&backup.state);
            backup.state.move_firsts(&tables, &kept.unwrap_or_default());
        }
        // a word deleted on the phone comes back from no backup, unless the user has it again; one the backup has added
        // by hand is the user's again with its list, uses and all
        let here: HashSet<Text> = (self.lists)().0.into_iter().map(|w| w.text).collect();
        let gone: Vec<Text> = self.with_state(|s| {
            let b = &backup.state;
            let again = |t: &Text| s.mine.contains_key(t) || here.contains(t) || !s.imports.places_of(t).is_empty();
            let tables: HashSet<&Text> = b.table_words.keys().map(|k| &k.2).collect();
            let added: HashSet<&Text> = backup.added.iter().map(|w| &w.text).collect();
            let learned = |t: &Text| {
                !b.imports.places_of(t).is_empty()
                    || b.word_uses.contains_key(t)
                    || b.runs.contains_key(t)
                    || b.pending.contains_key(t)
            };
            let theirs =
                |t: &&Text| b.mine.contains_key(*t) || tables.contains(*t) || !added.contains(*t) && learned(t);
            s.buried.iter().filter(|t| !again(t)).filter(theirs).cloned().collect()
        });
        for text in gone {
            backup.state.pins.retain(|_, w| w.text != text);
            // as of the backup's own last record: its head stays as it was
            let (minute, day) = (backup.state.last_minute, backup.state.day);
            backup.state.apply(&LearnRecord::Forget { minute, day, text, older: true, buries: true });
        }
        self.check_read()?;
        self.reverted_first()?;
        let before = self.before()?;
        let copy = self.copy_for(of, since, &before)?;
        let stashes = &before.stashes;
        // [since] is the stash's name; a copy kept that lists none may be from before another restore too
        if let Some(stash) = since.filter(|s| copy || !(stashes.is_empty() || stashes.contains(s))) {
            let others = if copy { &[][..] } else { stashes };
            self.backups.set_before_restore_stashes(&[others, &[stash]].concat());
        }
        let same = self.is_own(backup.head.as_ref());
        let minute = self.minute();
        let (added, blocked) = (self.lists)();
        let (add, block) = backup_merge::lists(&added, &blocked, &backup.added, &backup.blocked);
        // a backup's block of a word the phone added does not apply
        let blocks: HashSet<Text> = blocked.iter().chain(&block).map(|w| w.text.clone()).collect();
        let last_batch = self.with_state(|s| s.imports.last_id);
        // first, as the record is what says it was done: a kill between the two would leave the user untold
        let untold = (!order_changed.is_empty()).then(|| (self.order_changed)(order_changed));
        let mut failed = None;
        let rewritten = (self.rewrite)(&mut |log, out| {
            let (phone, kinds) = learn_backup::replay(log);
            match backup_merge::merge(&phone, &backup.state, backup.origin, same, minute, &blocks, last_batch) {
                Ok(merged) => {
                    learn_backup::write_log(out, &merged, &kinds);
                    true
                }
                Err(e) => {
                    failed = Some(e);
                    false
                }
            }
        });
        let written = matches!(rewritten, Ok(true)) && failed.is_none();
        if !written {
            if let Some(untold) = untold {
                (self.order_changed)(untold);
            }
            self.put_back(&before, copy)?;
        }
        rewritten?;
        if let Some(e) = failed {
            return Err(e);
        }
        if !written {
            return Err(io::Error::other("the learning was not written"));
        }
        if !add.is_empty() || !block.is_empty() {
            (self.add_lists)(&add, &block);
        }
        if !backup.voice_always.is_empty() {
            (self.put_voice_always)(&backup.voice_always, true);
        }
        // a backup without addresses: keep the phone's
        if let Some(a) = &backup.addresses {
            (self.put_addresses)(a, true);
        }
        self.settle()?;
        Ok(backup.head)
    }

    fn minute(&self) -> i32 {
        self.clock.now().div_euclid(MINUTE) as i32
    }

    fn untyped_since_copy(&self, since: i64) -> bool {
        let Some(made) = self.backups.before_restore_time().filter(|&m| m >= since) else { return false };
        // typed after it: not a copy of the phone now
        self.with_state(|s| s.last_minute <= (made.div_euclid(MINUTE) as i32).max(s.restored_minute))
    }

    /// 退回恢复前: restores lists and learning from the pre-restore copy, then deletes it once all is saved; typing day and
    /// seq stay the phone's so later backups are not in its future (`revert`). One under way is finished, from the disk
    /// where another engine left it.
    pub fn revert(&self) -> io::Result<bool> {
        self.check_read()?;
        let Some(bytes) = self.backups.before_restore()? else { return Ok(false) };
        if self.backups.revert_under_way() {
            if self.reverted.get() {
                // all done in memory: going over it again would undo what was added since
                self.settle()?;
                return Ok(true);
            }
            return self.finish_left_revert().map(|_| true);
        }
        // a new revert: an earlier one this engine carried out says nothing about it
        self.reverted.set(false);
        let copy = learn_backup::read(&bytes)?;
        let (added, blocked) = (self.lists)();
        let always = (self.voice_always)();
        let book = (self.addresses)();
        let head = BackupHead {
            time: self.clock.now(),
            day: 0,
            install_id: self.backups.install_id(),
            kind: BackupHead::BEFORE_RESTORE,
            version: self.version.clone(),
        };
        let plan = learn_backup::bytes(&head, &LearnState::new(), &added, &blocked, book.as_ref(), &always)?;
        self.backups.start_revert(&plan)?;
        let mut plan = Backup::new(None, LearnState::new(), added, blocked);
        plan.voice_always = always;
        plan.addresses = book;
        self.finish_revert(copy, plan).map(|_| true)
    }

    /// The 退回 under way, as an engine's start finds it left by another: done before anything is typed here, so its
    /// record going back again loses nothing. Not done where the lists or the record did not read; given up (deleting
    /// alone) where its plan or copy did not: left, a later finish would go back over what is typed by then, and
    /// restores wait on it. Whether one was under way.
    pub fn finish_left_revert(&self) -> io::Result<bool> {
        if !self.backups.revert_under_way() {
            return Ok(false);
        }
        if !(self.read)() {
            return Ok(true);
        }
        let read = || -> io::Result<Option<(Backup, Backup)>> {
            let Some(bytes) = self.backups.before_restore()? else { return Ok(None) };
            Ok(Some((learn_backup::read(&bytes)?, learn_backup::read(&self.backups.revert_plan()?)?)))
        };
        let (copy, plan) = match read() {
            Ok(Some(read)) => read,
            Ok(None) => return Ok(false),
            Err(e) => {
                self.backups.abandon_revert().inspect_err(|_| self.left.set(false))?;
                return Err(e);
            }
        };
        self.finish_revert(copy, plan)?;
        self.pending();
        Ok(true)
    }

    /// A restore over a 退回 not all saved would merge into half of it: that is finished first, or the restore waits.
    fn reverted_first(&self) -> io::Result<()> {
        if !self.backups.revert_under_way() {
            return Ok(());
        }
        if !self.reverted.get() {
            self.finish_left_revert()?;
        }
        self.settle()?;
        if self.backups.revert_under_way() {
            return Err(io::Error::other("the last 退回恢复前 is not all saved"));
        }
        Ok(())
    }

    fn finish_revert(&self, mut copy: Backup, plan: Backup) -> io::Result<()> {
        if self.backups.unsaved_restore().as_deref() == Some(REVERTING) {
            if let Err(e) = self.revert_record(&mut copy) {
                self.reverted.set(false);
                // its plan left: a restore's `left` settling it would drop the copy with nothing gone back
                self.backups.abandon_revert().inspect_err(|_| self.left.set(false))?;
                return Err(e);
            }
            // a mark not deleted reads as the record not gone back: this engine's `reverted` keeps it from going back
            // again, another engine only does so as it starts, before anything is typed
            self.backups.record_reverted();
        }
        self.revert_lists(&copy, &plan);
        self.left.set(true);
        self.reverted.set(true);
        self.settle()
    }

    fn revert_record(&self, copy: &mut Backup) -> io::Result<()> {
        let minute = self.minute();
        let written = (self.rewrite)(&mut |log, out| {
            let (phone, kinds) = learn_backup::replay(log);
            let s = &mut copy.state;
            let day = phone.day.max(s.day);
            // its own head but the restore's minute: clears cut no earlier than this
            s.apply(&LearnRecord::Head(Head {
                cut: minute,
                last_minute: phone.last_minute.max(s.last_minute).max(minute),
                day,
                local_day: phone.local_day.max(s.local_day),
                next_seq: phone.next_seq.max(s.next_seq),
                converted_day: -1,
                restored_minute: minute,
                converted_tables: Text::new(),
            }));
            s.sweep_to(day);
            learn_backup::write_log(out, s, &kinds);
            true
        });
        match written {
            Ok(true) => Ok(()),
            Ok(false) => Err(io::Error::other("the learning was not written")),
            Err(e) => Err(e),
        }
    }

    /// What the 退回 started from ([plan]) and the copy differ by, put back over the lists as they are: what was added
    /// or blocked since is kept.
    fn revert_lists(&self, copy: &Backup, plan: &Backup) {
        let (added, blocked) = (self.lists)();
        let always = (self.voice_always)();
        let set = |ws: &[ListedWord]| ws.iter().cloned().collect::<HashSet<ListedWord>>();
        let (keep_added, keep_blocked) = (set(&copy.added), set(&copy.blocked));
        let (had_added, had_blocked) = (set(&plan.added), set(&plan.blocked));
        let gone = |now: Vec<ListedWord>, had: &HashSet<ListedWord>, keep: &HashSet<ListedWord>| -> Vec<ListedWord> {
            now.into_iter().filter(|w| had.contains(w) && !keep.contains(w)).collect()
        };
        let gone_added = gone(added, &had_added, &keep_added);
        let gone_blocked = gone(blocked, &had_blocked, &keep_blocked);
        (self.remove_lists)(&gone_added, &gone_blocked);
        let (now_added, now_blocked) = (self.lists)();
        let (now_added, now_blocked) = (set(&now_added), set(&now_blocked));
        let back = |copied: &[ListedWord], had: &HashSet<ListedWord>, now: &HashSet<ListedWord>| -> Vec<ListedWord> {
            copied.iter().filter(|w| !had.contains(w) && !now.contains(w)).cloned().collect()
        };
        let add = back(&copy.added, &had_added, &now_added);
        let block = back(&copy.blocked, &had_blocked, &now_blocked);
        if !add.is_empty() || !block.is_empty() {
            (self.add_lists)(&add, &block);
        }
        let had_always: HashSet<&Text> = plan.voice_always.iter().collect();
        // taken off since it began: not put back
        let kept: Vec<Text> =
            copy.voice_always.iter().filter(|t| !had_always.contains(t) || always.contains(t)).cloned().collect();
        let since: Vec<Text> =
            always.into_iter().filter(|t| !had_always.contains(t) && !copy.voice_always.contains(t)).collect();
        (self.put_voice_always)(&[&kept[..], &since].concat(), false);
        // a copy without addresses, or learned since it began: keep the phone's
        if let Some(a) = &copy.addresses
            && (self.addresses)() == plan.addresses
        {
            (self.put_addresses)(a, false);
        }
    }

    /// Makes an automatic backup if due, off the keyboard thread where possible (`afterCommit`).
    pub fn after_commit(&self) -> io::Result<()> {
        // a restore not all saved is done once the rest reached the disk: a later one is not its second try
        if self.left.get() {
            if self.backups.may_be_unsaved() {
                self.settle()?;
            } else {
                self.left.set(false);
            }
        }
        let day = self.with_state(|s| s.day);
        if !self.backups.due(day) || !(self.read)() {
            return Ok(());
        }
        let (added, blocked) = (self.lists)();
        let book = (self.addresses)();
        let always = (self.voice_always)();
        let (id, version) = (self.backups.install_id(), self.version.clone());
        match &self.log_bytes {
            None => {
                let now = self.clock.now();
                let bytes = self.with_state(|s| {
                    backup_bytes(BackupHead::AUTO, s, &added, &blocked, now, book.as_ref(), &always, id, &version)
                })?;
                self.backups.save_auto(day, Box::new(move || Ok(Some(bytes))));
            }
            Some(read) => {
                let (read, clock) = (read.clone(), self.clock.clone());
                // timed after the read, so a clear's cut between the two finds it
                self.backups.save_auto(
                    day,
                    Box::new(move || {
                        let Some(log) = read()? else { return Ok(None) };
                        let s = learn_backup::replay(&log).0;
                        let now = clock.now();
                        backup_bytes(BackupHead::AUTO, &s, &added, &blocked, now, book.as_ref(), &always, id, &version)
                            .map(Some)
                    }),
                );
            }
        }
        Ok(())
    }
}

impl LearningBackups for BackupControl<'_> {
    /// Before a clear's rewrite: finishes pending automatic backups, then deletes this install's made at or after
    /// [from_minute] and the pre-restore copy.
    fn invalidate(&self, from_minute: i32) {
        self.backups.invalidate(from_minute);
    }

    fn save_if_on(&self) {
        let (day, auto) = (self.with_state(|s| s.day), self.backups.auto());
        if !auto || self.backups.install_id() == 0 || day < 1 {
            return;
        }
        if let Ok(bytes) = self.bytes(BackupHead::AUTO) {
            self.backups.save_auto(day, Box::new(move || Ok(Some(bytes))));
        }
    }
}

// timed no earlier than its last commit, so after a clock set back a clear's cut still finds it
fn backup_bytes(
    kind: i32,
    s: &LearnState,
    added: &[ListedWord],
    blocked: &[ListedWord],
    time: i64,
    book: Option<&AddressData>,
    always: &[Text],
    install_id: i64,
    version: &[u16],
) -> io::Result<Vec<u8>> {
    let head = BackupHead {
        time: time.max(s.last_minute as i64 * MINUTE),
        day: s.day,
        install_id,
        kind,
        version: version.to_vec(),
    };
    learn_backup::bytes(&head, s, added, blocked, book, always)
}

// Kotlin's `e.message`: an EOFException has none
fn message(e: &io::Error) -> Option<String> {
    (e.kind() != io::ErrorKind::UnexpectedEof).then(|| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::StdFiles;
    use crate::text::u16s;
    use crate::user::backup_lists::BackupLists;
    use std::cell::RefCell;

    struct Fixed;

    impl LearnClock for Fixed {
        fn now(&self) -> i64 {
            1_765_000_000_000
        }

        fn offset(&self, _: i64) -> i32 {
            0
        }
    }

    // who is to be told as the record is written, where a kill may come, and after the restore
    fn told(name: &str, writes: bool) -> (Vec<String>, Vec<String>) {
        let dir = std::env::temp_dir().join(format!("youmo-order-{name}-{}", std::process::id()));
        let backups = Backups::new(Some(Arc::new(StdFiles::new(&dir))), 7, Arc::new(|_| {}), None, Arc::new(Fixed));
        let notice = RefCell::new(vec!["stroke".to_string()]);
        let at_record = RefCell::new(Vec::new());
        let mut here = LearnState::new();
        here.firsts_moved = true;
        let control = BackupControl::new(
            backups,
            Arc::new(Fixed),
            u16s("t"),
            |f| f(&here),
            || (Vec::new(), Vec::new()),
            |_| {
                at_record.replace(notice.borrow().clone());
                Ok(writes)
            },
            |_, _| {},
            |_, _| {},
            |_| Ok(()),
            BackupLists,
        )
        .order_changed(|_| vec!["stroke".into(), "wbx".into()], |ims| notice.replace(ims));
        let head = BackupHead { time: 1, day: 0, install_id: 8, kind: BackupHead::SAVED, version: u16s("0.7.3") };
        let bytes = learn_backup::bytes(&head, &LearnState::new(), &[], &[], None, &[]).unwrap();
        assert_eq!(control.restore_bytes(&bytes).is_ok(), writes);
        drop(control);
        _ = std::fs::remove_dir_all(&dir);
        (at_record.into_inner(), notice.into_inner())
    }

    #[test]
    fn whom_an_old_backup_changes_the_order_for_is_written_before_the_record_and_taken_back_where_that_is_not() {
        let both = vec!["stroke".to_string(), "wbx".to_string()];
        assert_eq!(told("written", true), (both.clone(), both.clone()));
        assert_eq!(told("refused", false), (both, vec!["stroke".to_string()]));
    }
}
