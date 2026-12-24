// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! English typed a word at a time (`EnglishSession`).

use super::autocorrect::Autocorrect;
use super::blocks::EnglishBlocks;
use super::chars::{is_upper, lower, lowercase, upper, uppercase};
use super::corrections::{Corrections, Made};
use super::data::{EnglishData, key};
use super::decoder::{EnglishDecoder, EnglishScorer, MAX_KEYS, Suggestion, TypingCosts};
use super::glide_decoder::GlideDecoder;
use super::java_compare;
use super::nine_key_words::{NineFound, NineKeyWords};
use super::phrases::EnglishPhrases;
use super::text::{self as english_text, CONTEXT_CHARS, START, is_word};
use super::typed_keys::TypedKeys;
use super::user::EnglishUser;
use crate::data::{NO_WORD, Trigrams};
use crate::glide::{GlideLayout, GlidePath as Path, Weights};
use crate::lattice::CoarseWords;
use crate::learn::EnCommit;
use crate::pinyin::{NineKeyLetters, Touch};
use crate::session::{Action, Choice, Context, ERASED, GlidePath, Offers, Pager, Session, Snapshot, offer_rules};
use crate::text::{Text, is_letter, is_letter_or_digit, is_whitespace, marks::is_mark, u16s};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// `EnglishSession.DEFAULT_PAGE_SIZE`.
pub const DEFAULT_PAGE_SIZE: i32 = 5;
/// `EnglishSession.SUGGESTED`: words offered besides the typed one.
pub const SUGGESTED: usize = 9;

// brackets a quote after opens one: ("hi"); after these a glided word gets a space before it
const SPACED_AFTER: &str = ".,!?;:";
const GLIDE_SEARCHED: usize = 30;
const SWAPPED: &str = ".,!?;:";
const CLOSING: &str = ")]}";
const QUOTES: &str = "\"'";
const OPENING: &str = "([{";
// with nothing known before the cursor (after a Reset, Enter, arrow), the app's Backspaces can still take back a
// word; 128: an address read off it (a long URL); the trailing spaces keep CONTEXT_CHARS - 128 of room
const EDGE_CHARS: usize = 128;

// how much likelier than in lower case (log10) a word with a capital is a name: Twitter, Winfrey
const NAME_MARGIN: f32 = 0.6;
// how much likelier (log10) the words before make a capital than its lower case for it to stay first: from the US
const CAPITAL_MARGIN: f32 = 0.35;

const SPACE: u16 = b' ' as u16;
const APOSTROPHE: u16 = b'\'' as u16;
const HYPHEN: u16 = b'-' as u16;
const RIGHT_QUOTE: u16 = 0x2019;
const TAB: u16 = b'\t' as u16;

fn among(set: &str, c: u16) -> bool {
    set.encode_utf16().any(|x| x == c)
}

fn is_mark_char(c: u16) -> bool {
    among(SWAPPED, c) || among(CLOSING, c) || among(QUOTES, c)
}

fn is_nine_digit(c: u16) -> bool {
    (b'2' as u16..=b'9' as u16).contains(&c)
}

fn is_ascii_letter(c: u16) -> bool {
    (b'a' as u16..=b'z' as u16).contains(&c) || (b'A' as u16..=b'Z' as u16).contains(&c)
}

fn letter_or_digit(c: u16) -> bool {
    is_letter_or_digit(c as u32)
}

fn cat(a: &[u16], b: &[u16]) -> Text {
    let mut t = Vec::with_capacity(a.len() + b.len());
    t.extend_from_slice(a);
    t.extend_from_slice(b);
    t
}

fn drop_last(t: &[u16], n: usize) -> Text {
    t[..t.len().saturating_sub(n)].to_vec()
}

fn take_last(t: &[u16], n: usize) -> Text {
    t[t.len().saturating_sub(n)..].to_vec()
}

// a word with a capital inside keeps its own: iPhone is no IPhone
fn first_upper(w: &[u16]) -> Text {
    let mut w = w.to_vec();
    if !w.iter().skip(1).any(|&c| is_upper(c))
        && let Some(c) = w.first_mut()
    {
        *c = upper(*c);
    }
    w
}

fn first_lower(w: &[u16]) -> Text {
    let mut w = w.to_vec();
    if let Some(c) = w.first_mut() {
        *c = lower(*c);
    }
    w
}

// `distinct()`: each once, first first
fn distinct(list: Vec<Text>) -> Vec<Text> {
    let mut seen = HashSet::new();
    list.into_iter().filter(|t| seen.insert(t.clone())).collect()
}

fn get<T>(list: &[T], index: i32) -> Option<&T> {
    usize::try_from(index).ok().and_then(|i| list.get(i))
}

// `sortedByDescending { it.second }`, stable
fn by_score(list: &mut [(Text, f32)]) {
    list.sort_by(|a, b| java_compare(b.1, a.1));
}

/// `capitalI`: i and i' as I.
fn capital_i(s: &[u16]) -> Text {
    let i = b'i' as u16;
    if s == [i] || s.len() >= 2 && s[0] == i && s[1] == APOSTROPHE {
        let mut t = s.to_vec();
        t[0] = b'I' as u16;
        t
    } else {
        s.to_vec()
    }
}

/// `howOf`.
fn how_of(word: &[u16], typed: &[u16]) -> i32 {
    if word != typed { EnCommit::AUTOCORRECTED } else { EnCommit::TYPED }
}

/// `inAddress`: a plain text field holding an email or web address: its dots are the address's, with no space or
/// correction.
fn in_address(before: &[u16]) -> bool {
    let from = before.iter().rposition(|&c| is_whitespace(c) || c > b'~' as u16).map_or(0, |i| i + 1);
    let run = String::from_utf16_lossy(&lowercase(&before[from..]));
    run.contains('@') || run.contains("://") || run == "www" || run.starts_with("www.")
}

/// Whether [before] ends in a word's part: a letter, or an apostrophe after one.
fn inside_word(before: &[u16]) -> bool {
    match before {
        [.., c, q] if *q == APOSTROPHE || *q == RIGHT_QUOTE => is_ascii_letter(*c),
        [.., c] => is_ascii_letter(*c),
        [] => false,
    }
}

/// `quoteOpenIn`: the last quote not inside a word (don't) opens after a space, bracket or the field start, closes
/// after a word or punctuation; with the start unknown the first one may be a close.
fn quote_open_in(text: &[u16], q: u16, start_known: bool) -> bool {
    let in_word =
        |i: usize| i > 0 && letter_or_digit(text[i - 1]) && text.get(i + 1).is_some_and(|&c| letter_or_digit(c));
    let mut open = false;
    for i in 0..text.len() {
        if text[i] != q || in_word(i) {
            continue;
        }
        open = if i == 0 { start_known } else { is_whitespace(text[i - 1]) || among(OPENING, text[i - 1]) };
    }
    open
}

/// `endOf`: the text's end, its trailing spaces within [CONTEXT_CHARS].
fn end_of(text: &[u16]) -> Text {
    let end = text.iter().rposition(|&c| !is_whitespace(c)).map_or(0, |i| i + 1);
    let kept = &text[end.saturating_sub(EDGE_CHARS)..end];
    let room = CONTEXT_CHARS.saturating_sub(kept.len());
    let tail = &text[end..];
    cat(kept, &tail[..tail.len().min(room)])
}

/// `withoutLast`: one code point off.
fn without_last(text: &[u16]) -> Text {
    let n = text.len();
    if n == 0 {
        return Vec::new();
    }
    let pair = n >= 2 && (0xDC00..0xE000).contains(&text[n - 1]) && (0xD800..0xDC00).contains(&text[n - 2]);
    text[..n - if pair { 2 } else { 1 }].to_vec()
}

/// `endsInCluster`: a combining mark, ZWJ, anything outside the BMP, or a CR: an editor's Backspace may not take it
/// by code point.
fn ends_in_cluster(text: &[u16]) -> bool {
    let n = text.len();
    if n == 0 {
        return false;
    }
    let last = text[n - 1];
    let c = if n >= 2 && (0xDC00..0xE000).contains(&last) && (0xD800..0xDC00).contains(&text[n - 2]) {
        0x10000 + ((u32::from(text[n - 2]) - 0xD800) << 10) + (u32::from(last) - 0xDC00)
    } else {
        u32::from(last)
    };
    c > 0xFFFF || c == 0x200D || c == 0x0D || is_mark(c)
}

/// `offeredOf`: asks for more where some are dropped, so none leave a gap.
fn offered_of(
    limit: usize,
    offered: impl Fn(i32) -> bool,
    mut find: impl FnMut(usize) -> Vec<Suggestion>,
) -> Vec<Suggestion> {
    let mut asked = limit;
    loop {
        let found = find(asked);
        let n = found.len();
        let mut kept: Vec<Suggestion> = found.into_iter().filter(|s| offered(s.word)).collect();
        if kept.len() >= limit || n < asked {
            kept.truncate(limit);
            return kept;
        }
        asked *= 2;
    }
}

/// The scores the decoders read (`EnglishSession.scored`): the model's, with the user's counts for their words.
struct Scoring<'d> {
    data: &'d EnglishData<'d>,
    user: Rc<EnglishUser>,
    // sorted, so a search finds an id at once
    user_ids: RefCell<Vec<i32>>,
    // the user's words the data lacks, sorted, so equal scores rank alike in both engines
    user_only: RefCell<Rc<Vec<Text>>>,
    user_seen: Cell<i32>,
    scored_prev: RefCell<Option<Text>>,
    // within a search: the user's words were checked at its start, and the log does not change during one
    searching: Cell<bool>,
    // the trigram run looked up once for the thousands of words a search scores
    trigrams: Cell<Option<(i64, Trigrams)>>,
}

impl Scoring<'_> {
    /// `refreshUser`.
    fn refresh_user(&self) {
        let changes = self.user.changes();
        if self.user_seen.get() == changes {
            return;
        }
        self.user_seen.set(changes);
        let mut ids = HashSet::new();
        let mut only = Vec::new();
        for word in self.user.words() {
            let id = self.data.id(&word);
            if id != NO_WORD {
                ids.insert(id);
            } else if self.data.id(&first_lower(&word)) == NO_WORD {
                only.push(word);
            }
        }
        let mut ids: Vec<i32> = ids.into_iter().collect();
        ids.sort_unstable();
        only.sort();
        *self.user_ids.borrow_mut() = ids;
        *self.user_only.borrow_mut() = Rc::new(only);
    }

    fn user_only(&self) -> Rc<Vec<Text>> {
        self.refresh_user();
        self.user_only.borrow().clone()
    }

    /// `scored`.
    fn scored(&self, context: i64, word: i32) -> f32 {
        let model = &self.data.model;
        let trigrams = match self.trigrams.get() {
            Some((c, t)) if c == context => t,
            _ => {
                let t = model.trigrams(context);
                self.trigrams.set(Some((context, t)));
                t
            }
        };
        let base = model.score_after(context, trigrams, word);
        // the user's log is behind a lock: once a search, not for each of its thousands of words
        if !self.searching.get() {
            self.refresh_user();
        }
        if self.user_ids.borrow().binary_search(&word).is_err() {
            return base;
        }
        let prev = self.scored_prev.borrow().clone();
        self.user.score(base, prev.as_deref(), &self.data.word_utf16(word))
    }
}

/// A search's scores (`scored` after `scoredPrev` is set): ends with it.
struct Searching<'d>(Rc<Scoring<'d>>);

impl<'d> Searching<'d> {
    fn new(scoring: &Rc<Scoring<'d>>, prev: Option<Text>) -> Self {
        *scoring.scored_prev.borrow_mut() = prev;
        scoring.refresh_user();
        scoring.searching.set(true);
        Searching(scoring.clone())
    }
}

impl Drop for Searching<'_> {
    fn drop(&mut self) {
        self.0.searching.set(false);
    }
}

/// The session's scores as the decoders take them (`EnglishSession.scored`).
#[derive(Clone)]
struct SessionScorer<'d>(Rc<Scoring<'d>>);

impl EnglishScorer for SessionScorer<'_> {
    fn score(&self, context: i64, word: i32) -> f32 {
        self.0.scored(context, word)
    }
}

/// `EnglishSession.Glided`: a glided word committed, the words it was one of, the space before it and the edge
/// before both, and its commits.
#[derive(Clone)]
struct Glided {
    committed: Text,
    words: Vec<Text>,
    lead: Text,
    edge: Text,
    seqs: Vec<i64>,
    shift: bool,
    caps_lock: bool,
}

/// `EnglishSession.Corrected`.
struct Corrected {
    typed: Text,
    committed: Text,
    made: Made,
}

/// `Corrections.Found`, held.
struct Recalled {
    made: Made,
    spaced: bool,
}

impl Recalled {
    fn length(&self) -> usize {
        self.made.word.len() + usize::from(self.spaced)
    }
}

/// What an [EnglishSession] is made of besides its data (`EnglishSession`'s parameters).
pub struct EnglishParts<'d> {
    pub page_size: i32,
    pub costs: TypingCosts,
    pub max_correction: f32,
    pub user: Rc<EnglishUser>,
    pub coarse_words: Vec<String>,
    pub misspellings: &'d HashMap<String, String>,
    pub nine_keys: NineKeyLetters,
    pub phrases: EnglishPhrases,
    pub blocks: Option<Rc<RefCell<EnglishBlocks>>>,
    /// A word picked, or typed before punctuation, takes a space after it.
    pub auto_space: bool,
    /// 句首自动大写: a sentence's first word is offered with a capital.
    pub sentence_caps: bool,
    /// A computer's ([EngineSettings::english_desk](crate::runtime::settings::EngineSettings::english_desk)).
    pub desk: bool,
    /// A word not in the dictionary is corrected; off, what was typed is first and goes in.
    pub autocorrect: bool,
}

impl<'d> EnglishParts<'d> {
    /// The Kotlin constructor's defaults, with no coarse words.
    pub fn new(user: Rc<EnglishUser>) -> Self {
        EnglishParts {
            page_size: DEFAULT_PAGE_SIZE,
            costs: TypingCosts::default(),
            max_correction: super::MAX_CORRECTION,
            user,
            coarse_words: Vec::new(),
            misspellings: super::misspellings(),
            nine_keys: NineKeyLetters::standard().clone(),
            phrases: EnglishPhrases::none(),
            blocks: None,
            auto_space: true,
            sentence_caps: true,
            desk: false,
            autocorrect: true,
        }
    }
}

/// English typed a word at a time, as Gboard (`EnglishSession`): the typed word and what it may be
/// ([EnglishDecoder]), scored after the words before the cursor. A non-word is corrected (dont as don't, teh as the)
/// and space commits it; backspace right after takes it back, and that word is never corrected again. A committed
/// word gets a space and predictions; punctuation right after moves the space behind it, a second space makes a
/// full stop.
///
/// Keys it does not [read](Session::reads) are the app's. The text before the cursor is kept only while learning. On
/// the nine keys each key is any of its letters, exact length first, as old T9, with no slip correction or editing.
pub struct EnglishSession<'d> {
    data: Option<&'d EnglishData<'d>>,
    costs: TypingCosts,
    user: Rc<EnglishUser>,
    misspellings: &'d HashMap<String, String>,
    max_correction: f32,
    scoring: Option<Rc<Scoring<'d>>>,
    decoder: Option<EnglishDecoder<'d, 'd, SessionScorer<'d>>>,
    nine: Option<NineKeyWords<'d, 'd, SessionScorer<'d>>>,
    glider: Option<GlideDecoder<'d, 'd, SessionScorer<'d>>>,
    coarse: CoarseWords,
    misspelt: HashSet<i32>,
    nine_keys: NineKeyLetters,
    phrases: EnglishPhrases,
    blocks: Option<Rc<RefCell<EnglishBlocks>>>,
    input: TypedKeys,
    cursor: usize,
    // a long-pressed letter keeps the word the nine keys' though no digit is left
    pinned: bool,
    candidates: Rc<Vec<Text>>,
    pager: Pager,
    correction: Option<Text>,
    corrected: Option<Corrected>,
    // the word a correction taken back gave back: kept as typed while it is that, learned already
    reverted: Option<Text>,
    // the input goes on with a word before the cursor (inform, then ation): neither corrected nor learned
    tail: bool,
    corrections: Corrections,
    recalled: Option<Recalled>,
    // what this session committed last while the cursor stayed after it: a trailing space is its own to take back
    last: Text,
    // the end of the text before the cursor: from the app's Action::Context if [known], else only what was committed
    recent: Text,
    known: bool,
    cut: bool,
    // where the field's own text starts in [recent], -1 if absent: before it, text from before the field cleared
    // itself, for scoring only
    cleared_at: i32,
    // that text is the user's own typing, and no key has since shown it to be gone ([Context::typed])
    typed_on: bool,
    // the end of the text before the cursor, learning or not, for Backspaces, glide spacing and capitals; never learned
    edge: Text,
    learning: bool,
    glided: Option<Glided>,
    // off: a pick or a word before punctuation goes in bare; the space key, a double space and a glide as ever
    auto_space: bool,
    // [auto_space] off, a word just picked: the space the user types after it is taken as the session's own
    picked_bare: bool,
    // off: a word predicted at a sentence's start is as in its middle
    sentence_caps: bool,
    // Enter or an arrow put the word before the cursor in, and nothing has been told or written since: the cursor may
    // no more be behind it
    ended_raw: bool,
    desk: bool,
    autocorrect: bool,
}

impl<'d> EnglishSession<'d> {
    pub fn new(data: Option<&'d EnglishData<'d>>, parts: EnglishParts<'d>) -> Self {
        let scoring = data.map(|d| {
            Rc::new(Scoring {
                data: d,
                user: parts.user.clone(),
                user_ids: RefCell::new(Vec::new()),
                user_only: RefCell::new(Rc::new(Vec::new())),
                user_seen: Cell::new(-1),
                scored_prev: RefCell::new(None),
                searching: Cell::new(false),
                trigrams: Cell::new(None),
            })
        });
        let scorer = || SessionScorer(scoring.clone().expect("data"));
        let decoder = data.map(|d| EnglishDecoder::new(d, parts.costs, None, None, 0.0, scorer()));
        let nine = data.map(|d| NineKeyWords::new(d, &parts.nine_keys, NineKeyWords::<SessionScorer>::SLIP, scorer()));
        let glider = data.map(|d| GlideDecoder::new(d, scorer(), Weights::default()));
        let coarse = data.map_or_else(CoarseWords::default, |d| CoarseWords::of(&parts.coarse_words, |w| d.id_of(w)));
        let misspelt = data.map_or_else(HashSet::new, |d| {
            parts.misspellings.keys().map(|w| d.id_of(w)).filter(|&id| id != NO_WORD).collect()
        });
        EnglishSession {
            data,
            costs: parts.costs,
            user: parts.user,
            misspellings: parts.misspellings,
            max_correction: parts.max_correction,
            scoring,
            decoder,
            nine,
            glider,
            coarse,
            misspelt,
            nine_keys: parts.nine_keys,
            phrases: parts.phrases,
            blocks: parts.blocks,
            input: TypedKeys::default(),
            cursor: 0,
            pinned: false,
            candidates: Rc::new(Vec::new()),
            pager: Pager::new(parts.page_size),
            correction: None,
            corrected: None,
            reverted: None,
            tail: false,
            corrections: Corrections::default(),
            recalled: None,
            last: Text::new(),
            recent: Text::new(),
            known: false,
            cut: false,
            cleared_at: -1,
            typed_on: false,
            edge: Text::new(),
            learning: true,
            glided: None,
            auto_space: parts.auto_space,
            desk: parts.desk,
            autocorrect: parts.autocorrect,
            picked_bare: false,
            sentence_caps: parts.sentence_caps,
            ended_raw: false,
        }
    }

    fn set(&mut self, list: Vec<Text>) {
        self.candidates = Rc::new(list);
    }

    fn scoring(&self) -> &Scoring<'d> {
        self.scoring.as_deref().expect("data")
    }

    // a coarse word the user typed is theirs to offer; a misspelling once theirs is never corrected
    fn offered(&self, word: i32) -> bool {
        let data = self.data.expect("data");
        let text = || data.word_utf16(word);
        // most users block nothing: no text to build then
        if self.blocks.as_ref().is_some_and(|b| !b.borrow().is_empty()) && self.blocked(&text()) {
            return false;
        }
        let misspelling = self.misspelt.contains(&word);
        if !misspelling && !self.coarse.has(word) {
            return true;
        }
        if misspelling { self.user.never_corrected(&text()) } else { self.user.count(&text()) > 0.0 }
    }

    fn nine_keyed(&self) -> bool {
        !self.input.is_empty() && (self.pinned || self.input.keys().iter().any(|&c| is_nine_digit(c)))
    }

    // the nine keys' first letters where no word fits: a guess, not a word
    fn guessed(&self) -> bool {
        self.phrases.no_word(&self.candidates) && self.input.keys().iter().any(|&c| is_nine_digit(c))
    }

    fn act(&mut self, action: &Action) -> Snapshot {
        match action {
            Action::Key { char, touch, .. } => self.key(*char, touch.clone()),
            Action::Glide { glide, .. } => self.glide(glide.as_ref()),
            Action::Backspace => self.backspace(),
            Action::Select(i) => self.select(*i),
            Action::Pick(i) => self.pick(*i),
            Action::NextPage => self.turn(self.pager.page() + 1),
            Action::PreviousPage => self.turn(self.pager.page() - 1),
            Action::CommitRaw => self.commit_raw(),
            Action::NineKey { digit, upper, touch } => self.nine_key(*digit, *upper, touch.clone()),
            Action::Cursor(at) | Action::Tap(at) => self.cursor(*at),
            // the keyboard commits the word on an arrow (Keyboard.whileComposing): none comes here
            Action::Step(_) => self.snapshot(Text::new(), false, 0),
            Action::Context(c) => self.context(c),
            Action::Reset => {
                self.forget_text();
                self.shown()
            }
            Action::Forget(i) => self.forget(*i),
            Action::Unpin(i) => self.unpin(*i),
            Action::Block(i) => self.block(*i),
            Action::DropPredictions => {
                self.unoffer();
                self.shown()
            }
            Action::Ink { .. }
            | Action::Stroke(_)
            | Action::Pin(_)
            | Action::Demote { .. }
            | Action::Shown(_)
            | Action::Syllable { .. }
            | Action::Letter { .. }
            | Action::LookUp => self.shown(),
        }
    }

    fn commit_raw(&mut self) -> Snapshot {
        if self.input.is_empty() {
            return self.snapshot(Text::new(), false, 0);
        }
        let typed = self.typed_word();
        let mut s = self.commit(&typed, false, &typed, None, self.desk);
        self.ended_raw = true;
        s.handled = false;
        s
    }

    fn unoffer(&mut self) {
        self.set(Vec::new());
        self.pager.reset();
    }

    fn cursor(&mut self, at: i32) -> Snapshot {
        if self.input.is_empty() || self.nine_keyed() {
            return self.snapshot(Text::new(), false, 0);
        }
        self.cursor = at.clamp(0, self.input.len() as i32) as usize;
        self.shown()
    }

    // 从自定义词组中删除 is an unpin (LearningMenu): only phrases are pinned here
    fn unpin(&mut self, index: i32) -> Snapshot {
        let candidates = self.candidates.clone();
        if self.phrases.delete(&candidates, index) {
            self.read();
        }
        self.shown()
    }

    fn learned_as(&self, text: &[u16]) -> Option<Text> {
        if self.user.count(text) > 0.0 {
            return Some(text.to_vec());
        }
        let lower = first_lower(text);
        (self.user.count(&lower) > 0.0).then_some(lower)
    }

    // if no word fits, the typed word stays and the glide decodes after it as if space ended it
    fn glide(&mut self, glide: Option<&GlidePath>) -> Snapshot {
        let Some(glide) = glide else { return self.shown() };
        if self.glider.is_none() {
            return self.shown();
        }
        self.leave_raw();
        // must stay in step with key(' ') below
        let ending = if self.input.is_empty() {
            Text::new()
        } else {
            cat(&self.correction.clone().unwrap_or_else(|| self.typed_word()), &[SPACE])
        };
        let last_char =
            if self.recent.len() as i32 == self.cleared_at { None } else { self.recent.last().or(self.edge.last()) };
        let space: Text = if ending.is_empty() && last_char.is_some_and(|&c| self.spaced_after(c)) {
            vec![SPACE]
        } else {
            Vec::new()
        };
        let ahead = if self.learning { cat(&cat(&self.recent, &ending), &space) } else { self.recent.clone() };
        let context = english_text::context(&ahead, self.known && !self.cut);
        let words = self.glide_words(glide, &context);
        let Some(word) = words.first().cloned() else { return self.shown() };
        let ended = if ending.is_empty() { Text::new() } else { self.key(SPACE, None).commit };
        let before = self.edge.clone();
        self.corrected = None;
        self.wrote(&space);
        let seqs = self.learn(&word, &word, EnCommit::TYPED);
        let made = cat(&word, &[SPACE]);
        self.last = made.clone();
        self.wrote(&made);
        self.glided = Some(Glided {
            committed: made.clone(),
            words: words.clone(),
            lead: space.clone(),
            edge: before,
            seqs,
            shift: glide.shift,
            caps_lock: glide.caps_lock,
        });
        self.set(words);
        self.pager.reset();
        self.snapshot(cat(&cat(&ended, &space), &made), true, 0)
    }

    fn glide_words(&mut self, glide: &GlidePath, before: &[String]) -> Vec<Text> {
        let data = self.data.expect("data");
        let context = self.decoder.as_ref().expect("data").context(before);
        let prev = self.previous(before);
        let _search = Searching::new(self.scoring.as_ref().expect("data"), prev.clone());
        let layout = GlideLayout::new(&glide.keys);
        let decoded = self.glider.as_mut().expect("data").decode(&glide.path, &layout, context, GLIDE_SEARCHED);
        let mut found: Vec<(Text, f32)> = decoded
            .into_iter()
            .filter(|s| self.offered(s.word))
            .map(|s| (data.word_utf16(s.word), s.score()))
            .collect();
        found.extend(self.own_glided(glide, &layout, prev.as_deref()));
        by_score(&mut found);
        let words = found
            .into_iter()
            // a capital only where Shift gives one: the data's sentence-start "Hello" is "hello"; a name keeps its own
            .map(|(w, _)| capital_i(&self.in_sentence(&w, true)))
            .map(|w| {
                if glide.caps_lock {
                    uppercase(&w)
                } else if glide.shift {
                    first_upper(&w)
                } else {
                    w
                }
            })
            .collect();
        let mut words = distinct(words);
        words.truncate(SUGGESTED + 1);
        words
    }

    // the user's words the data lacks, which the glide's trie has not: scored by the user's counts alone
    fn own_glided(&self, glide: &GlidePath, layout: &GlideLayout, prev: Option<&[u16]>) -> Vec<(Text, f32)> {
        let only = self.scoring().user_only();
        if only.is_empty() {
            return Vec::new();
        }
        let mut path = Path::new(&glide.path, layout, Weights::default(), MAX_KEYS);
        if path.points == 0 {
            return Vec::new();
        }
        only.iter()
            .filter(|w| !self.blocked(w))
            .filter_map(|word| {
                let key = key(word);
                let fits = (1..=MAX_KEYS).contains(&key.len()) && key.iter().enumerate().all(|(i, &k)| path.step(i, k));
                let cost = if fits { path.cost(key.len()) } else { None };
                cost.map(|c| (word.clone(), self.user.score(f32::NEG_INFINITY, prev, word) - c))
            })
            .collect()
    }

    fn unglide(&mut self, g: &Glided, other: Option<Text>) -> Snapshot {
        self.recent = drop_last(&self.recent, g.committed.len());
        for &seq in &g.seqs {
            self.user.undo(seq);
        }
        let Some(other) = other else {
            self.recent = drop_last(&self.recent, g.lead.len());
            self.edge = g.edge.clone();
            self.last = Text::new();
            self.set(Vec::new());
            return self.snapshot(Text::new(), true, (g.committed.len() + g.lead.len()) as i32);
        };
        self.edge = end_of(&drop_last(&self.edge, g.committed.len()));
        let seqs = self.learn(&other, &other, EnCommit::PICKED);
        let made = cat(&other, &[SPACE]);
        self.last = made.clone();
        self.wrote(&made);
        self.glided = Some(Glided {
            committed: made.clone(),
            words: g.words.clone(),
            lead: g.lead.clone(),
            edge: g.edge.clone(),
            seqs,
            ..*g
        });
        self.snapshot(made, true, g.committed.len() as i32)
    }

    fn context(&mut self, action: &Context) -> Snapshot {
        self.forget_text();
        if !action.cleared {
            self.edge = end_of(&action.before);
        }
        self.last = action.wrote.clone();
        self.picked_bare = !self.auto_space && self.last.last().is_some_and(|&c| letter_or_digit(c));
        if self.learning {
            self.recent = take_last(&action.before, CONTEXT_CHARS);
            self.known = true;
            self.cut = action.before.len() >= Context::HOST_CHARS;
            if action.cleared {
                if self.recent.last().is_some_and(|&c| !is_whitespace(c)) {
                    self.recent.push(SPACE);
                }
                self.cleared_at = self.recent.len() as i32;
                self.typed_on = action.typed;
            } else if action.offers {
                self.recalled =
                    self.corrections.at(&action.before).map(|f| Recalled { made: f.made.clone(), spaced: f.spaced });
                if let Some(r) = &self.recalled {
                    self.candidates = Rc::new(vec![r.made.typed.clone()]);
                }
            }
        }
        self.shown()
    }

    fn recall(&mut self, found: Recalled) -> Snapshot {
        let m = &found.made;
        self.corrections.remove(m);
        self.recent = drop_last(&self.recent, found.length());
        self.edge = end_of(&drop_last(&self.edge, found.length()));
        // past the log's last UNDOABLE commits an undo finds nothing: the corrected word stays counted (accepted)
        for &seq in &m.seqs {
            self.user.undo(seq);
        }
        self.learn(&m.typed, &m.typed, EnCommit::REVERTED);
        let made = if found.spaced { cat(&m.typed, &[SPACE]) } else { m.typed.clone() };
        self.last = made.clone();
        self.wrote(&made);
        self.set(Vec::new());
        self.pager.reset();
        self.snapshot(made, true, found.length() as i32)
    }

    fn blocked(&self, word: &[u16]) -> bool {
        self.blocks.as_ref().is_some_and(|b| b.borrow().has(word))
    }

    // an offered word, not the typed letters; on the nine keys only all-pinned letters are kept so; nor a just-glided
    // word
    fn blockable(&self, index: i32) -> bool {
        let Some(word) = get(&self.candidates, index) else { return false };
        let as_typed = if self.nine_keyed() {
            !self.input.keys().iter().any(|&c| is_nine_digit(c)) && *word == self.own_i(self.input.keys())
        } else {
            *word == self.typed_word()
        };
        let just_glided = self.input.is_empty()
            && self.glided.as_ref().is_some_and(|g| g.committed == self.last && g.committed == cat(word, &[SPACE]));
        self.learning && self.blocks.is_some() && is_word(word) && !(!self.input.is_empty() && as_typed) && !just_glided
    }

    fn block_at(&mut self, index: i32) -> Option<Text> {
        let word = get(&self.candidates, index)?.clone();
        if !self.blockable(index) {
            return None;
        }
        let known = |w: &[u16]| self.data.map_or(-1, |d| d.id(w)) >= 0 || self.user.count(w) > 0.0;
        let small = lowercase(&word);
        let written = [first_lower(&word), small.clone(), first_upper(&small)];
        // the data has Hello and hello: shown for the capital typed, it is hello that is meant
        let form = written.into_iter().find(|w| small != word && *w != word && known(w) && self.cased(w) == word);
        // IPHONE, typed in capitals, is the data's or the user's iPhone
        let form = form.or_else(|| {
            let same = |w: &Text| !known(&word) && lowercase(w) == small && self.cased(w) == word;
            let data = self.data.into_iter().flat_map(|d| d.spelt(&key(&word)).into_iter().map(|id| d.word_utf16(id)));
            data.chain(self.user.words()).find(same)
        });
        let mut blocks = self.blocks.as_ref().expect("blocks").borrow_mut();
        match form {
            Some(w) => blocks.block(&[w]),
            None => blocks.block_shown(&word, known),
        };
        drop(blocks);
        Some(word)
    }

    // [word] as the list has it now: in the case typed or glided, or after a sentence's start
    fn cased(&self, word: &[u16]) -> Text {
        if self.nine_keyed() {
            let shifted: Vec<bool> = (0..self.input.len()).map(|i| self.input.upper(i)).collect();
            return NineKeyWords::<SessionScorer>::in_case(&self.nine_word(word), self.input.keys(), &shifted);
        }
        if !self.input.is_empty() {
            return self.in_case(word);
        }
        match self.glided.as_ref().filter(|g| g.committed == self.last) {
            Some(g) if g.caps_lock => uppercase(word),
            Some(g) if g.shift => first_upper(word),
            Some(_) => word.to_vec(),
            None if self.before().last().is_some_and(|w| w == START) => self.at_start(word),
            None => word.to_vec(),
        }
    }

    fn block(&mut self, index: i32) -> Snapshot {
        let gone = self.block_at(index).is_some();
        self.shown_without(gone)
    }

    fn block_glided(&mut self, g: &Glided, index: i32) -> Snapshot {
        let Some(word) = self.block_at(index) else { return self.shown() };
        let mut words = g.words.clone();
        if let Some(i) = words.iter().position(|w| *w == word) {
            words.remove(i);
        }
        self.glided = Some(Glided { words, ..g.clone() });
        let mut candidates = (*self.candidates).clone();
        if let Some(i) = candidates.iter().position(|w| *w == word) {
            candidates.remove(i);
        }
        self.set(candidates);
        self.shown()
    }

    fn forget(&mut self, index: i32) -> Snapshot {
        let gone = get(&self.candidates, index).and_then(|w| self.learned_as(w));
        if let Some(w) = &gone {
            self.user.forget(w);
        }
        self.shown_without(gone.is_some())
    }

    fn shown_without(&mut self, gone: bool) -> Snapshot {
        if gone {
            if self.input.is_empty() {
                let p = self.predictions();
                self.set(p);
            } else {
                self.read();
            }
        }
        self.shown()
    }

    fn begin(&mut self) {
        self.set(Vec::new());
        self.pinned = false;
        self.leave_raw();
        self.tail = inside_word(&self.edge) && !self.ended_raw;
    }

    // a sensitive field tells no text after the Enter: what was before it is not before the cursor
    fn leave_raw(&mut self) {
        if self.ended_raw && !self.learning {
            self.edge = Text::new();
        }
    }

    fn nine_key(&mut self, digit: u16, upper: bool, touch: Option<Touch>) -> Snapshot {
        let letter = is_ascii_letter(digit);
        if !letter && (!is_nine_digit(digit) || self.nine_keys.letters(digit).is_empty()) {
            return self.shown();
        }
        self.corrected = None;
        if self.input.is_empty() {
            self.begin();
        }
        self.pinned = self.pinned || letter;
        self.input.append(digit, upper, touch);
        self.cursor = self.input.len();
        self.read();
        self.shown()
    }

    fn key(&mut self, c: u16, touch: Option<Touch>) -> Snapshot {
        self.corrected = None;
        if self.reads(c) {
            if self.input.is_empty() {
                self.begin();
            }
            self.input.insert(self.cursor, c, touch);
            self.cursor += 1;
            self.read();
            return self.shown();
        }
        if self.input.is_empty() && self.joins(c) {
            self.last = Text::new();
            self.recent = drop_last(&self.recent, 1);
            self.edge = end_of(&drop_last(&self.edge, 1));
            self.wrote(&[c]);
            self.set(Vec::new());
            return self.snapshot(vec![c], true, 1);
        }
        if !self.input.is_empty() && self.desk {
            return self.ended_on_desk(c);
        }
        if !self.input.is_empty() {
            let typed = self.typed_word();
            let dotted = c == b'.' as u16 && in_address(&cat(&self.edge, &typed));
            let swapped = among(SWAPPED, c) && !dotted;
            let word = if c == SPACE || swapped {
                self.correction.clone().unwrap_or_else(|| typed.clone())
            } else {
                typed.clone()
            };
            if c == SPACE {
                return self.commit(&word, true, &typed, None, true);
            }
            if swapped {
                let lead = Corrections::lead(&self.recent, self.cleared_at, self.known && !self.cut);
                let seqs = self.learn_typed(&word, &typed);
                self.corrections.made(&typed, &word, lead, seqs, self.learning);
                self.clear();
                if !self.auto_space {
                    // the mark the app's, as after a word not corrected
                    self.last = Text::new();
                    self.wrote(&cat(&word, &[c]));
                    return self.snapshot(word, false, 0);
                }
                return self.spaced(cat(&word, &[c, SPACE]), 0);
            }
            self.clear();
            self.last = Text::new();
            self.wrote(&cat(&word, &[c]));
            return self.snapshot(word, false, 0);
        }
        self.after_own_space(c)
    }

    // a computer's key after a word: a digit or Tab picks from the bar; any other puts the word in as it is (or as
    // corrected, where the user wants that) and is the app's, with nothing added after it
    fn ended_on_desk(&mut self, c: u16) -> Snapshot {
        // a digit past the list is typed (mp3), as any other key
        if let Some(d) = (c as u32).checked_sub(b'0' as u32).filter(|&d| d < 10)
            && self.pager.at((d as i32 + 9) % 10) >= 0
        {
            return self.select((d as i32 + 9) % 10);
        }
        let typed = self.typed_word();
        if c == TAB
            && let Some(at) = self.candidates.iter().position(|w| *w != typed)
        {
            return self.pick(at as i32);
        }
        let word = if c == SPACE || among(SWAPPED, c) { self.correction.clone() } else { None };
        let mut s = self.commit(&word.unwrap_or_else(|| typed.clone()), false, &typed, None, true);
        self.last = Text::new();
        self.wrote(&[c]);
        s.handled = false;
        s
    }

    fn spaced_after(&self, c: u16) -> bool {
        letter_or_digit(c) || among(SPACED_AFTER, c) && !(c == b'.' as u16 && in_address(&self.edge))
    }

    // the session's space after a colon, taken back by / (https://); not a full stop's by a lower-case letter (e.g.)
    fn joins(&self, c: u16) -> bool {
        c == b'/' as u16 && self.last.ends_with(&u16s(": "))
    }

    fn after_own_space(&mut self, c: u16) -> Snapshot {
        if c == SPACE && std::mem::take(&mut self.picked_bare) && self.last.last().is_some_and(|&b| b != SPACE) {
            // as the space a pick would have put: the next word offered, and a second space a full stop
            self.last.push(SPACE);
            self.wrote(&[SPACE]);
            let p = self.predictions();
            self.set(p);
            return self.snapshot(vec![SPACE], true, 0);
        }
        let n = self.last.len();
        let before = (n >= 2 && self.last[n - 1] == SPACE).then(|| self.last[n - 2]);
        let word = before.is_some_and(|b| self.ends_word(b));
        let mark = before.is_some_and(is_mark_char) && !word;
        if c == SPACE && mark {
            self.last = Text::new();
            return self.shown();
        }
        let made = if c == b'.' as u16 && word && in_address(&drop_last(&self.edge, 1)) {
            Some(vec![c])
        } else {
            self.made_after_own_space(c, before, word, mark)
        };
        let Some(made) = made else {
            self.clear();
            self.last = Text::new();
            self.wrote(&[c]);
            return self.snapshot(Text::new(), false, 0);
        };
        self.recent = drop_last(&self.recent, 1);
        self.edge = end_of(&drop_last(&self.edge, 1));
        self.spaced(made, 1)
    }

    // what [c] after the session's own space puts in its place; None: the space stays and [c] goes after it
    fn made_after_own_space(&self, c: u16, before: Option<u16>, word: bool, mark: bool) -> Option<Text> {
        before?;
        if c == SPACE && word {
            Some(u16s(". "))
        } else if among(SWAPPED, c) && (word || mark) || among(CLOSING, c) || among(QUOTES, c) && self.quote_open(c) {
            Some(vec![c, SPACE])
        } else {
            None
        }
    }

    // an apostrophe after a letter ends a word too (dogs'), as quoteOpen reads it
    fn ends_word(&self, c: u16) -> bool {
        let n = self.last.len();
        letter_or_digit(c) || c == APOSTROPHE && n >= 3 && letter_or_digit(self.last[n - 3])
    }

    fn quote_open(&self, q: u16) -> bool {
        quote_open_in(&self.recent, q, self.known && !self.cut)
    }

    fn spaced(&mut self, made: Text, delete_before: i32) -> Snapshot {
        self.last = made.clone();
        self.wrote(&made);
        let p = self.predictions();
        self.set(p);
        self.pager.reset();
        self.snapshot(made, true, delete_before)
    }

    fn backspace(&mut self) -> Snapshot {
        let undo = self.corrected.take();
        if self.input.is_empty() {
            if let Some(undo) = undo
                && undo.committed == self.last
            {
                return self.take_back(undo);
            }
            self.last = Text::new();
            self.ended_raw = false;
            self.set(Vec::new());
            self.erased();
            return self.snapshot(Text::new(), false, 0);
        }
        self.last = Text::new();
        if self.cursor == 0 {
            return self.shown();
        }
        self.cursor -= 1;
        self.input.delete_at(self.cursor);
        self.read();
        self.shown()
    }

    fn take_back(&mut self, undo: Corrected) -> Snapshot {
        let typed = undo.typed.clone();
        self.last = Text::new();
        self.recent = drop_last(&self.recent, undo.committed.len());
        self.edge = Text::new();
        self.corrections.remove(&undo.made);
        for &seq in &undo.made.seqs {
            self.user.undo(seq);
        }
        self.learn(&typed, &typed, EnCommit::REVERTED);
        self.reverted = Some(typed.clone());
        self.input.set(&typed);
        self.cursor = self.input.len();
        self.read();
        self.snapshot(Text::new(), true, undo.committed.len() as i32)
    }

    fn pick(&mut self, index: i32) -> Snapshot {
        let Some(text) = get(&self.candidates, index).cloned() else {
            let any = !self.candidates.is_empty();
            return self.snapshot(Text::new(), any, 0);
        };
        self.corrected = None;
        let typed = self.typed_word();
        let kept = self.correction.is_some() && text == typed;
        if self.phrases.at(&self.candidates, index).is_some() {
            self.commit(&text, false, &typed, None, false)
        } else {
            let how = if kept { EnCommit::REVERTED } else { EnCommit::PICKED };
            // a word offered after a bare pick goes in after a space, as it would after the space the pick leaves out
            let spaced = self.input.is_empty() && self.picked_bare && self.last.last().is_some_and(|&b| b != SPACE);
            if spaced {
                self.wrote(&[SPACE]);
            }
            let mut s = self.commit(&text, self.auto_space, &typed, Some(how), true);
            if spaced {
                s.commit = cat(&[SPACE], &s.commit);
            }
            if self.auto_space || self.desk {
                return s;
            }
            // the next word offered all the same: the panel stays, so the user's space reaches the session
            self.picked_bare = true;
            // read as after its space: a word just ended, not one still being typed
            let p = self.predictions_after(&cat(&self.recent, &[SPACE]));
            self.set(p);
            self.snapshot(s.commit, true, 0)
        }
    }

    fn commit(&mut self, text: &[u16], space: bool, typed: &[u16], how: Option<i32>, learned: bool) -> Snapshot {
        self.picked_bare = false;
        let how = how.unwrap_or_else(|| how_of(text, typed));
        let committed = if space { cat(text, &[SPACE]) } else { text.to_vec() };
        let lead = Corrections::lead(&self.recent, self.cleared_at, self.known && !self.cut);
        let seqs =
            if !learned || self.reverted.as_deref() == Some(text) { Vec::new() } else { self.learn(text, typed, how) };
        self.clear();
        self.last = committed.clone();
        self.wrote(&committed);
        // only what the session changed by itself is a correction to take back
        if space
            && how == EnCommit::AUTOCORRECTED
            && !typed.is_empty()
            && let Some(made) = self.corrections.made(typed, text, lead, seqs, self.learning)
        {
            self.corrected = Some(Corrected { typed: typed.to_vec(), committed: committed.clone(), made });
        }
        if space {
            let p = self.predictions();
            self.set(p);
        }
        self.snapshot(committed, true, 0)
    }

    fn learn_typed(&mut self, word: &[u16], typed: &[u16]) -> Vec<i64> {
        if self.reverted.as_deref() == Some(word) { Vec::new() } else { self.learn(word, typed, how_of(word, typed)) }
    }

    // nothing to pick past the page: the key (space, a digit) is the app's
    fn select(&mut self, on_page: i32) -> Snapshot {
        let at = self.pager.at(on_page);
        if at >= 0 {
            return self.pick(at);
        }
        let any = !self.candidates.is_empty();
        self.snapshot(Text::new(), any, 0)
    }

    fn turn(&mut self, to: i32) -> Snapshot {
        self.pager.turn(to, self.candidates.len() as i32);
        self.shown()
    }

    fn clear(&mut self) {
        self.input.clear();
        self.cursor = 0;
        self.set(Vec::new());
        self.pager.reset();
        self.correction = None;
        self.reverted = None;
        self.tail = false;
        self.pinned = false;
    }

    fn forget_text(&mut self) {
        self.clear();
        self.last = Text::new();
        self.recent = Text::new();
        self.edge = Text::new();
        self.known = false;
        self.cut = false;
        self.cleared_at = -1;
        self.typed_on = false;
        self.corrected = None;
        self.ended_raw = false;
    }

    /// `learn`: each word of [text] (alot as a lot) after the one before; a non-word breaks the run, as in the
    /// pages. The commits, for undo.
    fn learn(&mut self, text: &[u16], typed: &[u16], how: i32) -> Vec<i64> {
        if !self.learning || self.tail || self.guessed() || in_address(&cat(&self.edge, text)) {
            return Vec::new();
        }
        let before = self.before();
        let mut prev = if self.wrote_last() { self.previous(&before) } else { None };
        let mut first = before.last().is_some_and(|w| w == START);
        let mut seqs = Vec::with_capacity(1);
        for part in text.split(|&c| c == SPACE) {
            let word = is_word(part).then(|| self.in_sentence(part, first));
            if let Some(w) = &word
                && let Some(seq) = self.user.commit(prev.as_deref(), w, typed, how)
            {
                seqs.push(seq);
            }
            prev = word;
            first = false;
        }
        seqs
    }

    /// `inSentence`: [word] mid-sentence: a capital only from being a sentence's [first] word is dropped, unless
    /// a name (London, Twitter) or typed so mid-sentence.
    fn in_sentence(&self, word: &[u16], first: bool) -> Text {
        if !first || word.iter().skip(1).any(|&c| is_upper(c)) {
            return word.to_vec();
        }
        let lower = first_lower(word);
        let capital = self.data.is_some_and(|d| d.id(word) != NO_WORD && self.is_name(d, word))
            || self.user.count(word) > 0.0 && self.user.count(&lower) == 0.0;
        if capital { word.to_vec() } else { lower }
    }

    fn wrote(&mut self, text: &[u16]) {
        self.ended_raw = false;
        self.edge = end_of(&cat(&self.edge, text));
        if !self.learning {
            return;
        }
        let all = cat(&self.recent, text);
        self.cut = self.cut || all.len() > CONTEXT_CHARS;
        self.recent = take_last(&all, CONTEXT_CHARS);
        if self.cleared_at >= 0 {
            let at = self.cleared_at - (all.len() - self.recent.len()) as i32;
            self.cleared_at = if at > 0 { at } else { -1 };
        }
    }

    // the app's Backspace with empty input: one code point off; where that may be a cluster an editor deletes
    // otherwise, nothing is known rather than guessed
    fn erased(&mut self) {
        if self.known && self.recent.len() as i32 <= self.cleared_at {
            self.typed_on = false;
            return;
        }
        let end = if self.known { self.recent.clone() } else { self.edge.clone() };
        self.recent = without_last(&self.recent);
        self.edge = if self.known { end_of(&self.recent) } else { end_of(&without_last(&self.edge)) };
        let now = if self.known { &self.recent } else { &self.edge };
        if ends_in_cluster(&end) || ends_in_cluster(now) {
            self.forget_text();
        }
    }

    fn read(&mut self) {
        self.read_words();
        let nine = self.nine_keyed();
        let guess = if nine && self.candidates.is_empty() { self.typed_word() } else { Text::new() };
        let candidates = self.candidates.clone();
        let keys = self.input.keys().to_vec();
        let letters = nine.then_some(&self.nine_keys);
        self.candidates = self.phrases.place(&keys, letters, candidates, || guess);
    }

    fn read_words(&mut self) {
        self.pager.reset();
        self.correction = None;
        if self.input.is_empty() {
            self.set(Vec::new());
            return;
        }
        if self.nine_keyed() {
            return self.read_nine_keys();
        }
        let typed = self.typed_word();
        let keys = key(self.input.keys());
        let before = self.before();
        let context = self.decoder.as_ref().map_or(0, |d| d.context(&before));
        let prev = self.previous(&before);
        let _search = self.scoring.as_ref().map(|s| Searching::new(s, prev));
        let touches = self.input.key_touches();
        let found = match &self.decoder {
            Some(d) => offered_of(
                SUGGESTED + 1,
                |w| self.offered(w),
                |n| d.suggest(&keys, context, n, false, touches.as_deref()),
            ),
            None => Vec::new(),
        };
        // a capital the sentence start does not explain is the user's: a name, not a slip
        let capitals = typed.iter().filter(|&&c| is_upper(c)).count();
        let at_start = before.last().is_none_or(|w| w == START);
        let name = capitals > 1 || capitals == 1 && !(is_upper(typed[0]) && at_start);
        // each part of a hyphenated word is a word, which the data has none of: as typed
        let theirs = self.user.never_corrected(&typed) || self.user.never_corrected(&first_lower(&typed));
        // an address's words are not the dictionary's: me@qq.cn stays
        let given_back = self.reverted.as_ref() == Some(&typed);
        let as_typed =
            given_back || self.tail || theirs || typed.contains(&HYPHEN) || in_address(&cat(&self.edge, &typed));
        let fix = if as_typed {
            None
        } else {
            self.data
                .and_then(|d| {
                    Autocorrect::new(self.max_correction, self.misspellings).of(d, &typed, &keys, &found, context, name)
                })
                .map(|w| self.in_case(&u16s(&w)))
                .filter(|w| !self.blocked(w))
        };
        let Some(data) = self.data else {
            self.set(vec![typed]);
            return;
        };
        let mut words: Vec<(Text, f32)> = found.iter().map(|s| (data.word_utf16(s.word), s.score())).collect();
        words.extend(self.own_words(&keys, &before));
        by_score(&mut words);
        // without 自动纠错 the fix is only offered, after what was typed
        let mut list: Vec<Text> = Vec::new();
        if self.autocorrect {
            self.correction = fix;
            list.extend(self.correction.iter().cloned());
            list.push(typed);
        } else {
            list.push(typed);
            list.extend(fix);
        }
        list.extend(words.into_iter().map(|(w, _)| self.in_case(&w)));
        let mut list = distinct(list);
        list.truncate(SUGGESTED + 1);
        self.set(list);
    }

    fn read_nine_keys(&mut self) {
        let Some(data) = self.data else {
            self.set(Vec::new());
            return;
        };
        let nine = self.nine.as_ref().expect("data");
        let keys = NineKeyWords::<SessionScorer>::keys(self.input.keys());
        let before = self.before();
        let context = nine.decoder.context(&before);
        let prev = self.previous(&before);
        let _search = Searching::new(self.scoring.as_ref().expect("data"), prev.clone());
        let touches = self.input.key_touches();
        let mut found: Vec<NineFound> = offered_of(
            SUGGESTED + 1,
            |w| self.offered(w),
            |n| nine.decoder.suggest(&keys, context, n, true, touches.as_deref()),
        )
        .into_iter()
        .map(|s| NineFound { text: data.word_utf16(s.word), score: s.score(), completes: s.completes })
        .collect();
        let only = self.scoring().user_only();
        for w in only.iter().filter(|w| !self.blocked(w)) {
            found.extend(nine.own(w, &keys, self.user.score(f32::NEG_INFINITY, prev.as_deref(), w)));
        }
        let shifted: Vec<bool> = (0..self.input.len()).map(|i| self.input.upper(i)).collect();
        let input = self.input.keys();
        if !shifted[0] && !is_upper(input[0]) {
            self.lower_first(data, context, &mut found);
        }
        let words = NineKeyWords::<SessionScorer>::ordered(found, input)
            .into_iter()
            .map(|w| NineKeyWords::<SessionScorer>::in_case(&self.nine_word(&w), input, &shifted));
        let mut list: Vec<Text> = Vec::new();
        if !input.iter().any(|&c| is_nine_digit(c)) {
            list.push(self.own_i(input));
        }
        list.extend(words);
        let mut list = distinct(list);
        list.truncate(SUGGESTED + 1);
        self.set(list);
    }

    // whether the data has [word] with its capital alone or mostly (London, Twitter), or one inside (WordPress),
    // or has it not: the user's own
    fn is_name(&self, data: &EnglishData, word: &[u16]) -> bool {
        let none = data.model.context(NO_WORD, NO_WORD);
        let alone = |id: i32| data.model.score_after_context(none, id);
        let (id, small) = (data.id(word), data.id(&lowercase(word)));
        id == NO_WORD
            || small == NO_WORD
            || word.iter().skip(1).any(|&c| is_upper(c)) && word != uppercase(word)
            || alone(id) - alone(small) > NAME_MARGIN
    }

    // no Shift: a word written both ways (us, US) comes in lower case first, in the likelier one's place, unless the
    // words before clearly ask for the capital (from the US); a name (London) stays where it is
    fn lower_first(&self, data: &EnglishData, context: i64, found: &mut Vec<NineFound>) {
        let scoring = self.scoring();
        for i in 0..found.len() {
            let NineFound { text: word, score, completes } = found[i].clone();
            let small = lowercase(&word);
            if small == word || capital_i(&small) == word || self.is_name(data, &word) {
                continue;
            }
            let id = data.id(&small);
            // past those asked for, the lower case has its own likelihood, the keys costing it what they cost its capital
            let at = found.iter().position(|f| f.text == small);
            let likelier = match at {
                Some(j) => score - found[j].score,
                None => scoring.scored(context, data.id(&word)) - scoring.scored(context, id),
            };
            if likelier < 0.0 || likelier > CAPITAL_MARGIN || !self.offered(id) {
                continue;
            }
            // where its lower case is not listed the capital stays next to it, not pushed off the end
            found[i].score = score - if at.is_some() { likelier.max(0.001) } else { 0.001 };
            match at {
                Some(j) => found[j].score = score,
                None => found.push(NineFound { text: small, score, completes }),
            }
        }
    }

    fn own_words(&self, keys: &[u16], before: &[String]) -> Vec<(Text, f32)> {
        let only = self.scoring().user_only();
        let prev = self.previous(before);
        only.iter()
            .filter(|w| !self.blocked(w))
            .filter_map(|word| {
                let key = key(word);
                let spelt = key == keys || keys.len() >= self.costs.complete_from && key.starts_with(keys);
                spelt.then(|| (word.clone(), self.user.score(f32::NEG_INFINITY, prev.as_deref(), word)))
            })
            .collect()
    }

    fn predictions(&self) -> Vec<Text> {
        self.predictions_after(&self.recent)
    }

    fn predictions_after(&self, recent: &[u16]) -> Vec<Text> {
        if self.desk {
            return Vec::new();
        }
        let Some(decoder) = &self.decoder else { return Vec::new() };
        let data = self.data.expect("data");
        let before = english_text::context(recent, self.known && !self.cut);
        if before.is_empty() {
            return Vec::new();
        }
        let start = before.last().is_some_and(|w| w == START);
        let context = decoder.context(&before);
        let prev = self.previous(&before);
        let prev = prev.as_deref();
        let mut all: Vec<(Text, f32)> = offered_of(SUGGESTED + 1, |w| self.offered(w), |n| decoder.predict(context, n))
            .into_iter()
            .map(|s| {
                let w = data.word_utf16(s.word);
                let score = self.user.score(s.lm, prev, &w);
                (w, score)
            })
            .collect();
        if let Some(p) = prev {
            for word in self.user.followers(p).into_iter().filter(|w| !self.blocked(w)) {
                let id = data.id(&word);
                let base = if id == NO_WORD { f32::NEG_INFINITY } else { data.model.score_after_context(context, id) };
                let score = self.user.score(base, prev, &word);
                all.push((word, score));
            }
        }
        by_score(&mut all);
        let list = all
            .into_iter()
            .map(|(w, _)| w)
            // an empty word only a restored or damaged log holds: Kotlin's first() throws there
            .filter(|w| w.first().is_some_and(|&c| is_letter(u32::from(c))))
            .map(|w| if start { self.at_start(&w) } else { w })
            .collect();
        let mut list = distinct(list);
        list.truncate(SUGGESTED + 1);
        list
    }

    // a word predicted at a sentence's start: with 句首自动大写 off the capital goes but from a name
    fn at_start(&self, word: &[u16]) -> Text {
        if word.iter().skip(1).any(|&c| is_upper(c)) {
            word.to_vec()
        } else if self.sentence_caps {
            first_upper(word)
        } else {
            capital_i(&self.in_sentence(word, true))
        }
    }

    fn before(&self) -> Vec<String> {
        english_text::context(&self.recent, self.known && !self.cut)
    }

    // the last word of [before] is not of a text that stood there when the field cleared, unless typed on from
    fn wrote_last(&self) -> bool {
        if self.typed_on {
            return true;
        }
        let Ok(at) = usize::try_from(self.cleared_at) else { return true };
        let own = self.recent.get(at..).unwrap_or_default();
        english_text::context(own, false).last().is_some_and(|w| w != START)
    }

    // the user's pairs are counted under a sentence's first word in mid-sentence form (Hello as hello)
    fn previous(&self, before: &[String]) -> Option<Text> {
        let word = before.last().filter(|w| *w != START)?;
        Some(self.in_sentence(&u16s(word), before.len() == 2 && before[0] == START))
    }

    /// `typed()`: the typed word as committed: i and i' as I; on the nine keys the first word shown, else each key's
    /// first letter.
    fn typed_word(&self) -> Text {
        let input = self.input.keys();
        if self.nine_keyed() {
            if let Some(first) = self.candidates.first() {
                return first.clone();
            }
            let shifted: Vec<bool> = (0..input.len()).map(|i| self.input.upper(i)).collect();
            return self.nine.as_ref().map_or_else(|| input.to_vec(), |n| n.first_letters(input, &shifted));
        }
        self.own_i(input)
    }

    // i as I, but for a word's rest: taxi
    fn own_i(&self, word: &[u16]) -> Text {
        if self.tail { word.to_vec() } else { capital_i(word) }
    }

    // a word the nine keys found, before their Shifts
    fn nine_word(&self, word: &[u16]) -> Text {
        let small = first_lower(word);
        if self.tail && capital_i(&small) != small { small } else { self.own_i(word) }
    }

    // I' at a sentence start is I'm's, not I'M's
    fn in_case(&self, word: &[u16]) -> Text {
        let input = self.input.keys();
        let letter = |c: u16| is_letter(u32::from(c));
        if input.iter().filter(|&&c| letter(c)).count() > 1 && input.iter().all(|&c| !letter(c) || is_upper(c)) {
            uppercase(word)
        } else if is_upper(input[0]) {
            first_upper(word)
        } else {
            word.to_vec()
        }
    }

    fn shown(&self) -> Snapshot {
        self.snapshot(Text::new(), true, 0)
    }

    fn snapshot(&self, commit: Text, handled: bool, delete_before: i32) -> Snapshot {
        let count = self.candidates.len() as i32;
        let nine = self.nine_keyed();
        let preedit = if nine { self.typed_word() } else { self.input.keys().to_vec() };
        let mut s = Snapshot::new(
            commit,
            preedit,
            self.pager.of(&self.candidates).to_vec(),
            self.pager.page(),
            self.pager.has_previous(),
            self.pager.has_next(count),
            handled,
            self.input.is_empty() && count > 0,
        );
        s.total = count;
        s.first = self.pager.from();
        s.delete_before = delete_before;
        s.cursor = if self.cursor == self.input.len() || nine { -1 } else { self.cursor as i32 };
        // long press acts (屏蔽, 删除) use the host's candidate actions, which a non-actionable list lacks
        s.actionable = count > 0;
        s
    }
}

// 联想's × too: it hides the list, the glided word still whole for backspace
fn keeps_glided(action: &Action) -> bool {
    matches!(
        action,
        Action::Pick(_)
            | Action::Select(_)
            | Action::Block(_)
            | Action::Backspace
            | Action::NextPage
            | Action::PreviousPage
            | Action::DropPredictions
    )
}

impl Session for EnglishSession<'_> {
    fn apply(&mut self, action: &Action) -> Snapshot {
        let r = self.recalled.take();
        if let Some(r) = r {
            if matches!(action, Action::Pick(0) | Action::Select(0)) {
                return self.recall(r);
            }
            // the offered typed word goes with the offer: a later pick would commit after the correction instead of
            // in its place
            self.unoffer();
        }
        let g = self.glided.clone().filter(|g| self.input.is_empty() && g.committed == self.last);
        if !keeps_glided(action) {
            self.glided = None;
        }
        let Some(g) = g else { return self.act(action) };
        match action {
            // the glide's own space is there already: not a full stop
            Action::Key { char: SPACE, .. } => {
                let p = self.predictions();
                self.set(p);
                self.pager.reset();
                self.shown()
            }
            Action::Backspace => self.unglide(&g, None),
            Action::Pick(i) => match get(&g.words, *i).cloned() {
                Some(w) => self.unglide(&g, Some(w)),
                None => self.shown(),
            },
            Action::Select(i) if self.pager.at(*i) >= 0 => match get(&g.words, self.pager.at(*i)).cloned() {
                Some(w) => self.unglide(&g, Some(w)),
                None => self.shown(),
            },
            Action::Block(i) => self.block_glided(&g, *i),
            _ => self.act(action),
        }
    }

    fn reads(&self, c: u16) -> bool {
        is_ascii_letter(c) || (c == APOSTROPHE || c == HYPHEN && !self.nine_keyed()) && !self.input.is_empty()
    }

    fn takes_every_character(&self) -> bool {
        true
    }

    fn picks_by_digit(&self) -> bool {
        self.nine_keyed()
    }

    fn learning(&self) -> bool {
        self.learning
    }

    fn set_learning(&mut self, on: bool) {
        self.learning = on;
        if !on {
            self.recent = Text::new();
            self.cleared_at = -1;
            self.known = false;
            self.corrections.clear();
        }
    }

    fn candidates(&mut self, from: i32, count: i32) -> Vec<Choice> {
        let n = self.candidates.len();
        let a = (from.max(0) as usize).min(n);
        let b = (from.saturating_add(count).max(0) as usize).min(n);
        self.candidates[a..b.max(a)].iter().map(|t| Choice { text: t.clone(), ..Choice::default() }).collect()
    }

    // forgetting records no word, only removes counts: offered in a password field too
    fn offers(&mut self, index: i32) -> Offers {
        if self.phrases.at(&self.candidates, index).is_some() {
            return offer_rules::offers(self.learning, || false, || false, || false, || false, true);
        }
        offer_rules::offers(
            true,
            || get(&self.candidates, index).and_then(|w| self.learned_as(w)).is_some(),
            || false,
            || false,
            || self.blockable(index),
            false,
        )
    }

    fn reread(&mut self) -> Option<Snapshot> {
        if self.glided.is_some() || self.recalled.is_some() {
            return None;
        }
        if self.input.is_empty() && self.last.is_empty() {
            return None;
        }
        if self.input.is_empty() {
            self.pager.reset();
            let p = self.predictions();
            self.set(p);
        } else {
            self.read();
        }
        Some(self.shown())
    }

    fn rereads(&self) -> bool {
        true
    }

    // the app typed [text] itself: with nothing known it may be a word's tail, so only the edge takes it
    fn typed(&mut self, text: &[u16]) {
        self.glided = None;
        self.clear();
        self.last = Text::new();
        self.corrected = None;
        if text == [ERASED] {
            self.erased();
        } else if self.known || !self.recent.is_empty() {
            self.wrote(text);
        } else {
            self.edge = end_of(&cat(&self.edge, text));
        }
    }
}
