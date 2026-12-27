// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 整句连打 in a [TableSession]: what is typed past one code is a sentence, its codes shown apart, each changed alone.

use super::dictionary::TableDictionary;
use super::grouped::{Grouping, Layer, Lexicon, Search, Taps, against, exact};
use super::merged::{Found, Item, MergedOrder};
use super::options::SHORT;
use super::ranking::{Ranking, Source};
use super::rules;
use super::saved::is_saved;
use super::sentence::{Before, Cell, Graph, Of, Reading, Run, Way, Word};
use super::session::{Fixed, TableSession};
use crate::data::NO_WORD;
use crate::lattice::{CoarseWords, previous};
use crate::learn::habits::Firsts;
use crate::learn::keyed_rows::{self, Pick};
use crate::learn::state::MAX_FORMED;
use crate::learn::{Code, Commit, Row};
use crate::pinyin::syllables;
use crate::session::Snapshot;
use crate::session::preedit_places::{PlacesBuilder, PreeditPlaces};
use crate::text::{Text, code_point_count, lossy, u16s};
use crate::user::UserScorer;
use crate::user::scorer::DEFAULT_WEIGHT;
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

/// 分词, as the pinyin keyboards send it.
pub(super) const CUT: u16 = b'\'' as u16;
/// The keys a sentence takes at most.
pub(super) const LONGEST: usize = 64;
/// A code few would type: it lists another word first, and this one has a longer code (log10).
const NOT_FIRST: f32 = -2.0;
/// What a sentence loses for each of its words typed the other way than most.
const MIXED: f32 = 1.0;
/// What a character is worth as the model chooses: codes of as many keys read as more or fewer characters, which pinyin's
/// syllables never do, and a sum of log probabilities leans to the fewer.
const PICKED_CHAR: f32 = 0.5;
/// A word typed in pinyin where codes are typed too (log10): the table lists a code's own words first.
const SPELT: f32 = -0.5;
/// A character the word model lacks: its `<unk>` is likelier than most words.
const UNKNOWN: f32 = -10.0;
/// A run's words read: a code's are 49 at most, those of keys of several letters thousands.
const WORDS: usize = 64;
/// The sentences listed, and after them those whose last code is still being typed.
const SENTENCES: usize = 3;
const UNFINISHED: usize = 2;
/// The sentences the model chooses among.
const READ_BY_MODEL: usize = 5;
/// The words a last code may go on to are looked at up to this many: past it the keys say too little.
const LOOKED: usize = 1024;
/// Of a syllable not typed whole, the first this many of each it may be.
const OF_SYLLABLE: usize = 4;

/// The word chosen for the keys [from] to [to].
#[derive(Clone, Debug)]
struct Piece {
    from: usize,
    to: usize,
    word: Word,
    /// A code with a wildcard, taken as its first as the next key came.
    guessed: bool,
    /// An emoji or a phrase of the user's: put in as it reads, nothing learned of it.
    aside: bool,
}

/// One part listed alone: the whole input, of which the session has only that part till it is left.
struct Held {
    from: usize,
    to: usize,
    input: Text,
    taps: Taps,
    fixed: Vec<Fixed>,
    cursor: usize,
    /// The sentence before the part, which its words are ranked after.
    lead: Text,
    lead_word: Text,
}

/// What a candidate of the sentence's list puts in: its words, of the keys up to [to], and what is left to type of
/// the last one's code.
struct Listed {
    text: Text,
    to: usize,
    words: Vec<(usize, usize, Word)>,
    left: Text,
}

/// What a [TableSession] keeps of a sentence being typed.
#[derive(Default)]
pub(super) struct Sentence {
    /// What is typed is read as one.
    pub on: bool,
    // the keys 分词 stands before, ascending
    cuts: Vec<usize>,
    pieces: Vec<Piece>,
    held: Option<Held>,
    graph: Graph,
    // one for each place a run may start, of keys of several letters
    searches: Vec<Search>,
    listed: Vec<Listed>,
    // the first sentence's words
    row: Vec<(usize, usize, Word)>,
}

impl Sentence {
    pub fn clear(&mut self) {
        *self = Sentence::default();
    }

    /// The words outside the table, or those shown, may have changed.
    pub fn forget_words(&mut self) {
        self.graph.clear();
        self.searches.clear();
    }

    pub fn held(&self) -> bool {
        self.held.is_some()
    }

    /// The sentence before the part listed, and its last word.
    pub fn lead(&self) -> Option<(&Text, &Text)> {
        self.held.as_ref().map(|h| (&h.lead, &h.lead_word))
    }

    // the key after the words chosen from the first on; the first where all of [keys] have theirs, as those are listed
    fn begun(&self, keys: usize) -> usize {
        let end = self.pieces.iter().fold(0, |end, p| if p.from == end { p.to } else { end });
        if end == keys { 0 } else { end }
    }

    fn cells(&self, input: &[u16], taps: &Taps) -> Vec<Cell> {
        let cell = |(at, (&key, tap)): (usize, (&u16, &Vec<f32>))| {
            let chosen = self.pieces.iter().find(|p| (p.from..p.to).contains(&at));
            let chosen = chosen.map(|p| (p.from, p.to, p.word.clone()));
            Cell { key, tap: tap.clone(), cut: self.cuts.contains(&at), chosen }
        };
        input.iter().zip(taps).enumerate().map(cell).collect()
    }

    // [word] for the keys [from] to [to], in place of what was chosen of any of them
    fn choose(&mut self, from: usize, to: usize, word: Word, aside: bool) {
        let guessed = self.pieces.iter().any(|p| p.guessed && (p.from, p.to) == (from, to));
        self.pieces.retain(|p| p.to <= from || to <= p.from);
        let place = self.pieces.partition_point(|p| p.from < from);
        self.pieces.insert(place, Piece { from, to, word, guessed, aside });
    }

    // a key put in at, or ([on] false) taken from, place [at]
    fn moved(&mut self, at: usize, on: bool) {
        let to = |place: usize| if on { place + 1 } else { place - 1 };
        self.cuts.iter_mut().filter(|c| **c > at).for_each(|c| *c = to(*c));
        self.cuts.dedup();
        self.cuts.retain(|&c| c > 0);
        for p in self.pieces.iter_mut().filter(|p| p.from > at || on && p.from == at) {
            (p.from, p.to) = (to(p.from), to(p.to));
        }
    }
}

impl<'d> TableSession<'d> {
    /// Whether what is typed is a sentence: past one code, parted, or no code at all.
    fn reads_sentence(&self) -> bool {
        // pinyin goes on past the longest code
        let long = self.input.len() > self.table.max_length && self.table.pinyin_marker.is_none();
        self.options.sentence
            && !self.input.is_empty()
            && (long
                || !self.sentence.cuts.is_empty()
                || !self.sentence.pieces.is_empty()
                || !self.guess_waits(None) && !self.leads_anywhere(&self.input))
    }

    /// Whether what is typed, [next] going in at the cursor, is one code with a wildcard: 五笔拼音's `z` is a letter
    /// where some pinyin starts with it.
    fn guess_waits(&self, next: Option<u16>) -> bool {
        if self.sentence.on || !self.wild() {
            return false;
        }
        let mut keys = self.input.clone();
        next.into_iter().for_each(|c| keys.insert(self.cursor, c));
        let letter = |at: usize| (at + 1..=keys.len()).any(|to| self.spells(&keys[at..to], to == keys.len()));
        self.table.pinyin_marker.is_none()
            || (0..keys.len()).any(|at| Some(keys[at]) == self.options.matching_key && !letter(at))
    }

    // whether [keys] spell some pinyin entry, or ([starts]) start one
    fn spells(&self, keys: &[u16], starts: bool) -> bool {
        let table = &self.table;
        if self.options.grouping.is_none() {
            return !(if starts { table.spelt_from(keys) } else { table.spelt(keys) }).is_empty();
        }
        self.read(keys, |l| l.spelt.iter().any(|l| starts || !exact(table, l, keys.len() + 1).is_empty()))
    }

    /// The candidates of what is typed, a sentence's or a part's.
    pub(super) fn ranking_now(&mut self) -> Ranking<'d> {
        if self.sentence.held() {
            return self.rank(&self.input.clone());
        }
        self.sentence.on = self.reads_sentence();
        // one pinyin word of many keys: read as it is typed, not all of it at the key that makes it a sentence
        if self.options.sentence && !self.sentence.on && self.input.len() > self.table.max_length {
            let mut graph = std::mem::take(&mut self.sentence.graph);
            self.read_into(&mut graph, self.sentence.cells(&self.input, &self.taps));
            self.sentence.graph = graph;
        }
        if self.sentence.on { self.rank_sentence() } else { self.rank(&self.input.clone()) }
    }

    /// A sentence is typed, and no part of it listed.
    pub(super) fn whole_shown(&self) -> bool {
        self.sentence.on && !self.sentence.held()
    }

    /// The text before, with the sentence before a part listed.
    pub(super) fn ranked_before(&self) -> Text {
        self.after_lead(self.predictions.ranked_after())
    }

    /// What the sentence model reads on from.
    pub(super) fn read_before(&self) -> Text {
        self.after_lead(self.predictions.context(self.learning))
    }

    fn after_lead(&self, mut before: Text) -> Text {
        if let Some((lead, _)) = self.sentence.lead() {
            before.extend_from_slice(lead);
        }
        before
    }

    fn word_of(&self, of: Of, text: &[u16], typed: usize, mut extra: f32) -> Word {
        let l = self.language.as_ref().expect("a language");
        let id = l.words.id(text);
        let parts: Box<[i32]> = if id == NO_WORD {
            l.words.boundaries(text).windows(2).map(|w| l.words.id(&text[w[0]..w[1]])).collect()
        } else {
            Box::new([])
        };
        let unknown = parts.iter().filter(|&&p| p == NO_WORD).count() as f32;
        extra += unknown * (UNKNOWN - l.words.model().score1(NO_WORD));
        if self.is_spelt(&of) {
            return Word { of, id, parts, extra: extra + SPELT, way: Way::Only };
        }
        let way = self.way_of(&of, typed);
        Word { of, id, parts, extra, way }
    }

    fn is_spelt(&self, of: &Of) -> bool {
        matches!(of, Of::Entry(i) if self.table.is_pinyin(*i as usize))
    }

    fn way_of(&self, of: &Of, typed: usize) -> Way {
        let Of::Entry(i) = of else { return Way::Only };
        let (table, i) = (&self.table, *i as usize);
        let (text, code) = (table.text(i), table.code(i));
        if table.code_of(&text).is_some_and(|c| c.len() > typed) {
            return Way::Short;
        }
        let first = |n: usize| Some(table.table().exact_range(&code[..n])).filter(|r| !r.is_empty()).map(|r| r.start);
        let shorter = (1..typed.min(code.len())).any(|n| first(n).is_some_and(|f| table.text(f) == text));
        if shorter { Way::Whole } else { Way::Only }
    }

    // the codes [keys] of several letters may be
    fn live(&mut self, grouping: &Grouping, keys: &[u16]) -> Layer {
        let saved = self.saved.by_code();
        let from = Lexicon {
            grouping,
            table: &self.table,
            // none in a sentence
            wildcard: None,
            saved: &saved,
            shared: &*self.shared,
        };
        let searches = &mut self.sentence.searches;
        let at = if keys.len() > 1 { searches.iter().position(|s| s.leads_to(keys)) } else { None };
        let mut search = at.map_or_else(Search::default, |at| searches.remove(at));
        let live = search.of(keys, &from).clone();
        searches.push(search);
        if searches.len() > self.table.longest() {
            searches.remove(0);
        }
        live
    }

    // the words [run]'s keys may be, the likeliest [WORDS]
    fn words_of(&mut self, run: &[Cell]) -> Vec<Word> {
        let keys: Text = run.iter().map(|c| c.key).collect();
        let taps: Taps = run.iter().map(|c| c.tap.clone()).collect();
        let saved = self.saved.by_code();
        let mut codes: Vec<Text> = Vec::new();
        let mut entries: Vec<Range<usize>> = Vec::new();
        let mut spelt: Vec<Range<usize>> = Vec::new();
        if let Some(grouping) = self.options.grouping.clone() {
            let live = self.live(&grouping, &keys);
            spelt.extend(live.spelt.iter().map(|l| exact(&self.table, l, keys.len() + 1)));
            for live in live.coded {
                entries.push(exact(&self.table, &live, keys.len()));
                codes.push(live.code);
            }
        } else {
            entries.push(self.table.table().exact_range(&keys));
            spelt.push(self.table.spelt(&keys));
            codes.push(keys.clone());
        }
        let here = self.keyed(&self.filed(&keys));
        let blocked = self.language.as_ref().map(|l| (l.blocked_under)(&here)).unwrap_or_default();
        let shown = |t: &[u16]| !self.hidden(&blocked, t) && !self.shared.blocked(t);
        // what is out of the table is under its longest code alone
        let kept = codes.iter().flat_map(|c| saved.get(c).into_iter().flatten().map(|t| (c.clone(), t.clone())));
        let others = self.shared.under(&codes).into_iter().filter(|(c, t)| !is_saved(&saved, c, t));
        let mut words: Vec<(Of, Text, bool)> = kept
            .chain(others)
            .filter(|(_, t)| shown(t))
            .map(|(c, t)| (Of::Outside(Rc::new((c, t.clone()))), t, true))
            .collect();
        let of_code = |i: &usize| (*i, self.table.text(*i));
        for entries in entries {
            let texts = entries.map(|i| of_code(&i)).filter(|(_, t)| shown(t));
            words.extend(texts.enumerate().map(|(at, (i, t))| (Of::Entry(i as u32), t, at == 0)));
        }
        // the likeliest of a spelling first, as the table has them; none is typed shorter than it is
        for spelt in spelt {
            let texts = spelt.map(|i| of_code(&i)).filter(|(_, t)| shown(t)).take(WORDS);
            words.extend(texts.map(|(i, t)| (Of::Entry(i as u32), t, true)));
        }
        let l = self.language.as_ref().expect("a language");
        if words.len() > WORDS {
            let texts: Vec<Text> = words.iter().map(|w| w.1.clone()).collect();
            let mut scored: Vec<_> = l.log_probs_alone(&texts).into_iter().zip(words).enumerate().collect();
            if keys.len() < self.table.max_length {
                scored.iter_mut().filter(|(_, (_, w))| !w.2).for_each(|(_, (s, _))| *s += NOT_FIRST);
            }
            scored.iter_mut().filter(|(_, (_, w))| self.is_spelt(&w.0)).for_each(|(_, (s, _))| *s += SPELT);
            scored.sort_by(|(_, a), (_, b)| b.0.total_cmp(&a.0));
            scored.truncate(WORDS);
            // on a key a letter one or two keys' are listed in the table's order
            if self.options.grouping.is_none() {
                scored.sort_by_key(|(at, _)| *at);
            }
            words = scored.into_iter().map(|(_, (_, w))| w).collect();
        }
        let tapped = taps.iter().any(|t| !t.is_empty());
        let word = |(of, text, first): (Of, Text, bool)| {
            let mut extra = 0.0;
            if !first && self.table.code_of(&text).is_some_and(|c| c.len() > keys.len()) {
                extra += NOT_FIRST;
            }
            if l.coarse.as_ref().is_some_and(|c| c.has_text(&text)) && !self.typed_before(&text) {
                extra += CoarseWords::PENALTY;
            }
            let word = self.word_of(of, &text, keys.len(), extra);
            let place = self.options.grouping.as_ref().filter(|_| tapped);
            let off = place.map_or(0.0, |g| against(&g.letters, &keys, &taps, &word.code(&self.table)));
            Word { extra: word.extra - off, ..word }
        };
        words.into_iter().map(word).collect()
    }

    // [words_of](Self::words_of) [cells], and what of them the user put first: as their code alone would list it
    fn run_of(&mut self, cells: &[Cell], firsts: &Firsts) -> Run {
        let keys: Text = cells.iter().map(|c| c.key).collect();
        // most long runs are no pinyin, and no code is so long
        if keys.len() > self.table.max_length {
            // by the searches kept for runs: the session's own is the whole input's
            let spelt = match self.options.grouping.clone() {
                Some(g) => {
                    let live = self.live(&g, &keys);
                    live.spelt.iter().any(|l| !exact(&self.table, l, keys.len() + 1).is_empty())
                }
                None => self.spells(&keys, false),
            };
            if !spelt {
                return Run::default();
            }
        }
        let mut words = self.words_of(cells);
        let filed = self.filed(&keys);
        let pinned = self.habits().pinned(&self.keyed(&filed)).map(|w| w.text);
        let demoted = self.demoted_here(&filed);
        if !demoted.is_empty() {
            let kept = |w: &Word| {
                let text = w.text(&self.table);
                pinned.as_ref() == Some(&text) || !demoted.contains(&self.simplify(&text))
            };
            // last there, and read where nothing else is
            if words.iter().any(kept) {
                words.retain(kept);
            }
        }
        let none = Vec::new();
        let firsts = firsts.get(&filed).unwrap_or(&none);
        let mut run = Run { words, ..Run::default() };
        if let Some(pinned) = pinned {
            run.always = self.place_of(&pinned, &keys, &filed, &mut run.words);
            if run.always.is_some() {
                return run;
            }
        }
        // a word of a shorter code would part the longer codes its keys are in
        let least = if self.options.grouping.is_some() { 3 } else { 2 };
        for f in firsts.iter().filter(|_| cells.len() >= least) {
            let Some(at) = self.place_of(&f.text, &keys, &filed, &mut run.words) else { continue };
            match &f.prev {
                Some(prev) => run.after.push((prev.clone(), at, f.sure)),
                None if f.sure => run.always = Some(at),
                None => {}
            }
        }
        run
    }

    // where [text] is among [words] of [keys], put there where the keys only start its code or [WORDS] left it out
    fn place_of(&self, text: &[u16], keys: &[u16], filed: &[u16], words: &mut Vec<Word>) -> Option<usize> {
        if let Some(at) = words.iter().position(|w| w.text(&self.table) == text) {
            return Some(at);
        }
        let blocked = (self.language.as_ref()?.blocked_under)(&self.keyed(filed));
        if self.hidden(&blocked, text) || self.shared.blocked(text) {
            return None;
        }
        if let Some(i) = self.spelt_entry(keys, text) {
            words.push(self.word_of(Of::Entry(i as u32), text, keys.len(), 0.0));
            return Some(words.len() - 1);
        }
        let code = self.table.code_of(text).filter(|c| c.len() >= keys.len())?;
        if self.filed(&code[..keys.len()]) != filed {
            return None;
        }
        let entry = self.table.table().exact_range(&code).find(|&i| self.table.text(i) == text);
        let of = match entry {
            Some(i) => Of::Entry(i as u32),
            // no word of the table's nor, now, of the user's
            None if !self.shared.under(std::slice::from_ref(&code)).iter().any(|w| w.1 == text) => return None,
            None => Of::Outside(Rc::new((code, text.to_vec()))),
        };
        words.push(self.word_of(of, text, keys.len(), 0.0));
        Some(words.len() - 1)
    }

    // the pinyin entry of [text] that [keys] spell
    fn spelt_entry(&self, keys: &[u16], text: &[u16]) -> Option<usize> {
        let table = &self.table;
        table.pinyin_marker?;
        let of = |mut range: Range<usize>| range.find(|&i| table.table().text_is(i, text));
        if self.options.grouping.is_none() {
            return of(table.spelt(keys));
        }
        self.read(keys, |l| l.spelt.iter().find_map(|l| of(exact(table, l, keys.len() + 1))))
    }

    fn typed_before(&self, text: &[u16]) -> bool {
        self.language.as_ref().is_some_and(|l| l.user.with(|u| u.is_some_and(|u| u.typed_text(text))))
    }

    // each of [words] after the two words [after], the user's counted
    fn scores(&self, words: &[&Word], after: (i32, i32)) -> Vec<f32> {
        let l = self.language.as_ref().expect("a language");
        l.user.with(|user| match user.filter(|_| l.scored_by_user) {
            Some(u) => {
                let scorer = UserScorer::new(l.words.model(), u, DEFAULT_WEIGHT);
                words.iter().map(|w| w.score(&scorer, after)).collect()
            }
            None => words.iter().map(|w| w.score(l.words.scorer(), after)).collect(),
        })
    }

    // reads what is typed and lists it
    fn rank_sentence(&mut self) -> Ranking<'d> {
        let table = self.table.clone();
        let longest = table.longest();
        let mut graph = std::mem::take(&mut self.sentence.graph);
        self.read_into(&mut graph, self.sentence.cells(&self.input, &self.taps));
        let from = self.sentence.begun(self.input.len());
        let sentences = self.sentences_of(&graph, &table);
        let mut listed: Vec<Listed> = Vec::new();
        self.sentence.row = sentences.first().map(|s| s.words.clone()).unwrap_or_default();
        let end = self.input.len();
        let part = |words: &[(usize, usize, Word)]| -> (Text, Vec<_>) {
            let words: Vec<_> = words.iter().filter(|w| w.0 >= from).cloned().collect();
            (words.iter().flat_map(|w| w.2.text(&table)).collect(), words)
        };
        for s in sentences.into_iter().take(SENTENCES) {
            let (text, words) = part(&s.words);
            listed.push(Listed { text, to: end, words, left: Text::new() });
        }
        let unfinished = self.unfinished(&graph, &table);
        if self.sentence.row.is_empty() {
            self.sentence.row = unfinished.first().map(|(r, _)| r.words.clone()).unwrap_or_default();
        }
        for (reading, left) in unfinished {
            let (text, words) = part(&reading.words);
            listed.push(Listed { text, to: end, words, left });
        }
        for to in (from + 1..=(from + longest).min(end)).rev() {
            let mut words: Vec<&Word> = graph.words_at(from, to).iter().collect();
            // one or two keys' as they are listed alone
            if to - from > SHORT || self.options.grouping.is_some() {
                let after = graph.last_words(from);
                let mut scored: Vec<_> = self.scores(&words, after).into_iter().zip(words).collect();
                scored.sort_by(|a, b| b.0.total_cmp(&a.0));
                words = scored.into_iter().map(|w| w.1).collect();
            }
            if let Some(first) = graph.first_at(from, to, &|w| self.said(w)) {
                let first = &graph.words_at(from, to)[first];
                words.retain(|w| *w != first);
                words.insert(0, first);
            }
            let head = |w: &Word| Listed { text: w.text(&table), to, words: vec![(from, to, w.clone())], left: vec![] };
            listed.extend(words.into_iter().map(head));
        }
        let mut seen = HashSet::new();
        listed.retain(|l| seen.insert(l.text.clone()));
        self.sentence.graph = graph;
        let items: Vec<Item> = listed.iter().map(|l| Item::outside((Text::new(), l.text.clone()))).collect();
        self.sentence.listed = listed;
        let shown = (0..items.len()).collect();
        let order = MergedOrder::new(Vec::new(), Box::new(std::iter::empty()), true);
        let found = Found::new(items, Vec::new(), 0, Vec::new());
        let source = Source { found, order, front: None, shown, shown_at: 0, next: 0, rest: None };
        Ranking::new(Some(source), HashSet::new(), Text::new(), Vec::new())
    }

    // [cells] read into [graph], after the text before
    fn read_into(&mut self, graph: &mut Graph, cells: Vec<Cell>) {
        let longest = self.table.longest();
        let unknown = graph.unknown(&cells, longest);
        if !unknown.is_empty() {
            let firsts = self.habits().firsts_of(&self.kind());
            for run in unknown {
                let known = self.run_of(&run, &firsts);
                graph.tell(&run, known);
            }
        }
        let text = self.word_before();
        let l = self.language.as_ref().expect("a language");
        let before = Before { words: previous(&l.words.last_two(&self.ranked_before())), text };
        l.user.with(|user| match user.filter(|_| l.scored_by_user) {
            Some(u) => {
                let scorer = UserScorer::new(l.words.model(), u, DEFAULT_WEIGHT);
                graph.read(cells, before, longest, &scorer, &|w| self.said(w));
            }
            None => graph.read(cells, before, longest, l.words.scorer(), &|w| self.said(w)),
        });
    }

    // [w]'s text as learned
    fn said(&self, w: &Word) -> Text {
        self.simplify(&w.text(&self.table))
    }

    // the sentences read, the model's choice first
    fn sentences_of(&mut self, graph: &Graph, table: &TableDictionary) -> Vec<Reading> {
        let mut all = graph.readings(self.input.len(), usize::MAX, table);
        all.iter_mut().for_each(|r| r.score -= MIXED * r.mixed() as f32);
        all.sort_by(|a, b| b.score.total_cmp(&a.score));
        // the model takes no word of the user's from its place
        let put_first = all.first().map(|r| r.put_first.clone()).unwrap_or_default();
        let holds = |r: &Reading| put_first.iter().all(|at| r.put_first.contains(at));
        all.sort_by_key(|r| !holds(r));
        all.truncate(READ_BY_MODEL);
        let held = all.iter().filter(|r| holds(r)).count();
        let context = self.read_before();
        if let Some(picker) = self.language.as_mut().and_then(|l| l.reranker.as_mut()).filter(|_| held > 1) {
            let texts: Vec<Text> = all[..held].iter().map(|r| r.text(table)).collect();
            let worth = |(r, t): (&Reading, &Text)| r.score + PICKED_CHAR * code_point_count(t) as f32;
            let scores: Vec<f32> = all.iter().zip(&texts).map(worth).collect();
            let first = picker.pick(&context, &texts, &scores);
            all[..=first].rotate_right(1);
        }
        all
    }

    // sentences whose last code the keys only start, and what is left of it: the likeliest
    fn unfinished(&mut self, graph: &Graph, table: &TableDictionary) -> Vec<(Reading, Text)> {
        let end = self.input.len();
        let mut all: Vec<(Reading, Text)> = Vec::new();
        // the keys at the end are no word yet: pinyin, as every letter else is some code's
        let open = table.pinyin_marker.is_some() && graph.readings(end, 1, table).is_empty();
        // a code with 分词 after it is done
        if self.sentence.cuts.contains(&end) && !open {
            return all;
        }
        // with pinyin so many ends may be begun that they share what is looked at, the longest first
        let mut looked = 0;
        for from in end.saturating_sub(table.longest() - 1)..end - usize::from(!open) {
            let run = &graph.cells()[from..];
            if run.iter().any(|c| c.chosen.is_some()) || run[1..].iter().any(|c| c.cut) {
                continue;
            }
            let Some(start) = graph.readings(from, 1, table).pop() else { continue };
            let keys: Text = run.iter().map(|c| c.key).collect();
            let mut spellings = vec![keys.clone()];
            let mut codes: Vec<Range<usize>> = match self.options.grouping.clone() {
                Some(g) => {
                    let live = self.live(&g, &keys);
                    spellings = live.spelt.iter().map(|l| l.code.clone()).collect();
                    live.coded.into_iter().chain(live.spelt).map(|l| l.range).collect()
                }
                None => vec![table.table().prefix_range(&keys), table.spelt_from(&keys)],
            };
            let of_these = codes.iter().map(ExactSizeIterator::len).sum::<usize>();
            if looked + of_these > LOOKED {
                if !open {
                    continue;
                }
                codes = syllables_from(table, &spellings);
            } else if table.pinyin_marker.is_some() {
                looked += of_these;
            }
            let l = self.language.as_ref().expect("a language");
            let after = graph.last_words(from);
            let length = |i: usize| table.code_length(i) - usize::from(table.is_pinyin(i));
            let entries = codes.into_iter().flatten().filter(|&i| length(i) > keys.len());
            let mut best: Vec<(f32, usize)> = entries
                .map(|i| (i, l.words.id(&table.text(i))))
                .filter(|&(_, id)| id != NO_WORD)
                .map(|(i, id)| (l.words.model().score1(id) + if table.is_pinyin(i) { SPELT } else { 0.0 }, i))
                .collect();
            best.sort_by(|a, b| b.0.total_cmp(&a.0));
            let here = self.keyed(&self.filed(&keys));
            let blocked = (l.blocked_under)(&here);
            let coarse = |t: &[u16]| l.coarse.as_ref().is_some_and(|c| c.has_text(t));
            let shown = |t: &[u16]| !self.hidden(&blocked, t) && !self.shared.blocked(t) && !coarse(t);
            for (_, i) in best.into_iter().filter(|&(_, i)| shown(&table.text(i))).take(UNFINISHED) {
                let word = self.word_of(Of::Entry(i as u32), &table.text(i), length(i), 0.0);
                let score = start.score + self.scores(&[&word], after)[0];
                let left = table.keys_of(i).split_off(keys.len());
                let mut words = start.words.clone();
                words.push((from, end, word));
                all.push((Reading { score, words, ..Reading::default() }, left));
            }
        }
        all.sort_by(|a, b| b.0.score.total_cmp(&a.0.score));
        all.truncate(UNFINISHED);
        all
    }

    /// The words of the sentence shown first, each of the keys from the first number to the second.
    pub fn sentence_words(&self) -> Vec<(usize, usize, Text)> {
        self.sentence.row.iter().map(|(from, to, w)| (*from, *to, w.text(&self.table))).collect()
    }

    /// The [limit] likeliest sentences of what is typed, first the one shown first.
    pub fn sentences(&mut self, limit: usize) -> Vec<Text> {
        if !self.whole_shown() {
            return Vec::new();
        }
        let table = self.table.clone();
        let graph = std::mem::take(&mut self.sentence.graph);
        let read = self.sentences_of(&graph, &table);
        self.sentence.graph = graph;
        read.iter().take(limit).map(|r| r.text(&table)).collect()
    }
}

// keys, picks and the code row of a sentence
impl<'d> TableSession<'d> {
    /// 分词 at the cursor.
    pub(super) fn cut(&mut self) -> Snapshot {
        let at = self.cursor;
        let beside = self.sentence.pieces.iter().any(|p| p.from <= at && at <= p.to);
        let guesses = self.guess_waits(None);
        if at > 0 && !beside && !self.sentence.cuts.contains(&at) && self.guess_taken(None) {
            // a code guessed at is one word already
            if !guesses {
                let place = self.sentence.cuts.partition_point(|&c| c < at);
                self.sentence.cuts.insert(place, at);
            }
            self.update();
        }
        self.snapshot(Text::new(), true)
    }

    /// A code with a wildcard is its first candidate once something, a key or 分词, follows it, a sentence having none;
    /// false where it has no candidate, or is not left yet.
    pub(super) fn guess_taken(&mut self, next: Option<u16>) -> bool {
        if !self.guess_waits(next) {
            return true;
        }
        let first = self.at(0).filter(|i| !i.as_text() && self.cursor == self.input.len());
        let Some(first) = first else { return false };
        let piece =
            Piece { from: 0, to: self.input.len(), word: self.word_picked(&first), guessed: true, aside: false };
        self.sentence.pieces.push(piece);
        true
    }

    /// A full code with a wildcard no word reads, left as it is: no sentence can have it, so the next key drops it.
    pub(super) fn dead_guess(&self) -> bool {
        self.options.sentence
            && self.guess_waits(None)
            && self.typing_at_end()
            && self.input.len() >= self.table.max_length
            && !self.has_entry()
    }

    /// Whether a sentence takes [c], typed by [key]: [LONGEST] keys, and no wildcard but where it is pinyin's letter.
    pub(super) fn sentence_takes(&self, key: u16, c: u16) -> bool {
        let past = self.sentence.on || self.input.len() >= self.table.max_length;
        let guesses = Some(c) == self.options.matching_key;
        !past || self.input.len() < LONGEST && !(guesses && (self.table.pinyin_marker.is_none() || self.one_types(key)))
    }

    /// A key went in at [at], or out of it.
    pub(super) fn sentence_moved(&mut self, at: usize, on: bool) {
        self.sentence.moved(at, on);
        if !on
            && let [piece] = self.sentence.pieces.as_slice()
            && piece.guessed
            && (piece.from, piece.to) == (0, self.input.len())
        {
            self.sentence.pieces.clear();
        }
    }

    /// What a Backspace takes before a key: 分词, or the choice of the word before the cursor.
    pub(super) fn sentence_undone(&mut self) -> bool {
        let at = self.cursor;
        if let Some(cut) = self.sentence.cuts.iter().position(|&c| c == at) {
            self.sentence.cuts.remove(cut);
            return true;
        }
        let Some(k) = self.sentence.pieces.iter().position(|p| p.to == at) else { return false };
        self.release(k);
        true
    }

    // the choice of the [k]th piece undone; its wildcard is none among other codes, so a guessed one goes with its keys
    fn release(&mut self, k: usize) {
        let Piece { from, to, guessed, .. } = self.sentence.pieces.remove(k);
        if guessed && self.input.len() > to - from {
            for _ in from..to {
                self.input.remove(from);
                self.taps.remove(from);
                self.sentence.moved(from, false);
                if let Some(s) = self.slips.as_mut() {
                    s.deleted(from);
                }
            }
            self.fixed.retain(|f| !(from..to).contains(&f.at));
            self.fixed.iter_mut().filter(|f| f.at >= to).for_each(|f| f.at -= to - from);
            self.cursor = if self.cursor >= to { self.cursor - (to - from) } else { self.cursor.min(from) };
        }
    }

    fn word_picked(&self, item: &Item) -> Word {
        let of = item
            .index
            .map_or_else(|| Of::Outside(Rc::new((item.code.clone(), item.text.clone()))), |i| Of::Entry(i as u32));
        self.word_of(of, &item.text, item.code.len(), 0.0)
    }

    /// Takes [item] of a sentence's list, or a part's: what is put in, once every key has its word.
    pub(super) fn sentence_pick(&mut self, item: &Item) -> Text {
        if let Some(h) = self.sentence.held.take() {
            let item = Item { text: self.filled_now(self.template_of(item), &item.text), ..item.clone() };
            let word = self.word_picked(&item);
            self.sentence.choose(h.from, h.to, word, item.as_text());
            self.let_go(h);
            // it may have been left among the keys now one word's
            self.cursor_to(self.cursor, false);
            self.update();
            return Text::new();
        }
        let Some(at) = self.sentence.listed.iter().position(|l| l.text == item.text) else { return Text::new() };
        // as read with no word of it chosen, no place told and none but the first taken
        let as_read = at == 0 && self.sentence.pieces.is_empty() && self.sentence.cuts.is_empty();
        let listed = self.sentence.listed.swap_remove(at);
        let begun = self.sentence.begun(self.input.len());
        if listed.to < self.input.len() {
            let (from, to, word) = listed.words.into_iter().next().expect("a word");
            self.sentence.choose(from, to, word, false);
            self.cursor = self.input.len();
            self.update();
            return Text::new();
        }
        let first = self.sentence.pieces.iter().filter(|p| p.to <= begun);
        let mut words: Vec<(usize, usize, Word)> = first.map(|p| (p.from, p.to, p.word.clone())).collect();
        words.extend(listed.words);
        self.put_sentence(&words, as_read)
    }

    // [words] of all the keys put in, each learned under its own; [as_read]: just as they were read
    fn put_sentence(&mut self, words: &[(usize, usize, Word)], as_read: bool) -> Text {
        let table = self.table.clone();
        let text: Text = words.iter().flat_map(|w| w.2.text(&table)).collect();
        let learns = self.learning && self.habits().learns();
        if !learns {
            self.clear();
            self.wrote(&text, None, None);
            return text;
        }
        let shown = if as_read { Vec::new() } else { self.read_alone() };
        let mut prev = self.word_before();
        let keys = self.keys_pressed();
        let new = self.new_word(words, &text);
        let origin = new.as_ref().map_or(Row::DICTIONARY, |n| n.1);
        let mut rows = LearnedRows { kind: self.kind(), origin, ..LearnedRows::default() };
        for (k, (from, to, word)) in words.iter().enumerate() {
            let piece = self.sentence.pieces.iter().find(|p| (p.from, p.to) == (*from, *to));
            let (guessed, aside) = piece.map_or((false, false), |p| (p.guessed, p.aside));
            let text = word.text(&table);
            if aside {
                rows.end();
                prev = Text::new();
                continue;
            }
            // where it was read otherwise, what of the sentence stood over its keys
            let over = |w: &&(usize, usize, Word)| w.0 < *to && *from < w.1;
            let stood: Text = shown.iter().filter(over).flat_map(|w| w.2.text(&table)).collect();
            let stood = if as_read { text.clone() } else { stood };
            let picked = stood != text;
            let own = picked && self.own_first(&keys[*from..*to], &prev).as_ref() == Some(&text);
            let how = if picked { Row::HOW_PICKED } else { Row::HOW_FIRST };
            let keys = self.filed(&keys[*from..*to]);
            let pick = Pick { keys, text: text.clone(), how, shown: stood, own, prev: prev.clone() };
            // the keys of a wildcard's word are not its code
            let pick = (!guessed).then_some(pick);
            if let Some((read, _)) = &new {
                rows.word(pick, read[k].clone(), &prev);
                prev = read[k].text.clone();
                continue;
            }
            let said = self.simplify(&text);
            match self.import_of(&text).filter(|_| matches!(word.of, Of::Outside(_))) {
                Some(e) => rows.import(pick, crate::learn::Word::new(text, e.spelled()), &prev),
                None => rows.word(pick, crate::learn::Word::new(said.clone(), Text::new()), &prev),
            }
            prev = said;
        }
        rows.end();
        self.clear();
        let commit: Option<Commit> = self.habits().record(rows.all, &[]);
        for (.., word) in words {
            let text = word.text(&table);
            let theirs = matches!(word.of, Of::Outside(_));
            let entry = self.language.as_ref().and_then(|l| l.entry_of(&text, theirs));
            self.wrote_text(&text, entry);
        }
        self.wrote_down(&text, commit);
        text
    }

    // [words], [text] together, each as it reads, and where the whole is from, if it is what pinyin makes the user's once
    // put in twice: a few characters the table has no code for and the user not as a word
    fn new_word(&self, words: &[(usize, usize, Word)], text: &[u16]) -> Option<(Vec<crate::learn::Word>, i32)> {
        let word = self.simplify(text);
        let length = code_point_count(&word);
        let aside = self.sentence.pieces.iter().any(|p| p.aside);
        if aside || words.len() < 2 || length > MAX_FORMED || code_point_count(text) != length {
            return None;
        }
        let h = self.habits();
        if h.mine_order(&word) >= 0 || self.unwanted(&word, text, false) {
            return None;
        }
        let l = self.language.as_ref()?;
        let import = self.import_of(&word);
        for typed in [text, &word] {
            let Some((code, listed)) = self.coded(typed) else { continue };
            if listed || (l.blocked_under)(&Code::new(self.kind(), self.filed(&code))).contains(typed) {
                return None;
            }
            if import.is_none() && self.shared.under(&[code]).iter().any(|w| w.1 == word) {
                return None;
            }
        }
        let (reading, origin) = match import {
            Some(e) => (e.spelled(), Row::IMPORTED),
            // put in once in pinyin, it was read there
            None => (h.pending_reading(&word).or_else(|| (l.pinyin)(&word))?, Row::NONE),
        };
        let syllables: Vec<&[u16]> = reading.split(|&c| c == b' ' as u16).collect();
        if syllables.len() != length {
            return None;
        }
        let mut read = rules::code_points(&word).into_iter().zip(syllables);
        let table = &*self.table;
        let each = words.iter().map(|w| {
            let (chars, syllables): (Vec<_>, Vec<_>) = read.by_ref().take(code_point_count(&w.2.text(table))).unzip();
            crate::learn::Word::new(chars.concat(), syllables.join(&u16::from(b' ')))
        });
        Some((each.collect(), origin))
    }

    // the words read of the keys alone: nothing chosen but what a wildcard stands for, no place told
    fn read_alone(&mut self) -> Vec<(usize, usize, Word)> {
        let mut cells = self.sentence.cells(&self.input, &self.taps);
        for (at, c) in cells.iter_mut().enumerate() {
            c.cut = false;
            if !self.sentence.pieces.iter().any(|p| p.guessed && (p.from..p.to).contains(&at)) {
                c.chosen = None;
            }
        }
        let mut graph = self.sentence.graph.over_the_same();
        self.read_into(&mut graph, cells);
        let table = self.table.clone();
        self.sentences_of(&graph, &table).into_iter().next().map(|r| r.words).unwrap_or_default()
    }

    // what [keys] list first by themselves where nothing was learned
    fn own_first(&mut self, keys: &[u16], prev: &[u16]) -> Option<Text> {
        if self.options.grouping.is_some() {
            return self.grouped_own_first(keys, prev);
        }
        let blocked = (self.language.as_ref()?.blocked_under)(&self.keyed(keys));
        let entries = self.table.table().exact_range(keys).chain(self.table.spelt(keys));
        let mut texts = entries.map(|i| self.table.text(i));
        texts.find(|t| !self.hidden(&blocked, t) && !self.shared.blocked(t))
    }

    /// Whether every key typed has its word in what is listed first.
    pub(super) fn sentence_read(&self) -> bool {
        self.sentence.listed.first().is_some_and(|l| l.to == self.input.len())
    }

    /// What is typed put in where some of its keys have no word: the sentence as far as it reads, then the words chosen
    /// and the letters of the rest, in the order typed.
    pub(super) fn sentence_as_is(&mut self) -> Text {
        let table = self.table.clone();
        let graph = &self.sentence.graph;
        let read = (0..=self.input.len()).rev().find_map(|to| Some((to, graph.readings(to, 1, &table).pop()?)));
        let (mut at, mut text) = read.map_or((0, Text::new()), |(to, r)| (to, r.text(&table)));
        let letters = self.sentence_letters();
        while at < self.input.len() {
            match self.sentence.pieces.iter().find(|p| p.from == at) {
                Some(p) => {
                    text.extend(p.word.text(&table));
                    at = p.to;
                }
                None => {
                    text.push(letters.get(at).copied().unwrap_or(self.input[at]));
                    at += 1;
                }
            }
        }
        self.clear();
        self.wrote(&text, None, None);
        text
    }

    /// What is left to type of the code of [item], of a sentence's list.
    pub(super) fn sentence_hint(&self, item: &Item) -> Text {
        let Some(l) = self.sentence.listed.iter().find(|l| l.text == item.text) else { return Text::new() };
        match l.words.as_slice() {
            // on keys of several letters the code says which letters were read
            [(.., w)] if self.options.grouping.is_some() => w.code(&self.table),
            _ => l.left.clone(),
        }
    }

    fn let_go(&mut self, h: Held) {
        let part = h.from..h.to;
        // its letters told are the sentence's
        let own = std::mem::replace(&mut self.input, h.input);
        self.input[part.clone()].copy_from_slice(&own);
        let own = std::mem::replace(&mut self.taps, h.taps);
        self.taps.splice(part.clone(), own);
        let told = std::mem::replace(&mut self.fixed, h.fixed);
        self.fixed.retain(|f| !part.contains(&f.at));
        self.fixed.extend(told.into_iter().map(|f| Fixed { at: f.at + h.from, ..f }));
        self.cursor = h.cursor;
    }

    /// The whole sentence is listed again; whether a part was.
    pub(super) fn leave_part(&mut self) -> bool {
        let Some(h) = self.sentence.held.take() else { return false };
        self.let_go(h);
        self.update();
        true
    }

    /// A Backspace with a part listed: the choice made of it is undone, and the sentence is listed again.
    pub(super) fn part_undone(&mut self) -> bool {
        let Some((from, to)) = self.sentence.held.as_ref().map(|h| (h.from, h.to)) else { return false };
        self.leave_part();
        if let Some(k) = self.sentence.pieces.iter().position(|p| (p.from, p.to) == (from, to)) {
            self.release(k);
        }
        true
    }

    // the [k]th word shown alone
    fn hold(&mut self, k: usize) {
        let Some(&(from, to, _)) = self.sentence.row.get(k) else { return };
        let table = self.table.clone();
        let before = &self.sentence.row[..k];
        let lead: Text = before.iter().flat_map(|w| w.2.text(&table)).collect();
        let lead_word = before.last().map(|w| w.2.text(&table)).unwrap_or_default();
        let input = std::mem::take(&mut self.input);
        let taps = std::mem::take(&mut self.taps);
        self.input = input[from..to].to_vec();
        self.taps = taps[from..to].to_vec();
        let fixed = std::mem::take(&mut self.fixed);
        let own = fixed.iter().filter(|f| (from..to).contains(&f.at));
        self.fixed = own.map(|f| Fixed { at: f.at - from, key: f.key, tap: f.tap.clone() }).collect();
        let cursor = std::mem::replace(&mut self.cursor, to - from);
        self.sentence.held = Some(Held { from, to, input, taps, fixed, cursor, lead, lead_word });
        self.search.get_mut().clear();
        self.update();
    }

    /// A tap on place [at] of the row lists the word there; on the one listed, the sentence again.
    pub(super) fn tap_sentence(&mut self, at: usize) -> Snapshot {
        let places = self.row_shown().1;
        let held = self.sentence.held.as_ref().map(|h| h.from);
        self.leave_part();
        match places.syllable_at(at) {
            Some(from) if held != Some(from) => {
                if let Some(k) = self.sentence.row.iter().position(|w| w.0 == from) {
                    self.hold(k);
                }
            }
            Some(_) => {}
            None => return self.cursor_in_sentence(at),
        }
        self.snapshot(Text::new(), true)
    }

    /// The cursor to place [at] of the row.
    pub(super) fn cursor_in_sentence(&mut self, at: usize) -> Snapshot {
        self.leave_part();
        let to = self.row_shown().1.input_at(at, 0).min(self.input.len());
        self.cursor_to(to, false);
        self.snapshot(Text::new(), true)
    }

    // to key [to], over a word chosen whole
    fn cursor_to(&mut self, to: usize, back: bool) {
        let inside = self.sentence.pieces.iter().find(|p| p.from < to && to < p.to);
        self.cursor = inside.map_or(to, |p| if back { p.from } else { p.to });
    }

    pub(super) fn step_in_sentence(&mut self, by: i32) -> Snapshot {
        self.leave_part();
        let to = crate::session::Action::step_to(by, self.cursor, self.input.len());
        self.cursor_to(to, by < 0);
        self.snapshot(Text::new(), true)
    }

    /// How many words are chosen, and which of them is listed.
    pub(super) fn sentence_pieces(&self) -> (usize, Option<usize>) {
        let held = self.sentence.held.as_ref();
        let at = held.and_then(|h| self.sentence.pieces.iter().position(|p| (p.from, p.to) == (h.from, h.to)));
        (self.sentence.pieces.len(), at)
    }

    pub(super) fn sentence_keys(&self) -> usize {
        self.sentence.held.as_ref().map_or(self.input.len(), |h| h.input.len())
    }

    // a word's keys as the first sentence reads them
    fn letters_of(&self, from: usize, to: usize, word: &Word, input: &[u16]) -> Text {
        match &self.options.grouping {
            Some(_) => word.code(&self.table).into_iter().take(to - from).collect(),
            None => input[from..to].to_vec(),
        }
    }

    /// The letters of all the keys, as the first sentence reads them.
    pub(super) fn sentence_letters(&self) -> Text {
        let row = &self.sentence.row;
        if row.is_empty() {
            let letter = |&c: &u16| match self.options.grouping.as_ref().and_then(|g| g.letters.letters(c).first()) {
                Some(&first) => first,
                None => c,
            };
            return self.input.iter().map(letter).collect();
        }
        row.iter().flat_map(|(from, to, w)| self.letters_of(*from, *to, w, &self.input)).collect()
    }

    /// The code row: the first sentence's codes apart, a word chosen as itself, 分词 as `'`.
    pub(super) fn row_shown(&self) -> (Text, PreeditPlaces) {
        let s = &self.sentence;
        let held = s.held.as_ref();
        let input = held.map_or(&self.input, |h| &h.input);
        let mut row = PlacesBuilder::default();
        let mut end = 0;
        let whole = [(0, input.len())];
        let parts: Vec<(usize, usize, Option<&Word>)> = if s.row.is_empty() {
            whole.iter().map(|&(a, b)| (a, b, None)).collect()
        } else {
            s.row.iter().map(|(a, b, w)| (*a, *b, Some(w))).collect()
        };
        let cut = |at: usize| s.cuts.contains(&at);
        for (from, to, word) in parts {
            if from > 0 {
                row.add(&[if cut(from) { CUT } else { u16::from(b' ') }], end, end, true);
            }
            let start = row.text.len();
            let chosen = s.pieces.iter().find(|p| (p.from, p.to) == (from, to));
            match (chosen, word) {
                (Some(p), _) => row.add(&p.word.text(&self.table), from, to, true),
                (None, Some(word)) => {
                    let listed = held.filter(|h| h.from == from && !self.fixed.is_empty());
                    let letters =
                        listed.map_or_else(|| self.letters_of(from, to, word, input), |_| self.letters_shown());
                    row.add(&self.options.shown(&letters), from, to, false)
                }
                (None, None) => row.add(&self.options.shown(&self.sentence_letters()), from, to, false),
            };
            if word.is_some() {
                row.syllables.push((start, row.text.len() - 1, from));
            }
            end = to;
        }
        if cut(end) {
            row.add(&[CUT], end, end, true);
        }
        row.places(0, end)
    }

    /// [s] with the code row of a sentence in it.
    pub(super) fn sentence_shown(&self, s: &mut Snapshot) {
        let (text, places) = self.row_shown();
        let held = self.sentence.held.as_ref();
        s.preedit = text;
        s.preedit_syllables = places.syllables.iter().map(|&(a, b, _)| (a as i32, b as i32)).collect();
        let listed = held.and_then(|h| places.syllables.iter().position(|&(.., from)| from == h.from));
        s.syllable_listed = listed.map_or(-1, |k| k as i32);
        s.cursor = match listed {
            Some(k) => places.syllables[k].1 as i32 + 1,
            None if self.cursor < self.input.len() => places.preedit_at(self.cursor) as i32,
            None => -1,
        };
        let keys = held.map_or(self.input.len(), |h| h.input.len());
        let marks = self.marks_of(keys).into_iter().map(|(at, _)| at as usize);
        let marks = marks.filter(|&at| !self.sentence.pieces.iter().any(|p| (p.from..p.to).contains(&at)));
        s.preedit_marks = marks
            .map(|at| {
                let at = places.preedit_at(at + 1) as i32 - 1;
                (at, at)
            })
            .collect();
    }
}

/// The first entries of each whole syllable one of [spellings] starts, for more words than are read one by one.
fn syllables_from(table: &TableDictionary, spellings: &[Text]) -> Vec<Range<usize>> {
    let all = syllables();
    let of = |start: &Text| {
        let start = lossy(start);
        let on = (0..all.count() as i32).map(|id| all.spelling(id)).filter(move |s| s.starts_with(&start));
        on.map(|s| table.spelt(&u16s(s))).map(|r| r.start..r.end.min(r.start + OF_SYLLABLE))
    };
    spellings.iter().flat_map(of).collect()
}

/// The rows a sentence is learned as: its words' own under their keys, and its words after one another, apart where
/// what is not learned or an import stands between.
#[derive(Default)]
struct LearnedRows {
    kind: Text,
    // of the words after one another
    origin: i32,
    picks: Vec<Pick>,
    whole: Vec<crate::learn::Word>,
    prev: Text,
    all: Vec<Row>,
}

impl LearnedRows {
    fn word(&mut self, pick: Option<Pick>, word: crate::learn::Word, prev: &[u16]) {
        self.picks.extend(pick);
        if self.whole.is_empty() {
            self.prev = prev.to_vec();
        }
        self.whole.push(word);
    }

    // one an import has: put in twice it is the user's own, by a row of its own
    fn import(&mut self, pick: Option<Pick>, word: crate::learn::Word, prev: &[u16]) {
        self.end();
        self.all.extend(keyed_rows::of(&self.kind, pick.as_slice(), &[word], prev, Row::IMPORTED));
    }

    fn end(&mut self) {
        let (picks, whole) = (std::mem::take(&mut self.picks), std::mem::take(&mut self.whole));
        self.all.extend(keyed_rows::of(&self.kind, &picks, &whole, &self.prev, self.origin));
    }
}
