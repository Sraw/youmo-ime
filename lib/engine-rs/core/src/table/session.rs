// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::dictionary::TableDictionary;
use super::language::TableLanguage;
use super::look_up::{Looked, PinyinLookUp};
use super::merged::Item;
use super::offer_code::table_code;
use super::options::TableOptions;
use super::ranking::{Env, Ranking};
use super::saved::{SavedPhrases, Tapped};
use super::shared::SharedWords;
use super::slips::{SlipCosts, SlipHooks, TableSlips};
use crate::learn::keyed_rows::{self, Pick};
use crate::learn::{Code, Commit, Habits, Off, Row, Word};
use crate::phrase::{EmojiCandidates, Now, PhraseBook};
use crate::pinyin::Touch;
use crate::reading::WordReading;
use crate::session::field_journal::Record;
use crate::session::predictions::Parts;
use crate::session::predictions::Predictions;
use crate::session::table_habit_order::{self as habit_order, Ranks};
use crate::session::table_run_words::{self, Found};
use crate::session::table_word_offers::{Boundaries, TableWordOffers};
use crate::session::{
    Action, BlockScope, Choice, Clock, Context, FieldJournal, Offer, Offers, Pager, Session, Snapshot, Why, offer_rules,
};
use crate::text::{Text, code_point_count, lossy, u16s};
use crate::user::{Entry, UserModel};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

/// A space this soon after a self-commit is swallowed (ms).
const SPACE_TAKEN_MS: i64 = 1000;
/// Predictions shown less than this: a space is a space (ms).
const SPACE_PICK_AFTER_MS: i64 = 300;

/// What a [TableSession] is made of beyond its table (`TableSession`'s constructor): the pinyin session its lookup
/// reads with, the remembered and shared words, the language, the clock, the custom phrases, whether 拼 is on (the
/// engine's, kept across sessions), and what reading a tap as a neighbour key costs.
pub struct TableParts<'d> {
    pub options: TableOptions,
    pub pinyin: Option<Box<dyn Session + 'd>>,
    /// The table's, shared by its sessions.
    pub saved: Rc<SavedPhrases<'d>>,
    pub shared: Rc<dyn SharedWords + 'd>,
    pub language: Option<TableLanguage<'d>>,
    pub clock: Rc<Clock>,
    pub phrases: PhraseBook,
    pub look_up_mode: Rc<Cell<bool>>,
    pub slips: Option<SlipCosts>,
}

/// A table input method (`table/TableSession.kt`: 五笔, 仓颉 ...), ranked as libime does; with autoSelect a lone
/// whole-code candidate commits itself, and a key past the longest code or leading nowhere commits the first shown
/// (顶字). The pinyin key, or every letter while 拼 is on, hands keys to a [PinyinLookUp]. 重码 are ordered by the
/// models with 调频, then by habits; commits are learned under the keys alone.
pub struct TableSession<'d> {
    pub(super) table: Rc<TableDictionary<'d>>,
    pub(super) options: TableOptions,
    pub(super) saved: Rc<SavedPhrases<'d>>,
    pub(super) shared: Rc<dyn SharedWords + 'd>,
    pub(super) language: Option<TableLanguage<'d>>,
    clock: Rc<Clock>,
    pub(super) phrases: PhraseBook,
    look_up_mode: Rc<Cell<bool>>,
    look_up: Option<PinyinLookUp<'d>>,
    slips: Option<TableSlips>,
    input: Text,
    // in a lookup the pinyin's
    cursor: usize,
    ranking: RefCell<Ranking<'d>>,
    pager: Pager,
    pub(super) learning: bool,
    committed_itself_at: Option<i64>,
    pub(super) predictions: Predictions,
    predictor_after: Text,
    journal: FieldJournal,
    words: TableWordOffers,
    remembered: Option<Tapped>,
    // the field's text reads: a tap is checked against it
    reads_field: bool,
    space_taken: bool,
    predictions_at: i64,
    space_picked: bool,
    pub(super) ranked: Ranks,
    self_emoji: Vec<Text>,
    self_committed: Text,
}

fn letter(c: u16) -> bool {
    (b'a' as u16..=b'z' as u16).contains(&c)
}

fn identity(t: &[u16]) -> Text {
    t.to_vec()
}

impl<'d> TableSession<'d> {
    pub fn new(table: Rc<TableDictionary<'d>>, p: TableParts<'d>) -> Self {
        let labels = p.options.selection_keys.clone();
        let mut journal = FieldJournal::default();
        journal.tells = true;
        TableSession {
            table,
            pager: Pager::new(p.options.page_size as i32),
            slips: p.slips.map(|c| TableSlips::new(c, p.options.clone())),
            look_up: p.pinyin.map(|s| PinyinLookUp::new(s, labels)),
            options: p.options,
            saved: p.saved,
            shared: p.shared,
            language: p.language,
            clock: p.clock,
            phrases: p.phrases,
            look_up_mode: p.look_up_mode,
            input: Text::new(),
            cursor: 0,
            ranking: RefCell::new(Ranking::none()),
            learning: true,
            committed_itself_at: None,
            predictions: Predictions::default(),
            predictor_after: Text::new(),
            journal,
            words: TableWordOffers::new(),
            remembered: None,
            reads_field: true,
            space_taken: false,
            predictions_at: 0,
            space_picked: false,
            ranked: Ranks::new(),
            self_emoji: Vec::new(),
            self_committed: Text::new(),
        }
    }

    /// The remembered words.
    pub fn saved(&self) -> &SavedPhrases<'d> {
        &self.saved
    }

    pub(super) fn habits(&self) -> Arc<dyn Habits> {
        match &self.language {
            Some(l) => l.habits.clone(),
            None => Arc::new(Off),
        }
    }

    pub(super) fn keyed(&self, code: &[u16]) -> Code {
        Code::new(self.language.as_ref().map(|l| l.kind.clone()).unwrap_or_default(), code.to_vec())
    }

    fn kind(&self) -> Text {
        self.language.as_ref().map(|l| l.kind.clone()).unwrap_or_default()
    }

    fn uptime(&self) -> i64 {
        self.clock.uptime.get()
    }

    pub(super) fn calendar(&self) -> Now {
        let [y, mo, d, h, mi, s] = self.clock.now.get();
        Now::new(y, mo, d, h, mi, s)
    }

    fn simplify(&self, t: &[u16]) -> Text {
        match &self.language {
            Some(l) => (l.simplify)(t),
            None => t.to_vec(),
        }
    }

    fn env(&self) -> Env<'_, 'd> {
        Env { table: &self.table, shared: &*self.shared, language: self.language.as_ref() }
    }

    // `ranking[i]`
    fn at(&self, i: i32) -> Option<Item> {
        let i = usize::try_from(i).ok()?;
        self.ranking.borrow_mut().get(i, &self.env()).cloned()
    }

    fn looking_up(&self) -> bool {
        self.look_up.as_ref().is_some_and(|l| l.on)
    }

    fn look(&mut self) -> &mut PinyinLookUp<'d> {
        self.look_up.as_mut().expect("a lookup")
    }

    // the journal with the record it writes, the commits it took back told to the offers after
    fn journaled<T>(&mut self, f: impl FnOnce(&mut FieldJournal, &Record) -> T) -> T {
        let h = self.habits();
        let simplify: &dyn Fn(&[u16]) -> Text = match &self.language {
            Some(l) => &*l.simplify,
            None => &identity,
        };
        let out = f(&mut self.journal, &Record { habits: &*h, simplify });
        for c in std::mem::take(&mut self.journal.undone) {
            self.undone(&c);
        }
        out
    }

    // the predictions with what they read, the predictor's last word kept
    fn predicting<T>(&mut self, f: impl FnOnce(&mut Predictions, &mut Parts, &TableLanguageView) -> T) -> T {
        let h = self.habits();
        let lang = self.language.as_ref();
        let simplify: &dyn Fn(&[u16]) -> Text = match lang {
            Some(l) => &*l.simplify,
            None => &identity,
        };
        let view = TableLanguageView { language: lang, shared: &*self.shared };
        let (predictions, after, learning) = (&mut self.predictions, &mut self.predictor_after, self.learning);
        let with = |user: Option<&UserModel<'d>>| {
            let mut pr = lang.and_then(|l| l.predictor.as_ref()).map(|p| p.make(after.clone(), user));
            let out = {
                let mut parts = Parts {
                    predictor: pr.as_mut(),
                    words: lang.map(|l| l.words),
                    user,
                    habits: &*h,
                    simplify,
                    learning,
                };
                f(predictions, &mut parts, &view)
            };
            if let Some(pr) = pr {
                *after = pr.after;
            }
            out
        };
        match lang {
            Some(l) => l.user.with(with),
            None => with(None),
        }
    }

    pub(super) fn word_before(&mut self) -> Text {
        self.predicting(|p, parts, _| p.word_before(parts))
    }

    fn predict_now(&mut self) {
        self.predicting(|p, parts, _| p.predict(parts));
    }

    fn wrote_text(&mut self, text: &[u16], entry: Option<Entry>) {
        let learning = self.learning;
        self.predictions.wrote(text, entry, learning);
    }

    // `wrote`: put in, then journaled
    fn wrote(&mut self, text: &[u16], entry: Option<Entry>, commit: Option<Commit>) {
        self.wrote_text(text, entry);
        let learning = self.learning;
        self.journaled(|j, r| j.committed(r, text, commit, learning, None));
    }

    fn input_empty(&self) -> bool {
        self.input.is_empty()
    }

    pub(super) fn wild(&self) -> bool {
        self.options.matching_key.is_some_and(|w| self.input.contains(&w))
    }
}

/// What 联想 asks of the language and shared words beyond the predictor.
pub(super) struct TableLanguageView<'v, 'd> {
    pub language: Option<&'v TableLanguage<'d>>,
    pub shared: &'v dyn SharedWords,
}

impl TableLanguageView<'_, '_> {
    fn blockable(&self, t: &[u16]) -> bool {
        self.shared.blockable(t)
    }
}

// the offers of words typed a character at a time, and the emoji after a self-commit
impl<'d> TableSession<'d> {
    fn offers_words(&self) -> bool {
        self.options.offer_words && self.learning && self.habits().learns() && self.language.is_some()
    }

    // what the run offers as [action] made [s]
    fn offered(&mut self, action: &Action, s: Snapshot, verified: bool) -> Snapshot {
        if self.space_taken {
            return Snapshot { word_offer: self.words.offer.clone(), ..s };
        }
        if let Action::Context(c) = action {
            self.reads_field = c.said || !c.before.is_empty();
        }
        let composing = !self.input_empty();
        if self.words.followed(action, &s, verified, composing) {
            self.remembered = None;
        }
        if let Some(run) = self.words.ended.take() {
            self.learn_run(&run);
        }
        let due = !s.commit.is_empty()
            && s.preedit.is_empty()
            && s.handled
            && !self.looking_up()
            && self.offers_words()
            && self.reads_field;
        if !due {
            return s;
        }
        Snapshot { word_offer: self.make_offer(), ..s }
    }

    // the run's words learned as if each were picked by its code: the first time the user's (or, the table's, used),
    // then up a place a time
    fn learn_run(&mut self, run: &[Text]) {
        let h = self.habits();
        if !self.learning || !h.learns() || self.table.rules.is_empty() {
            return;
        }
        let Some(l) = self.language.as_ref() else { return };
        let ends = l.words.boundaries(&run.concat());
        for (found, before, after) in table_run_words::found(run, &ends) {
            let (Found::Word(word) | Found::Stretch(word)) = &found;
            if h.buried(word) || self.shared.blocked(word) {
                continue;
            }
            let mine = h.mine_order(word) >= 0;
            if matches!(found, Found::Stretch(_)) && !mine {
                let Some(l) = self.language.as_ref() else { return };
                let log_prob = |t: &[u16]| l.words.log_prob_after(t, &[]);
                let held = !table_run_words::function_edged(word)
                    && table_run_words::cohesive(word, &before, &after, log_prob);
                if !held || !self.saved.staged_seen(word, &before, &after) {
                    continue;
                }
            }
            self.learn_word(word, mine, &before);
        }
    }

    fn learn_word(&mut self, word: &[u16], mine: bool, prev: &[u16]) {
        let table = &*self.table;
        let Some(full) = table.encode(word).filter(|c| c.len() == table.max_length) else { return };
        let listed = (1..=full.len()).map(|n| &full[..n]).find(|c| table.contains(c, word));
        let code = listed.unwrap_or(&full).to_vec();
        let kind = self.kind();
        let Some(l) = self.language.as_ref() else { return };
        if (l.blocked_under)(&Code::new(kind.clone(), code.clone())).contains(word) {
            return;
        }
        let h = self.habits();
        if listed.is_none() && !mine {
            if let Some(reading) = (l.pinyin)(word) {
                h.make_mine(word, &reading);
            }
            return;
        }
        let shown = table.matches(&code, None).into_iter().find(|&i| table.code(i) == code).map(|i| table.text(i));
        let pick = Pick {
            keys: code,
            text: word.to_vec(),
            how: Row::HOW_PICKED,
            shown: shown.unwrap_or_default(),
            own: false,
            prev: prev.to_vec(),
        };
        h.record(keyed_rows::of(&kind, &[pick], &[], prev, Row::DICTIONARY), &[]);
    }

    fn make_offer(&mut self) -> Option<crate::session::WordOffer> {
        let (table, options, saved, shared) = (&*self.table, &self.options, &*self.saved, &*self.shared);
        let language = self.language.as_ref();
        let kind = self.kind();
        let blocked = |code: &[u16], text: &[u16]| {
            let under = language.map(|l| (l.blocked_under)(&Code::new(kind.clone(), code.to_vec())));
            under.is_some_and(|u| u.contains(text)) || shared.blocked(text)
        };
        let code_of = |text: &[u16]| table_code(table, options, saved, &blocked, text);
        let boundaries = language.map(|l| move |t: &[u16]| l.words.boundaries(t));
        let b: Option<Boundaries> = boundaries.as_ref().map(|f| f as Boundaries);
        self.words.offer(b, &mut |t| code_of(t))
    }

    // the offer's word tapped: the characters it was typed as are taken back and it is committed whole
    fn remember(&mut self, id: i32, index: i32, before: &[u16]) -> Snapshot {
        let word = self
            .words
            .offer
            .as_ref()
            .filter(|o| o.id == id)
            .and_then(|o| usize::try_from(index).ok().and_then(|i| o.words.get(i)).cloned());
        self.words.end();
        let idle = self.input_empty() && !self.looking_up();
        let Some(word) = word.filter(|_| self.learning && idle) else { return self.snapshot(Text::new(), true) };
        let n = code_point_count(&word.text);
        let whole = self.journaled(|j, r| j.last_whole(r, n)).map(|w| w.concat());
        if whole != Some(self.simplify(&word.text)) || !before.ends_with(&word.text) {
            return self.snapshot(Text::new(), true);
        }
        let reading = self.language.as_ref().and_then(|l| (l.pinyin)(&word.text));
        let Some(made) = self.saved.remember(&word.code, &word.text, reading.as_deref()) else {
            return self.snapshot(Text::new(), true);
        };
        let learning = self.learning;
        self.predictions.go_on_from(&before[..before.len() - word.text.len()], learning);
        let table = &*self.table;
        let first =
            table.matches(&word.code, None).into_iter().find(|&i| table.code(i) == word.code).map(|i| table.text(i));
        let h = self.habits();
        let commit = if h.learns() {
            let prev = self.word_before();
            let pick = Pick {
                keys: word.code.clone(),
                text: word.text.clone(),
                how: b'B' as u16,
                shown: first.unwrap_or_default(),
                own: false,
                prev: prev.clone(),
            };
            let whole = [Word::new(self.simplify(&word.text), Text::new())];
            h.record(keyed_rows::of(&self.kind(), &[pick], &whole, &prev, Row::DICTIONARY), &[])
        } else {
            None
        };
        self.journaled(|j, r| j.merge(r, n, &word.text, commit.clone()));
        let entry = self.language.as_ref().and_then(|l| l.entry_of(&word.text, true));
        self.wrote_text(&word.text, entry);
        let tapped = Tapped { text: word.text.clone(), code: word.code.clone(), commit, made };
        self.remembered = Some(tapped.clone());
        self.saved.set_tapped(Some(tapped));
        self.predict();
        let s = self.snapshot(word.text.clone(), true);
        Snapshot { delete_before: n as i32, remembered: Some(word), ..s }
    }

    // the notice's 撤销: the word unsaved and its commit taken back, its text left
    fn unremember(&mut self, text: &[u16], code: &[u16]) -> Snapshot {
        let r = self.saved.tapped().filter(|t| t.text == text && t.code == code);
        match &r {
            Some(t) => self.saved.unremember(t),
            None => {
                self.saved.forget(code, text);
            }
        }
        if let Some(c) = r.as_ref().and_then(|r| r.commit.clone()) {
            self.journaled(|j, rec| j.take_back(rec, &c));
        }
        if self.remembered == r {
            self.remembered = None;
        }
        self.saved.set_tapped(None);
        if !self.input_empty() {
            self.update();
        }
        self.snapshot(Text::new(), true)
    }

    // `undone`: the remembered word deleted whole right after: unsaved with its commit
    fn undone(&mut self, commit: &Commit) {
        let Some(r) = self.remembered.take_if(|r| r.commit.as_ref() == Some(commit)) else { return };
        self.saved.unremember(&r);
        if self.saved.tapped().as_ref() == Some(&r) {
            self.saved.set_tapped(None);
        }
    }

    // a self-committed word's emoji are offered first after it
    fn offer_emoji_of(&mut self, word: &[u16]) {
        self.self_emoji = match &self.language {
            Some(l) => EmojiCandidates::pick(&[&lossy(word)], &*l.emoji, &*l.phrases, &*l.symbols, |_| false)
                .iter()
                .map(|e| u16s(e))
                .collect(),
            None => Vec::new(),
        };
        self.self_committed = word.to_vec();
    }

    fn offering(&self) -> bool {
        !self.self_emoji.is_empty() || !self.predictions.offered.is_empty()
    }

    fn offered_texts(&self) -> Vec<Text> {
        let mut out = self.self_emoji.clone();
        out.extend(self.predictions.offered.iter().map(|c| u16s(&c.text)));
        out
    }

    fn pick_offered(&mut self, index: i32) -> Snapshot {
        let n = self.self_emoji.len() as i32;
        if index >= n {
            let Some(text) = self.predicting(|p, parts, _| p.pick(parts, index - n)) else {
                return self.snapshot(Text::new(), true);
            };
            let (picked, learning) = (self.predictions.picked.clone(), self.learning);
            self.journaled(|j, r| j.committed(r, &text, picked, learning, None));
            self.self_emoji.clear();
            self.pager.reset();
            return self.snapshot(text, true);
        }
        let Some(emoji) = usize::try_from(index).ok().map(|i| self.self_emoji[i].clone()) else {
            return self.snapshot(Text::new(), true);
        };
        // the app deletes code points
        let replaced = code_point_count(&self.self_committed) as i32;
        self.self_emoji.clear();
        // replaced by the app: the field is no longer as written
        self.journal.unverify();
        self.predictions.unoffer();
        self.predictions.forget_before();
        self.pager.reset();
        Snapshot { delete_before: replaced, ..self.snapshot(emoji, true) }
    }
}

// 空格上屏联想词
impl<'d> TableSession<'d> {
    // a space now takes the first prediction, unless it follows a self-commit or a space that took one
    fn space_takes(&self) -> bool {
        self.options.space_picks_prediction
            && self.input_empty()
            && !self.looking_up()
            && !self.predictions.offered.is_empty()
            && !self.space_picked
            && self.committed_itself_at.is_none()
    }

    fn space_apply(&mut self, action: &Action) -> Snapshot {
        let was = self.shown_texts();
        let picks_space = matches!(action, Action::Key { char: 0x20, .. }) && self.space_takes();
        let at = self.uptime();
        let s = if picks_space && at - self.predictions_at >= SPACE_PICK_AFTER_MS {
            let learning = self.learning;
            self.journaled(|j, r| j.before(r, action, learning));
            self.committed_itself_at = None;
            let n = self.self_emoji.len() as i32;
            let s = self.pick_offered(n);
            self.space_picked = true;
            s
        } else {
            self.space_picked = false;
            self.acted(action)
        };
        self.new_round(was, at);
        s
    }

    // a tap off the bar that wrote is no space that took a prediction nor a self-commit
    fn tapped(&mut self, s: Snapshot, was: Option<Vec<Text>>) -> Snapshot {
        if !s.commit.is_empty() {
            self.space_picked = false;
            self.committed_itself_at = None;
        }
        let now = self.uptime();
        self.new_round(was, now);
        s
    }

    fn shown_texts(&self) -> Option<Vec<Text>> {
        (self.options.space_picks_prediction && self.offering()).then(|| self.offered_texts())
    }

    fn new_round(&mut self, was: Option<Vec<Text>>, at: i64) {
        if self.options.space_picks_prediction && self.offering() && Some(self.offered_texts()) != was {
            self.predictions_at = at;
        }
    }

    // the bar draws as first what a space takes; in the first 0.3 s a space is still a space, so the mark waits
    fn marked(&self, s: Snapshot) -> Snapshot {
        let shown = self.options.space_picks_prediction && self.input_empty() && !self.predictions.offered.is_empty();
        if !shown {
            return s;
        }
        let takes = self.space_takes();
        let space_picks_in = if takes { (self.predictions_at + SPACE_PICK_AFTER_MS - self.uptime()).max(0) } else { 0 };
        Snapshot {
            space_picks: if takes { self.self_emoji.len() as i32 } else { -1 },
            space_marks: true,
            space_picks_in,
            ..s
        }
    }
}

// acting on keys
impl<'d> TableSession<'d> {
    fn acted(&mut self, action: &Action) -> Snapshot {
        let learning = self.learning;
        self.journaled(|j, r| j.before(r, action, learning));
        let taken = matches!(action, Action::Key { char, .. } if self.takes_space(*char));
        self.space_taken = taken;
        self.committed_itself_at = None;
        if taken {
            return self.snapshot(Text::new(), true);
        }
        if self.offering() {
            let n = self.self_emoji.len() as i32;
            match action {
                Action::Pick(i) => return self.pick_offered(*i),
                Action::Select(i) => {
                    let at = self.pager.at(*i);
                    return if at >= 0 { self.pick_offered(at) } else { self.snapshot(Text::new(), true) };
                }
                Action::NextPage => return self.turn_predictions(self.pager.page() + 1),
                Action::PreviousPage => return self.turn_predictions(self.pager.page() - 1),
                Action::Ink { .. } | Action::Glide { .. } | Action::Stroke(_) => {
                    return self.snapshot(Text::new(), true);
                }
                Action::Forget(i) => {
                    return if *i < n { self.snapshot(Text::new(), true) } else { self.pressed(*i - n, Offer::Forget) };
                }
                Action::Block(i) => {
                    return if *i < n { self.snapshot(Text::new(), true) } else { self.pressed(*i - n, Offer::Block) };
                }
                Action::Pin(_) | Action::Unpin(_) | Action::Demote { .. } => {
                    return self.snapshot(Text::new(), true);
                }
                _ => {
                    self.predictions.unoffer();
                    self.self_emoji.clear();
                    self.pager.reset();
                }
            }
        }
        self.dispatch(action)
    }

    fn takes_space(&self, c: u16) -> bool {
        let Some(at) = self.committed_itself_at else { return false };
        c == 0x20 && self.uptime() - at <= SPACE_TAKEN_MS
    }

    // only [apply] asks the clock, once per key
    fn may_take_space(&self, c: u16) -> bool {
        c == 0x20 && self.committed_itself_at.is_some()
    }

    fn dispatch(&mut self, action: &Action) -> Snapshot {
        if *action == Action::LookUp {
            return self.toggle_look_up();
        }
        if self.looking_up() {
            let code_of = self.code_of_fn();
            let l = self.look_up.as_mut().expect("a lookup").apply(action, &code_of);
            return self.ended(l);
        }
        self.typed_action(action)
    }

    // a lookup's hint: the text's table code as shown
    fn code_of_fn(&self) -> impl Fn(&[u16]) -> Text + 'd {
        let (table, options) = (self.table.clone(), self.options.clone());
        move |t: &[u16]| table.code_of(t).map(|c| options.shown(&c)).unwrap_or_default()
    }

    fn typed_action(&mut self, action: &Action) -> Snapshot {
        let empty = Text::new();
        match action {
            Action::Key { char, glided, touch, .. } => self.type_key(*char, *glided, touch.as_ref()),
            Action::Backspace => self.backspace(),
            Action::Select(i) => self.select(*i),
            Action::Pick(i) => self.pick(*i),
            Action::Forget(i) => self.forget(*i),
            Action::Block(i) => self.block(*i),
            Action::Pin(i) => self.pin(*i, true),
            Action::Unpin(i) => self.pin(*i, false),
            Action::Demote { index, on } => self.demote(*index, *on),
            Action::NextPage => self.turn(self.pager.page() + 1),
            Action::PreviousPage => self.turn(self.pager.page() - 1),
            Action::CommitRaw => {
                let text = self.input.clone();
                self.clear();
                // nothing typed: Enter is the app's
                if !text.is_empty() {
                    self.wrote(&text, None, None);
                }
                let handled = !text.is_empty();
                self.snapshot(text, handled)
            }
            Action::Cursor(at) => self.move_cursor(*at),
            Action::Step(by) => self.move_cursor(Action::step_to(*by, self.cursor, self.input.len()) as i32),
            Action::Reset | Action::Context(_) => {
                if let Action::Context(c) = action {
                    self.predictions.learn_from(c.cleared);
                }
                let to = if let Action::Context(c) = action { Some(c.before.clone()) } else { None };
                self.moved(to.as_deref());
                self.clear();
                self.snapshot(empty, true)
            }
            _ => self.snapshot(empty, true),
        }
    }

    /// `heldBack`: a glide's held-back word, committed by the glide: written here, nothing learned.
    pub fn held_back(&mut self, word: &[u16]) {
        self.words.end();
        if self.learning {
            self.journaled(|j, r| j.own(r, word, None));
        }
    }

    // `LookUpEnds`: how a lookup step ended, as the table shows it
    fn ended(&mut self, l: Looked) -> Snapshot {
        match l {
            Looked::Shown(s) => s,
            Looked::Picked(text, record) => {
                self.clear();
                self.wrote(&text, None, record);
                self.snapshot(text, true)
            }
            Looked::Passed(text, record, c) => {
                let learning = self.learning;
                self.journaled(|j, r| j.committed(r, &text, record, learning, None));
                self.journal.unverify();
                self.clear();
                let mut put = text.clone();
                put.push(c);
                self.wrote_text(&put, None);
                self.snapshot(text, false)
            }
            Looked::Typed(text) => {
                self.clear();
                self.wrote(&text, None, None);
                self.snapshot(text, true)
            }
            Looked::Left(action) => {
                if let Action::Context(c) = &action {
                    self.predictions.learn_from(c.cleared);
                }
                self.clear();
                let to = if let Action::Context(c) = &action { Some(c.before.clone()) } else { None };
                self.moved(to.as_deref());
                self.snapshot(Text::new(), true)
            }
            Looked::Dropped => {
                self.clear();
                self.snapshot(Text::new(), true)
            }
        }
    }

    pub(super) fn is_code(&self, c: u16) -> bool {
        self.table.keys.contains(c)
            || Some(c) == self.options.matching_key
            || (self.table.pinyin_marker.is_some() && letter(c))
    }

    fn mode_looks_up(&self, c: u16) -> bool {
        self.look_up_mode.get() && self.options.look_up_key && letter(c)
    }

    fn starts_look_up(&self, c: u16) -> bool {
        (Some(c) == self.options.pinyin_key || self.mode_looks_up(c)) && self.look_up.is_some()
    }

    fn start_look_up(&mut self, c: u16, commit: &[u16]) -> Snapshot {
        let mut context = Context::of(self.predictions.before.clone());
        context.cleared = self.predictions.cleared;
        context.host = true;
        let code_of = self.code_of_fn();
        let (key, first) = if self.mode_looks_up(c) { (None, Some(c)) } else { (Some(c), None) };
        let (before, l) = self.look().start(context, commit, key, first, &code_of);
        let s = self.ended(l);
        let mut commit = before;
        commit.extend_from_slice(&s.commit);
        Snapshot { commit, ..s }
    }

    /// `toggleLookUp`: the 拼 key: on, a typed code goes into a lookup; off, a 拼-started lookup goes back into a
    /// code: a picked word put in, the rest as code keys, nothing learned.
    fn toggle_look_up(&mut self) -> Snapshot {
        if self.look_up.is_none() || !self.options.look_up_key {
            return self.snapshot(Text::new(), true);
        }
        let on = !self.look_up_mode.get();
        self.look_up_mode.set(on);
        if on && !self.looking_up() && !self.input_empty() && self.spells_pinyin() {
            let code = self.input.clone();
            self.clear();
            let mut s = self.start_look_up(code[0], &[]);
            let code_of = self.code_of_fn();
            for &c in &code[1..] {
                if !self.looking_up() {
                    break;
                }
                let l = self.look().apply(&Action::key(c), &code_of);
                s = self.ended(l);
            }
            s
        } else if !on && self.looking_up() && self.look().key.is_none() {
            let back = self.look().drop_back();
            self.clear();
            if !back.picked.is_empty() {
                self.wrote(&back.picked, None, back.record.clone());
            }
            let mut code: Text = back.keys.iter().copied().filter(|&c| c != b'\'' as u16 && self.is_code(c)).collect();
            if self.table.pinyin_marker.is_none() {
                code.truncate(self.table.max_length);
            }
            if !code.is_empty() {
                self.input.extend_from_slice(&code);
                self.cursor = self.input.len();
                self.update();
            }
            self.snapshot(back.picked, true)
        } else if self.looking_up() {
            self.look().shown()
        } else {
            self.snapshot(Text::new(), true)
        }
    }

    // letters only, and no wildcard past the first (五笔's gz is a code; 五笔拼音's z is pinyin's)
    fn spells_pinyin(&self) -> bool {
        self.input.iter().enumerate().all(|(i, &c)| {
            letter(c) && (i == 0 || Some(c) != self.options.matching_key || self.table.pinyin_marker.is_some())
        })
    }

    fn type_key(&mut self, typed: u16, glided: bool, touch: Option<&Touch>) -> Snapshot {
        // a slip is read first, so 顶字 and the 空码 drop never see it
        let c = match touch {
            None => typed,
            Some(t) => self.slipped(typed, t),
        };
        let starts_look_up = self.starts_look_up(c);
        // a selection key picks while there are candidates, a code key too, as in fcitx
        if !self.input_empty() && self.has_entry() {
            if let Some(k) = self.options.selection_keys.iter().position(|&s| s == c) {
                return self.select(k as i32);
            }
        }
        if !self.is_code(c) && !(starts_look_up && self.input_empty()) {
            let text = if self.input_empty() { Text::new() } else { self.auto_commit() };
            // the key is in the field: a Backspace now deletes it, not a commit
            self.wrote_text(&[c], None);
            if !glided {
                self.journal.unverify();
            }
            return self.snapshot(text, false);
        }
        let mut commit = Text::new();
        if self.options.top_on_next && self.typing_at_end() && self.ends_code(c) {
            commit = self.auto_commit();
        }
        // after a self-commit too: 叫 by kkkk, then z looks the next one up
        if starts_look_up && self.input_empty() {
            return self.start_look_up(c, &commit);
        }
        // a key no code starts is the app's, as in fcitx
        if self.input_empty() && !self.leads_anywhere(&[c]) {
            self.wrote_text(&[c], None);
            if !glided {
                self.journal.unverify();
            }
            return self.snapshot(commit, false);
        }
        self.type_into(c, commit)
    }

    // slips at the code's end only: past its first key, short of a full code or end key, with no wildcard
    fn slipped(&mut self, c: u16, touch: &Touch) -> u16 {
        let reads = self.slips.is_some()
            && self.typing_at_end()
            && !self.wild()
            && self.input.len() < self.table.max_length
            && !self.options.end_keys.contains(self.input.last().expect("a key"));
        if !reads {
            return c;
        }
        let mut slips = self.slips.take().expect("slips");
        let marks = slips.marks();
        let read = {
            let is_code = |k: u16| self.is_code(k);
            let leads = |p: &[u16]| self.leads_anywhere(p);
            let topped = || self.topped(marks);
            let score = |t: &[u16]| self.language.as_ref().map_or(0.0, |l| l.log_prob_after(t, &[]));
            let hooks = SlipHooks {
                is_code: &is_code,
                leads_anywhere: &leads,
                topped: &topped,
                score: self.language.as_ref().map(|_| &score as &dyn Fn(&[u16]) -> f32),
            };
            slips.read(&self.table, c, touch, &self.input, &hooks)
        };
        self.slips = Some(slips);
        read
    }

    fn topped(&self, marks: bool) -> Option<Text> {
        if self.options.top_on_next && self.has_entry() && self.tops_on_no_match(marks) {
            self.first_shown().map(|i| i.text)
        } else {
            None
        }
    }

    fn marks(&self) -> bool {
        self.slips.as_ref().is_some_and(|s| s.marks())
    }

    fn tops_on_no_match(&self, marks: bool) -> bool {
        self.reaches(self.options.no_match_auto_select_length) || self.waits(marks)
    }

    // a lone full code that does not commit itself, slip-read or by the setting, waits for the next code's key
    fn waits(&self, marks: bool) -> bool {
        (marks || !self.options.auto_select)
            && self
                .ranking
                .borrow_mut()
                .only(&self.env())
                .is_some_and(|i| !i.pinyin && i.phrase.is_none() && self.whole(&i.code))
    }

    fn type_into(&mut self, c: u16, committed: Text) -> Snapshot {
        let mut commit = committed;
        // a full code mended: the key has nowhere to go
        if self.table.pinyin_marker.is_none() && self.input.len() >= self.table.max_length && !self.typing_at_end() {
            return self.snapshot(commit, true);
        }
        let (cursor, length) = (self.cursor, self.input.len());
        if let Some(s) = self.slips.as_mut() {
            s.inserted(cursor, length);
        }
        self.input.insert(self.cursor, c);
        self.cursor += 1;
        self.update();
        let only = self.ranking.borrow_mut().only(&self.env());
        if let Some(only) = only.filter(|o| self.commits_itself(o)) {
            let text = self.take(Some(&only));
            commit.extend_from_slice(&text);
            self.offer_emoji_of(&only.text);
            self.committed_itself_at = Some(self.uptime());
            self.predict();
        }
        self.snapshot(commit, true)
    }

    fn typing_at_end(&self) -> bool {
        !self.input_empty() && self.cursor == self.input.len()
    }

    // whether [c] cannot go on the code: full, ended by an end key, or leading nowhere where that commits
    fn ends_code(&self, c: u16) -> bool {
        let mut next = self.input.clone();
        next.push(c);
        (self.table.pinyin_marker.is_none() && self.input.len() >= self.table.max_length)
            || self.options.end_keys.contains(self.input.last().expect("a key"))
            || (self.tops_on_no_match(self.marks()) && !self.leads_anywhere(&next))
    }

    fn commits_itself(&self, item: &Item) -> bool {
        // a pinyin entry waits to be picked, shown for the code to learn; so does a phrase
        !item.pinyin && item.phrase.is_none() && !self.marks() && self.commits_whole(&item.code)
    }

    pub(super) fn commits_whole(&self, code: &[u16]) -> bool {
        self.options.auto_select && self.whole(code)
    }

    // a lone candidate's code all that was typed, long enough to commit itself where auto-select is on
    fn whole(&self, code: &[u16]) -> bool {
        code == self.input.as_slice()
            && self.input.len() <= self.table.max_length
            && self.reaches(self.options.auto_select_length)
    }

    fn reaches(&self, limit: i32) -> bool {
        TableOptions::reaches(limit, self.input.len())
    }

    // a phrase first means only phrases: a key never commits those
    fn has_entry(&self) -> bool {
        self.at(0).is_some_and(|i| i.phrase.is_none())
    }

    // the first candidate on the page shown (the first of all where that is an emoji); none where only phrases are
    fn auto_commit(&mut self) -> Text {
        let item = if self.has_entry() { self.first_shown() } else { None };
        self.take(item.as_ref())
    }

    fn first_shown(&self) -> Option<Item> {
        self.at(self.pager.from()).filter(|i| !i.emoji).or_else(|| self.at(0))
    }

    fn backspace(&mut self) -> Snapshot {
        if self.input_empty() {
            self.journaled(|j, r| j.backspace(r));
            self.predictions.deleted();
            return self.snapshot(Text::new(), false);
        }
        if self.cursor == 0 {
            return self.snapshot(Text::new(), true);
        }
        self.cursor -= 1;
        self.input.remove(self.cursor);
        let cursor = self.cursor;
        if let Some(s) = self.slips.as_mut() {
            s.deleted(cursor);
        }
        self.update();
        self.snapshot(Text::new(), true)
    }

    fn move_cursor(&mut self, to: i32) -> Snapshot {
        if self.input_empty() {
            return self.snapshot(Text::new(), false);
        }
        self.cursor = to.clamp(0, self.input.len() as i32) as usize;
        self.snapshot(Text::new(), true)
    }

    fn select(&mut self, index: i32) -> Snapshot {
        if self.input_empty() {
            self.predictions.last_entry = None;
            return self.snapshot(Text::new(), false);
        }
        // space on a code with no candidate drops it
        if !self.has_entry() {
            let text = self.take(None);
            return self.snapshot(text, true);
        }
        let at = self.pager.at(index);
        if at < 0 {
            return self.snapshot(Text::new(), true);
        }
        let Some(item) = self.at(at) else { return self.snapshot(Text::new(), true) };
        let text = self.take(Some(&item));
        self.offering_text(text)
    }

    fn pick(&mut self, index: i32) -> Snapshot {
        let Some(item) = self.at(index) else {
            let handled = !self.input_empty();
            return self.snapshot(Text::new(), handled);
        };
        let text = self.take(Some(&item));
        self.offering_text(text)
    }

    fn offering_text(&mut self, text: Text) -> Snapshot {
        self.predict();
        self.snapshot(text, true)
    }

    fn predict(&mut self) {
        self.pager.reset();
        self.predict_now();
    }

    fn pressed(&mut self, index: i32, offer: Offer) -> Snapshot {
        let pressed = self.press(index, offer);
        if pressed {
            self.pager.reset();
        }
        self.snapshot(Text::new(), true)
    }

    // `Predictions.press` a step at a time, the user's model let go between them: a block reaches it at home
    fn press(&mut self, index: i32, offer: Offer) -> bool {
        let Some(c) = usize::try_from(index).ok().and_then(|i| self.predictions.offered.get(i)).cloned() else {
            return false;
        };
        let blocks = self.language.as_ref().is_some_and(|l| l.block.is_some());
        if !self.predicting(|p, parts, view| p.offers(parts, index, blocks, &|t| view.blockable(t))).has(offer) {
            return false;
        }
        let text = u16s(&c.text);
        if let Some(f) = self.predictions.phrase_of(&c) {
            // a whole phrase: its count alone, here and in the tables
            let whole = f.whole.clone();
            self.habits().forget_phrase(&whole);
        } else if offer == Offer::Forget {
            if let Some(l) = &self.language {
                (l.forgotten)(&text);
            }
        } else if let Some(e) = self.predicting(|p, parts, _| p.entry(parts.predictor.as_deref(), index))
            && let Some(b) = self.language.as_ref().and_then(|l| l.block.as_ref())
        {
            b(&e);
        }
        // or the next pick would learn it again, as the word before it
        if self.predictions.last_entry.as_ref().is_some_and(|e| e.text == text) {
            self.predictions.last_entry = None;
        }
        self.predict_now();
        true
    }

    fn turn_predictions(&mut self, to: i32) -> Snapshot {
        let n = self.offered_texts().len() as i32;
        self.pager.turn(to, n);
        self.snapshot(Text::new(), true)
    }

    // the text before the cursor is [to] (none: reset): the last word still precedes it only if it ends so
    fn moved(&mut self, to: Option<&[u16]>) {
        let last = self.predictions.last_entry.take();
        match to {
            None => self.predictions.forget_before(),
            Some(t) => {
                let learning = self.learning;
                self.predictions.go_on_from(t, learning)
            }
        }
        self.predictions.last_entry = last.filter(|e| to.is_some_and(|t| t.ends_with(&e.text)));
    }
}

// learning acts on a candidate, and taking one
impl<'d> TableSession<'d> {
    fn forget(&mut self, index: i32) -> Snapshot {
        if !self.learning {
            return self.snapshot(Text::new(), true);
        }
        let Some(item) = self.at(index) else {
            let handled = !self.input_empty();
            return self.snapshot(Text::new(), handled);
        };
        if item.as_text() || !self.offers_of(&item, false).has(Offer::Forget) {
            return self.snapshot(Text::new(), true);
        }
        let h = self.habits();
        if !item.in_table() {
            // one copy of the user's words: gone from every input, and not learned back
            h.forget(&item.text);
        } else {
            // this code's order alone: what pinyin learned of the text is pinyin's to forget
            h.forget_under(&self.keyed(&self.input), &item.text);
        }
        self.ranked_again()
    }

    fn block(&mut self, index: i32) -> Snapshot {
        if !self.learning {
            return self.snapshot(Text::new(), true);
        }
        let Some(item) = self.at(index) else {
            let handled = !self.input_empty();
            return self.snapshot(Text::new(), handled);
        };
        if item.as_text() || !self.offers_of(&item, false).has(Offer::Block) {
            return self.snapshot(Text::new(), true);
        }
        let code = self.keyed(&self.input);
        let h = self.habits();
        // the block wins: a pin of it would show it all the same
        if h.pinned(&code).is_some_and(|p| p.text == item.text) {
            h.pin(&code, &item.text, &[], false);
        }
        h.block_under(&code, &item.text, true);
        self.ranked_again()
    }

    fn pin(&mut self, index: i32, on: bool) -> Snapshot {
        // 从自定义词组中删除 is an unpin, offered learning or not
        let item = self.at(index);
        if let Some(p) = item.as_ref().and_then(|i| i.phrase.clone()).filter(|_| !on) {
            self.phrases.remove(&p.key, &p.value);
            return self.ranked_again();
        }
        if !self.learning {
            return self.snapshot(Text::new(), true);
        }
        let Some(item) = item else {
            let handled = !self.input_empty();
            return self.snapshot(Text::new(), handled);
        };
        let offer = if on { Offer::Pin } else { Offer::Unpin };
        if item.as_text() || !self.offers_of(&item, false).has(offer) {
            return self.snapshot(Text::new(), true);
        }
        self.habits().pin(&self.keyed(&self.input), &item.text, &[], on);
        // back to the first page, unlike a block or a forget: a pin is first there
        self.update();
        self.snapshot(Text::new(), true)
    }

    // 往后排 here, by simplified text (a pick's row has it so, and lifts it); never under a wildcard, as pins
    pub(super) fn demoted_here(&self, code: &[u16]) -> HashSet<Text> {
        if self.wild() || !self.habits().demotes_any() {
            return HashSet::new();
        }
        self.habits().demoted(&self.keyed(code)).into_iter().map(|w| w.text).collect()
    }

    fn is_demoted(&self, item: &Item) -> bool {
        !item.as_text() && self.demoted_here(&self.input).contains(&self.simplify(&item.text))
    }

    fn demote(&mut self, index: i32, on: bool) -> Snapshot {
        if !self.learning {
            return self.snapshot(Text::new(), true);
        }
        let Some(item) = self.at(index) else {
            let handled = !self.input_empty();
            return self.snapshot(Text::new(), handled);
        };
        let offer = if on { Offer::Demote } else { Offer::Undemote };
        if item.as_text() || !self.offers_of(&item, index < self.options.page_size as i32).has(offer) {
            return self.snapshot(Text::new(), true);
        }
        self.habits().demote(&self.keyed(&self.input), &self.simplify(&item.text), &[], on);
        self.ranked_again()
    }

    fn ranked_again(&mut self) -> Snapshot {
        let shown = self.pager.page();
        self.update();
        let mut pager = self.pager.clone();
        pager.keep_by(shown, |i| self.at(i).is_some());
        self.pager = pager;
        self.snapshot(Text::new(), true)
    }

    fn turn(&mut self, to: i32) -> Snapshot {
        let mut pager = self.pager.clone();
        let turned = pager.turn_by(to, |i| self.at(i).is_some());
        self.pager = pager;
        let handled = turned || !self.input_empty();
        self.snapshot(Text::new(), handled)
    }

    // forget only where something was learned; pin and block under the code typed, never under a wildcard
    fn offers_of(&self, item: &Item, first_page: bool) -> Offers {
        let h = self.habits();
        let here = self.keyed(&self.input);
        let learned = if item.in_table() {
            self.options.order_by_use && h.knows_under(&here, &item.text)
        } else {
            self.saved.is_saved(&item.code, &item.text) || h.mine_order(&item.text) >= 0
        };
        let keeps = h.learns() && !self.wild();
        offer_rules::offers_demoting(
            self.learning,
            || learned,
            || keeps,
            || h.pinned(&here).is_some_and(|p| p.text == item.text),
            || keeps,
            false,
            first_page,
            || self.is_demoted(item),
        )
    }

    fn take(&mut self, item: Option<&Item>) -> Text {
        let typed = self.input.clone();
        // a code with the wildcard in it is no code to learn, pin or block under
        let wild = self.wild();
        let first = self.at(0).map(|i| i.text).unwrap_or_default();
        let own = self.ranking.borrow().own.clone();
        self.clear();
        let Some(item) = item else { return Text::new() };
        if !self.learning || item.as_text() {
            self.wrote(&item.text, None, None);
            return item.text.clone();
        }
        let entry = self.language.as_ref().and_then(|l| l.entry_of(&item.text, !item.in_table()));
        let h = self.habits();
        let commit = if h.learns() {
            let how = if item.text == first { b'A' } else { b'B' } as u16;
            let prev = self.word_before();
            let pick = Pick {
                keys: typed,
                text: item.text.clone(),
                how,
                shown: first,
                own: item.text == own,
                prev: prev.clone(),
            };
            let picks = if wild { Vec::new() } else { vec![pick] };
            // an import put in twice is the user's own wherever it was typed
            let imported = if item.in_table() {
                None
            } else {
                let pending = h.pending_reading(&item.text);
                self.language
                    .as_ref()
                    .and_then(|l| l.user.with(|u| u.and_then(|u| u.imported_entry_of(&item.text, pending.as_deref()))))
            };
            let word = match &imported {
                Some(e) => Word::new(item.text.clone(), e.spelled()),
                None => Word::new(self.simplify(&item.text), Text::new()),
            };
            let origin = if imported.is_some() { Row::IMPORTED } else { Row::DICTIONARY };
            h.record(keyed_rows::of(&self.kind(), &picks, &[word], &prev, origin), &[])
        } else {
            None
        };
        // typed again with the same keys, its own row is the correction (形码看键)
        self.wrote(&item.text, entry, commit);
        item.text.clone()
    }

    fn clear(&mut self) {
        self.input.clear();
        self.cursor = 0;
        if let Some(s) = self.slips.as_mut() {
            s.clear();
        }
        *self.ranking.borrow_mut() = Ranking::none();
        self.pager.reset();
    }

    pub(super) fn leads_anywhere(&self, pattern: &[u16]) -> bool {
        self.table.has_match(pattern, self.options.matching_key)
            || self.saved.leads_anywhere(pattern)
            || self.shared.leads_anywhere(pattern)
            || self.phrases.offered(false).leads_to(&lossy(pattern))
    }

    fn update(&mut self) {
        self.pager.reset();
        let ranking = if self.input_empty() { Ranking::none() } else { self.rank(&self.input.clone()) };
        *self.ranking.borrow_mut() = ranking;
    }

    // what is left of [item]'s code to type; all of it under a wildcard; for a pinyin entry, its table code
    fn hint(&self, item: &Item, wild: bool) -> Text {
        if item.as_text() {
            Text::new()
        } else if item.pinyin {
            self.table.code_of(&item.text).unwrap_or_default()
        } else if wild {
            item.code.clone()
        } else {
            item.code[self.input.len()..].to_vec()
        }
    }

    fn snapshot(&self, commit: Text, handled: bool) -> Snapshot {
        if self.offering() && self.input_empty() && !self.looking_up() {
            return self.predicted(commit, handled);
        }
        let env = self.env();
        let mut ranking = self.ranking.borrow_mut();
        let (from, size) = (self.pager.from(), self.pager.size);
        let shown = ranking.page(from as usize, size as usize, &env);
        let wild = self.wild();
        let has_next = ranking.get((from + size) as usize, &env).is_some();
        let hints = if !self.options.hint || shown.is_empty() {
            Vec::new()
        } else {
            shown.iter().map(|i| self.options.shown(&self.hint(i, wild))).collect()
        };
        let mut s = Snapshot::new(
            commit,
            self.options.shown(&self.input),
            shown.iter().map(|i| i.text.clone()).collect(),
            self.pager.page(),
            self.pager.has_previous(),
            has_next,
            handled,
            false,
        );
        s.cursor = if self.cursor < self.input.len() { self.cursor as i32 } else { -1 };
        // roots spell a key a character, so the places are the keys'
        s.preedit_marks = self.slips.as_ref().map(|r| r.places(self.input.len())).unwrap_or_default();
        s.hints = hints;
        s.total = ranking.size();
        s.first = from;
        s.actionable = !shown.is_empty();
        s.labels = self.options.selection_keys.clone();
        s
    }

    fn predicted(&self, commit: Text, handled: bool) -> Snapshot {
        let offered = self.offered_texts();
        let p = &self.pager;
        let mut s = Snapshot::new(
            commit,
            Text::new(),
            p.of(&offered).to_vec(),
            p.page(),
            p.has_previous(),
            p.has_next(offered.len() as i32),
            handled,
            true,
        );
        s.actionable = true;
        s.total = offered.len() as i32;
        s.first = p.from();
        s
    }
}

impl Session for TableSession<'_> {
    fn apply(&mut self, action: &Action) -> Snapshot {
        self.space_taken = false;
        let s = match action {
            Action::Remember { id, index, before } => {
                let was = self.shown_texts();
                let s = self.remember(*id, *index, before);
                self.tapped(s, was)
            }
            Action::Unremember { text, code } => self.unremember(text, code),
            Action::OfferShown(id) => {
                let s = self.snapshot(Text::new(), true);
                self.words.shown(*id);
                Snapshot { word_offer: self.words.offer.clone(), ..s }
            }
            _ => {
                let verified = self.journal.journal.verified();
                let s = self.space_apply(action);
                self.offered(action, s, verified)
            }
        };
        self.marked(s)
    }

    fn reads(&self, c: u16) -> bool {
        if self.may_take_space(c) || c == 0x20 && self.space_takes() {
            true
        } else if let Some(l) = self.look_up.as_ref().filter(|l| l.on) {
            l.reads(c)
        } else {
            self.is_code(c)
                || (self.starts_look_up(c) && self.input_empty())
                || (!self.input_empty() && self.options.selection_keys.contains(&c))
        }
    }

    // as [type_key] goes: a selection key picks first, then a key the code cannot take commits the first shown
    fn tops(&self, c: u16) -> bool {
        !self.looking_up()
            && !(self.has_entry() && self.options.selection_keys.contains(&c))
            && self.is_code(c)
            && self.options.top_on_next
            && self.typing_at_end()
            && self.ends_code(c)
    }

    fn learning(&self) -> bool {
        self.learning
    }

    fn set_learning(&mut self, on: bool) {
        self.learning = on;
        if let Some(l) = self.look_up.as_mut() {
            l.set_learning(on);
        }
    }

    fn candidates(&mut self, from: i32, count: i32) -> Vec<Choice> {
        if self.looking_up() {
            let code_of = self.code_of_fn();
            return self.look().candidates(from, count, &code_of);
        }
        if self.offering() {
            let texts = self.offered_texts();
            let (from, count) = (from.max(0) as usize, count.max(0) as usize);
            return texts.into_iter().skip(from).take(count).map(|text| Choice { text, ..Choice::default() }).collect();
        }
        let wild = self.wild();
        let env = self.env();
        let page = self.ranking.borrow_mut().page(from.max(0) as usize, count.max(0) as usize, &env);
        page.iter()
            .map(|i| Choice {
                text: i.text.clone(),
                hint: if self.options.hint { self.options.shown(&self.hint(i, wild)) } else { Text::new() },
                readings: Vec::new(),
            })
            .collect()
    }

    fn offers(&mut self, index: i32) -> Offers {
        let item = if !self.offering() && !self.looking_up() { self.at(index) } else { None };
        // a phrase is the settings', deletable here learning or not
        if item.as_ref().is_some_and(|i| i.phrase.is_some()) {
            return offer_rules::offers(self.learning, || false, || false, || false, || false, true);
        }
        if !self.learning {
            return Offers::NONE;
        }
        if self.offering() {
            let n = self.self_emoji.len() as i32;
            if index < n {
                return Offers::NONE;
            }
            return self.predicting(|p, parts, view| {
                let blocks = view.language.is_some_and(|l| l.block.is_some());
                p.offers(parts, index - n, blocks, &|t| view.blockable(t))
            });
        }
        if self.looking_up() {
            return self.look().offers(index);
        }
        match self.at(index) {
            Some(i) if i.as_text() => Offers::NONE,
            Some(i) => self.offers_of(&i, index < self.options.page_size as i32),
            None => Offers::NONE,
        }
    }

    fn why(&mut self, index: i32) -> Option<Why> {
        if self.looking_up() {
            return self.look().why(index);
        }
        if self.offering() {
            let has = self.language.as_ref().is_some_and(|l| l.predictor.is_some());
            return self.predictions.why(has, index - self.self_emoji.len() as i32);
        }
        let item = self.at(index).filter(|i| i.phrase.is_none())?;
        let here = self.keyed(&self.input);
        let remembered = self.saved.is_saved(&self.input, &item.text);
        let demoted = self.is_demoted(&item);
        habit_order::why(&*self.habits(), &here, &item.text, self.ranked.get(&item.text), remembered, demoted)
    }

    fn reading_of(&mut self, index: i32) -> Option<Vec<WordReading>> {
        if self.looking_up() { self.look().reading_of(index) } else { None }
    }

    fn block_scope(&mut self, _index: i32) -> Option<BlockScope> {
        if self.looking_up() { self.look().block_scope() } else { None }
    }

    fn reread(&mut self) -> Option<Snapshot> {
        if self.looking_up() {
            return self.look().reread();
        }
        if self.input_empty() {
            let mut pager = self.pager.clone();
            self.predicting(|p, parts, _| p.reread(parts, &mut pager));
            self.pager = pager;
            return Some(self.snapshot(Text::new(), true));
        }
        Some(self.ranked_again())
    }

    fn rereads(&self) -> bool {
        self.look_up.as_ref().is_none_or(|l| !l.on || l.rereads())
    }

    fn picks_held(&self) -> usize {
        self.look_up.as_ref().filter(|l| l.on).map_or(0, |l| l.picks_held())
    }

    fn piece_held(&self) -> Option<usize> {
        self.look_up.as_ref().filter(|l| l.on).and_then(|l| l.piece_held())
    }

    // Enter between: the space is on a new line, typed
    fn passed_on(&mut self) {
        self.words.end();
        self.journaled(|j, r| j.passed_on(r));
        self.committed_itself_at = None;
        self.self_emoji.clear();
        self.predictions.forget_before();
    }
}
