// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{CharReadings, Decoding, HandwritingDecoder, InkReading, Memory, Sentence, last_character};
use crate::data::{ModelScorer, NO_WORD, PinyinData, WordIndex};
use crate::lattice::{
    self, CoarseWords, ModelScores, PREDICTOR_USER_WEIGHT, Predictor, TextWords, WordScorer, previous,
};
use crate::learn::habit_ranker::{self, Item, Tier};
use crate::learn::habits::rank_view;
use crate::learn::imported::spelled;
use crate::learn::keyed_rows::{self, HANDWRITING_KEYS, Pick};
use crate::learn::record::kinds;
use crate::learn::{Code, Commit, Habits, Row, Word, Words};
use crate::rerank::SentencePicker;
use crate::session::field_journal::Record;
use crate::session::offer_rules;
use crate::session::predictions::{ModelWords, Parts, Predictions};
use crate::session::retype::{Keyed, Match, Retype};
use crate::session::{
    Action, Choice, CommitJournal, FieldJournal, Offer, Offers, Pager, Session, Snapshot, UserSide, Why,
};
use crate::text::{Text, u16s};
use crate::user::scorer::DEFAULT_WEIGHT;
use crate::user::{Entry, UserModel, UserScorer};
use std::collections::{HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;

/// `HandwritingSession.DEFAULT_PAGE_SIZE`.
pub const DEFAULT_PAGE_SIZE: usize = 5;
/// `HandwritingSession.NO_PIECE`.
pub const NO_PIECE: i32 = -1;

/// A text held back (生僻字屏蔽): the decoder's `held`, shared with each decoder made.
pub type HeldText<'d> = Rc<dyn Fn(&[u16]) -> bool + 'd>;

/// Blocks an entry (`block`), given the user's model when the session holds it.
pub type Block<'d> = Box<dyn FnMut(Option<&mut UserModel<'d>>, &Entry) + 'd>;

/// Told a text the user forgot (`forgotten`).
pub type Forgotten<'d> = Box<dyn FnMut(&[u16]) + 'd>;

/// Traditional to simplified (`simplify`).
pub type Simplify<'d> = Box<dyn Fn(&[u16]) -> Text + 'd>;

/// The parts a [HandwritingSession] reads, the Kotlin constructor's: [decoder] off is its null decoder (each
/// position's first reading taken as it is), [prediction] off its null predictor.
pub struct HandwritingParts<'d> {
    pub data: &'d PinyinData<'d>,
    pub index: &'d WordIndex<'d, 'd>,
    pub decoder: bool,
    /// The decoder's and the predictor's: one table, the engine's where it has one (Kotlin's `charSyllables`).
    pub char_readings: Rc<CharReadings>,
    pub coarse: CoarseWords,
    pub held: HeldText<'d>,
    pub page_size: usize,
    pub prediction: bool,
    pub reranker: Option<Box<dyn SentencePicker + 'd>>,
    pub block: Option<Block<'d>>,
    pub forgotten: Forgotten<'d>,
    pub ended: i32,
    pub habits: Arc<dyn Habits>,
    /// Traditional to simplified, to compare the field's text with what was put in (繁体 output).
    pub simplify: Simplify<'d>,
}

impl<'d> HandwritingParts<'d> {
    /// The Kotlin constructor's defaults over a decoder of [data].
    pub fn new(data: &'d PinyinData<'d>, index: &'d WordIndex<'d, 'd>) -> Self {
        Self::with_readings(data, index, Rc::new(super::char_readings_of(&data.dictionary, &data.vocabulary)))
    }

    /// [new](Self::new) over a table of [char_readings] already made, as an engine shares one.
    pub fn with_readings(
        data: &'d PinyinData<'d>,
        index: &'d WordIndex<'d, 'd>,
        char_readings: Rc<CharReadings>,
    ) -> Self {
        HandwritingParts {
            data,
            index,
            decoder: true,
            char_readings,
            coarse: CoarseWords::default(),
            held: Rc::new(|_| false),
            page_size: DEFAULT_PAGE_SIZE,
            prediction: false,
            reranker: None,
            block: None,
            forgotten: Box::new(|_| {}),
            ended: NO_PIECE,
            habits: Arc::new(crate::learn::Off),
            simplify: Box::new(|t| t.to_vec()),
        }
    }
}

/// `Offered`: a piece's reading as the pad handed it over.
struct Offered {
    reading: Option<Rc<InkReading>>,
    piece: i32,
}

/// `Written`.
struct Written {
    piece: i32,
    reading: Rc<InkReading>,
}

/// A ranked sentence's tier and uses (`HabitRanker.Ranked`).
#[derive(Clone, Copy)]
struct Rank {
    tier: Tier,
    uses: i32,
}

/// `HandwritingSession`: handwriting written a character at a time and read as a sentence: the best sentence is the
/// preedit, candidates are what the last character may be, each as the best sentence ending with it. Readings are
/// per piece, numbered upwards: a reading for an existing piece replaces it, a later piece's adds a character, and
/// one for a piece already [ended](Self::ended) is dropped. While learning, a sentence put in is learned into the
/// habits: each character under its ink's first three readings, the whole sentence by text for 联想 only.
pub struct HandwritingSession<'d> {
    p: HandwritingParts<'d>,
    pub user: Option<UserSide<'d>>,
    words: ModelWords<'d>,
    memory: Option<Memory>,
    predictor_after: Text,
    offered: VecDeque<Offered>,
    written: Vec<Written>,
    sentences: Vec<Sentence>,
    ranks: Vec<Rank>,
    ranked_under: Option<Code>,
    predictions: Predictions,
    pager: Pager,
    // keyed by record: seqs are reissued after an undo
    inked: Vec<(Commit, Vec<HashSet<Text>>)>,
    journal: FieldJournal,
    journal_clears: u64,
    // once the partly retyped commit is deleted too, what it typed is to be retyped
    retyped: Option<(Commit, usize, Commit)>,
    latest: i32,
    ended: i32,
    last_ink: Option<Action>,
    learning: bool,
}

impl<'d> HandwritingSession<'d> {
    pub fn new(p: HandwritingParts<'d>, user: Option<UserSide<'d>>) -> Self {
        let words = TextWords::new(&p.data.model, p.index, ModelScores(&p.data.model));
        let pager = Pager::new(p.page_size as i32);
        let memory = p.decoder.then(Memory::default);
        let ended = p.ended;
        HandwritingSession {
            p,
            user,
            words,
            memory,
            predictor_after: Text::new(),
            offered: VecDeque::new(),
            written: Vec::new(),
            sentences: Vec::new(),
            ranks: Vec::new(),
            ranked_under: None,
            predictions: Predictions::default(),
            pager,
            inked: Vec::new(),
            journal: FieldJournal::default(),
            journal_clears: 0,
            retyped: None,
            latest: NO_PIECE,
            ended,
            last_ink: None,
            learning: true,
        }
    }

    /// `ended`: the latest piece ended other than by a later piece's reading; its readings still to come are dropped.
    pub fn ended(&self) -> i32 {
        self.ended
    }

    /// `latestPiece`: a replacement session starts with this as its ended, the pad keeping its numbering.
    pub fn latest_piece(&self) -> i32 {
        let offered = self.offered.iter().map(|o| o.piece).max().unwrap_or(NO_PIECE);
        self.ended.max(self.latest).max(offered)
    }

    /// `hold`: [piece]'s reading kept for the next Ink action.
    pub fn hold(&mut self, piece: i32, reading: Option<&InkReading>) {
        self.offered.push_back(Offered { reading: reading.map(|r| Rc::new(r.clone())), piece });
    }

    /// `drop`: [ink] written over the keys while another input is typed (InkOver): taken and ended.
    pub fn drop_ink(&mut self, ink: &Action) {
        self.last_ink = Some(ink.clone());
        if let Action::Ink { piece, .. } = ink {
            self.ended = self.ended.max(*piece);
        }
    }

    /// `took`: whether [ink] was the last ink taken; by value, the Kotlin one by identity.
    pub fn took(&self, ink: &Action) -> bool {
        self.last_ink.as_ref() == Some(ink)
    }

    fn model(&self) -> Option<&UserModel<'d>> {
        self.user.as_ref().map(|u| &u.model)
    }

    // the learning record's changes reach the model now, as the Kotlin log's listener applies them at once
    fn sync(&mut self) {
        if let Some(u) = self.user.as_mut() {
            u.sync();
        }
    }

    // the journal's clears, as the Kotlin one's `cleared` hook: what was inked goes with them
    fn journaled<T>(&mut self, f: impl FnOnce(&mut FieldJournal, &Record) -> T) -> T {
        let record = Record { habits: self.p.habits.as_ref(), simplify: self.p.simplify.as_ref() };
        let out = f(&mut self.journal, &record);
        if self.journal.clears != self.journal_clears {
            self.journal_clears = self.journal.clears;
            self.inked.clear();
        }
        self.sync();
        out
    }

    /// [f] with the decoder over the parts as they are; None with no decoder.
    fn with_decoder<T>(&mut self, f: impl FnOnce(&mut HandwritingDecoder) -> T) -> Option<T> {
        let memory = self.memory.take()?;
        let data = self.p.data;
        let model = self.user.as_ref().map(|u| &u.model);
        let scorer: Box<dyn WordScorer + '_> = match model {
            Some(m) => Box::new(UserScorer::new(&data.model, m, DEFAULT_WEIGHT)),
            None => Box::new(ModelScorer(&data.model)),
        };
        let held = self.p.held.clone();
        let user = model.map(|m| m as &dyn lattice::UserWords);
        let mut decoder = HandwritingDecoder::new(
            &data.dictionary,
            &data.vocabulary,
            self.p.index,
            scorer.as_ref(),
            &self.p.char_readings,
            user,
            &self.p.coarse,
            Box::new(move |t| held(t)),
        )
        .with_memory(memory);
        let out = f(&mut decoder);
        self.memory = Some(decoder.into_memory());
        Some(out)
    }

    /// [f] with the predictions and their parts; Kotlin's handwriting predictions simplify nothing.
    fn with_predictions<T>(&mut self, f: impl FnOnce(&mut Predictions, &mut Parts) -> T) -> T {
        let data = self.p.data;
        let user = self.user.as_ref().map(|u| &u.model);
        let mut predictor = self.p.prediction.then(|| Predictor {
            model: &data.model,
            vocabulary: &data.vocabulary,
            dictionary: Some(&data.dictionary),
            user,
            user_weight: PREDICTOR_USER_WEIGHT,
            coarse: Some(&self.p.coarse),
            char_readings: &self.p.char_readings,
            after: self.predictor_after.clone(),
        });
        let identity = |t: &[u16]| t.to_vec();
        let mut parts = Parts {
            predictor: predictor.as_mut(),
            words: Some(&self.words),
            user,
            habits: self.p.habits.as_ref(),
            simplify: &identity,
            learning: self.learning,
        };
        let out = f(&mut self.predictions, &mut parts);
        if let Some(p) = predictor {
            self.predictor_after = p.after;
        }
        out
    }

    fn act(&mut self, action: &Action) -> Snapshot {
        match action {
            Action::Ink { piece, reading } => self.show(action, *piece, reading.as_ref()),
            Action::Backspace => {
                if self.written.is_empty() {
                    self.deleted()
                } else {
                    self.take_back()
                }
            }
            Action::Select(i) => {
                let at = self.pager.at(*i);
                if at >= 0 { self.pick(at, true) } else { self.snapshot(Text::new(), !self.written.is_empty()) }
            }
            Action::Pick(i) => self.pick(*i, true),
            Action::NextPage => self.turn(self.pager.page() + 1),
            Action::PreviousPage => self.turn(self.pager.page() - 1),
            Action::CommitRaw => {
                if self.written.is_empty() {
                    self.unoffer(false)
                } else {
                    self.pick(0, false)
                }
            }
            Action::Key { char, .. } => self.key(*char),
            Action::Context(c) => {
                let learning = self.learning;
                self.predictions.learn_from(c.cleared);
                self.predictions.go_on_from(&c.before, learning);
                self.predictions.last_entry = None;
                self.reset()
            }
            Action::Reset => {
                self.predictions.forget_before();
                self.reset()
            }
            Action::Cursor(_) | Action::Tap(_) | Action::Step(_) => self.snapshot(Text::new(), false),
            Action::Forget(i) => self.pressed(*i, Offer::Forget),
            Action::Block(i) => self.pressed(*i, Offer::Block),
            _ => self.snapshot(Text::new(), true),
        }
    }

    fn sentence(&self, index: i32) -> Option<&Sentence> {
        usize::try_from(index).ok().and_then(|i| self.sentences.get(i))
    }

    fn written_offers(&mut self, index: i32) -> Offers {
        let Some(text) = self.sentence(index).map(|s| last_character(&s.text).to_vec()) else { return Offers::NONE };
        let habits = self.p.habits.clone();
        let has_block = self.p.block.is_some();
        let learning = self.learning;
        offer_rules::offers(
            learning,
            || habits.knows(&text),
            || false,
            || false,
            || has_block && self.with_decoder(|d| d.alone(&text)).flatten().is_some(),
            false,
        )
    }

    fn show(&mut self, ink: &Action, piece: i32, reading: Option<&InkReading>) -> Snapshot {
        self.last_ink = Some(ink.clone());
        self.hold(piece, reading);
        let mut changed = false;
        while let Some(o) = self.offered.pop_front() {
            let Some(reading) = o.reading.clone() else { continue };
            changed = self.take(&o, reading) || changed;
        }
        if changed {
            self.decode();
        }
        self.snapshot(Text::new(), true)
    }

    fn unoffer(&mut self, handled: bool) -> Snapshot {
        self.predictions.unoffer();
        self.pager.reset();
        self.snapshot(Text::new(), handled)
    }

    // what the app deletes is no longer context, as a table has it
    fn deleted(&mut self) -> Snapshot {
        self.journaled(|j, r| j.backspace(r));
        self.predictions.deleted();
        self.unoffer(false)
    }

    // what is written next continues from the key, not the words before it, as a table's code does
    fn key(&mut self, c: u16) -> Snapshot {
        let mut put = if self.written.is_empty() { self.unoffer(true) } else { self.pick(0, false) };
        // the key goes into the field, not written here; the host passes it on too (passedOn)
        self.journal.unverify();
        self.predictions.wrote(&[c], None, self.learning);
        put.handled = false;
        put
    }

    fn predict(&mut self) {
        self.pager.reset();
        self.with_predictions(|pr, parts| pr.predict(parts));
    }

    fn take(&mut self, o: &Offered, reading: Rc<InkReading>) -> bool {
        self.latest = self.latest.max(o.piece);
        if o.piece <= self.ended {
            return false;
        }
        let at = self.written.iter().position(|w| w.piece == o.piece);
        let empty = reading.texts.is_empty();
        match at {
            Some(at) if empty => {
                self.written.remove(at);
            }
            Some(at) => self.written[at].reading = reading,
            None if self.written.last().is_none_or(|l| o.piece > l.piece) && !empty => {
                self.written.push(Written { piece: o.piece, reading });
            }
            None => return false,
        }
        true
    }

    fn decode(&mut self) {
        self.pager.reset();
        self.predictions.unoffer();
        let decoded = if self.written.is_empty() {
            Decoding { endings: Vec::new(), top: Vec::new() }
        } else if self.memory.is_none() {
            let n = self.written.len();
            let head: Text = self.written[..n - 1].iter().flat_map(|w| w.reading.texts[0].iter().copied()).collect();
            let endings: Vec<Sentence> = self.written[n - 1]
                .reading
                .texts
                .iter()
                .map(|t| Sentence { text: [head.as_slice(), t].concat(), words: None, score: 0.0 })
                .collect();
            let top = endings.iter().take(1).cloned().collect();
            Decoding { endings, top }
        } else {
            let (prev2, prev) = previous(&self.words.last_two(&self.predictions.ranked_after()));
            let positions: Vec<Rc<InkReading>> = self.written.iter().map(|w| w.reading.clone()).collect();
            self.with_decoder(|d| d.decode(&positions, prev2, prev)).expect("a decoder")
        };
        let context = self.predictions.context(self.learning);
        let first = match self.p.reranker.as_mut() {
            Some(r) if self.memory.is_some() => r.pick(&context, &decoded.best(), &decoded.best_scores()),
            _ => 0,
        };
        self.place(decoded, first);
    }

    fn place(&mut self, decoded: Decoding, first: usize) {
        if first == 0 || first >= decoded.top.len() {
            self.sentences = self.by_habit(decoded.endings);
            return;
        }
        let top = decoded.top[first].clone();
        let replaced = decoded.endings.iter().position(|e| last_character(&e.text) == last_character(&top.text));
        let mut read = vec![top];
        read.extend(decoded.endings.into_iter().enumerate().filter(|(i, _)| Some(*i) != replaced).map(|(_, e)| e));
        self.sentences = self.by_habit(read);
    }

    // its first after two corrections in a row, then by uses, then as read; no pin
    fn by_habit(&mut self, read: Vec<Sentence>) -> Vec<Sentence> {
        self.ranks.clear();
        self.ranked_under = None;
        let h = self.p.habits.clone();
        let last = self.read_written().last().map(|w| w.reading.clone());
        let Some(last) = last.filter(|_| h.learns() && !read.is_empty()) else { return read };
        let code = Code::new(u16s(kinds::HANDWRITING), keyed_rows::handwriting(&last.texts, HANDWRITING_KEYS));
        let items: Vec<Item<usize>> = read
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let mut item = Item::new(i, Words::of(last_character(&s.text).to_vec(), Text::new()));
                item.single = true;
                item
            })
            .collect();
        let view = rank_view(h.as_ref(), false, false, false);
        let ranked = habit_ranker::rank(&items, &code, &[], &view, false, false);
        self.ranks = ranked.iter().map(|r| Rank { tier: r.tier, uses: r.uses }).collect();
        let order: Vec<usize> = ranked.iter().map(|r| *r.value()).collect();
        self.ranked_under = Some(code);
        let mut read: Vec<Option<Sentence>> = read.into_iter().map(Some).collect();
        order.into_iter().map(|i| read[i].take().expect("ranked once")).collect()
    }

    // a fully held-back position (生僻字屏蔽) is as if unwritten, so no habit is kept under its ink
    fn read_written(&self) -> Vec<&Written> {
        if self.memory.is_none() {
            return self.written.iter().collect();
        }
        let held = &self.p.held;
        self.written.iter().filter(|w| w.reading.texts.iter().any(|t| !held(t))).collect()
    }

    fn shown(&self) -> Vec<Text> {
        if self.written.is_empty() {
            self.predictions.offered.iter().map(|c| u16s(&c.text)).collect()
        } else {
            self.sentences.iter().map(|s| last_character(&s.text).to_vec()).collect()
        }
    }

    fn pick(&mut self, index: i32, offer: bool) -> Snapshot {
        if self.written.is_empty() {
            return self.pick_prediction(index);
        }
        let Some(sentence) = self.sentence(index).cloned() else { return self.snapshot(Text::new(), true) };
        self.learn(&sentence, index);
        let entry = sentence.words.as_ref().and_then(|w| w.last()).map(user_entry);
        self.predictions.wrote(&sentence.text, entry, self.learning);
        self.ended = self.ended.max(self.written.last().expect("written").piece);
        self.written.clear();
        self.sentences.clear();
        if offer {
            self.predict();
        } else {
            self.pager.reset();
        }
        self.snapshot(sentence.text, true)
    }

    fn learn(&mut self, sentence: &Sentence, index: i32) {
        let learning = self.learning;
        if !learning || !self.p.habits.learns() {
            return self.journaled(|j, r| j.committed(r, &sentence.text, None, learning, None));
        }
        let chars = split(&sentence.text);
        let first = self.sentences.first().map(|s| last_character(&s.text).to_vec()).unwrap_or_default();
        let inks: Vec<Rc<InkReading>> = self.read_written().iter().map(|w| w.reading.clone()).collect();
        let each = chars.len() == inks.len();
        let from = if each { 0 } else { inks.len() - 1 };
        let picks: Vec<Pick> = (from..inks.len())
            .map(|i| {
                let keys = keyed_rows::handwriting(&inks[i].texts, HANDWRITING_KEYS);
                let last = i == inks.len() - 1;
                let text = if last { last_character(&sentence.text).to_vec() } else { chars[i].clone() };
                let how = if last && index > 0 { Row::HOW_PICKED } else { Row::HOW_FIRST };
                let shown = if last { first.clone() } else { text.clone() };
                Pick { keys, text, how, shown, own: false, prev: Text::new() }
            })
            .collect();
        // each word at its dictionary-likeliest reading, so a non-word sentence put in twice becomes the user's word;
        // counted by text alone, never for pinyin's order
        let whole: Vec<Word> = match &sentence.words {
            Some(read) => read.iter().map(|e| Word::new(e.text.clone(), spelled(&e.syllables))).collect(),
            None => vec![Word::new(sentence.text.clone(), Text::new())],
        };
        let origin = sentence.words.as_ref().map_or(Row::DICTIONARY, |read| self.origin(&sentence.text, read));
        let before = self.with_predictions(|pr, parts| pr.word_before(parts));
        let rows = keyed_rows::of(&u16s(kinds::HANDWRITING), &picks, &whole, &before, origin);
        let deleted = self.journaled(|j, r| j.pending(r));
        let again = self.retype(&deleted, each, &chars, &rows);
        let mut all = rows;
        all.extend(again.iter().flat_map(|a| a.matched.rows.iter().cloned()));
        let commit = self.p.habits.record(all, &[]);
        self.sync();
        self.retyped = match (&again, &commit) {
            (Some(a), Some(c)) if a.skip > 0 => Some((deleted[a.matched.typed_again].clone(), a.skip, c.clone())),
            _ => None,
        };
        if let Some(c) = commit.as_ref().filter(|_| each) {
            let sets = inks.iter().map(|r| r.texts.iter().cloned().collect()).collect();
            self.inked.push((c.clone(), sets));
            while self.inked.len() > CommitJournal::KEPT {
                self.inked.remove(0);
            }
        }
        let matched: Option<Match> = again.map(|a| a.matched);
        self.journaled(|j, r| j.committed(r, &sentence.text, commit, learning, matched.as_ref()));
    }

    fn retype(&self, deleted: &[Commit], each: bool, chars: &[Text], rows: &[Row]) -> Option<Keyed> {
        if deleted.is_empty() {
            return None;
        }
        if !each {
            return Some(Keyed::default());
        }
        let skip = match &self.retyped {
            Some((first, skip, third)) if *first == deleted[0] && !deleted.contains(third) => *skip,
            _ => 0,
        };
        let inked = &self.inked;
        let of = |d: &Commit| inked.iter().find(|(c, _)| c == d).map(|(_, s)| s);
        let written_by = |d: &Commit| of(d).map_or(0, |s| s.len());
        let in_candidates =
            |d: &Commit, k: usize, text: &[u16]| of(d).and_then(|s| s.get(k)).is_some_and(|s| s.contains(text));
        Some(Retype::match_keyed(deleted, skip, chars, rows, &in_candidates, &written_by))
    }

    fn origin(&self, text: &[u16], read: &[super::Entry]) -> i32 {
        let syllables: Vec<i32> = read.iter().flat_map(|e| e.syllables.iter().copied()).collect();
        let entry = Entry { text: text.to_vec(), syllables };
        let known = self.model().map_or(Row::NONE, |m| m.origin(&entry));
        if known == Row::NONE && self.words.id(text) != NO_WORD { Row::DICTIONARY } else { known }
    }

    fn pick_prediction(&mut self, index: i32) -> Snapshot {
        let Some(text) = self.with_predictions(|pr, parts| pr.pick(parts, index)) else {
            let handled = !self.predictions.offered.is_empty();
            return self.snapshot(Text::new(), handled);
        };
        // the pick's counts reach the model only now: offered again over the counts the Kotlin one offered with
        self.sync();
        self.with_predictions(|pr, parts| pr.predict(parts));
        let (learning, picked) = (self.learning, self.predictions.picked.clone());
        self.journaled(|j, r| j.committed(r, &text, picked, learning, None));
        self.pager.reset();
        self.snapshot(text, true)
    }

    fn pressed(&mut self, index: i32, offer: Offer) -> Snapshot {
        if self.written.is_empty() {
            if self.press_prediction(index, offer) {
                self.pager.reset();
            }
            return self.snapshot(Text::new(), true);
        }
        if !self.written_offers(index).has(offer) {
            return self.snapshot(Text::new(), true);
        }
        let text = last_character(&self.sentences[index as usize].text).to_vec();
        if offer == Offer::Forget {
            (self.p.forgotten)(&text);
            self.sync();
        } else if let Some(Some(e)) = self.with_decoder(|d| d.alone(&text)) {
            self.block(&user_entry(&e));
        }
        self.with_decoder(|d| d.forget_search());
        self.decode();
        self.snapshot(Text::new(), true)
    }

    fn block(&mut self, e: &Entry) {
        if let Some(block) = self.p.block.as_mut() {
            block(self.user.as_mut().map(|u| &mut u.model), e);
        }
    }

    // the forget or block reaches the model after the press: offered again as the Kotlin one offers after it
    fn press_prediction(&mut self, index: i32, offer: Offer) -> bool {
        let has_block = self.p.block.is_some();
        let mut forgot: Option<Text> = None;
        let mut blocked: Option<Entry> = None;
        let pressed = self.with_predictions(|pr, parts| {
            let mut forgotten = |t: &[u16]| forgot = Some(t.to_vec());
            let mut block = |e: &Entry| blocked = Some(e.clone());
            let block: Option<&mut dyn FnMut(&Entry)> = if has_block { Some(&mut block) } else { None };
            pr.press(parts, index, offer, &|_| true, &mut forgotten, block)
        });
        if let Some(t) = forgot {
            (self.p.forgotten)(&t);
        }
        if let Some(e) = blocked {
            self.block(&e);
        }
        if pressed {
            self.sync();
            self.with_predictions(|pr, parts| pr.predict(parts));
        }
        pressed
    }

    fn take_back(&mut self) -> Snapshot {
        let gone = self.written.pop().expect("written");
        self.ended = self.ended.max(gone.piece);
        self.decode();
        self.snapshot(Text::new(), true)
    }

    fn reset(&mut self) -> Snapshot {
        let offered = self.offered.iter().map(|o| o.piece).max().unwrap_or(NO_PIECE);
        self.latest = self.latest.max(offered);
        self.offered.clear();
        self.ended = self.ended.max(self.latest);
        self.written.clear();
        self.sentences.clear();
        self.predictions.unoffer();
        self.pager.reset();
        self.snapshot(Text::new(), true)
    }

    fn turn(&mut self, to: i32) -> Snapshot {
        let n = self.shown().len() as i32;
        self.pager.turn(to, n);
        self.snapshot(Text::new(), true)
    }

    fn snapshot(&self, commit: Text, handled: bool) -> Snapshot {
        let all = self.shown();
        let predicting = self.written.is_empty() && !self.predictions.offered.is_empty();
        let preedit = if self.written.is_empty() {
            Text::new()
        } else {
            self.sentences.first().map(|s| s.text.clone()).unwrap_or_default()
        };
        let n = all.len() as i32;
        let mut s = Snapshot::new(
            commit,
            preedit,
            self.pager.of(&all).to_vec(),
            self.pager.page(),
            self.pager.has_previous(),
            self.pager.has_next(n),
            handled,
            predicting,
        );
        s.actionable = predicting || !self.written.is_empty();
        s.total = n;
        s.first = self.pager.from();
        s
    }
}

fn user_entry(e: &super::Entry) -> Entry {
    Entry { text: e.text.clone(), syllables: e.syllables.clone() }
}

// the text's code points, a string each (`PhraseRules.codePoints`)
fn split(text: &[u16]) -> Vec<Text> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let pair = (0xD800..0xDC00).contains(&text[i]) && i + 1 < text.len() && (0xDC00..0xE000).contains(&text[i + 1]);
        let n = if pair { 2 } else { 1 };
        out.push(text[i..i + n].to_vec());
        i += n;
    }
    out
}

impl Session for HandwritingSession<'_> {
    fn apply(&mut self, action: &Action) -> Snapshot {
        let learning = self.learning;
        self.journaled(|j, r| j.before(r, action, learning));
        if *action == Action::DropPredictions && self.written.is_empty() {
            self.unoffer(true)
        } else {
            self.act(action)
        }
    }

    fn reads(&self, _c: u16) -> bool {
        false
    }

    fn learning(&self) -> bool {
        self.learning
    }

    fn set_learning(&mut self, on: bool) {
        self.learning = on;
    }

    fn candidates(&mut self, from: i32, count: i32) -> Vec<Choice> {
        let all = self.shown();
        let n = all.len() as i32;
        let (a, b) = (from.min(n).max(0) as usize, from.wrapping_add(count).min(n).max(0) as usize);
        all[a..b.max(a)].iter().map(|t| Choice { text: t.clone(), ..Choice::default() }).collect()
    }

    fn offers(&mut self, index: i32) -> Offers {
        if !self.written.is_empty() {
            return self.written_offers(index);
        }
        let blocks = self.p.block.is_some();
        self.with_predictions(|pr, parts| pr.offers(parts, index, blocks, &|_| true))
    }

    fn why(&mut self, index: i32) -> Option<Why> {
        if self.written.is_empty() {
            return self.predictions.why(self.p.prediction, index);
        }
        let r = usize::try_from(index).ok().and_then(|i| self.ranks.get(i))?;
        Some(Why { tier: Some(r.tier), uses: r.uses, code: self.ranked_under.clone(), ..Why::default() })
    }

    fn looked_up(&mut self, index: i32) -> Option<Text> {
        if self.written.is_empty() {
            return None;
        }
        let text = &self.sentence(index)?.text;
        Some(text[..text.len() - last_character(text).len()].to_vec())
    }

    fn reread(&mut self) -> Option<Snapshot> {
        // the undo may have unblocked a character the cached search left out
        self.with_decoder(|d| d.forget_search());
        if self.written.is_empty() {
            self.predict();
        } else {
            self.decode();
        }
        Some(self.snapshot(Text::new(), true))
    }

    fn rereads(&self) -> bool {
        true
    }

    fn passed_on(&mut self) {
        self.journaled(|j, r| j.passed_on(r));
        self.predictions.forget_before();
    }

    fn before_cursor(&self) -> Text {
        self.predictions.before.clone()
    }

    fn rank_after(&mut self, before: &[u16]) {
        let learning = self.learning;
        self.predictions.rank_after(before, learning);
    }
}
