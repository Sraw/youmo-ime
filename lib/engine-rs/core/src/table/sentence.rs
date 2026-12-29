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
/// The words kept of runs of keys, past which those of no run typed now go.
const KEPT: usize = 8192;
/// What a word the user put first after the word before it adds (log10): picked over another twice running, and once.
/// More, and it parts the sentences it does not belong in.
const PUT_FIRST: f32 = 2.0;
const PUT_FIRST_ONCE: f32 = 1.0;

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
            Of::Entry(i) => table.keys_of(*i as usize),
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

/// The words some keys may be, and which of them the user put first there.
#[derive(Debug, Default)]
pub(super) struct Run {
    pub words: Vec<Word>,
    /// The one that stands for all of them, wherever the sentence has these keys apart.
    pub always: Option<usize>,
    /// After the word told, the one the user put first, and whether twice running; where not, it counts only against
    /// those that part the keys elsewhere.
    pub after: Vec<(Text, usize, bool)>,
}

/// What goes before the keys: the model's last two words, and the last word as learned after.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Before {
    pub words: (i32, i32),
    pub text: Text,
}

/// A word's text as learned.
pub(super) type TextOf<'a> = &'a dyn Fn(&Word) -> Text;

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
    /// The user put the last word first.
    put_first: bool,
}

/// The place after some keys, or before them all.
#[derive(Debug, Default)]
struct Position {
    // by how many keys before here each starts, less one
    runs: Vec<Rc<Run>>,
    // best first, and the scorer's context after each
    sequences: Vec<Sequence>,
    contexts: Vec<Context>,
}

/// A sentence read: its words, each of the keys from the first number to the second.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Reading {
    pub score: f32,
    pub words: Vec<(usize, usize, Word)>,
    /// The keys of those the user put first.
    pub put_first: Vec<(usize, usize)>,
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
    before: Before,
    positions: Vec<Position>,
    // by a run's keys and taps
    known: HashMap<Vec<u32>, Rc<Run>>,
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

    /// Another over the same words.
    pub fn over_the_same(&self) -> Graph {
        Graph { known: self.known.clone(), ..Graph::default() }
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
        if self.known.values().map(|r| r.words.len()).sum::<usize>() > KEPT {
            let typed: HashSet<Vec<u32>> =
                (1..=cells.len()).flat_map(|to| Self::runs(cells, to, longest)).map(run_of).collect();
            self.known.retain(|run, _| typed.contains(run));
        }
        let same = self.cells.iter().zip(cells).take_while(|(a, b)| a == b).count();
        // the shorter first, which the longer go on from
        let runs = (same + 1..=cells.len()).flat_map(|to| Self::runs(cells, to, longest));
        runs.filter(|r| !self.known.contains_key(&run_of(r))).map(<[Cell]>::to_vec).collect()
    }

    pub fn tell(&mut self, cells: &[Cell], run: Run) {
        self.known.insert(run_of(cells), Rc::new(run));
    }

    /// Reads [cells] after [before], no word of more than [longest] keys.
    pub fn read(
        &mut self,
        cells: Vec<Cell>,
        before: Before,
        longest: usize,
        scorer: &impl WordScorer,
        text_of: TextOf,
    ) {
        if self.before != before {
            self.positions.clear();
        }
        let same = self.cells.iter().zip(&cells).take_while(|(a, b)| a == b).count();
        self.positions.truncate(same + 1);
        (self.cells, self.before) = (cells, before);
        for to in self.positions.len()..=self.cells.len() {
            let position = if to == 0 { Position::default() } else { self.after(to, longest, scorer, text_of) };
            self.positions.push(position);
        }
    }

    fn after(&self, to: usize, longest: usize, scorer: &impl WordScorer, text_of: TextOf) -> Position {
        let mut runs: Vec<Rc<Run>> = Vec::with_capacity(longest);
        if let Some((from, end, word)) = &self.cells[to - 1].chosen {
            // nothing ends within it
            if *end == to {
                runs.resize(to - from, Rc::default());
                runs[to - from - 1] = Rc::new(Run { words: vec![word.clone()], ..Run::default() });
            }
        } else {
            let known = |run| self.known.get(&run_of(run)).cloned().unwrap_or_default();
            runs.extend(Self::runs(&self.cells, to, longest).map(known));
        }
        let mut sequences = self.joined(to, &runs, scorer);
        self.put_first(to, &runs, &mut sequences, scorer, text_of);
        let context = |s: &Sequence| {
            let context = scorer.context(s.words.0, s.words.1);
            (context, scorer.trigrams(context))
        };
        let contexts = sequences.iter().map(context).collect();
        Position { runs, sequences, contexts }
    }

    fn joined(&self, to: usize, runs: &[Rc<Run>], scorer: &impl WordScorer) -> Vec<Sequence> {
        let mut best: Vec<Sequence> = Vec::with_capacity(BEAM + 1);
        let mut scores = Vec::new();
        for (k, run) in runs.iter().enumerate().filter(|(_, r)| !r.words.is_empty()) {
            let from = to - k - 1;
            let before = self.sequences(from, scorer);
            // a word scores the same after all that leave the same context, and the scorer is what takes the time
            scores.clear();
            scores.resize(before.len() * run.words.len(), None);
            for (back, &(score, last, context)) in before.iter().enumerate() {
                let same = before.iter().position(|b| (b.1.1, b.2.0) == (last.1, context.0)).unwrap_or(back);
                let scores = &mut scores[same * run.words.len()..];
                if let Some(word) = run.always {
                    // worth what the likeliest there is: the keys are parted here as often as they were
                    let score = score + most(run, scorer, last, context);
                    let words = run.words[word].after(last);
                    put(&mut best, Sequence { score, words, from, back, word, put_first: true });
                    continue;
                }
                for (word, w) in run.words.iter().enumerate() {
                    // no word's own score is above 0
                    if best.len() == BEAM && score + w.extra <= best[BEAM - 1].score {
                        continue;
                    }
                    let score = score + *scores[word].get_or_insert_with(|| w.score_after(scorer, last, context));
                    if best.len() == BEAM && score <= best[BEAM - 1].score {
                        continue;
                    }
                    put(&mut best, Sequence { score, words: w.after(last), from, back, word, put_first: false });
                }
            }
        }
        best
    }

    // the words the user put first after the word before them, ahead of [best]
    fn put_first(
        &self,
        to: usize,
        runs: &[Rc<Run>],
        best: &mut Vec<Sequence>,
        scorer: &impl WordScorer,
        text_of: TextOf,
    ) {
        let parted = best.first().map(|b| b.from);
        for (k, run) in runs.iter().enumerate().filter(|(_, r)| !r.after.is_empty()) {
            let from = to - k - 1;
            for (back, (score, last, context)) in self.sequences(from, scorer).into_iter().enumerate() {
                let before = if from == 0 { self.before.text.clone() } else { text_of(self.word(from, back)) };
                let Some(&(_, word, sure)) = run.after.iter().find(|a| a.0 == before) else { continue };
                if !sure && parted == Some(from) {
                    continue;
                }
                let w = &run.words[word];
                let score = score
                    + if sure {
                        // before every other word of these keys, whatever they score
                        most(run, scorer, last, context) + PUT_FIRST
                    } else {
                        w.score_after(scorer, last, context) + PUT_FIRST_ONCE
                    };
                best.retain(|b| (b.from, b.back, b.word) != (from, back, word));
                put(best, Sequence { score, words: w.after(last), from, back, word, put_first: true });
            }
        }
    }

    // the last word of the [nth] sequence up to [to]
    fn word(&self, to: usize, nth: usize) -> &Word {
        let p = &self.positions[to];
        let s = &p.sequences[nth];
        &p.runs[to - s.from - 1].words[s.word]
    }

    // the sequences up to [at]: before the first key, the words before
    fn sequences(&self, at: usize, scorer: &impl WordScorer) -> Vec<(f32, (i32, i32), Context)> {
        if at == 0 {
            let context = scorer.context(self.before.words.0, self.before.words.1);
            return vec![(0.0, self.before.words, (context, scorer.trigrams(context)))];
        }
        let p = &self.positions[at];
        p.sequences.iter().zip(&p.contexts).map(|(s, &c)| (s.score, s.words, c)).collect()
    }

    // the [last]th sequence up to [to]
    fn reading(&self, mut to: usize, mut last: usize) -> Reading {
        let score = if to == 0 { 0.0 } else { self.positions[to].sequences[last].score };
        let mut reading = Reading { score, ..Reading::default() };
        while to > 0 {
            let s = &self.positions[to].sequences[last];
            reading.words.push((s.from, to, self.word(to, last).clone()));
            if s.put_first {
                reading.put_first.push((s.from, to));
            }
            (to, last) = (s.from, s.back);
        }
        reading.words.reverse();
        reading
    }

    /// Up to [limit] sentences of the first [to] keys, each text once, best first.
    pub fn readings(&self, to: usize, limit: usize, table: &TableDictionary) -> Vec<Reading> {
        if to == 0 {
            return vec![Reading::default()];
        }
        let mut seen = HashSet::new();
        let read = |i| Some(self.reading(to, i)).filter(|r| seen.insert(r.text(table)));
        (0..self.positions[to].sequences.len()).filter_map(read).take(limit).collect()
    }

    /// The words after the best sentence of the first [at] keys, as the scorer takes them.
    pub fn last_words(&self, at: usize) -> (i32, i32) {
        if at == 0 {
            return self.before.words;
        }
        self.positions[at].sequences.first().map_or((NO_WORD, NO_WORD), |s| s.words)
    }

    /// The words of the keys [from] to [to].
    pub fn words_at(&self, from: usize, to: usize) -> &[Word] {
        self.positions[to].runs.get(to - from - 1).map_or(&[], |r| &r.words)
    }

    /// Of [words_at](Self::words_at), the one the user put first after the best sentence of the first [from] keys.
    pub fn first_at(&self, from: usize, to: usize, text_of: TextOf) -> Option<usize> {
        let run = self.positions[to].runs.get(to - from - 1)?;
        let before = match from {
            0 => self.before.text.clone(),
            _ if self.positions[from].sequences.is_empty() => Text::new(),
            _ => text_of(self.word(from, 0)),
        };
        run.after.iter().find(|a| a.2 && a.0 == before).map(|a| a.1).or(run.always)
    }

    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }
}

// what the likeliest of [run] scores after [last]
fn most(run: &Run, scorer: &impl WordScorer, last: (i32, i32), context: Context) -> f32 {
    run.words.iter().map(|w| w.score_after(scorer, last, context)).fold(f32::NEG_INFINITY, f32::max)
}

// [s] at its place among the best
fn put(best: &mut Vec<Sequence>, s: Sequence) {
    let at = best.partition_point(|b| b.score >= s.score);
    best.insert(at, s);
    best.truncate(BEAM);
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
            graph.tell(&run, Run { words: words.get(&keys).cloned().unwrap_or_default(), ..Run::default() });
        }
        let before = Before { words: (NO_WORD, 1), text: Text::new() };
        graph.read(cells.to_vec(), before, LONGEST, scorer, &|_| Text::new());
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

    #[test]
    fn past_what_is_kept_a_key_put_in_looks_up_the_runs_it_is_in_alone() {
        let mut d = Dice(1);
        let mut graph = Graph::default();
        let keys = |keys: &[u16]| keys.iter().map(|&k| cell(k)).collect::<Vec<_>>();
        let many = vec![word(&mut d, &[1], 100); KEPT / 8];
        for typed in [keys(&[1, 2, 3, 4, 5, 6]), keys(&[1, 9, 2, 3, 4, 5, 6])] {
            for run in graph.unknown(&typed, LONGEST) {
                assert!(typed.len() == 6 || run.iter().any(|c| c.key == 9), "{run:?}");
                graph.tell(&run, Run { words: many.clone(), ..Run::default() });
            }
        }
        // what is typed no more goes
        graph.unknown(&keys(&[1, 2]), LONGEST);
        assert_eq!(graph.known.len(), 2);
    }
}
