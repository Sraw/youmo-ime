// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! How [PinyinSession] reads its input: the decoder's reading placed among phrases, emoji, common words and the
//! user's habits (`PinyinSession.read`, `decode`, `place`, `Shows`, `Owned`).

use super::coarse_candidates::{CoarseCandidates, word_text};
use super::direct_aux::DirectRead;
use super::enforced;
use super::habit_order::{Ctx, Level, Ordered, PUT_FIRST};
use super::long_placing;
use super::pinyin_session::{NINE_KEYS_SEPARATOR, PinyinSession, with_decoder};
use super::prediction_order::Rank;
use super::preedit_places::{PlacesBuilder, PreeditPlaces};
use super::reading::{Reading, reading};
use super::{ById, Cand, aside_blocks, cand, holds};
use crate::data::{NO_WORD, PinyinData};
use crate::lattice::{Candidate, DEFAULT_SENTENCES, DEFAULT_WORDS, UserWords};
use crate::learn::habit_ranker::Tier;
use crate::phrase::PartsLookup;
use crate::phrase::{AsideCandidates, CommonWordBook, EmojiCandidates, Found, Now, Phrase, with_taken};
use crate::pinyin::{
    CHAIZI, Keyed, Kind, Meant, NineKeyLetters, SEPARATOR, Slip, SyllableGraph, Typed, ZhuyinKeys, syllables,
    taken_letter,
};
use crate::text::{Text, code_point_count, code_points, is_ideographic, lossy, u16s};
use crate::user::UserModel;
use crate::user::long_completions::Completion;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

// a kept reading's end and start, 16 bits each, beside its word: a longer input's readings are not kept
const TO_SHIFT: u32 = 48;
const KEPT_PLACES: usize = 1 << (64 - TO_SHIFT);

/// `Decoded`: the decoder's reading of the input after the pieces: sentences placed then words, [more] read lazily;
/// [first] before reranking; [levels] how habits rank it.
#[derive(Clone)]
pub(super) struct Decoded {
    pub graph: Rc<SyllableGraph>,
    // with syllables held: every reading, for those offered
    pub free: Option<Rc<SyllableGraph>>,
    pub sentences: Vec<Cand>,
    pub words: Vec<Cand>,
    pub more: bool,
    // the first sentences, those with the user's kept words (enforce)
    pub with: usize,
    // shared: each read of more words makes a new Decoded of the same levels and completions
    pub levels: Rc<[Level]>,
    pub long: Rc<[Completion]>,
}

/// `Read`: the input after the pieces as read last, or the predictions: replaced whole.
#[derive(Default)]
pub(super) struct Read {
    pub candidates: Vec<Cand>,
    pub decoded: Option<Rc<Decoded>>,
    // when the phrases were filled in: the same as more words are read
    pub time: Option<Now>,
    pub placed: HashMap<String, Phrase>,
    pub common: HashMap<String, Found>,
    pub preedit: Text,
    pub rest_shown: Text,
    pub places: PreeditPlaces,
    // a coarse candidate waits past a first page the list does not fill yet
    pub unsettled: bool,
    // the emoji and Chaizi characters among the candidates, by text, each with its hint
    pub aside: HashMap<String, String>,
    pub ranks: HashMap<ById, Rank>,
    // the preedit's places read other than as typed
    pub marks: Vec<(i32, i32)>,
    // a piece gone back to: the list as the engine offers it, before what the piece is now goes first; a pick is a
    // correction of the engine's first, not of the user's last
    pub offered: Option<Vec<Cand>>,
    // the reading of all the input the preedit shows
    pub best: Option<Cand>,
    // 辅助码直接接着打's reading among the candidates
    pub direct: Option<DirectRead>,
}

/// What [PinyinSession::listed] made of a reading, for the snapshot to show.
struct Listed {
    key: String,
    time: Option<Now>,
    placed: HashMap<String, Phrase>,
    ordered: Ordered,
    /// The list before the letters themselves or a piece gone back to go first.
    placed_order: Vec<Cand>,
    /// Where the dictionary's word put before an import came from.
    dictionary_next: Option<usize>,
    held: Vec<Cand>,
    demoted: HashSet<ById>,
    /// The letters taken off the bar, all of the input fixed by them.
    spelt: Option<String>,
    shown_order: Vec<Cand>,
    offered: Option<Vec<Cand>>,
    shown_common: HashMap<String, Found>,
    aside: HashMap<String, String>,
    unsettled: bool,
}

impl Default for PreeditPlaces {
    fn default() -> Self {
        PreeditPlaces::none()
    }
}

impl Read {
    pub fn more_words(&self) -> bool {
        self.decoded.as_ref().is_some_and(|d| d.more)
    }

    /// `shownAt`: where [text] is now, shown at [index] when the page was drawn; -1 where gone.
    pub fn shown_at(&self, index: i32, text: Option<&str>) -> i32 {
        let Some(text) = text else { return index };
        if usize::try_from(index).ok().and_then(|i| self.candidates.get(i)).is_some_and(|c| c.text == text) {
            return index;
        }
        self.candidates.iter().position(|c| c.text == text).map_or(-1, |i| i as i32)
    }

    /// `keptBefore`: these candidates as they were, then those [now] read past them, each text once; the rest of
    /// [now] where it read on.
    fn kept_before(self, now: Read) -> Read {
        let mut texts: std::collections::HashSet<String> = self.candidates.iter().map(|c| c.text.clone()).collect();
        let after: Vec<Cand> = now.candidates.into_iter().filter(|c| texts.insert(c.text.clone())).collect();
        let added: std::collections::HashSet<ById> = after.iter().map(|c| ById(c.clone())).collect();
        let mut candidates = self.candidates;
        candidates.extend(after);
        let mut placed = now.placed;
        placed.extend(self.placed);
        let mut common = now.common;
        common.extend(self.common);
        let mut aside = now.aside;
        aside.extend(self.aside);
        let mut ranks = self.ranks;
        for (k, v) in now.ranks {
            if added.contains(&k) {
                ranks.insert(k, v);
            }
        }
        Read {
            candidates,
            decoded: now.decoded,
            time: self.time,
            placed,
            common,
            preedit: self.preedit,
            rest_shown: self.rest_shown,
            places: self.places,
            unsettled: now.unsettled,
            offered: self.offered,
            aside,
            ranks,
            marks: self.marks,
            best: self.best,
            direct: self.direct,
        }
    }

    /// `shownAside`: a phrase is its own candidate; one of the decoder's of the same text is a word.
    pub fn shown_aside(&self, c: &Cand) -> bool {
        self.aside.contains_key(&c.text)
            || c.words.contains(&NO_WORD) && (self.placed.contains_key(&c.text) || self.common.contains_key(&c.text))
    }
}

/// `Shows`: readings kept key to key. A dictionary word's reading is the graph before its end and the session's
/// fixed settings only, so a key, changing the graph near its end, keeps the rest.
pub struct Shows {
    kept_graph: Option<SyllableGraph>,
    kept: HashMap<u64, Option<Reading>>,
    /// Words walked, not kept from an earlier key (for tests).
    pub walked: usize,
    /// Off, every reading is walked anew (for tests).
    pub keeps: bool,
}

impl Default for Shows {
    fn default() -> Self {
        Shows { kept_graph: None, kept: HashMap::new(), walked: 0, keeps: true }
    }
}

impl Shows {
    pub fn clear(&mut self) {
        self.kept_graph = None;
        self.kept.clear();
    }
}

/// `Owned`: the replacements found per reading, as a later page places it again.
#[derive(Default)]
pub(super) struct Owned {
    found_of: Option<u64>,
    found_for: Text,
    found: Vec<Found>,
}

/// A note for the nine keys of a word's syllables as the preedit shows them.
type Note = (usize, Vec<usize>, Vec<i32>);

impl<'d> PinyinSession<'d> {
    pub(super) fn read(&mut self) {
        self.predicting = false;
        self.pager.reset();
        self.cursor = self.cursor.clamp(self.read_from(), self.input.len());
        if self.input.is_empty() {
            self.last_read = Read::default();
            if let Some(n) = self.nine_keys.as_mut() {
                n.clear();
            }
            self.fixes.clear();
            self.fix_log.clear();
            return;
        }
        let decoded = Rc::new(self.decode());
        self.place(decoded.clone(), None);
        // a phrase goes where its order says only in a list that long: read that far, or it would move as more are read
        if let Some(order) = self.last_read.placed.values().map(|p| p.order).max() {
            // Int overflow as Kotlin's: an order near Int.MAX (a hand-edited phrase file) reads nothing more
            let until = order.wrapping_add(self.last_read.placed.len() as i32).wrapping_add(1);
            self.read_until(until.max(0) as usize, false);
        }
        while self.last_read.unsettled && self.last_read.more_words() {
            self.read_until(self.last_read.candidates.len() + 1, false);
        }
        // offered here only: placing again would drop a tap on the list shown
        if self.mark().is_some() {
            self.offer_marked();
        } else {
            self.offer_syllables(decoded.free.as_ref().unwrap_or(&decoded.graph));
        }
        if let Some(h) = &self.held {
            self.last_read.preedit = h.preedit.clone();
            self.last_read.places = h.places.clone();
            self.last_read.marks = h.marks.clone();
        }
        self.read_direct();
    }

    fn offer_syllables(&mut self, graph: &SyllableGraph) {
        let learns = self.learning() && self.recorder.learns();
        let from = self.read_from();
        let chosen = self.chosen_spans();
        let (Some(n), Some(k)) = (self.nine_keys.as_mut(), self.p.segmenter.bar()) else { return };
        let habits = self.recorder.habits.clone();
        let layout = self.recorder.take_layout.clone();
        let bar = |digits: &[u16]| if learns { habits.bar(&layout, digits) } else { HashMap::new() };
        n.offer(&self.input, from, graph, &self.recorder.pressed, k, &bar, self.p.data, &chosen);
    }

    pub(super) fn learning(&self) -> bool {
        super::Session::learning(self)
    }

    /// `readUntil`: reads the decoder's words until there are [count] candidates, or no more. [kept]: what was read
    /// stays where it is and the new ones go after it, since the host acts on indexes it fetched; else (within [read],
    /// nothing handed out yet) all are placed anew.
    pub(super) fn read_until(&mut self, count: usize, kept: bool) {
        while self.last_read.more_words() && self.last_read.candidates.len() < count {
            let read_longs = kept.then(|| self.longs.borrow().clone());
            let Some(decoded) = self.last_read.decoded.clone() else { return };
            let time = self.last_read.time;
            let (prev2, prev) = self.prev_pair();
            let have = decoded.words.len();
            let asked = (have * 2).max(have + count - self.last_read.candidates.len());
            let graph = decoded.graph.clone();
            let p = &self.p;
            let user = self.user.as_ref().map(|u| &u.model);
            let mut words: Vec<Cand> =
                with_decoder(p, user, &mut self.decoder, |d| d.words(&graph, prev2, prev, asked))
                    .into_iter()
                    .map(Rc::new)
                    .collect();
            let more = words.len() >= asked;
            if self.sides().is_some() {
                // those weighed stay where that put them
                let weighed: HashSet<i32> = decoded.words.iter().map(|c| c.words[0]).collect();
                let rest = words.into_iter().filter(|c| !weighed.contains(&c.words[0]));
                words = decoded.words.iter().cloned().chain(rest).collect();
            }
            let next = Decoded {
                graph: decoded.graph.clone(),
                free: decoded.free.clone(),
                sentences: decoded.sentences.clone(),
                words,
                more,
                with: decoded.with,
                levels: decoded.levels.clone(),
                long: decoded.long.clone(),
            };
            let read = kept.then(|| std::mem::take(&mut self.last_read));
            self.place(Rc::new(next), time);
            // the long sentences shown by candidate: those it read past them too
            if let (Some(read), Some(mut longs)) = (read, read_longs) {
                let now = std::mem::take(&mut self.last_read);
                self.last_read = read.kept_before(now);
                let have: std::collections::HashSet<ById> =
                    self.last_read.candidates.iter().map(|c| ById(c.clone())).collect();
                for (k, v) in self.longs.borrow().iter() {
                    if have.contains(k) {
                        longs.insert(k.clone(), v.clone());
                    }
                }
                *self.longs.borrow_mut() = longs;
            }
        }
    }

    fn decode(&mut self) -> Decoded {
        let from = self.read_from();
        let len = self.input.len();
        // tap places as the input stands: the 14 keys' letters weighed by them and neighbour keys corrected
        let grouped = self.keyed().is_some_and(|k| k.letters().is_grouped);
        let taps = if grouped { self.recorder.pressed.taps(from, len) } else { None };
        let touches = self.recorder.pressed.touches(from, len);
        let pins = self.recorder.pressed.pins(from, len);
        if pins != self.pins_read {
            // the same edges may show otherwise: a lone key as typed, as the initial taken
            self.shows.borrow_mut().clear();
            self.pins_read = pins;
        }
        let by_hand = self.recorder.pressed.by_hand(from, len);
        let graph = self.p.segmenter.segment(
            &self.input[from..],
            &Typed {
                taps: taps.as_deref(),
                touches: touches.as_deref(),
                by_hand: Some(&by_hand),
                pins: &self.pins_read,
                goes_on: self.held.as_ref().is_some_and(|h| !h.input.is_empty())
                    || self.direct.as_ref().is_some_and(|d| d.goes_on),
            },
        );
        let (graph, free) = self.held_graph(graph);
        let (prev2, prev) = self.prev_pair();
        let after = self.ranked_after();
        let p = &self.p;
        let user = self.user.as_ref().map(|u| &u.model);
        let recorder = &self.recorder;
        let ho = &self.habit_order;
        let sides = self.sides();
        let texts = &self.words;
        let (sentences, with, words, levels) = with_decoder(p, user, &mut self.decoder, |d| {
            let decoding = d.decode(&graph, prev2, prev);
            let mut sentences: Vec<Cand> = decoding.sentences.into_iter().map(Rc::new).collect();
            let mut words: Vec<Cand> = decoding.words.into_iter().map(Rc::new).collect();
            if let Some(s) = &sides {
                words = s.order(d, texts, words);
                sentences = words.iter().filter(|c| !s.is_now(c)).take(DEFAULT_SENTENCES).cloned().collect();
            }
            let cx = Ctx {
                data: p.data,
                index: p.index,
                user,
                recorder,
                tone_allows: p.tone_allows.as_deref(),
                added: &*p.added_words,
                initials: p.segmenter.initials_alone(),
            };
            let text = |w: i32| word_text(p.data, user, w);
            let mut ho = ho.borrow_mut();
            let (enforced, with) = ho.enforce(&cx, d, &graph, from, after.as_deref(), &sentences, &text);
            let first = sentences.first().or(words.first()).cloned();
            let mut read = enforced.clone();
            read.extend(words.iter().cloned());
            let levels = ho.levels(&cx, d, &graph, from, after.as_deref(), first.as_ref(), &read);
            (enforced, with, words, levels)
        });
        if let Some(n) = self.nine_keys.as_mut() {
            n.forget_best();
        }
        let more = words.len() >= DEFAULT_WORDS;
        // the user's own sentences are no one else's business: none where nothing is learned
        let long = if !self.learning() || !self.p.long_phrases || self.recorder.pressed.glided(from, len) {
            Vec::new()
        } else {
            let imports = long_placing::imports_typed(self.keyed().map(|k| k.letters()));
            self.model().map(|u| u.completions(&graph, long_placing::SHOWN, imports)).unwrap_or_default()
        };
        let sentences = self.rerank(sentences, with);
        Decoded { graph: Rc::new(graph), free, sentences, words, more, with, levels: levels.into(), long: long.into() }
    }

    fn now(&self) -> Now {
        let [y, mo, d, h, mi, s] = self.p.clock.now.get();
        Now::new(y, mo, d, h, mi, s)
    }

    // what is left to read, lower case, where it is all fixed letters and some taken off the bar
    fn column_letters(&self) -> Option<String> {
        let from = self.read_from();
        let len = self.input.len();
        if self.nine_keys.is_none() || from >= len || !self.recorder.pressed.any_column(from, len) {
            return None;
        }
        let rest = &self.input[from..];
        let letter = |c: u16| taken_letter(c).or_else(|| (b'A' as u16..=b'Z' as u16).contains(&c).then(|| c + 32));
        if !rest.iter().all(|&c| letter(c).is_some() || crate::pinyin::is_separator(c)) {
            return None;
        }
        Some(rest.iter().filter_map(|&c| letter(c)).map(|c| char::from(c as u8)).collect())
    }

    // what is left to read as a custom phrase's key: each place taken off the bar over its keys by its initial's letter
    fn phrase_keys_typed(&self) -> Text {
        let mut typed = self.input[self.read_from()..].to_vec();
        let Some(keyed) = self.p.segmenter.bar() else { return typed };
        for p in &self.pins_read {
            let spelling = lossy(&p.spelling);
            let initial = crate::pinyin::split(&spelling).map_or(spelling.as_str(), |(i, _)| i);
            if let Some(&letter) = initial.as_bytes().first() {
                typed[p.at] = keyed.letter_taken(letter.to_ascii_uppercase() as u16);
            }
        }
        typed
    }

    fn place(&mut self, decoded: Rc<Decoded>, time: Option<Now>) {
        let listed = self.listed(&decoded, time);
        self.show(decoded, listed);
    }

    // the list as shown: each rule reorders what the one before left, so where one goes in is its place here
    fn listed(&mut self, decoded: &Decoded, time: Option<Now>) -> Listed {
        let from = self.read_from();
        let rest = self.input.len() - from;
        let key = lossy(&self.input[from..]);
        let graph = decoded.graph.clone();
        let keyed = self.p.segmenter.keyed();
        let letters = keyed.map(|k| k.letters());
        let ways = |c: u16| self.p.segmenter.phrase_ways(c);
        let taken = |s: &str| keyed.map(|k| k.taken_as(s)).unwrap_or_default();
        // built-ins under their keys only on full pinyin: 双拼's sj, xq spell syllables
        let built_ins = self.p.segmenter.spells_full_pinyin() && self.p.built_in_phrases;
        let (phrases, keys) = self.p.phrase_book.typed(&self.phrase_keys_typed(), built_ins, letters, &ways, &taken);
        // asked once, so what is shown and what is kept agree
        let time = time.or_else(|| (!keys.is_empty()).then(|| self.now()));
        let placed: HashMap<String, Phrase> = match &time {
            None => HashMap::new(),
            Some(t) => phrases.offered(&keys, t).into_iter().map(|o| (o.text, o.phrase)).collect(),
        };
        // phrases, emoji and Chaizi characters are text, no word
        let as_text = |text: &str| cand(text.to_string(), rest, 0.0, vec![NO_WORD], vec![rest]);
        let user = self.model();
        // a sentence blocked whole is left out of what habits put in too
        let sentence_blocked = |c: &Cand| {
            c.words.len() > 1
                && user.is_some_and(|u| u.blocks_sentence(&u16s(&c.text), || self.entries(c, Some(&graph))))
        };
        let mut all: Vec<Cand> = decoded.sentences.clone();
        all.extend(decoded.words.iter().cloned());
        let mut seen = std::collections::HashSet::new();
        let read_all: Vec<Cand> =
            all.into_iter().filter(|c| seen.insert(c.text.clone())).filter(|c| !sentence_blocked(c)).collect();
        // copied, with their sets, only where a sentence is to be left out
        let blocked: Vec<Vec<bool>> =
            decoded.levels.iter().map(|l| l.injected.iter().map(&sentence_blocked).collect()).collect();
        let levels: std::borrow::Cow<[Level]> = if blocked.iter().flatten().any(|&b| b) {
            let level = |(l, b): (&Level, &Vec<bool>)| Level {
                injected: l.injected.iter().zip(b).filter(|(_, b)| !**b).map(|(c, _)| c.clone()).collect(),
                ..l.clone()
            };
            decoded.levels.iter().zip(&blocked).map(level).collect::<Vec<_>>().into()
        } else {
            std::borrow::Cow::Borrowed(&decoded.levels[..])
        };
        let mut ordered = {
            let cx = self.ctx();
            self.habit_order.borrow().order(&cx, &graph, &read_all, &decoded.sentences, &levels, self.p.page_size)
        };
        // the first two with the user's kept words stay ahead of the decoder's other sentences, whatever ranks or holds
        // back after; a pin or first over the whole input, kept as the whole sentence, is one of them
        let whole: Vec<&Cand> = ordered
            .list
            .iter()
            .filter(|c| c.end == rest && matches!(ordered.tier(c), Some(Tier::Pinned | Tier::FirstHere)))
            .collect();
        let blocks = (decoded.with > 0 || !whole.is_empty()).then(|| {
            let mut with: HashSet<String> = HashSet::new();
            for t in whole.iter().copied().chain(&decoded.sentences[..decoded.with]).map(|c| &c.text) {
                if with.len() < PUT_FIRST {
                    with.insert(t.clone());
                }
            }
            let rest: HashSet<String> =
                decoded.sentences.iter().map(|c| c.text.clone()).filter(|t| !with.contains(t)).collect();
            (with, rest)
        });
        let in_blocks = |list: &mut Vec<Cand>| {
            if let Some((with, without)) = &blocks {
                enforced::in_blocks(list, with, without);
            }
        };
        // what habits and long sentences put in knows nothing of what is held
        if graph.has_chosen() || self.mark().is_some() {
            ordered.list.retain(|c| self.listed_now(&graph, c));
        }
        in_blocks(&mut ordered.list);
        // by keys read before the phrases and emoji go in: theirs are places in the list as shown
        let mut read = self.with_long(&ordered, decoded, rest);
        by_keys_read(&mut read);
        let pinned = ordered.pinned();
        // a phrase of order k a place down where a pin leads: the pin stays first
        let with_phrases = |list: &[Cand]| -> Vec<Cand> {
            let pin = pinned.filter(|p| list.first().is_some_and(|f| Rc::ptr_eq(f, p)));
            let unpinned = if pin.is_none() { list.to_vec() } else { list[1..].to_vec() };
            let placed =
                phrases.place(&keys, || time.expect("a time"), unpinned, |c| &c.text, |c| c.end == rest, 0, as_text);
            let mut out: Vec<Cand> = pin.into_iter().cloned().collect();
            match pin {
                None => out.extend(placed),
                Some(p) => out.extend(placed.into_iter().filter(|c| c.text != p.text)),
            }
            out
        };
        // what a habit put first or used, and own words, are never held back as coarse
        let kept = |c: &Cand| ordered.tier(c).is_some_and(|t| t <= Tier::Mine);
        let coarse = CoarseCandidates { coarse: &self.p.coarse, data: self.p.data, index: self.p.index, user };
        let page = self.p.page_size;
        let read_placed = with_phrases(&read);
        let asked = coarse.asked(&graph, &read_placed, &kept);
        let read_held = coarse.held(asked, &read_placed, page, &kept);
        // the emoji go with the readings shown first, never a coarse one held back; built-ins of a word only where the
        // input is not their key
        let now = || time.unwrap_or_else(|| self.now());
        let word_phrases = |word: &str| {
            if self.p.built_in_phrases && placed.is_empty() {
                self.p.phrase_book.built_ins_of(word, now).into_iter().map(|o| self.p.clock.fill(o)).collect()
            } else {
                Vec::new()
            }
        };
        let emoji = &self.p.emoji;
        let emoji_of = |word: &str| {
            aside_blocks::emoji(&**emoji, user, word, || {
                read.iter().find(|c| c.text == word).and_then(|c| self.entries(c, Some(&graph)))
            })
        };
        let symbols = &self.p.symbols;
        let symbols_of = |word: &str| {
            aside_blocks::emoji(&**symbols, user, word, || {
                read.iter().find(|c| c.text == word).and_then(|c| self.entries(c, Some(&graph)))
            })
        };
        let shown_first = {
            let mut shown = coarse.order(&read_placed, page, &read_held);
            in_blocks(&mut shown);
            shown.retain(|c| !holds(&read_held, c));
            shown.truncate(EmojiCandidates::NAMES);
            shown
        };
        let parts = if self.pins_read.is_empty() { key.clone() } else { with_taken(&key, &self.pins_read) };
        let with_aside = AsideCandidates::place(
            &read,
            &parts,
            &emoji_of,
            &symbols_of,
            Some(self.p.chaizi.as_ref()),
            |c: &Cand| c.text.as_str(),
            |c: &Cand| c.end == rest,
            as_text,
            &word_phrases,
            Some(&shown_first),
            |c: &Cand| ordered.tier(c) == Some(Tier::Lifted),
        );
        let same = with_aside.aside.is_empty();
        let listed = if same { read_placed } else { with_phrases(&with_aside.candidates) };
        let held = if same { read_held } else { coarse.held(asked, &listed, page, &kept) };
        let aside: HashMap<String, String> = with_aside.aside.into_iter().collect();
        // the common words' replacements first, a pin after them
        let ordered_list = coarse.order(&listed, page, &held);
        let (mut common, shown_common) = self.common_first(&graph, &key, ordered_list, as_text);
        // a demotion, the user's word on this very candidate, moves it after
        in_blocks(&mut common);
        let (mut placed_order, demoted, low) = self.place_demoted(common, &held, &kept, asked, &graph, &placed);
        // an import is never first for the first being put back or held: the dictionary's next is
        let dictionary_next = match placed_order.first() {
            Some(f) if ordered.tier(f) == Some(Tier::Imported) => placed_order.iter().position(|c| {
                c.end == f.end
                    && ordered.tier(c) == Some(Tier::Dictionary)
                    && !demoted.contains(&ById(c.clone()))
                    && !holds(&held, c)
            }),
            _ => None,
        };
        if let Some(i) = dictionary_next {
            placed_order[..=i].rotate_right(1);
        }
        // letters taken off the bar and every key fixed: the letters themselves first, no word to learn
        let spelt = self.column_letters();
        let mut shown_order: Vec<Cand> = match &spelt {
            None => placed_order.clone(),
            Some(t) => {
                std::iter::once(as_text(t)).chain(placed_order.iter().filter(|c| c.text != *t).cloned()).collect()
            }
        };
        if graph.has_chosen() || self.mark().is_some() {
            shown_order.retain(|c| self.listed_now(&graph, c));
        }
        // a piece gone back to: what it is now first
        let offered = self.held.as_ref().map(|_| shown_order.clone());
        if let Some(m) = self.mark() {
            let now = lossy(m.now());
            if let Some(i) = shown_order.iter().position(|c| c.text == now) {
                shown_order[..=i].rotate_right(1);
            } else if !now.is_empty() {
                // rarer than what is read yet
                let word = Some(self.p.index.find(m.now()))
                    .filter(|&w| w >= 0 && self.reading(&graph, graph.start, graph.end(), w).is_some());
                shown_order.insert(0, cand(now, rest, 0.0, vec![word.unwrap_or(NO_WORD)], vec![rest]));
            }
        } else if let Some(h) = &self.held {
            let now = lossy(&h.pieces[0].text);
            let c = match shown_order.iter().position(|c| c.text == now && c.end == rest) {
                Some(i) => shown_order.remove(i),
                None => as_text(&now),
            };
            shown_order.insert(0, c);
        }
        // a coarse candidate held, or a demoted one, past a first page the list does not fill yet: it reads on
        let unsettled = !held.is_empty() && listed.len() - held.len() < page
            || !demoted.is_empty() && placed_order.len() < page + demoted.len() + low;
        Listed {
            key,
            time,
            placed,
            ordered,
            placed_order,
            dictionary_next,
            held,
            demoted,
            spelt,
            shown_order,
            offered,
            shown_common,
            aside,
            unsettled,
        }
    }

    // [listed] shown: the preedit, its places and its marks go by it
    fn show(&mut self, decoded: Rc<Decoded>, listed: Listed) {
        let Listed {
            key,
            time,
            placed,
            ordered,
            placed_order,
            dictionary_next,
            held,
            demoted,
            spelt,
            shown_order,
            offered,
            shown_common,
            mut aside,
            unsettled,
        } = listed;
        let graph = decoded.graph.clone();
        let rest = self.input.len() - self.read_from();
        // the first reading of all the input shown: preedit, offered syllables and Enter's text go by it; one not
        // demoted if there is
        let fits = |c: &&Cand| c.end == rest && !holds(&held, c);
        let best = dictionary_next
            .map(|_| &placed_order[0])
            .filter(fits)
            .into_iter()
            .chain(&ordered.list)
            .find(|c| fits(c) && !demoted.contains(&ById((*c).clone())))
            .or_else(|| ordered.list.iter().find(fits))
            // held back or not, else what is around a character chosen shows as keys
            .or_else(|| ordered.list.iter().find(|c| graph.has_chosen() && c.end == rest))
            .cloned()
            .or_else(|| {
                placed_order
                    .iter()
                    .find(|c| !shown_common.contains_key(&c.text))
                    .filter(|_| !decoded.sentences.is_empty())
                    .map(|c| through_end(c, graph.end()))
            });
        let aside_first = shown_order.first().map(|c| c.text.clone()).filter(|t| aside.contains_key(t));
        let mut notes = Vec::new();
        let shown = self.preedit(&graph, best.as_ref(), &key, aside_first.as_deref(), &mut notes);
        // Enter puts in the keys as read without 拆字: the parts' spelling is no reading of them
        let enter = aside_first.is_some().then(|| self.preedit(&graph, best.as_ref(), &key, None, &mut notes).text);
        let picked = self.picked_text();
        let len = self.input.len();
        let marks: Vec<(i32, i32)> =
            shown.marks.iter().map(|&(a, b)| ((a + picked.len()) as i32, (b + picked.len()) as i32)).collect();
        let (rest_shown, mut places) = shown.places(picked.len(), len);
        let mut piece_end = 0;
        places.pieces = self
            .pieces
            .iter()
            .map(|p| {
                piece_end += p.text.len();
                piece_end
            })
            .collect();
        let mut preedit = picked;
        preedit.extend_from_slice(&rest_shown);
        if let Some(t) = spelt {
            aside.insert(t, String::new());
        }
        self.last_read = Read {
            candidates: shown_order,
            decoded: Some(decoded),
            time,
            placed,
            common: shown_common,
            preedit,
            rest_shown: enter.unwrap_or(rest_shown),
            places,
            unsettled,
            aside,
            ranks: ordered.ranks,
            marks,
            offered,
            best,
            direct: None,
        };
        if let Some(n) = self.nine_keys.as_mut() {
            for (from, ends, syllables) in notes {
                n.note(from, &ends, &syllables);
            }
        }
    }

    pub(super) fn ctx(&self) -> Ctx<'_, 'd> {
        Ctx {
            data: self.p.data,
            index: self.p.index,
            user: self.model(),
            recorder: &self.recorder,
            tone_allows: self.p.tone_allows.as_deref(),
            added: &*self.p.added_words,
            initials: self.p.segmenter.initials_alone(),
        }
    }

    fn preedit(
        &self,
        graph: &SyllableGraph,
        best: Option<&Cand>,
        key: &str,
        first_aside: Option<&str>,
        notes: &mut Vec<Note>,
    ) -> PlacesBuilder {
        let from = self.read_from();
        if let Some(b) = parts_spelt(self.p.chaizi.as_ref(), key, first_aside, from) {
            return b;
        }
        match best {
            None => {
                let mut b = PlacesBuilder::default();
                b.add(&self.p.segmenter.typed_or_self(&graph.input), from, self.input.len(), false);
                b
            }
            Some(best) => self.preedit_of(graph, best, notes),
        }
    }

    // the user's sentences shown last, by candidate: their readings are longer than the input, so no walk finds them
    fn with_long(&self, ordered: &Ordered, decoded: &Decoded, rest: usize) -> Vec<Cand> {
        let level = decoded.levels.iter().find(|l| l.end == rest).filter(|_| !decoded.long.is_empty());
        let habits = self.recorder.habits.clone();
        let pinned = level.and_then(|l| habits.pinned(&l.code)).map(|w| lossy(&w.text));
        let first_here = level.and_then(|l| habits.first(&l.code, &l.prev)).map(|w| lossy(&w.text));
        let (list, shown) = long_placing::place(
            &ordered.list,
            ordered.pinned().is_some(),
            &decoded.long,
            rest,
            pinned.as_deref(),
            first_here.as_deref(),
        );
        *self.longs.borrow_mut() = shown;
        list
    }

    // [list] with the replacements whose key is what is left of the input first, those by their text; none for a
    // glide, whose letters are no key typed
    fn common_first(
        &mut self,
        graph: &SyllableGraph,
        key: &str,
        list: Vec<Cand>,
        as_text: impl Fn(&str) -> Cand,
    ) -> (Vec<Cand>, HashMap<String, Found>) {
        let key16 = u16s(key);
        let o = &self.owned;
        if o.found_of != Some(graph.id()) || o.found_for != key16 {
            let found = if self.recorder.pressed.glided(self.read_from(), self.input.len()) {
                Vec::new()
            } else {
                let keyed = self.p.segmenter.keyed();
                let seg = &self.p.segmenter;
                let spell = |s: i32| seg.typed_as(s);
                let ways = |c: u16| keyed.and_then(|k| k.phrase_ways(c));
                let taken = |s: &str| keyed.map(|k| k.taken_as(s)).unwrap_or_default();
                let letters = keyed.map(|k| k.letters());
                let initials = seg.initials_alone();
                self.p.common_words.typed(&key16, &self.p.spelling, &spell, letters, &ways, &taken, initials)
            };
            let o = &mut self.owned;
            o.found_of = Some(graph.id());
            o.found_for = key16;
            o.found = found;
        }
        // a word taken off the bar's other readings is not typed
        let found = &self.owned.found;
        let found: Cow<[Found]> = if self.pins_read.is_empty() {
            Cow::Borrowed(found)
        } else {
            Cow::Owned(found.iter().filter(|f| list.iter().any(|c| c.text == f.word)).cloned().collect())
        };
        let by_text = found.iter().map(|f| (f.text.clone(), f.clone())).collect();
        (CommonWordBook::first(&found, list, |c| c.text.as_str(), as_text), by_text)
    }

    /// `Shows.readings`: each word of [c] read along [graph]; None if one is raw text.
    pub(super) fn readings(&self, c: &Cand, graph: &SyllableGraph) -> Option<Vec<Reading>> {
        let mut from = graph.start;
        let mut out = Vec::with_capacity(c.words.len());
        for (i, &word) in c.words.iter().enumerate() {
            if word == NO_WORD {
                return None;
            }
            out.push(self.reading(graph, from, c.ends[i], word)?);
            from = c.ends[i];
        }
        Some(out)
    }

    /// `Shows.slips`: the keys of [c] read other than as typed, each place to those meant: learned so.
    pub(super) fn slips(&self, graph: &SyllableGraph, readings: Option<&[Reading]>) -> Meant {
        let mut out = Meant::new();
        if !graph.has_other_readings() {
            return out;
        }
        let from = self.read_from();
        for r in readings.unwrap_or_default() {
            out.extend(r.slips.iter().map(|(&at, keys)| (from + at, keys.clone())));
        }
        out
    }

    // the rest of the preedit for [best], with each place's input position: syllables spaced, or `'` where typed
    pub(super) fn preedit_of(&self, graph: &SyllableGraph, best: &Cand, notes: &mut Vec<Note>) -> PlacesBuilder {
        let base = self.read_from();
        let mut parts: Vec<Text> = Vec::new();
        let mut ends: Vec<usize> = Vec::new();
        let mut marked: Vec<bool> = Vec::new();
        let mut syllable: Vec<bool> = Vec::new();
        let mut cuts: HashMap<usize, (usize, usize)> = HashMap::new();
        let mut from = graph.start;
        let mut raw = false;
        let seg = &self.p.segmenter;
        for (i, &word) in best.words.iter().enumerate() {
            let to = best.ends[i];
            let r = if word == NO_WORD { None } else { self.reading(graph, from, to, word) };
            match r {
                Some(r) if r.syllables.len() > 1 && r.syllables.iter().all(|&s| crate::pinyin::is_letter(s)) => {
                    parts.push(r.shown.concat());
                    ends.push(*r.ends.last().expect("a syllable"));
                    marked.push(false);
                    syllable.push(false);
                    raw = false;
                }
                Some(r) => {
                    let chosen = |k: usize| self.chosen_at(base + graph.from(r.edges[k]));
                    for (k, &e) in r.edges.iter().enumerate() {
                        if let Some(cut) = self.cut(graph, e, r.syllables[k], &r.shown[k]) {
                            cuts.insert(parts.len() + k, cut);
                        }
                    }
                    parts.extend((0..r.shown.len()).map(|k| chosen(k).unwrap_or(&r.shown[k]).clone()));
                    syllable.extend(r.syllables.iter().map(|&s| !crate::pinyin::is_letter(s)));
                    ends.extend_from_slice(&r.ends);
                    marked.extend(r.syllables.iter().zip(&r.edges).map(|(&s, &e)| corrected(graph, e, s)));
                    notes.push((base + from, r.ends.iter().map(|e| base + e).collect(), r.syllables.clone()));
                    raw = false;
                }
                None if self.chosen_at(base + from).is_some() => {
                    parts.push(self.chosen_at(base + from).expect("chosen").clone());
                    ends.push(to);
                    marked.push(false);
                    syllable.push(true);
                    raw = false;
                }
                None if raw => {
                    parts.last_mut().expect("a part").extend(seg.typed_or_self(graph.text(from, to)));
                    *ends.last_mut().expect("an end") = to;
                }
                None => {
                    parts.push(seg.typed_or_self(graph.text(from, to)));
                    ends.push(to);
                    marked.push(false);
                    syllable.push(false);
                    raw = true;
                }
            }
            from = to;
        }
        // a taken syllable or initial shown as its keys is fewer letters than it has: one piece, unless an edit left
        // the cursor inside it, which must show where it is
        let at = self.cursor as i64 - base as i64;
        let keys_shown = self.p.keys_shown && self.keyed().is_some();
        let added = |at: usize| self.nine_keys.as_ref().is_some_and(|n| n.added_at(&self.input, at));
        let unseen = |at: usize| self.nine_keys.as_ref().is_some_and(|n| n.unseen_at(at));
        let chosen = |at: usize| self.chosen_at(at).is_some();
        joined(graph, &parts, &ends, base, &marked, &syllable, &cuts, &chosen, &added, &unseen, &|start, end, shown| {
            chosen(base + start)
                || keys_shown
                    && (b'a' as u16..=b'z' as u16).contains(&graph.input[start])
                    && shown.len() < end - start
                    && !(start as i64 + 1..end as i64).contains(&at)
        })
    }

    // where 双拼's two keys part [shown]: the letters of the first, and the place in [graph]'s input after it. Of a key
    // pressed twice its first press is the second key's; of one left out the place is where it goes; swapped ones have
    // none between them
    fn cut(&self, graph: &SyllableGraph, edge: usize, syllable: i32, shown: &[u16]) -> Option<(usize, usize)> {
        let text = graph.edge_text(edge);
        let fixed = graph.fix(edge, syllable);
        let keys = self.keys_of(graph, edge, syllable);
        let letters = || self.p.segmenter.first_key_letters(&keys, shown);
        let after = match graph.slip(edge, syllable).filter(|_| fixed.is_some()) {
            None => 1,
            // only 双拼 shows its keys
            Some(_) if !self.p.keys_shown && letters().is_none() => return None,
            Some((2, Slip::Twice)) => 2,
            Some((_, Slip::Twice)) => 1,
            Some((1, Slip::Missed(_))) => 0,
            Some(_) => return Some((shown.len(), graph.to(edge))),
        };
        let last = text.len().checked_sub(after).filter(|&l| l > 0 && graph.kind(edge) == Kind::Syllable)?;
        // a syllable taken whole stands in the input as its letters
        if self.keyed().is_some_and(|k| last < text.len() && !k.is_key(text[last])) {
            return None;
        }
        // a letter a key, but for one pressed twice or left out
        let letters = if keys == shown { fixed.map(|_| 1) } else { letters() };
        Some((letters?, graph.from(edge) + last))
    }

    pub(super) fn shown(&self, graph: &SyllableGraph, edge: usize, syllable: i32) -> Text {
        let kind = graph.kind(edge);
        let spelling = || u16s(syllables().spelling(syllable));
        // a Latin word's letter in lower case, as typed on the full keyboard
        if kind == Kind::Letter {
            return u16s(&syllables().spelling(syllable).to_lowercase());
        }
        // several syllables a key: shown as its keys, what was taken would not tell
        let pins = if self.pins_read.is_empty() { None } else { Some(&self.recorder.pressed) };
        let pin = pins.and_then(|p| p.pinned(self.read_from() + graph.from(edge)));
        if let Some((pin, length)) = pin.and_then(|r| Some((r.pin.as_ref()?, r.length))) {
            let whole = kind == Kind::Syllable && (length == 1 || !self.p.keys_shown);
            return if whole { spelling() } else { pin.clone() };
        }
        if self.p.keys_shown {
            return self.keys_of(graph, edge, syllable);
        }
        // digits say nothing: the syllable read, and of one still being typed as many letters as were typed
        if let Some(k) = self.keyed() {
            return if kind == Kind::Syllable {
                k.spelt(syllable)
            } else {
                k.started(syllable, graph.edge_text(edge).len())
            };
        }
        if self.p.spell && kind == Kind::Syllable {
            return spelling();
        }
        // a slipped key shows as meant: `nihap` as ni hao
        if graph.is_slip(edge) {
            return spelling();
        }
        graph.edge_text(edge).to_vec()
    }

    fn keys_of(&self, graph: &SyllableGraph, edge: usize, syllable: i32) -> Text {
        let text = graph.edge_text(edge);
        let slips = graph.meant(edge, syllable);
        let own = |(i, &c): (usize, &u16)| slips.get(&(graph.from(edge) + i)).cloned().unwrap_or_else(|| vec![c]);
        let meant: Text = text.iter().enumerate().flat_map(own).collect();
        let keyed = self.keyed();
        keyed.and_then(|k| k.keys_shown(&meant, syllable)).unwrap_or_else(|| self.p.segmenter.typed_or_self(&meant))
    }

    /// `Shows.reading`: kept per graph start while the graph is the same before its end.
    pub(super) fn reading(&self, graph: &SyllableGraph, from: usize, to: usize, word: i32) -> Option<Reading> {
        let keeps = self.shows.borrow().keeps;
        if !keeps || word >= self.p.data.vocabulary.size() as i32 || to >= KEPT_PLACES {
            return self.walk(graph, from, to, word);
        }
        {
            let mut s = self.shows.borrow_mut();
            if s.kept_graph.as_ref().map(|g| g.id()) != Some(graph.id()) {
                let same =
                    s.kept_graph.as_ref().filter(|g| g.start == graph.start).map_or(-1, |g| graph.same_until(g) as i64);
                s.kept.retain(|&k, _| ((k >> TO_SHIFT) as i64) <= same);
                s.kept_graph = Some(graph.clone());
            }
        }
        let key = ((to as u64) << TO_SHIFT) | ((from as u64) << 32) | word as u32 as u64;
        if let Some(r) = self.shows.borrow().kept.get(&key) {
            return r.clone();
        }
        let r = self.walk(graph, from, to, word);
        self.shows.borrow_mut().kept.insert(key, r.clone());
        r
    }

    pub(super) fn walk(&self, graph: &SyllableGraph, from: usize, to: usize, word: i32) -> Option<Reading> {
        self.shows.borrow_mut().walked += 1;
        let own = self.model().filter(|_| word >= self.p.data.vocabulary.size() as i32).map(|u| u as &dyn UserWords);
        reading(graph, from, to, word, &self.p.data.dictionary, own, &mut |e, s| self.shown(graph, e, s))
    }
}

/// `misreading`: a word often misread typed by a misreading: the true reading with tones, else "". Syllables may be
/// typed by their start, the last ones not at all, but the typing must not fit the true reading too, unless it is a
/// misreading whole (嘞 le, a start of lei).
pub(super) fn misreading(data: &PinyinData, text: &str, typed: &str) -> String {
    let Some(word) = data.misreadings.get(text) else { return String::new() };
    let reading = aside_blocks::toneless(&word.reading);
    let whole = |spelling: &str| spelling.replace('\'', "") == typed;
    if typed.is_empty() || whole(&reading) || fits(&reading, typed) && !word.misread.iter().any(|m| whole(m)) {
        return String::new();
    }
    if word.misread.iter().any(|m| fits(m, typed)) { word.reading.clone() } else { String::new() }
}

// whether [typed] is [spelling]'s syllables in order, each by a non-empty start; later ones may be untyped
fn fits(spelling: &str, typed: &str) -> bool {
    let typed: Vec<u16> = typed.encode_utf16().collect();
    let n = typed.len();
    let mut reached = vec![false; n + 1];
    reached[0] = true;
    for syllable in spelling.split('\'') {
        if reached[n] {
            return true;
        }
        let syllable: Vec<u16> = syllable.encode_utf16().collect();
        let mut next = vec![false; n + 1];
        for i in 0..n {
            if !reached[i] {
                continue;
            }
            let mut k = 0;
            while k < syllable.len() && i + k < n && typed[i + k] == syllable[k] {
                k += 1;
                next[i + k] = true;
            }
        }
        reached = next;
    }
    reached[n]
}

/// `uAlone`: 拆字's U alone, not the plain u.
pub(super) fn u_alone(chaizi: &dyn PartsLookup, input: &[u16]) -> bool {
    input.len() == 1 && input[0] == chaizi.key() && chaizi.key() != crate::phrase::Chaizi::KEY
}

// parts first offered by their full pinyin alone show spelt so, not as 双拼 cuts the keys: U niu niu niu; on grouped
// keys always, several letters a key being unreadable
fn parts_spelt(chaizi: &dyn PartsLookup, key: &str, first: Option<&str>, from: usize) -> Option<PlacesBuilder> {
    let first = first?;
    let key16 = u16s(key);
    if key16.len() < 2 || key16[0] != chaizi.key() {
        return None;
    }
    let syllables = chaizi.spelt(&lossy(&key16[1..]), first)?;
    let mut shown = PlacesBuilder::default();
    let lead: Text = if key16[0] == CHAIZI { vec![b'U' as u16] } else { key16[..1].to_vec() };
    shown.add(&lead, from, from + 1, false);
    let mut at = from + 1;
    for (s, end) in syllables {
        shown.add(&[b' ' as u16], at, at, false).add(&u16s(&s), at, from + 1 + end, false);
        at = from + 1 + end;
    }
    Some(shown)
}

fn through_end(c: &Cand, end: usize) -> Cand {
    if c.end >= end {
        return c.clone();
    }
    let mut words = c.words.clone();
    words.push(NO_WORD);
    let mut ends = c.ends.clone();
    ends.push(end);
    Rc::new(Candidate { text: c.text.clone(), end, score: c.score, words, ends })
}

/// `joined`: [parts] of [graph]'s input joined for the preedit; [base] where the graph's input starts in the
/// session's.
fn joined(
    graph: &SyllableGraph,
    parts: &[Text],
    ends: &[usize],
    base: usize,
    marked: &[bool],
    syllable: &[bool],
    cuts: &HashMap<usize, (usize, usize)>,
    chosen: &dyn Fn(usize) -> bool,
    added: &dyn Fn(usize) -> bool,
    unseen: &dyn Fn(usize) -> bool,
    whole: &dyn Fn(usize, usize, &[u16]) -> bool,
) -> PlacesBuilder {
    let mut out = PlacesBuilder::default();
    out.add(&graph.input[..graph.start], base, base + graph.start, false);
    for k in 0..parts.len() {
        let start = if k == 0 { graph.start } else { ends[k - 1] };
        if k > 0 && graph.input[start - 1] == SEPARATOR {
            let joiner = if unseen(base + start - 1) { b' ' as u16 } else { SEPARATOR };
            out.add(&[joiner], base + start - 1, base + start, false);
        } else if k > 0 {
            out.add(&[b' ' as u16], base + start, base + start, false);
        }
        // a separator ending the part shows as the next joiner, or, last, after it; a zhuyin tone as its mark
        let last = graph.input[ends[k] - 1];
        let end = if last == SEPARATOR { ends[k] - 1 } else { ends[k] };
        let tone = ZhuyinKeys::tone_of(last);
        let mut shown = parts[k].clone();
        if tone > 0 && !chosen(base + start) {
            shown.push(ZhuyinKeys::mark(tone));
        }
        let w = whole(start, end, &parts[k]);
        if syllable[k] && !shown.is_empty() {
            out.syllables.push((out.text.len(), out.text.len() + shown.len() - 1, base + start));
        }
        match cuts.get(&k).filter(|_| !w) {
            Some(&(cut, last)) => out.add_cut(&shown, base + start, base + last, base + end, cut, marked[k]),
            None => out.add_marked(&shown, base + start, base + end, w, marked[k]),
        };
        // the 分词 just pressed shows at once, so the user sees it typed and then deleted; a taken syllable's own does
        // not
        if k + 1 == parts.len() && end < ends[k] && !added(base + end) {
            out.add(&[SEPARATOR], base + end, base + ends[k], false);
        }
    }
    out
}

// a slip or a misspelling, not a fuzzy sound: that one the user asked for
fn corrected(graph: &SyllableGraph, edge: usize, syllable: i32) -> bool {
    if graph.is_slip(edge) {
        return true;
    }
    let m = graph.matches(edge);
    let i = m.index_of(syllable);
    i >= 0 && m.flags[i as usize] & crate::pinyin::flags::TYPO != 0
}

/// `ownWord`: the user's own word [learned] that the decoder's last word [decoded] ends, made of several:
/// 联想 goes on from it. NO_WORD where the decoder's is it.
pub(super) fn own_word(user: Option<&UserModel>, decoded: &[u16], learned: &[u16]) -> i32 {
    if learned.len() <= decoded.len() || !learned.ends_with(decoded) {
        return NO_WORD;
    }
    user.and_then(|u| u.ids_of_text(learned).first().copied()).unwrap_or(NO_WORD)
}

pub(super) fn is_one_han(text: &[u16]) -> bool {
    code_point_count(text) == 1 && code_points(text).next().is_some_and(is_ideographic)
}

pub(super) fn separates(c: u16, nine_keys_separate: bool) -> bool {
    c == SEPARATOR || c == NINE_KEYS_SEPARATOR && nine_keys_separate
}

/// `semicolonRead`: what [c] types at [cursor] on [keyed]: 九键双拼's 1 sends 微软's `;` as a final where the key
/// before makes a syllable with it, else the separator (nothing with no key before); any other key itself.
pub(super) fn semicolon_read(
    c: u16,
    keyed: Option<&dyn Keyed>,
    input: &[u16],
    from: usize,
    cursor: usize,
) -> Option<u16> {
    let nine_sp = NineKeyLetters::nine_sp();
    let Some(k) = keyed.filter(|k| c == nine_sp.key(b';' as u16) && k.letters() == nine_sp) else { return Some(c) };
    let lead = lead_of(input, from, cursor, &|x| k.is_key(x));
    match lead {
        Some(l) if k.ends_syllable_after(&l, c) => Some(c),
        _ if cursor == from => None,
        _ => Some(SEPARATOR),
    }
}

/// The key before [cursor] that the next key would end a syllable with, or a taken initial; None where an initial
/// goes.
fn lead_of(input: &[u16], from: usize, cursor: usize, is_key: &dyn Fn(u16) -> bool) -> Option<Text> {
    let lower = |c: u16| (b'a' as u16..=b'z' as u16).contains(&c);
    let mut i = cursor;
    while i > from && is_key(input[i - 1]) {
        i -= 1;
    }
    let mut start = i as i64 - 1;
    if start > from as i64 && input[start as usize] == SEPARATOR && lower(input[start as usize - 1]) {
        while start > from as i64 && lower(input[start as usize - 1]) {
            start -= 1;
        }
    }
    let taken: Option<Text> = (start < i as i64 - 1).then(|| input[start as usize..i - 1].to_vec()).filter(|t| {
        let s = lossy(t);
        syllables().id(&s) < 0 || crate::pinyin::split_spelling(&s).is_none()
    });
    let keys = cursor - i + usize::from(taken.is_some());
    if keys % 2 == 0 {
        None
    } else if cursor > i {
        Some(vec![input[cursor - 1]])
    } else {
        taken
    }
}

/// After the first, the candidates reading more keys first: the first (the sentence, a pin) stays where it is, and what
/// was learned orders only those reading as many.
pub fn by_keys_read(list: &mut [Cand]) {
    if let Some((_, rest)) = list.split_first_mut() {
        rest.sort_by_key(|c| std::cmp::Reverse(c.end));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pinyin::{GroupedShuangpinSegmenter, ShuangpinScheme};

    #[test]
    fn after_the_first_longer_readings_go_first_and_equal_ones_in_their_order() {
        let c = |t: &str, end: usize| cand(t.to_string(), end, 0.0, vec![NO_WORD], vec![end]);
        let mut list = vec![c("天", 4), c("天气不错", 8), c("提", 2), c("天气", 6), c("体", 2), c("天启", 6)];
        by_keys_read(&mut list);
        let texts: Vec<&str> = list.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(texts, ["天", "天气不错", "天气", "天启", "提", "体"]);
    }

    #[test]
    fn the_nine_keys_1_is_ing_where_it_ends_a_syllable_and_else_the_separator() {
        let nine = NineKeyLetters::nine_sp();
        let ms = GroupedShuangpinSegmenter::new(ShuangpinScheme::named("MICROSOFT").unwrap(), nine, &[], true);
        let one = nine.key(b';' as u16);
        let ing = Some(one);
        let sep = Some(SEPARATOR);
        // what is typed, its letters on their keys; where it is read from; the cursor
        let rows = [
            ("y", 0, 1, ing),
            ("y;", 0, 2, sep),
            // counted from past what is committed already
            ("yiy", 2, 3, ing),
            ("yiy", 1, 3, sep),
            ("yyi", 0, 1, ing),
            ("yyi", 0, 2, sep),
            // a zero-initial syllable, ang: whole
            ("oh", 0, 2, sep),
            // taken off the bar: a whole syllable, then an initial, its final if it makes one
            ("ying'", 0, 5, sep),
            ("y'", 0, 2, ing),
            ("g'", 0, 2, sep),
            ("g", 0, 1, sep),
            ("", 0, 0, None),
            ("yi", 2, 2, None),
        ];
        for (typed, from, cursor, want) in rows {
            let taken = typed.ends_with('\'');
            let input: Text = typed.encode_utf16().map(|c| if taken { c } else { nine.key(c) }).collect();
            assert_eq!(semicolon_read(one, Some(&ms), &input, from, cursor), want, "{typed} {from} {cursor}");
        }
    }
}
