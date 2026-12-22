// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{CharReadings, Entry, InkReading, first_code_point, last_character};
use crate::data::{NO_WORD, PinyinDictionary, Vocabulary, WordIndex};
use crate::lattice::{CoarseWords, UserWords, WordScorer};
use crate::learn::imported::java_double_cmp;
use crate::text::{Text, code_point_count};
use crate::util::LinkedMap;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// `HandwritingDecoder.INK_WEIGHT`.
pub const INK_WEIGHT: f64 = 1.0;
/// `HandwritingDecoder.ALTERNATIVES`.
pub const ALTERNATIVES: usize = 12;
/// `HandwritingDecoder.BEAM`.
pub const BEAM: usize = 16;
/// `HandwritingDecoder.BEST`.
pub const BEST: usize = 5;

// above any dictionary log10 weight; a float still tells counts a quarter apart up to 50 000
const USER_READING: f32 = 1e6;
const MAX_WORD: usize = 8;

/// `HandwritingDecoder.Sentence`: its words are None where one has no reading.
#[derive(Debug, Clone, PartialEq)]
pub struct Sentence {
    pub text: Text,
    pub words: Option<Vec<Entry>>,
    pub score: f32,
}

/// `HandwritingDecoder.Decoding`: [endings], per reading of the last position, the best sentence ending with it;
/// [top], the best whatever they end with, for a sentence model.
#[derive(Debug, Clone, PartialEq)]
pub struct Decoding {
    pub endings: Vec<Sentence>,
    pub top: Vec<Sentence>,
}

impl Decoding {
    fn of(endings: Vec<Sentence>) -> Self {
        let top = endings.iter().take(1).cloned().collect();
        Decoding { endings, top }
    }

    pub fn text(&self) -> Text {
        self.endings.first().map(|s| s.text.clone()).unwrap_or_default()
    }

    pub fn sentences(&self) -> Vec<Text> {
        self.endings.iter().map(|s| s.text.clone()).collect()
    }

    pub fn best(&self) -> Vec<Text> {
        self.top.iter().map(|s| s.text.clone()).collect()
    }

    pub fn best_scores(&self) -> Vec<f32> {
        self.top.iter().map(|s| s.score).collect()
    }
}

/// `HandwritingDecoder.Arc`.
struct HwArc {
    start: usize,
    end: usize,
    word: i32,
    text: Text,
    ink: f64,
    syllables: Option<Vec<i32>>,
}

/// `HandwritingDecoder.State`: the root has no arc.
struct State {
    score: f64,
    prev: i32,
    word: i32,
    arc: Option<Rc<HwArc>>,
    back: Option<Rc<State>>,
}

impl State {
    fn text(&self) -> &[u16] {
        self.arc.as_ref().map_or(&[], |a| &a.text)
    }
}

type Beam = Rc<Vec<Rc<State>>>;

/// A [HandwritingDecoder]'s searches between decodes, apart from the parts it borrows.
pub struct Memory {
    kept_to: i32,
    searched_beams: Vec<Option<Beam>>,
    beams_of: Vec<Rc<InkReading>>,
    beams_prev2: i32,
    beams_prev: i32,
    known: Vec<Rc<InkReading>>,
    known_from: Vec<Rc<Vec<Rc<HwArc>>>>,
    likeliest: HashMap<i32, i32>,
}

impl Default for Memory {
    /// A new decoder's: nothing searched.
    fn default() -> Self {
        Memory {
            kept_to: -1,
            searched_beams: Vec::new(),
            beams_of: Vec::new(),
            beams_prev2: NO_WORD,
            beams_prev: NO_WORD,
            known: Vec::new(),
            known_from: Vec::new(),
            likeliest: HashMap::new(),
        }
    }
}

/// Whether a text is held back (生僻字屏蔽): the decoder's `held`.
pub type Held<'d> = Box<dyn Fn(&[u16]) -> bool + 'd>;

/// Reads characters written one at a time as a sentence, as pinyin reads syllables (`HandwritingDecoder`): the
/// likeliest run of words by the scorer plus the ink weight times the recognizer's log-probabilities, so a later
/// character can fix an earlier one. Words are found through the syllable tries from each position's first
/// `alternatives` readings. Positions are compared by identity ([`Rc::ptr_eq`]), as the Kotlin one compares
/// objects: the same ones kept, a stroke continues from the beams before it.
pub struct HandwritingDecoder<'d, 'a> {
    dictionary: &'d PinyinDictionary<'a>,
    vocabulary: &'d Vocabulary<'a>,
    index: &'d WordIndex<'d, 'a>,
    scorer: &'d dyn WordScorer,
    readings: &'d CharReadings,
    user: Option<&'d dyn UserWords>,
    coarse: &'d CoarseWords,
    // 生僻字屏蔽 by text, characters with no word id too; unlike user blocks, a fully held position is not kept
    held: Held<'d>,
    ink_weight: f64,
    alternatives: usize,
    beam: usize,
    kept_to: i32,
    searched_beams: Vec<Option<Beam>>,
    beams_of: Vec<Rc<InkReading>>,
    beams_prev2: i32,
    beams_prev: i32,
    known: Vec<Rc<InkReading>>,
    known_from: Vec<Rc<Vec<Rc<HwArc>>>>,
    likeliest: HashMap<i32, i32>,
}

impl<'d, 'a> HandwritingDecoder<'d, 'a> {
    /// With the defaults ([`INK_WEIGHT`], [`ALTERNATIVES`], [`BEAM`]), no held characters and no coarse words
    /// unless [with](Self::with) says otherwise.
    pub fn new(
        dictionary: &'d PinyinDictionary<'a>,
        vocabulary: &'d Vocabulary<'a>,
        index: &'d WordIndex<'d, 'a>,
        scorer: &'d dyn WordScorer,
        readings: &'d CharReadings,
        user: Option<&'d dyn UserWords>,
        coarse: &'d CoarseWords,
        held: Held<'d>,
    ) -> Self {
        HandwritingDecoder {
            dictionary,
            vocabulary,
            index,
            scorer,
            readings,
            user,
            coarse,
            held,
            ink_weight: INK_WEIGHT,
            alternatives: ALTERNATIVES,
            beam: BEAM,
            kept_to: -1,
            searched_beams: Vec::new(),
            beams_of: Vec::new(),
            beams_prev2: NO_WORD,
            beams_prev: NO_WORD,
            known: Vec::new(),
            known_from: Vec::new(),
            likeliest: HashMap::new(),
        }
    }

    /// The constructor's `inkWeight`, `alternatives` and `beam`; None where the Kotlin one's `require` fails.
    pub fn with(mut self, ink_weight: f64, alternatives: usize, beam: usize) -> Option<Self> {
        if !(ink_weight >= 0.0 && alternatives >= 1 && beam >= 1) {
            return None;
        }
        self.ink_weight = ink_weight;
        self.alternatives = alternatives;
        self.beam = beam;
        Some(self)
    }

    /// The decoder with [memory]'s searches: a session keeps them while its parts are borrowed anew for each call.
    pub fn with_memory(mut self, memory: Memory) -> Self {
        self.kept_to = memory.kept_to;
        self.searched_beams = memory.searched_beams;
        self.beams_of = memory.beams_of;
        self.beams_prev2 = memory.beams_prev2;
        self.beams_prev = memory.beams_prev;
        self.known = memory.known;
        self.known_from = memory.known_from;
        self.likeliest = memory.likeliest;
        self
    }

    /// What [with_memory](Self::with_memory) takes back.
    pub fn into_memory(self) -> Memory {
        Memory {
            kept_to: self.kept_to,
            searched_beams: self.searched_beams,
            beams_of: self.beams_of,
            beams_prev2: self.beams_prev2,
            beams_prev: self.beams_prev,
            known: self.known,
            known_from: self.known_from,
            likeliest: self.likeliest,
        }
    }

    /// `keptTo`: where the last decode started anew, -1 before any.
    pub fn kept_to(&self) -> i32 {
        self.kept_to
    }

    /// `sure`: whether [word] has its only possible reading; 行 alone is a guess.
    pub fn sure(&self, word: &Entry) -> bool {
        code_point_count(&word.text) > 1
            || first_code_point(&word.text).and_then(|cp| self.readings.get(&(cp as u32))).is_some_and(|r| r.len() == 1)
    }

    /// `alone(c)`: [c] as a word of its own, at the reading [alone_reading](Self::alone_reading) gives.
    pub fn alone(&mut self, c: &[u16]) -> Option<Entry> {
        let word = self.index.find(c);
        self.alone_reading(c, word).map(|syllables| Entry { text: c.to_vec(), syllables })
    }

    /// `forgetSearch`: drops the cached search, which would still find a character the user has since blocked.
    pub fn forget_search(&mut self) {
        self.known.clear();
        self.known_from.clear();
        self.searched_beams.clear();
        self.beams_of.clear();
    }

    /// `reads`: whether any of [position]'s readings is not held.
    pub fn reads(&self, position: &InkReading) -> bool {
        position.texts.iter().any(|t| !(self.held)(t))
    }

    /// `decode`: the positions read as a sentence after [prev2] and [prev].
    pub fn decode(&mut self, positions: &[Rc<InkReading>], prev2: i32, prev: i32) -> Decoding {
        let read: Vec<Rc<InkReading>> = positions.iter().filter(|p| self.reads(p)).cloned().collect();
        let n = read.len();
        if n == 0 {
            return Decoding::of(Vec::new());
        }
        let mut beams: Vec<Option<Beam>> = vec![None; n + 1];
        let from = self.keep(&read, prev2, prev, &mut beams);
        self.kept_to = from as i32;
        let ending = self.arcs(&read);
        for end in from + 1..=n {
            let mut next = Vec::new();
            for arc in &ending[end] {
                let Some(states) = &beams[arc.start] else { continue };
                for s in states.iter() {
                    let score = s.score + arc.ink + self.lm(s.prev, s.word, arc.word);
                    next.push(Rc::new(State {
                        score,
                        prev: s.word,
                        word: arc.word,
                        arc: Some(Rc::clone(arc)),
                        back: Some(Rc::clone(s)),
                    }));
                }
            }
            next.sort_by(|a, b| java_double_cmp(b.score, a.score));
            beams[end] = Some(Rc::new(if end == n { next } else { self.distinct(&next) }));
        }
        let all = self.alone_lower(beams[n].clone().unwrap_or_default());
        self.searched_beams = beams;
        self.beams_of = read;
        self.beams_prev2 = prev2;
        self.beams_prev = prev;
        let mut ends: HashSet<Text> = HashSet::new();
        let endings: Vec<Sentence> =
            all.iter().filter(|s| ends.insert(last_character(s.text()).to_vec())).map(|s| sentence_of(s)).collect();
        let mut best: LinkedMap<Text, Rc<State>> = LinkedMap::new();
        for s in all.iter() {
            if best.len() == BEST {
                break;
            }
            let t = text_of(s);
            if !best.contains_key(&t) {
                best.insert(t, Rc::clone(s));
            }
        }
        Decoding { endings, top: best.iter().map(|(_, s)| sentence_of(s)).collect() }
    }

    // reuses [beams] where the positions before are the same objects after the same words, as pinyin's decoder keeps
    // its prefix: learning meanwhile counts from the next sentence
    fn keep(&self, positions: &[Rc<InkReading>], prev2: i32, prev: i32, beams: &mut [Option<Beam>]) -> usize {
        let k = if prev2 == self.beams_prev2 && prev == self.beams_prev { self.standing(positions) } else { -1 };
        if k < 0 {
            let root = State { score: 0.0, prev: prev2, word: prev, arc: None, back: None };
            beams[0] = Some(Rc::new(vec![Rc::new(root)]));
            return 0;
        }
        let k = k as usize;
        let last = self.beams_of.len();
        for (e, beam) in beams.iter_mut().enumerate().take(k + 1) {
            *beam = self.searched_beams[e]
                .as_ref()
                .map(|it| if e == last && e < positions.len() { Rc::new(self.distinct(it)) } else { Rc::clone(it) });
        }
        k
    }

    fn standing(&self, positions: &[Rc<InkReading>]) -> i32 {
        let last = self.beams_of.len();
        if self.searched_beams.len() != last + 1 {
            return -1;
        }
        let mut k = 0;
        while k < positions.len().min(last) && Rc::ptr_eq(&positions[k], &self.beams_of[k]) {
            k += 1;
        }
        if k == positions.len() && k < last { k as i32 - 1 } else { k as i32 }
    }

    // [all] with the texts coarse only alone (鸡吧, not 只鸡吧) as much lower as a listed word is; a list of its own, as
    // the beam goes on into longer texts
    fn alone_lower(&self, all: Beam) -> Beam {
        if !self.coarse.any_alone() {
            return all;
        }
        // the whole text, not a path's last word (吧 of 好吧)
        let typed = |text: &[u16]| {
            let word = self.index.find(text);
            self.user.is_some_and(|u| word >= 0 && u.count(word) > 0.0 || u.typed_text(text))
        };
        let mut lowered = false;
        let mut states: Vec<Rc<State>> = Vec::with_capacity(all.len());
        for s in all.iter() {
            let text = text_of(s);
            if !self.coarse.is_alone(&text) || typed(&text) {
                states.push(Rc::clone(s));
                continue;
            }
            lowered = true;
            states.push(Rc::new(State {
                score: s.score + CoarseWords::PENALTY as f64,
                prev: s.prev,
                word: s.word,
                arc: s.arc.clone(),
                back: s.back.clone(),
            }));
        }
        if !lowered {
            return all;
        }
        states.sort_by(|a, b| java_double_cmp(b.score, a.score));
        Rc::new(states)
    }

    // one per last word pair: both continue alike, so the worse could never come first again
    fn distinct(&self, states: &[Rc<State>]) -> Vec<Rc<State>> {
        let mut pairs: HashSet<i64> = HashSet::new();
        let mut unknown: HashSet<(i32, Text)> = HashSet::new();
        let mut kept = Vec::with_capacity(self.beam);
        for s in states {
            if kept.len() == self.beam {
                break;
            }
            let first = if s.word == NO_WORD {
                unknown.insert((s.prev, s.text().to_vec()))
            } else {
                pairs.insert(((s.prev as i64) << 32) | s.word as i64)
            };
            if first {
                kept.push(Rc::clone(s));
            }
        }
        kept
    }

    fn lm(&self, prev2: i32, prev: i32, word: i32) -> f64 {
        let score = self.scorer.score(prev2, prev, word) as f64;
        if word != NO_WORD && self.coarse.unasked(word, self.user, self.vocabulary.size()) {
            score + CoarseWords::PENALTY as f64
        } else {
            score
        }
    }

    fn arcs(&mut self, positions: &[Rc<InkReading>]) -> Vec<Vec<Rc<HwArc>>> {
        let mut ending: Vec<Vec<Rc<HwArc>>> = vec![Vec::new(); positions.len() + 1];
        let mut from = Vec::with_capacity(positions.len());
        for start in 0..positions.len() {
            let arcs = if self.same(positions, start) {
                Rc::clone(&self.known_from[start])
            } else {
                self.arcs_from(positions, start)
            };
            for arc in arcs.iter() {
                ending[arc.end].push(Rc::clone(arc));
            }
            from.push(arcs);
        }
        self.known = positions.to_vec();
        self.known_from = from;
        ending
    }

    fn same(&self, positions: &[Rc<InkReading>], start: usize) -> bool {
        if start >= self.known.len() {
            return false;
        }
        let end = positions.len().min(start + MAX_WORD);
        if self.known.len().min(start + MAX_WORD) != end {
            return false;
        }
        (start..end).all(|i| Rc::ptr_eq(&positions[i], &self.known[i]))
    }

    fn arcs_from(&mut self, positions: &[Rc<InkReading>], start: usize) -> Rc<Vec<Rc<HwArc>>> {
        let p = &positions[start];
        let ids: Vec<i32> = p.texts.iter().map(|t| self.index.find(t)).collect();
        // a user-blocked character is left out as a word is, except where every reading is blocked: then the ink's best
        let shown: Vec<usize> = (0..p.texts.len()).filter(|&i| !(self.held)(&p.texts[i])).collect();
        let mut open: Vec<usize> = shown.iter().copied().filter(|&i| !self.blocked(&p.texts[i], ids[i])).collect();
        if open.is_empty() {
            open = shown.iter().copied().take(1).collect();
        }
        let mut arcs = Vec::new();
        for i in open {
            let syllables = self.alone_reading(&p.texts[i], ids[i]);
            arcs.push(Rc::new(HwArc {
                start,
                end: start + 1,
                word: ids[i],
                text: p.texts[i].clone(),
                ink: self.ink_weight * p.scores[i],
                syllables,
            }));
        }
        // a blocked character is in no word either (人 blocked, 天人 would show it again)
        let shut: Vec<Vec<bool>> = (0..(positions.len() - start).min(MAX_WORD))
            .map(|k| {
                let texts = &positions[start + k].texts;
                let held_at: Vec<bool> = texts.iter().map(|t| (self.held)(t)).collect();
                let blocked_at: Vec<bool> = (0..texts.len())
                    .map(|i| {
                        let id = if k == 0 { ids[i] } else { self.index.find(&texts[i]) };
                        held_at[i] || self.blocked(&texts[i], id)
                    })
                    .collect();
                if blocked_at.iter().all(|&b| b) {
                    let best = held_at.iter().position(|&h| !h).map_or(-1, |b| b as i64);
                    (0..texts.len()).map(|i| i as i64 != best).collect()
                } else {
                    blocked_at
                }
            })
            .collect();
        let user = self.user;
        let mut search = Search {
            decoder: self,
            positions,
            start,
            shut,
            arcs,
            found_texts: HashMap::new(),
            path: [0; MAX_WORD],
            text: Vec::new(),
        };
        let user_root = user.map_or(-1, |u| u.root());
        let merged_root = user.and_then(|u| u.merged_words()).map_or(-1, |m| m.root());
        search.extend(start, PinyinDictionary::ROOT, user_root, merged_root, 0.0);
        Rc::new(search.arcs)
    }

    // the index has the model's words alone: a rarer character of the dictionary is blocked by its text
    fn blocked(&self, text: &[u16], word: i32) -> bool {
        self.user.is_some_and(|u| if word == NO_WORD { u.blocks_text(text) } else { u.blocked_anyhow(word) })
    }

    // as the user typed it while they still have it, else the dictionary's likeliest (行 xing, as Predictor.reading)
    fn alone_reading(&mut self, c: &[u16], word: i32) -> Option<Vec<i32>> {
        if word != NO_WORD
            && let Some(r) = self.user.and_then(|u| u.reading(word)).filter(|r| r.len() == 1)
        {
            return Some(r);
        }
        let cp = first_code_point(c)?;
        let syllables = self.readings.get(&(cp as u32)).filter(|s| !s.is_empty())?;
        if let Some(&s) = self.likeliest.get(&cp) {
            return Some(vec![s]);
        }
        let s = self.likeliest_of(c, syllables);
        self.likeliest.insert(cp, s);
        Some(vec![s])
    }

    fn likeliest_of(&self, c: &[u16], syllables: &[i32]) -> i32 {
        let d = self.dictionary;
        let mut best = syllables[0];
        let mut weight = f32::NEG_INFINITY;
        for &s in syllables {
            let node = d.child(PinyinDictionary::ROOT, s);
            if node < 0 {
                continue;
            }
            for k in 0..d.word_count(node) {
                if d.weight(node, k) > weight && self.spells(d.word(node, k), c) {
                    weight = d.weight(node, k);
                    best = s;
                }
            }
        }
        best
    }

    fn spells(&self, word: i32, text: &[u16]) -> bool {
        let v = self.vocabulary;
        v.length(word as usize) == text.len() && text.iter().enumerate().all(|(i, &c)| v.char_at(word as usize, i) == c)
    }

    // of two readings the user has of one text, the more typed wins, not the first found
    fn theirs(&self, word: i32) -> f32 {
        USER_READING + self.user.map_or(0.0, |u| u.count(word))
    }
}

/// One start's search (`arcsFrom`'s fields): the words through the syllable tries from [start].
struct Search<'s, 'd, 'a> {
    decoder: &'s HandwritingDecoder<'d, 'a>,
    positions: &'s [Rc<InkReading>],
    start: usize,
    shut: Vec<Vec<bool>>,
    arcs: Vec<Rc<HwArc>>,
    // a text's place in [arcs] and the weight it was found at: a reading the user still has outweighs the dictionary's
    found_texts: HashMap<Text, (usize, f32)>,
    path: [i32; MAX_WORD],
    text: Text,
}

impl Search<'_, '_, '_> {
    fn extend(&mut self, at: usize, node: i32, user_node: i32, merged_node: i32, ink: f64) {
        let d = self.decoder;
        let user = d.user;
        let merged = user.and_then(|u| u.merged_words());
        if at == self.positions.len() || at - self.start == MAX_WORD {
            return;
        }
        let p = Rc::clone(&self.positions[at]);
        for i in 0..d.alternatives.min(p.texts.len()) {
            let c = &p.texts[i];
            if self.shut[at - self.start][i] {
                continue;
            }
            let Some(syllables) = first_code_point(c).and_then(|cp| d.readings.get(&(cp as u32))) else { continue };
            let scored = ink + d.ink_weight * p.scores[i];
            self.text.extend_from_slice(c);
            for &s in syllables {
                let child = if node < 0 { -1 } else { d.dictionary.child(node, s) };
                let user_child = match user {
                    Some(u) if user_node >= 0 => u.child(user_node, s),
                    _ => -1,
                };
                let merged_child = match merged {
                    Some(m) if merged_node >= 0 => m.child(merged_node, s),
                    _ => -1,
                };
                if child < 0 && user_child < 0 && merged_child < 0 {
                    continue;
                }
                self.path[at - self.start] = s;
                if at > self.start {
                    self.word(at + 1, child, user_child, merged_child, scored);
                }
                if self.goes_on(child, user_child, merged_child) {
                    self.extend(at + 1, child, user_child, merged_child, scored);
                }
            }
            self.text.truncate(self.text.len() - c.len());
        }
    }

    fn goes_on(&self, node: i32, user_node: i32, merged_node: i32) -> bool {
        let d = self.decoder;
        (node >= 0 && d.dictionary.child_count(node) > 0)
            || (user_node >= 0 && d.user.is_some_and(|u| u.child_count(user_node) > 0))
            || (merged_node >= 0
                && d.user.and_then(|u| u.merged_words()).is_some_and(|m| m.child_count(merged_node) > 0))
    }

    // the text as a word ending at [end], once: at the user's reading while their choice, else the dictionary's
    // likeliest
    fn word(&mut self, end: usize, node: i32, user_node: i32, merged_node: i32, ink: f64) {
        let d = self.decoder;
        let t = self.text.clone();
        let found = self.found_texts.get(&t).copied();
        let read = || self.path[..end - self.start].to_vec();
        if node >= 0 {
            let id = d.index.find(&t);
            // only a word at the node itself, not one sharing text with a child's: 银行 via 银杏's yin xing would be
            // learned so
            let k =
                if id == NO_WORD || d.user.is_some_and(|u| u.blocked_anyhow(id)) { -1 } else { word_at(d, node, id) };
            if k >= 0 {
                let read = read();
                let weight = if d.user.and_then(|u| u.reading(id)).is_some_and(|r| r == read) {
                    d.theirs(id)
                } else {
                    d.dictionary.weight(node, k)
                };
                if found.is_none_or(|f| weight > f.1) {
                    self.found(t.clone(), self.arc(end, id, &t, ink, read), weight, found.map(|f| f.0));
                }
                return;
            }
        }
        let Some(user) = d.user else { return };
        if user_node >= 0 && self.user_word(end, &t, user, user_node, ink) {
            return;
        }
        let Some(merged) = user.merged_words() else { return };
        if merged_node < 0 {
            return;
        }
        for k in 0..merged.word_count(merged_node) {
            let id = merged.word(merged_node, k);
            if user.text(id) == t && !user.blocked_anyhow(id) {
                let weight = if user.reading(id).is_some() { d.theirs(id) } else { f32::NEG_INFINITY };
                let now = self.found_texts.get(&t).copied();
                if now.is_none_or(|f| weight > f.1) {
                    let arc = self.arc(end, id, &t, ink, self.path[..end - self.start].to_vec());
                    self.found(t.clone(), arc, weight, now.map(|f| f.0));
                }
                return;
            }
        }
    }

    fn user_word(&mut self, end: usize, t: &Text, user: &dyn UserWords, user_node: i32, ink: f64) -> bool {
        let found = self.found_texts.get(t).copied();
        for k in 0..user.word_count(user_node) {
            let id = user.word(user_node, k);
            // a word only imported is in no sentence till the user's, as the pinyin decoder holds it to the input's
            // start
            if user.text(id) == *t && !user.blocked_anyhow(id) && !user.start_only(id) {
                // a reading the dictionary lacks replaces the dictionary's while the user's choice; else only where
                // nothing else reads it
                let weight = if user.reading(id).is_some() { self.decoder.theirs(id) } else { f32::NEG_INFINITY };
                if found.is_none_or(|f| weight > f.1) {
                    let arc = self.arc(end, id, t, ink, self.path[..end - self.start].to_vec());
                    self.found(t.clone(), arc, weight, found.map(|f| f.0));
                }
                return true;
            }
        }
        false
    }

    fn arc(&self, end: usize, word: i32, t: &[u16], ink: f64, read: Vec<i32>) -> HwArc {
        HwArc { start: self.start, end, word, text: t.to_vec(), ink, syllables: Some(read) }
    }

    fn found(&mut self, t: Text, arc: HwArc, weight: f32, at: Option<usize>) {
        let i = at.unwrap_or(self.arcs.len());
        match at {
            None => self.arcs.push(Rc::new(arc)),
            Some(at) => self.arcs[at] = Rc::new(arc),
        }
        self.found_texts.insert(t, (i, weight));
    }
}

fn word_at(d: &HandwritingDecoder, node: i32, id: i32) -> i32 {
    (0..d.dictionary.word_count(node)).find(|&k| d.dictionary.word(node, k) == id).unwrap_or(-1)
}

fn sentence_of(state: &State) -> Sentence {
    Sentence { text: text_of(state), words: words_of(state), score: state.score as f32 }
}

fn text_of(state: &State) -> Text {
    let mut parts: Vec<&[u16]> = Vec::new();
    let mut s = Some(state);
    while let Some(st) = s {
        let Some(back) = &st.back else { break };
        parts.push(st.text());
        s = Some(back);
    }
    parts.iter().rev().flat_map(|p| p.iter().copied()).collect()
}

fn words_of(state: &State) -> Option<Vec<Entry>> {
    let mut words = Vec::new();
    let mut s = Some(state);
    while let Some(st) = s {
        let Some(back) = &st.back else { break };
        let syllables = st.arc.as_ref().and_then(|a| a.syllables.clone())?;
        words.push(Entry { text: st.text().to_vec(), syllables });
        s = Some(back);
    }
    words.reverse();
    Some(words)
}
