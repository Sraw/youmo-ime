// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Each input method's session from the settings and the user's habits (`SessionFactory.kt`): the pinyin family
//! with 笔画查字 over full pinyin and 双拼, English, and the tables and 笔画 over the owner's [Shelf]; glide, 笔画筛选
//! and handwriting over the keys go round them as Kotlin's `make` puts them. With no shelf, the tables and 笔画 are
//! [NoSession]s.

use super::LoadError;
use super::assets::EngineAssets;
use super::extensions::DecoderExtensions;
use super::keyboard_pair::letters_of;
use super::learner::Learner;
use super::lexicon::{Home, Lexicon};
use super::settings::{EngineSettings, LUAN17, ModelLevel};
use super::shelf::{Shelf, TableMethod};
use super::tables::{Shared, TableRegistry};
use super::{EngineSession, im};
use crate::data::{NO_WORD, WordIndex};
use crate::english::{EnglishParts, EnglishPhrases, EnglishSession, EnglishUser};
use crate::glide::pinyin_glide::{SEPARATOR, WEIGHTS};
use crate::glide::session::{BlockOther, NINE_KEYS_READINGS, Read, Withheld, glided_key};
use crate::glide::table_glide::{TableGlide, TableGlideUser};
use crate::glide::{GlideLayout, GlideSession, GlideUser, PinyinGlide, Spelling as GlideSpelling};
use crate::handwriting::session::NO_PIECE;
use crate::handwriting::{HandwritingParts, HandwritingSession, InkOver};
use crate::lattice::CoarseWords;
use crate::lattice::UserWords;
use crate::lattice::{FUZZY_EVEN, Penalties, WordScorer};
use crate::learn::Commit;
use crate::learn::LogHabits;
use crate::learn::record::{Code, kinds};
use crate::learn::{Habits, LearnTo};
use crate::phrase::PhraseBook;
use crate::phrase::{CommonWordBook, KeyedParts, Now, PartsLookup, ShuangpinParts, Spelling};
use crate::pinyin::{
    CAPITAL_U, CHAIZI, GroupedShuangpinSegmenter, LatinSource, NineKeyLetters, PinyinSegmenter, ShuangpinScheme,
    ShuangpinSegmenter, T9Segmenter, ZhuyinKeys, syllables,
};
use crate::reading::ReadingTable;
use crate::reading::WordReading;
use crate::session::{
    Action, BlockScope, Choice, Clock, DirectParts, GlidePath, GlideReading, Keys, NoParts, Offers, PinyinParts,
    PinyinSession, Session, Snapshot, UserSide, Why,
};
use crate::stroke::aux_code::{AuxKeys, AuxScheme, AuxTable};
use crate::stroke::lookup::{self, StrokeLookup};
use crate::stroke::{
    AuxSource, FILTER_LOOK_AHEAD, MergedByStrokes, StrokeFilter, StrokeFilterSession, StrokeOptions, StrokeParts,
    StrokeSession, StrokeStarts,
};
use crate::table::{
    Grouping, KeyLabels, OfWord, SLIPS as TABLE_SLIPS, SavedPhrases, TableDictionary, TableLanguage, TableOptions,
    TableParts, TablePredictor, TableSession, TableUser,
};
use crate::table::{HandedBack, LookUpSession};
use crate::text::{Text, code_point_count, lossy, u16s};
use crate::user::scorer::DEFAULT_WEIGHT;
use crate::user::{Entry, UserModel, UserScorer, habit_counts, word_lists};
use std::cell::OnceCell;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

/// What every session is made of: the shared data, the user's words, the record, the clock.
#[derive(Clone)]
pub struct Parts<'d> {
    pub assets: Rc<EngineAssets<'d>>,
    pub lexicon: Rc<RefCell<Lexicon<'d>>>,
    pub learner: Rc<RefCell<Learner>>,
    pub clock: Rc<Clock>,
    pub extensions: Rc<DecoderExtensions<'d>>,
    /// `pinyinGlide`: read when first glided, one for every session.
    pub pinyin_glide: Rc<RefCell<Option<PinyinGlide<'d>>>>,
    /// `inkEndedBefore()`: the latest handwriting piece of any session, as of the last call through a door.
    pub latest_piece: Rc<Cell<i32>>,
    /// The tables' remembered words and coded user's words, and their 拼 keys' state.
    pub tables: Rc<TableRegistry<'d>>,
}

/// A simplifier's making, asked at first need (reading OpenCC's tables takes a while) until it once returns.
pub type MakeSimplifier = Box<dyn Fn() -> crate::learn::Simplifier>;

/// `simplified`: the engine's simplifier; none set, text as it is. Set again by each engine started over the assets.
#[derive(Default)]
pub struct Simplified {
    make: RefCell<Option<MakeSimplifier>>,
    made: RefCell<Option<Arc<crate::learn::Simplifier>>>,
}

impl Simplified {
    pub fn set(&self, make: Option<MakeSimplifier>) {
        *self.make.borrow_mut() = make;
        *self.made.borrow_mut() = None;
    }

    pub fn get(&self) -> Arc<crate::learn::Simplifier> {
        let made = self.made.borrow().clone();
        made.unwrap_or_else(|| {
            // kept until it returns: a making that panicked is asked again, as Kotlin's lazy does, not taken as none
            let s = Arc::new(self.make.borrow().as_ref().map_or_else(crate::learn::Simplifier::none, |m| m()));
            self.make.borrow_mut().take();
            *self.made.borrow_mut() = Some(s.clone());
            s
        })
    }
}

impl<'d> Parts<'d> {
    /// The parts of a new engine.
    pub fn new(assets: Rc<EngineAssets<'d>>, lexicon: Lexicon<'d>, learner: Learner, clock: Rc<Clock>) -> Self {
        let extensions = Rc::new(DecoderExtensions::default());
        Parts {
            assets,
            lexicon: Rc::new(RefCell::new(lexicon)),
            learner: Rc::new(RefCell::new(learner)),
            clock,
            extensions,
            pinyin_glide: Rc::default(),
            latest_piece: Rc::new(Cell::new(NO_PIECE)),
            tables: Rc::default(),
        }
    }

    // `simplified::simplify`, for a record's text
    fn simplify(&self) -> crate::learn::habits::Simplify {
        let made = self.assets.simplified.get();
        Arc::new(move |t| made.simplify(t))
    }

    // `sessionUser`: as installed, or the habits-off model while habits are off
    pub(super) fn session_user(&self) -> Home<'d> {
        let mut learner = self.learner.borrow_mut();
        let mut lexicon = self.lexicon.borrow_mut();
        if learner.use_habits { lexicon.user(&mut learner) } else { lexicon.fresh_user(&mut learner) }
    }

    // `addedNow`: none while habits are off
    // a set: each of the coarse list is looked up in it, and a user may have added thousands
    fn added_now(&self) -> HashSet<Text> {
        if self.learner.borrow().use_habits {
            self.lexicon.borrow().added_texts().into_iter().collect()
        } else {
            HashSet::new()
        }
    }

    // `coarse()`: coarse words minus the added words
    fn coarse(&self) -> CoarseWords {
        coarse_but(&self.added_now(), self.assets.index)
    }
}

// the words of coarse.txt's [list] but the user's [added]
fn not_added<'l>(list: &'l [String], added: &'l HashSet<Text>) -> impl Iterator<Item = &'l String> {
    list.iter().filter(|w| !added.contains(&u16s(w)))
}

// coarse words, those coarse alone too, but the user's [added]
fn coarse_but(added: &HashSet<Text>, index: &WordIndex) -> CoarseWords {
    let [words, alone] = [coarse_list(), coarse_alone()].map(|l| not_added(l, added).cloned().collect::<Vec<_>>());
    CoarseWords::of(&words, |w| index.find(&u16s(w))).with_alone(&alone)
}

// [coarse_but]'s texts, for a glide
fn coarse_texts(added: &HashSet<Text>) -> HashSet<Text> {
    [coarse_list(), coarse_alone()].into_iter().flat_map(|l| not_added(l, added)).map(|w| u16s(w)).collect()
}

/// `coarse.txt`: the words never offered unasked (`CoarseWords.LIST`), its `a b + c d` lines spelt out.
pub fn coarse_list() -> &'static [String] {
    static LIST: OnceLock<Vec<String>> = OnceLock::new();
    LIST.get_or_init(|| {
        let mut words = Vec::new();
        for line in coarse_lines().filter(|l| !l.starts_with(ALONE)) {
            match line.split_once(" + ") {
                Some((firsts, lasts)) => {
                    let pairs = firsts.split(' ').flat_map(|a| lasts.split(' ').map(move |b| format!("{a}{b}")));
                    words.extend(pairs);
                }
                None => words.push(line.to_string()),
            }
        }
        words
    })
}

/// `coarse.txt`'s `= word` lines: held back only as a whole candidate ([CoarseWords::with_alone]).
pub fn coarse_alone() -> &'static [String] {
    static LIST: OnceLock<Vec<String>> = OnceLock::new();
    LIST.get_or_init(|| coarse_lines().filter_map(|l| l.strip_prefix(ALONE)).map(str::to_string).collect())
}

const ALONE: &str = "= ";

fn coarse_lines() -> impl Iterator<Item = &'static str> {
    include_str!("coarse.txt").lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'))
}

/// `SessionFactory.make`: [im]'s session, 笔画筛选 round it where it filters by strokes and handwriting over its
/// keys outermost; a [NoSession] where none can be made; Err for a file it needs that cannot
/// be read, as Kotlin's throws.
pub fn make<'d>(im: &str, s: &EngineSettings, parts: &Parts<'d>) -> Result<Box<dyn EngineSession + 'd>, LoadError> {
    made(im, s, parts, true)
}

/// [make] with a file that cannot be read taken as none, for an owner that did not ask first.
pub fn make_unchecked<'d>(im: &str, s: &EngineSettings, parts: &Parts<'d>) -> Box<dyn EngineSession + 'd> {
    made(im, s, parts, false).unwrap_or_else(|_| unreachable!("unchecked"))
}

fn made<'d>(
    im: &str,
    s: &EngineSettings,
    parts: &Parts<'d>,
    checked: bool,
) -> Result<Box<dyn EngineSession + 'd>, LoadError> {
    let made: Option<Box<dyn EngineSession + 'd>> = match im {
        im::STROKE => stroke(s, parts),
        im::ENGLISH => Some(Box::new(english(s, parts))),
        _ if im::types_table(im) => {
            let read = table(im, s, parts);
            if checked { read? } else { read.unwrap_or(None) }
        }
        _ => pinyin_family(im, s, parts).map(|p| over_pinyin(im, p, s, parts)),
    };
    let made = made.unwrap_or_else(|| Box::new(NoSession { im: im.to_string(), learning: true }));
    let made: Box<dyn EngineSession + 'd> = if im::filters_candidates(im) {
        let filter = stroke_filter(made, s, parts);
        // 笔画's strokes are what it types
        let filter = if im::filters_by_strokes(im) { filter } else { filter.without_strokes() };
        Box::new(match aux_table(im, s, parts).filter(|_| s.aux_button && im::takes_aux_code(im, &s.shuangpin)) {
            Some(source) => filter.with_aux(source, aux_keys(im, s), s.aux_mode),
            None => filter,
        })
    } else {
        made
    };
    Ok(if im::writes_on_keys(im) { Box::new(ink_over(made, s, parts)) } else { made })
}

/// The settings of the tables typed in whole sentences, each 86's and 98's: 五笔, and 五笔拼音.
const IN_SENTENCES: [&str; 2] = ["Wubi", "WubiPinyin"];

/// `tableOptions(method, s)`: as [s] sets them; key labels only where the table has roots.
pub fn table_options(method: &TableMethod, s: &EngineSettings) -> TableOptions {
    let mut o = (method.options)();
    let Some(t) = s.tables.get(method.group) else { return o };
    o.auto_select = t.auto_select.unwrap_or(o.auto_select);
    o.top_on_next = t.top_on_next.unwrap_or(o.top_on_next);
    o.hint = t.hint.unwrap_or(o.hint);
    let labels = t.key_labels.as_deref().and_then(|k| match k {
        "None" => Some(KeyLabels::None),
        "Names" => Some(KeyLabels::Names),
        "Roots" => Some(KeyLabels::Roots),
        _ => None,
    });
    if let Some(l) = labels.filter(|_| o.roots.is_some()) {
        o.key_labels = l;
    }
    // the two it stands in for keep their values, for when it is off again
    if t.sentence == Some(true) && IN_SENTENCES.contains(&method.group) { o.in_sentences() } else { o }
}

/// What placing a table's guesses is told a character is worth (log10), measured with the sentence model.
const PICKED_CHAR: f32 = 0.4;

/// The keys of table board [board].
pub fn board_letters(board: im::TableBoard, s: &EngineSettings) -> NineKeyLetters {
    match board {
        im::TableBoard::Keys18 => NineKeyLetters::g18().clone(),
        im::TableBoard::Keys14 => NineKeyLetters::g14().clone(),
        im::TableBoard::Nine => s.nine_keys.clone(),
        im::TableBoard::Own => s.own_keyboard().unwrap_or_else(|| NineKeyLetters::g14().clone()),
    }
}

/// [o], a table's on 26 keys, on keys of several [letters]. Each has a 拼 key, as 五笔's z may share one with another
/// letter; 五笔拼音, which reads pinyin as codes, none.
pub fn on_keys(o: TableOptions, letters: &NineKeyLetters) -> TableOptions {
    let grouping = Grouping { letters: letters.for_table(), by_place: true, picked_char: Some(PICKED_CHAR) };
    TableOptions { look_up_key: o.look_up_key || o.pinyin_key.is_some(), grouping: Some(Arc::new(grouping)), ..o }
}

// `table(im, s)`: the table's session over its shared words, its lookup made on first use, glided as codes; None
// without the owner's shelf or the table, Err for one that cannot be read. Over the table [listed] types with now,
// whose id files what it learns
fn table<'d>(
    listed: &str,
    s: &EngineSettings,
    parts: &Parts<'d>,
) -> Result<Option<Box<dyn EngineSession + 'd>>, LoadError> {
    let Some((im, method)) = s.table_method_of(listed) else { return Ok(None) };
    let Some(shelf) = parts.assets.shelf() else { return Ok(None) };
    let reading_of = |t: &[u16]| pinyin_of(&parts.assets, t);
    let Some(t) = parts.tables.table(im, shelf, &mut parts.learner.borrow_mut(), &reading_of)? else { return Ok(None) };
    let habits = parts.learner.borrow().use_habits;
    let mut options = table_options(method, s);
    let letters = im::table_board(listed).map(|(_, board)| board_letters(board, s));
    if let Some(l) = &letters {
        options = on_keys(options, l);
    }
    let (look_up_key, sentence) = (options.look_up_key, options.sentence);
    options.page_size = s.page_size as usize;
    options.space_picks_prediction = s.space_picks_prediction;
    // 五笔拼音 mixes pinyin in, no lookup; made on first lookup: most tables never do
    let look_up: Option<Box<dyn LookUpSession + 'd>> = if options.pinyin_key.is_none() && !options.look_up_key {
        None
    } else {
        let (p, letters) = (parts.clone(), letters.clone());
        let make = move || Box::new(look_up(&p, letters.as_ref())) as Box<dyn LookUpSession + 'd>;
        Some(Box::new(MadeOnUse::new(Box::new(make))))
    };
    let home = parts.session_user();
    let mut language = table_language(im, s, parts, home.clone(), shelf);
    language.coarse = sentence.then(|| parts.coarse());
    let saved = if habits { t.saved.clone() } else { Rc::new(SavedPhrases::new(t.dictionary.clone(), u16s(im), None)) };
    let shared = Shared::new(t.clone(), parts.clone(), !habits);
    shared.prepare();
    let phrases = parts.lexicon.borrow().phrases(habits);
    let p = TableParts {
        options,
        pinyin: look_up,
        saved,
        shared: Rc::new(shared),
        language: Some(language),
        clock: parts.clock.clone(),
        phrases,
        look_up_mode: parts.tables.look_up_mode(im),
        // a slip read where the key would lead nowhere: the shared typo setting
        slips: s.typos.then_some(TABLE_SLIPS),
    };
    let session = TableSession::new(t.dictionary.clone(), p);
    let kind = session.kind();
    let mut read_code = table_read(im, s, parts, home.clone(), shelf, t.dictionary.clone(), kind.clone());
    // with 拼 on what is glided is looked up as pinyin, as what is typed is
    let mut read_pinyin = pinyin_read(parts, home, GlideSpelling::full());
    let mode = parts.tables.look_up_mode(im);
    let looks_up = move || look_up_key && mode.get();
    let looked_up = looks_up.clone();
    let read: Read<'d> = match letters {
        // no key of several letters is glided over
        Some(_) => Box::new(|_, _| Vec::new()),
        None => Box::new(move |g, n| if looks_up() { read_pinyin(g, n) } else { read_code(g, n) }),
    };
    let (lexicon, learner, assets) = (parts.lexicon.clone(), parts.learner.clone(), parts.assets.clone());
    // a word everywhere, a character under its code, as the table blocks its own
    let block_other: BlockOther<'d> = Box::new(move |r: &GlideReading, act| {
        let reading = if code_point_count(&r.word) > 1 { pinyin_of(&assets, &r.word) } else { None };
        if let Some(e) = reading.and_then(|p| habit_counts::entry(&r.word, &p)) {
            if act {
                lexicon.borrow_mut().block_text(&e, &mut learner.borrow_mut());
            }
            return Some(BlockScope::Everywhere);
        }
        // its keys are pinyin, no code of the table's
        if looked_up() {
            return None;
        }
        if act {
            let code = Code::new(kind.clone(), r.keys.clone());
            learner.borrow_mut().habits().block_under(&code, &r.word, true);
        }
        Some(BlockScope::UnderCode)
    });
    // a glide after a typed code picks its first candidate: the next code is the glide's; in a sentence it is parted
    let between = if sentence { Action::key(SEPARATOR) } else { Action::Pick(0) };
    let g = GlideSession::new(session, between, read).blocked(coarse_held_back(parts)).block_other(block_other);
    Ok(Some(Box::new(g)))
}

// `glideHeldBack { false }`: coarse words not added by the user
fn coarse_held_back<'d>(parts: &Parts<'d>) -> Withheld<'d> {
    let coarse = coarse_texts(&parts.added_now());
    Box::new(move |w| coarse.contains(w))
}

// `TableGlide(dictionary, language.words::logProb, ...)`: scored as the table scores, its blocks and 生僻字屏蔽 left out
fn table_read<'d>(
    im: &str,
    s: &EngineSettings,
    parts: &Parts<'d>,
    home: Home<'d>,
    shelf: &Shelf<'d>,
    dictionary: Rc<TableDictionary<'d>>,
    kind: Text,
) -> Read<'d> {
    let mut glide = TableGlide::new(dictionary, WEIGHTS);
    let language = table_language(im, s, parts, home.clone(), shelf);
    let learner = parts.learner.clone();
    Box::new(move |g: &GlidePath, n| {
        let (log, habits) = {
            let mut l = learner.borrow_mut();
            (l.log(), l.habits())
        };
        let state = {
            let l = super::learner::locked(&log);
            [l.state().id as i64, l.state().table_blocks_version]
        };
        let user = TableGlideBy { language: &language, kind: &kind, habits: &habits, state };
        glide.decode(&g.path, &GlideLayout::new(&g.keys), n, &user)
    })
}

// the user's part of a table glide (`TableGlide`'s lambdas)
struct TableGlideBy<'a, 'd> {
    language: &'a TableLanguage<'d>,
    kind: &'a [u16],
    habits: &'a LogHabits,
    state: [i64; 2],
}

impl TableGlideUser for TableGlideBy<'_, '_> {
    fn score(&self, text: &[u16]) -> f32 {
        self.language.log_prob_after(text, &[])
    }

    // keyed by the state id too, since a replay or clear makes a new state counting from 0
    fn version(&self) -> Option<Vec<i64>> {
        let (model, changes) = self.language.user.with(|u| u.map_or((-1, -1), |u| (u.serial(), i64::from(u.changes))));
        Some(vec![model, changes, self.state[0], self.state[1]])
    }

    fn learned(&self, text: &[u16]) -> bool {
        self.language.user.with(|u| u.is_some_and(|u| u.typed_text(text)))
    }

    // the table's own code blocks, and 生僻字屏蔽 and the words blocked everywhere
    fn blocked(&self, code: &[u16], text: &[u16]) -> bool {
        let under = Code::new(self.kind.to_vec(), code.to_vec());
        self.habits.blocked_under(&under).contains(text)
            || (self.language.held)(text)
            || code_point_count(text) >= 2 && self.language.user.with(|u| u.is_some_and(|u| u.blocks_text(text)))
    }
}

/// `tableLanguage(im)`: what a table shares with the other Chinese input methods, over the session's model.
fn table_language<'d>(
    im: &str,
    s: &EngineSettings,
    parts: &Parts<'d>,
    home: Home<'d>,
    shelf: &Shelf<'d>,
) -> TableLanguage<'d> {
    let assets = &parts.assets;
    let data = assets.pinyin;
    let predictor = |coarse: CoarseWords| TablePredictor {
        model: &data.model,
        vocabulary: &data.vocabulary,
        dictionary: Some(&data.dictionary),
        coarse: Some(coarse),
        char_readings: shelf.char_readings(),
    };
    // a learned word's reading: as typed, else the dictionary's likeliest
    let readings = predictor(parts.coarse());
    let index = assets.index;
    let mut l = TableLanguage::of(shelf.words);
    let simplify = parts.simplify();
    l.simplify = Box::new(move |t| simplify(t));
    l.user = TableUser::Lent(home);
    l.scored_by_user = true;
    l.reading = Box::new(move |t: &[u16], user| {
        let id = index.find(t);
        if id == NO_WORD { None } else { readings.make(Text::new(), user).reading(id) }
    });
    let a = parts.assets.clone();
    l.pinyin = Box::new(move |t| pinyin_of(&a, t));
    l.predictor = s.prediction.then(|| predictor(parts.coarse()));
    l.reranker = assets.picker(s.model_level.min(ModelLevel::Medium), false);
    let (lexicon, learner) = (parts.lexicon.clone(), parts.learner.clone());
    l.block = Some(Box::new(move |e: &Entry| {
        lexicon.borrow_mut().block_text(e, &mut learner.borrow_mut());
    }));
    let gate = parts.lexicon.borrow_mut().gate();
    let mut learner = parts.learner.borrow_mut();
    let open = learner.habits();
    let forgets = open.clone();
    l.forgotten = Box::new(move |t| forgets.forget(t));
    (l.emoji, l.symbols, l.phrases) = asides(s, parts, learner.use_habits);
    l.habits = learner.habits_now();
    l.kind = kinds::table(&u16s(im));
    // the record's own, not the session's habits: habits off keeps the blocks
    l.blocked_under = Box::new(move |c| open.blocked_under(c));
    l.held = Box::new(move |t| gate.holds(t));
    l
}

// what stands beside a table's or the strokes' words: emoji, symbols and the built-in phrases, each where it is on
fn asides<'d>(s: &EngineSettings, parts: &Parts<'d>, habits: bool) -> (OfWord<'d>, OfWord<'d>, OfWord<'d>) {
    let none = || -> OfWord<'d> { Box::new(|_| Vec::new()) };
    let (mut emoji, mut symbols, mut phrases) = (none(), none(), none());
    let assets = &parts.assets;
    if s.emoji {
        let a = assets.clone();
        emoji = Box::new(move |w: &str| a.emoji_of(w));
    }
    if s.symbols {
        let a = assets.clone();
        symbols = Box::new(move |w: &str| a.symbols_of(w));
    }
    if s.built_in_phrases {
        // the book the session was made with: picked at its first word
        let (lexicon, clock) = (parts.lexicon.clone(), parts.clock.clone());
        let book: OnceCell<PhraseBook> = OnceCell::new();
        phrases = Box::new(move |w: &str| {
            let book = book.get_or_init(|| lexicon.borrow().phrases(habits));
            book.built_ins_of(w, || clock.calendar()).into_iter().map(|o| clock.fill(o)).collect()
        });
    }
    (emoji, symbols, phrases)
}

// a table's lookup: learning as full pinyin does, leaving codes alone; no phrases, emoji or 联想 (the result is to be
// typed by code); habits off as pinyin's own
// typed on the table's own keys, [letters] where of several
fn look_up<'d>(parts: &Parts<'d>, letters: Option<&NineKeyLetters>) -> Typing<'d> {
    let home = parts.session_user();
    let coarse = parts.coarse();
    let assets = &parts.assets;
    let keys = match letters {
        None => Keys::Plain(Box::new(PinyinSegmenter::new())),
        Some(l) => Keys::Keyed(Box::new(T9Segmenter::new(&[], false, l, false))),
    };
    let mut p = PinyinParts::new(assets.pinyin, assets.index, keys);
    p.spell = letters.is_some();
    p.prediction = false;
    p.built_in_phrases = false;
    p.long_phrases = false;
    p.clock = parts.clock.clone();
    p.block = Some(block_with(parts, |_, e| vec![e.clone()]));
    p.extensions = Some(parts.extensions.for_session(home.clone()));
    p.char_readings = assets.shelf().map(|s| s.char_readings());
    let mut learner = parts.learner.borrow_mut();
    let lex = parts.lexicon.clone();
    p.added_words = if learner.use_habits { Box::new(move || lex.borrow().added_texts()) } else { Box::new(Vec::new) };
    p.coarse = coarse;
    p.learn_to = LearnTo { habits: learner.habits_now(), kind: u16s(kinds::FULL), simplify: parts.simplify() };
    drop(learner);
    Typing::new(PinyinSession::new(p, None), home)
}

/// `MadeOnUse`: a session made when first told a key or context (a table's lookup, which most never use); till then
/// it shows nothing and keeps its learning.
pub struct MadeOnUse<'d> {
    make: RefCell<Option<MakeSession<'d>>>,
    made: RefCell<Option<Box<dyn LookUpSession + 'd>>>,
    learning: bool,
}

type MakeSession<'d> = Box<dyn FnOnce() -> Box<dyn LookUpSession + 'd> + 'd>;

impl<'d> MadeOnUse<'d> {
    pub fn new(make: MakeSession<'d>) -> Self {
        MadeOnUse { make: RefCell::new(Some(make)), made: RefCell::new(None), learning: true }
    }

    fn session(&self) -> std::cell::RefMut<'_, Box<dyn LookUpSession + 'd>> {
        if self.made.borrow().is_none() {
            let make = self.make.borrow_mut().take().expect("made once");
            let mut s = make();
            s.set_learning(self.learning);
            *self.made.borrow_mut() = Some(s);
        }
        std::cell::RefMut::map(self.made.borrow_mut(), |m| m.as_mut().expect("made above"))
    }

    fn made(&mut self) -> Option<&mut Box<dyn LookUpSession + 'd>> {
        self.made.get_mut().as_mut()
    }
}

impl Session for MadeOnUse<'_> {
    fn apply(&mut self, action: &Action) -> Snapshot {
        self.session().apply(action)
    }

    fn reads(&self, c: u16) -> bool {
        self.session().reads(c)
    }

    fn starts(&self, c: u16) -> bool {
        self.session().starts(c)
    }

    fn ends_input(&self, c: u16) -> bool {
        self.session().ends_input(c)
    }

    fn tops(&self, c: u16) -> bool {
        self.session().tops(c)
    }

    fn has_room(&self, keys: usize) -> bool {
        self.made.borrow().as_ref().is_none_or(|m| m.has_room(keys))
    }

    fn learning(&self) -> bool {
        self.learning
    }

    fn set_learning(&mut self, on: bool) {
        self.learning = on;
        if let Some(m) = self.made() {
            m.set_learning(on);
        }
    }

    fn candidates(&mut self, from: i32, count: i32) -> Vec<Choice> {
        self.made().map(|m| m.candidates(from, count)).unwrap_or_default()
    }

    fn offers(&mut self, index: i32) -> Offers {
        self.made().map_or(Offers::NONE, |m| m.offers(index))
    }

    fn why(&mut self, index: i32) -> Option<Why> {
        self.made().and_then(|m| m.why(index))
    }

    fn looked_up(&mut self, index: i32) -> Option<Text> {
        self.made().and_then(|m| m.looked_up(index))
    }

    fn template(&mut self, index: i32) -> Option<String> {
        self.made().and_then(|m| m.template(index))
    }

    fn reading_of(&mut self, index: i32) -> Option<Vec<WordReading>> {
        self.made().and_then(|m| m.reading_of(index))
    }

    fn reread(&mut self) -> Option<Snapshot> {
        self.made().and_then(|m| m.reread())
    }

    fn passed_on(&mut self) {
        if let Some(m) = self.made() {
            m.passed_on();
        }
    }

    fn typed(&mut self, text: &[u16]) {
        if let Some(m) = self.made() {
            m.typed(text);
        }
    }

    fn before_cursor(&self) -> Text {
        self.made.borrow().as_ref().map(|m| m.before_cursor()).unwrap_or_default()
    }

    fn rank_after(&mut self, before: &[u16]) {
        if let Some(m) = self.made() {
            m.rank_after(before);
        }
    }

    fn last_commit(&self) -> Option<Commit> {
        self.made.borrow().as_ref().and_then(|m| m.last_commit())
    }

    fn rereads(&self) -> bool {
        self.made.borrow().as_ref().is_some_and(|m| m.rereads())
    }

    fn picks_held(&self) -> usize {
        self.made.borrow().as_ref().map_or(0, |m| m.picks_held())
    }

    fn keys_held(&self) -> usize {
        self.made.borrow().as_ref().map_or(0, |m| m.keys_held())
    }

    fn piece_held(&self) -> Option<usize> {
        self.made.borrow().as_ref().and_then(|m| m.piece_held())
    }
}

impl LookUpSession for MadeOnUse<'_> {
    fn hand_back(&mut self) -> HandedBack {
        self.session().hand_back()
    }
}

impl EngineSession for TableSession<'_> {}

// `stroke(s)`: a table's language and learning under the strokes, as 笔画查字's blocks are filed; None without the
// owner's shelf
fn stroke<'d>(s: &EngineSettings, parts: &Parts<'d>) -> Option<Box<dyn EngineSession + 'd>> {
    let assets = &parts.assets;
    let shelf = assets.shelf()?;
    let home = parts.session_user();
    let coarse = parts.coarse();
    let mut learner = parts.learner.borrow_mut();
    let options = StrokeOptions { page_size: s.page_size as usize, space_picks_prediction: s.space_picks_prediction };
    let open = learner.habits();
    let forgets = open.clone();
    let gate = parts.lexicon.borrow_mut().gate();
    let a = assets.clone();
    let (lex, changes) = (parts.lexicon.clone(), parts.lexicon.clone());
    let habits_on = learner.use_habits;
    let (emoji, symbols, phrases) = asides(s, parts, habits_on);
    let p = StrokeParts {
        data: assets.pinyin,
        index: assets.index,
        words: shelf.words,
        scored_by_user: true,
        strokes: shelf.stroke_index().zip(shelf.stroke_words()),
        options,
        prediction: s.prediction,
        coarse,
        habits: learner.habits_now(),
        kind: kinds::table(&u16s(lookup::BLOCK_TABLE)),
        block: Some(block_with(parts, |m, e| m.however_read(e))),
        forgotten: Box::new(move |t| forgets.forget(t)),
        // the record's own, not the session's habits: habits off keeps the blocks
        blocked_under: Some(Box::new(move |c| open.blocked_under(c))),
        held: Box::new(move |t| gate.holds(t)),
        simplify: {
            let simplify = parts.simplify();
            Box::new(move |t| simplify(t))
        },
        reading_of: Box::new(move |w| pinyin_of(&a, w)),
        clock: parts.clock.clone(),
        // `addedNow`: none while habits are off
        added_texts: Box::new(move || if habits_on { lex.borrow().added_texts() } else { Vec::new() }),
        added_changes: Box::new(move || changes.borrow().added_changes()),
        emoji,
        symbols,
        phrases,
    };
    drop(learner);
    let mut session = StrokeSession::new(p, None).with_char_readings(shelf.char_readings());
    if let Some(strokes) = shelf.strokes() {
        let p = parts.clone();
        let merged: MergedByStrokes = Box::new(move |file| {
            let lexicon = p.lexicon.borrow();
            let (bytes, on_error) = (lexicon.merged_bytes(file), lexicon.on_error());
            p.tables.merged_by_strokes(strokes, file, bytes, lexicon.indexes()?, &|e| on_error(e))
        });
        // asked for now, not at the first 分词
        if let Some(file) = home.borrow().as_ref().and_then(|side| side.model.merged()) {
            parts.tables.retry_by_strokes();
            merged(file);
        }
        session = session.with_merged(merged);
    }
    Some(Box::new(Lent::new(session, home)))
}

// `assets.pinyinOf(text)`
pub(super) fn pinyin_of(assets: &EngineAssets<'_>, text: &[u16]) -> Option<Text> {
    super::queries::pinyins_of(assets, &[text.to_vec()], false).remove(text).flatten()
}

// 辅助码's table as each input starts, where a scheme is chosen and [im]'s keys type it
fn aux_table<'d>(im: &str, s: &EngineSettings, parts: &Parts<'d>) -> Option<AuxSource<'d>> {
    let assets = parts.assets.clone();
    // 乱序17's keys type initials only
    let luan17 = aux_keys(im, s) == AuxKeys::Luan17;
    let typed = move |t: &Rc<AuxTable>| !luan17 || t.by_initials();
    match s.aux_code {
        AuxScheme::Off => None,
        AuxScheme::Imported => {
            let files = parts.learner.borrow().files().cloned()?;
            Some(Box::new(move || assets.imported_aux_code(&*files).filter(&typed)))
        }
        built_in => Some(Box::new(move || assets.aux_code(built_in).filter(&typed))),
    }
}

fn aux_keys(im: &str, s: &EngineSettings) -> AuxKeys {
    match im {
        im::SHUANGPIN if s.shuangpin == LUAN17 => AuxKeys::Luan17,
        im::T9 => AuxKeys::Nine(s.nine_keys.clone()),
        im::SHUANGPIN_NINE => AuxKeys::Nine(NineKeyLetters::nine_sp().clone()),
        _ => AuxKeys::Letters,
    }
}

// [aux_keys] for 辅助码直接接着打, which reads the codes grouped keys send
fn direct_keys(im: &str, s: &EngineSettings) -> AuxKeys {
    match im {
        im::PINYIN_KEYS18 | im::SHUANGPIN_KEYS18 => AuxKeys::Nine(NineKeyLetters::g18().clone()),
        im::PINYIN_KEYS | im::SHUANGPIN_KEYS14 => AuxKeys::Nine(NineKeyLetters::g14().clone()),
        im::PINYIN_KEYS_OWN | im::SHUANGPIN_KEYS_OWN => {
            AuxKeys::Nine(s.own_keyboard().unwrap_or_else(|| NineKeyLetters::g14().clone()))
        }
        _ => aux_keys(im, s),
    }
}

// `StrokeFilter(it, assets::strokes, pageSize, singles)`; tones by the pinyin typed
fn stroke_filter<'d>(
    made: Box<dyn EngineSession + 'd>,
    s: &EngineSettings,
    parts: &Parts<'d>,
) -> StrokeFilterSession<'d, 'd, Box<dyn EngineSession + 'd>> {
    let assets = &parts.assets;
    let singles = s.stroke_singles.max(0) as usize;
    let tones: Option<&'d dyn ReadingTable> = Some(&assets.pinyin.tones);
    let strokes: Option<&'d dyn StrokeStarts> = assets.strokes().map(|st| st as &dyn StrokeStarts);
    let filter =
        StrokeFilter::new(strokes, FILTER_LOOK_AHEAD, singles).with_mode(s.stroke_mode).with_tones(tones, s.tone_mode);
    let a = assets.clone();
    let filter = filter.with_char_tones(Box::new(move |c| a.candidate_readings().tones_of(c)));
    StrokeFilterSession::new(made, Some(filter), s.page_size as usize)
}

// `InkOver(it, ::handwritingSession)`: the user's model lent to the handwriting for each of its calls
fn ink_over<'d>(
    made: Box<dyn EngineSession + 'd>,
    s: &EngineSettings,
    parts: &Parts<'d>,
) -> InkOver<'d, Box<dyn EngineSession + 'd>> {
    let (p, settings) = (parts.clone(), s.clone());
    let home: Rc<RefCell<Option<Home<'d>>>> = Rc::default();
    let made_home = home.clone();
    let make = Box::new(move || {
        let user = p.session_user();
        *made_home.borrow_mut() = Some(user);
        handwriting_session(&settings, &p)
    });
    let lend = Box::new(move |h: &mut HandwritingSession<'d>, lending: bool| {
        let home = home.borrow();
        let Some(home) = home.as_ref() else { return };
        if lending {
            h.user = home.borrow_mut().take();
        } else if let Some(side) = h.user.take() {
            let mut home = home.borrow_mut();
            // home first: a sync that panics leaves it there
            let side = home.insert(side);
            if !std::thread::panicking() {
                side.sync();
            }
        }
    });
    InkOver::new(made, make).with_lend(lend)
}

/// `handwritingSession`: read as pinyin reads a sentence, its words, the user's among them, and their counts.
fn handwriting_session<'d>(s: &EngineSettings, parts: &Parts<'d>) -> HandwritingSession<'d> {
    let assets = &parts.assets;
    // the shelf's one table of each character's readings, which pinyin and 笔画 read too
    let mut p = match assets.shelf() {
        Some(shelf) => HandwritingParts::with_readings(assets.pinyin, assets.index, shelf.char_readings()),
        None => HandwritingParts::new(assets.pinyin, assets.index),
    };
    p.coarse = parts.coarse();
    p.page_size = s.page_size as usize;
    p.prediction = s.prediction;
    let gate = parts.lexicon.borrow_mut().gate();
    p.held = Rc::new(move |t| gate.holds(t));
    p.reranker = assets.picker(s.model_level.min(ModelLevel::Medium), false);
    let (lexicon, learner) = (parts.lexicon.clone(), parts.learner.clone());
    let mut block = block_with(parts, |m, e| m.however_read(e));
    p.block = Some(Box::new(move |m: Option<&mut UserModel<'d>>, e: &Entry| match m {
        Some(m) => block(m, e),
        None => lexicon.borrow_mut().block_text(e, &mut learner.borrow_mut()),
    }));
    let learner = parts.learner.clone();
    p.forgotten = Box::new(move |t| learner.borrow_mut().habits().forget(t));
    p.ended = parts.latest_piece.get();
    p.habits = parts.learner.borrow_mut().habits_now();
    let simplify = parts.simplify();
    p.simplify = Box::new(move |t| simplify(t));
    HandwritingSession::new(p, None)
}

// `ENGLISH ->`: the record's English words while habits are on, the phrases' wall time from the clock
fn english<'d>(s: &EngineSettings, parts: &Parts<'d>) -> EnglishSession<'d> {
    let mut learner = parts.learner.borrow_mut();
    let habits = learner.use_habits;
    let user = if habits { learner.english_user() } else { Rc::new(EnglishUser::off()) };
    let mut lexicon = parts.lexicon.borrow_mut();
    let mut p = EnglishParts::new(user);
    p.page_size = s.page_size;
    p.coarse_words = coarse_list().to_vec();
    p.nine_keys = s.nine_keys.clone();
    p.auto_space = s.english_auto_space && !s.english_desk;
    p.sentence_caps = s.english_sentence_caps;
    p.desk = s.english_desk;
    p.autocorrect = !s.english_desk || s.english_desk_autocorrect;
    let clock = parts.clock.clone();
    let now = Box::new(move || {
        let [y, mo, d, h, mi, sec] = clock.now.get();
        Now::new(y, mo, d, h, mi, sec)
    });
    p.phrases = EnglishPhrases::new(lexicon.phrases(habits), now);
    p.blocks = Some(lexicon.english_blocks());
    EnglishSession::new(parts.assets.english(), p)
}

impl EngineSession for EnglishSession<'_> {
    fn is_english(&self) -> bool {
        true
    }

    // read by the session itself as the key comes
    fn glide(&mut self, g: GlidePath) -> Option<Action> {
        Some(Action::Glide { glide: Some(g), readings: None })
    }
}

// `strokeLookup` where Kotlin puts one: full pinyin's u; full 双拼's capital U, but 乱序17's screen has no p; glide
// round full pinyin, the nine keys and full 双拼
fn over_pinyin<'d>(im: &str, typing: Typing<'d>, s: &EngineSettings, parts: &Parts<'d>) -> Box<dyn EngineSession + 'd> {
    let home = typing.home.clone();
    let key = match im {
        im::PINYIN => Some(lookup::KEY),
        im::SHUANGPIN if s.chaizi && s.scheme_name() != "LUAN17" => Some(CAPITAL_U),
        _ => None,
    };
    let inner: Box<dyn EngineSession + 'd> = match key {
        Some(key) => Box::new(stroke_lookup(typing, key, s, parts)),
        None => Box::new(typing),
    };
    let spelling = match im {
        im::PINYIN | im::T9 => GlideSpelling::full(),
        im::SHUANGPIN => GlideSpelling::shuangpin(s.scheme()),
        _ => return inner,
    };
    let between = Action::Key { char: SEPARATOR, glided: false, at: f32::NAN, touch: None, caps_lock: false };
    let read = pinyin_read(parts, home, spelling);
    let mut g = GlideSession::new(inner, between, read)
        .blocked(glide_held_back(parts))
        .held_back(Box::new(held_back))
        .block_other(block_other_reading(parts));
    if im == im::T9 {
        g = g.typed(Box::new(|c| {
            if c == SEPARATOR { glided_key(c) } else { Action::Letter { letter: c, again: false, glided: true } }
        }));
        g = g.readings(NINE_KEYS_READINGS);
    }
    Box::new(g)
}

// `pinyinGlide.decode(g.path, g.layout, n, spelling)` with `glideUser()`: the session's model, scored as it scores
fn pinyin_read<'d>(parts: &Parts<'d>, home: Home<'d>, spelling: GlideSpelling) -> Read<'d> {
    let (glide, assets) = (parts.pinyin_glide.clone(), parts.assets.clone());
    Box::new(move |g: &GlidePath, n| {
        let layout = GlideLayout::new(&g.keys);
        let mut glide = glide.borrow_mut();
        let glide =
            glide.get_or_insert_with(|| PinyinGlide::new(assets.pinyin, assets.index, WEIGHTS, Penalties::default()));
        let mut home_side = home.borrow_mut();
        let Some(side) = home_side.as_mut() else {
            return glide.decode(&g.path, &layout, n, &spelling, &GlideUser::none());
        };
        side.sync();
        let model = &side.model;
        let scorer = UserScorer::new(&assets.pinyin.model, model, DEFAULT_WEIGHT);
        let context = scorer.context(NO_WORD, NO_WORD);
        let trigrams = scorer.trigrams(context);
        let unigram = |w: i32| scorer.score_after(context, trigrams, w);
        let learned = |w: i32| model.count(w) > 0.0;
        let blocked = |w: i32, node: i32| model.blocked_at(w, node);
        // `user to user.changes`: the model by identity, as Kotlin's reference
        let user = GlideUser {
            version: Some(vec![model.serial(), i64::from(model.changes)]),
            unigram: Some(&unigram),
            words: Some(model as &dyn UserWords),
            learned: Some(&learned),
            blocked: &blocked,
        };
        glide.decode(&g.path, &layout, n, &spelling, &user)
    })
}

// `glideHeldBack()`: blocked words and coarse ones not added by the user, as the decoders leave out
fn glide_held_back<'d>(parts: &Parts<'d>) -> Withheld<'d> {
    let coarse = coarse_texts(&parts.added_now());
    let lexicon = parts.lexicon.clone();
    Box::new(move |w| lexicon.borrow_mut().withheld(w) || coarse.contains(w))
}

// `heldBack(pinyin)`: a glide's word the session held back, committed anyway, learned as a pick over the first
fn held_back(s: &mut Box<dyn EngineSession + '_>, r: &GlideReading) {
    if !s.learning() || r.pinyin.is_empty() {
        return;
    }
    let first = s.candidates(0, 1).into_iter().next().map(|c| c.text).unwrap_or_default();
    s.held_back(&r.word, &r.pinyin, first);
}

// `blockOtherReading`: a glide's other reading blocked as a long press would; none where it does not read so
fn block_other_reading<'d>(parts: &Parts<'d>) -> BlockOther<'d> {
    let (lexicon, learner) = (parts.lexicon.clone(), parts.learner.clone());
    Box::new(move |r: &GlideReading, act| {
        let e = word_lists::entry(&lossy(&r.word), &lossy(&r.pinyin))?;
        if act {
            lexicon.borrow_mut().block_all(&[e], &mut learner.borrow_mut());
        }
        Some(BlockScope::Everywhere)
    })
}

/// `strokeLookup(pinyin, key)`: 笔画查字 over a pinyin session, its blocks filed under the strokes' own table.
fn stroke_lookup<'d>(
    typing: Typing<'d>,
    key: u16,
    s: &EngineSettings,
    parts: &Parts<'d>,
) -> StrokeLookup<'d, Typing<'d>> {
    let mut l = StrokeLookup::new(typing, parts.assets.strokes(), s.page_size as usize);
    let assets = parts.assets.clone();
    l.reading = Box::new(move |c| u16s(&assets.char_reading(&String::from_utf16_lossy(c))));
    let lexicon = parts.lexicon.clone();
    l.blocked = Box::new(move |t| lexicon.borrow_mut().withheld(t));
    l.follow = Box::new(|t: &mut Typing<'d>, text: &[u16]| t.lent(|p| p.follow(text)));
    l.retype = Box::new(|t: &mut Typing<'d>, keys: &[u16]| t.lent(|p| p.type_all(keys)));
    let learner = parts.learner.clone();
    l.blocked_under = Box::new(move |strokes| learner.borrow_mut().habits().blocked_under(&stroke_code(strokes)));
    let learner = parts.learner.clone();
    l.block_under = Some(Box::new(move |strokes, text| {
        learner.borrow_mut().habits().block_under(&stroke_code(strokes), text, true)
    }));
    l.key = key;
    l
}

fn stroke_code(strokes: &[u16]) -> Code {
    Code::new(kinds::table(&u16s(lookup::BLOCK_TABLE)), strokes.to_vec())
}

impl EngineSession for StrokeLookup<'_, Typing<'_>> {
    fn held_back(&mut self, word: &[u16], reading: &[u16], first: Text) {
        self.pinyin.held_back(word, reading, first);
    }
}

// the pinyin family's keyboards, None for any other name
fn pinyin_family<'d>(im: &str, s: &EngineSettings, parts: &Parts<'d>) -> Option<Typing<'d>> {
    let assets = &parts.assets;
    let latin: Vec<&'d dyn LatinSource> = Vec::new();
    let latin = if s.latin_words { with_latin(assets) } else { latin };
    let keys = |letters: &NineKeyLetters, latin: Vec<&'d dyn LatinSource>| {
        Keys::Keyed(Box::new(
            T9Segmenter::new(&s.fuzzy, false, letters, s.typos)
                .with_corrections(s.corrections)
                .with_latin(latin)
                .with_initials_alone(s.abbreviations),
        ))
    };
    let full = u16s(kinds::FULL);
    let typing = match im {
        im::PINYIN => {
            let seg = PinyinSegmenter::with(&s.fuzzy, s.typos, s.typos)
                .with_corrections(s.corrections)
                .with_latin(latin)
                .with_initials_alone(s.abbreviations);
            let chaizi = chaizi(parts, s.chaizi);
            Spec::new(Keys::Plain(Box::new(seg)), false, chaizi, full)
        }
        im::PINYIN_KEYS | im::PINYIN_KEYS18 | im::PINYIN_KEYS_OWN | im::T9 => {
            let letters = match im {
                im::PINYIN_KEYS => NineKeyLetters::g14().clone(),
                im::PINYIN_KEYS18 => NineKeyLetters::g18().clone(),
                im::PINYIN_KEYS_OWN => s.own_keyboard().unwrap_or_else(|| NineKeyLetters::g14().clone()),
                _ => s.nine_keys.clone(),
            };
            let chaizi = keyed_chaizi(parts, s, &letters, None);
            Spec::new(keys(&letters, latin), true, chaizi, full)
        }
        im::ZHUYIN_NINE | im::ZHUYIN => {
            let (letters, kind) = if im == im::ZHUYIN_NINE {
                (ZhuyinKeys::nine(), kinds::ZHUYIN_NINE)
            } else {
                (ZhuyinKeys::dachen(), kinds::ZHUYIN_DACHEN)
            };
            let mut spec = Spec::new(keys(letters, Vec::new()), true, Box::new(NoParts), u16s(kind));
            spec.tones = true;
            spec
        }
        im::SHUANGPIN_KEYS18 | im::SHUANGPIN_KEYS14 | im::SHUANGPIN_KEYS_OWN | im::SHUANGPIN_NINE => {
            let own = if im == im::SHUANGPIN_KEYS_OWN { s.own_keyboard() } else { None };
            let letters = own.as_ref().unwrap_or_else(|| letters_of(im));
            let seg = GroupedShuangpinSegmenter::new(s.scheme(), letters, &s.fuzzy, true)
                .with_initials_alone(s.abbreviations, s.shuangpin_unpaired_slips)
                .with_neighbours(s.typos)
                .with_corrections(s.corrections)
                .with_latin(latin);
            let chaizi = keyed_chaizi(parts, s, letters, Some(s.scheme()));
            let mut spec = Spec::new(Keys::Keyed(Box::new(seg)), true, chaizi, kinds::shuangpin(&u16s(&s.shuangpin)));
            spec.keys_shown = s.shuangpin_keys_shown;
            spec.scheme = true;
            spec
        }
        im::SHUANGPIN => {
            // one 拆字 switch for full pinyin's u and full 双拼's capital U
            let capital_u = s.chaizi;
            let seg = ShuangpinSegmenter::new(s.scheme(), &s.fuzzy, s.typos, true)
                .with_initials_alone(s.abbreviations, s.shuangpin_unpaired_slips)
                .with_neighbours(s.typos)
                .with_corrections(s.corrections)
                .with_latin(latin)
                .with_capital_u(capital_u);
            let chaizi: Box<dyn PartsLookup + 'd> = if capital_u {
                Box::new(ShuangpinParts::new(s.scheme(), FullParts::new(parts)))
            } else {
                Box::new(NoParts)
            };
            let keys = if s.scheme().is_luan17() { Keys::Pinned(Box::new(seg)) } else { Keys::Plain(Box::new(seg)) };
            let mut spec = Spec::new(keys, true, chaizi, kinds::shuangpin(&u16s(&s.shuangpin)));
            spec.keys_shown = s.shuangpin_keys_shown;
            spec.scheme = true;
            spec
        }
        _ => return None,
    };
    Some(pinyin_session(im, typing, s, parts))
}

fn with_latin<'d>(assets: &Rc<EngineAssets<'d>>) -> Vec<&'d dyn LatinSource> {
    let mut latin = vec![assets.latin_words() as &dyn LatinSource];
    latin.extend(assets.user_latin().map(|u| u as &dyn LatinSource));
    latin
}

/// What a pinyin-family session differs in (`pinyinSession`'s arguments).
struct Spec<'d> {
    keys: Keys<'d>,
    spell: bool,
    keys_shown: bool,
    chaizi: Box<dyn PartsLookup + 'd>,
    kind: Text,
    tones: bool,
    scheme: bool,
}

impl<'d> Spec<'d> {
    fn new(keys: Keys<'d>, spell: bool, chaizi: Box<dyn PartsLookup + 'd>, kind: Text) -> Self {
        Spec { keys, spell, keys_shown: false, chaizi, kind, tones: false, scheme: false }
    }
}

// `pinyinSession`: built-in phrases only on full pinyin's keyboards; the model as the habits switch says
fn pinyin_session<'d>(im: &str, spec: Spec<'d>, s: &EngineSettings, parts: &Parts<'d>) -> Typing<'d> {
    // before the learner is lent: it asks for the files
    let direct = if s.aux_direct && im::reads_aux_direct(im, &s.shuangpin) { aux_table(im, s, parts) } else { None };
    let mut learner = parts.learner.borrow_mut();
    let habits = learner.use_habits;
    let mut lexicon = parts.lexicon.borrow_mut();
    let home = if habits { lexicon.user(&mut learner) } else { lexicon.fresh_user(&mut learner) };
    let assets = &parts.assets;
    let mut p = PinyinParts::new(assets.pinyin, assets.index, spec.keys);
    if spec.scheme {
        p.spelling = Spelling::Scheme(s.scheme_name().to_string());
    }
    if spec.tones {
        let data = assets.pinyin;
        p.tone_allows =
            Some(Box::new(move |cp: u32, syllable: i32, tone: i32| data.tones.allows(cp as i32, syllable, tone)));
    }
    if s.fuzzy_even {
        p.penalties.fuzzy = FUZZY_EVEN;
    }
    p.spell = spec.spell;
    p.keys_shown = spec.keys_shown;
    p.page_size = s.page_size as usize;
    p.prediction = s.prediction;
    p.space_picks_prediction = s.space_picks_prediction;
    p.clock = parts.clock.clone();
    p.phrase_book = lexicon.phrases(habits);
    p.built_in_phrases = s.built_in_phrases;
    let zhuyin = spec.kind == u16s(kinds::ZHUYIN_NINE) || spec.kind == u16s(kinds::ZHUYIN_DACHEN);
    p.common_words = if habits && !zhuyin { lexicon.common_words() } else { CommonWordBook::none() };
    if s.emoji {
        let a = assets.clone();
        p.emoji = Box::new(move |w: &str| a.emoji_of(w));
    }
    if s.symbols {
        let a = assets.clone();
        p.symbols = Box::new(move |w: &str| a.symbols_of(w));
    }
    p.chaizi = spec.chaizi;
    p.block = Some(block_with(parts, |_, e| vec![e.clone()]));
    let added: HashSet<Text> = if habits { lexicon.added_texts().into_iter().collect() } else { HashSet::new() };
    let lex = parts.lexicon.clone();
    p.added_words = if habits { Box::new(move || lex.borrow().added_texts()) } else { Box::new(Vec::new) };
    p.coarse = coarse_but(&added, assets.index);
    p.learn_to = LearnTo { habits: learner.habits_now(), kind: spec.kind, simplify: parts.simplify() };
    p.extensions = Some(parts.extensions.for_session(home.clone()));
    p.reranker = assets.picker(s.model_level, im::NINE_KEYS.contains(&im));
    if let Some(table) = direct {
        let reranker = assets.picker(s.model_level, im::NINE_KEYS.contains(&im));
        p.direct = Some(DirectParts { table, keys: direct_keys(im, s), reranker });
    }
    p.char_readings = assets.shelf().map(|s| s.char_readings());
    drop(lexicon);
    drop(learner);
    Typing::new(PinyinSession::new(p, None), home)
}

// the session's `block`, as PinyinSession takes it
type BlockWith<'d> = Box<dyn FnMut(&mut UserModel<'d>, &Entry) + 'd>;

// `lexicon::block`: the lent model blocked by the session's call, the other at home, the lists and pins; [blocked]:
// the entries that go with the one named, itself among them
fn block_with<'d>(parts: &Parts<'d>, blocked: impl Fn(&UserModel<'d>, &Entry) -> Vec<Entry> + 'd) -> BlockWith<'d> {
    let (lexicon, learner) = (parts.lexicon.clone(), parts.learner.clone());
    Box::new(move |m: &mut UserModel<'d>, e: &Entry| {
        let entries = blocked(m, e);
        lexicon.borrow_mut().list_blocked(&entries);
        for e in &entries {
            m.block(e);
        }
        lexicon.borrow().block_homes(&entries);
        learner.borrow_mut().unpin_everywhere(std::slice::from_ref(&e.text));
    })
}

/// `chaizi(on)`: characters by parts' pinyin minus blocked ones, a polyphone hint shown in the reading drawn.
struct FullParts<'d> {
    parts: Parts<'d>,
}

impl<'d> FullParts<'d> {
    fn new(parts: &Parts<'d>) -> Self {
        FullParts { parts: parts.clone() }
    }
}

impl PartsLookup for FullParts<'_> {
    fn of(&self, letters: &str) -> Vec<(String, String)> {
        let found = self.parts.assets.chaizi_of(letters);
        let mut lexicon = self.parts.lexicon.borrow_mut();
        found.into_iter().filter(|(c, _)| !lexicon.withheld(&u16s(c))).collect()
    }

    fn shown_in(&self, text: &str, before: &str, hint: Option<&str>) -> Option<String> {
        reading_shown(&self.parts, text, before, hint)
    }
}

// `readingShown`: a polyphone blocked in the reading 候选词注音 draws
fn reading_shown(parts: &Parts, text: &str, before: &str, hint: Option<&str>) -> Option<String> {
    let r = parts.assets.candidate_readings().one_of(text, before, hint)?;
    Some(syllables().spelling(r.syllable).to_string())
}

fn chaizi<'d>(parts: &Parts<'d>, on: bool) -> Box<dyn PartsLookup + 'd> {
    if on { Box::new(FullParts::new(parts)) } else { Box::new(NoParts) }
}

/// `keyedChaizi`: 拆字 on grouped [letters], typed in [scheme]'s keys too unless None; none with 拆字 off.
struct KeyedChaizi<'d> {
    parts: Parts<'d>,
    letters: NineKeyLetters,
    scheme: Option<&'static ShuangpinScheme>,
    table: RefCell<Option<Rc<KeyedParts<'static>>>>,
}

impl KeyedChaizi<'_> {
    fn table(&self) -> Rc<KeyedParts<'static>> {
        self.table.borrow_mut().get_or_insert_with(|| self.parts.assets.keyed_parts(&self.letters, self.scheme)).clone()
    }
}

impl PartsLookup for KeyedChaizi<'_> {
    fn key(&self) -> u16 {
        CHAIZI
    }

    fn read(&self, typed: &str) -> String {
        typed.to_string()
    }

    fn of(&self, letters: &str) -> Vec<(String, String)> {
        let found = self.table().of_typed(&u16s(letters));
        let kept: Vec<String> = {
            let mut lexicon = self.parts.lexicon.borrow_mut();
            found.into_iter().filter(|c| !lexicon.withheld(&u16s(c))).collect()
        };
        self.parts.assets.shown_parts(kept)
    }

    fn spelt(&self, typed: &str, text: &str) -> Option<Vec<(String, usize)>> {
        self.table().spelling(&u16s(typed), text)
    }

    fn shown_in(&self, text: &str, before: &str, hint: Option<&str>) -> Option<String> {
        reading_shown(&self.parts, text, before, hint)
    }
}

fn keyed_chaizi<'d>(
    parts: &Parts<'d>,
    s: &EngineSettings,
    letters: &NineKeyLetters,
    scheme: Option<&'static ShuangpinScheme>,
) -> Box<dyn PartsLookup + 'd> {
    if !s.chaizi {
        return Box::new(NoParts);
    }
    parts.assets.want_parts(letters, scheme);
    Box::new(KeyedChaizi { parts: parts.clone(), letters: letters.clone(), scheme, table: RefCell::new(None) })
}

/// A session that holds the user's model while it is lent ([Lent]).
pub trait Borrower<'d> {
    fn user_slot(&mut self) -> &mut Option<UserSide<'d>>;
}

impl<'d> Borrower<'d> for PinyinSession<'d> {
    fn user_slot(&mut self) -> &mut Option<UserSide<'d>> {
        &mut self.user
    }
}

impl<'d> Borrower<'d> for StrokeSession<'d> {
    fn user_slot(&mut self) -> &mut Option<UserSide<'d>> {
        &mut self.user
    }
}

/// A session as the engine holds it: its user model lent from [Home] for each call, since one model serves every
/// session as Kotlin's shared object does.
pub struct Lent<'d, S> {
    session: S,
    pub(super) home: Home<'d>,
}

/// A pinyin-family session as the engine holds it.
pub type Typing<'d> = Lent<'d, PinyinSession<'d>>;

impl<'d, S: Borrower<'d>> Lent<'d, S> {
    fn new(session: S, home: Home<'d>) -> Self {
        Lent { session, home }
    }

    // the model lent for one call, its learning applied as it comes home
    fn lent<T>(&mut self, f: impl FnOnce(&mut S) -> T) -> T {
        // a panic in [f] still sends the model home, unsynced: the sessions reset, the model's learning kept
        struct Back<'a, 'd, S: Borrower<'d>> {
            session: &'a mut S,
            home: &'a Home<'d>,
        }
        impl<'d, S: Borrower<'d>> Drop for Back<'_, 'd, S> {
            fn drop(&mut self) {
                if let Some(side) = self.session.user_slot().take()
                    && let Ok(mut home) = self.home.try_borrow_mut()
                {
                    *home = Some(side);
                }
            }
        }
        *self.session.user_slot() = self.home.borrow_mut().take();
        let back = Back { session: &mut self.session, home: &self.home };
        let out = f(&mut *back.session);
        if let Some(side) = back.session.user_slot().take() {
            *back.home.borrow_mut() = Some(side);
        }
        if let Some(side) = back.home.borrow_mut().as_mut() {
            side.sync();
        }
        out
    }

    /// The session itself, the model not lent.
    pub fn session(&mut self) -> &mut S {
        &mut self.session
    }
}

impl<'d, S: Session + Borrower<'d>> Session for Lent<'d, S> {
    fn apply(&mut self, action: &Action) -> Snapshot {
        self.lent(|s| s.apply(action))
    }

    fn aux_by_key(&mut self, on: bool) -> Option<Snapshot> {
        self.lent(|s| s.aux_by_key(on))
    }

    fn codes_over(&self, text: &[u16], hint: &[u16]) -> Vec<Text> {
        self.session.codes_over(text, hint)
    }

    fn reads(&self, c: u16) -> bool {
        self.session.reads(c)
    }

    fn starts(&self, c: u16) -> bool {
        self.session.starts(c)
    }

    fn ends_input(&self, c: u16) -> bool {
        self.session.ends_input(c)
    }

    fn tops(&self, c: u16) -> bool {
        self.session.tops(c)
    }

    fn takes_every_character(&self) -> bool {
        self.session.takes_every_character()
    }

    fn picks_by_digit(&self) -> bool {
        self.session.picks_by_digit()
    }

    fn has_room(&self, keys: usize) -> bool {
        self.session.has_room(keys)
    }

    fn learning(&self) -> bool {
        self.session.learning()
    }

    fn written_after(&mut self, wrote: &[u16]) {
        self.session.written_after(wrote);
    }

    fn set_learning(&mut self, on: bool) {
        self.session.set_learning(on);
    }

    fn candidates(&mut self, from: i32, count: i32) -> Vec<Choice> {
        self.lent(|s| s.candidates(from, count))
    }

    fn offers(&mut self, index: i32) -> Offers {
        self.lent(|s| s.offers(index))
    }

    fn why(&mut self, index: i32) -> Option<Why> {
        self.lent(|s| s.why(index))
    }

    fn typed_reading(&mut self, index: i32) -> Option<Vec<WordReading>> {
        self.lent(|s| s.typed_reading(index))
    }

    fn reading_of(&mut self, index: i32) -> Option<Vec<WordReading>> {
        self.lent(|s| s.reading_of(index))
    }

    fn looked_up(&mut self, index: i32) -> Option<Text> {
        self.lent(|s| s.looked_up(index))
    }

    fn template(&mut self, index: i32) -> Option<String> {
        self.lent(|s| s.template(index))
    }

    fn block_scope(&mut self, index: i32) -> Option<BlockScope> {
        self.lent(|s| s.block_scope(index))
    }

    fn reread(&mut self) -> Option<Snapshot> {
        self.lent(|s| s.reread())
    }

    fn rereads(&self) -> bool {
        self.session.rereads()
    }

    fn passed_on(&mut self) {
        self.lent(|s| s.passed_on());
    }

    fn last_commit(&self) -> Option<Commit> {
        self.session.last_commit()
    }

    fn typed(&mut self, text: &[u16]) {
        self.lent(|s| s.typed(text));
    }

    fn before_cursor(&self) -> Text {
        self.session.before_cursor()
    }

    fn rank_after(&mut self, before: &[u16]) {
        self.lent(|s| s.rank_after(before));
    }

    fn picks_held(&self) -> usize {
        self.session.picks_held()
    }

    fn keys_held(&self) -> usize {
        self.session.keys_held()
    }

    fn piece_held(&self) -> Option<usize> {
        self.session.piece_held()
    }

    fn unseen(&mut self, on: bool) {
        self.lent(|s| s.unseen(on));
    }

    fn pick_kept(&mut self, i: i32) -> Snapshot {
        self.lent(|s| s.pick_kept(i))
    }
}

impl LookUpSession for Typing<'_> {
    fn hand_back(&mut self) -> HandedBack {
        self.lent(|s| s.hand_back())
    }
}

impl EngineSession for Typing<'_> {
    fn held_back(&mut self, word: &[u16], reading: &[u16], first: Text) {
        self.lent(|p| p.held_back(word, reading, || first));
    }
}

impl<'d> EngineSession for Lent<'d, StrokeSession<'d>> {}

/// An input method no session can be made for: shows nothing and takes no key, so the host types it.
pub struct NoSession {
    pub im: String,
    learning: bool,
}

impl Session for NoSession {
    fn apply(&mut self, _action: &Action) -> Snapshot {
        super::keyboard::idle()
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

    fn candidates(&mut self, _from: i32, _count: i32) -> Vec<Choice> {
        Vec::new()
    }

    fn offers(&mut self, _index: i32) -> Offers {
        Offers::NONE
    }
}

impl EngineSession for NoSession {}

#[cfg(test)]
mod tests {
    use super::{Borrower, Lent, Simplified};
    use crate::data::{PinyinData, WordIndex};
    use crate::learn::Simplifier;
    use crate::session::UserSide;
    use crate::user::UserModel;
    use std::cell::{Cell, RefCell};
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::rc::Rc;

    struct Borrowing<'d> {
        user: Option<UserSide<'d>>,
    }

    impl<'d> Borrower<'d> for Borrowing<'d> {
        fn user_slot(&mut self) -> &mut Option<UserSide<'d>> {
            &mut self.user
        }
    }

    // else the user's model stays out of its home, every session typing without it, till the engine closes
    #[test]
    fn a_panic_in_a_lent_call_still_sends_the_model_home() {
        let buf = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data"))
            .expect("fixture.data");
        let data = PinyinData::open(&buf, true).expect("the fixture opens");
        let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
        let model = UserModel::new(&data.dictionary, &data.vocabulary, Some(&index), None, false);
        let home = Rc::new(RefCell::new(Some(UserSide::plain(model))));
        let mut lent = Lent::new(Borrowing { user: None }, home.clone());
        let panicked = catch_unwind(AssertUnwindSafe(|| {
            lent.lent(|s| -> bool {
                assert!(s.user.is_some(), "lent for the call");
                panic!("a key");
            })
        }));
        assert!(panicked.is_err());
        assert!(home.borrow().is_some(), "home again");
        assert!(lent.session.user.is_none());
        assert!(lent.lent(|s| s.user.is_some()), "lent again at the next call");
        assert!(home.borrow().is_some());
    }

    #[test]
    fn a_simplifier_that_panicked_is_made_again() {
        let calls = Rc::new(Cell::new(0));
        let s = Simplified::default();
        let c = calls.clone();
        s.set(Some(Box::new(move || {
            c.set(c.get() + 1);
            assert!(c.get() > 1, "the tables unread");
            Simplifier::none()
        })));
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.get())).is_err());
        s.get();
        s.get();
        assert_eq!(calls.get(), 2);
    }
}
