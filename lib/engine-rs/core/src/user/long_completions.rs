// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::long_words::{self, Keys, LongWords};
use super::{Entry, UserModel};
use crate::learn::ImportedWords;
use crate::pinyin::SyllableGraph;
use std::collections::HashSet;

/// A sentence of the user's dictionary whose start the input reads: [mine] if added or owned, else only imported.
#[derive(Clone, Debug, PartialEq)]
pub struct Completion {
    pub id: i32,
    pub entry: Entry,
    pub mine: bool,
    pub count: f32,
}

struct EntryKeys<'e>(&'e [Entry]);

impl Keys for EntryKeys<'_> {
    fn length(&self, index: i32) -> usize {
        self.0[index as usize].syllables.len()
    }

    fn syllable(&self, index: i32, at: usize) -> i32 {
        self.0[index as usize].syllables[at]
    }
}

pub(super) struct ImportKeys<'i>(pub &'i ImportedWords);

impl Keys for ImportKeys<'_> {
    fn length(&self, index: i32) -> usize {
        self.0.syllables(index as usize).len()
    }

    fn syllable(&self, index: i32, at: usize) -> i32 {
        self.0.syllables(index as usize)[at]
    }
}

/// The entries of [long_words::MIN] syllables or more of a user model offered whole where the input reads their
/// start (`LongCompletions`): the user's in one tree, the imported-only in another.
#[derive(Default)]
pub struct LongCompletions {
    // the user's rebuilt as long entries become theirs or stop being; the imports' as they come or go
    changes: i32,
    mine: Option<LongWords>,
    mine_of: i32,
    mine_ids: Vec<i32>,
    mine_entries: Vec<Entry>,
    imported: Option<LongWords>,
    imported_of: i32,
    imported_to: usize,
    imported_grown: i32,
    imported_epoch: i32,
    /// For tests: what the last completions walked, both trees.
    pub walked: i32,
    /// For tests: the trees made or merged anew.
    pub made: i32,
}

impl LongCompletions {
    pub fn changed(&mut self) {
        self.changes += 1;
    }

    fn mine_long(&mut self, model: &UserModel) {
        if self.mine.is_some() && self.mine_of == self.changes {
            return;
        }
        // by id, then reading: the order the Kotlin model takes them in
        let ids = model.entry_ids();
        let mut taken: Vec<(&Entry, i32)> = ids
            .iter()
            .filter(|(e, id)| e.syllables.len() >= long_words::MIN && model.mine(**id, e))
            .map(|(e, &id)| (e, id))
            .collect();
        taken.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.syllables.cmp(&b.0.syllables)));
        self.made += 1;
        self.mine_ids = taken.iter().map(|t| t.1).collect();
        self.mine_entries = taken.into_iter().map(|t| t.0.clone()).collect();
        let indices: Vec<i32> = (0..self.mine_entries.len() as i32).collect();
        self.mine = Some(LongWords::of(&indices, &EntryKeys(&self.mine_entries)));
        self.mine_of = self.changes;
    }

    /// The imported long ones by place: those come since merged in, those gone let go.
    fn import_long(&mut self, model: &UserModel) {
        let Some(imports) = model.imported_words() else {
            self.imported = None;
            return;
        };
        let same = model.imports_epoch() == self.imported_epoch;
        if self.imported.is_some() && same && self.imported_of == imports.version {
            return;
        }
        // a gone place taken again does not grow places: all sorted anew
        let revived = imports.grown - self.imported_grown > imports.places() as i32 - self.imported_to as i32;
        let keys = ImportKeys(imports);
        let kept = if revived || !same { None } else { self.imported.as_ref().map(|w| w.keeping(|p| imports.has(p))) };
        let from = if kept.is_some() { self.imported_to } else { 0 };
        let tree = kept.unwrap_or_default();
        self.made += 1;
        let added: Vec<i32> = (from..imports.places())
            .filter(|&p| imports.syllables(p).len() >= long_words::MIN && imports.has(p as i32))
            .map(|p| p as i32)
            .collect();
        self.imported = Some(tree.with(&added, &keys));
        self.imported_of = imports.version;
        self.imported_to = imports.places();
        self.imported_grown = imports.grown;
        self.imported_epoch = model.imports_epoch();
    }

    /// Those whose start all of [graph] reads: theirs first, then by use, then the shorter; none blocked, a text once.
    /// Imported ones only over no initial alone and [imports_typed] syllables typed.
    pub fn completions(
        &mut self,
        model: &UserModel,
        graph: &SyllableGraph,
        max: usize,
        imports_typed: i32,
    ) -> Vec<Completion> {
        let mut found: Vec<Completion> = Vec::new();
        let mut seen: HashSet<Entry> = HashSet::new();
        self.mine_long(model);
        let mine = self.mine.as_ref().expect("made above");
        let (ids, entries) = (&self.mine_ids, &self.mine_entries);
        self.walked = mine.find(graph, long_words::TYPED, false, &EntryKeys(entries), &mut |i| {
            offer(model, &mut found, &mut seen, ids[i as usize], &entries[i as usize], true)
        });
        self.import_long(model);
        if let (Some(imported), Some(imports)) = (&self.imported, model.imported_words()) {
            self.walked += imported.find(graph, imports_typed, true, &ImportKeys(imports), &mut |place| {
                if !imports.has(place) {
                    return false;
                }
                let entry =
                    Entry::new(imports.text(place as usize).to_vec(), imports.syllables(place as usize).to_vec());
                // one the dictionary or the user has as another word is that word
                let id = model.import_id(place);
                !model.import_is_another(&entry, id) && offer(model, &mut found, &mut seen, id, &entry, false)
            });
        }
        found.sort_by(|a, b| {
            (!a.mine)
                .cmp(&!b.mine)
                .then_with(|| (-a.count).total_cmp(&-b.count))
                .then_with(|| a.entry.syllables.len().cmp(&b.entry.syllables.len()))
                .then_with(|| a.entry.text.cmp(&b.entry.text))
                .then_with(|| a.entry.syllables.cmp(&b.entry.syllables))
        });
        let mut texts = HashSet::new();
        found.retain(|c| texts.insert(c.entry.text.clone()));
        found.truncate(max);
        found
    }
}

fn offer(
    model: &UserModel,
    found: &mut Vec<Completion>,
    seen: &mut HashSet<Entry>,
    id: i32,
    entry: &Entry,
    mine: bool,
) -> bool {
    if seen.contains(entry) || model.mine(id, entry) != mine || model.blocked_entry(id, entry) {
        return false;
    }
    seen.insert(entry.clone());
    found.push(Completion { id, entry: entry.clone(), mine, count: model.count(id) });
    true
}
