// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Restores and makes learning backups over the engine's state and lists (`BackupControl`). A restore merges
//! ([backup_merge]) after saving the phone's learning to disk for 退回恢复前, transforming the log as on disk (not
//! the state) so what is written is what a restart reads.

use super::backup_merge;
use super::backups::Backups;
use super::learn_backup::{self, AddressData, Backup, BackupHead, ListedWord};
use crate::learn::LearnLog;
use crate::learn::clock::{LearnClock, MINUTE};
use crate::learn::control::backup_ops::{BackupOp, BackupResult};
use crate::learn::record::{Head, LearnRecord};
use crate::learn::state::LearnState;
use crate::text::Text;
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
        }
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
                BackupOp::Kept => BackupResult {
                    backups: self.backups.list(),
                    can_revert: self.backups.has_before_restore(),
                    ..BackupResult::default()
                },
                BackupOp::Delete(name) => BackupResult { ok: self.backups.delete(name), ..BackupResult::default() },
                BackupOp::Peek(bytes) => self.peek(bytes)?,
                BackupOp::Restore(bytes) => {
                    BackupResult { head: self.restore_bytes(bytes)?, ..BackupResult::default() }
                }
                BackupOp::RestoreKept(name) => {
                    let bytes =
                        self.backups.read(name)?.ok_or_else(|| io::Error::other(format!("no backup {name}")))?;
                    BackupResult { head: self.restore_bytes(&bytes)?, ..BackupResult::default() }
                }
                BackupOp::Revert => BackupResult { ok: self.revert()?, ..BackupResult::default() },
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
        if !self.is_export(bytes) {
            return self.restore(learn_backup::read(bytes)?, None);
        }
        let previous = self.backups.before_restore()?;
        let stashes = self.backups.before_restore_stashes();
        self.backups.save_before_restore(&self.bytes(BackupHead::BEFORE_RESTORE)?)?;
        let lists = (self.lists)();
        // the log too: an import writes learning lines after its words
        let learned = self.with_state(|s| (s.id, s.version));
        let imported = (self.import_lines)(self.words.decode_lines(bytes));
        // nothing restored: keep the old 退回恢复前 target, unless a partial import must stay undoable
        if imported.is_err() && (self.lists)() == lists && self.with_state(|s| (s.id, s.version)) == learned {
            match previous {
                Some(p) => {
                    self.backups.save_before_restore(&p)?;
                    self.backups.set_before_restore_stashes(&stashes);
                }
                None => self.backups.drop_before_restore(),
            }
        }
        imported.map(|_| None)
    }

    /// Merges [backup] into the phone's learning, in an order a kill at any point leaves whole: copy for 退回恢复前 on
    /// disk, log rewritten, lists merged. A copy made at or after [since] with nothing learned since is from an
    /// earlier try of this restore, and kept (`restore`).
    pub fn restore(&self, backup: Backup, since: Option<i64>) -> io::Result<Option<BackupHead>> {
        let previous = self.backups.before_restore()?;
        let stashes = self.backups.before_restore_stashes();
        let copy = !self.keeps_copy(since);
        if copy {
            self.backups.save_before_restore(&self.bytes(BackupHead::BEFORE_RESTORE)?)?;
        }
        // [since] is the stash's name; a copy kept that lists none may be from before another restore too
        if let Some(stash) = since.filter(|s| copy || !(stashes.is_empty() || stashes.contains(s))) {
            let others = if copy { &[][..] } else { &stashes };
            self.backups.set_before_restore_stashes(&[others, &[stash]].concat());
        }
        let same = self.is_own(backup.head.as_ref());
        let minute = self.minute();
        let (added, blocked) = (self.lists)();
        let (add, block) = backup_merge::lists(&added, &blocked, &backup.added, &backup.blocked);
        // a backup's block of a word the phone added does not apply
        let blocks: HashSet<Text> = blocked.iter().chain(&block).map(|w| w.text.clone()).collect();
        let last_batch = self.with_state(|s| s.imports.last_id);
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
        // nothing restored: keep the old 退回恢复前 target
        if !written && copy {
            match previous {
                Some(p) => {
                    self.backups.save_before_restore(&p)?;
                    self.backups.set_before_restore_stashes(&stashes);
                }
                None => self.backups.drop_before_restore(),
            }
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
        Ok(backup.head)
    }

    fn minute(&self) -> i32 {
        self.clock.now().div_euclid(MINUTE) as i32
    }

    fn keeps_copy(&self, since: Option<i64>) -> bool {
        let Some(since) = since else { return false };
        let Some(made) = self.backups.before_restore_time().filter(|&m| m >= since) else { return false };
        // typed after it: not a copy of the phone now
        self.with_state(|s| s.last_minute <= (made.div_euclid(MINUTE) as i32).max(s.restored_minute))
    }

    /// 退回恢复前: restores lists and learning from the pre-restore copy, then deletes it; typing day and seq stay the
    /// phone's so later backups are not in its future (`revert`).
    pub fn revert(&self) -> io::Result<bool> {
        let Some(bytes) = self.backups.before_restore()? else { return Ok(false) };
        let mut copy = learn_backup::read(&bytes)?;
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
        })?;
        if !written {
            return Err(io::Error::other("the learning was not written"));
        }
        let (added, blocked) = (self.lists)();
        let keep_added: HashSet<&ListedWord> = copy.added.iter().collect();
        let keep_blocked: HashSet<&ListedWord> = copy.blocked.iter().collect();
        let gone_added: Vec<ListedWord> = added.into_iter().filter(|w| !keep_added.contains(w)).collect();
        let gone_blocked: Vec<ListedWord> = blocked.into_iter().filter(|w| !keep_blocked.contains(w)).collect();
        (self.remove_lists)(&gone_added, &gone_blocked);
        let (now_added, now_blocked) = (self.lists)();
        let (now_added, now_blocked): (HashSet<ListedWord>, HashSet<ListedWord>) =
            (now_added.into_iter().collect(), now_blocked.into_iter().collect());
        let add: Vec<ListedWord> = copy.added.iter().filter(|w| !now_added.contains(w)).cloned().collect();
        let block: Vec<ListedWord> = copy.blocked.iter().filter(|w| !now_blocked.contains(w)).cloned().collect();
        if !add.is_empty() || !block.is_empty() {
            (self.add_lists)(&add, &block);
        }
        (self.put_voice_always)(&copy.voice_always, false);
        // a copy without addresses: keep the phone's
        if let Some(a) = &copy.addresses {
            (self.put_addresses)(a, false);
        }
        self.backups.drop_before_restore();
        Ok(true)
    }

    /// Makes an automatic backup if due, off the keyboard thread where possible (`afterCommit`).
    pub fn after_commit(&self) -> io::Result<()> {
        let day = self.with_state(|s| s.day);
        if !self.backups.due(day) {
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
