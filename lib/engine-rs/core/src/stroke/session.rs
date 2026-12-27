// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `StrokeSession`: 笔画 as an input method, keys to snapshots.

use super::finder::{Found, MAX_FOUND, StrokeFinder, StrokeUser};
use super::sentence::{CharSet, Spans};
use super::word_file::WordFile;
use super::words::{MAX_LENGTH, MAX_LOOKED, find_ids};
use super::{StrokeIndex, StrokeKeys, StrokeWords, Strokes, TextSink, TextTo};
use crate::data::{NO_WORD, PinyinData, WordIndex};
use crate::lattice::{CharReadings, CoarseWords, PREDICTOR_USER_WEIGHT, Predictor, UserWords, char_readings_of};
use crate::learn::habit_ranker::Tier;
use crate::learn::keyed_rows::{self, Pick};
use crate::learn::state::MAX_FORMED;
use crate::learn::{Code, Commit, Habits, ImportedWords, Row, Word};
use crate::phrase::EmojiCandidates;
use crate::session::field_journal::Record;
use crate::session::predictions::{ModelWords, Parts, Predictions};
use crate::session::table_habit_order::{self, Ranks};
use crate::session::table_run::{TableRun, Typed};
use crate::session::table_run_words;
use crate::session::{
    Action, BlockScope, Choice, Clock, FieldJournal, HandedBack, Offer, Offers, Pager, Session, Snapshot, UserSide,
    Why, offer_rules,
};
use crate::table::OfWord;
use crate::text::{Text, code_point_count, lossy, u16s};
use crate::user::dictionary_file::DictionaryFile;
use crate::user::scorer::DEFAULT_WEIGHT;
use crate::user::{Entry, UserModel, UserScorer, habit_counts};
use crate::util::java_compare;
use std::cell::{OnceCell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

/// `StrokeSession.IDLE_SPLIT`: what an idle 分词 puts in, its face then.
pub const IDLE_SPLIT: u16 = 0x3001;
/// `StrokeSession.SHOWN_WILDCARD`.
pub const SHOWN_WILDCARD: u16 = 0xFF0A;
// the first ones the text before reorders, the rest as the frequencies have them
const RERANKED: usize = 64;
const SPACE_PICK_AFTER_MS: i64 = 300;

/// `StrokeSession.Options`.
#[derive(Clone, Copy, Debug)]
pub struct StrokeOptions {
    pub page_size: usize,
    pub space_picks_prediction: bool,
}

impl Default for StrokeOptions {
    fn default() -> Self {
        StrokeOptions { page_size: 5, space_picks_prediction: false }
    }
}

/// Keeps a word the user blocked (`TableLanguage.block`).
pub type BlockWith<'d> = Box<dyn FnMut(&mut UserModel<'d>, &Entry) + 'd>;
/// The texts a code shows no more (`TableLanguage.blockedUnder`).
pub type CodeBlocks<'d> = Box<dyn Fn(&Code) -> HashSet<Text> + 'd>;

/// What a [StrokeSession] reads: the session's parameters and its `TableLanguage` as the app makes it for 笔画
/// (`SessionFactory.tableLanguage`): words weighed by [words], read and predicted by a predictor over [data].
pub struct StrokeParts<'d> {
    pub data: &'d PinyinData<'d>,
    pub index: &'d WordIndex<'d, 'd>,
    pub words: &'d ModelWords<'d>,
    /// [words] weighed with the user's words too, as the engine makes them (`TextWords` over pinyin's user scorer).
    pub scored_by_user: bool,
    /// None without the strokes' data: nothing found.
    pub strokes: Option<(Rc<StrokeIndex<'d, 'd>>, Rc<StrokeWords<'d, 'd>>)>,
    pub options: StrokeOptions,
    /// 联想: none without.
    pub prediction: bool,
    pub coarse: CoarseWords,
    pub habits: Arc<dyn Habits>,
    pub kind: Text,
    pub block: Option<BlockWith<'d>>,
    /// Told a forgotten prediction's text.
    pub forgotten: TextSink<'d>,
    /// The texts a code shows no more; None: the habits'.
    pub blocked_under: Option<CodeBlocks<'d>>,
    /// 生僻字屏蔽 holds it back.
    pub held: TextTo<'d, bool>,
    pub simplify: TextTo<'d, Text>,
    /// A word's likeliest pinyin as the record has it (zhong guo), None if none: a word typed split's reading.
    pub reading_of: TextTo<'d, Option<Text>>,
    pub clock: Rc<Clock>,
    /// The words the user added by hand (`addedNow`), typed as the user's own.
    pub added_texts: Box<dyn Fn() -> Vec<Text> + 'd>,
    /// `addedChanges`: moves as [added_texts](Self::added_texts) change.
    pub added_changes: Box<dyn Fn() -> i32 + 'd>,
    /// What stands beside the words, as a table's (`TableLanguage`).
    pub emoji: OfWord<'d>,
    pub symbols: OfWord<'d>,
    pub phrases: OfWord<'d>,
}

/// The file by strokes of a merged dictionary's words, once made.
pub type MergedByStrokes<'d> = Box<dyn Fn(&Arc<DictionaryFile<'d>>) -> Option<Arc<WordFile>> + 'd>;

type ByLength<T> = [Vec<T>; MAX_LENGTH + 1];

// the user's words of each length, sorted at the model's or the added words' changes
#[derive(Default)]
struct OwnWords {
    // the model read, and where its changes were
    of: Option<(i64, i32)>,
    // the user's texts of each length, in no order, a length gathered at its first use
    by: [Option<Vec<Text>>; MAX_LENGTH + 1],
    // those added by hand of each length in their order, and where their changes were
    added: Option<(i32, ByLength<Text>)>,
    // the places of the imported words of each length, and where the listed words' changes were
    imports: Option<((i64, i32), ByLength<u32>)>,
}

impl OwnWords {
    // the texts that changed put in or taken out, all anew past what the model keeps
    fn read(&mut self, user: &UserModel) {
        let now = (user.serial(), user.own_texts_changed());
        let was = self.of.replace(now).filter(|was| was.0 == now.0);
        if was == Some(now) {
            return;
        }
        let Some(changed) = was.and_then(|was| user.own_texts_changed_since(was.1)) else {
            self.by = Default::default();
            return;
        };
        let changed: HashSet<Text> = changed.into_iter().collect();
        for (n, texts) in self.by.iter_mut().enumerate() {
            if let Some(texts) = texts.as_mut().filter(|_| changed.iter().any(|t| code_point_count(t) == n)) {
                texts.retain(|t| !changed.contains(t));
                let own = changed.iter().filter(|t| code_point_count(t) == n && user.own_text_at(t).is_some());
                texts.extend(own.cloned());
            }
        }
    }

    fn of(&mut self, user: &UserModel, n: usize) -> &[Text] {
        let Some(texts) = self.by.get_mut(n) else { return &[] };
        texts.get_or_insert_with(|| user.own_texts().into_iter().filter(|t| code_point_count(t) == n).collect())
    }

    fn read_added(&mut self, at: i32, texts: impl FnOnce() -> Vec<Text>) {
        if self.added.as_ref().is_some_and(|(was, _)| *was == at) {
            return;
        }
        let mut by: ByLength<Text> = Default::default();
        for t in texts() {
            if let Some(list) = by.get_mut(code_point_count(&t)) {
                list.push(t);
            }
        }
        self.added = Some((at, by));
    }

    // places alone: an import may be of tens of thousands of words
    fn imports(&mut self, user: &UserModel, words: &ImportedWords, n: usize) -> &[u32] {
        let now = (user.serial(), user.listings);
        if self.imports.as_ref().is_none_or(|(was, _)| *was != now) {
            let mut by: ByLength<u32> = Default::default();
            for place in words.live_places(None) {
                if let Some(places) = by.get_mut(code_point_count(words.text(place))) {
                    places.push(place as u32);
                }
            }
            self.imports = Some((now, by));
        }
        self.imports.as_ref().and_then(|(_, by)| by.get(n)).map_or(&[], Vec::as_slice)
    }

    fn adds(&self, text: &Text) -> bool {
        self.added.as_ref().and_then(|(_, by)| by.get(code_point_count(text))).is_some_and(|l| l.contains(text))
    }

    fn has(&self, text: &Text) -> bool {
        let typed = self.by.get(code_point_count(text)).and_then(|l| l.as_ref());
        typed.is_some_and(|l| l.contains(text)) || self.adds(text)
    }
}

/// A word typed split as its last part is put in.
struct SplitWord {
    text: Text,
    /// The word before its first part.
    prev: Text,
}

/// A pick of the first parts, in the code row till the last parts' goes in.
struct Piece {
    text: Text,
    /// Its strokes, the 分词 after them not among them.
    keys: Text,
    /// Where it was picked from its own strokes' list: a first part's place after the words is not its place there.
    pick: Option<Pick>,
    /// The user's own choice from a list shown, a word's part then.
    chosen: bool,
    /// An emoji, a symbol or a date: put in as text, no word.
    aside: bool,
    /// Picked where the user is learned from.
    learning: bool,
    /// Its text was blocked or deleted from its list: no more first for being picked.
    gone: bool,
}

struct Held {
    /// The piece gone back to and those after it.
    after: Vec<Piece>,
    /// The strokes no piece has yet.
    rest: Text,
}

fn joined<'a>(parts: impl IntoIterator<Item = &'a Text>) -> Text {
    parts.into_iter().map(Vec::as_slice).collect::<Vec<_>>().join(&StrokeKeys::SEPARATOR)
}

/// `StrokeSession`: a character typed by its strokes' kinds ([StrokeKeys]), `*` for one not known; with `'` (分词)
/// a word of 2 to 12, a character's first strokes each. Candidates are the likeliest after the text before first; a
/// pick is learned under the strokes as typed, as a table's code; a word typed split that no dictionary has is the
/// user's at its second commit, one of 5 characters and more picked a part at a time at its first.
pub struct StrokeSession<'d> {
    p: StrokeParts<'d>,
    pub user: Option<UserSide<'d>>,
    char_readings: OnceCell<Rc<CharReadings>>,
    merged: Option<MergedByStrokes<'d>>,
    predictor_after: Text,
    pattern: Text,
    // where in it the next key goes
    cursor: usize,
    found: Vec<Found>,
    // those of them that are emoji, symbols or dates
    asides: Vec<Text>,
    ranks: Ranks,
    pager: Pager,
    learning: bool,
    predictions: Predictions,
    journal: FieldJournal,
    // the words and characters of the first parts picked so far, before the pattern in the code row
    pieces: Vec<Piece>,
    // the piece gone back to: its strokes are the pattern then
    held: Option<Held>,
    // picks are the app's, for a key or text after what is typed
    ending: bool,
    // the pick is one a filter kept
    kept: bool,
    // of lists not shown
    unseen: bool,
    // the characters typed one at a time: their words are 分词's to recall
    run: TableRun,
    // the commit this action's text was learned as
    written_by: Option<i64>,
    // when the 联想 shown came, and whether a space just took one: 空格上屏联想词 as a table has it
    predictions_at: i64,
    space_picked: bool,
    own: RefCell<OwnWords>,
    // what the pattern's parts were found to be, for its next key
    spans: RefCell<Spans>,
}

impl<'d> StrokeSession<'d> {
    pub fn new(p: StrokeParts<'d>, user: Option<UserSide<'d>>) -> Self {
        let pager = Pager::new(p.options.page_size as i32);
        StrokeSession {
            p,
            user,
            char_readings: OnceCell::new(),
            merged: None,
            predictor_after: Text::new(),
            pattern: Text::new(),
            cursor: 0,
            found: Vec::new(),
            asides: Vec::new(),
            ranks: Ranks::new(),
            pager,
            learning: true,
            predictions: Predictions::default(),
            journal: FieldJournal::default(),
            pieces: Vec::new(),
            held: None,
            unseen: false,
            ending: false,
            kept: false,
            run: TableRun::default(),
            written_by: None,
            predictions_at: 0,
            space_picked: false,
            own: RefCell::new(OwnWords::default()),
            spans: RefCell::default(),
        }
    }

    /// Over the engine's table of each character's readings (Kotlin's `charSyllables`), not one of its own.
    pub fn with_char_readings(self, readings: Rc<CharReadings>) -> Self {
        let _ = self.char_readings.set(readings);
        self
    }

    /// The words of the user's merged dictionaries typed too, [merged] their files by strokes.
    pub fn with_merged(mut self, merged: MergedByStrokes<'d>) -> Self {
        self.merged = Some(merged);
        self
    }

    fn model(&self) -> Option<&UserModel<'d>> {
        self.user.as_ref().map(|u| &u.model)
    }

    // what learning wrote reaches the user's model, as the Kotlin log's listener applies it at once
    fn sync(&mut self) {
        if let Some(u) = self.user.as_mut() {
            u.sync();
        }
    }

    fn composing(&self) -> bool {
        !self.pattern.is_empty()
    }

    fn now(&self) -> i64 {
        self.p.clock.uptime.get()
    }

    fn habits(&self) -> &dyn Habits {
        self.p.habits.as_ref()
    }

    fn code(&self) -> Code {
        Code::new(self.p.kind.clone(), self.pattern.clone())
    }

    fn wild(&self) -> bool {
        self.pattern.contains(&StrokeKeys::WILDCARD)
    }

    /// [f] with the predictions and their parts as they are now.
    fn predicting<T>(&mut self, f: impl FnOnce(&mut Predictions, &mut Parts) -> T) -> T {
        let StrokeSession { p, user, char_readings, predictor_after, predictions, learning, .. } = self;
        let model = user.as_ref().map(|u| &u.model);
        let readings = char_readings.get_or_init(|| Rc::new(char_readings_of(&p.data.dictionary, &p.data.vocabulary)));
        let mut pr = predictor(p, model, readings, predictor_after.clone());
        let out = {
            let mut parts = Parts {
                predictor: if p.prediction { Some(&mut pr) } else { None },
                words: Some(p.words),
                user: model,
                habits: p.habits.as_ref(),
                simplify: &*p.simplify,
                learning: *learning,
            };
            f(predictions, &mut parts)
        };
        *predictor_after = pr.after;
        out
    }

    fn record<T>(&mut self, f: impl FnOnce(&mut FieldJournal, &Record) -> T) -> T {
        let r = Record { habits: self.p.habits.as_ref(), simplify: &*self.p.simplify };
        f(&mut self.journal, &r)
    }

    // `TableLanguage.entryOf`: the word [text] is learned as, by its reading
    fn entry_of(&self, text: &[u16]) -> Option<Entry> {
        let id = self.p.index.find(text);
        if id == NO_WORD {
            return None;
        }
        let readings = self
            .char_readings
            .get_or_init(|| Rc::new(char_readings_of(&self.p.data.dictionary, &self.p.data.vocabulary)));
        let pr = predictor(&self.p, self.model(), readings, Text::new());
        pr.reading(id).and_then(|r| Entry::try_new(text.to_vec(), r))
    }

    fn offered_texts(&self) -> Vec<Text> {
        self.predictions.offered.iter().map(|c| u16s(&c.text)).collect()
    }

    fn act(&mut self, action: &Action) -> Snapshot {
        match action {
            Action::Key { char, .. } => self.key(*char),
            Action::Backspace => self.backspace(),
            Action::Select(i) => self.select(*i),
            Action::Pick(i) => self.pick(*i, true),
            Action::NextPage => self.turn(self.pager.page() + 1),
            Action::PreviousPage => self.turn(self.pager.page() - 1),
            Action::CommitRaw => self.commit_raw(),
            Action::Context(c) => self.context(c),
            Action::Reset => self.reset(),
            Action::DropPredictions => {
                self.put_back();
                self.unoffer(true)
            }
            Action::Forget(i) => self.pressed(*i, Offer::Forget),
            Action::Block(i) => self.pressed(*i, Offer::Block),
            Action::Pin(i) => self.pin(*i, true),
            Action::Unpin(i) => self.pin(*i, false),
            Action::Demote { index, on } => self.demote(*index, *on),
            Action::Cursor(at) | Action::Tap(at) => self.move_cursor((*at).max(0) as usize),
            Action::Step(by) => self.step(*by),
            _ => self.snapshot(Text::new(), true),
        }
    }

    fn backspace(&mut self) -> Snapshot {
        if let Some(h) = self.held.take() {
            return self.take_back(h.after, &h.rest);
        }
        if self.composing() {
            if self.cursor == 0 {
                let Some(last) = self.pieces.pop() else { return self.snapshot(Text::new(), true) };
                let rest = std::mem::take(&mut self.pattern);
                return self.take_back(vec![last], &rest);
            }
            self.cursor -= 1;
            self.pattern.remove(self.cursor);
            // 分词 separates nothing at the start nor beside another
            let separates = |c: Option<&u16>| c == Some(&StrokeKeys::SEPARATOR);
            let after = separates(self.pattern.get(self.cursor));
            if after && (self.cursor == 0 || separates(self.pattern.get(self.cursor - 1))) {
                self.pattern.remove(self.cursor);
            }
            if self.pattern.is_empty()
                && let Some(last) = self.pieces.pop()
            {
                self.pattern = last.keys;
                self.pattern.push(StrokeKeys::SEPARATOR);
                self.cursor = self.pattern.len();
            }
            return self.update();
        }
        self.record(|j, r| j.backspace(r));
        self.predictions.deleted();
        self.unoffer(false)
    }

    // the picks from a piece on undone, their strokes read again; the cursor where the first of them stood
    fn take_back(&mut self, picks: Vec<Piece>, rest: &Text) -> Snapshot {
        self.cursor = picks[0].keys.len();
        self.pattern = joined(picks.iter().map(|p| &p.keys).chain([rest]));
        self.update()
    }

    // [at], a place in the row as shown: a piece is gone back to, among the strokes the cursor goes there. What is
    // listed is what all of them are, as a table's
    fn move_cursor(&mut self, at: usize) -> Snapshot {
        let mut end = 0;
        let all = self.pieces.iter().chain(self.held.iter().flat_map(|h| &h.after));
        let piece = all.map(|p| p.text.len()).position(|n| {
            end += n;
            at <= end
        });
        if let Some(k) = piece {
            return self.hold(k);
        }
        self.put_back();
        self.moved(at - end)
    }

    fn moved(&mut self, to: usize) -> Snapshot {
        self.cursor = to.min(self.pattern.len());
        self.snapshot(Text::new(), self.composing())
    }

    // as pinyin's: left past the strokes goes back to the last piece picked, then the one before; right, forth again
    fn step(&mut self, by: i32) -> Snapshot {
        let k = self.pieces.len();
        match self.held.as_ref().map(|h| h.after.len()) {
            Some(_) if by == i32::MAX || by == i32::MIN => {
                self.put_back();
                self.moved(if by > 0 { self.pattern.len() } else { 0 })
            }
            Some(_) if by < 0 && k == 0 => self.snapshot(Text::new(), true),
            Some(_) if by < 0 => self.hold(k - 1),
            Some(n) if by > 0 && n > 1 => self.hold(k + 1),
            Some(_) if by > 0 => {
                self.put_back();
                self.moved(0)
            }
            None if by < 0 && by > i32::MIN && k > 0 && self.cursor == 0 => self.hold(k - 1),
            _ => self.moved(Action::step_to(by, self.cursor, self.pattern.len())),
        }
    }

    /// Goes back to piece [k]: what its own strokes are listed, the one picked first; the row stays as it is.
    fn hold(&mut self, k: usize) -> Snapshot {
        self.restore();
        let after = self.pieces.split_off(k);
        let rest = std::mem::replace(&mut self.pattern, after[0].keys.clone());
        self.cursor = self.pattern.len();
        self.held = Some(Held { after, rest });
        self.update()
    }

    fn restore(&mut self) -> bool {
        let Some(h) = self.held.take() else { return false };
        self.pieces.extend(h.after);
        self.pattern = h.rest;
        self.cursor = self.pattern.len();
        true
    }

    fn put_back(&mut self) {
        if self.restore() {
            self.update();
        }
    }

    fn select(&mut self, index: i32) -> Snapshot {
        let at = self.pager.at(index);
        if at >= 0 { self.pick(at, true) } else { self.snapshot(Text::new(), self.composing()) }
    }

    // the strokes as shown (一丨): what Enter puts in, as a table's code
    fn commit_raw(&mut self) -> Snapshot {
        if !self.composing() {
            return self.unoffer(false);
        }
        self.put_back();
        let shown = self.shown_pattern();
        let (picked, _) = self.put_pieces(false);
        self.clear();
        // text of its own in the field, or deleting it would take back the word before
        let learning = self.learning;
        self.predictions.wrote(&shown, None, learning);
        self.record(|j, r| j.committed(r, &shown, None, learning, None));
        self.snapshot([picked, shown].concat(), true)
    }

    // the pieces, [alone] in their commit a short word as pinyin's
    fn put_pieces(&mut self, alone: bool) -> (Text, Option<Commit>) {
        let learned = self.picks_learned();
        let before = self.predicting(|pr, p| pr.word_before(p));
        let (picked, mut rows, chosen) = self.pieces_wrote();
        if picked.is_empty() {
            return (picked, None);
        }
        // as put has it: a short one alone counts towards the user's, a longer one chosen is the user's whatever follows
        let short = code_point_count(&picked) <= MAX_FORMED;
        if alone && chosen == picked && short {
            rows.extend(self.rows_of(&[], None, Some(SplitWord { text: picked.clone(), prev: before })));
        } else if code_point_count(&chosen) > MAX_FORMED {
            rows.extend(self.rows_of(&[], None, Some(SplitWord { text: chosen, prev: before })));
        }
        let commit = if learned { self.learned(rows) } else { None };
        let learning = self.learning;
        self.written_by = commit.as_ref().map(|c| c.seq);
        self.record(|j, r| j.committed(r, &picked, commit.clone(), learning, None));
        (picked, commit)
    }

    // one picked in private: nothing of the commit is learned, as pinyin has it
    fn picks_learned(&self) -> bool {
        self.pieces.iter().all(|p| p.learning)
    }

    // the pieces' text as it goes in, each a word after the one before it, and that of the first ones the user chose
    fn pieces_wrote(&mut self) -> (Text, Vec<Row>, Text) {
        let (mut picked, mut rows) = (Text::new(), Vec::new());
        let pieces = std::mem::take(&mut self.pieces);
        let chosen = pieces.iter().take_while(|p| p.chosen).flat_map(|p| p.text.iter().copied()).collect();
        for p in pieces {
            let learning = self.learning;
            if p.aside {
                self.predictions.wrote(&p.text, None, learning);
                picked.extend(p.text);
                continue;
            }
            let prev = self.predicting(|pr, p| pr.word_before(p));
            let whole = self.as_words(&p.text);
            rows.extend(keyed_rows::of(&self.p.kind, p.pick.as_slice(), &whole, &prev, Row::DICTIONARY));
            let entry = self.entry_of(&p.text);
            self.predictions.wrote(&p.text, entry, learning);
            picked.extend(p.text);
        }
        (picked, rows, chosen)
    }

    // a sentence counts as its words: whole it would be recalled as one the user put in
    fn as_words(&self, text: &[u16]) -> Vec<Word> {
        let text = (self.p.simplify)(text);
        let ends = if self.a_word(&text) { vec![0, text.len()] } else { self.p.words.boundaries(&text) };
        ends.windows(2).map(|w| Word::new(text[w[0]..w[1]].to_vec(), Text::new())).collect()
    }

    // no sentence of the finder's making: short enough for one, or a word the dictionary, the user or an import has
    fn a_word(&self, text: &Text) -> bool {
        code_point_count(text) <= MAX_FORMED
            || self.p.words.id(text) != NO_WORD
            || self.own.borrow().has(text)
            || self.model().is_some_and(|u| {
                u.imported_entry_of(text, None).is_some() || u.merged().is_some_and(|m| m.has_text(text))
            })
    }

    fn learned(&mut self, rows: Vec<Row>) -> Option<Commit> {
        if rows.is_empty() || !self.learning || !self.habits().learns() {
            return None;
        }
        let c = self.habits().record(rows, &[]);
        self.sync();
        c
    }

    fn context(&mut self, c: &crate::session::Context) -> Snapshot {
        let learning = self.learning;
        self.predictions.learn_from(c.cleared);
        self.predictions.go_on_from(&c.before, learning);
        self.predictions.last_entry = None;
        self.clear();
        self.predictions.unoffer();
        self.snapshot(Text::new(), true)
    }

    fn reset(&mut self) -> Snapshot {
        if !self.composing() {
            self.predictions.forget_before();
        }
        self.clear();
        self.predictions.unoffer();
        self.snapshot(Text::new(), true)
    }

    fn key(&mut self, c: u16) -> Snapshot {
        if c == StrokeKeys::CLEAR {
            return if self.composing() { self.act(&Action::Reset) } else { self.snapshot(Text::new(), true) };
        }
        let typed = if StrokeKeys::is_screen_key(c) {
            StrokeKeys::pattern_char(c)
        } else if Strokes::KEYS.contains(&c)
            || self.composing() && (c == StrokeKeys::WILDCARD || c == StrokeKeys::SEPARATOR)
        {
            Some(c)
        } else {
            None
        };
        let Some(typed) = typed else { return self.ended(c) };
        if !self.composing() && typed == StrokeKeys::WILDCARD {
            return self.idle_commit(&[b'*' as u16]);
        }
        if !self.composing() && typed == StrokeKeys::SEPARATOR {
            return self.idle_commit(&[IDLE_SPLIT]);
        }
        // a 分词 first or beside another, or one past the longest word: nothing to split
        if typed == StrokeKeys::SEPARATOR && (!self.splits_here() || self.parts() >= MAX_LENGTH) {
            return self.snapshot(Text::new(), true);
        }
        self.predictions.unoffer();
        if let Some(h) = self.held.take() {
            // typed right after the piece gone back to: the picks after it are strokes again, as pinyin has it
            let mut after = h.after.into_iter();
            self.pieces.extend(after.next());
            self.pattern = joined(after.as_slice().iter().map(|p| &p.keys).chain([&h.rest]));
            self.cursor = 0;
        }
        if typed == StrokeKeys::SEPARATOR {
            // what was typed just before can be recalled by this very word
            self.run.end();
            self.learn_runs();
        }
        // a list still of the pattern before it
        let split = typed == StrokeKeys::SEPARATOR && self.cursor == self.pattern.len() && !self.found.is_empty();
        self.pattern.insert(self.cursor, typed);
        self.cursor += 1;
        self.update_after(split)
    }

    fn splits_here(&self) -> bool {
        let separates = |c: Option<&u16>| c == Some(&StrokeKeys::SEPARATOR);
        self.held.is_none()
            && self.cursor > 0
            && !separates(self.pattern.get(self.cursor - 1))
            && !separates(self.pattern.get(self.cursor))
    }

    fn parts(&self) -> usize {
        let held = self.held.iter().flat_map(|h| h.after.iter().map(|p| &p.keys).chain([&h.rest]));
        let picked = self.pieces.iter().map(|p| &p.keys).chain(held);
        let split = |keys: &Text| keys.iter().filter(|&&c| c == StrokeKeys::SEPARATOR).count() + 1;
        picked.map(split).sum::<usize>() + split(&self.pattern)
    }

    // 、 and * where nothing is typed: the keys' faces then, put in as any punctuation
    fn idle_commit(&mut self, text: &[u16]) -> Snapshot {
        let learning = self.learning;
        self.predictions.unoffer();
        self.predictions.wrote(text, None, learning);
        self.record(|j, r| j.committed(r, text, None, learning, None));
        self.pager.reset();
        self.snapshot(text.to_vec(), true)
    }

    // a key no stroke: the first candidate goes in before it, as a table's code; each part's after a partial pick
    fn ended(&mut self, c: u16) -> Snapshot {
        let put = if !self.composing() {
            self.unoffer(true)
        } else {
            let mut commit = Text::new();
            // a piece gone back to goes in as it was picked
            self.put_back();
            self.unseen(true);
            while self.composing() {
                commit.extend(self.pick(0, false).commit);
            }
            self.unseen(false);
            self.snapshot(commit, true)
        };
        self.journal.unverify();
        let learning = self.learning;
        self.predictions.wrote(&[c], None, learning);
        Snapshot { handled: false, ..put }
    }

    // the first listed that reads all the parts, no emoji nor symbol of one: a key after them puts it in, not a first word and what is likeliest
    // after that
    fn whole(&self) -> Option<usize> {
        let filled = self.pattern.split(|&c| c == StrokeKeys::SEPARATOR).filter(|p| !p.is_empty()).count();
        let reads = |f: &Found| f.partial.is_none_or(|n| n == filled) && !self.asides.contains(&f.text);
        self.found.iter().position(reads)
    }

    // the parts from the first after another that no character starts with, dropped before what is before them goes in:
    // they are read as they were. Whether there were any
    fn drop_unread(&mut self) -> bool {
        let Some((index, _)) = &self.p.strokes else { return false };
        let mut from = 0;
        for part in self.pattern.split(|&c| c == StrokeKeys::SEPARATOR) {
            if from > 0 && !part.is_empty() && index.chars(part).next().is_none() {
                self.pattern.truncate(from - 1);
                self.cursor = self.pattern.len();
                return true;
            }
            from += part.len() + 1;
        }
        false
    }

    fn update(&mut self) -> Snapshot {
        self.update_after(false)
    }

    // [split]: 分词 alone was put after what [found] lists
    fn update_after(&mut self, split: bool) -> Snapshot {
        self.pager.reset();
        self.ranks = Ranks::new();
        let mut shown = split.then(|| std::mem::take(&mut self.found));
        if let Some(shown) = &mut shown {
            shown.retain(|f| !self.asides.contains(&f.text));
        }
        self.found = if self.composing() { self.find(shown.as_deref()) } else { Vec::new() };
        self.place_asides();
        if let Some(h) = self.held.as_ref().filter(|h| !h.after[0].gone) {
            let picked = &h.after[0].text;
            match self.found.iter().position(|f| f.text == *picked) {
                Some(at) => self.found[..=at].rotate_right(1),
                None => self.found.insert(0, Found { text: picked.clone(), partial: None }),
            }
        }
        self.snapshot(Text::new(), true)
    }

    // `charsFound` and `wordsFound`, as the finder ranks them with the user's habits
    fn find(&mut self, shown: Option<&[Found]>) -> Vec<Found> {
        let Some((index, words)) = &self.p.strokes else { return Vec::new() };
        let mut before = self.predictions.context(self.learning);
        before.extend(self.pieces.iter().flat_map(|p| &p.text));
        let habits = self.p.habits.as_ref();
        let by_habits = |c: &Code| habits.blocked_under(c);
        let learned = Learned {
            habits,
            kind: &self.p.kind,
            blocked_under: self.p.blocked_under.as_deref().unwrap_or(&by_habits),
            held: &*self.p.held,
            user: self.user.as_ref().map(|u| &u.model),
            own: &self.own,
            merged: self.merged.as_ref(),
            added_texts: &*self.p.added_texts,
            added_changes: &*self.p.added_changes,
            blocked: RefCell::new(None),
            ranks: RefCell::new(None),
            simplify: &*self.p.simplify,
            page_size: self.p.options.page_size,
            coarse: &self.p.coarse,
            vocabulary: self.p.data.vocabulary.size(),
        };
        let pattern = &self.pattern;
        let found = match self.user.as_ref().filter(|_| self.p.scored_by_user) {
            Some(u) => {
                let scored = self.p.words.with_scorer(UserScorer::new(&self.p.data.model, &u.model, DEFAULT_WEIGHT));
                let finder = StrokeFinder::new(index, words, &scored, &learned, &self.spans);
                finder.found_after(pattern, &before, shown)
            }
            None => {
                let finder = StrokeFinder::new(index, words, self.p.words, &learned, &self.spans);
                finder.found_after(pattern, &before, shown)
            }
        };
        if let Some(r) = learned.ranks.into_inner() {
            self.ranks = r;
        }
        found
    }

    fn shown_pattern(&self) -> Text {
        self.row(&[], &[], &self.pattern)
    }

    // after the characters of just these strokes, which the finder puts where a table's asides go
    fn place_asides(&mut self) {
        let complete = match &self.p.strokes {
            Some((index, _)) if !self.found.is_empty() => index.whole(&self.pattern, EmojiCandidates::NAMES),
            _ => Vec::new(),
        };
        let found: Vec<(String, &Found)> = self.found.iter().map(|f| (lossy(&f.text), f)).collect();
        let listed: Vec<(String, Option<&Found>)> = found.into_iter().map(|(t, f)| (t, Some(f))).collect();
        let (placed, added) = EmojiCandidates::placed(
            &listed,
            &listed,
            &*self.p.emoji,
            |c| c.0.as_str(),
            |c| c.1.is_some_and(|f| f.partial.is_none()),
            &*self.p.phrases,
            &*self.p.symbols,
            |c| c.1.is_some_and(|f| complete.contains(&f.text)),
            |e| (e.to_string(), None),
        );
        let placed = placed.into_iter().map(|(t, f)| match f {
            Some(f) => f.clone(),
            None => Found { text: u16s(&t), partial: None },
        });
        self.found = placed.collect();
        self.asides = added.iter().map(|t| u16s(t)).collect();
    }

    fn row(&self, pieces: &[Piece], after: &[Piece], strokes: &[u16]) -> Text {
        let picked = pieces.iter().chain(after).flat_map(|p| p.text.iter().copied());
        let shapes = strokes.iter().map(|&c| match c {
            StrokeKeys::WILDCARD => SHOWN_WILDCARD,
            StrokeKeys::SEPARATOR => StrokeKeys::SEPARATOR,
            _ => Strokes::SHOWN[Strokes::KEYS.iter().position(|&k| k == c).expect("a stroke")] as u16,
        });
        picked.chain(shapes).collect()
    }

    fn pick(&mut self, i: i32, predict: bool) -> Snapshot {
        if self.ending && self.held.is_some() {
            // the first of a piece gone back to is nobody's choice: the piece stays, as with the cursor at the end
            if i == 0 {
                self.put_back();
                // the filter has not seen the rest's list: the next pick is its first there
                if self.kept {
                    return self.snapshot(Text::new(), true);
                }
            } else {
                self.ending = false;
                let s = self.pick(i, predict);
                // the rest's list was never shown
                (self.ending, self.unseen) = (true, true);
                self.put_back();
                return s;
            }
        }
        let whole = if self.ending && !self.kept && i == 0 {
            // strokes that find nothing are dropped, or what comes next would land before them
            while self.whole().is_none() && self.drop_unread() {
                self.update();
            }
            if self.composing() && self.found.is_empty() {
                let (picked, _) = self.put_pieces(true);
                self.clear();
                return self.snapshot(picked, true);
            }
            self.whole().unwrap_or(0) as i32
        } else {
            i
        };
        // one further down is none the user chose, nor are the parts after a first word: together they are no word
        self.unseen |= whole != i;
        let s = self.put(whole, predict, !self.unseen);
        self.unseen |= self.ending;
        s
    }

    // [seen]: the list it is put in from was shown, so that a word typed split it ends may be learned
    fn put(&mut self, i: i32, predict: bool, seen: bool) -> Snapshot {
        if !self.composing() {
            return self.pick_prediction(i);
        }
        let Some(mut item) = usize::try_from(i).ok().and_then(|i| self.found.get(i)).cloned() else {
            return self.snapshot(Text::new(), true);
        };
        let aside = self.asides.contains(&item.text);
        if let Some(text) = self.template(i).and_then(|t| self.p.clock.typed(&t)) {
            item.text = u16s(&text);
        }
        // one put in unseen corrects nothing
        let first = self.found[if seen { 0 } else { i as usize }].text.clone();
        let how = if i == 0 || !seen { Row::HOW_FIRST } else { Row::HOW_PICKED };
        let made = !self.a_word(&(self.p.simplify)(&item.text));
        let typed = std::mem::take(&mut self.pattern);
        let mut cuts = (0..typed.len()).filter(|&at| typed[at] == StrokeKeys::SEPARATOR);
        let cut = cuts.nth(item.partial.map_or(0, |n| n - 1));
        let left = cut.filter(|&at| item.partial.is_some() && at < typed.len() - 1);
        // a first part's character is not learned under its strokes: its place here, after the words, is not its place
        // there
        let pick = (item.partial.is_none() && !typed.contains(&StrokeKeys::WILDCARD)).then(|| Pick {
            keys: typed.clone(),
            text: item.text.clone(),
            how,
            shown: first,
            own: false,
            prev: Text::new(),
        });
        let held = self.held.take();
        if held.is_some() || left.is_some() {
            let keys = left.map_or(&typed[..], |at| &typed[..at]).to_vec();
            let left = left.map(|at| typed[at + 1..].to_vec());
            let chosen = seen && !self.ending && !aside && (item.partial.is_some() || !made);
            let piece = Piece { text: item.text, keys, pick, chosen, aside, learning: self.learning, gone: false };
            return self.keep_piece(piece, left, held);
        }
        let before = self.predicting(|pr, p| pr.word_before(p));
        let learned = self.picks_learned();
        let (picked, mut rows, chosen) = self.pieces_wrote();
        let text = [&picked[..], &item.text].concat();
        // a short one counts towards the user's as pinyin's, whose first candidate always shows all that a key puts in
        let short = code_point_count(&text) <= MAX_FORMED;
        let word = if seen && !aside && chosen == picked && !made && (!self.ending || short) {
            (cut.is_some() || !picked.is_empty()).then(|| SplitWord { text: text.clone(), prev: before })
        } else {
            // a sentence is the finder's doing, as is what a key puts in: the pieces picked before it are the word
            if code_point_count(&chosen) > MAX_FORMED {
                rows.extend(self.rows_of(&[], None, Some(SplitWord { text: chosen, prev: before })));
            }
            None
        };
        // several characters composed and never shown are no word either, not even one to recall
        let unseen = aside
            || !seen
                && code_point_count(&item.text) > 1
                && self.p.words.id(&item.text) == NO_WORD
                && !self.own.borrow().has(&item.text);
        if !unseen {
            rows.extend(self.rows_of(&item.text, pick, word));
        }
        let commit = if learned { self.learned(rows) } else { None };
        let entry = self.entry_of(&item.text);
        let learning = self.learning;
        self.written_by = commit.as_ref().map(|c| c.seq);
        self.record(|j, r| j.committed(r, &text, commit, learning, None));
        self.predictions.wrote(&item.text, entry, learning);
        self.clear();
        if predict {
            self.predicting(|pr, p| pr.predict(p));
        }
        self.snapshot(text, true)
    }

    // [piece] picked, [left] of the strokes it was picked from after it. In place of a piece gone back to ([held]), one
    // as long keeps the pieces after it, a shorter one leaves their strokes to read
    fn keep_piece(&mut self, piece: Piece, left: Option<Text>, held: Option<Held>) -> Snapshot {
        self.pattern = match held {
            None => {
                self.pieces.push(piece);
                left.unwrap_or_default()
            }
            Some(Held { mut after, rest, .. }) => match left {
                None => {
                    if after[0].text != piece.text {
                        after[0] = piece;
                    } else {
                        after[0].gone = false;
                    }
                    self.pieces.append(&mut after);
                    rest
                }
                Some(left) => {
                    self.pieces.push(piece);
                    joined([&left].into_iter().chain(after[1..].iter().map(|p| &p.keys)).chain([&rest]))
                }
            },
        };
        self.cursor = self.pattern.len();
        self.update()
    }

    // [split]: the word typed split this pick ends, learned whole as the user's where no dictionary has it
    fn rows_of(&mut self, text: &[u16], pick: Option<Pick>, split: Option<SplitWord>) -> Vec<Row> {
        let prev = self.predicting(|pr, p| pr.word_before(p));
        // as a table's: an import put in twice is the user's own wherever it was typed
        let (said, before) = split.as_ref().map_or((text, &prev), |w| (&w.text, &w.prev));
        let pending = self.habits().pending_reading(said);
        if let Some(e) = self.model().and_then(|u| u.imported_entry_of(said, pending.as_deref())) {
            let whole = [Word::new(said.to_vec(), e.spelled())];
            return keyed_rows::of(&self.p.kind, pick.as_slice(), &whole, before, Row::IMPORTED);
        }
        // looked up as it is learned: one deleted or blocked is so simplified
        let made = split.and_then(|w| {
            let word = (self.p.simplify)(&w.text);
            // put in once in pinyin, it was read there
            let read = self.habits().pending_reading(&word);
            self.made_reading(&word).map(|r| (word, read.unwrap_or(r), w.prev))
        });
        match made {
            Some((word, reading, prev)) => {
                let long = code_point_count(&word) > MAX_FORMED;
                let whole = [Word::new(word, reading)];
                let mut rows = keyed_rows::of(&self.p.kind, pick.as_slice(), &whole, &prev, Row::NONE);
                if long {
                    rows.iter_mut().filter(|r| r.whole()).for_each(|r| r.flags |= Row::SPLIT);
                }
                rows
            }
            None if text.is_empty() => Vec::new(),
            None => {
                let whole = self.as_words(text);
                keyed_rows::of(&self.p.kind, pick.as_slice(), &whole, &prev, Row::DICTIONARY)
            }
        }
    }

    // the run [action] went on or ended; [split]: typed split before it, whose parts are a word's already
    fn ran(&mut self, action: &Action, s: &Snapshot, verified: bool, split: bool) {
        if split && !s.commit.is_empty() {
            self.run.end();
        } else {
            self.run.followed(action, s, verified, self.composing(), self.written_by, Text::new());
        }
        self.learn_runs();
    }

    // the words of the runs just ended that 分词 could not type yet, for it alone
    fn learn_runs(&mut self) {
        let (ended, alone) = (self.run.ended.take(), self.run.alone.take());
        if let Some(run) = &ended {
            self.learn_run(run, false);
        }
        if let Some(run) = &alone {
            self.learn_run(run, true);
        }
    }

    fn learn_run(&mut self, run: &[Typed], alone: bool) {
        let h = self.habits();
        if !self.learning || !h.learns() {
            return;
        }
        let user = self.model();
        let chars: Vec<Text> = run.iter().map(|c| c.0.clone()).collect();
        let ends = self.p.words.boundaries(&chars.concat());
        let found = if alone {
            table_run_words::whole(&chars, &ends).into_iter().collect()
        } else {
            table_run_words::recalled(&chars, &ends)
        };
        for at in found {
            let word = (self.p.simplify)(&chars[at.clone()].concat());
            // the lexicon's 分词 has already, but for one with a character past the BMP, which it lists under no strokes
            let listed = self.p.words.id(&word) != NO_WORD && !word.iter().any(|c| (0xD800..0xE000).contains(c));
            if !listed && !h.buried(&word) && !user.is_some_and(|u| u.has_own_text(&word) || u.blocks_text(&word)) {
                h.run_typed(word, run[at].iter().rev().find_map(|c| c.1));
            }
        }
        self.sync();
    }

    // `Predictions.pick`, the record reaching the user's model before the next 联想 reads it
    fn pick_prediction(&mut self, i: i32) -> Snapshot {
        let Some(c) = usize::try_from(i).ok().and_then(|i| self.predictions.offered.get(i)).cloned() else {
            let handled = !self.predictions.offered.is_empty();
            return self.snapshot(Text::new(), handled);
        };
        let text = u16s(&c.text);
        self.predicting(|pr, p| {
            let entry = pr.entry(p.predictor.as_deref(), i);
            let first = pr.offered.first().map(|f| u16s(&f.text)).unwrap_or_default();
            pr.picked = if pr.after.is_empty() {
                None
            } else {
                let after = pr.after.clone();
                match pr.phrase_of(&c).map(|f| f.whole.clone()) {
                    None => {
                        let code = crate::session::prediction_order::code(&after);
                        let words = crate::session::prediction_order::words(&text).list;
                        pr.record(p, code, words, b'D' as u16, &first, after)
                    }
                    Some(_) if !p.learning || !p.habits.learns() => None,
                    Some(whole) => p
                        .habits
                        .record_continued(vec![crate::session::prediction_order::row(&text, &after, &first)], &whole),
                }
            };
            pr.wrote(&text, entry, p.learning);
        });
        self.sync();
        self.predicting(|pr, p| pr.predict(p));
        let picked = self.predictions.picked.clone();
        let learning = self.learning;
        self.written_by = picked.as_ref().map(|c| c.seq);
        self.record(|j, r| j.committed(r, &text, picked, learning, None));
        self.pager.reset();
        self.snapshot(text, true)
    }

    fn pressed(&mut self, i: i32, offer: Offer) -> Snapshot {
        if !self.composing() {
            if self.press_prediction(i, offer) {
                self.pager.reset();
            }
            return self.snapshot(Text::new(), true);
        }
        let Some(item) = usize::try_from(i).ok().and_then(|i| self.found.get(i)).cloned() else {
            return self.snapshot(Text::new(), true);
        };
        if !self.offers(i).has(offer) {
            return self.snapshot(Text::new(), true);
        }
        let code = self.code();
        let h = self.p.habits.clone();
        let word = code_point_count(&item.text) > 1;
        // gone under these strokes alone: a piece of the same text picked by others stays the pick there
        let mut under = None;
        if offer == Offer::Forget && word {
            // one copy of the user's words: gone from every input, whatever its strokes
            (self.p.forgotten)(&item.text);
            // one only typed before is no word of the user's in the record: deleted all the same
            if self.p.words.id(&item.text) == NO_WORD && !h.buried(&item.text) {
                h.delete(&item.text);
            }
        } else if offer == Offer::Forget {
            h.forget_under(&code, &item.text);
            under = Some(self.pattern.clone());
        } else if let Some(e) = self.blocked_everywhere(&item.text) {
            if let (Some(b), Some(u)) = (self.p.block.as_mut(), self.user.as_mut()) {
                b(&mut u.model, &e);
            }
        } else {
            // the block wins: a pin of it would show it all the same
            if h.pinned(&code).is_some_and(|p| p.text == item.text) {
                h.pin(&code, &item.text, &[], false);
            }
            h.block_under(&code, &item.text, true);
            under = Some(self.pattern.clone());
        }
        self.sync();
        // or the next pick would learn it again, as the word before it
        if word && self.predictions.last_entry.as_ref().is_some_and(|e| e.text == item.text) {
            self.predictions.last_entry = None;
        }
        let after = self.held.iter_mut().flat_map(|h| &mut h.after);
        let gone = |p: &&mut Piece| p.text == item.text && under.as_ref().is_none_or(|keys| p.keys == *keys);
        self.pieces.iter_mut().chain(after).filter(gone).for_each(|p| p.gone = true);
        self.kept_page()
    }

    // a word's block is the one every input method has; None for a character or a text that cannot be read, blocked
    // under the strokes alone
    fn blocked_everywhere(&self, text: &[u16]) -> Option<Entry> {
        if self.p.block.is_none() || self.user.is_none() || code_point_count(text) < 2 {
            return None;
        }
        let own = || self.model().and_then(|u| u.new_entry_of(text));
        self.entry_of(text).or_else(own).or_else(|| habit_counts::entry(text, &(self.p.reading_of)(text)?))
    }

    // `Predictions.press`, the user's model blocked in place before the 联想 are made anew
    fn press_prediction(&mut self, i: i32, offer: Offer) -> bool {
        let Some(c) = usize::try_from(i).ok().and_then(|i| self.predictions.offered.get(i)).cloned() else {
            return false;
        };
        let blocks = self.p.block.is_some();
        if !self.predicting(|pr, p| pr.offers(p, i, blocks, &|_| true)).has(offer) {
            return false;
        }
        let text = u16s(&c.text);
        if let Some(f) = self.predictions.phrase_of(&c) {
            // a whole phrase: its count alone, here and in the tables
            let whole = f.whole.clone();
            self.habits().forget_phrase(&whole);
        } else if offer == Offer::Forget {
            (self.p.forgotten)(&text);
        } else if let Some(e) = self.predicting(|pr, p| pr.entry(p.predictor.as_deref(), i)) {
            if let (Some(b), Some(u)) = (self.p.block.as_mut(), self.user.as_mut()) {
                b(&mut u.model, &e);
            }
        }
        self.sync();
        // or the next pick would learn it again, as the word before it
        if self.predictions.last_entry.as_ref().is_some_and(|e| e.text == text) {
            self.predictions.last_entry = None;
        }
        self.predicting(|pr, p| pr.predict(p));
        true
    }

    fn pin(&mut self, i: i32, on: bool) -> Snapshot {
        let item = usize::try_from(i).ok().and_then(|i| self.found.get(i)).cloned();
        let wanted = if on { Offer::Pin } else { Offer::Unpin };
        let Some(item) = item.filter(|_| self.composing() && self.offers(i).has(wanted)) else {
            return self.snapshot(Text::new(), true);
        };
        let code = self.code();
        // a demotion is filed by the simplified text, which the pin of a converted form (臺) does not name
        let simplified = (self.p.simplify)(&item.text);
        if on && simplified != item.text && self.demoted(&item.text) {
            self.p.habits.demote(&code, &simplified, &[], false);
        }
        self.p.habits.pin(&code, &item.text, &[], on);
        self.sync();
        self.update()
    }

    // as a pick's row has it (simplified), so the pick lifts it
    fn demoted(&self, text: &[u16]) -> bool {
        let simplified = (self.p.simplify)(text);
        self.habits().demotes(&self.code(), &simplified)
    }

    fn demote(&mut self, i: i32, on: bool) -> Snapshot {
        let item = usize::try_from(i).ok().and_then(|i| self.found.get(i)).cloned();
        let wanted = if on { Offer::Demote } else { Offer::Undemote };
        let Some(item) = item.filter(|_| self.composing() && self.offers(i).has(wanted)) else {
            return self.snapshot(Text::new(), true);
        };
        let code = self.code();
        self.p.habits.demote(&code, &(self.p.simplify)(&item.text), &[], on);
        self.kept_page()
    }

    fn kept_page(&mut self) -> Snapshot {
        let page = self.pager.page();
        self.update();
        self.pager.keep(page, self.found.len() as i32);
        self.snapshot(Text::new(), true)
    }

    // the reading a word typed split is the user's under, which a user word needs; None for one the dictionary or the
    // user has, the user deleted or blocked
    fn made_reading(&self, text: &[u16]) -> Option<Text> {
        let user = self.model();
        if self.p.words.id(text) != NO_WORD || user.is_some_and(|u| u.has_text(text) || u.blocks_text(text)) {
            return None;
        }
        (self.p.reading_of)(text)
    }

    fn space_takes(&self) -> bool {
        self.p.options.space_picks_prediction
            && !self.composing()
            && !self.predictions.offered.is_empty()
            && !self.space_picked
    }

    fn space_picks(&self, action: &Action) -> bool {
        matches!(action, Action::Key { char: 0x20, .. })
            && self.space_takes()
            && self.now() - self.predictions_at >= SPACE_PICK_AFTER_MS
    }

    // the bar draws as first what a space takes; in its first moments a space is still a space
    fn marked(&self, s: Snapshot) -> Snapshot {
        if !self.p.options.space_picks_prediction || self.composing() || self.predictions.offered.is_empty() {
            return s;
        }
        let takes = self.space_takes();
        Snapshot {
            space_picks: if takes { 0 } else { -1 },
            space_marks: true,
            space_picks_in: if takes { (self.predictions_at + SPACE_PICK_AFTER_MS - self.now()).max(0) } else { 0 },
            ..s
        }
    }

    fn unoffer(&mut self, handled: bool) -> Snapshot {
        self.predictions.unoffer();
        self.pager.reset();
        self.snapshot(Text::new(), handled)
    }

    fn clear(&mut self) {
        self.pattern.clear();
        self.cursor = 0;
        self.pieces.clear();
        self.held = None;
        *self.spans.get_mut() = Spans::default();
        self.found.clear();
        self.asides.clear();
        self.ranks = Ranks::new();
        self.pager.reset();
    }

    fn turn(&mut self, to: i32) -> Snapshot {
        let n = self.shown().len() as i32;
        if self.pager.turn(to, n) {
            self.snapshot(Text::new(), true)
        } else {
            self.snapshot(Text::new(), self.composing())
        }
    }

    fn shown(&self) -> Vec<Text> {
        if self.composing() { self.found.iter().map(|f| f.text.clone()).collect() } else { self.offered_texts() }
    }

    fn snapshot(&self, commit: Text, handled: bool) -> Snapshot {
        let all = self.shown();
        let predicting = !self.composing() && !self.predictions.offered.is_empty();
        let end = |pieces: &[Piece]| pieces.iter().map(|p| p.text.len()).sum::<usize>();
        let (row, picked) = match &self.held {
            None => (self.row(&self.pieces, &[], &self.pattern), end(&self.pieces)),
            Some(h) => (self.row(&self.pieces, &h.after, &h.rest), end(&self.pieces) + h.after[0].text.len()),
        };
        let mut s = Snapshot::new(
            commit,
            row,
            self.pager.of(&all).to_vec(),
            self.pager.page(),
            self.pager.has_previous(),
            self.pager.has_next(all.len() as i32),
            handled,
            predicting,
        );
        s.actionable = predicting || self.composing();
        s.total = all.len() as i32;
        s.first = self.pager.from();
        // a shape is a key, so the places are the keys'
        s.cursor = match self.held {
            Some(_) => picked as i32,
            None if self.cursor < self.pattern.len() => (picked + self.cursor) as i32,
            None => -1,
        };
        s
    }
}

/// The predictor over [p] and [user] (`Predictor(data.model, data.vocabulary, data.dictionary, user, coarse)`).
fn predictor<'a, 'd>(
    p: &'a StrokeParts<'d>,
    user: Option<&'a UserModel<'d>>,
    char_readings: &'a CharReadings,
    after: Text,
) -> Predictor<'a, 'd> {
    Predictor {
        model: &p.data.model,
        vocabulary: &p.data.vocabulary,
        dictionary: Some(&p.data.dictionary),
        user,
        user_weight: PREDICTOR_USER_WEIGHT,
        coarse: Some(&p.coarse),
        char_readings,
        after,
    }
}

impl Session for StrokeSession<'_> {
    fn apply(&mut self, action: &Action) -> Snapshot {
        self.sync();
        self.written_by = None;
        let was = self.offered_texts();
        let verified = self.journal.journal.verified();
        let split = !self.pieces.is_empty() || self.held.is_some() || self.pattern.contains(&StrokeKeys::SEPARATOR);
        let learning = self.learning;
        let s = if self.space_picks(action) {
            self.record(|j, r| j.before(r, action, learning));
            let s = self.pick_prediction(0);
            self.space_picked = true;
            s
        } else {
            self.space_picked = false;
            self.record(|j, r| j.before(r, action, learning));
            self.act(action)
        };
        self.sync();
        self.ran(action, &s, verified, split);
        if self.p.options.space_picks_prediction && !self.predictions.offered.is_empty() && self.offered_texts() != was
        {
            self.predictions_at = self.now();
        }
        self.marked(s)
    }

    fn reads(&self, c: u16) -> bool {
        StrokeKeys::is_screen_key(c)
            || Strokes::KEYS.contains(&c)
            || self.composing() && (c == StrokeKeys::WILDCARD || c == StrokeKeys::SEPARATOR)
            || c == b' ' as u16 && self.space_takes()
    }

    fn learning(&self) -> bool {
        self.learning
    }

    fn set_learning(&mut self, on: bool) {
        // a run is learned from by the field it was typed in, never by the one focused as it ends
        if on != self.learning {
            self.run.leave();
            self.learn_runs();
        }
        self.learning = on;
    }

    fn candidates(&mut self, from: i32, count: i32) -> Vec<Choice> {
        let all = self.shown();
        let from = (from.max(0) as usize).min(all.len());
        let to = (from as i64 + count.max(0) as i64).min(all.len() as i64) as usize;
        all[from..to.max(from)].iter().map(|t| Choice { text: t.clone(), ..Choice::default() }).collect()
    }

    fn template(&mut self, index: i32) -> Option<String> {
        let item = usize::try_from(index).ok().and_then(|i| self.found.get(i)).filter(|_| self.composing())?;
        if self.asides.contains(&item.text) { self.p.clock.template(&lossy(&item.text)) } else { None }
    }

    fn offers(&mut self, index: i32) -> Offers {
        if !self.composing() {
            let blocks = self.p.block.is_some();
            return self.predicting(|pr, p| pr.offers(p, index, blocks, &|_| true));
        }
        let Some(item) = usize::try_from(index).ok().and_then(|i| self.found.get(i)) else { return Offers::NONE };
        if self.asides.contains(&item.text) {
            return Offers::NONE;
        }
        let h = self.habits();
        let keeps = h.learns() && !self.wild() && item.partial.is_none();
        // a word is known by its look, whatever strokes it was typed by; a character under these alone
        let word = code_point_count(&item.text) > 1;
        offer_rules::offers_demoting(
            self.learning,
            || {
                if word {
                    h.knows(&item.text) || h.import_order(&item.text) >= 0 || self.own.borrow().adds(&item.text)
                } else {
                    self.ranks.get(&item.text).is_some_and(|r| r.uses > 0)
                }
            },
            || keeps,
            || h.pinned(&self.code()).is_some_and(|p| p.text == item.text),
            || keeps,
            false,
            index < self.p.options.page_size as i32,
            || self.demoted(&item.text),
        )
    }

    fn why(&mut self, index: i32) -> Option<Why> {
        if !self.composing() {
            return self.predictions.why(self.p.prediction, index);
        }
        let item = usize::try_from(index).ok().and_then(|i| self.found.get(i))?;
        let length = code_point_count(&item.text);
        if self.wild() || item.partial.is_some() && length == 1 || self.asides.contains(&item.text) {
            return None;
        }
        let demoted = self.demoted(&item.text);
        let (h, code) = (self.habits(), self.code());
        let why = table_habit_order::why(h, &code, &item.text, self.ranks.get(&item.text), false, demoted);
        if demoted || why.as_ref().is_some_and(|w| w.tier != Some(Tier::Dictionary)) {
            return why;
        }
        // the order knows uses under these strokes alone: a word listed for being typed or the user's says so
        let tier = if [h.typed_whole(length), h.typed_apart(length)].iter().any(|t| t.contains(&item.text)) {
            Tier::Alone
        } else if self.own.borrow().has(&item.text) {
            Tier::Mine
        } else if self.model().is_some_and(|u| u.imported_entry_of(&item.text, None).is_some()) {
            Tier::Imported
        } else if item.partial.is_some() {
            // under no strokes of its own: no order by use
            Tier::Dictionary
        } else {
            return why;
        };
        Some(Why { tier: Some(tier), code: Some(code), ..Why::default() })
    }

    fn block_scope(&mut self, index: i32) -> Option<BlockScope> {
        let item = usize::try_from(index).ok().and_then(|i| self.found.get(i)).filter(|_| self.composing())?;
        self.blocked_everywhere(&item.text).map(|_| BlockScope::Everywhere)
    }

    fn unseen(&mut self, on: bool) {
        // a piece gone back to stays for the first pick, which is of its list ([Self::pick])
        (self.ending, self.unseen) = (on, false);
    }

    fn pick_kept(&mut self, i: i32) -> Snapshot {
        self.kept = true;
        let s = self.apply(&Action::Pick(i));
        self.kept = false;
        s
    }

    fn picks_held(&self) -> usize {
        self.pieces.len() + self.held.as_ref().map_or(0, |h| h.after.len())
    }

    fn keys_held(&self) -> usize {
        let held =
            self.held.iter().flat_map(|h| h.after[1..].iter().map(|p| p.keys.len() + 1).chain([h.rest.len() + 1]));
        self.pieces.iter().map(|p| p.keys.len() + 1).chain(held).sum::<usize>() + self.pattern.len()
    }

    fn piece_held(&self) -> Option<usize> {
        self.held.as_ref().map(|_| self.pieces.len())
    }

    fn hand_back(&mut self) -> HandedBack {
        self.put_back();
        let keys = self.shown_pattern();
        let (picked, record) = self.put_pieces(true);
        self.clear();
        HandedBack { picked, record, keys }
    }

    fn passed_on(&mut self) {
        self.run.reset();
        self.learn_runs();
        let r = Record { habits: self.p.habits.as_ref(), simplify: &*self.p.simplify };
        self.journal.passed_on(&r);
        self.sync();
        self.predictions.forget_before();
    }

    fn before_cursor(&self) -> Text {
        self.predictions.before.clone()
    }

    fn rank_after(&mut self, before: &[u16]) {
        let learning = self.learning;
        self.predictions.rank_after(before, learning);
    }

    fn rereads(&self) -> bool {
        true
    }

    fn reread(&mut self) -> Option<Snapshot> {
        self.sync();
        if self.composing() {
            *self.spans.get_mut() = Spans::default();
            self.update();
        } else {
            let mut pager = self.pager.clone();
            self.predicting(|pr, p| pr.reread(p, &mut pager));
            self.pager = pager;
        }
        Some(self.snapshot(Text::new(), true))
    }
}

/// What the session's user has learned, as the finder reads it (`allowed`, `ownWords`, `byHabit`); the ranks by use
/// made kept for the long press.
struct Learned<'a, 'd> {
    habits: &'a dyn Habits,
    kind: &'a [u16],
    blocked_under: &'a dyn Fn(&Code) -> HashSet<Text>,
    held: &'a dyn Fn(&[u16]) -> bool,
    user: Option<&'a UserModel<'d>>,
    own: &'a RefCell<OwnWords>,
    merged: Option<&'a MergedByStrokes<'d>>,
    added_texts: &'a dyn Fn() -> Vec<Text>,
    added_changes: &'a dyn Fn() -> i32,
    // the pattern's blocks, read once a list
    blocked: RefCell<Option<(Text, HashSet<Text>)>>,
    ranks: RefCell<Option<Ranks>>,
    simplify: &'a dyn Fn(&[u16]) -> Text,
    page_size: usize,
    coarse: &'a CoarseWords,
    // how many words the dictionary has
    vocabulary: usize,
}

impl Learned<'_, '_> {
    fn code(&self, pattern: &[u16]) -> Code {
        Code::new(self.kind.to_vec(), pattern.to_vec())
    }
}

impl StrokeUser for Learned<'_, '_> {
    fn blocked_under(&self, pattern: &[u16], text: &[u16]) -> bool {
        let mut b = self.blocked.borrow_mut();
        if b.as_ref().is_none_or(|(p, _)| p != pattern) {
            *b = Some((pattern.to_vec(), (self.blocked_under)(&self.code(pattern))));
        }
        b.as_ref().is_some_and(|(_, set)| set.contains(text))
    }

    fn held(&self, text: &[u16]) -> bool {
        (self.held)(text)
    }

    fn blocks_text(&self, text: &[u16]) -> bool {
        self.user.is_some_and(|u| u.blocks_text(text))
    }

    fn own_words(&self, n: usize, matches: &mut dyn FnMut(&[u16]) -> bool) -> Vec<Text> {
        self.own_ids(n, usize::MAX, matches).into_iter().map(|(text, _)| text).collect()
    }

    // most typed first, then those added by hand
    fn own_ids(&self, n: usize, most: usize, matches: &mut dyn FnMut(&[u16]) -> bool) -> Vec<(Text, i32)> {
        let Some(user) = self.user else { return Vec::new() };
        let mut own = self.own.borrow_mut();
        own.read(user);
        own.read_added((self.added_changes)(), self.added_texts);
        let typed = own.of(user, n).iter().filter(|t| matches(t));
        let mut typed: Vec<(f32, i32, &Text)> =
            typed.filter_map(|t| user.own_count(t).map(|(count, id)| (count, id, t))).collect();
        let order = |a: &(f32, i32, &Text), b: &(f32, i32, &Text)| java_compare(b.0, a.0).then(a.1.cmp(&b.1));
        if typed.len() > most {
            typed.select_nth_unstable_by(most, order);
            typed.truncate(most);
        }
        typed.sort_by(order);
        let mut texts: Vec<(Text, i32)> = typed.into_iter().map(|t| (t.2.clone(), t.1)).collect();
        let mut seen: HashSet<Text> = texts.iter().map(|t| t.0.clone()).collect();
        let added = own.added.iter().filter_map(|(_, by)| by.get(n)).flatten();
        for t in added.filter(|t| matches(t)) {
            if texts.len() < most && seen.insert(t.clone()) {
                texts.push((t.clone(), user.ids_of_text(t).first().copied().unwrap_or(NO_WORD)));
            }
        }
        texts
    }

    fn imported(&self, n: usize, matches: &mut dyn FnMut(&[u16]) -> bool) -> Vec<Text> {
        let Some((user, words)) = self.user.and_then(|u| u.imported_words().map(|w| (u, w))) else { return Vec::new() };
        let mut own = self.own.borrow_mut();
        let fit = own.imports(user, words, n).iter().map(|&p| p as usize).filter(|&p| matches(words.text(p)));
        let mut places: Vec<usize> = fit.collect();
        places.sort_by_key(|&p| words.place_order(p));
        let texts = places.into_iter().map(|p| words.text(p));
        // one the user has made theirs, or the dictionary's, has its place already
        texts.filter(|t| user.imported_entry_of(t, None).is_some()).take(MAX_FOUND).map(<[u16]>::to_vec).collect()
    }

    fn merged(
        &self,
        strokes: &Strokes,
        parts: &[Vec<u16>],
        sets: &[Rc<CharSet>],
        fits: &mut dyn FnMut(&[u16]) -> bool,
    ) -> Vec<Text> {
        let Some(words) = self.user.and_then(UserModel::merged) else { return Vec::new() };
        let Some(file) = self.merged.and_then(|by_strokes| by_strokes(words)) else { return Vec::new() };
        let found = find_ids(&file, &**words, strokes, parts, sets, MAX_LOOKED);
        found.map(|place| words.text(place as i32)).filter(|t| fits(t)).take(MAX_FOUND).collect()
    }

    fn unasked(&self, word: i32) -> bool {
        self.coarse.unasked(word, self.user.map(|u| u as &dyn UserWords), self.vocabulary)
    }

    fn stamp(&self) -> (i64, i64) {
        // both only grow, so their sum changes with either
        let (serial, changes) =
            self.user.map_or((0, 0), |u| (u.serial(), i64::from(u.changes) + i64::from(u.counts_version)));
        (serial, changes << 32 | i64::from((self.added_changes)()))
    }

    fn typed_whole(&self, n: usize) -> Arc<Vec<Text>> {
        self.habits.typed_whole(n)
    }

    fn typed_apart(&self, n: usize) -> Arc<Vec<Text>> {
        self.habits.typed_apart(n)
    }

    fn used(&self, pattern: &[u16]) -> Vec<Text> {
        let code = self.code(pattern);
        let mut texts: Vec<Text> = self.habits.used(&code).into_iter().map(|w| w.text).collect();
        texts.extend(self.habits.pinned(&code).map(|w| w.text));
        texts
    }

    // the order by use and pins under the strokes as typed
    fn by_habit(&self, pattern: &[u16], texts: Vec<Text>) -> Vec<Text> {
        let code = self.code(pattern);
        let mut order: Vec<usize> = (0..texts.len()).collect();
        let text = |i: usize| texts[i].clone();
        let reach = texts.len().min(RERANKED);
        if let Some((placed, r)) =
            table_habit_order::order(self.habits, &code, &[], None, false, &order, reach, &|_| true, &|_| false, &text)
        {
            order = placed;
            *self.ranks.borrow_mut() = Some(r);
        }
        let pinned = self.habits.pinned(&code).map(|w| w.text);
        let order = table_habit_order::pinned_first(order, pinned.as_deref(), &text);
        let listed: Vec<Text> = order.into_iter().map(|i| texts[i].clone()).collect();
        if !self.habits.demotes_any() {
            return listed;
        }
        let demoted: HashSet<Text> = self.habits.demoted(&code).into_iter().map(|w| w.text).collect();
        if demoted.is_empty() {
            return listed;
        }
        let moved = |t: &Text| pinned.as_ref() != Some(t) && demoted.contains(&(self.simplify)(t));
        crate::session::demotions::place(&listed, 0, self.page_size, moved, |_| false)
    }
}
