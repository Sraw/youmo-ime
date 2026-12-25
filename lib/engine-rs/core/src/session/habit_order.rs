// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::commit_recorder::CommitRecorder;
use super::enforced::{self, Item as Enforce, Kind as EnforceKind};
use super::prediction_order::Rank;
use super::reading::{Reading, reading};
use super::{ById, Cand, cand, holds};
use crate::data::{NO_WORD, PinyinData, WordIndex};
use crate::lattice::{DEFAULT_BEAM, Decoder, ToneAllows, UserWords};
use crate::learn::habit_ranker::{self, FULL_USES, Item, Tier, View};
use crate::learn::habits::{HAND, Kept, Spelled};
use crate::learn::imported::spelled;
use crate::learn::record::kinds;
use crate::learn::spelled_form::SpelledForm;
use crate::learn::{Code, Habits, Word, Words};
use crate::pinyin::flags::{SWAP_OUT, goes_on};
use crate::pinyin::{Kind, Meant, SyllableGraph, ZhuyinKeys, is_letter, syllables};
use crate::text::{Text, all_han, code_point_count, code_points, lossy, u16s};
use crate::user::UserModel;
use crate::user::habit_counts::entry_of_word;
use crate::util::LinkedMap;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

// the longest word a pinned sentence is split into
const MAX_PIECE: usize = 8;
// imported words added per level: a page
const IMPORTS_PER_LEVEL: usize = 10;

/// What [HabitOrder] reads per call: the Kotlin one holds these.
pub struct Ctx<'c, 'd> {
    pub data: &'d PinyinData<'d>,
    pub index: &'d WordIndex<'d, 'd>,
    pub user: Option<&'c UserModel<'d>>,
    pub recorder: &'c CommitRecorder,
    pub tone_allows: Option<ToneAllows<'c>>,
    /// Hand-added words in list order.
    pub added: &'c dyn Fn() -> Vec<Text>,
    /// 简拼 on: off, no word ranks as read by lone keys.
    pub initials: bool,
}

impl Ctx<'_, '_> {
    fn habits(&self) -> &dyn Habits {
        self.recorder.habits.as_ref()
    }

    // the user's trie for the user's words
    fn own_of(&self, word: i32) -> Option<&dyn UserWords> {
        self.user.filter(|_| word as usize >= self.data.vocabulary.size()).map(|u| u as &dyn UserWords)
    }
}

/// `HabitOrder.Level`: candidates ending at [end], ranked under [code] after [prev].
#[derive(Clone, Debug)]
pub struct Level {
    pub end: usize,
    pub code: Code,
    pub prev: Text,
    pub injected: Vec<Cand>,
    pub habits_here: bool,
    pub recorded: HashSet<Text>,
    pub gate: bool,
    pub tone_off: HashSet<Text>,
}

/// `HabitOrder.Ordered`: [ranks] each ranked one's tier and uses.
#[derive(Clone, Default)]
pub struct Ordered {
    pub list: Vec<Cand>,
    pub ranks: HashMap<ById, Rank>,
}

impl Ordered {
    /// The pin in front, if any.
    pub fn pinned(&self) -> Option<&Cand> {
        self.list.first().filter(|c| self.tier(c) == Some(Tier::Pinned))
    }

    pub fn tier(&self, c: &Cand) -> Option<Tier> {
        self.ranks.get(&ById(c.clone())).map(|r| r.tier)
    }
}

/// The most sentences with the user's kept words put ahead of all others: more pushes the decoder's own and the
/// single words off the first page.
pub const PUT_FIRST: usize = 2;

/// `HabitOrder`: places a pinyin session's candidates by the user's habits at two levels, each ranked under its
/// keys after the word before, adding words the habits want that the decoder lacks. Its caches live here; what it
/// reads comes in a [Ctx].
pub struct HabitOrder {
    added_at: i32,
    added_order: HashMap<Text, i64>,
    added_ids: Vec<i32>,
    kept_list: Option<Arc<Vec<Kept>>>,
    kept_by_keys: LinkedMap<Text, Vec<Kept>>,
    kept_longest: usize,
}

struct OrderView<'v> {
    habits: &'v dyn Habits,
    added_order: &'v HashMap<Text, i64>,
    off: Option<&'v HashSet<Text>>,
}

impl View for OrderView<'_> {
    fn pinned(&self, code: &Code) -> Option<Words> {
        self.habits.pinned(code).filter(|w| self.off.is_none_or(|o| !o.contains(&w.text)))
    }
    fn first(&self, code: &Code, prev: &[u16]) -> Option<Words> {
        self.habits.first(code, prev).filter(|w| self.off.is_none_or(|o| !o.contains(&w.text)))
    }
    fn uses(&self, code: &Code, words: &Words) -> i32 {
        if self.off.is_some_and(|o| o.contains(&words.text)) { 0 } else { self.habits.uses(code, words) }
    }
    fn corrections(&self, code: &Code, words: &Words) -> i32 {
        if self.off.is_some_and(|o| o.contains(&words.text)) { 0 } else { self.habits.corrections(code, words) }
    }
    fn first_use(&self, code: &Code, words: &Words) -> i64 {
        self.habits.first_use(code, words)
    }
    fn mine_order(&self, text: &[u16]) -> i64 {
        let m = self.habits.mine_order(text);
        if m >= 0 { m } else { self.added_order.get(text).map_or(-1, |&i| HAND + i) }
    }
    fn import_order(&self, text: &[u16]) -> i64 {
        self.habits.import_order(text)
    }
    fn spelled(&self, kind: &[u16], words: &Words) -> Spelled {
        self.habits.spelled(kind, words)
    }
}

/// A typed word's shape over the code.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Alone,
    HalfTyped,
    None,
}

/// `Readings`: what [HabitOrder::reads_along] and the words found per word and place.
#[derive(Default)]
pub struct Readings {
    along: HashMap<i64, bool>,
    readings: HashMap<i64, Option<Reading>>,
}

impl Readings {
    // None past 65536 keys: such an input (a paste) is walked uncached, where Kotlin's require would throw
    fn key(from: usize, to: usize, word: i32) -> Option<i64> {
        (from < 1 << 16 && to < 1 << 16).then_some(((from as i64) << 48) | ((to as i64) << 32) | (word as u32 as i64))
    }

    fn along(&mut self, from: usize, to: usize, word: i32, read: impl FnOnce() -> bool) -> bool {
        match Self::key(from, to, word) {
            Some(k) => *self.along.entry(k).or_insert_with(read),
            None => read(),
        }
    }

    fn reading(
        &mut self,
        from: usize,
        to: usize,
        word: i32,
        read: impl FnOnce() -> Option<Reading>,
    ) -> Option<Reading> {
        match Self::key(from, to, word) {
            Some(k) => self.readings.entry(k).or_insert_with(read).clone(),
            None => read(),
        }
    }
}

impl Default for HabitOrder {
    fn default() -> Self {
        HabitOrder {
            added_at: -1,
            added_order: HashMap::new(),
            added_ids: Vec::new(),
            kept_list: None,
            kept_by_keys: LinkedMap::new(),
            kept_longest: 0,
        }
    }
}

impl HabitOrder {
    // hand-added words as of the lists' listings: a long-press delete takes effect at once
    fn added_now(&mut self, index: &WordIndex, user: Option<&UserModel>, added: &dyn Fn() -> Vec<Text>) {
        let at = user.map_or(0, |u| u.listings);
        if at == self.added_at {
            return;
        }
        self.added_at = at;
        let texts = added();
        self.added_order = HashMap::new();
        for (i, t) in texts.iter().enumerate() {
            self.added_order.insert(t.clone(), i as i64);
        }
        // the dictionary's words added by hand; a user-trie word is chosen
        let mut ids: Vec<i32> = texts.iter().map(|t| index.find(t)).filter(|&i| i >= 0).collect();
        ids.sort_unstable();
        self.added_ids = ids;
    }

    fn is_added_id(&self, id: i32) -> bool {
        self.added_ids.binary_search(&id).is_ok()
    }

    /// `isAdded`.
    pub fn is_added(
        &mut self,
        index: &WordIndex,
        user: Option<&UserModel>,
        added: &dyn Fn() -> Vec<Text>,
        text: &[u16],
    ) -> bool {
        self.added_now(index, user, added);
        self.added_order.contains_key(text)
    }

    fn view<'v>(&'v self, cx: &'v Ctx, off: Option<&'v HashSet<Text>>) -> OrderView<'v> {
        OrderView { habits: cx.habits(), added_order: &self.added_order, off }
    }

    /// `levels`: of [graph] from [from], with the decoder's [read] and [first] after [prev]; none where nothing
    /// ranks ([prev] None).
    pub fn levels(
        &mut self,
        cx: &Ctx,
        decoder: &mut Decoder,
        graph: &SyllableGraph,
        from: usize,
        prev: Option<&[u16]>,
        first: Option<&Cand>,
        read: &[Cand],
    ) -> Vec<Level> {
        let Some(prev) = prev else { return Vec::new() };
        if !cx.habits().learns() {
            return Vec::new();
        }
        self.added_now(cx.index, cx.user, cx.added);
        let rest = graph.end();
        let mut present: HashSet<Text> = read.iter().map(|c| u16s(&c.text)).collect();
        // additions score below everything read: only their tier places them
        let low = read.iter().map(|c| c.score).reduce(f32::min).unwrap_or(0.0) - 1.0;
        let mut levels = Vec::with_capacity(2);
        match self.level(cx, decoder, graph, from, rest, prev, &mut present, low, false) {
            Some(l) => levels.push(l),
            None => return Vec::new(),
        }
        let e1 = first.and_then(|f| f.ends.first().copied());
        if let Some(e1) = e1.filter(|&e| e < rest)
            && let Some(l) = self.level(cx, decoder, graph, from, e1, prev, &mut present, low, false)
        {
            levels.push(l);
        }
        // other first-word ends with habits are ranked in place too; the user's own words only above
        let ends: BTreeSet<usize> = read.iter().map(|c| c.end).collect();
        for end in ends.into_iter().filter(|&e| e != rest && Some(e) != e1) {
            if let Some(l) = self.level(cx, decoder, graph, from, end, prev, &mut present, low, true) {
                levels.push(l);
            }
        }
        levels
    }

    #[allow(clippy::too_many_arguments)]
    fn level(
        &mut self,
        cx: &Ctx,
        decoder: &mut Decoder,
        graph: &SyllableGraph,
        from: usize,
        end: usize,
        prev: &[u16],
        present: &mut HashSet<Text>,
        low: f32,
        habits_only: bool,
    ) -> Option<Level> {
        let habits = cx.habits();
        let code = code(cx, Some(graph), from, end, &[], &Meant::new());
        if code.keys.is_empty() {
            return None;
        }
        let pinned = habits.pinned(&code);
        let first_here = habits.first(&code, prev);
        let used = habits.used(&code);
        // words other spellings of the code on this keyboard raise here
        let spelled = spelled_here(habits, &code);
        let habits_here = pinned.is_some() || first_here.is_some() || !used.is_empty() || !spelled.is_empty();
        if habits_only && !habits_here {
            return None;
        }
        let mut injected: Vec<Cand> = Vec::new();
        let slips = holds_slips(graph, graph.start, end);
        let all: Vec<Words> = pinned.into_iter().chain(first_here).chain(used).collect();
        let tone_off = self.tone_off(cx, decoder, graph, end, &all);
        let recorded: Vec<Words> = all.into_iter().filter(|w| !tone_off.contains(&w.text)).collect();
        for (words, slips) in [(&recorded, false), (&spelled, slips)] {
            for w in words {
                if present.contains(&w.text) {
                    continue;
                }
                if let Some(c) = self.walk(cx, decoder, graph, end, w, graph.start, Some(slips), false)
                    && present.insert(u16s(&c.text))
                {
                    injected.push(c);
                }
            }
        }
        if !habits_only {
            for c in self.user_words(cx, decoder, graph, end, slips, present) {
                if present.insert(u16s(&c.text)) {
                    injected.push(c);
                }
            }
        }
        // 双拼's typed words read by lone keys rank up front: put in now, as the list read on keeps what it showed.
        // Where the code reads whole as typed, only they need the walk: none without 简拼, nor at a habits-only level
        let typed: Vec<Cand> = if !kinds::is_shuangpin(&code.kind)
            || (habits_only || !cx.initials) && graph.reads_whole(graph.start, end)
        {
            Vec::new()
        } else {
            typed_starts(cx, decoder, graph, end)
        };
        let mut readings = Readings::default();
        if !habits_only {
            for c in self.alone(cx, graph, &typed, &mut readings) {
                if present.insert(u16s(&c.text)) {
                    injected.push(c);
                }
            }
        }
        let gate = !typed.is_empty()
            && !graph.reads_whole(graph.start, end)
            && typed.iter().any(|c| alone_shape(cx, graph, c, &mut readings) == Shape::HalfTyped);
        Some(Level {
            end,
            code,
            prev: prev.to_vec(),
            injected: injected
                .iter()
                .map(|c| cand(c.text.clone(), c.end, low, c.words.clone(), c.ends.clone()))
                .collect(),
            habits_here,
            recorded: recorded.iter().map(|w| w.text.clone()).collect(),
            gate,
            tone_off,
        })
    }

    // texts of [words] the input reads to [end] yet not with the tones typed there
    fn tone_off(
        &self,
        cx: &Ctx,
        decoder: &mut Decoder,
        graph: &SyllableGraph,
        end: usize,
        words: &[Words],
    ) -> HashSet<Text> {
        if cx.tone_allows.is_none()
            || words.is_empty()
            || !(graph.start..end).any(|i| ZhuyinKeys::tone_of(graph.input[i]) > 0)
        {
            return HashSet::new();
        }
        words
            .iter()
            .filter(|w| {
                self.walk(cx, decoder, graph, end, w, graph.start, Some(false), false).is_some()
                    && self.walk(cx, decoder, graph, end, w, graph.start, Some(false), true).is_none()
            })
            .map(|w| w.text.clone())
            .collect()
    }

    // own and added words the input reads to [end], under every code; then a page of imported ones in their slot
    fn user_words(
        &self,
        cx: &Ctx,
        decoder: &mut Decoder,
        graph: &SyllableGraph,
        end: usize,
        slips: bool,
        present: &HashSet<Text>,
    ) -> Vec<Cand> {
        let Some(user) = cx.user else { return Vec::new() };
        let own = |id: i32| UserWords::chosen(user, id) || self.is_added_id(id);
        let starts = decoder.start_words(graph, end, &|w| own(w) || UserWords::start_only(user, w), slips);
        let (mine, imported): (Vec<_>, Vec<_>) = starts.into_iter().partition(|s| own(s.words[0]));
        // by import order, not each of the hundreds a short code reads; each order asked once
        let mut imports: Vec<(crate::lattice::Candidate, i64)> = imported
            .into_iter()
            .filter(|s| !present.contains(&u16s(&s.text)) && mine.iter().all(|m| m.text != s.text))
            .map(|s| {
                let o = cx.habits().import_order(&u16s(&s.text));
                (s, o)
            })
            .collect();
        imports.sort_by_key(|&(_, o)| o);
        mine.into_iter()
            .chain(imports.into_iter().take(IMPORTS_PER_LEVEL).map(|(s, _)| s))
            .map(std::rc::Rc::new)
            .collect()
    }

    // the lone-key typed words the ranker would put up front, its order among them: the user's own first, then the
    // decoder's
    fn alone(&self, cx: &Ctx, graph: &SyllableGraph, typed: &[Cand], readings: &mut Readings) -> Vec<Cand> {
        if typed.is_empty() {
            return Vec::new();
        }
        let view = self.view(cx, None);
        let mine = |c: &Cand| {
            let m = view.mine_order(&u16s(&c.text));
            if m >= 0 { m } else { i64::MAX }
        };
        // each word's own order asked once, not per comparison
        let mut out: Vec<(i64, Cand)> = typed
            .iter()
            .filter(|c| alone_shape(cx, graph, c, readings) == Shape::Alone)
            .map(|c| (mine(c), c.clone()))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.score.total_cmp(&a.1.score)));
        out.truncate(habit_ranker::ALONE_WORDS);
        out.into_iter().map(|(_, c)| c).collect()
    }

    /// `walk`: [words] as the model has them along [graph] to [end]; None if one is none, blocked, or unread there.
    #[allow(clippy::too_many_arguments)]
    fn walk(
        &self,
        cx: &Ctx,
        decoder: &mut Decoder,
        graph: &SyllableGraph,
        end: usize,
        words: &Words,
        start: usize,
        slips: Option<bool>,
        toned: bool,
    ) -> Option<Cand> {
        let slips = slips.unwrap_or_else(|| holds_slips(graph, start, end));
        // a pinned sentence is one record word, split into model words
        if let Some(s) = sentence(cx, words) {
            return self.walk(cx, decoder, graph, end, &s, start, Some(slips), toned);
        }
        let allows = cx.tone_allows.filter(|_| toned);
        let mut ids = Vec::with_capacity(words.list.len());
        let mut sylls: Vec<Vec<i32>> = Vec::with_capacity(words.list.len());
        for w in &words.list {
            let entry = entry_of_word(w);
            let id = match (&entry, cx.user) {
                (Some(e), Some(u)) => u.known_id(e),
                _ => cx.index.find(&w.text),
            };
            if id < 0 || cx.user.is_some_and(|u| UserWords::blocked_anyhow(u, id)) {
                return None;
            }
            ids.push(id);
            match entry {
                Some(e) => sylls.push(e.syllables),
                None => return start_word(decoder, graph, start, end, id, words, slips),
            }
        }
        let chars: Option<Vec<Option<Vec<u32>>>> = allows.map(|_| {
            words
                .list
                .iter()
                .enumerate()
                .map(|(i, w)| Some(code_points(&w.text).collect::<Vec<u32>>()).filter(|c| c.len() == sylls[i].len()))
                .collect()
        });
        let mut ends = vec![0usize; ids.len()];
        let w = Walker { graph, end, slips, allows, chars: chars.as_deref(), sylls: &sylls };
        if w.walks(start, &mut ends) { Some(cand(lossy(&words.text), end, 0.0, ids, ends)) } else { None }
    }

    /// `enforce`: the first [PUT_FIRST] of the decoder's sentences with the user's kept words ([enforced]) put in or
    /// there already, then the rest with its own as one; and how many go first, a block nothing else goes ahead of.
    #[allow(clippy::too_many_arguments)]
    pub fn enforce(
        &mut self,
        cx: &Ctx,
        decoder: &mut Decoder,
        graph: &SyllableGraph,
        from: usize,
        prev: Option<&[u16]>,
        sentences: &[Cand],
        text: &dyn Fn(i32) -> Text,
    ) -> (Vec<Cand>, usize) {
        let items = self.enforced(cx, decoder, graph, from, prev, sentences);
        if items.is_empty() {
            return (sentences.to_vec(), 0);
        }
        let prev = prev.unwrap_or(&[]);
        let first = sentences.first();
        let holds = first
            .is_some_and(|s| enforced::holding(s, &items, prev, text, graph.start).is_some_and(|p| p.words == s.words));
        let placed = |it: &Enforce| first.is_some_and(|s| enforced::in_place(s, it, text, graph.start));
        // the decoder reads the user's words first itself: the list is already theirs
        if holds && items.iter().all(placed) {
            return (sentences.to_vec(), 0);
        }
        // as many as there were, from the decoder's more, so ones made equal leave none fewer
        let more: Vec<Cand> = decoder.more_sentences(graph, DEFAULT_BEAM).into_iter().map(std::rc::Rc::new).collect();
        let more = if more.is_empty() { sentences.to_vec() } else { more };
        // so too if the words not in its first go in none of its sentences; one that does is held to the first two
        if let Some(s) = first
            && holds
            && !enforced::others_go_in(s, &more, &items, prev, text, graph.start)
        {
            return (sentences.to_vec(), 0);
        }
        // a reading split otherwise than the decoder's first (guo xi an where it reads guo xian) is no reason to go
        // ahead of it
        let mut ends: HashMap<(Vec<i32>, Vec<usize>), Vec<usize>> = HashMap::new();
        let mut ends_of = |c: &Cand| -> Vec<usize> {
            let key = (c.words.clone(), c.ends.clone());
            ends.entry(key)
                .or_insert_with(|| syllable_ends(graph.start, c, |f, t, w| spelt(cx, graph, f, t, w)))
                .clone()
        };
        let split = sentences.first().map(&mut ends_of);
        let mut ahead = |c: &Cand| split.as_ref().is_none_or(|s| *s == ends_of(c));
        // in the beam's order: each with the user's words put in or there already, and the beam's own where it shows
        // them not, after it where the two split differently
        let mut read: Vec<(Cand, bool)> = Vec::new();
        // the texts there were with every sentence put in
        let mut all: HashSet<String> = HashSet::new();
        for s in &more {
            let holding = enforced::holding(s, &items, prev, text, graph.start);
            all.insert(holding.as_ref().map_or(&s.text, |p| &p.text).clone());
            match holding {
                // the user's words read as the user's, though the text may be the same (张小明同学 whole, not
                // 张小明|同学): this one is what a commit learns
                Some(put) if put.text == s.text => read.push((put, true)),
                Some(put) if ahead(&put) => read.extend([(put, true), (s.clone(), false)]),
                Some(put) => read.extend([(s.clone(), false), (put, true)]),
                None => read.push((s.clone(), false)),
            }
        }
        // a text with the user's words is theirs, whichever comes first
        let theirs: HashSet<&String> = read.iter().filter(|(_, w)| *w).map(|(c, _)| &c.text).collect();
        let mut seen: HashSet<String> = HashSet::new();
        let read: Vec<(Cand, bool)> = read
            .iter()
            .filter(|(c, w)| (*w || !theirs.contains(&c.text)) && seen.insert(c.text.clone()))
            .cloned()
            .collect();
        // a kept word is the user's choice, no ban on the keys' other readings: the first two with it go first, the
        // rest with the decoder's own as one, as many as there were sentences with all put in, so the first word or
        // character is no further down than those and the two
        let mut out: Vec<Cand> =
            read.iter().filter(|(c, w)| *w && ahead(c)).take(PUT_FIRST).map(|(c, _)| c.clone()).collect();
        let with = out.len();
        let own = all.len().min(sentences.len());
        let first: HashSet<String> = out.iter().map(|c| c.text.clone()).collect();
        out.extend(read.into_iter().filter(|(c, _)| !first.contains(&c.text)).take(own).map(|(c, _)| c));
        (out, with)
    }

    /// `enforced`: pins and multi-character firsts whose keys the input has, and hand-added words that are the
    /// decoder's only arc between two word boundaries of [sentences].
    pub fn enforced(
        &mut self,
        cx: &Ctx,
        decoder: &mut Decoder,
        graph: &SyllableGraph,
        from: usize,
        prev: Option<&[u16]>,
        sentences: &[Cand],
    ) -> Vec<Enforce> {
        if prev.is_none() || !cx.habits().learns() || sentences.is_empty() {
            return Vec::new();
        }
        // a pin or first over the whole input is the sentence: ranked first already
        let mut out: Vec<Enforce> = self
            .kept(cx, decoder, graph, from)
            .into_iter()
            .filter(|i| i.from != graph.start || i.to != graph.end())
            .collect();
        out.extend(self.added(cx, decoder, graph, from, sentences));
        out
    }

    // pins and firsts of several characters whose keys the input has, read along its syllables
    fn kept(&mut self, cx: &Ctx, decoder: &mut Decoder, graph: &SyllableGraph, from: usize) -> Vec<Enforce> {
        let rest = cx.recorder.code(from, from + graph.end(), &[], &Meant::new());
        let kept = cx.habits().kept(&rest.kind);
        if self.kept_list.as_ref().is_none_or(|k| !Arc::ptr_eq(k, &kept)) {
            let mut by: LinkedMap<Text, Vec<Kept>> = LinkedMap::new();
            for k in kept.iter() {
                by.entry_or(k.code.keys.clone(), Vec::new).push(k.clone());
            }
            self.kept_by_keys = by;
            self.kept_longest = kept.iter().map(|k| k.code.keys.len()).max().unwrap_or(0);
            self.kept_list = Some(kept);
        }
        if self.kept_by_keys.is_empty() {
            return Vec::new();
        }
        let mut items = Vec::new();
        // by input places, not keys: a separator is a keyless place, a bar-taken syllable several digit places
        for a in graph.start..graph.end() {
            self.items_from(cx, decoder, graph, from, a, &mut items);
        }
        items
    }

    // kept codes from place [a]: each end while its keys are no longer than the longest kept
    fn items_from(
        &self,
        cx: &Ctx,
        decoder: &mut Decoder,
        graph: &SyllableGraph,
        from: usize,
        a: usize,
        items: &mut Vec<Enforce>,
    ) {
        let p = &cx.recorder.pressed;
        let none = Meant::new();
        // a code starts at a key, not at a separator before it
        if p.keys(from + a, from + a + 1, &none).is_empty() {
            return;
        }
        for b in a + 1..=graph.end() {
            // glided keys are no code's keys: none read so, nor any longer
            if p.glided(from + a, from + b) {
                return;
            }
            let keys = p.keys(from + a, from + b, &none);
            if keys.len() > self.kept_longest {
                return;
            }
            let Some(under) = self.kept_by_keys.get(&keys) else { continue };
            let code = cx.recorder.code(from + a, from + b, &[], &none);
            // the same keys end before a separator and past it: only past it is a node, as the walk asks
            for k in under.iter().filter(|k| k.code == code) {
                // a pin or first the typed tones disagree with is kept out, as at its level
                if let Some(c) = self.walk(cx, decoder, graph, b, &k.words, a, None, true) {
                    let kind = if k.prev.is_none() { EnforceKind::Pin } else { EnforceKind::First };
                    items.push(Enforce {
                        from: a,
                        to: b,
                        words: c.words.clone(),
                        ends: c.ends.clone(),
                        text: u16s(&c.text),
                        prev: k.prev.clone(),
                        kind,
                    });
                }
            }
        }
    }

    // hand-added words each the decoder's only arc between two of the sentences' word boundaries
    fn added(
        &mut self,
        cx: &Ctx,
        decoder: &mut Decoder,
        graph: &SyllableGraph,
        from: usize,
        sentences: &[Cand],
    ) -> Vec<Enforce> {
        self.added_now(cx.index, cx.user, cx.added);
        let Some(user) = cx.user else { return Vec::new() };
        if self.added_order.is_empty() {
            return Vec::new();
        }
        let mut bounds: BTreeSet<usize> = BTreeSet::new();
        bounds.insert(graph.start);
        for s in sentences {
            bounds.extend(s.ends.iter().copied());
        }
        let mut items = Vec::new();
        for &a in &bounds {
            for &b in bounds.range(a + 1..) {
                // glided keys are no word's keys; only where keys read whole
                let arcs = if cx.recorder.pressed.glided(from + a, from + b) {
                    Vec::new()
                } else {
                    decoder.arcs_between(graph, a, b, holds_slips(graph, a, b), graph.reads_whole(a, b))
                };
                let [only] = &arcs[..] else { continue };
                if !(user.added_by_hand(only.words[0]) || self.is_added_id(only.words[0])) {
                    continue;
                }
                items.push(Enforce {
                    from: a,
                    to: b,
                    words: only.words.clone(),
                    ends: only.ends.clone(),
                    text: u16s(&only.text),
                    prev: None,
                    kind: EnforceKind::Added,
                });
            }
        }
        items
    }

    /// `order`: [read] (the decoder's [sentences] first) with each level ranked in place and additions placed.
    pub fn order(
        &self,
        cx: &Ctx,
        graph: &SyllableGraph,
        read: &[Cand],
        sentences: &[Cand],
        levels: &[Level],
        page_size: usize,
    ) -> Ordered {
        if levels.is_empty() {
            return Ordered { list: read.to_vec(), ranks: HashMap::new() };
        }
        let put_in: HashSet<Text> = levels.iter().flat_map(|l| l.injected.iter().map(|c| u16s(&c.text))).collect();
        let mut list: Vec<Cand> = read.iter().filter(|c| !put_in.contains(&u16s(&c.text))).cloned().collect();
        let mut ranks: HashMap<ById, Rank> = HashMap::new();
        // the candidates mostly share words at the same places: each read once per order
        let mut readings = Readings::default();
        for (k, level) in levels.iter().enumerate() {
            let at = if k == 0 {
                list.iter().rposition(|c| holds(sentences, c)).map_or(0, |i| i + 1)
            } else {
                place(&list, level.end, page_size)
            };
            list.splice(at..at, level.injected.iter().cloned());
            // a code read whole where keys also read slipped ranks no slip-only word, except what was recorded under it
            let whole = holds_slips(graph, graph.start, level.end).then(|| graph.without_slips());
            // 双拼's typed words by their lone keys
            let alone: Option<Vec<bool>> = kinds::is_shuangpin(&level.code.kind).then(|| {
                list.iter()
                    .map(|c| c.end == level.end && alone_shape(cx, graph, c, &mut readings) == Shape::Alone)
                    .collect()
            });
            let slots: Vec<usize> = (0..list.len())
                .filter(|&i| {
                    list[i].end == level.end
                        && (ranks_here(cx, graph, &list[i], level, whole.as_ref(), &mut readings)
                            || alone.as_ref().is_some_and(|a| a[i]))
                })
                .collect();
            // exact reading asked only where an imported word needs its slot
            let imports = slots.iter().any(|&i| imported(cx, &list[i]));
            let items: Vec<Item<Cand>> = slots
                .iter()
                .map(|&i| {
                    let injected = holds(&level.injected, &list[i]);
                    let alone = alone.as_ref().is_some_and(|a| a[i]);
                    item(cx, graph, &list[i], injected, level.habits_here, imports, &mut readings, alone)
                })
                .collect();
            let view = self.view(cx, if level.tone_off.is_empty() { None } else { Some(&level.tone_off) });
            let reads_whole = graph.reads_whole(graph.start, level.end);
            let ranked = habit_ranker::rank(&items, &level.code, &level.prev, &view, reads_whole, level.gate);
            for (i, r) in ranked.iter().enumerate() {
                let c = r.value().clone();
                list[slots[i]] = c.clone();
                ranks.insert(ById(c), Rank { tier: r.tier, uses: r.uses, original: r.original });
            }
        }
        Ordered { list, ranks }
    }

    /// `readsAlong`: whether each word of [c] reads along [whole] ([graph] without slips).
    pub fn reads_along(
        cx: &Ctx,
        graph: &SyllableGraph,
        whole: &SyllableGraph,
        c: &Cand,
        readings: &mut Readings,
    ) -> bool {
        reads_along(cx, graph, whole, c, readings)
    }
}

struct Walker<'w> {
    graph: &'w SyllableGraph,
    end: usize,
    slips: bool,
    allows: Option<ToneAllows<'w>>,
    chars: Option<&'w [Option<Vec<u32>>]>,
    sylls: &'w [Vec<i32>],
}

impl Walker<'_> {
    // a record of no words (a log of another's, or broken) reads nowhere, not past the last one
    fn walks(&self, start: usize, ends: &mut [usize]) -> bool {
        !self.sylls.is_empty() && self.go(0, 0, start, 0, ends)
    }

    // [fixed]: [goes_on]'s of the word so far
    fn go(&self, word: usize, k: usize, at: usize, fixed: i32, ends: &mut [usize]) -> bool {
        if k == self.sylls[word].len() {
            if fixed & SWAP_OUT != 0 {
                return false;
            }
            ends[word] = at;
            return if word == self.sylls.len() - 1 { at == self.end } else { self.go(word + 1, 0, at, 0, ends) };
        }
        let g = self.graph;
        for e in g.edges(at) {
            if !passes(g, e, self.end, self.slips) {
                continue;
            }
            let m = g.matches(e);
            let i = m.syllables.iter().position(|s| *s == self.sylls[word][k]);
            if let Some(fixed) = i.and_then(|i| goes_on(fixed, m.flags[i]))
                && self.agrees(e, word, k)
                && self.go(word, k + 1, g.to(e), fixed, ends)
            {
                return true;
            }
        }
        false
    }

    // whether character [k] of a word may take the tone typed after [e]
    fn agrees(&self, e: usize, word: usize, k: usize) -> bool {
        let (Some(allows), Some(chars)) = (self.allows, self.chars) else { return true };
        let Some(chars) = &chars[word] else { return true };
        let tone = self.graph.tone(e);
        tone == 0 || allows(chars[k], self.sylls[word][k], tone)
    }
}

// whether a word may continue over [e]: no raw input, nothing past [end], no slip where [slips]
fn passes(graph: &SyllableGraph, e: usize, end: usize, slips: bool) -> bool {
    graph.kind(e) != Kind::Raw && graph.to(e) <= end && !(slips && graph.is_slip(e))
}

// whether [start]..[end] reads as whole syllables where keys also read slipped
fn holds_slips(graph: &SyllableGraph, start: usize, end: usize) -> bool {
    graph.has_slips() && graph.reads_whole(start, end)
}

// a one-piece word without reading: the decoder's arc, if it reads all of it
fn start_word(
    decoder: &mut Decoder,
    graph: &SyllableGraph,
    start: usize,
    end: usize,
    id: i32,
    words: &Words,
    slips: bool,
) -> Option<Cand> {
    if words.list.len() != 1 {
        return None;
    }
    decoder.arcs_between(graph, start, end, slips, false).into_iter().find(|c| c.words[0] == id).map(std::rc::Rc::new)
}

/// A multi-syllable word the model lacks as the fewest model words.
fn sentence(cx: &Ctx, words: &Words) -> Option<Words> {
    let [w] = &words.list[..] else { return None };
    if w.reading.contains(&(b' ' as u16)) && !known(cx, w) { split(cx, w) } else { None }
}

/// A text the model lacks as one word, as its fewest words, a character per syllable.
fn split(cx: &Ctx, w: &Word) -> Option<Words> {
    let sylls: Vec<&[u16]> = w.reading.split(|&c| c == b' ' as u16).collect();
    let n = w.text.len();
    if n != sylls.len() || code_point_count(&w.text) != n {
        return None;
    }
    let mut fewest: Vec<Option<Vec<Word>>> = vec![None; n + 1];
    fewest[0] = Some(Vec::new());
    for i in 0..n {
        let Some(before) = fewest[i].clone() else { continue };
        for j in i + 1..=n.min(i + MAX_PIECE) {
            let reading = sylls[i..j].join(&(b' ' as u16));
            let piece = Word::new(w.text[i..j].to_vec(), reading);
            if !known(cx, &piece) {
                continue;
            }
            if fewest[j].as_ref().is_none_or(|f| f.len() > before.len() + 1) {
                let mut next = before.clone();
                next.push(piece);
                fewest[j] = Some(next);
            }
        }
    }
    fewest[n].take().map(Words::new)
}

fn known(cx: &Ctx, w: &Word) -> bool {
    let Some(entry) = entry_of_word(w) else { return false };
    match cx.user {
        Some(u) => u.known_id(&entry) >= 0,
        None => cx.index.find(&w.text) >= 0,
    }
}

// words of the code's keyboard and first key whose counts across spellings move them under it
fn spelled_here(habits: &dyn Habits, code: &Code) -> Vec<Words> {
    let Some(&first) = code.keys.iter().find(|&&c| c != b'\'' as u16) else { return Vec::new() };
    let words = habits.spelled_from(&code.kind, first);
    if words.is_empty() || kinds::by_text(&code.kind) || kinds::is_zhuyin(&code.kind) {
        return Vec::new();
    }
    let shuangpin = kinds::is_shuangpin(&code.kind);
    let keyboard = kinds::keyboard(&code.kind);
    let typed: Text = code.keys.iter().copied().filter(|&c| c != b'\'' as u16).collect();
    // 双拼's keys are no nine-key letters
    let letters: Option<Vec<Text>> =
        (!shuangpin).then(|| typed.iter().map(|&t| SpelledForm::nine_key_letters(&keyboard, t)).collect());
    let mut here = Vec::new();
    for w in words.iter() {
        let Some(form) = SpelledForm::of_counts(shuangpin, typed.len(), w.syllables.len(), w.letters) else { continue };
        let s = w.spelled;
        let moves = (form != SpelledForm::Initials && s.initials_corrections > 0)
            || (form != SpelledForm::Full && s.full_uses >= FULL_USES);
        let spells = letters.as_ref().is_none_or(|l| {
            let sy: Vec<&[u16]> = w.syllables.iter().map(|s| s.as_slice()).collect();
            SpelledForm::spells_typed(&typed, l, &sy)
        });
        if moves && spells {
            here.push(w.words.clone());
        }
    }
    here
}

// level 2 additions: after its last place on the first page, else at its first, else last
fn place(list: &[Cand], end: usize, page_size: usize) -> usize {
    let slots: Vec<usize> = (0..list.len()).filter(|&i| list[i].end == end).collect();
    slots.iter().rev().find(|&&i| i < page_size).map(|i| i + 1).or(slots.first().copied()).unwrap_or(list.len())
}

#[allow(clippy::too_many_arguments)]
fn item(
    cx: &Ctx,
    graph: &SyllableGraph,
    c: &Cand,
    injected: bool,
    habits_here: bool,
    imports: bool,
    readings: &mut Readings,
    alone: bool,
) -> Item<Cand> {
    let text = u16s(&c.text);
    let letters = c.words.contains(&NO_WORD);
    // no habit under the code: readings matter to none, own words go by text
    let words = if letters || !habits_here {
        Words::of(text.clone(), Text::new())
    } else {
        words_of(cx, graph, c, readings).unwrap_or_else(|| Words::of(text.clone(), Text::new()))
    };
    let single = code_point_count(&text) == 1 && all_han(&text);
    let imported = imported(cx, c);
    let latin = words.list.iter().any(|w| is_latin(&w.reading));
    let mut item = Item::new(c.clone(), words);
    item.single = single;
    item.letters = letters || latin;
    item.imported = imported;
    item.injected = injected;
    item.exact = imports && !imported && !letters && exact(cx, graph, c);
    item.alone = alone;
    item.spelt_out = imported && spelt_out(cx, graph, c, readings);
    item.length = c.text.chars().count();
    item
}

// whether the one word of [c] reads every syllable whole, as typed
fn spelt_out(cx: &Ctx, graph: &SyllableGraph, c: &Cand, readings: &mut Readings) -> bool {
    let (word, end) = (c.words[0], c.ends[0]);
    let r = readings.reading(graph.start, end, word, || spelt(cx, graph, graph.start, end, word));
    r.is_some_and(|r| {
        let whole = |&e: &usize| graph.kind(e) == Kind::Syllable && !graph.is_abbreviation(e);
        r.exact && r.slips.is_empty() && r.edges.iter().all(whole)
    })
}

/// `code`: what [graph]'s input from [from] to [end] is ranked, pinned and demoted under: its keys, or a glide's as
/// the full pinyin it spells whole (a glide's letters are no keys); failing that [words]' full pinyin.
pub fn code(cx: &Ctx, graph: Option<&SyllableGraph>, from: usize, end: usize, words: &[Word], slips: &Meant) -> Code {
    let r = cx.recorder;
    let Some(graph) = graph.filter(|_| r.pressed.glided(from, from + end)) else {
        return r.code(from, from + end, words, slips);
    };
    match spelled_whole(graph, end) {
        Some(s) => Code::new(u16s(kinds::FULL), u16s(&s)),
        None => r.code(from, from + end, words, slips),
    }
}

// the syllables [graph] reads exactly to [end], no fuzzy, slip or lone key: one spelling whichever way (xian, xi'an)
fn spelled_whole(graph: &SyllableGraph, end: usize) -> Option<String> {
    fn go(graph: &SyllableGraph, end: usize, at: usize, dead: &mut [bool]) -> Option<String> {
        if at == end {
            return Some(String::new());
        }
        if dead[at] {
            return None;
        }
        for e in graph.edges(at) {
            let Some(exact) = exact_syllable(graph, e, end) else { continue };
            if let Some(rest) = go(graph, end, graph.to(e), dead) {
                return Some(format!("{}{rest}", syllables().spelling(exact)));
            }
        }
        dead[at] = true;
        None
    }
    let mut dead = vec![false; end + 1];
    go(graph, end, graph.start, &mut dead)
}

fn exact_syllable(graph: &SyllableGraph, e: usize, end: usize) -> Option<i32> {
    if graph.kind(e) != Kind::Syllable || graph.reads_otherwise(e) || graph.to(e) > end {
        return None;
    }
    let m = graph.matches(e);
    (0..m.syllables.len()).find(|&i| m.flags[i] == 0).map(|i| m.syllables[i])
}

// the user's typed words of the start the decoder read to [end], one pass over the start's arcs
fn typed_starts(cx: &Ctx, decoder: &mut Decoder, graph: &SyllableGraph, end: usize) -> Vec<Cand> {
    let Some(user) = cx.user else { return Vec::new() };
    decoder.start_words(graph, end, &|w| UserWords::typed(user, w), false).into_iter().map(std::rc::Rc::new).collect()
}

/// A typed word's shape over the code: two or more lone keys after whole syllables, or the last only.
fn alone_shape(cx: &Ctx, graph: &SyllableGraph, c: &Cand, readings: &mut Readings) -> Shape {
    let [word] = c.words[..] else { return Shape::None };
    if word == NO_WORD || !cx.user.is_some_and(|u| UserWords::typed(u, word)) {
        return Shape::None;
    }
    let r = readings.reading(graph.start, c.ends[0], word, || spelt(cx, graph, graph.start, c.ends[0], word));
    let Some(r) = r.filter(|r| r.exact && r.slips.is_empty()) else { return Shape::None };
    let mut alone = 0;
    for &e in &r.edges {
        if graph.kind(e) == Kind::Syllable && !graph.is_abbreviation(e) {
            // a whole syllable after a lone key: no such shape
            if alone > 0 {
                return Shape::None;
            }
        } else {
            alone += 1;
        }
    }
    match alone {
        0 => Shape::None,
        1 => Shape::HalfTyped,
        _ if cx.initials => Shape::Alone,
        _ => Shape::None,
    }
}

// whether [c] takes a slot of [level]: anything where no slip is held back, else what reads along [whole] or was
// recorded
fn ranks_here(
    cx: &Ctx,
    graph: &SyllableGraph,
    c: &Cand,
    level: &Level,
    whole: Option<&SyllableGraph>,
    readings: &mut Readings,
) -> bool {
    match whole {
        None => true,
        Some(w) => level.recorded.contains(&u16s(&c.text)) || reads_along(cx, graph, w, c, readings),
    }
}

fn reads_along(cx: &Ctx, graph: &SyllableGraph, whole: &SyllableGraph, c: &Cand, readings: &mut Readings) -> bool {
    let mut from = whole.start;
    // whether [from] was reached along [whole]
    let mut sure = true;
    for i in 0..c.words.len() {
        let word = c.words[i];
        let to = c.ends[i];
        if word == NO_WORD {
            sure = false;
        } else if !sure || graph.reads_slip_within(from, to) {
            // read only where it may not read along [whole]: past as-typed text or over a slip
            let Some(r) = readings.reading(from, to, word, || spelt(cx, graph, from, to, word)) else { return false };
            let walked = !r.slips.is_empty() || !sure;
            if walked
                && !readings.along(from, to, word, || {
                    reading(whole, from, to, word, &cx.data.dictionary, cx.own_of(word), &mut |_, _| Text::new())
                        .is_some()
                })
            {
                return false;
            }
            sure = true;
        }
        from = to;
    }
    true
}

// a word only imported: the decoder has it from the start alone, a one-word candidate
fn imported(cx: &Ctx, c: &Cand) -> bool {
    c.words.len() == 1 && cx.user.is_some_and(|u| UserWords::start_only(u, c.words[0]))
}

// whether each word reads its keys as typed, not fuzzy nor slipped
fn exact(cx: &Ctx, graph: &SyllableGraph, c: &Cand) -> bool {
    let mut from = graph.start;
    for i in 0..c.words.len() {
        let word = c.words[i];
        let r = reading(graph, from, c.ends[i], word, &cx.data.dictionary, cx.own_of(word), &mut |_, _| Text::new());
        if !r.is_some_and(|r| r.exact) {
            return false;
        }
        from = c.ends[i];
    }
    true
}

// a Latin run read as letters: never a pinyin syllable
fn is_latin(reading: &[u16]) -> bool {
    !reading.is_empty()
        && reading.split(|&c| c == b' ' as u16).all(|s| {
            let id = syllables().id(&lossy(s));
            id >= 0 && is_letter(id)
        })
}

/// As the record files them, each read along [graph] once in [readings]; None if one is not.
fn words_of(cx: &Ctx, graph: &SyllableGraph, c: &Cand, readings: &mut Readings) -> Option<Words> {
    let mut from = graph.start;
    let mut out = Vec::with_capacity(c.words.len());
    for i in 0..c.words.len() {
        let word = c.words[i];
        if word == NO_WORD {
            return None;
        }
        let to = c.ends[i];
        let r = readings.reading(from, to, word, || spelt(cx, graph, from, to, word))?;
        let text = match cx.own_of(word) {
            Some(u) => u.text(word),
            None => cx.data.vocabulary.utf16(word as usize),
        };
        out.push(Word::new(text, spelled(&r.syllables)));
        from = to;
    }
    Some(Words::new(out))
}

// [word] read along [graph] from [from] to [to], each syllable spelt
/// `syllableEnds`: where the syllables of [c] end, read from [start] by [read]; a piece no word reads, at its end.
fn syllable_ends(start: usize, c: &Cand, mut read: impl FnMut(usize, usize, i32) -> Option<Reading>) -> Vec<usize> {
    let mut from = start;
    let mut out = Vec::new();
    for (&word, &to) in c.words.iter().zip(&c.ends) {
        match (word != NO_WORD).then(|| read(from, to, word)).flatten() {
            Some(r) => out.extend_from_slice(&r.ends),
            None => out.push(to),
        }
        from = to;
    }
    out
}

fn spelt(cx: &Ctx, graph: &SyllableGraph, from: usize, to: usize, word: i32) -> Option<Reading> {
    reading(graph, from, to, word, &cx.data.dictionary, cx.own_of(word), &mut |_, s| u16s(syllables().spelling(s)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pinyin::{Fuzzy, PinyinSegmenter, Segmenter};

    fn spelled(input: &str, fuzzy: &[Fuzzy]) -> Option<String> {
        let typed: Vec<u16> = input.encode_utf16().collect();
        let graph = PinyinSegmenter::with(fuzzy, false, false).segment_touched(&typed, None, None);
        spelled_whole(&graph, typed.len())
    }

    // `PinyinSessionGlideHabitTest`: a glide's code is the syllables it spells, one spelling whichever way it is cut
    #[test]
    fn a_glide_is_coded_by_the_syllables_it_spells_whichever_way() {
        assert_eq!(spelled("xian", &[]).as_deref(), Some("xian"));
        assert_eq!(spelled("xi'an", &[]).as_deref(), Some("xian"));
        assert_eq!(spelled("nihao", &[]).as_deref(), Some("nihao"));
        // read only by a fuzzy pair (fai as hai), or a lone initial: no spelling of its own
        let fh = Fuzzy::of_name("F_H").unwrap();
        assert_eq!(spelled("fai", &[fh]), None);
        assert_eq!(spelled("nh", &[]), None);
    }

    #[test]
    fn a_place_past_65536_keys_is_read_uncached() {
        let mut r = Readings::default();
        assert!(r.along(1 << 16, 1 << 16, 1, || true));
        assert!(r.reading(0, 1 << 17, 1, || None).is_none());
        assert!(!r.along(1 << 16, 1 << 16, 1, || false), "asked again: no answer kept past 65536");
        assert!(r.along(0, 1, 1, || true) && r.along(0, 1, 1, || false));
        let mut reads = 0;
        for (from, to) in [(1, 70_000), (1, 70_000), (1, 2), (1, 2)] {
            r.reading(from, to, 1, || {
                reads += 1;
                None
            });
        }
        assert_eq!((reads, r.readings.len()), (3, 1), "kept below them alone");
    }

    #[test]
    fn no_words_walk_nowhere() {
        let typed: Vec<u16> = "ni".encode_utf16().collect();
        let graph = PinyinSegmenter::with(&[], false, false).segment_touched(&typed, None, None);
        let w = Walker { graph: &graph, end: 2, slips: false, allows: None, chars: None, sylls: &[] };
        assert!(!w.walks(0, &mut []));
    }
}
