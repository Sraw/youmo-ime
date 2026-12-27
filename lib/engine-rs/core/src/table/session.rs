// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::dictionary::TableDictionary;
use super::grouped::{Search, Taps};
use super::language::TableLanguage;
use super::look_up::{LookUpSession, Looked, PinyinLookUp};
use super::merged::Item;
use super::options::TableOptions;
use super::ranking::{Env, Ranking};
use super::rules;
use super::saved::SavedPhrases;
use super::session_sentence::{CUT, LONGEST, Sentence};
use super::shared::SharedWords;
use super::slips::{SlipCosts, SlipHooks, TableSlips};
use crate::learn::keyed_rows::{self, Pick};
use crate::learn::record::kinds;
use crate::learn::{Code, Commit, Habits, Off, Row, Word};
use crate::phrase::{EmojiCandidates, Now, PhraseBook};
use crate::pinyin::{KEY_DP, Touch, syllables};
use crate::reading::WordReading;
use crate::session::field_journal::Record;
use crate::session::predictions::Parts;
use crate::session::predictions::Predictions;
use crate::session::table_habit_order::{self as habit_order, Ranks};
use crate::session::table_run::{TableRun, Typed};
use crate::session::table_run_words;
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
    pub pinyin: Option<Box<dyn LookUpSession + 'd>>,
    /// The table's, shared by its sessions.
    pub saved: Rc<SavedPhrases<'d>>,
    pub shared: Rc<dyn SharedWords + 'd>,
    pub language: Option<TableLanguage<'d>>,
    pub clock: Rc<Clock>,
    pub phrases: PhraseBook,
    pub look_up_mode: Rc<Cell<bool>>,
    pub slips: Option<SlipCosts>,
}

/// A table input method (五笔, 仓颉 ...), ranked as libime does; with autoSelect a lone
/// whole-code candidate commits itself, and a key past the longest code or leading nowhere commits the first shown
/// (顶字). The pinyin key, or every letter while 拼 is on, hands keys to a [PinyinLookUp]. 重码 are ordered by the
/// models, then by habits; commits are learned under the keys alone.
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
    pub(super) slips: Option<TableSlips>,
    pub(super) input: Text,
    // on keys of several letters: what [input] may be, and how each of its taps weighs its key's
    pub(super) search: RefCell<Search>,
    pub(super) taps: Taps,
    pub(super) sentence: Sentence,
    // the keys told as letters, the last told last: what each was, for a Backspace to give back
    pub(super) fixed: Vec<Fixed>,
    // the first key still open, the letters it may be, and which list of them this is
    open: Option<usize>,
    strip: Vec<Text>,
    strip_id: i32,
    // in a lookup the pinyin's
    pub(super) cursor: usize,
    ranking: RefCell<Ranking<'d>>,
    pager: Pager,
    pub(super) learning: bool,
    committed_itself_at: Option<i64>,
    pub(super) predictions: Predictions,
    predictor_after: Text,
    journal: FieldJournal,
    words: TableRun,
    // the words of the sentence this action put in, each with the word before it
    pub(super) put_in: Vec<(Text, Text)>,
    // the last word before worked out, and what of
    word_before: Option<WordBefore>,
    // the commit this action's text was learned as
    written_by: Option<i64>,
    predictions_at: i64,
    space_picked: bool,
    pub(super) ranked: Ranks,
    self_emoji: Vec<Text>,
    self_committed: Text,
}

/// A key of [TableSession::input] told as one of its letters.
pub(super) struct Fixed {
    pub at: usize,
    pub key: u16,
    pub tap: Vec<f32>,
}

struct WordBefore {
    before: Text,
    cleared: bool,
    last: Option<Text>,
    word: Text,
}

fn letter(c: u16) -> bool {
    (b'a' as u16..=b'z' as u16).contains(&c)
}

fn identity(t: &[u16]) -> Text {
    t.to_vec()
}

impl<'d> TableSession<'d> {
    pub fn new(table: Rc<TableDictionary<'d>>, mut p: TableParts<'d>) -> Self {
        // what such keys give is a guess: a lone one waits, whole or not
        p.options.auto_select &= p.options.grouping.is_none();
        // with nothing to weigh words by there is no telling a sentence, nor where pinyin is typed among the codes
        p.options.sentence &= p.language.is_some() && table.pinyin_marker.is_none();
        if p.options.sentence {
            // the codes by text, which a sentence asks for, made here and not as a key waits
            table.code_of(&[]);
        }
        if let (Some(g), Some(l)) = (&p.options.grouping, &mut p.language) {
            l.kind = kinds::table_keys(&l.kind, &u16s(&g.letters.tag()));
        }
        let labels = p.options.selection_keys.clone();
        let letters = p.options.grouping.as_ref().map(|g| g.letters.clone());
        let journal = FieldJournal::default();
        TableSession {
            table,
            pager: Pager::new(p.options.page_size as i32),
            slips: p.slips.map(|c| TableSlips::new(c, p.options.clone())),
            look_up: p.pinyin.map(|s| PinyinLookUp::new(s, labels, letters)),
            options: p.options,
            saved: p.saved,
            shared: p.shared,
            language: p.language,
            clock: p.clock,
            phrases: p.phrases,
            look_up_mode: p.look_up_mode,
            input: Text::new(),
            search: RefCell::default(),
            taps: Taps::new(),
            sentence: Sentence::default(),
            fixed: Vec::new(),
            open: None,
            strip: Vec::new(),
            strip_id: 0,
            cursor: 0,
            ranking: RefCell::new(Ranking::none()),
            learning: true,
            committed_itself_at: None,
            predictions: Predictions::default(),
            predictor_after: Text::new(),
            journal,
            words: TableRun::default(),
            put_in: Vec::new(),
            word_before: None,
            written_by: None,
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

    /// [code] as what is learned under it is filed: on keys of several letters by the keys, whatever they were read as.
    pub(super) fn filed(&self, code: &[u16]) -> Text {
        match &self.options.grouping {
            Some(g) => g.filed(code, self.options.matching_key),
            None => code.to_vec(),
        }
    }

    // the keys as pressed: a letter may be on more keys than the one it was told of
    pub(super) fn keys_pressed(&self) -> Text {
        let mut keys = self.input.clone();
        self.fixed.iter().for_each(|f| keys[f.at] = f.key);
        keys
    }

    // what is typed, as learned under
    fn here(&self) -> Code {
        self.keyed(&self.filed(&self.keys_pressed()))
    }

    /// What its codes are learned as.
    pub fn kind(&self) -> Text {
        self.language.as_ref().map(|l| l.kind.clone()).unwrap_or_default()
    }

    fn uptime(&self) -> i64 {
        self.clock.uptime.get()
    }

    pub(super) fn calendar(&self) -> Now {
        self.clock.calendar()
    }

    pub(super) fn simplify(&self, t: &[u16]) -> Text {
        match &self.language {
            Some(l) => (l.simplify)(t),
            None => t.to_vec(),
        }
    }

    fn env(&self) -> Env<'_, 'd> {
        let grouping = self.options.grouping.as_deref();
        Env { table: &self.table, shared: &*self.shared, language: self.language.as_ref(), grouping }
    }

    /// The variables text [item] was filled in from: a custom phrase, or a built-in one beside a word.
    pub(super) fn template_of(&self, item: &Item) -> Option<String> {
        match &item.phrase {
            Some(p) => p.template().map(str::to_string),
            None if item.emoji => self.clock.template(&lossy(&item.text)),
            None => None,
        }
    }

    pub(super) fn filled_now(&self, template: Option<String>, text: &[u16]) -> Text {
        template.and_then(|t| self.clock.typed(&t)).map_or_else(|| text.to_vec(), |t| u16s(&t))
    }

    // `ranking[i]`
    pub(super) fn at(&self, i: i32) -> Option<Item> {
        let i = usize::try_from(i).ok()?;
        self.ranking.borrow_mut().get(i, &self.env()).cloned()
    }

    fn looking_up(&self) -> bool {
        self.look_up.as_ref().is_some_and(|l| l.on)
    }

    fn look(&mut self) -> &mut PinyinLookUp<'d> {
        self.look_up.as_mut().expect("a lookup")
    }

    // the journal with the record it writes
    fn journaled<T>(&mut self, f: impl FnOnce(&mut FieldJournal, &Record) -> T) -> T {
        let h = self.habits();
        let simplify: &dyn Fn(&[u16]) -> Text = match &self.language {
            Some(l) => &*l.simplify,
            None => &identity,
        };
        f(&mut self.journal, &Record { habits: &*h, simplify })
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

    // asked at every key of a code, the text before it the same
    pub(super) fn word_before(&mut self) -> Text {
        if let Some((_, word)) = self.sentence.lead().filter(|l| !l.0.is_empty()) {
            return word.clone();
        }
        let p = &self.predictions;
        let last = p.last_entry.as_ref().map(|e| &e.text);
        if let Some(w) = &self.word_before
            && (&w.before, w.cleared, w.last.as_ref()) == (&p.before, p.cleared, last)
        {
            return w.word.clone();
        }
        let (before, cleared, last) = (p.before.clone(), p.cleared, last.cloned());
        let word = self.predicting(|p, parts, _| p.word_before(parts));
        self.word_before = Some(WordBefore { before, cleared, last, word: word.clone() });
        word
    }

    fn predict_now(&mut self) {
        self.predicting(|p, parts, _| p.predict(parts));
    }

    pub(super) fn wrote_text(&mut self, text: &[u16], entry: Option<Entry>) {
        let learning = self.learning;
        self.predictions.wrote(text, entry, learning);
    }

    // `wrote`: put in, then journaled
    pub(super) fn wrote(&mut self, text: &[u16], entry: Option<Entry>, commit: Option<Commit>) {
        self.wrote_text(text, entry);
        self.wrote_down(text, commit);
    }

    // [text], put in already, journaled as [commit]
    pub(super) fn wrote_down(&mut self, text: &[u16], commit: Option<Commit>) {
        self.written_by = commit.as_ref().map(|c| c.seq);
        let learning = self.learning;
        self.journaled(|j, r| j.committed(r, text, commit, learning, None));
    }

    fn input_empty(&self) -> bool {
        self.input.is_empty()
    }

    pub(super) fn wild(&self) -> bool {
        self.options.matching_key.is_some_and(|w| self.input.contains(&w))
    }

    // a pattern with the wildcard, no code to learn, pin or block under; 五笔拼音's z in what pinyin spells is a letter
    pub(super) fn guesses(&self) -> bool {
        if self.options.grouping.is_some() {
            return self.wild() && self.read(&self.input, |l| l.spelt.is_empty());
        }
        self.wild() && !self.table.spells_pinyin(&self.input, self.pinyin_prefix(&self.input))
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

// the words of runs typed a character at a time, and the emoji after a self-commit
impl<'d> TableSession<'d> {
    // the run [action] went on or ended, learned from as it ends; [prev]: the word before [action]
    fn ran(&mut self, action: &Action, s: Snapshot, verified: bool, prev: Text) -> Snapshot {
        let composing = !self.input_empty();
        let by = self.written_by;
        let words = std::mem::take(&mut self.put_in);
        if words.is_empty() {
            self.words.followed(action, &s, verified, composing, by, by.map(|_| prev).unwrap_or_default());
            self.learn_runs();
            return s;
        }
        let sentence: usize = words.iter().map(|w| w.0.len()).sum();
        for (word, prev) in words {
            self.words.word_committed(&word, by, prev);
            self.learn_runs();
        }
        // a mark that put it in
        let rest = Snapshot { commit: s.commit[sentence..].to_vec(), ..s.clone() };
        self.words.followed(action, &rest, verified, composing, by, Text::new());
        self.learn_runs();
        s
    }

    fn learn_runs(&mut self) {
        // one whole has its parts in it, ended with it or by a reset before
        let (ended, alone) = (self.words.ended.take(), self.words.alone.take());
        if let Some(run) = &ended {
            self.learn_run(run, false);
        }
        if let Some(run) = &alone {
            self.learn_run(run, true);
        }
    }

    // the run's words, or where typed [alone] it whole, learned as if each were picked by its code: the first time the
    // user's (or, the table's, used), then up a place a time
    fn learn_run(&mut self, run: &[Typed], alone: bool) {
        let h = self.habits();
        if !self.learning || !h.learns() || self.table.rules.is_empty() {
            return;
        }
        let Some(l) = self.language.as_ref() else { return };
        // learned simplified, as a pick is; the table's codes and blocks know it as typed
        // the run at once: 乾 is 干 only beside a character simplified text never has (there 乾隆 too, read 干隆, and
        // then not counted as used: few words keep 乾)
        let typed: Text = run.iter().flat_map(|c| c.0.iter().copied()).collect();
        let simplified = (l.simplify)(&typed);
        let chars: Vec<Text> = rules::code_points(&simplified).into_iter().map(<[u16]>::to_vec).collect();
        let ends = l.words.boundaries(&simplified);
        let found = if alone {
            table_run_words::whole(&chars, &ends).into_iter().collect()
        } else {
            table_run_words::found(&chars, &ends)
        };
        for at in found {
            let word = chars[at.clone()].concat();
            let typed: Text = run[at.clone()].iter().flat_map(|c| c.0.iter().copied()).collect();
            let mine = h.mine_order(&word) >= 0;
            // a word deleted stays in the record as such, the user's again or not
            let deleted = h.buried(&word) && !mine && self.shared.added_at(&word).is_none();
            if deleted || self.shared.blocked(&word) || self.shared.blocked(&typed) {
                continue;
            }
            let by = run[at.clone()].iter().rev().find_map(|c| c.1);
            self.learn_word(&word, &typed, mine, &run[at.start].2, by);
        }
    }

    // [word] as it is learned, [typed] as the table has it; [prev] the word before it, as a pick's; [by]: the commit
    // that wrote the word's end, deleted with which it is taken back
    fn learn_word(&mut self, word: &[u16], typed: &[u16], mine: bool, prev: &[u16], by: Option<i64>) {
        let table = &*self.table.clone();
        let Some(full) = table.encode(typed).filter(|c| c.len() == table.max_length) else { return };
        let listed = (1..=full.len()).map(|n| &full[..n]).find(|c| table.contains(c, typed));
        let code = listed.unwrap_or(&full).to_vec();
        let kind = self.kind();
        let Some(l) = self.language.as_ref() else { return };
        // what was learned before is counted first: written over, it would have the whole state copied for it
        l.user.with(|_| ());
        if (l.blocked_under)(&Code::new(kind.clone(), self.filed(&code))).contains(typed) {
            return;
        }
        // written otherwise simplified, it would be the user's under a code it is not typed by
        if listed.is_none() && typed != word {
            return;
        }
        let h = self.habits();
        if listed.is_none() && !mine {
            if let Some(reading) = (l.pinyin)(word) {
                h.make_mine_of_run(word, &reading, by);
            }
            return;
        }
        let shown = match &self.options.grouping {
            Some(g) => {
                let keys = g.keys_of(&code);
                self.grouped_own_first(&keys, prev)
            }
            None => table.matches(&code, None).into_iter().find(|&i| table.code(i) == code).map(|i| table.text(i)),
        };
        let pick = Pick {
            keys: self.filed(&code),
            text: typed.to_vec(),
            how: Row::HOW_PICKED,
            shown: shown.unwrap_or_default(),
            own: false,
            prev: prev.to_vec(),
        };
        h.record_of_run(keyed_rows::of(&kind, &[pick], &[], prev, Row::DICTIONARY), by);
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
            self.written_by = picked.as_ref().map(|c| c.seq);
            self.journaled(|j, r| j.committed(r, &text, picked, learning, None));
            self.self_emoji.clear();
            self.pager.reset();
            return self.snapshot(text, true);
        }
        let Some(emoji) = usize::try_from(index).ok().map(|i| self.self_emoji[i].clone()) else {
            return self.snapshot(Text::new(), true);
        };
        let emoji = self.filled_now(self.clock.template(&lossy(&emoji)), &emoji);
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
                Action::Ink { .. } | Action::Glide { .. } | Action::Stroke(_) | Action::Syllable { .. } => {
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
        // a part's list goes on being read, picked from and changed; all else is the sentence's
        if matches!(action, Action::Key { .. } | Action::CommitRaw) {
            self.leave_part();
        }
        match action {
            Action::Key { char, glided, at, touch, .. } => self.type_key(*char, *glided, *at, touch.as_ref()),
            Action::Backspace => self.backspace(),
            Action::Syllable { index, of } => {
                self.take_letter(*index, *of);
                self.snapshot(empty, true)
            }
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
                let text = self.letters_shown();
                self.clear();
                // nothing typed: Enter is the app's
                if !text.is_empty() {
                    self.wrote(&text, None, None);
                }
                let handled = !text.is_empty();
                self.snapshot(text, handled)
            }
            Action::Tap(at) if self.sentence.on => self.tap_sentence((*at).max(0) as usize),
            Action::Cursor(at) if self.sentence.on => self.cursor_in_sentence((*at).max(0) as usize),
            Action::Step(by) if self.sentence.on => self.step_in_sentence(*by),
            Action::Cursor(at) | Action::Tap(at) => self.move_cursor(*at),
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
                self.written_by = record.as_ref().map(|c| c.seq);
                self.journaled(|j, r| j.committed(r, &text, record, learning, None));
                self.journal.unverify();
                self.clear();
                let mut put = text.clone();
                put.push(c);
                self.wrote_text(&put, None);
                self.snapshot(text, false)
            }
            Looked::Typed(text, record) => {
                self.clear();
                self.wrote(&text, None, record);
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
            || self.options.grouping.as_ref().is_some_and(|g| {
                let types = |&l: &u16| self.table.keys.contains(l) || self.table.pinyin_marker.is_some();
                g.letters.letters(c).iter().any(types)
            })
    }

    // [c] as [input] has it
    fn plain(&self, c: u16) -> u16 {
        self.options.grouping.as_ref().map_or(c, |g| g.plain(c))
    }

    fn tap_on(&self, key: u16, at: f32, touch: Option<&Touch>) -> Vec<f32> {
        let Some(g) = self.options.grouping.as_ref().filter(|g| g.by_place) else { return Vec::new() };
        let (size, stacked) = touch.map_or((KEY_DP, false), |t| ((t.width_dp, t.height_dp), t.stacked));
        g.letters.weighed(key, at, size, stacked)
    }

    // a key of several letters
    fn is_key(&self, c: u16) -> bool {
        self.options.grouping.as_ref().is_some_and(|g| g.letters.is_code(c))
    }

    fn mode_looks_up(&self, c: u16) -> bool {
        self.look_up_mode.get() && self.options.look_up_key && (letter(c) || self.is_key(c))
    }

    fn starts_look_up(&self, c: u16) -> bool {
        (Some(c) == self.options.pinyin_key || self.mode_looks_up(c)) && self.look_up.is_some()
    }

    // [typed]: the key as pressed, which its pinyin reads; [c]: as the table reads it
    fn start_look_up(&mut self, c: u16, typed: Action, commit: &[u16]) -> Snapshot {
        let mut context = Context::of(self.predictions.before.clone());
        context.cleared = self.predictions.cleared;
        context.host = true;
        let code_of = self.code_of_fn();
        let (key, first) = if self.mode_looks_up(c) { (None, Some(typed)) } else { (Some(c), None) };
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
        self.leave_part();
        let on = !self.look_up_mode.get();
        self.look_up_mode.set(on);
        if on && !self.looking_up() && !self.input_empty() && self.spells_pinyin() {
            let grouping = self.options.grouping.clone();
            let code: Text = match &grouping {
                // the keys, whatever a code made of them
                Some(g) => self.keys_pressed().into_iter().map(|c| g.letters.key(c)).collect(),
                None => self.input.clone(),
            };
            self.clear();
            let mut s = self.start_look_up(code[0], Action::key(code[0]), &[]);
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
            let key = |&c: &u16| self.options.grouping.as_ref().map_or(c, |g| g.plain(g.letters.key(c)));
            let mut code: Text = back.keys.iter().map(key).filter(|&c| c != b'\'' as u16 && self.is_code(c)).collect();
            if self.table.pinyin_marker.is_none() {
                code.truncate(self.table.max_length);
            }
            if !code.is_empty() {
                self.input.extend_from_slice(&code);
                self.taps.resize(self.input.len(), Vec::new());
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
            (letter(c) || self.is_key(c))
                && (i == 0 || Some(c) != self.options.matching_key || self.table.pinyin_marker.is_some())
        })
    }

    fn type_key(&mut self, typed: u16, glided: bool, at: f32, touch: Option<&Touch>) -> Snapshot {
        // a slip is read first, so 顶字 and the 空码 drop never see it
        let c = match touch {
            None => typed,
            Some(t) => self.slipped(typed, t),
        };
        // a place on the key slipped from says nothing of the one meant
        let tap = if c == typed { self.tap_on(c, at, touch) } else { Vec::new() };
        let key = c;
        let c = self.plain(self.one_guesses(c));
        if self.cuts(c) {
            return self.cut();
        }
        let dead = self.dead_guess() && self.is_code(c);
        if self.options.sentence && self.is_code(c) && !self.input_empty() && !dead && !self.sentence_takes(c) {
            return self.snapshot(Text::new(), true);
        }
        let starts_look_up = self.starts_look_up(c);
        // a selection key picks while there are candidates, a code key too, as in fcitx
        if !self.input_empty() && self.has_entry() {
            if let Some(k) = self.options.selection_keys.iter().position(|&s| s == c) {
                return self.select(k as i32);
            }
        }
        // no letter of the key is the table's, and it is no text for the app
        if self.is_key(c) && !self.is_code(c) && !(starts_look_up && self.input_empty()) {
            return self.snapshot(Text::new(), true);
        }
        if !self.is_code(c) && !(starts_look_up && self.input_empty()) {
            let text = if self.input_empty() { Text::new() } else { self.auto_commit() };
            // the key is in the field: a Backspace now deletes it, not a commit
            self.wrote_text(&[c], None);
            if !glided {
                self.journal.unverify();
            }
            return self.left(key, c, text);
        }
        let mut commit = Text::new();
        if dead || self.options.top_on_next && self.typing_at_end() && self.ends_code(c) {
            commit = self.auto_commit();
            // the nine keys' 1 guesses in a code alone, and the one it was read in is in
            if self.input_empty() && self.one_types(key) {
                self.wrote_text(&[key], None);
                if !glided {
                    self.journal.unverify();
                }
                return self.left(key, key, commit);
            }
        }
        // after a self-commit too: 叫 by kkkk, then z looks the next one up
        if starts_look_up && self.input_empty() {
            let first = Action::Key { char: key, glided, at, touch: touch.cloned(), caps_lock: false };
            return self.start_look_up(c, first, &commit);
        }
        // a key no code starts is the app's, as in fcitx
        if self.input_empty() && !self.leads_anywhere(&[c]) {
            if self.is_key(c) {
                return self.snapshot(commit, true);
            }
            self.wrote_text(&[c], None);
            if !glided {
                self.journal.unverify();
            }
            return self.left(key, c, commit);
        }
        self.type_into(c, tap, commit)
    }

    // 分词, while something is typed
    fn cuts(&self, c: u16) -> bool {
        c == CUT && self.options.sentence && !self.input_empty() && !self.table.keys.contains(c)
    }

    // the nine keys' 1, no letter's, is the wildcard in a code
    fn one_guesses(&self, c: u16) -> u16 {
        self.options.matching_key.filter(|_| self.one_types(c) && !self.input_empty()).unwrap_or(c)
    }

    fn one_types(&self, c: u16) -> bool {
        self.options.grouping.as_ref().is_some_and(|g| g.letters.separator == Some(c))
    }

    // [c] left to the app after [text]; put in here where [key], the one pressed for it, is a code no app reads
    fn left(&mut self, key: u16, c: u16, mut text: Text) -> Snapshot {
        if key == c {
            return self.snapshot(text, false);
        }
        text.push(c);
        self.snapshot(text, true)
    }

    // slips at the code's end only: past its first key, short of a full code or end key, with no wildcard
    fn slipped(&mut self, c: u16, touch: &Touch) -> u16 {
        let reads = self.slips.is_some()
            && self.typing_at_end()
            && !self.sentence.on
            && !self.wild()
            && self.input.len() < self.table.max_length
            && !self.options.end_keys.contains(self.input.last().expect("a key"));
        if !reads {
            return c;
        }
        let mut slips = self.slips.take().expect("slips");
        let marks = slips.marks();
        let read = {
            // a key of one letter that is no code key's is not read as one it was not pressed for either
            let apart = |k: u16| self.options.matching_key == Some(k) || self.options.pinyin_key == Some(k);
            let is_code = |k: u16| self.is_code(k) && !(self.is_key(k) && apart(self.plain(k)));
            let leads = |p: &[u16]| self.leads_anywhere(p);
            let topped = || self.topped(marks);
            let score = |t: &[u16]| self.language.as_ref().map_or(0.0, |l| l.log_prob_after(t, &[]));
            let first_of = |p: &[u16]| {
                if self.options.grouping.is_some() {
                    return self.grouped_first(p);
                }
                self.table.first_of(p).map(|i| self.table.text(i))
            };
            let hooks = SlipHooks {
                is_code: &is_code,
                leads_anywhere: &leads,
                first_of: &first_of,
                topped: &topped,
                score: self.language.as_ref().map(|_| &score as &dyn Fn(&[u16]) -> f32),
            };
            slips.read(c, touch, &self.input, &hooks)
        };
        self.slips = Some(slips);
        read
    }

    fn topped(&self, marks: bool) -> Option<Text> {
        // a key that leads nowhere starts the sentence's next code, as it would commit this one
        let ends = self.options.top_on_next || self.options.sentence;
        if ends && self.has_entry() && self.tops_on_no_match(marks) { self.first_shown().map(|i| i.text) } else { None }
    }

    // the keys read as the one beside them, of [length]
    pub(super) fn marks_of(&self, length: usize) -> Vec<(i32, i32)> {
        self.slips.as_ref().map(|r| r.places(length)).unwrap_or_default()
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

    fn type_into(&mut self, c: u16, tap: Vec<f32>, committed: Text) -> Snapshot {
        let mut commit = committed;
        let past = self.options.sentence && (self.sentence.on || self.input.len() >= self.table.max_length);
        if past && !self.guess_taken() {
            return self.snapshot(commit, true);
        }
        // a full code mended: the key has nowhere to go
        if !past
            && self.table.pinyin_marker.is_none()
            && self.input.len() >= self.table.max_length
            && !self.typing_at_end()
        {
            return self.snapshot(commit, true);
        }
        let (cursor, length) = (self.cursor, self.input.len());
        if let Some(s) = self.slips.as_mut() {
            s.inserted(cursor, length);
        }
        self.fixed.iter_mut().filter(|f| f.at >= cursor).for_each(|f| f.at += 1);
        self.sentence_moved(cursor, true);
        self.input.insert(self.cursor, c);
        self.taps.insert(self.cursor, tap);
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

    pub(super) fn typing_at_end(&self) -> bool {
        !self.input_empty() && self.cursor == self.input.len()
    }

    // whether [c] cannot go on the code: full, ended by an end key, or leading nowhere where that commits
    fn ends_code(&self, c: u16) -> bool {
        let mut next = self.input.clone();
        next.push(c);
        let full = self.input.len() >= self.table.max_length;
        (full && self.table.pinyin_marker.is_none())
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
        (if self.options.grouping.is_some() { code.len() == self.input.len() } else { code == self.input.as_slice() })
            && self.input.len() <= self.table.max_length
            && self.reaches(self.options.auto_select_length)
    }

    fn reaches(&self, limit: i32) -> bool {
        TableOptions::reaches(limit, self.input.len())
    }

    // a phrase first means only phrases: a key never commits those
    pub(super) fn has_entry(&self) -> bool {
        self.at(0).is_some_and(|i| i.phrase.is_none())
    }

    // the first candidate on the page shown (the first of all where that is an emoji); none where only phrases are
    fn auto_commit(&mut self) -> Text {
        if self.sentence.on {
            return match self.at(0).filter(|_| self.sentence_read()) {
                Some(first) => self.sentence_pick(&first),
                None => self.sentence_as_is(),
            };
        }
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
        if self.part_undone() || self.sentence_undone() {
            self.update();
            return self.snapshot(Text::new(), true);
        }
        let told = if self.cursor == self.input.len() && !self.sentence.on { self.fixed.pop() } else { None };
        if let Some(f) = told {
            self.input[f.at] = f.key;
            self.taps[f.at] = f.tap;
            self.update();
            return self.snapshot(Text::new(), true);
        }
        self.cursor -= 1;
        self.fixed.retain(|f| f.at != self.cursor);
        self.fixed.iter_mut().filter(|f| f.at > self.cursor).for_each(|f| f.at -= 1);
        self.input.remove(self.cursor);
        self.taps.remove(self.cursor);
        let cursor = self.cursor;
        self.sentence_moved(cursor, false);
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
        // space on a code with no candidate drops it, but a sentence is more than a code to lose
        if self.whole_shown() && self.at(0).is_none() {
            let text = self.sentence_as_is();
            return self.snapshot(text, true);
        }
        if !self.has_entry() {
            let text = self.take(None);
            return self.snapshot(text, true);
        }
        let at = self.pager.at(index);
        if at < 0 {
            return self.snapshot(Text::new(), true);
        }
        let Some(item) = self.at(at) else { return self.snapshot(Text::new(), true) };
        self.picked(&item)
    }

    fn pick(&mut self, index: i32) -> Snapshot {
        let Some(item) = self.at(index) else {
            let handled = !self.input_empty();
            return self.snapshot(Text::new(), handled);
        };
        self.picked(&item)
    }

    fn picked(&mut self, item: &Item) -> Snapshot {
        let text = if self.sentence.on { self.sentence_pick(item) } else { self.take(Some(item)) };
        // a sentence with a part chosen is still typed
        if !self.input_empty() {
            return self.snapshot(text, true);
        }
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
            h.forget_under(&self.here(), &item.text);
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
        if let Some(e) = self.blocked_everywhere(&item.text) {
            if let Some(b) = self.language.as_ref().and_then(|l| l.block.as_ref()) {
                b(&e);
            }
            return self.ranked_again();
        }
        let code = self.here();
        let h = self.habits();
        // the block wins: a pin of it would show it all the same
        if h.pinned(&code).is_some_and(|p| p.text == item.text) {
            h.pin(&code, &item.text, &[], false);
        }
        h.block_under(&code, &item.text, true);
        self.ranked_again()
    }

    // a word's block is the one every input method has; None for a character or a text that cannot be read, blocked
    // under the code alone
    fn blocked_everywhere(&self, text: &[u16]) -> Option<Entry> {
        let l = self.language.as_ref().filter(|l| l.block.is_some())?;
        if self.shared.blockable(text) { l.blocked_entry(text) } else { None }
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
        self.habits().pin(&self.here(), &item.text, &[], on);
        self.sentence.forget_words();
        // back to the first page, unlike a block or a forget: a pin is first there
        self.update();
        self.snapshot(Text::new(), true)
    }

    // 往后排 here, by simplified text (a pick's row has it so, and lifts it); never under a wildcard, as pins
    pub(super) fn demoted_here(&self, code: &[u16]) -> HashSet<Text> {
        if self.guesses() || !self.habits().demotes_any() {
            return HashSet::new();
        }
        self.habits().demoted(&self.keyed(code)).into_iter().map(|w| w.text).collect()
    }

    fn is_demoted(&self, item: &Item) -> bool {
        !item.as_text() && self.demoted_here(&self.filed(&self.keys_pressed())).contains(&self.simplify(&item.text))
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
        self.habits().demote(&self.here(), &self.simplify(&item.text), &[], on);
        self.ranked_again()
    }

    fn ranked_again(&mut self) -> Snapshot {
        let shown = self.pager.page();
        // the words outside the table may have changed
        self.search.get_mut().clear();
        self.sentence.forget_words();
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
        // of a sentence a part alone has a code to change
        if self.whole_shown() {
            return Offers::NONE;
        }
        let h = self.habits();
        let here = self.here();
        let learned = if item.in_table() {
            h.knows_under(&here, &item.text)
        } else {
            self.saved.is_saved(&item.code, &item.text)
                || h.mine_order(&item.text) >= 0
                || h.import_order(&item.text) >= 0
                || self.shared.added_at(&item.text).is_some()
        };
        let keeps = h.learns() && !self.guesses();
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
        let typed = self.filed(&self.keys_pressed());
        let guessed = self.guesses();
        let first = self.at(0).map(|i| i.text).unwrap_or_default();
        let own = self.ranking.borrow().own.clone();
        self.clear();
        let Some(item) = item else { return Text::new() };
        if !self.learning || item.as_text() {
            let text = self.filled_now(self.template_of(item), &item.text);
            self.wrote(&text, None, None);
            return text;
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
            let picks = if guessed { Vec::new() } else { vec![pick] };
            // an import put in twice is the user's own wherever it was typed
            let imported = if item.in_table() { None } else { self.import_of(&item.text) };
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

    // [text], which is not the table's, as an import has it
    pub(super) fn import_of(&self, text: &[u16]) -> Option<Entry> {
        let pending = self.habits().pending_reading(text);
        let l = self.language.as_ref()?;
        l.user.with(|u| u.and_then(|u| u.imported_entry_of(text, pending.as_deref())))
    }

    pub(super) fn clear(&mut self) {
        self.input.clear();
        self.taps.clear();
        self.fixed.clear();
        self.offer_letters();
        self.search.get_mut().clear();
        self.sentence.clear();
        self.cursor = 0;
        if let Some(s) = self.slips.as_mut() {
            s.clear();
        }
        *self.ranking.borrow_mut() = Ranking::none();
        self.pager.reset();
    }

    pub(super) fn leads_anywhere(&self, pattern: &[u16]) -> bool {
        if self.options.grouping.is_some() {
            return self.grouped_leads(pattern);
        }
        self.table.has_match(pattern, self.options.matching_key)
            || self.saved.leads_anywhere(pattern)
            || self.shared.leads_anywhere(pattern)
            || self.phrases.offered(false).leads_to(&lossy(pattern))
    }

    pub(super) fn update(&mut self) {
        self.pager.reset();
        let ranking = if self.input_empty() { Ranking::none() } else { self.ranking_now() };
        *self.ranking.borrow_mut() = ranking;
        self.offer_letters();
    }

    fn offer_letters(&mut self) {
        let (open, letters) = self.open_key().unzip();
        let strip: Vec<Text> = letters.unwrap_or_default().into_iter().map(|c| vec![c]).collect();
        // a different list is another, so a tap on the last one is known stale
        if (open, &strip) != (self.open, &self.strip) {
            (self.open, self.strip) = (open, strip);
            self.strip_id = (self.strip_id + 1) % Action::SYLLABLE_IDS;
        }
    }

    // the strip's [index]th letter, of its list [of]
    fn take_letter(&mut self, index: i32, of: i32) {
        if of != Action::ANY && of != self.strip_id {
            return;
        }
        if let Some(letter) = usize::try_from(index).ok().and_then(|i| self.strip.get(i)).map(|l| l[0]) {
            self.fix_letter(letter);
        }
    }

    // what is left of [item]'s code to type; all of it under a wildcard; for a pinyin entry, its table code
    fn hint(&self, item: &Item, wild: bool) -> Text {
        if item.as_text() {
            Text::new()
        } else if self.whole_shown() {
            self.sentence_hint(item)
        } else if item.pinyin {
            self.table.code_of(&item.text).unwrap_or_default()
        } else if wild || self.options.grouping.is_some() {
            item.code.clone()
        } else {
            item.code[self.input.len()..].to_vec()
        }
    }

    pub(super) fn snapshot(&self, commit: Text, handled: bool) -> Snapshot {
        if self.offering() && self.input_empty() && !self.looking_up() {
            return self.predicted(commit, handled);
        }
        let letters = self.letters_shown();
        let env = self.env();
        let (from, size) = (self.pager.from(), self.pager.size);
        // let go before a sentence's row, which asks for candidates of its own
        let (shown, has_next, total) = {
            let mut ranking = self.ranking.borrow_mut();
            let shown = ranking.page(from as usize, size as usize, &env);
            let has_next = ranking.get((from + size) as usize, &env).is_some();
            (shown, has_next, ranking.size())
        };
        let wild = self.wild();
        let hints = if !self.options.hint || shown.is_empty() {
            Vec::new()
        } else {
            shown.iter().map(|i| self.options.shown(&self.hint(i, wild))).collect()
        };
        let mut s = Snapshot::new(
            commit,
            self.options.shown(&letters),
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
        s.total = total;
        s.first = from;
        s.actionable = !shown.is_empty();
        s.labels = self.options.selection_keys.clone();
        s.syllables = self.strip.clone();
        s.syllables_id = self.strip_id;
        if self.sentence.on {
            self.sentence_shown(&mut s);
        }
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

// [code]'s ways to be [count] syllables, into [ways]
fn parted(code: &str, count: usize, so_far: &mut Vec<i32>, ways: &mut Vec<Vec<i32>>) {
    if count == 0 || code.is_empty() {
        if count == 0 && code.is_empty() {
            ways.push(so_far.clone());
        }
        return;
    }
    for end in (1..=code.len().min(6)).filter(|&e| code.is_char_boundary(e)) {
        let syllable = syllables().id(&code[..end]);
        if syllable >= 0 {
            so_far.push(syllable);
            parted(&code[end..], count - 1, so_far, ways);
            so_far.pop();
        }
    }
}

impl Session for TableSession<'_> {
    fn has_room(&self, keys: usize) -> bool {
        !self.options.sentence || self.input_empty() || self.input.len() + keys <= LONGEST
    }

    fn apply(&mut self, action: &Action) -> Snapshot {
        let verified = self.journal.journal.verified();
        self.written_by = None;
        let prev = if self.learning { self.word_before() } else { Text::new() };
        let s = self.space_apply(action);
        let s = self.ran(action, s, verified, prev);
        self.marked(s)
    }

    fn reads(&self, c: u16) -> bool {
        if self.may_take_space(c) || c == 0x20 && self.space_takes() || self.cuts(c) && !self.looking_up() {
            true
        } else if let Some(l) = self.look_up.as_ref().filter(|l| l.on) {
            l.reads(c)
        } else {
            let c = self.one_guesses(c);
            self.is_code(c)
                || (self.starts_look_up(c) && self.input_empty())
                || (!self.input_empty() && self.options.selection_keys.contains(&c))
        }
    }

    // as [type_key] goes: a selection key picks first, then a key the code cannot take commits the first shown
    fn tops(&self, c: u16) -> bool {
        let c = self.plain(self.one_guesses(c));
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

    fn written_after(&mut self, wrote: &[u16]) {
        self.words.written_after(wrote);
        self.learn_runs();
    }

    fn set_learning(&mut self, on: bool) {
        // a run is learned from by the field it was typed in, never by the one focused as it ends
        if on != self.learning {
            self.words.leave();
            self.learn_runs();
        }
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
        let item = self.at(index).filter(|i| i.phrase.is_none() && !self.whole_shown())?;
        let here = self.here();
        let code = if self.options.grouping.is_some() { &item.code } else { &self.input };
        let remembered = self.saved.is_saved(code, &item.text);
        let demoted = self.is_demoted(&item);
        habit_order::why(&*self.habits(), &here, &item.text, self.ranked.get(&item.text), remembered, demoted)
    }

    fn template(&mut self, index: i32) -> Option<String> {
        if self.looking_up() {
            return None;
        }
        if self.offering() {
            let text = usize::try_from(index).ok().and_then(|i| self.self_emoji.get(i))?;
            return self.clock.template(&lossy(text));
        }
        self.template_of(&self.at(index)?)
    }

    fn typed_reading(&mut self, index: i32) -> Option<Vec<WordReading>> {
        if self.looking_up() {
            return self.look().typed_reading(index);
        }
        let item = self.at(index).filter(|i| i.pinyin)?;
        let text = crate::text::lossy(&item.text);
        let mut ways = Vec::new();
        parted(&crate::text::lossy(&item.code), text.chars().count(), &mut Vec::new(), &mut ways);
        // a code that parts in two ways does not say how it reads
        let one = ways.len() == 1;
        ways.pop().filter(|_| one).map(|syllables| vec![WordReading { text, word: -1, syllables }])
    }

    fn reading_of(&mut self, index: i32) -> Option<Vec<WordReading>> {
        if self.looking_up() { self.look().reading_of(index) } else { None }
    }

    fn block_scope(&mut self, index: i32) -> Option<BlockScope> {
        if self.looking_up() {
            return self.look().block_scope();
        }
        let item = self.at(index).filter(|i| !self.offering() && !i.as_text() && !self.whole_shown())?;
        self.blocked_everywhere(&item.text).map(|_| BlockScope::Everywhere)
    }

    fn reread(&mut self) -> Option<Snapshot> {
        if self.looking_up() {
            let code_of = self.code_of_fn();
            return self.look().reread(&code_of);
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
        self.look_up.as_ref().filter(|l| l.on).map_or_else(|| self.sentence_pieces().0, |l| l.picks_held())
    }

    fn keys_held(&self) -> usize {
        self.look_up.as_ref().filter(|l| l.on).map_or_else(|| self.sentence_keys(), |l| l.keys_held())
    }

    fn piece_held(&self) -> Option<usize> {
        match self.look_up.as_ref().filter(|l| l.on) {
            Some(l) => l.piece_held(),
            None => self.sentence_pieces().1,
        }
    }

    fn tapped(&mut self, s: Snapshot) -> Snapshot {
        self.committed_itself_at = None;
        self.marked(s)
    }

    // Enter between: the space is on a new line, typed
    fn passed_on(&mut self) {
        self.words.reset();
        self.learn_runs();
        self.journaled(|j, r| j.passed_on(r));
        self.committed_itself_at = None;
        self.self_emoji.clear();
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
