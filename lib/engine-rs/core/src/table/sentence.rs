// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 整句连打: codes typed on end read as a sentence. The words of every run of keys that may be a code, joined by the
//! word model in a beam, one key at a time.

use super::dictionary::TableDictionary;
use crate::data::{NO_WORD, Trigrams};
use crate::lattice::WordScorer;
use crate::text::Text;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Word sequences kept at a key.
const BEAM: usize = 32;
/// The words kept of runs of keys, past which they are looked up anew.
const KEPT: usize = 8192;

/// The scorer's, after two words.
type Context = (i64, Trigrams);

/// What a word is: the table's entry, or a code and text from outside it.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Of {
    Entry(u32),
    Outside(Rc<(Text, Text)>),
}

/// A word some keys may be: the model's words it is made of, and what it scores past their score.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Word {
    pub of: Of,
    pub id: i32,
    /// Of a text the model has no word for, one after another; empty for one it has.
    pub parts: Box<[i32]>,
    pub extra: f32,
    pub way: Way,
}

/// How much of a word's code is typed, where it could have been otherwise.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Way {
    #[default]
    Only,
    /// The whole code of a word a shorter one lists first.
    Whole,
    Short,
}

impl Word {
    pub fn text(&self, table: &TableDictionary) -> Text {
        match &self.of {
            Of::Entry(i) => table.text(*i as usize),
            Of::Outside(w) => w.1.clone(),
        }
    }

    pub fn code(&self, table: &TableDictionary) -> Text {
        match &self.of {
            Of::Entry(i) => table.code(*i as usize),
            Of::Outside(w) => w.0.clone(),
        }
    }

    fn score_after(&self, scorer: &impl WordScorer, words: (i32, i32), context: Context) -> f32 {
        let Some((&first, rest)) = self.parts.split_first() else {
            return self.extra + scorer.score_after(context.0, context.1, self.id);
        };
        let mut sum = self.extra + scorer.score_after(context.0, context.1, first);
        let mut last = (words.1, first);
        for &part in rest {
            sum += scorer.score(last.0, last.1, part);
            last = (last.1, part);
        }
        sum
    }

    // the last two words once this one follows [words]
    fn after(&self, words: (i32, i32)) -> (i32, i32) {
        match &*self.parts {
            [] => (words.1, self.id),
            [one] => (words.1, *one),
            [.., a, b] => (*a, *b),
        }
    }

    /// Its score after [words].
    pub fn score(&self, scorer: &impl WordScorer, words: (i32, i32)) -> f32 {
        let context = scorer.context(words.0, words.1);
        self.score_after(scorer, words, (context, scorer.trigrams(context)))
    }
}

/// A key of the sentence, and what is told of the place before it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Cell {
    pub key: u16,
    pub tap: Vec<f32>,
    /// 分词 is before it: no word goes over.
    pub cut: bool,
    /// The word chosen for the keys from the first number to the second, this one among them.
    pub chosen: Option<(usize, usize, Word)>,
}

/// A word sequence up to a key: its last words, the last one the [word]th of the run from [from], after the [back]th
/// sequence up to there.
#[derive(Clone, Debug)]
struct Sequence {
    score: f32,
    words: (i32, i32),
    from: usize,
    back: usize,
    word: usize,
}

/// The place after some keys, or before them all.
#[derive(Debug, Default)]
struct Position {
    // by how many keys before here a run starts, less one
    words: Vec<Rc<[Word]>>,
    // best first, and the scorer's context after each
    sequences: Vec<Sequence>,
    contexts: Vec<Context>,
}

/// A sentence read: its words, each of the keys from the first number to the second.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Reading {
    pub score: f32,
    pub words: Vec<(usize, usize, Word)>,
}

impl Reading {
    /// How many of its words are typed the other way than most: a typist goes by the short codes or by the whole ones.
    pub fn mixed(&self) -> usize {
        let of = |way| self.words.iter().filter(|w| w.2.way == way).count();
        of(Way::Whole).min(of(Way::Short))
    }

    pub fn text(&self, table: &TableDictionary) -> Text {
        self.words.iter().flat_map(|w| w.2.text(table)).collect()
    }
}

/// What was made of the keys, kept from key to key: one more at the end reads the runs that end there alone.
#[derive(Debug, Default)]
pub(super) struct Graph {
    cells: Vec<Cell>,
    before: (i32, i32),
    positions: Vec<Position>,
    // by a run's keys and taps
    words: HashMap<Vec<u32>, Rc<[Word]>>,
}

fn run_of(cells: &[Cell]) -> Vec<u32> {
    let mut run = Vec::with_capacity(cells.len());
    for c in cells {
        run.push(u32::from(c.key) | (c.tap.len() as u32) << 16);
        run.extend(c.tap.iter().map(|t| t.to_bits()));
    }
    run
}

impl Graph {
    pub fn clear(&mut self) {
        *self = Graph::default();
    }

    // the runs that end at [to] and no choice is made in, one a key longer than the one before
    fn runs(cells: &[Cell], to: usize, longest: usize) -> impl Iterator<Item = &[Cell]> {
        let mut open = true;
        (to.saturating_sub(longest)..to).rev().map_while(move |from| {
            let run = (open && cells[from].chosen.is_none()).then(|| &cells[from..to]);
            open = !cells[from].cut;
            run
        })
    }

    /// The runs of [cells] whose words are not known yet, to be [told](Self::tell) before they are [read](Self::read).
    pub fn unknown(&mut self, cells: &[Cell], longest: usize) -> Vec<Vec<Cell>> {
        if self.words.values().map(|w| w.len()).sum::<usize>() > KEPT {
            self.words.clear();
        }
        let same = self.cells.iter().zip(cells).take_while(|(a, b)| a == b).count();
        // the shorter first, which the longer go on from
        let runs = (same + 1..=cells.len()).flat_map(|to| Self::runs(cells, to, longest));
        runs.filter(|r| !self.words.contains_key(&run_of(r))).map(<[Cell]>::to_vec).collect()
    }

    pub fn tell(&mut self, run: &[Cell], words: Vec<Word>) {
        self.words.insert(run_of(run), words.into());
    }

    /// Reads [cells] after the two words [before], no word of more than [longest] keys.
    pub fn read(&mut self, cells: Vec<Cell>, before: (i32, i32), longest: usize, scorer: &impl WordScorer) {
        if self.before != before {
            self.positions.clear();
        }
        let same = self.cells.iter().zip(&cells).take_while(|(a, b)| a == b).count();
        self.positions.truncate(same + 1);
        (self.cells, self.before) = (cells, before);
        for to in self.positions.len()..=self.cells.len() {
            let position = if to == 0 { Position::default() } else { self.after(to, longest, scorer) };
            self.positions.push(position);
        }
    }

    fn after(&self, to: usize, longest: usize, scorer: &impl WordScorer) -> Position {
        let mut words: Vec<Rc<[Word]>> = Vec::with_capacity(longest);
        if let Some((from, end, word)) = &self.cells[to - 1].chosen {
            // nothing ends within it
            if *end == to {
                words.resize(to - from, Rc::new([]));
                words[to - from - 1] = Rc::new([word.clone()]);
            }
        } else {
            let known = |run| self.words.get(&run_of(run)).cloned().unwrap_or_else(|| Rc::new([]));
            words.extend(Self::runs(&self.cells, to, longest).map(known));
        }
        let sequences = self.joined(to, &words, scorer);
        let context = |s: &Sequence| {
            let context = scorer.context(s.words.0, s.words.1);
            (context, scorer.trigrams(context))
        };
        let contexts = sequences.iter().map(context).collect();
        Position { words, sequences, contexts }
    }

    fn joined(&self, to: usize, words: &[Rc<[Word]>], scorer: &impl WordScorer) -> Vec<Sequence> {
        let mut best: Vec<Sequence> = Vec::with_capacity(BEAM + 1);
        for (k, words) in words.iter().enumerate().filter(|(_, w)| !w.is_empty()) {
            let from = to - k - 1;
            for (back, (score, last, context)) in self.sequences(from, scorer).into_iter().enumerate() {
                for (word, w) in words.iter().enumerate() {
                    // no word's own score is above 0
                    if best.len() == BEAM && score + w.extra <= best[BEAM - 1].score {
                        continue;
                    }
                    let score = score + w.score_after(scorer, last, context);
                    if best.len() == BEAM && score <= best[BEAM - 1].score {
                        continue;
                    }
                    let at = best.partition_point(|b| b.score >= score);
                    best.insert(at, Sequence { score, words: w.after(last), from, back, word });
                    best.truncate(BEAM);
                }
            }
        }
        best
    }

    // the sequences up to [at]: before the first key, the words before
    fn sequences(&self, at: usize, scorer: &impl WordScorer) -> Vec<(f32, (i32, i32), Context)> {
        if at == 0 {
            let context = scorer.context(self.before.0, self.before.1);
            return vec![(0.0, self.before, (context, scorer.trigrams(context)))];
        }
        let p = &self.positions[at];
        p.sequences.iter().zip(&p.contexts).map(|(s, &c)| (s.score, s.words, c)).collect()
    }

    // the words of the [last]th sequence up to [to]
    fn words_of(&self, mut to: usize, mut last: usize) -> Vec<(usize, usize, Word)> {
        let mut words = Vec::new();
        while to > 0 {
            let p = &self.positions[to];
            let s = &p.sequences[last];
            words.push((s.from, to, p.words[to - s.from - 1][s.word].clone()));
            (to, last) = (s.from, s.back);
        }
        words.reverse();
        words
    }

    /// Up to [limit] sentences of the first [to] keys, each text once, best first.
    pub fn readings(&self, to: usize, limit: usize, table: &TableDictionary) -> Vec<Reading> {
        if to == 0 {
            return vec![Reading { score: 0.0, words: Vec::new() }];
        }
        let mut seen = HashSet::new();
        let read = |(i, s): (usize, &Sequence)| {
            let reading = Reading { score: s.score, words: self.words_of(to, i) };
            seen.insert(reading.text(table)).then_some(reading)
        };
        self.positions[to].sequences.iter().enumerate().filter_map(read).take(limit).collect()
    }

    /// The words after the best sentence of the first [at] keys, as the scorer takes them.
    pub fn last_words(&self, at: usize) -> (i32, i32) {
        if at == 0 {
            return self.before;
        }
        self.positions[at].sequences.first().map_or((NO_WORD, NO_WORD), |s| s.words)
    }

    /// The words of the keys [from] to [to].
    pub fn words_at(&self, from: usize, to: usize) -> &[Word] {
        self.positions[to].words.get(to - from - 1).map_or(&[], |w| w)
    }

    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::session_tests::{dictionary, model};
    use crate::text::u16s;

    const LONGEST: usize = 4;

    struct Dice(u64);

    impl Dice {
        fn roll(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % n as u64) as usize
        }
    }

    fn cell(key: u16) -> Cell {
        Cell { key, tap: Vec::new(), cut: false, chosen: None }
    }

    fn word(d: &mut Dice, code: &[u16], vocabulary: usize) -> Word {
        let text = char::from_u32(0x4e00 + d.roll(500) as u32).unwrap().to_string();
        let id = |d: &mut Dice| d.roll(vocabulary) as i32;
        let (id, parts) =
            if d.roll(3) > 0 { (id(d), Box::default()) } else { (NO_WORD, (0..=d.roll(2)).map(|_| id(d)).collect()) };
        Word {
            of: Of::Outside(Rc::new((code.to_vec(), u16s(&text)))),
            id,
            parts,
            extra: -(d.roll(3) as f32),
            way: Way::Only,
        }
    }

    type Words = HashMap<Vec<u16>, Vec<Word>>;

    // every way [cells] are words, with its score, added a word at a time
    fn splits(
        cells: &[Cell],
        from: usize,
        words: &Words,
        after: (i32, i32),
        score: f32,
        scorer: &impl WordScorer,
        out: &mut Vec<f32>,
    ) {
        if from == cells.len() {
            return out.push(score);
        }
        for to in from + 1..=cells.len().min(from + LONGEST) {
            let run = &cells[from..to];
            let whole = match &run[0].chosen {
                Some((a, b, w)) if (*a, *b) == (from, to) => vec![w.clone()],
                Some(_) => continue,
                None if run.iter().any(|c| c.chosen.is_some()) || run[1..].iter().any(|c| c.cut) => continue,
                None => words.get(&run.iter().map(|c| c.key).collect::<Vec<_>>()).cloned().unwrap_or_default(),
            };
            for w in whole {
                let (mut after, mut score) = (after, score + w.extra);
                for &id in if w.parts.is_empty() { std::slice::from_ref(&w.id) } else { &w.parts } {
                    score += scorer.score(after.0, after.1, id);
                    after = (after.1, id);
                }
                splits(cells, to, words, after, score, scorer, out);
            }
        }
    }

    fn read(graph: &mut Graph, cells: &[Cell], words: &Words, scorer: &impl WordScorer) {
        for run in graph.unknown(cells, LONGEST) {
            let keys: Vec<u16> = run.iter().map(|c| c.key).collect();
            graph.tell(&run, words.get(&keys).cloned().unwrap_or_default());
        }
        graph.read(cells.to_vec(), (NO_WORD, 1), LONGEST, scorer);
    }

    #[test]
    fn the_best_sentence_is_that_of_every_split_however_it_was_typed() {
        let m = model();
        let scorer = m.words.scorer();
        let table = dictionary(&["a 工"]);
        let mut dice = Dice(20_261_226);
        let mut checked = 0;
        for _ in 0..150 {
            let mut words = Words::new();
            for _ in 0..4 + dice.roll(8) {
                let code: Vec<u16> = (0..1 + dice.roll(LONGEST)).map(|_| 97 + dice.roll(3) as u16).collect();
                let w = word(&mut dice, &code, m.data.model.vocabulary_size as usize);
                words.entry(code).or_default().push(w);
            }
            let mut graph = Graph::default();
            let mut cells: Vec<Cell> = Vec::new();
            for _ in 0..24 {
                let at = if dice.roll(2) == 0 { cells.len() } else { dice.roll(cells.len() + 1) };
                match dice.roll(8) {
                    0 if at < cells.len() => drop(cells.remove(at)),
                    1 if at > 0 && at < cells.len() => cells[at].cut = !cells[at].cut,
                    2 if cells.len() >= 2 && cells.iter().all(|c| c.chosen.is_none()) => {
                        let w = word(&mut dice, &[97, 97], 5);
                        cells[..2].iter_mut().for_each(|c| c.chosen = Some((0, 2, w.clone())));
                        cells[1].cut = false;
                    }
                    3 => cells.iter_mut().for_each(|c| c.chosen = None),
                    _ if cells.len() < 8 && (at >= 2 || cells.iter().all(|c| c.chosen.is_none())) => {
                        cells.insert(at, cell(97 + dice.roll(3) as u16));
                    }
                    _ => {}
                }
                // a choice's keys taken from it leave it none
                if cells.first().is_some_and(|c| c.chosen.is_some())
                    && (cells.len() < 2 || cells[1].chosen.is_none() || cells[1].cut)
                    || cells.get(1).is_some_and(|c| c.chosen.is_some()) && cells[0].chosen.is_none()
                {
                    cells.iter_mut().for_each(|c| c.chosen = None);
                }
                read(&mut graph, &cells, &words, scorer);
                let mut anew = Graph::default();
                read(&mut anew, &cells, &words, scorer);
                let end = cells.len();
                let found = graph.readings(end, BEAM, &table);
                assert_eq!(found, anew.readings(end, BEAM, &table));
                let mut all = Vec::new();
                splits(&cells, 0, &words, (NO_WORD, 1), 0.0, scorer, &mut all);
                // all of them are kept
                if end > 0 && all.len() <= BEAM {
                    let best = all.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                    let got = found.first().map_or(f32::NEG_INFINITY, |r| r.score);
                    assert!(got == best || (got - best).abs() < 1e-3, "{got}, not {best}, of {}", all.len());
                    checked += usize::from(!all.is_empty());
                }
            }
        }
        assert!(checked > 300, "{checked}");
    }
}
