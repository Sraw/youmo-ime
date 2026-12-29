// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::prediction_order::{self, Offer, Rank};
use super::{ById, Cand, Offer as Pressed, Offers, Pager, Why, offer_rules};
use crate::data::NO_WORD;
use crate::lattice::{MAX_WORD, ModelScores, Predictor, TextWords, previous, spaces_as_commas};
use crate::learn::{Code, Commit, Habits, Row, Word, Words};
use crate::text::{Text, u16s, without_last};
use crate::user::continuations::{Found, tail};
use crate::user::{Entry, UserModel};

/// The model's words of a text (`TextWords` over the model's own scores).
pub type ModelWords<'d> = TextWords<'d, 'd, ModelScores<'d, 'd>>;

/// `WORDS_KEPT`: what is kept of the text before without learning.
pub const WORDS_KEPT: usize = 3 * MAX_WORD;

/// What [Predictions] reads per call: the Kotlin one holds them.
pub struct Parts<'p, 'a, 'd> {
    pub predictor: Option<&'p mut Predictor<'a, 'd>>,
    pub words: Option<&'p ModelWords<'d>>,
    pub user: Option<&'p UserModel<'d>>,
    pub habits: &'p dyn Habits,
    pub simplify: &'p dyn Fn(&[u16]) -> Text,
    pub learning: bool,
}

/// What a long press took away ([Predictions::press]).
pub enum Gone {
    /// A whole phrase, forgotten already.
    Phrase,
    /// A word for the caller to forget.
    Word(Text),
    /// A word for the caller to block.
    Blocked(Entry),
}

/// `Predictions`: 联想 and the text before the cursor it goes on from, shared by the input methods: [offered] in
/// the user's order ([prediction_order]); none without a predictor or while not learning.
#[derive(Default)]
pub struct Predictions {
    pub offered: Vec<Cand>,
    /// The word the offer is filed after.
    pub after: Text,
    ranks: std::collections::HashMap<ById, Rank>,
    phrases: crate::util::LinkedMap<ById, Found>,
    /// [before] scores, but no pair is learned with it: what an app that shows no text was given, or text ending in what
    /// the app typed itself.
    pub cleared: bool,
    pub before: Text,
    /// The start of [before] that was read in the field, not typed here: scored with, no word or part of one to learn after.
    pub read_to: usize,
    pub last_entry: Option<Entry>,
    // the text put in last while [before] ends with it
    written: Text,
    /// The record of the last prediction picked.
    pub picked: Option<Commit>,
}

impl Predictions {
    /// `learnFrom`.
    pub fn learn_from(&mut self, cleared: bool) {
        self.cleared = cleared;
    }

    /// `context`: what a sentence model reads on from: nothing without learning.
    pub fn context(&self, learning: bool) -> Text {
        if learning { self.ranked_after() } else { Text::new() }
    }

    /// The text before as candidates are ranked after it.
    pub fn ranked_after(&self) -> Text {
        spaces_as_commas(&self.before).into_owned()
    }

    /// `goOnFrom`.
    pub fn go_on_from(&mut self, text: &[u16], learning: bool) {
        self.before = kept(text, learning);
        self.read_to = 0;
        self.written.clear();
    }

    /// Of the text [before] was cut from, [told] units long, the first [read_to] were read in the field.
    pub fn read_only(&mut self, told: usize, read_to: usize) {
        self.read_to = read_to.saturating_sub(told - self.before.len());
    }

    /// `wrote`.
    pub fn wrote(&mut self, text: &[u16], entry: Option<Entry>, learning: bool) {
        let mut all = self.before.clone();
        all.extend_from_slice(text);
        self.before = kept(&all, learning);
        self.read_only(all.len(), self.read_to);
        self.last_entry = entry;
        self.written = if learning { text.to_vec() } else { Text::new() };
        self.cleared = false;
    }

    /// [before] as ranked after alone: `Session::rank_after`.
    pub fn rank_after(&mut self, before: &[u16], learning: bool) {
        // a session that kept its text over the key goes on learning after it; what one dropped there is ranked after alone
        self.cleared |= without_last(&self.before) != without_last(&kept(before, learning));
        let read_to = self.read_to;
        self.go_on_from(before, learning);
        self.read_to = read_to.min(self.before.len());
        self.last_entry = None;
    }

    /// `forgetBefore`.
    pub fn forget_before(&mut self) {
        self.before.clear();
        self.read_to = 0;
        self.last_entry = None;
        self.written.clear();
        self.cleared = false;
    }

    /// `deleted`: the app deleted the last character before the cursor.
    pub fn deleted(&mut self) {
        let n = self.before.len();
        let drop = if n >= 2 && (0xDC00..0xE000).contains(&self.before[n - 1]) { 2 } else { 1 };
        self.before.truncate(n.saturating_sub(drop));
        self.read_to = self.read_to.min(self.before.len());
        self.last_entry = None;
        self.written.clear();
    }

    /// `record`: [words] under [code], after the word before, written as one whole commit.
    pub fn record(
        &self,
        p: &Parts,
        code: Code,
        words: Vec<Word>,
        how: u16,
        first: &[u16],
        prev: Text,
    ) -> Option<Commit> {
        if !p.learning || !p.habits.learns() || words.is_empty() {
            return None;
        }
        let w = Words::new(words);
        let corrected = if !first.is_empty() && first != w.text.as_slice() { Row::CORRECTED } else { 0 };
        let row = Row {
            flags: Row::PICK | Row::WHOLE | corrected,
            code,
            prev,
            words: w,
            how,
            origin: Row::DICTIONARY,
            shown: first.to_vec(),
        };
        p.habits.record(vec![row], &[])
    }

    /// `wordBefore`: the word a commit now follows, as 联想 will look it up.
    pub fn word_before(&self, p: &Parts) -> Text {
        if self.cleared {
            return Text::new();
        }
        let (Some(pr), Some(w)) = (p.predictor.as_deref(), p.words) else {
            return self.last_entry.as_ref().map(|e| e.text.clone()).unwrap_or_default();
        };
        let prev = previous(&w.last_two(&(p.simplify)(&self.before[self.read_to..]))).1;
        if prev == NO_WORD { Text::new() } else { pr.text_of(prev) }
    }

    /// `predict`.
    pub fn predict(&mut self, p: &mut Parts) {
        let mut offer = match p.words {
            Some(words) if p.predictor.is_some() && p.learning => {
                let text = (p.simplify)(&self.before);
                let own = (p.simplify)(&self.before[self.read_to..]);
                let mut last = self.word_before(p);
                if last.is_empty() {
                    let written = (p.simplify)(&self.written);
                    if !self.cleared && text.ends_with(&written) {
                        last = written;
                    }
                }
                let continued = self.continued(p, &own, &last);
                let (prev2, prev) = previous(&words.last_two(&spaces_as_commas(&text)));
                let learned_after = previous(&words.last_two(&spaces_as_commas(&own))).1;
                let id_of = id_of(p.user, p.words);
                let predictor = p.predictor.as_deref_mut().expect("predictor");
                prediction_order::offer(
                    predictor,
                    &id_of,
                    p.habits,
                    prev2,
                    prev,
                    learned_after,
                    &mut || NO_WORD,
                    &continued,
                    &last,
                )
            }
            _ => Offer::default(),
        };
        // a word begun in the text read there: offered after, not learned after
        if self.read_to > 0 && !(p.simplify)(&self.before[self.read_to..]).ends_with(&offer.after) {
            offer.after.clear();
        }
        self.show(offer);
    }

    /// `continued`: the rests of whole phrases [text] ends a start of, after [last].
    pub fn continued(&self, p: &Parts, text: &[u16], last: &[u16]) -> Vec<Found> {
        let (Some(u), Some(w)) = (p.user, p.words) else { return Vec::new() };
        if u.continuations.is_empty() || last.is_empty() || !p.learning {
            return Vec::new();
        }
        let tail = tail(text);
        let starts: Vec<i32> = w.boundaries(tail).into_iter().map(|b| b as i32).collect();
        u.continuations_after_default(tail, &starts, last)
    }

    /// `offer`: what may follow [prev] after [prev2] for a session that knows its words by id (pinyin).
    #[allow(clippy::too_many_arguments)]
    pub fn offer(
        &mut self,
        p: &mut Parts,
        prev2: i32,
        prev: i32,
        learned_after: i32,
        tail: &mut dyn FnMut() -> i32,
        continued: &[Found],
        last: &[u16],
    ) {
        let id_of = id_of(p.user, p.words);
        let offer = match p.predictor.as_deref_mut() {
            None => Offer::default(),
            Some(pr) => {
                prediction_order::offer(pr, &id_of, p.habits, prev2, prev, learned_after, tail, continued, last)
            }
        };
        self.show(offer);
    }

    fn show(&mut self, offer: Offer) {
        self.offered = offer.candidates;
        self.ranks = offer.ranks;
        self.after = offer.after;
        self.phrases = offer.phrases;
    }

    /// `phraseOf`.
    pub fn phrase_of(&self, c: &Cand) -> Option<&Found> {
        self.phrases.get(&ById(c.clone()))
    }

    /// `unoffer`: the offer taken away; [last_entry] stays.
    pub fn unoffer(&mut self) {
        self.offered.clear();
    }

    /// `entry`.
    pub fn entry(&self, predictor: Option<&Predictor>, index: i32) -> Option<Entry> {
        self.at(index).and_then(|c| Self::entry_of(predictor, c))
    }

    /// `entryOf`: a one-word prediction's likeliest reading.
    pub fn entry_of(predictor: Option<&Predictor>, c: &Cand) -> Option<Entry> {
        let [w] = c.words[..] else { return None };
        predictor?.reading(w).map(|r| Entry::new(u16s(&c.text), r))
    }

    fn at(&self, index: i32) -> Option<&Cand> {
        usize::try_from(index).ok().and_then(|i| self.offered.get(i))
    }

    /// `pick`: the prediction at [index] put in and recorded. The caller offers what follows ([predict](Self::predict)),
    /// the record in the user's model first where it is to count there.
    pub fn pick(&mut self, p: &Parts, index: i32) -> Option<Text> {
        let c = self.at(index)?.clone();
        let entry = self.entry(p.predictor.as_deref(), index);
        let first = self.offered.first().map(|f| u16s(&f.text)).unwrap_or_default();
        let text = u16s(&c.text);
        self.picked = if self.after.is_empty() {
            None
        } else {
            match self.phrase_of(&c).map(|f| f.whole.clone()) {
                None => self.record(
                    p,
                    prediction_order::code(&self.after),
                    prediction_order::words(&text).list,
                    b'D' as u16,
                    &first,
                    self.after.clone(),
                ),
                Some(_) if !p.learning || !p.habits.learns() => None,
                Some(whole) => {
                    p.habits.record_continued(vec![prediction_order::row(&text, &self.after, &first)], &whole)
                }
            }
        };
        self.wrote(&text, entry, p.learning);
        Some(text)
    }

    /// `offers`: none without learning, as forgetting and blocking record the word.
    pub fn offers(&self, p: &Parts, index: i32, blocks: bool, blockable: &dyn Fn(&[u16]) -> bool) -> Offers {
        let Some(u) = p.user else { return Offers::NONE };
        if !p.learning {
            return Offers::NONE;
        }
        if self.at(index).is_some_and(|c| self.phrase_of(c).is_some()) {
            return Offers::of(Pressed::Forget);
        }
        let Some(c) = self.at(index).filter(|c| c.words.len() == 1) else { return Offers::NONE };
        let text = u16s(&c.text);
        offer_rules::offers(
            true,
            || u.probability(NO_WORD, c.words[0]) > 0.0 || p.habits.knows(&text),
            || false,
            || false,
            || blocks && blockable(&text) && self.entry(p.predictor.as_deref(), index).is_some(),
            false,
        )
    }

    /// `press`: a long press's [offer] on the prediction at [index]; None where it is not offered. The caller forgets or
    /// blocks what it names, then offers anew.
    pub fn press(
        &mut self,
        p: &Parts,
        index: i32,
        offer: Pressed,
        blocks: bool,
        blockable: &dyn Fn(&[u16]) -> bool,
    ) -> Option<Gone> {
        let c = self.at(index)?.clone();
        if !self.offers(p, index, blocks, blockable).has(offer) {
            return None;
        }
        let text = u16s(&c.text);
        // or the next pick would learn it again, as the word before it
        if self.last_entry.as_ref().is_some_and(|e| e.text == text) {
            self.last_entry = None;
        }
        if let Some(f) = self.phrase_of(&c) {
            // a whole phrase: its count alone, here and in the tables
            p.habits.forget_phrase(&f.whole);
            return Some(Gone::Phrase);
        }
        if offer == Pressed::Forget {
            return Some(Gone::Word(text));
        }
        self.entry(p.predictor.as_deref(), index).map(Gone::Blocked)
    }

    /// `why`: the prediction's code: after the word the predictor went on from.
    pub fn why(&self, has_predictor: bool, index: i32) -> Option<Why> {
        if !has_predictor {
            return None;
        }
        let c = self.at(index)?;
        let r = self.ranks.get(&ById(c.clone()));
        let code = Some(prediction_order::code(&self.after));
        Some(match self.phrase_of(c) {
            Some(f) => Why { tier: r.map(|r| r.tier), uses: f.count, code, whole: f.whole.clone(), ..Why::default() },
            None => Why { tier: r.map(|r| r.tier), uses: r.map_or(0, |r| r.uses), code, ..Why::default() },
        })
    }

    /// `reread`.
    pub fn reread(&mut self, p: &mut Parts, pager: &mut Pager) {
        self.predict(p);
        pager.keep(pager.page(), self.offered.len() as i32);
    }
}

fn id_of<'p>(user: Option<&'p UserModel>, words: Option<&'p ModelWords>) -> impl Fn(&[u16]) -> i32 + 'p {
    move |text| match user.and_then(|u| u.ids_of_text(text).first().copied()) {
        Some(id) => id,
        None => words.map_or(NO_WORD, |w| w.id(text)),
    }
}

// as much as a sentence model reads; only the last words where nothing is learned
fn kept(text: &[u16], learning: bool) -> Text {
    if learning {
        return super::pinyin_session::recent_tail(text).to_vec();
    }
    let from = text.len().saturating_sub(WORDS_KEPT);
    let mut out = &text[from..];
    if !out.is_empty() && (0xDC00..0xE000).contains(&out[0]) {
        out = &out[1..];
    }
    out.to_vec()
}
