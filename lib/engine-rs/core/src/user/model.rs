// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::bits::BitSet;
use super::char_gate::HeldWords;
use super::continuations::{self, Continuations, Found};
use super::counts::Counts;
use super::dictionary_file::DictionaryFile;
use super::import_trie::ImportTrie;
use super::imports::word_text;
use super::long_completions::{Completion, ImportKeys, LongCompletions};
use super::long_words;
use super::syllable_trie::SyllableTrie;
use super::typed_nodes::{Marking, TypedNodes};
use super::{Entry, first, key, second};
use crate::data::{NO_WORD, PinyinDictionary, Vocabulary, WordIndex};
use crate::lattice::{PackLayers, StartWords, UserWords};
use crate::learn::{ImportedWords, Row};
use crate::pinyin::SyllableGraph;
use crate::text::Text;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

pub const CHANGED_KEPT: usize = 256;
// past the dictionary's: no user makes 2^28 words
const IMPORT_OFFSET: i32 = 1 << 28;
// below the imported: DictionaryCompiler's MAX_WORDS is well short of the 2^27 between
const MERGED_OFFSET: i32 = 1 << 27;
/// Counts the model pretends were spent on words not yet typed.
pub const UNSEEN: f32 = 20.0;
/// How much a word's own share stands in for pairs not yet seen after prev.
pub const PRIOR: f32 = 2.0;

// one per id range: an exhaustive match, so a new kind is not missed somewhere
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Base,
    User,
    Merged,
    Import,
}

/// Predictions the user turned off after a word (prev, next), from the record.
pub type PredictionsOff = Box<dyn Fn(&[u16], &[u16]) -> bool>;

#[derive(Default)]
struct HeldCache {
    asked: BitSet,
    held: BitSet,
}

impl HeldCache {
    fn of(&mut self, place: i32, text: impl FnOnce() -> Text, gate: &super::CharGate) -> bool {
        if !self.asked.get(place) {
            self.asked.set(place);
            if gate.holds(&text()) {
                self.held.set(place);
            }
        }
        self.held.get(place)
    }

    fn clear(&mut self) {
        self.asked.clear();
        self.held.clear();
    }
}

/// The merged dictionaries' trie as the decoder walks it (`MergedTrie`).
pub struct MergedTrie<'d> {
    file: Arc<DictionaryFile<'d>>,
    base: i32,
}

impl StartWords for MergedTrie<'_> {
    fn child(&self, node: i32, syllable: i32) -> i32 {
        self.file.child(node, syllable)
    }

    fn first_child(&self, node: i32) -> i32 {
        self.file.first_child(node)
    }

    fn child_count(&self, node: i32) -> i32 {
        self.file.child_count(node)
    }

    fn syllable(&self, node: i32) -> i32 {
        self.file.node_syllable(node)
    }

    fn word_count(&self, node: i32) -> i32 {
        self.file.word_count(node)
    }

    fn word(&self, node: i32, index: i32) -> i32 {
        self.base + self.file.word(node, index)
    }
}

#[derive(Default)]
struct ChangedTexts {
    count: i32,
    texts: VecDeque<Text>,
}

impl ChangedTexts {
    fn word(&mut self, text: &[u16]) {
        self.count += 1;
        self.texts.push_back(text.to_vec());
        if self.texts.len() > CHANGED_KEPT {
            self.texts.pop_front();
        }
    }

    fn all(&mut self) {
        self.count += CHANGED_KEPT as i32 + 1;
        self.texts.clear();
    }

    fn since(&self, at: i32) -> Option<Vec<Text>> {
        let n = self.count - at;
        // at past count: an id from another model's counts, where Kotlin's subList throws
        if at < 0 || n < 0 || n as i64 > self.texts.len() as i64 {
            return None;
        }
        Some(self.texts.iter().skip(self.texts.len() - n as usize).cloned().collect())
    }
}

/// The decoder's lexicon of the user's (`UserModel`): the words they own ([own](Self::own), from the record), their
/// dictionaries' words and those added by hand, in a trie the decoder walks ([UserWords]); the blocked words; and the
/// counts [UserScorer](super::UserScorer) mixes in, filled by [HabitCounts](super::HabitCounts). Whether a word is the
/// user's ([owns](Self::owns)) is never a count, so it does not fade.
///
/// Where the Kotlin model hands out a hash set's order ([own_words](Self::own_words),
/// [listed_texts](Self::listed_texts), [for_each_after](Self::for_each_after),
/// [for_each_predicted](Self::for_each_predicted), [entries_of](Self::entries_of)), this one goes by id, then reading.
pub struct UserModel<'d> {
    dictionary: &'d PinyinDictionary<'d>,
    vocabulary: &'d Vocabulary<'d>,
    vocabulary_size: i32,
    index: Option<&'d WordIndex<'d, 'd>>,
    merged: Option<Arc<DictionaryFile<'d>>>,
    // compiled against another base: each of its words checked against this one
    merged_stale: bool,
    new_words: Vec<Entry>,
    new_by_text: HashMap<Text, Vec<i32>>,
    same_text: Vec<i32>,
    // filled by readers too (known_id), as Kotlin's known fills it
    ids: RefCell<HashMap<Entry, i32>>,
    // to write each entry out again: a dictionary word as last typed
    entries: HashMap<i32, Entry>,
    listed: HashSet<i32>,
    // English words pinyin spells: neither in listed_texts nor listings
    latin_listed: HashSet<i32>,
    // Latin forms only a pin still has, for as long as it stands
    pin_listed: HashSet<i32>,
    by_hand: Vec<bool>,
    pack_scores: Counts,
    pack_layers: Counts,
    trie: SyllableTrie,
    owned: HashSet<i32>,
    // the owned ids by their entry's text, so a text's place among the own texts is found without them all
    owned_by_text: HashMap<Text, Vec<i32>>,
    // the texts whose being an own text may have changed: what the tables recode
    own_changes: ChangedTexts,
    imports: Option<ImportedWords>,
    import_base: i32,
    promoted: HashSet<i32>,
    imported_by_hand: HashSet<i32>,
    import_same: RefCell<HashMap<i32, i32>>,
    start_trie: OnceCell<ImportTrie>,
    start_trie_of: Cell<i32>,
    // a new attach is another record's imports: the long imports' tree is remade whole
    imports_epoch: i32,
    merged_base: i32,
    merged_by_hand: HashSet<i32>,
    merged_trie: Option<MergedTrie<'d>>,
    // unigrams under NO_WORD, bigrams under their first word
    counts: Counts,
    // bigrams to a word put in by text alone: 联想's, never the decoder's
    text_pairs: Counts,
    followers: HashMap<i32, HashSet<i32>>,
    predicted: HashMap<i32, HashMap<i32, f32>>,
    typed_texts: HashSet<Text>,
    // by reading, so a word made later is blocked as it is made; also by node and id as the decoder asks, with counts
    blocked_entries: HashSet<Entry>,
    blocked_readings: HashSet<i64>,
    blocked_ids: RefCell<Counts>,
    pub total: f32,
    /// Goes up as a count, pair or total the decoders score with may change.
    pub counts_version: i32,
    /// Goes up as the own texts or the counts may change.
    pub changes: i32,
    pub listings: i32,
    id_changes: ChangedTexts,
    /// Goes up as an id goes, its counts left behind.
    pub ids_dropped: i32,
    merged_chosen: BitSet,
    merged_counted: i32,
    owned_base: BitSet,
    typed_nodes: RefCell<TypedNodes>,
    blocked_text_set: RefCell<Option<HashSet<Text>>>,
    held: Arc<HeldWords>,
    held_user: RefCell<HeldCache>,
    held_merged: RefCell<HeldCache>,
    held_imports: RefCell<HeldCache>,
    // a stale file's word the base has now is the base's alone
    stale_checked: RefCell<(BitSet, BitSet)>,
    predictions_off: PredictionsOff,
    pub continuations: Continuations,
    longs: RefCell<LongCompletions>,
    serial: i64,
}

// each model made its own number: a cache keyed by a freed model's address could take a new one for it
static SERIALS: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

impl<'d> UserModel<'d> {
    pub fn new(
        dictionary: &'d PinyinDictionary<'d>,
        vocabulary: &'d Vocabulary<'d>,
        index: Option<&'d WordIndex<'d, 'd>>,
        merged: Option<Arc<DictionaryFile<'d>>>,
        merged_stale: bool,
    ) -> Self {
        let vocabulary_size = vocabulary.size() as i32;
        let merged_base = vocabulary_size + MERGED_OFFSET;
        let import_base = vocabulary_size + IMPORT_OFFSET;
        UserModel {
            serial: SERIALS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1,
            dictionary,
            vocabulary,
            vocabulary_size,
            index,
            merged: merged.clone(),
            merged_stale,
            new_words: Vec::new(),
            new_by_text: HashMap::new(),
            same_text: Vec::new(),
            ids: RefCell::new(HashMap::new()),
            entries: HashMap::new(),
            listed: HashSet::new(),
            latin_listed: HashSet::new(),
            pin_listed: HashSet::new(),
            by_hand: Vec::new(),
            pack_scores: Counts::new(),
            pack_layers: Counts::new(),
            trie: SyllableTrie::default(),
            owned: HashSet::new(),
            owned_by_text: HashMap::new(),
            own_changes: ChangedTexts::default(),
            imports: None,
            import_base,
            promoted: HashSet::new(),
            imported_by_hand: HashSet::new(),
            import_same: RefCell::new(HashMap::new()),
            start_trie: OnceCell::new(),
            start_trie_of: Cell::new(-1),
            imports_epoch: 0,
            merged_base,
            merged_by_hand: HashSet::new(),
            merged_trie: merged.map(|file| MergedTrie { file, base: merged_base }),
            counts: Counts::new(),
            text_pairs: Counts::new(),
            followers: HashMap::new(),
            predicted: HashMap::new(),
            typed_texts: HashSet::new(),
            blocked_entries: HashSet::new(),
            blocked_readings: HashSet::new(),
            blocked_ids: RefCell::new(Counts::new()),
            total: 0.0,
            counts_version: 0,
            changes: 0,
            listings: 0,
            id_changes: ChangedTexts::default(),
            ids_dropped: 0,
            merged_chosen: BitSet::new(),
            merged_counted: 0,
            owned_base: BitSet::new(),
            typed_nodes: RefCell::new(TypedNodes::new(vocabulary_size, merged_base..import_base)),
            blocked_text_set: RefCell::new(None),
            held: HeldWords::none(),
            held_user: RefCell::default(),
            held_merged: RefCell::default(),
            held_imports: RefCell::default(),
            stale_checked: RefCell::default(),
            predictions_off: Box::new(|_, _| false),
            continuations: Continuations::default(),
            longs: RefCell::default(),
        }
    }

    pub fn vocabulary_size(&self) -> i32 {
        self.vocabulary_size
    }

    // ---- typed nodes ----

    fn reading_of(&self, word: i32) -> Option<&[i32]> {
        self.entries.get(&word).map(|e| e.syllables.as_slice())
    }

    fn typed_words(&self, visit: &mut dyn FnMut(i32)) {
        self.counts.for_each(|k, count| {
            if first(k) == NO_WORD && count > 0.0 {
                visit(second(k));
            }
        });
        for &w in &self.owned {
            visit(w);
        }
        for &w in &self.merged_by_hand {
            visit(w);
        }
    }

    fn nodes_added(&self, word: i32) {
        let m =
            Marking { dictionary: self.dictionary, merged: self.merged.as_deref(), reading: &|w| self.reading_of(w) };
        self.typed_nodes.borrow_mut().added(&m, word);
    }

    fn nodes_also_read(&self, word: i32, syllables: &[i32]) {
        let m =
            Marking { dictionary: self.dictionary, merged: self.merged.as_deref(), reading: &|w| self.reading_of(w) };
        self.typed_nodes.borrow_mut().also_read(&m, word, syllables);
    }

    fn nodes_stale(&self) {
        self.typed_nodes.borrow_mut().stale = true;
    }

    fn fresh_nodes(&self) -> std::cell::Ref<'_, TypedNodes> {
        if self.typed_nodes.borrow().stale {
            let m = Marking {
                dictionary: self.dictionary,
                merged: self.merged.as_deref(),
                reading: &|w| self.reading_of(w),
            };
            self.typed_nodes.borrow_mut().index(&m, &|visit| self.typed_words(visit));
        }
        self.typed_nodes.borrow()
    }

    /// How often the typed nodes were marked anew.
    pub fn nodes_indexed(&self) -> i32 {
        self.typed_nodes.borrow().indexed
    }

    /// Typed for good: a dictionary word added by hand, or pinned.
    pub fn kept(&self, word: i32) -> bool {
        self.typed_nodes.borrow().kept(word)
    }

    /// [word] typed at [syllables] besides the reading it was entered at.
    pub fn also_read(&mut self, word: i32, syllables: &[i32]) {
        self.nodes_also_read(word, syllables);
    }

    // ---- ids ----

    fn word_changed(&mut self, text: &[u16]) {
        self.id_changes.word(text);
    }

    /// Goes up as a user word gets or loses an id.
    pub fn ids_changed(&self) -> i32 {
        self.id_changes.count
    }

    pub fn texts_changed_since(&self, at: i32) -> Option<Vec<Text>> {
        self.id_changes.since(at)
    }

    pub fn entered(&mut self, id: i32, entry: Entry) {
        if (self.is_import(id) || self.is_merged(id)) && !self.entries.contains_key(&id) {
            self.word_changed(&entry.text);
        }
        if self.owned.contains(&id) {
            let was = self.entries.get(&id).map(|e| e.text.clone());
            self.owned_text(id, was.as_deref(), Some(&entry.text));
        }
        let had = self.entries.insert(id, entry);
        // the reading it had is still one it was typed at
        match had {
            Some(had) if self.count(id) > 0.0 => self.nodes_also_read(id, &had.syllables),
            None if self.typed(id) => self.nodes_added(id),
            _ => {}
        }
    }

    /// [entry] as the user's own word: in the trie if the dictionary lacks it, its reading and score theirs, for
    /// good (only [disown](Self::disown) takes it away).
    pub fn own(&mut self, entry: &Entry) -> i32 {
        let id = self.id_as_typed(entry);
        if self.owned.insert(id) {
            let text = self.entries.get(&id).map(|e| e.text.clone());
            self.owned_text(id, None, text.as_deref());
            self.changes += 1;
            self.long_changed(entry);
            self.owned_changed(id);
        }
        if self.is_import(id) {
            self.settle(id);
        }
        id
    }

    /// [entry] the user's no more: out of the trie unless their dictionaries or hand list have it.
    pub fn disown(&mut self, entry: &Entry) {
        let Some(&id) = self.ids.borrow().get(entry) else { return };
        if !self.owned.remove(&id) {
            return;
        }
        let text = self.entries.get(&id).map(|e| e.text.clone());
        self.owned_text(id, text.as_deref(), None);
        self.owned_changed(id);
        self.changes += 1;
        self.long_changed(entry);
        if self.is_import(id) {
            self.settle(id);
        } else if id >= self.vocabulary_size && !self.is_listed(id) {
            self.drop_own(entry, id);
        }
    }

    /// The imported words, each offered only where the input starts till owned, added or listed.
    pub fn attach_imports(&mut self, imports: &ImportedWords) {
        self.imports = Some(imports.clone());
        self.imports_epoch += 1;
        self.start_trie.take();
        self.start_trie_of.set(-1);
        self.changed_imports();
    }

    /// The imports as they are now: read anew.
    pub fn imports_changed(&mut self, imports: &ImportedWords) {
        if self.start_trie_of.get() != imports.grown {
            self.start_trie.take();
        }
        self.imports = Some(imports.clone());
        self.changed_imports();
    }

    fn changed_imports(&mut self) {
        // their places only grow today, but what a place holds is the imports' to say
        self.held_imports.get_mut().clear();
        self.changes += 1;
        self.listings += 1;
        self.id_changes.all();
        // blocked before it was imported, a word had no id to block, and the decoder asks by id alone
        for e in &self.blocked_entries {
            self.known_id(e);
        }
    }

    /// Only imported: offered where the input starts, never inside a sentence.
    pub fn start_only_word(&self, word: i32) -> bool {
        self.is_import(word)
            && self.imports.as_ref().is_some_and(|i| i.has(word - self.import_base))
            && !self.chosen_word(word)
            && !self.listed.contains(&word)
    }

    /// Only imported (see [start_only_word](Self::start_only_word)) and not since in the dictionary.
    pub fn is_imported(&self, entry: &Entry) -> bool {
        self.id_of(entry).is_some_and(|id| self.start_only_word(id)) && self.in_dictionary(entry) == NO_WORD
    }

    /// [text] at a reading it is only imported at, [preferred] (spelled) if one.
    pub fn imported_entry_of(&self, text: &[u16], preferred: Option<&[u16]>) -> Option<Entry> {
        let i = self.imports.as_ref()?;
        let entries: Vec<Entry> = i
            .places_of(text)
            .into_iter()
            .map(|p| Entry::new(i.text(p).to_vec(), i.syllables(p).to_vec()))
            .filter(|e| self.is_imported(e))
            .collect();
        entries.iter().find(|e| preferred.is_some_and(|p| e.spelled() == p)).or(entries.first()).cloned()
    }

    fn is_import(&self, id: i32) -> bool {
        id >= self.import_base
    }

    fn long_changed(&self, entry: &Entry) {
        if entry.syllables.len() >= long_words::MIN {
            self.longs.borrow_mut().changed();
        }
    }

    /// The sentences of the user's dictionary whose start [graph] reads (`completions`).
    pub fn completions(&self, graph: &SyllableGraph, max: usize, imports_typed: i32) -> Vec<Completion> {
        self.longs.borrow_mut().completions(self, graph, max, imports_typed)
    }

    /// For tests: what the last completions walked, both trees, and the trees made.
    pub fn long_work(&self) -> (i32, i32) {
        let l = self.longs.borrow();
        (l.walked, l.made)
    }

    /// For tests: whether the imported words are in their tree.
    pub fn imports_sorted(&self) -> bool {
        self.start_trie.get().is_some()
    }

    pub fn entry_ids(&self) -> std::cell::Ref<'_, HashMap<Entry, i32>> {
        self.ids.borrow()
    }

    pub fn imported_words(&self) -> Option<&ImportedWords> {
        self.imports.as_ref()
    }

    pub fn imports_epoch(&self) -> i32 {
        self.imports_epoch
    }

    pub fn import_id(&self, place: i32) -> i32 {
        self.import_base + place
    }

    /// The user's choice, or a dictionary word they added by hand.
    pub fn mine(&self, id: i32, entry: &Entry) -> bool {
        self.chosen_word(id)
            || (id < self.vocabulary_size && self.typed_nodes.borrow().added_by_hand(id, &entry.syllables))
    }

    /// An import the dictionary or the user's has as another word is that word.
    pub fn import_is_another(&self, entry: &Entry, id: i32) -> bool {
        self.ids.borrow().get(entry).is_some_and(|&i| i != id)
            || self.in_dictionary(entry) != NO_WORD
            || self.merged_id(entry) != NO_WORD
    }

    pub fn blocked_entry(&self, id: i32, entry: &Entry) -> bool {
        self.blocked_entries.contains(entry)
            || self.blocked_at(id, if id < self.vocabulary_size { self.find_node(&entry.syllables) } else { -1 })
    }

    fn kind_of(&self, id: i32) -> Kind {
        if self.is_import(id) {
            Kind::Import
        } else if self.is_merged_word(id) {
            Kind::Merged
        } else if id >= self.vocabulary_size {
            Kind::User
        } else {
            Kind::Base
        }
    }

    pub fn is_merged_word(&self, word: i32) -> bool {
        word >= self.merged_base && word < self.import_base
    }

    fn merged_id(&self, entry: &Entry) -> i32 {
        match self.merged.as_ref().map(|f| f.find_entry(entry)) {
            Some(p) if p >= 0 => self.merged_base + p,
            _ => NO_WORD,
        }
    }

    fn is_listed(&self, id: i32) -> bool {
        self.listed.contains(&id) || self.pin_listed.contains(&id) || self.is_merged_word(id)
    }

    fn typed_word(&self, word: i32) -> bool {
        self.count(word) > 0.0 || self.chosen_word(word) || self.kept(word)
    }

    /// The pinned words with their pinned readings: typed while pinned.
    pub fn set_pinned(&mut self, words: HashMap<i32, Vec<Vec<i32>>>) {
        self.typed_nodes.get_mut().set_pinned(words);
        self.changes += 1;
    }

    // [id] owned at [now] in place of [was]: both texts told the tables
    fn owned_text(&mut self, id: i32, was: Option<&[u16]>, now: Option<&[u16]>) {
        if let Some(was) = was {
            if let Some(ids) = self.owned_by_text.get_mut(was) {
                ids.retain(|&i| i != id);
                if ids.is_empty() {
                    self.owned_by_text.remove(was);
                }
            }
            self.own_changes.word(was);
        }
        if let Some(now) = now {
            self.owned_by_text.entry(now.to_vec()).or_default().push(id);
            self.own_changes.word(now);
        }
    }

    /// Goes up as a text may become or stop being one of [own_texts](Self::own_texts).
    pub fn own_texts_changed(&self) -> i32 {
        self.own_changes.count
    }

    /// The texts that may have become or stopped being own texts since [own_texts_changed](Self::own_texts_changed)
    /// was [at]; None where more changed than are kept.
    pub fn own_texts_changed_since(&self, at: i32) -> Option<Vec<Text>> {
        self.own_changes.since(at)
    }

    /// [text]'s place among [own_texts](Self::own_texts): its lowest owned, unblocked id; None where not one.
    pub fn own_text_at(&self, text: &[u16]) -> Option<i32> {
        let ids = self.owned_by_text.get(text)?;
        ids.iter().copied().filter(|id| self.entries.get(id).is_some_and(|e| !self.blocked_entries.contains(e))).min()
    }

    /// How often [text], one of [own_texts](Self::own_texts), was typed in its reading typed most, and that one's id.
    pub fn own_count(&self, text: &[u16]) -> Option<(f32, i32)> {
        let owned = |id: &i32| self.entries.get(id).is_some_and(|e| !self.blocked_entries.contains(e));
        let ids = self.owned_by_text.get(text)?.iter().copied().filter(owned);
        ids.map(|id| (self.counts.get(key(NO_WORD, id)), id)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)))
    }

    /// Whether [text] is one of [own_texts](Self::own_texts) or of the words the user's lists and dictionaries add.
    pub fn has_own_text(&self, text: &[u16]) -> bool {
        self.own_text_at(text).is_some() || self.has_listed_text(text)
    }

    fn has_listed_text(&self, text: &[u16]) -> bool {
        self.new_by_text.get(text).is_some_and(|ids| ids.iter().any(|id| self.listed.contains(id)))
    }

    fn owned_changed(&mut self, id: i32) {
        if (0..self.vocabulary_size).contains(&id) {
            let on = self.owned.contains(&id);
            self.owned_base.set_to(id, on);
        }
        self.merged_choice(id);
    }

    fn merged_choice(&mut self, id: i32) {
        let chosen = self.owned.contains(&id) || self.merged_by_hand.contains(&id);
        if self.is_merged_word(id) {
            self.merged_chosen.set_to(id - self.merged_base, chosen);
        }
        if chosen { self.nodes_added(id) } else { self.nodes_stale() }
    }

    fn counted(&mut self, word: i32, was: f32, now: f32) {
        if (was > 0.0) == (now > 0.0) {
            return;
        }
        if now > 0.0 {
            self.nodes_added(word)
        } else {
            self.nodes_stale()
        }
        if self.is_merged_word(word) {
            self.merged_counted += if now > 0.0 { 1 } else { -1 };
        }
    }

    /// A merged dictionary's log10 score for [id] (≤ 0); NaN for none or a word the user chose.
    pub fn merged_score(&self, id: i32) -> f32 {
        match self.merged.as_deref() {
            Some(file) if self.is_merged_word(id) && !self.chosen_word(id) => file.score(id - self.merged_base),
            _ => f32::NAN,
        }
    }

    fn import_id_of(&self, entry: &Entry) -> Option<i32> {
        let p = self.imports.as_ref()?.find(&entry.text, &entry.syllables);
        (p >= 0).then_some(self.import_base + p)
    }

    /// Made, merged or imported, without making one.
    pub fn id_of(&self, entry: &Entry) -> Option<i32> {
        if let Some(&id) = self.ids.borrow().get(entry) {
            return Some(id);
        }
        let merged = self.merged_id(entry);
        if merged != NO_WORD { Some(merged) } else { self.import_id_of(entry) }
    }

    // an imported word is in the trie while a whole word (own, listed, added), else offered from the start alone
    fn settle(&mut self, id: i32) {
        let whole = self.owned.contains(&id) || self.listed.contains(&id) || self.imported_by_hand.contains(&id);
        if whole == self.promoted.contains(&id) {
            return;
        }
        let syllables = match self.entries.get(&id) {
            Some(e) => e.syllables.clone(),
            None => match &self.imports {
                Some(i) => i.syllables((id - self.import_base) as usize).to_vec(),
                None => return,
            },
        };
        if whole {
            self.promoted.insert(id);
            self.trie.add(&syllables, id);
        } else {
            self.promoted.remove(&id);
            self.trie.remove(&syllables, id);
        }
    }

    pub fn owns(&self, word: i32) -> bool {
        if (0..self.vocabulary_size).contains(&word) { self.owned_base.get(word) } else { self.owned.contains(&word) }
    }

    pub fn clear_counts(&mut self) {
        self.counts.clear();
        self.text_pairs.clear();
        self.followers.clear();
        self.predicted.clear();
        self.typed_texts.clear();
        self.total = 0.0;
        self.merged_counted = 0;
        self.typed_nodes.get_mut().forget_readings(None);
        self.changes += 1;
        self.counts_version += 1;
    }

    /// [word]'s count; [entry], its reading, kept for [for_each_count](Self::for_each_count) if none yet.
    pub fn set_count(&mut self, word: i32, count: f32, entry: Option<&Entry>) {
        if let Some(entry) = entry {
            if !self.entries.contains_key(&word) {
                self.entered(word, entry.clone());
            } else if count > 0.0 {
                self.nodes_also_read(word, &entry.syllables);
            }
        }
        let k = key(NO_WORD, word);
        let was = self.counts.get(k);
        if was == count {
            return;
        }
        self.counts_version += 1;
        self.counts.set(k, count);
        self.counted(word, was, count);
        self.total += count - was;
        if was <= 0.0 && count > 0.0 {
            self.changes += 1;
            let text = self.text_with(word, self.entries.get(&word));
            self.typed_texts.insert(text);
        }
    }

    /// The readings [word] counts at, and no other: a use taken back may leave one.
    pub fn read_at(&mut self, word: i32, readings: Vec<Vec<i32>>) {
        let own = self.entries.get(&word).map(|e| &e.syllables);
        let others: Vec<Vec<i32>> = readings.into_iter().filter(|r| Some(r) != own).collect();
        self.typed_nodes.get_mut().read_at(word, others);
    }

    /// No word of [text] is counted.
    pub fn untyped(&mut self, text: &[u16]) {
        self.typed_texts.remove(text);
    }

    /// Counts were taken back, as after [clear_counts](Self::clear_counts).
    pub fn recounted(&mut self) {
        self.changes += 1;
        self.counts_version += 1;
    }

    /// The count of [next] after [prev]; [by_text]: [next] was put in by text alone, for 联想 only.
    pub fn set_pair(&mut self, prev: i32, next: i32, count: f32, by_text: bool) {
        self.counts_version += 1;
        if by_text {
            self.text_pairs.set(key(prev, next), count);
        } else {
            self.counts.set(key(prev, next), count);
        }
        if count > 0.0 {
            self.followers.entry(prev).or_default().insert(next);
        }
    }

    pub fn set_predicted(&mut self, prev: i32, next: i32, count: f32) {
        if count > 0.0 {
            self.predicted.entry(prev).or_default().insert(next, count);
        } else if let Some(p) = self.predicted.get_mut(&prev) {
            p.remove(&next);
        }
    }

    /// Each word put in right after [prev], and how often, by id.
    pub fn for_each_predicted(&self, prev: i32, visit: &mut dyn FnMut(i32, f32)) {
        if let Some(p) = self.predicted.get(&prev) {
            let mut words: Vec<(i32, f32)> = p.iter().map(|(&w, &c)| (w, c)).collect();
            words.sort_by_key(|&(w, _)| w);
            for (w, c) in words {
                visit(w, c);
            }
        }
    }

    fn text_with(&self, word: i32, entry: Option<&Entry>) -> Text {
        match entry {
            Some(e) => e.text.clone(),
            None if word < self.vocabulary_size => self.vocabulary.utf16(word as usize),
            None => self.text_of(word),
        }
    }

    /// Whether anything is learned of [words]: a count, a pair, or alone a word owned or made.
    pub fn has_learned(&self, words: &[Entry]) -> bool {
        let mut known: Vec<i32> = Vec::new();
        for w in words {
            if let Some(id) = self.id_of(w)
                && !known.contains(&id)
            {
                known.push(id);
            }
        }
        if known.is_empty() {
            return false;
        }
        if words.len() == 1 && (self.owns(known[0]) || self.is_made(known[0])) {
            return true;
        }
        // a pair's first word may never have been counted (read from the editor)
        known.iter().any(|&id| self.count(id) > 0.0)
            || self.counts.any(|k| known.contains(&first(k)) || known.contains(&second(k)))
            || self.text_pairs.any(|k| known.contains(&first(k)) || known.contains(&second(k)))
    }

    pub fn forget_counts(&mut self, forgotten: &HashSet<i32>) {
        self.counts_version += 1;
        self.counts.remove_if(|k| forgotten.contains(&first(k)) || forgotten.contains(&second(k)));
        self.predicted.retain(|k, _| !forgotten.contains(k));
        for p in self.predicted.values_mut() {
            p.retain(|k, _| !forgotten.contains(k));
        }
        self.text_pairs.remove_if(|k| forgotten.contains(&first(k)) || forgotten.contains(&second(k)));
        self.index_followers();
        self.index_typed();
        self.recompute_total();
        self.typed_nodes.get_mut().forget_readings(Some(forgotten));
    }

    fn recompute_total(&mut self) {
        let mut total = 0.0f32;
        let mut merged = 0;
        self.counts.for_each(|k, count| {
            if first(k) == NO_WORD {
                total += count;
                if count > 0.0 && self.is_merged_word(second(k)) {
                    merged += 1;
                }
            }
        });
        self.total = total;
        self.merged_counted = merged;
    }

    pub fn drop_own(&mut self, word: &Entry, id: i32) {
        self.ids_dropped += 1;
        self.word_changed(&word.text);
        if self.owned.remove(&id) {
            let text = self.entries.get(&id).map(|e| e.text.clone());
            self.owned_text(id, text.as_deref(), None);
            self.owned_changed(id);
        }
        self.trie.remove(&word.syllables, id);
        self.ids.borrow_mut().remove(word);
        self.entries.remove(&id);
    }

    /// Calls [word] for every counted word, then [pair] for every pair, each above 0; words counted by text alone
    /// have no entry and are left out.
    pub fn for_each_count(&self, word: &mut dyn FnMut(&Entry, f32), pair: &mut dyn FnMut(&Entry, &Entry, f32)) {
        self.counts.for_each(|k, count| {
            if first(k) == NO_WORD
                && count > 0.0
                && let Some(e) = self.entries.get(&second(k))
            {
                word(e, count);
            }
        });
        self.counts.for_each(|k, count| {
            let before = if first(k) == NO_WORD || count <= 0.0 { None } else { self.entries.get(&first(k)) };
            if let (Some(before), Some(e)) = (before, self.entries.get(&second(k))) {
                pair(before, e, count);
            }
        });
    }

    /// The chance the user types [word] after [prev] from the counts alone.
    pub fn probability(&self, prev: i32, word: i32) -> f32 {
        self.probability_with(prev, word, self.text_pairs.get(key(prev, word)))
    }

    /// [probability](Self::probability) without the pairs to text-only words, which are 联想's.
    pub fn decoder_probability(&self, prev: i32, word: i32) -> f32 {
        self.probability_with(prev, word, 0.0)
    }

    fn probability_with(&self, prev: i32, word: i32, by_text: f32) -> f32 {
        let count = self.counts.get(key(NO_WORD, word));
        if count == 0.0 {
            return 0.0;
        }
        let alone = count / (self.total + UNSEEN);
        if prev == NO_WORD {
            return alone;
        }
        let before = self.counts.get(key(NO_WORD, prev));
        if before == 0.0 {
            return alone;
        }
        (self.counts.get(key(prev, word)) + by_text + PRIOR * alone) / (before + PRIOR)
    }

    pub fn count(&self, word: i32) -> f32 {
        self.counts.get(key(NO_WORD, word))
    }

    /// Words the user typed after [prev] (联想), by id.
    pub fn for_each_after(&self, prev: i32, visit: &mut dyn FnMut(i32)) {
        if prev == NO_WORD {
            return;
        }
        if let Some(f) = self.followers.get(&prev) {
            let mut words: Vec<i32> = f.iter().copied().collect();
            words.sort_unstable();
            for w in words {
                if self.counts.get(key(prev, w)) > 0.0 || self.text_pairs.get(key(prev, w)) > 0.0 {
                    visit(w);
                }
            }
        }
    }

    fn index_followers(&mut self) {
        let mut followers: HashMap<i32, HashSet<i32>> = HashMap::new();
        self.counts.for_each(|k, _| {
            if first(k) != NO_WORD {
                followers.entry(first(k)).or_default().insert(second(k));
            }
        });
        self.text_pairs.for_each(|k, _| {
            followers.entry(first(k)).or_default().insert(second(k));
        });
        self.followers = followers;
    }

    fn index_typed(&mut self) {
        let mut typed = HashSet::new();
        self.counts.for_each(|k, count| {
            if first(k) == NO_WORD
                && count > 0.0
                && let Some(e) = self.entries.get(&second(k))
            {
                typed.insert(e.text.clone());
            }
        });
        self.typed_texts = typed;
    }

    pub fn id(&mut self, entry: &Entry) -> i32 {
        if let Some(&id) = self.ids.borrow().get(entry) {
            return id;
        }
        let mut id = self.in_dictionary(entry);
        if id == NO_WORD {
            id = self.merged_id(entry);
        }
        if id == NO_WORD {
            id = self.import_id_of(entry).unwrap_or(NO_WORD);
        }
        if id == NO_WORD {
            id = self.vocabulary_size + self.new_words.len() as i32;
            self.new_words.push(entry.clone());
            self.new_by_text.entry(entry.text.clone()).or_default().push(id);
            self.same_text.push(self.index.map_or(NO_WORD, |i| i.find(&entry.text)));
            self.by_hand.push(false);
            self.changes += 1;
            self.word_changed(&entry.text);
            self.trie.add(&entry.syllables, id);
            self.entries.insert(id, entry.clone());
        }
        self.ids.borrow_mut().insert(entry.clone(), id);
        if self.blocked_entries.contains(entry) && id >= self.vocabulary_size {
            self.resolve_block(entry, id, true);
        }
        id
    }

    /// As typed: a dictionary word is then read so, not as listed or blocked.
    pub fn id_as_typed(&mut self, entry: &Entry) -> i32 {
        let id = self.id(entry);
        self.entered(id, entry.clone());
        id
    }

    /// Lists [entry] from the user's dictionaries: forgetting drops what was learned but leaves it typable.
    pub fn list(&mut self, entry: &Entry) -> i32 {
        let id = self.id(entry);
        if self.listed.insert(id) || self.latin_listed.remove(&id) {
            self.listings += 1;
        }
        if self.is_import(id) {
            self.settle(id);
        }
        id
    }

    pub fn list_latin(&mut self, entry: &Entry) -> i32 {
        let id = self.id(entry);
        if self.listed.insert(id) {
            self.latin_listed.insert(id);
        }
        id
    }

    /// [list](Self::list)s [entry] as added by hand: scored as the model's word of its text.
    pub fn list_by_hand(&mut self, entry: &Entry) -> i32 {
        let id = self.list(entry);
        self.long_changed(entry);
        match self.kind_of(id) {
            Kind::Import => {
                self.imported_by_hand.insert(id);
            }
            Kind::Merged => {
                self.merged_by_hand.insert(id);
                self.merged_choice(id);
            }
            Kind::User => self.by_hand[(id - self.vocabulary_size) as usize] = true,
            // the dictionary's own word stays the dictionary's, but the user named it: typed
            Kind::Base => {
                let m = Marking {
                    dictionary: self.dictionary,
                    merged: self.merged.as_deref(),
                    reading: &|w| self.reading_of(w),
                };
                self.typed_nodes.borrow_mut().by_hand(&m, id, &entry.syllables, true);
            }
        }
        id
    }

    /// [entry] no longer added by hand: listed till the next start, but scored as unknown unless owned.
    pub fn unlist_by_hand(&mut self, entry: &Entry) {
        let Some(&id) = self.ids.borrow().get(entry) else { return };
        self.long_changed(entry);
        match self.kind_of(id) {
            Kind::Import => {
                self.imported_by_hand.remove(&id);
            }
            Kind::Merged => {
                self.merged_by_hand.remove(&id);
            }
            Kind::User => self.by_hand[(id - self.vocabulary_size) as usize] = false,
            Kind::Base => {
                let m = Marking {
                    dictionary: self.dictionary,
                    merged: self.merged.as_deref(),
                    reading: &|w| self.reading_of(w),
                };
                self.typed_nodes.borrow_mut().by_hand(&m, id, &entry.syllables, false);
            }
        }
        self.merged_choice(id);
    }

    /// [entry], added by hand, deleted at once: unlisted and out of the trie unless owned.
    pub fn unlist(&mut self, entry: &Entry) {
        let Some(&id) = self.ids.borrow().get(entry) else { return };
        self.unlist_by_hand(entry);
        if !self.listed.remove(&id) {
            return;
        }
        if !self.latin_listed.remove(&id) {
            self.listings += 1;
        }
        self.changes += 1;
        // a merged dictionary's word stays its own
        if self.is_import(id) {
            self.settle(id);
        } else if id >= self.vocabulary_size && !self.is_listed(id) && !self.owned.contains(&id) {
            self.drop_own(entry, id);
        }
    }

    /// Lists the Latin [entries] pins have, and takes off those of before that are no longer among them: one the
    /// dictionary lacks where it has another word of the same letters (Store by store), and no other list has.
    pub fn list_pinned(&mut self, entries: &[Entry]) {
        let mut now = HashSet::new();
        for e in entries {
            let node = self.find_node(&e.syllables);
            let another_form = node >= 0 && self.dictionary.word_count(node) > 0;
            if another_form && self.in_dictionary(e) == NO_WORD {
                let id = self.id(e);
                if !self.is_merged_word(id) && !self.is_import(id) {
                    now.insert(id);
                }
            }
        }
        let was = std::mem::replace(&mut self.pin_listed, now);
        for id in was {
            if !self.is_listed(id)
                && !self.owned.contains(&id)
                && let Some(e) = self.entries.get(&id).cloned()
            {
                self.changes += 1;
                self.drop_own(&e, id);
            }
        }
    }

    /// Whether a pin alone has [entry]: the user's lists and English's words may still list it.
    pub fn pinned_alone(&self, entry: &Entry) -> bool {
        self.ids
            .borrow()
            .get(entry)
            .is_some_and(|id| self.pin_listed.contains(id) && !self.listed.contains(id) && !self.owned.contains(id))
    }

    /// Lists a word pack's word of [layer], scored [score] if the model lacks it (id at or past [model_words]).
    pub fn list_scored(&mut self, entry: &Entry, score: f32, layer: i32, model_words: i32) -> i32 {
        assert!(score <= 0.0 && score.is_finite(), "score {score}");
        let id = self.list(entry);
        if id >= model_words {
            self.pack_scores.set(id as i64, score);
            self.pack_layers.set(id as i64, layer as f32);
        }
        id
    }

    pub fn added_by_hand(&self, word: i32) -> bool {
        match self.kind_of(word) {
            Kind::Import => self.imported_by_hand.contains(&word),
            Kind::Merged => self.merged_by_hand.contains(&word),
            Kind::User => self.by_hand.get((word - self.vocabulary_size) as usize).copied().unwrap_or(false),
            Kind::Base => false,
        }
    }

    /// The user's choice (owned or added by hand): the one test of whether its reading and score are the user's.
    pub fn chosen_word(&self, word: i32) -> bool {
        if self.is_merged_word(word) {
            self.merged_chosen.get(word - self.merged_base)
        } else {
            self.added_by_hand(word) || self.owns(word)
        }
    }

    /// A pack's log10 probability for [id], or NaN.
    pub fn score(&self, id: i32) -> f32 {
        self.pack_scores.get_or(id as i64, f32::NAN)
    }

    /// Where [entry] comes from as the record files it: [Row::ADDED], [Row::IMPORTED], [Row::DICTIONARY], else
    /// [Row::NONE].
    pub fn origin(&self, entry: &Entry) -> i32 {
        let id = self.id_of(entry);
        if id.is_some_and(|id| self.added_by_hand(id)) {
            Row::ADDED
        } else if id.is_some_and(|id| self.is_listed(id))
            || self.in_dictionary(entry) != NO_WORD
            || self.merged_id(entry) != NO_WORD
        {
            Row::DICTIONARY
        } else if id.is_some_and(|id| self.start_only_word(id)) {
            Row::IMPORTED
        } else {
            Row::NONE
        }
    }

    pub fn is_made(&self, id: i32) -> bool {
        id >= self.vocabulary_size && !self.is_listed(id) && !self.is_import(id)
    }

    /// `known`, for a reader while the decoder holds the model: the id cache filled and a blocked entry's id
    /// resolved as `id` does them, through the cells, since what a later read sees hangs on them.
    pub fn known_id(&self, entry: &Entry) -> i32 {
        if !self.knows(entry) {
            return NO_WORD;
        }
        if let Some(&id) = self.ids.borrow().get(entry) {
            return id;
        }
        let mut id = self.in_dictionary(entry);
        if id == NO_WORD {
            id = self.merged_id(entry);
        }
        if id == NO_WORD {
            id = self.import_id_of(entry).unwrap_or(NO_WORD);
        }
        self.ids.borrow_mut().insert(entry.clone(), id);
        // resolve_block's for an id past the dictionary, which touches no reading
        if self.blocked_entries.contains(entry) && id >= self.vocabulary_size {
            self.blocked_ids.borrow_mut().add(id as i64, 1.0);
        }
        id
    }

    pub fn known(&mut self, entry: &Entry) -> i32 {
        self.known_id(entry)
    }

    /// The ids of [text], user's and dictionary's: those a pair after it goes on from.
    pub fn ids_of_text(&self, text: &[u16]) -> Vec<i32> {
        let mut out = Vec::with_capacity(2);
        if let Some(i) = self.index {
            let id = i.find(text);
            if id >= 0 {
                out.push(id);
            }
        }
        if let Some(ids) = self.new_by_text.get(text) {
            for &id in ids {
                if self.entries.get(&id).is_some_and(|e| self.ids.borrow().contains_key(e)) && !out.contains(&id) {
                    out.push(id);
                }
            }
        }
        if let Some(i) = &self.imports {
            for place in i.places_of(text) {
                let id = self.import_base + place as i32;
                if self.entries.contains_key(&id) && !out.contains(&id) {
                    out.push(id);
                }
            }
        }
        // a merged word's, typed or not: one committed in a table or handwriting is paired under it
        if let Some(file) = self.merged.as_deref() {
            file.for_each_of_text(text, |place| {
                let id = self.merged_base + place;
                if place < file.trie_words && !out.contains(&id) {
                    out.push(id);
                }
            });
        }
        out
    }

    fn find_node(&self, syllables: &[i32]) -> i32 {
        let mut node = PinyinDictionary::ROOT;
        for &s in syllables {
            if node < 0 {
                return -1;
            }
            node = self.dictionary.child(node, s);
        }
        node
    }

    pub fn in_dictionary(&self, entry: &Entry) -> i32 {
        self.word_at(self.find_node(&entry.syllables), &entry.text)
    }

    fn word_at(&self, node: i32, text: &[u16]) -> i32 {
        if node < 0 {
            return NO_WORD;
        }
        for i in 0..self.dictionary.word_count(node) {
            let w = self.dictionary.word(node, i);
            let v = self.vocabulary;
            if v.length(w as usize) == text.len() && v.starts_with(w as usize, text) {
                return w;
            }
        }
        NO_WORD
    }

    /// Blocks [entry] so it is never offered; whether there is such a word.
    pub fn block(&mut self, entry: &Entry) -> bool {
        if self.blocked_entries.contains(entry) {
            return true;
        }
        *self.blocked_text_set.get_mut() = None;
        // its id first: one given it now while blocked would be blocked twice
        let known = self.known(entry) != NO_WORD;
        let id = self.id_ever(entry);
        self.blocked_entries.insert(entry.clone());
        self.own_changes.word(&entry.text);
        self.changes += 1;
        if id != NO_WORD {
            self.resolve_block(entry, id, true);
        }
        known
    }

    // [entry]'s id though its import is taken back: imported again it has the same
    fn id_ever(&mut self, entry: &Entry) -> i32 {
        let id = self.known(entry);
        if id == NO_WORD { self.ids.get_mut().get(entry).copied().unwrap_or(NO_WORD) } else { id }
    }

    pub fn blocks_text(&self, text: &[u16]) -> bool {
        let mut set = self.blocked_text_set.borrow_mut();
        set.get_or_insert_with(|| self.blocked_entries.iter().map(|e| e.text.clone()).collect()).contains(text)
    }

    /// Whether the sentence [text] is blocked whole as [words] read it.
    pub fn blocks_sentence(&self, text: &[u16], words: impl FnOnce() -> Option<Vec<Entry>>) -> bool {
        self.blocks_text(text) && words().is_some_and(|w| self.blocked_entries.contains(&Entry::of(text.to_vec(), &w)))
    }

    pub fn unblock(&mut self, entry: &Entry) {
        if !self.blocked_entries.contains(entry) {
            return;
        }
        // its id while still blocked: a block not yet counted under it is, before it is taken off
        let id = self.id_ever(entry);
        self.blocked_entries.remove(entry);
        self.own_changes.word(&entry.text);
        *self.blocked_text_set.get_mut() = None;
        self.changes += 1;
        if id != NO_WORD {
            self.resolve_block(entry, id, false);
        }
    }

    // a dictionary word is blocked at its node, one reading of several
    fn resolve_block(&mut self, entry: &Entry, id: i32, add: bool) {
        if id < self.vocabulary_size {
            let reading = key(self.find_node(&entry.syllables), id);
            if add {
                self.blocked_readings.insert(reading);
            } else {
                self.blocked_readings.remove(&reading);
            }
        }
        self.blocked_ids.borrow_mut().add(id as i64, if add { 1.0 } else { -1.0 });
    }

    pub fn blocked_at(&self, word: i32, node: i32) -> bool {
        self.is_held(word)
            || (self.blocked_ids.borrow().get(word as i64) > 0.0
                && (word >= self.vocabulary_size || self.blocked_readings.contains(&key(node, word))))
            || (self.merged_stale && self.in_stale_base(word))
    }

    pub fn blocked_any(&self, word: i32) -> bool {
        self.is_held(word)
            || self.blocked_ids.borrow().get(word as i64) > 0.0
            || (self.merged_stale && self.in_stale_base(word))
    }

    pub fn held(&self) -> &Arc<HeldWords> {
        &self.held
    }

    /// The words 生僻字屏蔽 holds back; a new one counts as a change.
    pub fn set_held(&mut self, value: Arc<HeldWords>) {
        if Arc::ptr_eq(&value, &self.held) {
            return;
        }
        self.held = value;
        self.held_user.get_mut().clear();
        self.held_merged.get_mut().clear();
        self.held_imports.get_mut().clear();
        self.changes += 1;
    }

    fn is_held(&self, word: i32) -> bool {
        let h = &self.held;
        if h.is_none() || word < 0 {
            return false;
        }
        match self.kind_of(word) {
            Kind::Base => h.has(word),
            Kind::User => self.held_user.borrow_mut().of(word - self.vocabulary_size, || self.text_of(word), &h.gate),
            Kind::Merged => self.held_merged.borrow_mut().of(word - self.merged_base, || self.text_of(word), &h.gate),
            Kind::Import => self.held_imports.borrow_mut().of(word - self.import_base, || self.text_of(word), &h.gate),
        }
    }

    fn in_stale_base(&self, word: i32) -> bool {
        if !self.is_merged_word(word) {
            return false;
        }
        let place = word - self.merged_base;
        let mut s = self.stale_checked.borrow_mut();
        if !s.0.get(place) {
            s.0.set(place);
            let file = self.merged.as_deref().expect("a merged word has its file");
            if self.in_dictionary(&file.entry(place)) != NO_WORD {
                s.1.set(place);
            }
        }
        s.1.get(place)
    }

    /// Predictions the user turned off after a word, from the record.
    pub fn set_predictions_off(&mut self, off: PredictionsOff) {
        self.predictions_off = off;
    }

    pub fn not_predicted(&self, prev: &[u16], next: &[u16]) -> bool {
        (self.predictions_off)(prev, next)
    }

    /// The rests of whole phrases [before] ends a start of, none turned off, blocked or with a held character.
    pub fn continuations_after(&self, before: &[u16], starts: &[i32], last: &[u16], limit: usize) -> Vec<Found> {
        self.continuations.find(before, starts, last, limit, &|whole| {
            !(self.predictions_off)(&[], whole)
                && !self.blocked_entries.iter().any(|e| contains(whole, &e.text))
                && !self.held.gate.holds(whole)
        })
    }

    pub fn continuations_after_default(&self, before: &[u16], starts: &[i32], last: &[u16]) -> Vec<Found> {
        self.continuations_after(before, starts, last, continuations::LIMIT)
    }

    /// The user's own words, not blocked, with their counts, by id.
    pub fn own_words(&self) -> Vec<(Entry, f32)> {
        let mut ids: Vec<i32> = self.owned.iter().copied().collect();
        ids.sort_unstable();
        ids.into_iter()
            .filter_map(|id| {
                let e = self.entries.get(&id)?;
                (!self.blocked_entries.contains(e)).then(|| (e.clone(), self.counts.get(key(NO_WORD, id))))
            })
            .collect()
    }

    /// The texts of the user's dictionaries, packs and added words, blocked ones too, for the other input methods:
    /// by id, then the imports by place.
    pub fn listed_texts(&self) -> Vec<Text> {
        let mut out: Vec<Text> = Vec::new();
        let mut seen: HashSet<Text> = HashSet::new();
        self.for_each_listed(&mut |t| {
            if seen.insert(t.to_vec()) {
                out.push(t.to_vec());
            }
        });
        out
    }

    /// [listed_texts](Self::listed_texts), one listed in two readings or twice told each time.
    pub fn for_each_listed(&self, put: &mut dyn FnMut(&[u16])) {
        let mut ids: Vec<i32> = self.listed.iter().copied().filter(|id| !self.latin_listed.contains(id)).collect();
        ids.sort_unstable();
        for id in ids {
            let text = match self.entries.get(&id) {
                Some(e) => Some(e.text.clone()),
                None if id < self.vocabulary_size => Some(self.vocabulary.utf16(id as usize)),
                None if self.is_merged_word(id) => Some(self.text_of(id)),
                None => None,
            };
            if let Some(t) = text {
                put(&t);
            }
        }
        // imports too: the tables offer them as a dictionary's, after their own
        if let Some(i) = &self.imports {
            for p in i.live_places(None) {
                put(i.text(p));
            }
        }
    }

    pub fn dictionary_file(&self) -> Option<&DictionaryFile<'d>> {
        self.merged.as_deref()
    }

    /// The merged file as held, for what outlives a borrow of the model (a table's index of it).
    pub fn merged(&self) -> Option<&Arc<DictionaryFile<'d>>> {
        self.merged.as_ref()
    }

    /// The texts of the user's own words, not blocked, for the other input methods.
    pub fn own_texts(&self) -> Vec<Text> {
        let mut seen = HashSet::new();
        self.own_words().into_iter().map(|(e, _)| e.text).filter(|t| seen.insert(t.clone())).collect()
    }

    /// By reading.
    pub fn entries_of(&self, text: &[u16]) -> Vec<Entry> {
        let mut out: Vec<Entry> = self.ids.borrow().keys().filter(|e| e.text == text).cloned().collect();
        out.sort();
        out
    }

    /// [e]'s text under every reading it has here, the dictionary's, the user's own and the user's dictionaries'; [e],
    /// which may be read a character at a time, where it has none.
    pub fn however_read(&self, e: &Entry) -> Vec<Entry> {
        let text = &e.text[..];
        let mut out = self.entries_of(text);
        let read = word_text::readings_of(self.dictionary, self.vocabulary, text);
        out.extend(read.into_iter().map(|syllables| Entry { text: text.to_vec(), syllables }));
        if let Some(file) = self.merged.as_deref() {
            file.for_each_of_text(text, |place| out.push(file.entry(place)));
        }
        if let Some(i) = &self.imports {
            out.extend(i.places_of(text).into_iter().map(|p| Entry::new(text.to_vec(), i.syllables(p).to_vec())));
        }
        out.sort();
        out.dedup();
        if out.is_empty() { vec![e.clone()] } else { out }
    }

    /// Which model this is: no other made in the process has it.
    pub fn serial(&self) -> i64 {
        self.serial
    }

    /// The reading of [text] typed most among made words the dictionary lacks, still known.
    pub fn new_entry_of(&self, text: &[u16]) -> Option<Entry> {
        let mut best: Option<(&Entry, f32)> = None;
        for &id in self.new_by_text.get(text).map(Vec::as_slice).unwrap_or(&[]) {
            let e = &self.new_words[(id - self.vocabulary_size) as usize];
            let Some(&known) = self.ids.borrow().get(e) else { continue };
            let c = self.counts.get(key(NO_WORD, known));
            if best.is_none_or(|(_, b)| c > b) {
                best = Some((e, c));
            }
        }
        best.map(|(e, _)| e.clone()).or_else(|| self.merged_entry_of(text))
    }

    // a merged dictionary's best-ranked reading of text, never typed in pinyin
    fn merged_entry_of(&self, text: &[u16]) -> Option<Entry> {
        let file = self.merged.as_deref()?;
        let mut best = -1;
        file.for_each_of_text(text, |place| {
            if place < file.trie_words && (best < 0 || file.score(place) > file.score(best)) {
                best = place;
            }
        });
        (best >= 0).then(|| file.entry(best))
    }

    pub fn typed_text(&self, text: &[u16]) -> bool {
        self.typed_texts.contains(text)
    }

    pub fn has_text(&self, text: &[u16]) -> bool {
        self.ids.borrow().keys().any(|e| e.text == text)
    }

    pub fn knows(&self, entry: &Entry) -> bool {
        self.ids.borrow().get(entry).is_some_and(|&id| !self.gone(id))
            || self.in_dictionary(entry) != NO_WORD
            || self.merged_id(entry) != NO_WORD
            || self.import_id_of(entry).is_some()
    }

    // an imported word's id whose batch was undone or word deleted, and nothing else the user's
    fn gone(&self, id: i32) -> bool {
        self.is_import(id)
            && !self.imports.as_ref().is_some_and(|i| i.has(id - self.import_base))
            && !self.owned.contains(&id)
            && !self.listed.contains(&id)
            && !self.imported_by_hand.contains(&id)
    }

    /// Whether [text] is a dictionary word in any reading, or a user dictionary's or added one.
    pub fn knows_text(&self, text: &[u16]) -> bool {
        self.index.is_some_and(|i| i.find(text) >= 0)
            || self.has_listed_text(text)
            || self.merged.as_deref().is_some_and(|m| m.has_text(text))
    }

    /// How many words the user added, forgotten ones too: no id is given twice.
    pub fn size(&self) -> usize {
        self.new_words.len()
    }

    /// Of the trie's, the imports' and the merged file's words.
    pub fn text_of(&self, word: i32) -> Text {
        match self.kind_of(word) {
            Kind::Import => self.imports.as_ref().expect("imports").text((word - self.import_base) as usize).to_vec(),
            Kind::Merged => self.merged.as_deref().expect("a merged file").text(word - self.merged_base),
            Kind::User | Kind::Base => self.new_words[(word - self.vocabulary_size) as usize].text.clone(),
        }
    }

    /// The user's reading only while chosen: a forgotten dictionary word's kept entry would learn it back at that
    /// reading, and an imported word's possibly wrong reading would take the dictionary's arc.
    pub fn reading(&self, word: i32) -> Option<Vec<i32>> {
        if !self.chosen_word(word) {
            return None;
        }
        if let Some(e) = self.entries.get(&word) {
            return Some(e.syllables.clone());
        }
        match self.kind_of(word) {
            Kind::Import => self.imports.as_ref().map(|i| i.syllables((word - self.import_base) as usize).to_vec()),
            Kind::Merged => self.merged.as_deref().map(|m| m.syllables(word - self.merged_base)),
            Kind::User | Kind::Base => {
                self.new_words.get((word - self.vocabulary_size) as usize).map(|e| e.syllables.clone())
            }
        }
    }

    pub fn add(&mut self, first_word: i32, second_word: i32, count: f32) {
        let k = key(first_word, second_word);
        let was = self.counts.get(k);
        if first_word == NO_WORD && was == 0.0 {
            self.changes += 1;
        }
        self.counts_version += 1;
        self.counts.add(k, count);
        if first_word == NO_WORD {
            let now = self.counts.get(k);
            self.counted(second_word, was, now);
            self.total += count;
        } else {
            self.followers.entry(first_word).or_default().insert(second_word);
        }
        if first_word == NO_WORD
            && self.counts.get(k) > 0.0
            && let Some(e) = self.entries.get(&second_word)
        {
            let t = e.text.clone();
            self.typed_texts.insert(t);
        }
    }

    /// The model's word for [word]: for a user word whose text the model has (added or typed), that word.
    pub fn model_word_of(&self, word: i32) -> i32 {
        if word < self.vocabulary_size {
            return word;
        }
        if self.is_import(word) || self.is_merged_word(word) {
            if !self.chosen_word(word) {
                return word;
            }
            let same = *self
                .import_same
                .borrow_mut()
                .entry(word)
                .or_insert_with(|| self.index.map_or(NO_WORD, |i| i.find(&self.text_of(word))));
            return if same == NO_WORD { word } else { same };
        }
        let same = self.same_text[(word - self.vocabulary_size) as usize];
        if same == NO_WORD || !self.chosen_word(word) { word } else { same }
    }

    pub fn layer(&self, word: i32) -> i32 {
        self.pack_layers.get_or(word as i64, -1.0) as i32
    }
}

fn contains(haystack: &[u16], needle: &[u16]) -> bool {
    needle.is_empty() || haystack.windows(needle.len()).any(|w| w == needle)
}

impl UserWords for UserModel<'_> {
    fn child(&self, node: i32, syllable: i32) -> i32 {
        self.trie.child(node, syllable)
    }

    fn child_count(&self, node: i32) -> i32 {
        self.trie.child_count(node)
    }

    fn word_count(&self, node: i32) -> i32 {
        self.trie.word_count(node)
    }

    fn word(&self, node: i32, index: i32) -> i32 {
        self.trie.word(node, index)
    }

    fn text(&self, word: i32) -> Vec<u16> {
        self.text_of(word)
    }

    fn blocked(&self, word: i32, node: i32) -> bool {
        self.blocked_at(word, node)
    }

    fn start_only(&self, word: i32) -> bool {
        self.start_only_word(word)
    }

    fn start_words(&self) -> Option<&dyn StartWords> {
        let imports = self.imports.as_ref().filter(|i| i.size > 0)?;
        // rebuilt as words come, not as they go: those gone start_only leaves out
        let trie = self.start_trie.get_or_init(|| {
            self.start_trie_of.set(imports.grown);
            let live: Vec<i32> = (0..imports.places() as i32).filter(|&p| imports.has(p)).collect();
            let mut sorted = long_words::sort(&live, &ImportKeys(imports));
            // one the dictionary or the user's has as another word is that word
            let other: HashSet<i32> = self
                .ids
                .borrow()
                .iter()
                .map(|(e, &id)| (imports.find(&e.text, &e.syllables), id))
                .filter(|&(place, id)| place >= 0 && id != self.import_base + place)
                .map(|(place, _)| place)
                .collect();
            // the dictionary's nodes down the last one's syllables: the next one's first are mostly the same
            let mut path: Vec<(i32, i32)> = Vec::new();
            sorted.retain(|&p| {
                let (text, syllables) = (imports.text(p as usize), imports.syllables(p as usize));
                let same = path.iter().zip(syllables).take_while(|(a, b)| a.0 == **b).count();
                path.truncate(same);
                for &s in &syllables[same..] {
                    let node = path.last().map_or(PinyinDictionary::ROOT, |n| n.1);
                    path.push((s, if node < 0 { -1 } else { self.dictionary.child(node, s) }));
                }
                let node = path.last().map_or(PinyinDictionary::ROOT, |n| n.1);
                !other.contains(&p)
                    && self.word_at(node, text) == NO_WORD
                    && self.merged.as_ref().is_none_or(|f| f.find(text, syllables) < 0)
            });
            ImportTrie::new(imports, self.import_base, sorted)
        });
        Some(trie)
    }

    fn merged_words(&self) -> Option<&dyn StartWords> {
        self.merged_trie.as_ref().map(|t| t as &dyn StartWords)
    }

    fn is_merged(&self, word: i32) -> bool {
        self.is_merged_word(word)
    }

    fn serial(&self) -> Option<i64> {
        Some(UserModel::serial(self))
    }

    // the trie's places only: one past trie_words is a base word's, in no trie
    fn for_each_merged_of_text(&self, text: &[u16], visit: &mut dyn FnMut(i32)) {
        if let Some(file) = self.merged.as_deref() {
            file.for_each_of_text(text, |p| {
                if p < file.trie_words {
                    visit(self.merged_base + p);
                }
            });
        }
    }

    fn any_merged_chosen(&self) -> bool {
        !self.merged_chosen.is_empty()
    }

    fn any_merged_counted(&self) -> bool {
        self.merged_counted > 0
    }

    fn chosen(&self, word: i32) -> bool {
        self.chosen_word(word)
    }

    fn blocked_anyhow(&self, word: i32) -> bool {
        self.blocked_any(word)
    }

    fn blocks_text(&self, text: &[u16]) -> bool {
        UserModel::blocks_text(self, text)
    }

    fn count(&self, word: i32) -> f32 {
        UserModel::count(self, word)
    }

    fn typed_text(&self, text: &[u16]) -> bool {
        UserModel::typed_text(self, text)
    }

    fn typed(&self, word: i32) -> bool {
        self.typed_word(word)
    }

    fn typed_below(&self, node: i32) -> bool {
        self.fresh_nodes().below(node)
    }

    fn next_typed_below(&self, from: i32) -> i32 {
        self.fresh_nodes().next_below(from)
    }

    fn merged_typed_below(&self, node: i32) -> bool {
        self.fresh_nodes().merged_below(node)
    }

    fn model_word(&self, word: i32) -> i32 {
        self.model_word_of(word)
    }
}

impl PackLayers for UserModel<'_> {
    fn layer_of(&self, word: i32) -> i32 {
        self.layer(word)
    }

    fn model_word(&self, word: i32) -> i32 {
        self.model_word_of(word)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::PinyinData;
    use crate::user::CharGate;

    // the glide and coarse caches are keyed by it: a model made where a dropped one was is still another
    #[test]
    fn each_model_has_a_serial_of_its_own() {
        let buf = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data"))
            .expect("fixture.data");
        let data = PinyinData::open(&buf, true).expect("the fixture opens");
        let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
        let first = UserModel::new(&data.dictionary, &data.vocabulary, Some(&index), None, false).serial();
        let second = UserModel::new(&data.dictionary, &data.vocabulary, Some(&index), None, false).serial();
        assert_ne!(first, second);
    }

    #[test]
    fn since_a_later_count_is_unknown() {
        let mut c = ChangedTexts::default();
        c.word(&[1]);
        c.word(&[2]);
        assert_eq!(c.since(1), Some(vec![vec![2]]));
        assert_eq!(c.since(2), Some(vec![]));
        assert_eq!(c.since(3), None);
        assert_eq!(c.since(-1), None);
    }

    // @Uat("WD-56")
    #[test]
    fn the_user_model_asks_its_words_as_the_dictionarys_and_the_users_by_text() {
        let buf = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data"))
            .expect("fixture.data");
        let data = PinyinData::open(&buf, true).expect("the fixture opens");
        let mut model = UserModel::new(&data.dictionary, &data.vocabulary, None, None, false);
        let u = |s: &str| s.encode_utf16().collect::<Text>();
        let word = |text: &str, n: usize| Entry::new(u(text), vec![crate::pinyin::syllables().id("da"); n]);
        let text_of =
            |id: usize| -> Text { (0..data.vocabulary.length(id)).map(|i| data.vocabulary.char_at(id, i)).collect() };
        let ids = || 0..data.vocabulary.size();
        let held_char = text_of(ids().find(|&id| text_of(id).len() == 1).expect("a word of one character"));
        let held = held_char.clone();
        let gate = CharGate::of(move |cp| cp == held[0] as u32 || cp == '龘' as u32);
        let mine = model.own(&word("龘龘", 2));
        let before = model.changes;
        let holds = HeldWords::of(gate, &data.vocabulary);
        model.set_held(holds.clone());
        // a new HeldWords is a change, so a glide's cache reads the model anew; the same again is none
        assert!(model.changes > before);
        let now = model.changes;
        model.set_held(holds.clone());
        assert_eq!(model.changes, now);
        for id in ids() {
            assert_eq!(model.blocked_anyhow(id as i32), text_of(id).contains(&held_char[0]), "{id}");
        }
        assert!(mine >= data.vocabulary.size() as i32);
        assert!(model.blocked_anyhow(mine));
        let free = model.own(&word("大大", 2));
        assert!(!model.blocked_anyhow(free));
        // a whole phrase learned with 龘 is not continued after 大; one without it is
        model.continuations.set(&u("大龘大"), 3, 5, 3);
        model.continuations.set(&u("大大好"), 3, 5, 3);
        let after = |m: &UserModel| {
            let mut rest: Vec<Text> =
                m.continuations_after(&u("大"), &[0], &u("大"), 9).into_iter().map(|f| f.rest).collect();
            rest.sort();
            rest
        };
        assert_eq!(after(&model), [u("大好")]);
        model.set_held(HeldWords::none());
        assert!(!model.blocked_anyhow(mine));
        assert_eq!(after(&model), [u("大好"), u("龘大")]);
    }
}
