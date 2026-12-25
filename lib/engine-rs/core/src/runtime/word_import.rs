// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Word lists in and out of the user's words (`WordImport.kt`, `ImportLayer.kt`): the user's own export returns as it
//! was; another list is blocked where marked and imported as a batch into the record, which a batch's undo and its
//! 撤销 take back and put again.

use super::engines::Engines;
use super::learner::{Learner, locked};
use super::lexicon::Lexicon;
use super::queries::pinyins_of;
use super::removal::Removal;
use crate::learn::clock::{self, MINUTE};
use crate::learn::control::learning_control::TakenBack;
use crate::learn::imported::{self, Incoming};
use crate::learn::{LearnRecord, Row};
use crate::text::{Text, any_han, lossy, u16s};
use crate::user::source_text::{is_whitespace, java_float};
use crate::user::{Entry, habit_counts, import_files, word_list_files, word_lists};
use std::collections::{HashMap, HashSet};

/// `Engines.Imported`: what an import did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Imported {
    pub added: usize,
    pub blocked: usize,
    pub unread: usize,
    pub learned: usize,
    pub imported: usize,
}

/// `ImportLayer.Batch`: [local_day] days since the epoch, [left] words not the user's yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportBatch {
    pub id: i32,
    pub file: Text,
    pub local_day: i32,
    pub count: i32,
    pub left: i32,
}

/// `ImportLayer.Word`: a word only imported, [pinyin] space-separated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportWord {
    pub text: Text,
    pub pinyin: Text,
    pub batch: i32,
}

// `ListRead`: lines as read, an export's learned words, whether it is the user's own
struct ListRead {
    read: Vec<word_lists::Line>,
    counts: Vec<Option<f64>>,
    learn: Vec<(Entry, f32)>,
    unread: usize,
    own: bool,
    english: Vec<Text>,
}

impl<'d> Engines<'d> {
    /// `importWords`: a word list named [file], a word a line.
    pub fn import_words(&mut self, lines: &[String], file: &str) -> Imported {
        let out = {
            let mut learner = self.parts.learner.borrow_mut();
            let mut lexicon = self.parts.lexicon.borrow_mut();
            import(&mut lexicon, &mut learner, lines, file)
        };
        if out.1 {
            self.drop_sessions();
        }
        self.forgotten();
        out.0
    }

    /// `importBatches`: oldest first.
    pub fn import_batches(&mut self) -> Vec<ImportBatch> {
        let mut learner = self.parts.learner.borrow_mut();
        let mut lexicon = self.parts.lexicon.borrow_mut();
        let places = only(&mut lexicon, &mut learner, None);
        let log = learner.log();
        let l = locked(&log);
        let imports = &l.state().imports;
        let mut left: HashMap<i32, i32> = HashMap::new();
        for p in places {
            *left.entry(imports.batch(p)).or_default() += 1;
        }
        imports
            .batches()
            .into_iter()
            .map(|b| ImportBatch {
                left: left.get(&b.id).copied().unwrap_or(0),
                id: b.id,
                file: b.file,
                local_day: b.local_day,
                count: b.count,
            })
            .collect()
    }

    /// `importedWords`: words only imported, of [batch] if given, in import order.
    pub fn imported_words(&mut self, batch: Option<i32>) -> Vec<ImportWord> {
        let mut learner = self.parts.learner.borrow_mut();
        let mut lexicon = self.parts.lexicon.borrow_mut();
        let mut places = only(&mut lexicon, &mut learner, batch);
        let log = learner.log();
        let l = locked(&log);
        let imports = &l.state().imports;
        places.sort_by_key(|&p| imports.place_order(p));
        places
            .into_iter()
            .map(|p| ImportWord { text: imports.text(p).to_vec(), pinyin: imports.reading(p), batch: imports.batch(p) })
            .collect()
    }

    /// `dropImport`: undoes [batch], the user's own words and those another batch has too staying: how many went; None
    /// for no such batch, or where the disk refused it.
    pub fn drop_import(&mut self, batch: i32) -> Option<usize> {
        let count = {
            let mut learner = self.parts.learner.borrow_mut();
            let log = learner.log();
            if !locked(&log).state().imports.batches().iter().any(|b| b.id == batch) {
                return None;
            }
            let places = only(&mut self.parts.lexicon.borrow_mut(), &mut learner, Some(batch));
            let l = locked(&log);
            places.into_iter().filter(|&p| !l.state().imports.shared(p)).count()
        };
        let undo = |e: &mut Self| {
            let log = e.parts.learner.borrow_mut().log();
            locked(&log).imports(vec![LearnRecord::ImportUndo { batch }]);
        };
        // refused, the batch stays listed
        if !self.only_kept(undo).1 {
            return None;
        }
        self.drop_sessions();
        self.forgotten();
        Some(count)
    }

    /// [LearnLog::purge_import](crate::learn::LearnLog::purge_import) of a [batch] dropped, where no 撤销 is offered.
    pub fn purge_import(&mut self, batch: i32) -> bool {
        let log = self.parts.learner.borrow_mut().log();
        let purged = locked(&log).purge_import(batch);
        if purged {
            self.drop_sessions();
        }
        purged
    }

    /// What [put_back](Self::put_back) takes to undo the drop of [batch], after its purge too; None where nothing of it
    /// can be back.
    pub fn dropped_import(&mut self, batch: i32) -> Option<Removal> {
        let log = self.parts.learner.borrow_mut().log();
        let imports = locked(&log).state().imports.restore(batch);
        (!imports.is_empty()).then(|| Removal { imports, ..Removal::default() })
    }

    /// [records], a batch and its words, imported again but for those it has already, under an id of its own where
    /// another import took the batch's; not where that makes more than [most] words not the user's, as `left` counts them.
    pub(super) fn import_again(&mut self, records: &[LearnRecord], most: usize) -> TakenBack {
        let already: usize = self.import_batches().iter().map(|b| usize::try_from(b.left).unwrap_or(0)).sum();
        let log = self.parts.learner.borrow_mut().log();
        let left: Vec<LearnRecord> = {
            let l = locked(&log);
            let imports = &l.state().imports;
            let was = records.iter().find_map(|r| match r {
                LearnRecord::ImportBatch { id, file, local_day, .. } => Some((*id, file, *local_day)),
                _ => None,
            });
            let Some((id, file, day)) = was else { return TakenBack::Gone };
            // the same one: an undo the disk took in part
            let taken = |b: &imported::Batch| b.id == id && (&b.file, b.local_day) != (file, day);
            let id = if imports.batches().iter().any(taken) { imports.last_id + 1 } else { id };
            let of = |r: &LearnRecord| match r {
                LearnRecord::ImportBatch { file, local_day, count, .. } => {
                    Some(LearnRecord::ImportBatch { id, file: file.clone(), local_day: *local_day, count: *count })
                }
                LearnRecord::Imported { order, text, reading, .. } if !imports.has_of(id, text, reading) => {
                    Some(LearnRecord::Imported {
                        batch: id,
                        order: *order,
                        text: text.clone(),
                        reading: reading.clone(),
                    })
                }
                _ => None,
            };
            records.iter().filter_map(of).collect()
        };
        if !left.iter().any(|r| matches!(r, LearnRecord::Imported { .. })) {
            return TakenBack::Gone;
        }
        let others: Vec<Entry> = {
            let l = locked(&log);
            let s = l.state();
            let entry = |r: &LearnRecord| match r {
                LearnRecord::Imported { text, reading, .. }
                    if !s.mine.contains_key(text) && !s.imports.has_reading(text, reading) =>
                {
                    habit_counts::entry(text, reading)
                }
                _ => None,
            };
            left.iter().filter_map(entry).collect()
        };
        let more = {
            let mut lexicon = self.parts.lexicon.borrow_mut();
            let added: HashSet<Entry> = lexicon.lists().added_words().into_iter().collect();
            others.iter().filter(|e| !added.contains(*e) && !lexicon.is_blocked_word(&e.text)).count()
        };
        if more > 0 && already + more > most {
            return TakenBack::Full;
        }
        if self.only_kept(|_| locked(&log).imports(left)).1 { TakenBack::Done } else { TakenBack::Failed }
    }

    /// `restoreImport`: 撤销 of [Engines::drop_import]; false if the record was reread or rewritten since, or the disk
    /// refused it.
    pub fn restore_import(&mut self, batch: i32) -> bool {
        let log = self.parts.learner.borrow_mut().log();
        let records = locked(&log).state().imports.restore(batch);
        if records.is_empty() {
            return false;
        }
        if !locked(&log).imports(records) {
            return false;
        }
        self.drop_sessions();
        self.forgotten();
        true
    }
}

/// `WordImport.importWords`: what was done, and whether sessions are to be remade.
pub fn import(lexicon: &mut Lexicon, learner: &mut Learner, lines: &[String], file: &str) -> (Imported, bool) {
    let list = read_list(lines);
    let mut unread = list.unread;
    let mut unknown: Vec<Text> = Vec::new();
    for l in &list.read {
        if l.pinyin.is_none() && !l.text.is_empty() {
            unknown.push(u16s(&l.text));
        }
    }
    let guessed = pinyins_of(lexicon.assets(), &unknown, true);
    let (mut add, mut block): (Vec<Entry>, Vec<Entry>) = (Vec::new(), Vec::new());
    // a list may hold as many words as a dictionary: each looked up, never searched for
    let (mut adding, mut blocking): (HashSet<Entry>, HashSet<Entry>) = (HashSet::new(), HashSet::new());
    let mut incoming: Vec<(Entry, Option<f64>)> = Vec::new();
    for (i, line) in list.read.iter().enumerate() {
        let pinyin =
            line.pinyin.clone().or_else(|| guessed.get(&u16s(&line.text)).cloned().flatten().map(|p| lossy(&p)));
        // a blocked emoji's syllables are not one per code point
        let entry = pinyin.and_then(|p| {
            if line.blocked { word_lists::blocked_entry(&line.text, &p) } else { word_lists::entry(&line.text, &p) }
        });
        match entry {
            None => unread += 1,
            Some(e) if line.blocked => push_new(&mut block, &mut blocking, e),
            Some(e) if list.own => push_new(&mut add, &mut adding, e),
            // another list's line without Chinese is not imported
            Some(_) if !any_han(&u16s(&line.text)) => unread += 1,
            Some(e) => incoming.push((e, list.counts[i])),
        }
    }
    // a word the file has both ways: blocked, the safer of the two
    add.retain(|e| !blocking.contains(e));
    let mut drop = false;
    let added = if add.is_empty() { 0 } else { lexicon.add(&add) };
    drop |= !add.is_empty();
    let mut blocked = 0;
    if !block.is_empty() {
        blocked = lexicon.block_all(&block, learner);
        drop = true;
    }
    if !list.english.is_empty() {
        blocked += lexicon.english_blocks().borrow_mut().block(&list.english).len();
        drop = true;
    }
    let batch: Vec<Incoming> = incoming
        .iter()
        .filter(|(e, _)| !blocking.contains(e))
        .map(|(e, count)| Incoming { text: e.text.clone(), reading: e.spelled(), frequency: *count })
        .collect();
    let imported = if batch.is_empty() { 0 } else { import_batch(lexicon, learner, file, &batch) };
    drop |= imported > 0;
    let learned = learn_all(lexicon, learner, &list.learn);
    (Imported { added, blocked, unread, learned, imported }, drop)
}

fn push_new(into: &mut Vec<Entry>, seen: &mut HashSet<Entry>, e: Entry) {
    if seen.insert(e.clone()) {
        into.push(e);
    }
}

// `readList`: `~` learned lines only in the user's own export (marked on its first non-blank line), elsewhere unread
fn read_list(lines: &[String]) -> ListRead {
    let mut out = ListRead {
        read: Vec::new(),
        counts: Vec::new(),
        learn: Vec::new(),
        unread: 0,
        own: false,
        english: Vec::new(),
    };
    let mut export: Option<bool> = None;
    let mut learned: HashMap<Entry, usize> = HashMap::new();
    for raw in lines {
        let start = raw.trim_start_matches(is_whitespace);
        let line = start.strip_prefix('\u{FEFF}').unwrap_or(start);
        if export.is_none() {
            export = word_list_files::export_mark(raw, false);
            out.own = word_list_files::export_mark(raw, true) == Some(true);
        }
        if let Some(word) = line.strip_prefix(word_list_files::ENGLISH_BLOCK_MARK) {
            let word = word.trim_matches(is_whitespace);
            if crate::english::text::is_word(&u16s(word)) {
                out.english.push(u16s(word));
            } else {
                out.unread += 1;
            }
        } else if let Some(rest) = line.strip_prefix(word_list_files::LEARNED_MARK) {
            let word = word_lists::line(rest);
            let entry = word.as_ref().and_then(|w| w.pinyin.as_ref().and_then(|p| word_lists::entry(&w.text, p)));
            match entry {
                Some(e) if export == Some(true) && !word.is_some_and(|w| w.blocked) => {
                    let count = learned_count(rest);
                    let at = *learned.entry(e.clone()).or_insert(out.learn.len());
                    match out.learn.get_mut(at) {
                        Some(slot) => slot.1 = count,
                        None => out.learn.push((e, count)),
                    }
                }
                _ => out.unread += 1,
            }
        } else if let Some(l) = word_lists::line(raw) {
            out.read.push(l);
            out.counts.push(import_files::frequency(raw));
        }
    }
    out
}

// `learnedCount`: a learned line's count, its last field; 1 for none
fn learned_count(line: &str) -> f32 {
    let last = line.trim_matches(is_whitespace).split(' ').next_back().unwrap_or("");
    java_float(last).filter(|&c| c > 0.0).unwrap_or(1.0)
}

// how many it brought. Left alone are the dictionary's in any reading, those added or blocked already, and past
// [imported::MAX_SHARED] another batch's; a file imported again as it is makes no batch
fn import_batch(lexicon: &mut Lexicon, learner: &mut Learner, file: &str, words: &[Incoming]) -> usize {
    let home = lexicon.user(learner);
    let blocked: HashSet<Entry> = lexicon.lists().blocked_words().into_iter().collect();
    let side = home.borrow();
    let model = &side.as_ref().expect("made above").model;
    let known = |text: &[u16], reading: &[u16]| {
        model.knows_text(text)
            || habit_counts::entry(text, reading)
                .is_none_or(|e| model.origin(&e) != Row::NONE || model.knows(&e) || blocked.contains(&e))
    };
    let clock = learner.clock().clone();
    let log = learner.log();
    let mut l = locked(&log);
    let day = clock::local_day(&*clock, clock.now().div_euclid(MINUTE) as i32);
    let state = l.state();
    let imports = &state.imports;
    // another batch's word, if it is not to be left alone
    let shared = |text: &[u16], reading: &[u16]| {
        imports.has_reading(text, reading)
            && !state.mine.contains_key(text)
            && !habit_counts::entry(text, reading).is_some_and(|e| blocked.contains(&e))
    };
    let mut room = imports.room();
    let records = imported::plan(imports.last_id + 1, &u16s(file), day, words, &mut |text, reading| {
        if !shared(text, reading) {
            return state.mine.contains_key(text) || known(text, reading);
        }
        let full = room == 0;
        room = room.saturating_sub(1);
        full
    });
    let brought: Vec<(&Text, &Text)> = records
        .iter()
        .filter_map(|r| match r {
            LearnRecord::Imported { text, reading, .. } => Some((text, reading)),
            _ => None,
        })
        .collect();
    let new = brought.iter().filter(|(text, reading)| !imports.has_reading(text, reading)).count();
    let again = |b: &imported::Batch| {
        b.file == u16s(file)
            && brought.iter().all(|(text, reading)| imports.has_of(b.id, text, reading))
            && imports.of(b.id).iter().filter(|(p, _)| shared(imports.text(*p), &imports.reading(*p))).count()
                == brought.len()
    };
    if brought.is_empty() || new == 0 && imports.batches().iter().any(again) {
        return 0;
    }
    if l.imports(records) { new } else { 0 }
}

// `learnAll`: an export's learned words made the user's own, skipping added or blocked ones
fn learn_all(lexicon: &mut Lexicon, learner: &mut Learner, words: &[(Entry, f32)]) -> usize {
    if words.is_empty() {
        return 0;
    }
    let added: HashSet<Entry> = lexicon.lists().added_words().into_iter().collect();
    let blocked: HashSet<Entry> = lexicon.lists().blocked_words().into_iter().collect();
    let kept: Vec<(Entry, f32)> =
        words.iter().filter(|(e, _)| !added.contains(e) && !blocked.contains(e)).cloned().collect();
    learner.own(&kept)
}

// `only`: places of imported words not the user's nor blocked
fn only(lexicon: &mut Lexicon, learner: &mut Learner, batch: Option<i32>) -> Vec<usize> {
    let home = lexicon.user(learner);
    let log = learner.log();
    let candidates: Vec<(usize, Text, Vec<i32>)> = {
        let l = locked(&log);
        let state = l.state();
        let imports = &state.imports;
        imports
            .live_places(batch)
            .into_iter()
            .filter(|&p| !state.mine.contains_key(imports.text(p)))
            .map(|p| (p, imports.text(p).to_vec(), imports.syllables(p).to_vec()))
            .collect()
    };
    let side = home.borrow();
    let model = &side.as_ref().expect("made above").model;
    candidates
        .into_iter()
        .filter(|(_, text, syllables)| {
            !lexicon.is_blocked_word(text)
                && model.is_imported(&Entry { text: text.clone(), syllables: syllables.clone() })
        })
        .map(|(p, _, _)| p)
        .collect()
}
