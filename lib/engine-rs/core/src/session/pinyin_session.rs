// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `PinyinSession`: pinyin, 双拼, the nine keys and grouped keyboards as one session.

use super::aside_blocks;
use super::coarse_candidates::{CoarseCandidates, word_text};
use super::commit_recorder::{self, CommitRecorder, Env};
use super::direct_aux::{Direct, DirectParts};
use super::habit_order::HabitOrder;
use super::long_placing::Shown;
use super::marked::{Before, Fixed, Mark};
use super::nine_keys::{Given, NineKeys};
use super::pinyin_read::{Owned, Read, Shows, is_one_han, misreading, own_word, semicolon_read, separates, u_alone};
use super::predictions::{ModelWords, Parts, Predictions};
use super::space_picks::SpacePicks;
use super::stood::Stood;
use super::{
    Action, BlockScope, ById, Cand, Choice, Clock, Context, Offer, Offers, Pager, Session, Snapshot, Why, offer_rules,
};
use crate::data::{ModelScorer, NO_WORD, NgramModel, PinyinData, WordIndex};
use crate::lattice::{
    Candidate, CharReadings, CoarseWords, Decoder, DecoderParts, DecoderState, Extensions, ExtensionsSource,
    LayerPrior, ModelScores, PackLayers, Penalties, Predictor, TextWords, WordScorer, char_readings_of, previous,
    spaces_as_commas,
};
use crate::learn::commit_rows::{self, Pick};
use crate::learn::{Changes, Commit, LearnLog, LearnState, LearnTo, Word};
use crate::phrase::{CommonWordBook, CustomPhrases, PartsLookup, PhraseBook, Spelling};
use crate::pinyin::flags::SWAP_OUT;
use crate::pinyin::{
    CHAIZI, Keyed, Meant, NineKeyLetters, Pin, SEPARATOR, Segmenter, Slip, SyllableGraph, Touch, Typed, ZhuyinKeys,
    is_separator,
};
use crate::reading::WordReading;
use crate::rerank::SentencePicker;
use crate::table::{HandedBack, LookUpSession};
use crate::text::{Text, code_point_count, is_letter, lossy, u16s, without_last};
use crate::user::{Entry, HabitCounts, LearningUse, UserModel, UserScorer};
use crate::util::LinkedMap;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

/// `PinyinSession.NINE_KEYS_SEPARATOR`: the nine keys' 分词 key.
pub const NINE_KEYS_SEPARATOR: u16 = b'1' as u16;

/// `LETTER_SAID`: before a key's letter on the bar, as a screen reader says it.
pub const LETTER_SAID: &str = "字母 ";

/// `PinyinSession.DEFAULT_PAGE_SIZE`.
pub const DEFAULT_PAGE_SIZE: usize = 5;

// as long as the text the context is read from, so a match is not chance
const OVERLAP: usize = 24;

// past the 103 tokens the large model reads whole: else a buffer sliding under it is read anew on every commit
const RECENT: usize = 128;

/// `recentTail`: the last [RECENT] units of [text], not starting inside a pair.
pub fn recent_tail(text: &[u16]) -> &[u16] {
    if text.len() <= RECENT {
        return text;
    }
    let from = text.len() - RECENT;
    let from = if (0xDC00..0xE000).contains(&text[from]) { from + 1 } else { from };
    &text[from..]
}

/// `readTail`: the last [RECENT] code points of [text], the sentence models' tokens.
pub fn read_tail(text: &[u16]) -> Text {
    let mut n = 0;
    let mut i = text.len();
    while i > 0 && n < RECENT {
        i -= 1;
        if (0xDC00..0xE000).contains(&text[i]) && i > 0 && (0xD800..0xDC00).contains(&text[i - 1]) {
            i -= 1;
        }
        n += 1;
    }
    text[i..].to_vec()
}

/// The session's segmenter: plain (pinyin, 双拼) or keyed (`KeyedSegmenter`: the nine keys, grouped keyboards).
pub enum Keys<'d> {
    Plain(Box<dyn Segmenter + 'd>),
    Keyed(Box<dyn Keyed + 'd>),
    /// Letters as [Plain](Self::Plain)'s, their syllables taken off a bar too ([`Keyed::pins`]).
    Pinned(Box<dyn Keyed + 'd>),
}

impl<'d> Keys<'d> {
    pub fn keyed(&self) -> Option<&(dyn Keyed + 'd)> {
        match self {
            Keys::Keyed(k) => Some(k.as_ref()),
            Keys::Plain(_) | Keys::Pinned(_) => None,
        }
    }

    /// What a bar of syllables is read by: the grouped keys', or 乱序17's letters'.
    pub fn bar(&self) -> Option<&(dyn Keyed + 'd)> {
        match self {
            Keys::Keyed(k) | Keys::Pinned(k) => Some(k.as_ref()),
            Keys::Plain(_) => None,
        }
    }

    pub fn segment(&self, input: &[u16], typed: &Typed) -> SyllableGraph {
        match self {
            Keys::Plain(s) => s.segment_typed(input, typed),
            Keys::Keyed(k) | Keys::Pinned(k) => k.segment_typed(input, typed),
        }
    }

    fn reads(&self, c: u16) -> bool {
        match self {
            Keys::Plain(s) => s.reads(c),
            Keys::Keyed(k) | Keys::Pinned(k) => k.reads(c),
        }
    }

    fn reads_after(&self, before: &[u16], c: u16) -> bool {
        match self {
            Keys::Plain(s) => s.reads_after(before, c),
            Keys::Keyed(k) | Keys::Pinned(k) => k.reads_after(before, c),
        }
    }

    pub(super) fn types_letters(&self) -> bool {
        match self {
            Keys::Plain(s) => s.types_letters(),
            Keys::Keyed(k) | Keys::Pinned(k) => k.types_letters(),
        }
    }

    pub(crate) fn spells_full_pinyin(&self) -> bool {
        match self {
            Keys::Plain(s) => s.spells_full_pinyin(),
            Keys::Keyed(k) | Keys::Pinned(k) => k.spells_full_pinyin(),
        }
    }

    pub(super) fn typed_as(&self, syllable: i32) -> Option<String> {
        match self {
            Keys::Plain(s) => s.typed_as(syllable),
            Keys::Keyed(k) | Keys::Pinned(k) => k.typed_as(syllable),
        }
    }

    pub(super) fn first_key_letters(&self, keys: &[u16], shown: &[u16]) -> Option<usize> {
        match self {
            Keys::Plain(s) => s.first_key_letters(keys, shown),
            Keys::Keyed(k) | Keys::Pinned(k) => k.first_key_letters(keys, shown),
        }
    }

    /// `phraseWays`.
    pub(super) fn phrase_ways(&self, c: u16) -> Option<Vec<String>> {
        match self {
            Keys::Plain(s) => s.phrase_ways(c),
            Keys::Keyed(k) | Keys::Pinned(k) => k.phrase_ways(c),
        }
    }

    /// `initialsAlone`: 简拼 on.
    pub(super) fn initials_alone(&self) -> bool {
        match self {
            Keys::Plain(s) => s.initials_alone(),
            Keys::Keyed(k) | Keys::Pinned(k) => k.initials_alone(),
        }
    }

    /// `typedOrSelf`: a grouped key's code never reaches the field.
    pub(super) fn typed_or_self(&self, text: &[u16]) -> Text {
        match self {
            Keys::Keyed(k) | Keys::Pinned(k) => k.as_typed(text),
            Keys::Plain(_) => text.to_vec(),
        }
    }
}

/// A part lookup with nothing in it: `PartsLookup { emptyList() }`.
pub struct NoParts;

impl PartsLookup for NoParts {
    fn of(&self, _letters: &str) -> Vec<(String, String)> {
        Vec::new()
    }
}

/// Whether a character (code point) read as [syllable] may have [tone] (`KeyedSegmenter.toneAllows`).
pub type ToneRule<'d> = Box<dyn Fn(u32, i32, i32) -> bool + 'd>;

/// `emoji`: a word's emoji.
pub type EmojiOf<'d> = Box<dyn Fn(&str) -> Vec<String> + 'd>;

/// `block`: keeps a word the user blocked.
pub type BlockWith<'d> = Box<dyn FnMut(&mut UserModel<'d>, &Entry) + 'd>;

// the counts learning goes into, the log, and the changes heard and not yet applied
/// Each change heard, with the state it left when a later record has changed that since.
#[derive(Default)]
struct Heard {
    changes: Vec<(Changes, Option<LearnState>)>,
    copied: usize,
}
type Learned = (HabitCounts, Arc<Mutex<LearnLog>>, Arc<Mutex<Heard>>);

/// What a [PinyinSession] reads and with what settings: `PinyinSession`'s parameters, with the segmenter's
/// `typing` and `toneAllows`, which the Rust traits do not carry.
pub struct PinyinParts<'d> {
    pub data: &'d PinyinData<'d>,
    pub index: &'d WordIndex<'d, 'd>,
    pub segmenter: Keys<'d>,
    /// `Segmenter.typing`: how common words' keys are spelt.
    pub spelling: Spelling,
    pub tone_allows: Option<ToneRule<'d>>,
    pub penalties: Penalties,
    /// [`LayerPrior`]'s values over the data's layers, the user's model naming a pack word's layer; None: none.
    pub prior: Option<Vec<f32>>,
    pub spell: bool,
    pub keys_shown: bool,
    pub page_size: usize,
    pub prediction: bool,
    pub space_picks_prediction: bool,
    pub clock: Rc<Clock>,
    pub phrase_book: PhraseBook,
    pub built_in_phrases: bool,
    pub long_phrases: bool,
    pub common_words: CommonWordBook,
    pub emoji: EmojiOf<'d>,
    /// 符号候选: the symbols a word names.
    pub symbols: EmojiOf<'d>,
    pub chaizi: Box<dyn PartsLookup + 'd>,
    /// Keeps a word the user blocked; none offered without.
    pub block: Option<BlockWith<'d>>,
    /// Words added by hand, in list order.
    pub added_words: Box<dyn Fn() -> Vec<Text> + 'd>,
    pub coarse: CoarseWords,
    pub use_: LearningUse,
    pub learn_to: LearnTo,
    pub reranker: Option<Box<dyn SentencePicker + 'd>>,
    /// 辅助码直接接着打; None: the last keys are pinyin alone.
    pub direct: Option<DirectParts<'d>>,
    /// The look-ahead the engine's decoders share (`extensions`), asked with the user's counts version; None: the
    /// decoder's own.
    pub extensions: Option<SharedExtensions<'d>>,
    /// Each character's readings (`charReadings`), the engine's one; None: the session reads its own at first need.
    pub char_readings: Option<Rc<CharReadings>>,
}

/// `extensions = { assets.decoderExtensions(user) }`: given the user model's counts version.
pub type SharedExtensions<'d> = Box<dyn Fn(i32) -> Rc<RefCell<Extensions>> + 'd>;

// the session's [SharedExtensions] as its decoder asks for them, the counts read as the model is now
struct Asked<'a, 'd> {
    get: &'a SharedExtensions<'d>,
    counts: i32,
}

impl ExtensionsSource for Asked<'_, '_> {
    fn extensions(&self) -> Rc<RefCell<Extensions>> {
        (self.get)(self.counts)
    }
}

impl<'d> PinyinParts<'d> {
    /// The Kotlin constructor's defaults, with no coarse words.
    pub fn new(data: &'d PinyinData<'d>, index: &'d WordIndex<'d, 'd>, segmenter: Keys<'d>) -> Self {
        PinyinParts {
            data,
            index,
            segmenter,
            spelling: Spelling::FullPinyin,
            tone_allows: None,
            penalties: Penalties::default(),
            prior: LayerPrior::app(&data.layers),
            spell: false,
            keys_shown: false,
            page_size: DEFAULT_PAGE_SIZE,
            prediction: true,
            space_picks_prediction: false,
            clock: Clock::shared(),
            phrase_book: PhraseBook::new(CustomPhrases::empty(), CustomPhrases::empty(), Box::new(|_| Ok(()))),
            built_in_phrases: true,
            long_phrases: true,
            common_words: CommonWordBook::none(),
            emoji: Box::new(|_| Vec::new()),
            symbols: Box::new(|_| Vec::new()),
            chaizi: Box::new(NoParts),
            block: None,
            added_words: Box::new(Vec::new),
            coarse: CoarseWords::default(),
            use_: LearningUse::DEFAULT,
            learn_to: LearnTo::default(),
            reranker: None,
            direct: None,
            extensions: None,
            char_readings: None,
        }
    }
}

/// The user's model and how learning reaches it: each learning record's changes applied to its counts, as the
/// Kotlin log's listener applies them (`counts.apply(log.state, it)`), here when the session next reads.
pub struct UserSide<'d> {
    pub model: UserModel<'d>,
    learned: Option<Learned>,
}

impl<'d> UserSide<'d> {
    /// A model nothing is learned into.
    pub fn plain(model: UserModel<'d>) -> Self {
        UserSide { model, learned: None }
    }

    /// A model learning from [log]: its counts attached to the log's state, the log's listener set.
    pub fn learning(mut model: UserModel<'d>, log: Arc<Mutex<LearnLog>>) -> Self {
        let mut counts = HabitCounts::new();
        let changes: Arc<Mutex<Heard>> = Arc::default();
        {
            let mut l = crate::learn::habits::lock(&log);
            counts.attach(&mut model, l.state());
            let to = changes.clone();
            l.listener =
                Some(Box::new(move |c: &Changes| crate::learn::habits::lock(&to).changes.push((c.clone(), None))));
            // Kotlin's listener counts each change against the state as it left it, not as later records do
            let at = changes.clone();
            l.changing = Some(Box::new(move |state: &LearnState| {
                let mut heard = crate::learn::habits::lock(&at);
                if let Some((_, left @ None)) = heard.changes.last_mut() {
                    *left = Some(state.clone());
                    heard.copied += 1;
                }
            }));
        }
        UserSide { model, learned: Some((counts, log, changes)) }
    }

    /// How often the whole state was copied, for a change not applied before the next was written.
    pub fn states_copied(&self) -> usize {
        self.learned.as_ref().map_or(0, |(_, _, heard)| crate::learn::habits::lock(heard).copied)
    }

    /// `HabitCounts.settle`: the counts a new typing day changed, remade.
    pub fn settle(&mut self) {
        self.sync();
        let Some((counts, log, _)) = self.learned.as_mut() else { return };
        let l = crate::learn::habits::lock(log);
        counts.settle(&mut self.model, l.state());
    }

    /// The changes heard since, applied in turn, each against the state it left.
    pub fn sync(&mut self) {
        let Some((counts, log, changes)) = self.learned.as_mut() else { return };
        let pending = std::mem::take(&mut crate::learn::habits::lock(changes).changes);
        if pending.is_empty() {
            return;
        }
        let l = crate::learn::habits::lock(log);
        for (c, left) in &pending {
            counts.apply(&mut self.model, left.as_ref().unwrap_or(l.state()), c);
        }
    }
}

/// Picked text, its words, where it ends in the input, its entries (None if some is no word).
pub(super) struct Piece {
    pub text: Text,
    pub words: Vec<i32>,
    pub end: usize,
    pub entries: Option<Vec<Entry>>,
    pub learned: Option<Pick>,
    /// Its last key and the next, put in this order for it: they go back with it, if still there.
    pub swapped: Option<[u16; 2]>,
}

/// A piece picked gone back to: it and the pieces after it, with the input and keys after it, set aside while the
/// list is its own; the row shows what it showed.
pub(super) struct Held {
    pub pieces: Vec<Piece>,
    pub input: Text,
    pub pressed: super::pressed_keys::PressedKeys,
    pub preedit: Text,
    pub places: super::preedit_places::PreeditPlaces,
    pub marks: Vec<(i32, i32)>,
    // or a syllable listed, with no piece gone back to
    pub mark: Option<Mark>,
}

/// The decoder's scorers over the model and the user's counts (`LearningUse.scorer`, `whole`, `uncounted`).
struct Scorers<'s> {
    main: Box<dyn WordScorer + 's>,
    zero: Option<Box<dyn WordScorer + 's>>,
}

impl<'s> Scorers<'s> {
    fn new<'d: 's>(model: &'s NgramModel<'d>, user: Option<&'s UserModel<'d>>, use_: LearningUse) -> Self {
        match user {
            None => Scorers { main: Box::new(ModelScorer(model)), zero: None },
            Some(u) => Scorers {
                main: Box::new(UserScorer::new(model, u, use_.weight())),
                zero: Some(Box::new(UserScorer::new(model, u, 0.0))),
            },
        }
    }
}

/// [f] with the session's decoder over its parts as they are: the decoder's state outlives the call, its parts not.
pub(super) fn with_decoder<'d, T>(
    p: &PinyinParts<'d>,
    user: Option<&UserModel<'d>>,
    state: &mut Option<DecoderState>,
    f: impl FnOnce(&mut Decoder) -> T,
) -> T {
    with_decoder_fitting(p, user, state, None, f)
}

/// [with_decoder] with which characters a word over the last key may end in.
pub(super) fn with_decoder_fitting<'d, T>(
    p: &PinyinParts<'d>,
    user: Option<&UserModel<'d>>,
    state: &mut Option<DecoderState>,
    fits: Option<&dyn Fn(u32) -> bool>,
    f: impl FnOnce(&mut Decoder) -> T,
) -> T {
    let scorers = Scorers::new(&p.data.model, user, p.use_);
    let prior = p.prior.as_ref().map(|v| {
        let extra = user.map(|u| u as &dyn PackLayers);
        LayerPrior::over(&p.data.layers, Some(std::borrow::Cow::Borrowed(v)), extra)
            .expect("a prior over the data's layers")
    });
    let main_p = prior.as_ref().map(|r| r.scorer(scorers.main.as_ref()));
    let zero_p = prior.as_ref().zip(scorers.zero.as_deref()).map(|(r, z)| r.scorer(z));
    let main: &dyn WordScorer = main_p.as_ref().map_or(scorers.main.as_ref(), |s| s);
    let zero: Option<&dyn WordScorer> = zero_p.as_ref().map(|s| s as &dyn WordScorer).or(scorers.zero.as_deref());
    let as_typed = |t: &[u16]| p.segmenter.typed_or_self(t);
    let mut parts = DecoderParts::new(&p.data.dictionary, &p.data.vocabulary, main);
    parts.penalties = p.penalties;
    parts.user = user.map(|u| u as &dyn crate::lattice::UserWords);
    parts.whole_first = p.segmenter.types_letters();
    parts.coarse = Some(&p.coarse);
    parts.as_typed = Some(&as_typed);
    parts.whole = p.use_.whole(user.is_some()).and(zero);
    parts.uncounted = p.use_.uncounted(user.is_some()).and(zero);
    parts.tone_allows = p.tone_allows.as_deref();
    parts.last_fits = fits;
    let asked = p.extensions.as_ref().map(|get| Asked { get, counts: user.map_or(0, |u| u.counts_version) });
    parts.extensions = asked.as_ref().map(|a| a as &dyn ExtensionsSource);
    let mut decoder = match state.take() {
        Some(s) => Decoder::with_state(parts, s),
        None => Decoder::new(parts),
    };
    let out = f(&mut decoder);
    *state = Some(decoder.into_state());
    out
}

/// The predictor over [p] and [user] (`Predictor(data.model, data.vocabulary, data.dictionary, user, coarse)`).
pub(super) fn predictor<'a, 'd>(
    p: &'a PinyinParts<'d>,
    user: Option<&'a UserModel<'d>>,
    char_readings: &'a CharReadings,
    after: Text,
) -> Predictor<'a, 'd> {
    Predictor {
        model: &p.data.model,
        vocabulary: &p.data.vocabulary,
        dictionary: Some(&p.data.dictionary),
        user,
        user_weight: crate::lattice::PREDICTOR_USER_WEIGHT,
        coarse: Some(&p.coarse),
        char_readings,
        after,
    }
}

/// `PinyinSession`: pinyin typed and picked piece by piece. The candidates are the readings of all the input left,
/// then the words it may start with; picking one that reads only the start keeps it and reads the rest after it,
/// until all is read and committed; then predictions follow until a key is typed.
pub struct PinyinSession<'d> {
    pub(super) p: PinyinParts<'d>,
    pub user: Option<UserSide<'d>>,
    pub(super) words: ModelWords<'d>,
    char_readings: OnceCell<Rc<CharReadings>>,
    predictor_after: Text,
    pub(super) decoder: Option<DecoderState>,
    pub(super) input: Text,
    pub(super) cursor: usize,
    pub(super) cursor_moved: bool,
    pub(super) pieces: Vec<Piece>,
    pub(super) held: Option<Held>,
    // syllables held as shown since one in the middle was changed, and what a Backspace puts back
    pub(super) fixes: Vec<Fixed>,
    pub(super) fix_log: Vec<Before>,
    pub(super) stood: Vec<Stood>,
    context: Vec<i32>,
    last_entry: Option<Entry>,
    recent: Text,
    context_learnable: bool,
    // [recent] ends in what the app typed itself: a context told is read anew, though the text is the same
    ranked_only: bool,
    pub(super) last_read: Read,
    pub(super) recorder: CommitRecorder,
    pub(super) nine_keys: Option<NineKeys>,
    pub(super) pins_read: Vec<Pin>,
    pub(super) habit_order: RefCell<HabitOrder>,
    predictions: Predictions,
    pub(super) pager: Pager,
    pub(super) predicting: bool,
    learning: bool,
    space: SpacePicks,
    pub(super) longs: RefCell<LinkedMap<ById, Shown>>,
    pub(super) shows: RefCell<Shows>,
    pub(super) owned: Owned,
    pub(super) direct: Option<Box<Direct>>,
}

impl<'d> PinyinSession<'d> {
    pub fn new(p: PinyinParts<'d>, user: Option<UserSide<'d>>) -> Self {
        let data = p.data;
        let letters = p.segmenter.keyed().map(|k| k.letters().clone());
        let mut recorder = CommitRecorder::new(&p.learn_to, letters.as_ref());
        if let Keys::Pinned(k) = &p.segmenter {
            recorder = recorder.taking_on(k.letters());
        }
        let words = TextWords::new(&data.model, p.index, ModelScores(&data.model));
        let page_size = p.page_size as i32;
        let space = SpacePicks::new(p.space_picks_prediction);
        PinyinSession {
            words,
            user,
            char_readings: p.char_readings.clone().map_or_else(OnceCell::new, OnceCell::from),
            predictor_after: Text::new(),
            decoder: None,
            input: Text::new(),
            cursor: 0,
            cursor_moved: false,
            pieces: Vec::new(),
            held: None,
            fixes: Vec::new(),
            fix_log: Vec::new(),
            stood: Vec::new(),
            context: Vec::new(),
            last_entry: None,
            recent: Text::new(),
            context_learnable: true,
            ranked_only: false,
            last_read: Read::default(),
            recorder,
            nine_keys: p.segmenter.bar().map(|k| NineKeys::new(k.letters())),
            pins_read: Vec::new(),
            habit_order: RefCell::new(HabitOrder::default()),
            predictions: Predictions::default(),
            pager: Pager::new(page_size),
            predicting: false,
            learning: true,
            space,
            longs: RefCell::new(LinkedMap::new()),
            shows: RefCell::new(Shows::default()),
            owned: Owned::default(),
            direct: p.direct.is_some().then(Box::default),
            p,
        }
    }

    pub(super) fn model(&self) -> Option<&UserModel<'d>> {
        self.user.as_ref().map(|u| &u.model)
    }

    /// The learning record's changes since, applied to the user's model: Kotlin's listener applies them as each
    /// record is written, so every read starts with them.
    fn sync(&mut self) {
        if let Some(u) = self.user.as_mut() {
            u.sync();
        }
    }

    pub(super) fn keyed(&self) -> Option<&(dyn Keyed + 'd)> {
        self.p.segmenter.keyed()
    }

    fn letters(&self) -> Option<&NineKeyLetters> {
        self.keyed().map(|k| k.letters())
    }

    pub(super) fn read_from(&self) -> usize {
        self.pieces.last().map_or(0, |p| p.end)
    }

    pub(super) fn picked_text(&self) -> Text {
        self.pieces.iter().flat_map(|p| p.text.iter().copied()).collect()
    }

    fn piece_words(&self) -> Vec<i32> {
        self.pieces.iter().flat_map(|p| p.words.iter().copied()).collect()
    }

    pub(super) fn prev_pair(&self) -> (i32, i32) {
        let mut all = self.context.clone();
        all.extend(self.piece_words());
        previous(&all)
    }

    fn at(&self, index: i32) -> Option<Cand> {
        usize::try_from(index).ok().and_then(|i| self.last_read.candidates.get(i)).cloned()
    }

    fn char_readings(&self) -> &CharReadings {
        self.char_readings.get_or_init(|| Rc::new(char_readings_of(&self.p.data.dictionary, &self.p.data.vocabulary)))
    }

    fn predictor(&self) -> Predictor<'_, 'd> {
        predictor(&self.p, self.model(), self.char_readings(), self.predictor_after.clone())
    }

    /// [f] with the recorder and what it asks of the session.
    fn recording<T>(&mut self, f: impl FnOnce(&mut CommitRecorder, &Env) -> T) -> T {
        let out = {
            let p = &self.p;
            let user = self.user.as_ref().map(|u| &u.model);
            let ho = &self.habit_order;
            let words = &self.words;
            let is_added = |t: &[u16]| ho.borrow_mut().is_added(p.index, user, &*p.added_words, t);
            let is_word = |t: &[u16]| is_added(t) || p.index.find(t) != NO_WORD;
            let split = |t: &[u16]| words.boundaries(t);
            let segment = |t: &[u16]| p.segmenter.segment(t, &Typed::default());
            let env = Env { user, is_word: &is_word, is_added: &is_added, split: &split, segment: Some(&segment) };
            f(&mut self.recorder, &env)
        };
        self.sync();
        out
    }

    /// `isAdded`.
    pub(super) fn is_added(&self, text: &[u16]) -> bool {
        self.habit_order.borrow_mut().is_added(self.p.index, self.model(), &*self.p.added_words, text)
    }

    /// `follow`: takes [text], committed by a session over this one (a stroke lookup), as what the input to come
    /// follows.
    pub fn follow(&mut self, text: &[u16]) -> Snapshot {
        let learning = self.learning;
        self.recording(|r, _| r.followed(text, learning));
        let mut before = self.recent.clone();
        before.extend_from_slice(text);
        let mut learn_text = self.recorder.text.clone();
        learn_text.extend_from_slice(text);
        self.take_text(&before, false, &learn_text)
    }

    /// `typeAll`: [keys] typed as keys one after another, read once; on the nine keys and for non-letters still one
    /// at a time, as each may change what the next means.
    pub fn type_all(&mut self, keys: &[u16]) -> Snapshot {
        self.sync();
        if keys.is_empty()
            || self.nine_keys.is_some()
            || !keys.iter().all(|&c| (b'a' as u16..=b'z' as u16).contains(&c))
        {
            let mut before = self.snapshot(Text::new(), true);
            for &c in keys {
                let s = self.apply(&Action::key(c));
                let mut commit = before.commit;
                commit.extend_from_slice(&s.commit);
                before = Snapshot { commit, ..s };
            }
            return before;
        }
        self.insert(keys, false, f32::NAN, None);
        self.read();
        self.snapshot(Text::new(), true)
    }

    /// `heldBack`: [word], committed by a glide though held back here: learned as picked over [first].
    pub fn held_back(&mut self, word: &[u16], reading: &[u16], first: impl FnOnce() -> Text) {
        if self.learning && self.recorder.learns() && !reading.is_empty() {
            let first = first();
            let w = Word::new(word.to_vec(), reading.to_vec());
            self.recording(|r, env| r.held_back(env, w, &first));
        }
    }

    /// For tests: the keys pressed for what is typed, in order.
    pub fn keys_pressed(&self) -> Text {
        let all = |k: &super::PressedKeys| k.keys(0, k.length(), &Meant::new());
        let mut keys = all(&self.recorder.pressed);
        self.held.iter().for_each(|h| keys.extend(all(&h.pressed)));
        keys
    }

    /// For tests: whether there is a place of a key for each of what is typed.
    pub fn keys_match_input(&self) -> bool {
        self.recorder.pressed.length() == self.input.len()
            && self.held.as_ref().is_none_or(|h| h.pressed.length() == h.input.len())
    }

    /// For tests: the syllables taken off the bar and standing, in their order, each and whether no letter goes on from
    /// its own.
    pub fn syllables_taken(&self) -> Vec<(String, bool)> {
        self.nine_keys.as_ref().map_or_else(Vec::new, |n| n.standing(&self.input, &self.recorder.pressed))
    }

    /// For tests: the pieces picked, not what leads a syllable listed.
    pub fn pieces_picked(&self) -> usize {
        self.pieces.len() - usize::from(self.mark().is_some_and(|m| m.leads()))
    }

    /// For tests: words the code row has walked the graph for.
    pub fn readings_walked(&self) -> usize {
        self.shows.borrow().walked
    }

    /// For tests: off, every reading is walked anew.
    pub fn set_keeps_readings(&mut self, on: bool) {
        self.shows.borrow_mut().keeps = on;
    }

    /// For tests: the next words are looked up as though none had been.
    pub fn forget_words(&mut self) {
        self.decoder = None;
    }

    // the prediction a space takes: the first with a letter in it
    fn space_takes(&self) -> Option<i32> {
        if !(self.space.open() && self.predicting && self.input.is_empty()) {
            return None;
        }
        let word = |c: &Cand| u16s(&c.text).iter().any(|&u| is_letter(u as u32));
        self.last_read.candidates.iter().position(word).map(|i| i as i32)
    }

    // the predictions shown, read only for 空格上屏联想词
    fn round(&self) -> Option<Vec<String>> {
        (self.space.on() && self.predicting).then(|| self.texts())
    }

    fn texts(&self) -> Vec<String> {
        self.last_read.candidates.iter().map(|c| c.text.clone()).collect()
    }

    fn applied(&mut self, action: &Action) -> Snapshot {
        // a Backspace's whole deletions taken back now that no context says otherwise; a Reset too
        if !matches!(action, Action::Context(_)) {
            self.recording(|r, _| r.settle());
        }
        if self.held.is_some() && !self.let_go(action) {
            return self.snapshot(Text::new(), true);
        }
        let moves = matches!(action, Action::Cursor(_) | Action::Step(_) | Action::Tap(_));
        if moves && self.direct.is_some() {
            return self.moved_in_row(action);
        }
        // the keyboard counts presses unaware of a tap on the preedit: the next press is a press of its own
        let after_move = self.cursor_moved;
        self.cursor_moved = moves;
        if after_move && let Action::Letter { letter, again, glided } = action {
            let cursor = self.cursor;
            return self.letter(*letter, *again, cursor, *glided);
        }
        self.act(action)
    }

    // the cursor within the row reads every key as pinyin, at its end again as either
    fn moved_in_row(&mut self, action: &Action) -> Snapshot {
        self.cursor_moved = true;
        let to = match action {
            Action::Cursor(at) | Action::Tap(at) => self.plain_place(*at),
            _ => {
                self.plain_place(0);
                None
            }
        };
        let s = match to {
            Some(to) => {
                self.put_back_read();
                self.moved(to)
            }
            None => self.act(action),
        };
        if self.predicting || self.held.is_some() || self.input.is_empty() || self.cursor < self.input.len() {
            return s;
        }
        self.read();
        self.snapshot(Text::new(), s.handled)
    }

    pub(super) fn act(&mut self, action: &Action) -> Snapshot {
        match action {
            Action::Ink { .. }
            | Action::Glide { .. }
            | Action::Stroke(_)
            | Action::NineKey { .. }
            | Action::LookUp
            | Action::Shown(_) => self.snapshot(Text::new(), true),
            Action::Key { char, glided, at, touch, .. } => self.type_key(*char, *glided, *at, touch.clone()),
            Action::Letter { letter, again, glided } => {
                let from = self.read_from();
                self.letter(*letter, *again, from, *glided)
            }
            Action::Backspace => self.backspace(),
            Action::Select(i) => self.select(*i),
            Action::Pick(i) => self.pick(*i),
            Action::Syllable { index, of } => self.take_syllable(*index, *of),
            Action::Forget(i) => self.forget(*i),
            Action::Pin(i) => self.pin(*i),
            Action::Unpin(i) => self.unpin(*i),
            Action::Block(i) => self.block(*i),
            Action::Demote { index, on } => self.demote(*index, *on),
            Action::NextPage => self.turn(self.pager.page() + 1),
            Action::PreviousPage => self.turn(self.pager.page() - 1),
            Action::CommitRaw => self.commit_raw(false),
            // 联想's ×: the offer alone goes; the context and record stay for what is typed next
            Action::DropPredictions => {
                self.predictions.unoffer();
                self.read();
                self.snapshot(Text::new(), true)
            }
            Action::Reset => {
                // what is in the field is no longer known till a context says
                self.recorder.unverify();
                self.drop_context();
                self.clear();
                self.snapshot(Text::new(), true)
            }
            Action::Context(c) => {
                let learning = self.learning;
                self.recording(|r, _| r.told(c, learning));
                self.take_context(&c.before, c.cleared, c.read_to)
            }
            Action::Cursor(at) => {
                let at = (*at).max(0) as usize;
                if let Some(k) = self.last_read.places.piece_at(at).filter(|_| self.goes_back()) {
                    return self.hold(k);
                }
                let to = self.last_read.places.input_at(at, self.read_from());
                self.put_back_read();
                self.moved(to)
            }
            Action::Step(by) => self.step(*by),
            Action::Tap(at) => self.tap(*at),
        }
    }

    // a step left past the pinyin goes back to the last piece picked, then the one before; right, forth again
    fn step(&mut self, by: i32) -> Snapshot {
        let held = self.held.as_ref().map(|h| h.pieces.len());
        let k = self.pieces.len();
        match held {
            // End, and Home as with no piece gone back to: the ends of the pinyin
            Some(_) if by == i32::MAX || by == i32::MIN => {
                self.put_back_read();
                self.moved(if by > 0 { self.input.len() } else { self.read_from() })
            }
            Some(_) if by < 0 => {
                if k > 0 {
                    return self.hold(k - 1);
                }
                self.snapshot(Text::new(), true)
            }
            Some(n) if by > 0 && n > 1 => self.hold(k + 1),
            Some(_) if by > 0 => {
                self.put_back_read();
                self.moved(self.read_from())
            }
            // Home goes to the pinyin's start, not past it
            None if by < 0 && by > i32::MIN && k > 0 && self.cursor == self.read_from() && self.goes_back() => {
                self.hold(k - 1)
            }
            _ => {
                let to = self.stepped(by);
                self.moved(to)
            }
        }
    }

    fn goes_back(&self) -> bool {
        !self.predicting
            && !self.input.is_empty()
            && self.pieces.len() + self.held.as_ref().map_or(0, |h| h.pieces.len()) > 0
    }

    /// Goes back to piece [k]: its own readings listed, the one picked first; the row stays as it is.
    fn hold(&mut self, k: usize) -> Snapshot {
        let (preedit, places, marks) = match self.held.take() {
            Some(h) => {
                let shown = (h.preedit.clone(), h.places.clone(), h.marks.clone());
                self.put_back(h);
                shown
            }
            None => (self.last_read.preedit.clone(), self.last_read.places.clone(), self.last_read.marks.clone()),
        };
        let end = self.pieces[k].end;
        let pieces = self.pieces.split_off(k);
        let input = self.input.split_off(end);
        let pressed = self.recorder.pressed.split_off(end);
        self.cursor = end;
        self.held = Some(Held { pieces, input, pressed, preedit, places, marks, mark: None });
        self.read();
        self.snapshot(Text::new(), true)
    }

    pub(super) fn put_back(&mut self, h: Held) {
        self.input.extend(h.input);
        self.recorder.pressed.append(h.pressed);
        self.pieces.extend(h.pieces);
    }

    fn put_back_read(&mut self) {
        if self.unmark().is_some() {
            return;
        }
        if let Some(h) = self.held.take() {
            self.put_back(h);
            self.cursor = self.input.len();
            self.read();
        }
    }

    // what [action] does to a piece gone back to: the list's own acts keep it, a syllable taken reads it anew; a key
    // typed goes in after it, the pieces after it dropped (as nothing is typed before a piece), and is read with it;
    // the rest put all back. False where it is a key that types nothing there, which leaves all as it is
    fn let_go(&mut self, action: &Action) -> bool {
        if self.mark().is_some() {
            let of_the_list = matches!(
                action,
                Action::Select(_)
                    | Action::Pick(_)
                    | Action::Syllable { .. }
                    | Action::NextPage
                    | Action::PreviousPage
                    | Action::Forget(_)
                    | Action::Pin(_)
                    | Action::Unpin(_)
                    | Action::Block(_)
                    | Action::Demote { .. }
                    | Action::Tap(_)
            );
            if !of_the_list {
                self.unmark();
            }
            return true;
        }
        let end = self.input.len();
        let types = match action {
            Action::Key { char, .. } if !self.ends_input(*char) => {
                // right after a piece a separator separates nothing
                self.key_put_in(*char, end, end).is_some_and(|k| k != SEPARATOR)
            }
            Action::Letter { letter, .. } => {
                self.nine_keys.is_some() && self.keyed().is_some() && (b'a' as u16..=b'z' as u16).contains(letter)
            }
            Action::Key { .. } | Action::CommitRaw | Action::DropPredictions | Action::Tap(_) => {
                self.put_back_read();
                return true;
            }
            Action::Reset | Action::Context(_) => {
                self.held = None;
                return true;
            }
            _ => return true,
        };
        if types {
            let h = self.held.take().expect("a piece gone back to");
            self.input.extend(h.input);
            self.recorder.pressed.append(h.pressed);
            let mut pieces = h.pieces.into_iter();
            self.pieces.extend(pieces.next());
            pieces.for_each(|p| self.swap_back(&p));
            self.cursor = end;
        }
        types
    }

    // past the places the preedit cannot show (a taken syllable's keys shown as fewer letters), or a step looks lost
    fn stepped(&self, by: i32) -> usize {
        let mut at = Action::step_to(by, self.cursor, self.input.len());
        let read_from = self.read_from();
        while at > read_from && at < self.input.len() && !self.last_read.places.shows(at) {
            at = if by < 0 { at - 1 } else { at + 1 };
        }
        at
    }

    fn take_context(&mut self, before: &[u16], cleared: bool, read_to: usize) -> Snapshot {
        // the text still ends with what was committed here: the words the user picked say more than the model's reading
        let r = &self.recent;
        let same = !self.ranked_only
            && !self.context.is_empty()
            && !r.is_empty()
            && (before.ends_with(r) || before.len() >= OVERLAP && r.ends_with(before));
        // a cleared field (a chat's message sent) leaves no word before what comes next
        if !cleared && read_to == 0 && self.learning && same {
            self.clear();
            return self.snapshot(Text::new(), true);
        }
        self.take_text(before, cleared, &before[read_to..])
    }

    /// `takeText`: [before], the app's text, as what the input to come follows.
    fn take_text(&mut self, before: &[u16], cleared: bool, learn_text: &[u16]) -> Snapshot {
        self.drop_context();
        self.context_learnable = !cleared;
        let learning = self.learning;
        self.recording(|r, _| r.follow_text(learn_text, cleared, learning));
        self.clear();
        // kept no longer than the input and not at all without learning
        if self.learning {
            self.context = self.words.last_two(&spaces_as_commas(before));
            self.recent = read_tail(before);
        }
        self.prewarm();
        self.snapshot(Text::new(), true)
    }

    fn prewarm(&mut self) {
        let before = self.text_before();
        if let Some(r) = self.p.reranker.as_mut() {
            r.prewarm(&before);
        }
    }

    fn type_key(&mut self, typed: u16, glided: bool, at: f32, touch: Option<Touch>) -> Snapshot {
        // a space that takes a prediction was picked before this ([Self::apply]): in their first moments it is a space
        if self.ends_input(typed) || typed == b' ' as u16 && self.space_takes().is_some() {
            return self.leave();
        }
        let from = self.read_from();
        let Some(key) = self.key_put_in(typed, from, self.cursor) else {
            return self.snapshot(Text::new(), true);
        };
        // before one drawn as a space, a 分词 is that one
        if key == SEPARATOR && self.nine_keys.as_ref().is_some_and(|n| n.unseen_at(self.cursor)) {
            self.cursor += 1;
        }
        // the unseen separator after a syllable taken, pressed for: the user's from now on, so it shows
        let before = self.cursor.checked_sub(1).filter(|&b| b >= from);
        if key == SEPARATOR
            && let Some(b) = before
            && self.nine_keys.as_mut().is_some_and(|n| n.keep_added(&self.input, b))
        {
            self.fix_log.clear();
            self.read();
            return self.snapshot(Text::new(), true);
        }
        // with nothing before it, or beside another, a 分词 separates nothing: unseen, it would cost a backspace
        let input = &self.input;
        if key == SEPARATOR
            && (before.is_none()
                || before.and_then(|b| input.get(b)) == Some(&SEPARATOR)
                || input.get(self.cursor) == Some(&SEPARATOR))
        {
            return self.snapshot(Text::new(), true);
        }
        if ZhuyinKeys::tone_of(key) == 0 {
            self.past_taken();
        }
        self.insert(&[key], glided, at, touch);
        self.read();
        self.snapshot(Text::new(), true)
    }

    // the cursor right after a taken syllable's letters goes past a separator of its own: with a key there instead they
    // would be open to those of the next taken
    fn past_taken(&mut self) {
        let n = self.nine_keys.as_ref();
        match n.and_then(|n| n.ends_at(&self.input, self.cursor, &self.recorder.pressed)) {
            Some(true) => self.cursor += 1,
            Some(false) => {
                self.insert(&[SEPARATOR], false, f32::NAN, None);
                self.own_deleted(self.cursor - 1);
            }
            None => {}
        }
    }

    // [NineKeys::own_deleted]
    fn own_deleted(&mut self, at: usize) -> bool {
        self.nine_keys.as_mut().is_some_and(|n| n.own_deleted(&self.input, at, &self.recorder.pressed))
    }

    // what [typed] puts in at [cursor], the input read from [from]; None for nothing. On the nine keys 1 is 分词; on
    // 大千 a space after a syllable with no tone is its first tone
    fn key_put_in(&self, typed: u16, from: usize, cursor: usize) -> Option<u16> {
        let c = semicolon_read(typed, self.keyed(), &self.input, from, cursor)?;
        Some(if c == NINE_KEYS_SEPARATOR && self.nine_keys.as_ref().is_some_and(|n| n.one_separates) {
            SEPARATOR
        } else if c == b' ' as u16 {
            self.keyed().and_then(|k| k.space_tone()).unwrap_or(c)
        } else {
            c
        })
    }

    // the keys a key typed now goes in after: none after a piece, one gone back to too
    fn keys_before(&self) -> &[u16] {
        match self.mark() {
            Some(m) => {
                let from =
                    if m.leads() { self.pieces.iter().rev().nth(1).map_or(0, |p| p.end) } else { self.read_from() };
                &self.input[from..m.cursor()]
            }
            None if self.held.is_some() => &[],
            None => &self.input[self.read_from()..self.cursor],
        }
    }

    fn insert(&mut self, keys: &[u16], glided: bool, at: f32, touch: Option<Touch>) {
        // 拆字's marker is filed as the keyboard's U: no record holds it, and U盘 keeps its U; only keyed sessions read it
        let letters = self.keyed().map(|k| k.letters().clone());
        let pressed: Text = match &letters {
            Some(l) => keys.iter().map(|&c| if c == CHAIZI { l.key(b'u' as u16) } else { c }).collect(),
            None => keys.to_vec(),
        };
        self.recorder.pressed.insert(
            self.cursor,
            &pressed,
            glided,
            at,
            Some(&self.input),
            letters.as_ref(),
            touch.as_ref(),
        );
        self.fix_log.clear();
        self.edited(self.cursor, 0, keys.len(), keys.iter().all(|&k| is_separator(k)));
        self.input.splice(self.cursor..self.cursor, keys.iter().copied());
        self.cursor += keys.len();
    }

    pub(super) fn moved(&mut self, to: usize) -> Snapshot {
        if self.input.is_empty() || self.predicting {
            return self.snapshot(Text::new(), false);
        }
        self.cursor = to.clamp(self.read_from(), self.input.len());
        self.snapshot(Text::new(), true)
    }

    fn letter(&mut self, c: u16, again: bool, run_from: usize, glided: bool) -> Snapshot {
        self.past_taken();
        let length = self.input.len();
        let at = match (self.nine_keys.as_mut(), self.p.segmenter.keyed()) {
            (Some(n), Some(k)) => {
                n.letter(&mut self.input, c, again, run_from, self.cursor, glided, &mut self.recorder.pressed, k)
            }
            _ => None,
        };
        if let Some(at) = at {
            self.fix_log.clear();
            self.edited(at - 1, usize::from(self.input.len() == length), 1, false);
        }
        self.cursor_after(at)
    }

    fn backspace(&mut self) -> Snapshot {
        if self.input.is_empty() {
            // what was committed here is context only as far as it is left
            let learn_text = without_last(&self.recorder.text);
            self.recording(|r, _| r.backspace());
            if self.recent.is_empty() {
                self.drop_context();
                self.clear();
                self.recorder.text = learn_text;
            } else {
                let before = without_last(&self.recent);
                let (cleared, ranked_only) = (self.recorder.cleared, self.ranked_only);
                self.take_text(&before, cleared, &learn_text);
                self.ranked_only = ranked_only;
            }
            return self.snapshot(Text::new(), false);
        }
        // right after a piece picked: the pick taken back, its keys and those after it as they were, none deleted
        if let Some(h) = self.held.take() {
            self.cursor = self.input.len();
            self.input.extend(h.input);
            self.recorder.pressed.append(h.pressed);
            h.pieces.iter().for_each(|p| self.swap_back(p));
            self.read();
            return self.snapshot(Text::new(), true);
        }
        if self.cursor == self.read_from() && self.pop_piece() {
            self.read();
            return self.snapshot(Text::new(), true);
        }
        let shown = self.shows_now();
        if self.take_back_fix() {
            self.read();
            return self.taken_back(shown);
        }
        let (from, cursor) = (self.read_from(), self.cursor);
        // a piece picked over the reading that would be given back goes first, alone
        let last = self.nine_keys.as_mut().and_then(|n| n.last_start(&self.input, cursor, &self.recorder.pressed));
        if last.is_some_and(|at| self.pieces.last().is_some_and(|p| p.end > at)) {
            self.pop_piece();
            self.read();
            return self.snapshot(Text::new(), true);
        }
        let given = self
            .nine_keys
            .as_mut()
            .and_then(|n| n.give_back(&mut self.input, from, cursor, &mut self.recorder.pressed));
        if let Some(Given { at, had, keys, swapped }) = given {
            self.fix_log.clear();
            self.fixes_edited(at, had, keys, false);
            self.stood_replaced(at, had, keys, false);
            // past it, the cursor stays by what it was after
            self.cursor = cursor.max(at + had) - had + keys;
            // one held after it keeps its keys
            if swapped && !self.fixes.iter().any(|f| f.at == at + keys) {
                self.swap_keys(at + keys - 1);
            }
        } else {
            if self.cursor == 0 {
                return self.snapshot(Text::new(), true);
            }
            let last = self.cursor - 1;
            if self.input[last] == SEPARATOR && self.own_deleted(last) {
                self.fix_log.clear();
                self.read();
                return self.taken_back(shown);
            }
            let letters = self.letters().cloned();
            self.recorder.pressed.delete(self.cursor - 1, &self.input, letters.as_ref());
            self.cursor -= 1;
            self.input.remove(self.cursor);
            self.edited(self.cursor, 1, 0, false);
            // two 分词 left side by side show as one: the one unseen goes too
            let c = self.cursor;
            if c > 0 && self.input[c - 1] == SEPARATOR && self.input.get(c) == Some(&SEPARATOR) {
                self.recorder.pressed.delete(c - 1, &self.input, letters.as_ref());
                self.cursor -= 1;
                self.edited(self.cursor, 1, 0, false);
                self.input.remove(self.cursor);
            }
            // a tone deleted between two syllables taken
            if self.input.get(self.cursor).is_some_and(|&n| n != SEPARATOR) {
                self.past_taken();
            }
            while self.pieces.last().is_some_and(|p| p.end > self.cursor || p.end >= self.input.len()) {
                self.pop_piece();
            }
        }
        self.read();
        self.taken_back(shown)
    }

    // what a user sees of what is typed, and the keys pressed for it
    fn shows_now(&self) -> (Text, Vec<String>, Vec<Text>, Text) {
        let bar = self.nine_keys.as_ref().map_or_else(Vec::new, |n| n.offered.clone());
        (self.last_read.preedit.clone(), self.texts(), bar, self.keys_pressed())
    }

    // what no key was pressed for (a reading that stood, taken; its separator) goes with the next, where it showed
    // nothing: [was]
    fn taken_back(&mut self, was: (Text, Vec<String>, Vec<Text>, Text)) -> Snapshot {
        if self.shows_now() == was { self.backspace() } else { self.snapshot(Text::new(), true) }
    }

    fn take_syllable(&mut self, index: i32, of: i32) -> Snapshot {
        if self.predicting || self.nine_keys.is_none() {
            return self.cursor_after(None);
        }
        if self.mark().is_some() {
            return self.take_marked(index, of);
        }
        self.note_stood(self.stands());
        // a piece gone back to is read anew with all after it; not read here: a stale syllable takes nothing
        if self.nine_keys.as_ref().is_some_and(|n| of == Action::ANY || of == n.id)
            && let Some(h) = self.held.take()
        {
            self.cursor = self.input.len();
            self.input.extend(h.input);
            self.recorder.pressed.append(h.pressed);
        }
        let at = self.take_held(index, |s| {
            let k = s.p.segmenter.bar().expect("a bar");
            let n = s.nine_keys.as_mut().expect("nine keys");
            n.take(&mut s.input, index, of, s.cursor, &mut s.recorder.pressed, k)
        });
        self.cursor_after(at)
    }

    fn cursor_after(&mut self, at: Option<usize>) -> Snapshot {
        if let Some(at) = at {
            self.cursor = at;
            self.read();
        }
        self.snapshot(Text::new(), true)
    }

    fn hint(&self, c: &Cand) -> String {
        if self.predicting {
            return String::new();
        }
        if let Some(h) = self.last_read.aside.get(&c.text) {
            return h.clone();
        }
        if let Some(code) = self.last_read.direct.as_ref().and_then(|d| d.code(c)) {
            return lossy(code);
        }
        // 双拼's keys are no reading to compare
        if self.p.spell {
            return String::new();
        }
        let from = self.read_from();
        let typed: Text =
            self.input[from..self.input.len().min(from + c.end)].iter().copied().filter(|&u| u != SEPARATOR).collect();
        misreading(self.p.data, &c.text, &lossy(&typed))
    }

    pub(super) fn pick(&mut self, index: i32) -> Snapshot {
        let Some(c) = self.at(index) else {
            let handled = !self.last_read.candidates.is_empty();
            return self.snapshot(Text::new(), handled);
        };
        if self.predicting {
            self.last_entry = self.learn_prediction(&c);
            // the rest of a whole phrase is no word: what follows goes on from its last words
            let words = match self.predictions.phrase_of(&c) {
                Some(f) => self.words.last_two(&f.whole.clone()),
                None => c.words.clone(),
            };
            return self.commit(&u16s(&c.text), &words);
        }
        let c = self.filled_now(c);
        if self.mark().is_some() {
            return self.pick_marked(&c);
        }
        if let Some(picked) = self.pick_direct(&c) {
            return picked;
        }
        let (over, swapped) = self.as_shown(&c);
        // the word goes on into the next syllable: its keys put in order to part them
        if let Some(at) = swapped {
            self.swap_keys(at);
            // the aux reading may have the same text, over the keys after it too
            self.read_plain();
            if let Some(picked) = self.pick_text(&c.text, over.end) {
                if let Some(p) = self.pieces.last_mut().filter(|p| p.end == at + 1) {
                    p.swapped = Some([self.input[at], self.input[at + 1]]);
                }
                return picked;
            }
            self.swap_keys(at);
            self.read();
            return self.snapshot(Text::new(), true);
        }
        if let Some(h) = self.held.take() {
            return self.picked_again(&c, &over, h);
        }
        let entries = if self.user.is_none() { None } else { self.entries(&c, None) };
        let learned = self.pick_of(&c, &over);
        let end = self.read_from() + over.end;
        self.pieces.push(Piece { text: u16s(&c.text), words: c.words.clone(), end, entries, learned, swapped: None });
        if self.pieces.last().is_some_and(|p| p.end < self.input.len()) {
            self.read();
            return self.snapshot(Text::new(), true);
        }
        let text = self.picked_text();
        self.record(None);
        // for 联想 after a word the model lacks
        self.last_entry = if self.learning {
            self.pieces.last().and_then(|p| p.entries.as_ref()).and_then(|e| e.last().cloned())
        } else {
            None
        };
        let words = self.piece_words();
        self.commit(&text, &words)
    }

    /// The variables text [c] was filled in from: a custom phrase, or a built-in one beside a word.
    fn template_of(&self, c: &Cand) -> Option<String> {
        if self.predicting || !c.words.contains(&NO_WORD) || self.last_read.common.contains_key(&c.text) {
            return None;
        }
        match self.last_read.placed.get(&c.text) {
            Some(p) => p.template().map(str::to_string),
            None => self.p.clock.template(&c.text),
        }
    }

    // [c] saying what it says now, still the phrase to what asks of its text
    fn filled_now(&mut self, c: Cand) -> Cand {
        let Some(text) = self.template_of(&c).and_then(|t| self.p.clock.typed(&t)).filter(|t| *t != c.text) else {
            return c;
        };
        if let Some(p) = self.last_read.placed.get(&c.text).cloned() {
            self.last_read.placed.insert(text.clone(), p);
        } else if let Some(h) = self.last_read.aside.get(&c.text).cloned() {
            self.last_read.aside.insert(text.clone(), h);
        }
        Rc::new(Candidate { text, ..(*c).clone() })
    }

    // [c] over all the keys the sentence shown reads its syllables by, a reading ending before a key pressed twice, left
    // out or swapped being the one listed; and where its last key stands after the next syllable's
    fn as_shown(&self, c: &Cand) -> (Cand, Option<usize>) {
        let read = &self.last_read;
        let (Some(best), Some(decoded)) = (&read.best, &read.decoded) else { return (c.clone(), None) };
        let graph = &decoded.graph;
        if !graph.has_slips() {
            return (c.clone(), None);
        }
        let mut shown: Vec<(i32, usize)> = Vec::new();
        for r in self.readings(best, graph).unwrap_or_default() {
            shown.extend(r.syllables.iter().copied().zip(r.edges));
        }
        let ending = |ends: Vec<usize>| {
            let end = *ends.last().expect("a word");
            Rc::new(Candidate { text: c.text.clone(), end, score: c.score, words: c.words.clone(), ends })
        };
        let fixed = |&(s, e): &(i32, usize)| graph.fix(e, s).is_some();
        if let Some(own) = self.readings(c, graph) {
            let syllables: Vec<i32> = own.iter().flat_map(|r| r.syllables.iter().copied()).collect();
            let same = shown.get(..syllables.len()).filter(|s| s.iter().map(|&(s, _)| s).eq(syllables.iter().copied()));
            if let Some(same) = same.filter(|s| s.iter().any(fixed) && graph.to(s[s.len() - 1].1) > c.end) {
                let (last, e) = same[same.len() - 1];
                let ends = own.iter().scan(0, |n, r| {
                    *n += r.syllables.len();
                    Some(graph.to(same[*n - 1].1))
                });
                let out = graph.fix(e, last).filter(|f| f & SWAP_OUT != 0);
                return (ending(ends.collect()), out.map(|_| self.read_from() + graph.to(e) - 1));
            }
        }
        // another reading of the same keys goes over the second press too
        let over = shown.iter().find(|&&(s, e)| {
            let keys = graph.edge_text(e).len();
            graph.slip(e, s) == Some((keys - 1, Slip::Twice)) && graph.from(e) + keys == c.end + 1
        });
        let Some(&(_, e)) = over else { return (c.clone(), None) };
        let mut ends = c.ends.clone();
        *ends.last_mut().expect("a word") = graph.to(e);
        (ending(ends), None)
    }

    /// The keys at [at] and the next put the other way round, as they are read.
    pub(super) fn swap_keys(&mut self, at: usize) {
        self.input.swap(at, at + 1);
        self.recorder.pressed.swap(at);
    }

    // the last piece picked taken back, its keys as they were pressed
    fn pop_piece(&mut self) -> bool {
        let Some(p) = self.pieces.pop() else { return false };
        self.swap_back(&p);
        true
    }

    fn swap_back(&mut self, p: &Piece) {
        let Some(keys) = p.swapped else { return };
        let (at, to) = (p.end - 1, p.end + 1);
        // a syllable may have been taken over the second
        if self.input.get(at..to) == Some(&keys[..]) && self.recorder.pressed.by_hand(at, to) == [true; 2] {
            self.swap_keys(at);
        }
    }

    /// The candidate [text] of the input read again, over [end] of it at least, picked; None if there is none.
    pub(super) fn pick_text(&mut self, text: &str, end: usize) -> Option<Snapshot> {
        loop {
            let n = self.last_read.candidates.len();
            if let Some(i) = self.last_read.candidates.iter().position(|x| x.text == text && x.end >= end) {
                return Some(self.pick(i as i32));
            }
            self.read_until(n + 1, false);
            if self.last_read.candidates.len() == n {
                return None;
            }
        }
    }

    // a piece gone back to picked again: one as long keeps the pieces after it, a shorter one leaves their keys to read
    fn picked_again(&mut self, c: &Cand, over: &Cand, h: Held) -> Snapshot {
        let end = self.read_from() + over.end;
        let mut after = h.pieces.into_iter();
        let was = after.next().expect("the piece gone back to");
        let mut dropped = None;
        if was.end == end && lossy(&was.text) == c.text {
            self.pieces.push(was);
        } else {
            let entries = if self.user.is_none() { None } else { self.entries(c, None) };
            let learned = self.pick_of(c, over);
            let swapped = was.swapped.filter(|_| was.end == end);
            self.pieces.push(Piece { text: u16s(&c.text), words: c.words.clone(), end, entries, learned, swapped });
            dropped = swapped.is_none().then_some(was);
        }
        let whole = end == self.input.len();
        self.input.extend(h.input);
        self.recorder.pressed.append(h.pressed);
        if whole {
            self.pieces.extend(after);
        } else {
            dropped.into_iter().chain(after).for_each(|p| self.swap_back(&p));
        }
        self.cursor = self.input.len();
        self.read();
        self.snapshot(Text::new(), true)
    }

    /// The level whose end is [c]'s, by its code.
    fn level_code(&self, c: &Cand) -> Option<crate::learn::Code> {
        let decoded = self.decoded_for(c)?;
        decoded.levels.iter().find(|l| l.end == c.end).map(|l| l.code.clone())
    }

    fn forgettable(&self, c: &Cand) -> bool {
        self.learning
            && !self.last_read.shown_aside(c)
            && (self.recorder.habits.knows(&u16s(&c.text))
                || self.is_added(&u16s(&c.text))
                || self.predictions.phrase_of(c).is_some())
    }

    fn prediction_offers(&self, c: &Cand) -> Offers {
        let one = c.words.len() == 1;
        if !self.learning || self.predictions.phrase_of(c).is_some() {
            return if self.learning { Offers::of(Offer::Forget) } else { Offers::NONE };
        }
        if self.user.is_none() || !one || self.entries(c, None).is_none() {
            return Offers::NONE;
        }
        let text = u16s(&c.text);
        let blocks = self.p.block.is_some();
        offer_rules::offers(self.learning, || self.recorder.habits.knows(&text), || false, || false, || blocks, false)
    }

    /// `pinnable`: a word or sentence, not a phrase, emoji or raw text, and not without learning.
    fn pinnable(&self, c: &Cand) -> bool {
        self.learning
            && self.recorder.learns()
            && !self.last_read.aside.contains_key(&c.text)
            && !c.words.contains(&NO_WORD)
            && self.entries(c, None).is_some()
    }

    // the keys [c] reads as its pin is filed; a slipped key under the key meant
    fn span_code(
        &self,
        c: &Cand,
        graph: Option<&SyllableGraph>,
        read: &(Option<Vec<Entry>>, Meant),
    ) -> crate::learn::Code {
        let words = read.0.as_deref().map(commit_recorder::words).unwrap_or_default();
        super::habit_order::code(&self.ctx(), graph, self.read_from(), c.end, &words, &read.1)
    }

    fn pinned_here(&self, c: &Cand) -> Option<crate::learn::Words> {
        let decoded = self.decoded_for(c);
        self.pinned_on(c, decoded.as_ref().map(|d| d.graph.as_ref()))
    }

    // one lookup for the menu, why and [place_demoted], which ranks a [graph] not yet the last read's
    pub(super) fn pinned_on(&self, c: &Cand, graph: Option<&SyllableGraph>) -> Option<crate::learn::Words> {
        if !self.recorder.learns() {
            return None;
        }
        let read = self.entries_and_slips_on(c, graph);
        self.recorder.habits.pinned(&self.span_code(c, graph, &read)).filter(|w| lossy(&w.text) == c.text)
    }

    // 往后排's code: the keys pressed, as the levels rank pins
    pub(super) fn demote_code(&self, c: &Cand, graph: Option<&SyllableGraph>) -> crate::learn::Code {
        super::habit_order::code(&self.ctx(), graph, self.read_from(), c.end, &[], &Meant::new())
    }

    /// The demotion [c] is under; None for none. Its reading walked only where its keys hold one.
    pub(super) fn demotion_of(
        &self,
        c: &Cand,
        graph: Option<&SyllableGraph>,
        under: &crate::learn::Code,
    ) -> Option<crate::learn::Words> {
        if !self.recorder.learns() {
            return None;
        }
        self.demotion_in(c, graph, &self.recorder.habits.demoted(under))
    }

    // [demotion_of] among [set], the words demoted under [c]'s code
    fn demotion_in(
        &self,
        c: &Cand,
        graph: Option<&SyllableGraph>,
        set: &[crate::learn::Words],
    ) -> Option<crate::learn::Words> {
        if set.is_empty() {
            return None;
        }
        let words = crate::learn::Words::new(commit_recorder::words(&self.entries(c, graph)?));
        set.iter().find(|w| crate::learn::habit_ranker::matches(&words, w)).cloned()
    }

    fn demotion(&self, c: &Cand) -> Option<crate::learn::Words> {
        let decoded = self.decoded_for(c);
        let graph = decoded.as_ref().map(|d| d.graph.as_ref());
        self.demotion_of(c, graph, &self.demote_code(c, graph))
    }

    fn demote(&mut self, index: i32, on: bool) -> Snapshot {
        let Some(c) = self.at(index).filter(|c| !self.predicting && self.pinnable(c)) else {
            return self.snapshot(Text::new(), true);
        };
        if on {
            // filed as a pin is, a slipped key under the key meant
            if self.pinned_here(&c).is_some() {
                return self.snapshot(Text::new(), true);
            }
            let read = self.entries_and_slips(&c);
            let decoded = self.decoded_for(&c);
            let code = self.span_code(&c, decoded.as_ref().map(|d| d.graph.as_ref()), &read);
            self.recording(|r, _| r.demote(&u16s(&c.text), true, || (code, read.0)));
        } else {
            let Some(words) = self.demotion(&c) else { return self.snapshot(Text::new(), true) };
            let decoded = self.decoded_for(&c);
            let code = self.demote_code(&c, decoded.as_ref().map(|d| d.graph.as_ref()));
            self.recording(|r, _| r.habits.demote(&code, &words.text, &words.reading, false));
        }
        self.again()
    }

    /// `LongPress.place`: [list] with its first page's demoted ones past it, and those; a custom phrase ([placed])
    /// keeps its place, a pin under its own code too. A coarse one past the page ([held] or ranked there), but those
    /// [kept], does not move up onto it. And the demoted, and how many coarse ones went past with them.
    pub(super) fn place_demoted(
        &self,
        list: Vec<Cand>,
        held: &[Cand],
        kept: &dyn Fn(&Cand) -> bool,
        asked: super::coarse_candidates::Asked,
        graph: &SyllableGraph,
        placed: &HashMap<String, crate::phrase::Phrase>,
    ) -> (Vec<Cand>, std::collections::HashSet<ById>, usize) {
        if !self.recorder.learns() || !self.recorder.habits.demotes_any() {
            return (list, std::collections::HashSet::new(), 0);
        }
        // candidates ending alike share a code, each a walk for a glide
        let demoted_at: RefCell<HashMap<usize, Vec<crate::learn::Words>>> = RefCell::default();
        let found = RefCell::new(std::collections::HashSet::new());
        let demoted = |c: &Cand| {
            let mut at = demoted_at.borrow_mut();
            let set =
                at.entry(c.end).or_insert_with(|| self.recorder.habits.demoted(&self.demote_code(c, Some(graph))));
            // pinned and demoted at once (an undone pick demotes again): the pin wins
            let is = self.demotion_in(c, Some(graph), set).is_some() && self.pinned_on(c, Some(graph)).is_none();
            if is {
                found.borrow_mut().insert(ById(c.clone()));
            }
            is
        };
        let anchored = |c: &Cand| c.words.contains(&NO_WORD) && placed.contains_key(&c.text);
        let coarse =
            CoarseCandidates { coarse: &self.p.coarse, data: self.p.data, index: self.p.index, user: self.model() };
        let on_page = &list[..self.p.page_size.min(list.len().saturating_sub(held.len()))];
        let low = Cell::new(0);
        let stays_past = |c: &Cand| {
            let is = !super::holds(on_page, c) && !coarse.held(asked, std::slice::from_ref(c), 1, kept).is_empty();
            low.set(low.get() + usize::from(is));
            is
        };
        let out = super::demotions::place(&list, 0, self.p.page_size, |c| demoted(c) || stays_past(c), anchored);
        (out, found.into_inner(), low.get())
    }

    fn pin(&mut self, index: i32) -> Snapshot {
        let Some(c) = self.at(index).filter(|c| !self.predicting && self.pinnable(c)) else {
            return self.snapshot(Text::new(), true);
        };
        // pins are the user's say, recorded wherever made
        let read = self.entries_and_slips(&c);
        let decoded = self.decoded_for(&c);
        let code = self.span_code(&c, decoded.as_ref().map(|d| d.graph.as_ref()), &read);
        self.recording(|r, _| r.pin(&u16s(&c.text), true, || (code, read.0)));
        // a pinned word is one typed: the decoder's collected words are read again, as unpin's and forget's
        self.reset_decoder();
        self.again()
    }

    fn unpin(&mut self, index: i32) -> Snapshot {
        let c = self.at(index);
        let pinned = c.as_ref().and_then(|c| self.pinned_here(c));
        if let Some(s) = self.remove_owned(c.as_ref(), pinned.is_some()) {
            return s;
        }
        let (Some(c), Some(pinned)) = (c, pinned) else { return self.snapshot(Text::new(), true) };
        if self.predicting {
            return self.snapshot(Text::new(), true);
        }
        let decoded = self.decoded_for(&c);
        let code = self.span_code(&c, decoded.as_ref().map(|d| d.graph.as_ref()), &self.entries_and_slips(&c));
        self.recording(|r, _| r.pin(&pinned.text, false, || (code, None)));
        self.reset_decoder();
        self.again()
    }

    fn forget(&mut self, index: i32) -> Snapshot {
        let Some(c) = self.at(index).filter(|c| self.learning && self.forgettable(c)) else {
            return self.snapshot(Text::new(), true);
        };
        // a whole phrase: its count alone; it has no words
        match self.predictions.phrase_of(&c).map(|f| f.whole.clone()) {
            Some(whole) => self.recording(|r, _| r.forget_phrase(&whole)),
            None => self.recording(|r, _| r.forget(&u16s(&c.text))),
        }
        // or the next pick learns it again, as the word before it
        let words = self.entries(&c, None);
        let before = self.before();
        if let (Some(words), Some(b)) = (words, before)
            && words.contains(&b)
        {
            self.drop_context();
        }
        self.reset_decoder();
        self.again()
    }

    pub(super) fn reset_decoder(&mut self) {
        let p = &self.p;
        let user = self.user.as_ref().map(|u| &u.model);
        with_decoder(p, user, &mut self.decoder, |d| d.reset());
        if let Some(d) = self.direct.as_mut() {
            d.reset_decoder();
        }
    }

    fn again(&mut self) -> Snapshot {
        if self.predicting {
            self.predict();
            self.predicting = !self.last_read.candidates.is_empty();
            self.pager.reset();
            return self.snapshot(Text::new(), true);
        }
        let shown = self.pager.page();
        self.read();
        self.read_until(((shown + 1) * self.p.page_size as i32 + 1) as usize, true);
        self.pager.keep(shown, self.last_read.candidates.len() as i32);
        self.snapshot(Text::new(), true)
    }

    // a sentence is blocked whole (啊之): blocking each word would block common ones
    fn blockable(&self, c: &Cand) -> bool {
        self.learning && self.p.block.is_some() && self.user.is_some() && self.blocked(c).is_some()
    }

    // an emoji or Chaizi character is blocked by its text in the reading it stands for
    fn blocked(&self, c: &Cand) -> Option<Entry> {
        let text = u16s(&c.text);
        if let Some(aside) = self.last_read.aside.get(&c.text) {
            let picked = lossy(&self.picked_text());
            let shown =
                aside_blocks::shown(&text, aside, |t| self.p.chaizi.shown_in(&lossy(t), &picked, Some(aside.as_str())));
            let emoji = &self.p.emoji;
            return aside_blocks::entry(&text, &shown, || {
                let read = &self.last_read;
                let of = read.candidates.iter().find(|x| {
                    !read.aside.contains_key(&x.text)
                        && (emoji(&x.text).contains(&c.text) || (self.p.symbols)(&x.text).contains(&c.text))
                });
                of.and_then(|x| self.entries(x, None))
            });
        }
        let e = self.entries(c, None)?;
        Some(if e.len() == 1 { e.into_iter().next().expect("one") } else { Entry::of(text, &e) })
    }

    fn block(&mut self, index: i32) -> Snapshot {
        let word = self.at(index).filter(|_| self.user.is_some() && self.learning).and_then(|c| self.blocked(&c));
        let (Some(word), Some(block)) = (word, self.p.block.as_mut()) else {
            return self.snapshot(Text::new(), true);
        };
        let mut blocked = vec![word];
        if let Some(u) = self.user.as_mut() {
            // a prediction was read by no keys typed
            if self.predicting {
                blocked = u.model.however_read(&blocked[0]);
            }
            for e in &blocked {
                block(&mut u.model, e);
            }
        }
        if self.before().is_some_and(|e| blocked.contains(&e)) {
            self.drop_context();
        }
        self.reset_decoder();
        self.again()
    }

    /// `entries`: how each word of [c] reads; None if some is raw text. A prediction: its likeliest reading.
    pub(super) fn entries(&self, c: &Cand, graph: Option<&SyllableGraph>) -> Option<Vec<Entry>> {
        if self.predicting {
            let pr = self.predictor();
            return super::predictions::Predictions::entry_of(Some(&pr), c).map(|e| vec![e]);
        }
        // longer than the input, so no reading of it walks the graph
        if let Some(s) = self.longs.borrow().get(&ById(c.clone())) {
            return Some(vec![s.entry.clone()]);
        }
        let decoded = self.decoded_for(c);
        let graph = graph.or(decoded.as_ref().map(|d| d.graph.as_ref()))?;
        let r = self.readings(c, graph)?;
        Some(
            r.iter()
                .enumerate()
                .map(|(i, reading)| Entry::new(self.text(c.words[i]), reading.syllables.clone()))
                .collect(),
        )
    }

    // [entries] and slips off one walk: each walked them, a trie walk a word, at every pin and pick
    pub(super) fn entries_and_slips(&self, c: &Cand) -> (Option<Vec<Entry>>, Meant) {
        let decoded = self.decoded_for(c);
        self.entries_and_slips_on(c, decoded.as_ref().map(|d| d.graph.as_ref()))
    }

    pub(super) fn entries_and_slips_on(&self, c: &Cand, graph: Option<&SyllableGraph>) -> (Option<Vec<Entry>>, Meant) {
        let Some(graph) = graph.filter(|_| !self.predicting) else { return (self.entries(c, graph), Meant::new()) };
        if let Some(s) = self.longs.borrow().get(&ById(c.clone())) {
            return (Some(vec![s.entry.clone()]), Meant::new());
        }
        let r = self.readings(c, graph);
        let entries = r.as_ref().map(|r| {
            r.iter()
                .enumerate()
                .map(|(i, reading)| Entry::new(self.text(c.words[i]), reading.syllables.clone()))
                .collect()
        });
        (entries, self.slips(graph, r.as_deref()))
    }

    pub(super) fn text(&self, word: i32) -> Text {
        word_text(self.p.data, self.model(), word)
    }

    /// `before`: the word a commit now follows: the last committed here, else the app's text's last word.
    fn before(&self) -> Option<Entry> {
        if let Some(e) = &self.last_entry {
            return Some(e.clone());
        }
        let w = *self.context.last()?;
        if w == NO_WORD || !self.context_learnable {
            return None;
        }
        self.predictor().reading(w).map(|r| Entry::new(self.text(w), r))
    }

    fn learn_prediction(&mut self, c: &Cand) -> Option<Entry> {
        if !self.learning {
            return None;
        }
        let after = self.predictions.after.clone();
        let first = self.last_read.candidates.first().map(|f| u16s(&f.text)).unwrap_or_default();
        let whole = self.predictions.phrase_of(c).map(|f| f.whole.clone()).unwrap_or_default();
        let text = u16s(&c.text);
        self.recording(|r, _| r.prediction(&text, &after, &first, &whole));
        self.user.as_ref()?;
        self.entries(c, None).filter(|e| e.len() == 1).and_then(|e| e.into_iter().next())
    }

    /// `rankedAfter`: the word the level-1 rows are filed after; None where nothing ranks.
    pub(super) fn ranked_after(&mut self) -> Option<Text> {
        if !self.recorder.learns() {
            return None;
        }
        if !self.learning {
            return Some(Text::new());
        }
        let picks: Option<Vec<Pick>> = self.pieces.iter().map(|p| p.learned.clone()).collect();
        let picks = picks?;
        let prev = self.recording(|r, env| r.prev(env));
        Some(commit_rows::prev_after(&prev, &picks))
    }

    /// Writes the pieces, then [rest], as one commit; a piece picked while learning was off has no rows.
    fn record(&mut self, rest: Option<Pick>) {
        if !(self.learning && self.recorder.learns()) {
            return;
        }
        let Some(mut picks) = self.pieces.iter().map(|p| p.learned.clone()).collect::<Option<Vec<Pick>>>() else {
            return;
        };
        picks.extend(rest);
        let nine_keys = self.nine_keys.take();
        self.recording(|r, env| r.commit(env, &picks, nine_keys.as_ref()));
        self.nine_keys = nine_keys;
    }

    // a phrase, emoji or Chaizi character is no word picked: its commit learns nothing. [over]: [c] as
    // [as_shown](Self::as_shown)
    fn pick_of(&mut self, c: &Cand, over: &Cand) -> Option<Pick> {
        if !self.learning || !self.recorder.learns() {
            return None;
        }
        // a phrase's character chosen, picked alone, is a part of what is learned
        let graph = self.last_read.decoded.as_ref().map(|d| d.graph.clone()).filter(|g| g.has_chosen());
        if self.unlearned(c) && !graph.as_ref().is_some_and(|g| g.phrase_over(g.start, c.end).is_some()) {
            return None;
        }
        let (entries, mut slips) = self.entries_and_slips(over);
        let mut words = entries.as_deref().map(commit_recorder::words);
        let mut in_parts = false;
        if words.is_none()
            && let Some(g) = &graph
        {
            in_parts = true;
            let read;
            (read, slips) = self.words_in_parts(c, g);
            words = Some(read);
        }
        let from = self.read_from();
        let read = &self.last_read;
        let aside = |x: &Cand| read.shown_aside(x);
        let text = |w: i32| self.text(w);
        let rest = self.input.len() - from;
        let taken = self.nine_keys.as_ref().is_some_and(|n| n.any_taken());
        let own = read.ranks.get(&ById(c.clone())).is_some_and(|r| r.original);
        self.recorder.pick(
            c,
            &over.ends,
            from,
            rest,
            words,
            read.offered.as_deref().unwrap_or(&read.candidates),
            &aside,
            &text,
            &|x| self.stood_first(x),
            taken,
            own,
            slips,
            in_parts,
        )
    }

    // [entries_and_slips] of a sentence with a character no reading of its syllable gives: that one with none
    fn words_in_parts(&self, c: &Cand, graph: &SyllableGraph) -> (Vec<Word>, Meant) {
        let (mut words, mut readings) = (Vec::new(), Vec::new());
        let mut from = graph.start;
        for (&word, &to) in c.words.iter().zip(&c.ends) {
            let text = match graph.phrase_over(from, to) {
                _ if word != NO_WORD => self.text(word),
                Some(t) => t.to_vec(),
                // letters that read as nothing
                None => self.input[self.read_from() + from..self.read_from() + to].to_vec(),
            };
            let r = if word == NO_WORD { None } else { self.reading(graph, from, to, word) };
            words.push(match &r {
                Some(r) => Word::new(text.clone(), Entry::new(text, r.syllables.clone()).spelled()),
                None => Word::new(text, Text::new()),
            });
            readings.extend(r);
            from = to;
        }
        (words, self.slips(graph, Some(&readings)))
    }

    fn unlearned(&self, c: &Cand) -> bool {
        self.last_read.shown_aside(c) || after_chaizi_u(self.p.chaizi.as_ref(), &self.input, self.read_from(), c)
    }

    // nothing to pick past the page: the key is the app's; 拆字's U alone a word's start, the key going in after it
    fn select(&mut self, on_page: i32) -> Snapshot {
        if u_alone(self.p.chaizi.as_ref(), &self.input) {
            // as [leave](Self::leave): the U and the key after it are the field's, in no journal
            self.drop_context();
            self.recorder.unverify();
            self.clear();
            return self.snapshot(vec![b'U' as u16], false);
        }
        let at = self.pager.at(on_page);
        if at >= 0 {
            // the word the last page showed at [on_page], where it is now: a digit takes what was drawn, or nothing
            let text = usize::try_from(on_page).ok().and_then(|i| self.pager.shown.borrow().get(i).cloned());
            return self.pick(self.last_read.shown_at(at, text.as_deref()));
        }
        let handled = !self.last_read.candidates.is_empty();
        self.snapshot(Text::new(), handled)
    }

    fn turn(&mut self, to: i32) -> Snapshot {
        self.read_until(((to + 1) * self.p.page_size as i32 + 1).max(0) as usize, true);
        if self.pager.turn(to, self.last_read.candidates.len() as i32) {
            return self.snapshot(Text::new(), true);
        }
        let handled = !self.last_read.candidates.is_empty();
        self.snapshot(Text::new(), handled)
    }

    /// `leave`: a key not read goes to the app: the input is committed as the first candidate reads it, the rest
    /// raw, nothing predicted.
    fn leave(&mut self) -> Snapshot {
        let picked = if !self.input.is_empty() && !self.predicting && !self.last_read.candidates.is_empty() {
            self.pick(0).commit
        } else {
            Text::new()
        };
        let rest = if self.input.is_empty() { Text::new() } else { self.commit_raw(false).commit };
        // what the record files next follows punctuation, no word
        self.drop_context();
        self.recorder.unverify();
        self.clear();
        let mut commit = picked;
        commit.extend(rest);
        self.snapshot(commit, false)
    }

    // a table's lookup turned off ([keys_back]): the pieces alone put in, the rest handed back
    fn commit_raw(&mut self, keys_back: bool) -> Snapshot {
        if self.input.is_empty() {
            self.clear();
            return self.snapshot(Text::new(), false);
        }
        // digits commit the pinyin shown for them, as 搜狗 does; ones no reading took stay as typed
        let shown: Text =
            self.last_read.rest_shown.iter().copied().filter(|&c| c != b' ' as u16 && c != SEPARATOR).collect();
        let from = self.read_from();
        let rest = if self.keyed().is_none() || shown.is_empty() { self.raw_with_chosen(from) } else { shown };
        let mut text = self.picked_text();
        if !keys_back {
            text.extend_from_slice(&rest);
        }
        let pick = Pick {
            from,
            words: vec![Word::new(rest, Text::new())],
            ends: vec![self.input.len()],
            how: b'F' as u16,
            reference: Text::new(),
            shown: None,
            own: false,
            slips: Meant::new(),
            in_parts: false,
        };
        self.record((!keys_back).then_some(pick));
        self.drop_context();
        let learning = self.learning;
        self.recording(|r, _| r.committed(&text, learning));
        self.clear();
        self.snapshot(text, true)
    }

    fn commit(&mut self, text: &[u16], words: &[i32]) -> Snapshot {
        let mut context = self.context.clone();
        if context.is_empty() {
            self.recent.clear();
        }
        context.extend_from_slice(words);
        self.context = context[context.len().saturating_sub(2)..].to_vec();
        self.context_learnable = false;
        self.ranked_only = false;
        self.recent = if self.learning {
            let mut all = self.recent.clone();
            all.extend_from_slice(text);
            read_tail(&all)
        } else {
            Text::new()
        };
        let learning = self.learning;
        self.recording(|r, _| r.committed(text, learning));
        if self.context.last() == Some(&NO_WORD) {
            self.drop_context();
        }
        self.clear();
        self.prewarm();
        // what may follow a password is no one's business
        if self.p.prediction && self.learning {
            self.predict();
        }
        self.predicting = !self.last_read.candidates.is_empty();
        self.snapshot(text.to_vec(), true)
    }

    /// `predict`: what may follow the last commit; after a word the model never saw anything after, what follows
    /// its end.
    fn predict(&mut self) {
        let (prev2, prev) = previous(&self.context);
        let learned = self.recording(|r, env| r.prev(env));
        let text_before = self.recorder.text_before();
        let index = self.p.index;
        let size = self.p.data.vocabulary.size() as i32;
        let prev_text = if prev == NO_WORD { Text::new() } else { self.text(prev) };
        // a model word the decoder read in pieces (好的 as 好 的): the tail finds it
        let own = if prev == NO_WORD || index.find(&learned) != NO_WORD {
            NO_WORD
        } else {
            own_word(self.model(), &prev_text, &learned)
        };
        let last = self.last_entry.clone();
        let user = self.user.as_ref().map(|u| &u.model);
        let cr = self
            .char_readings
            .get_or_init(|| Rc::new(char_readings_of(&self.p.data.dictionary, &self.p.data.vocabulary)));
        let mut pr = predictor(&self.p, user, cr, self.predictor_after.clone());
        let tail_of = |pr: &Predictor| last.as_ref().map_or(NO_WORD, |e| pr.tail(&e.text, &e.syllables));
        let habits = self.recorder.habits.clone();
        let identity = |t: &[u16]| t.to_vec();
        let continued = {
            let parts = Parts {
                predictor: None,
                words: Some(&self.words),
                user,
                habits: habits.as_ref(),
                simplify: &identity,
                learning: self.learning,
            };
            self.predictions.continued(&parts, &text_before, &learned)
        };
        let t = tail_of(&pr);
        let mut parts = Parts {
            predictor: Some(&mut pr),
            words: Some(&self.words),
            user,
            habits: habits.as_ref(),
            simplify: &identity,
            learning: self.learning,
        };
        if own == NO_WORD {
            let whole = if prev_text.is_empty() || learned.len() <= prev_text.len() || !learned.ends_with(&prev_text) {
                NO_WORD
            } else {
                index.find(&learned)
            };
            let after = if whole == NO_WORD { prev } else { whole };
            self.predictions.offer(&mut parts, prev2, prev, after, &mut || t, &continued, &learned);
        } else {
            let mut tail = || if prev < size { prev } else { t };
            self.predictions.offer(&mut parts, NO_WORD, own, own, &mut tail, &continued, &learned);
        }
        self.predictor_after = pr.after.clone();
        self.last_read = Read { candidates: self.predictions.offered.clone(), ..Read::default() };
    }

    fn drop_context(&mut self) {
        self.ranked_only = false;
        self.context.clear();
        self.last_entry = None;
        self.recent.clear();
        self.recorder.text.clear();
    }

    pub(super) fn clear(&mut self) {
        self.input.clear();
        self.cursor = 0;
        self.last_read = Read::default();
        // what another input method learned since would not reach the scores the decoder keeps key to key
        self.reset_decoder();
        self.end_direct();
        if let Some(n) = self.nine_keys.as_mut() {
            n.clear();
        }
        self.shows.borrow_mut().clear();
        self.recorder.clear();
        self.pieces.clear();
        self.held = None;
        self.fixes.clear();
        self.fix_log.clear();
        self.stood.clear();
        self.pager.reset();
        self.predicting = false;
    }

    // what the sentence models read on from; [recent] stays as the app has it, to be known by
    pub(super) fn text_before(&self) -> Text {
        // text ending in no word is no reranker context
        let known = self.learning && !self.context.is_empty();
        let mut t = if known { self.recent.clone() } else { Text::new() };
        t.extend(self.picked_text());
        spaces_as_commas(&t).into_owned()
    }

    // the model's pick put first of its part: the first [with] of [sentences], those with the user's words (enforce),
    // or the rest; neither crosses into the other
    pub(super) fn rerank(&mut self, sentences: Vec<Cand>, with: usize) -> Vec<Cand> {
        let before = self.text_before();
        let after = self.read_after();
        reranked(self.p.reranker.as_mut(), &before, &after, sentences, with)
    }

    pub(super) fn snapshot(&self, commit: Text, handled: bool) -> Snapshot {
        let all = &self.last_read.candidates;
        let shown = self.pager.of(all);
        *self.pager.shown.borrow_mut() = shown.iter().map(|c| c.text.clone()).collect();
        let hints: Vec<String> = shown.iter().map(|c| self.hint(c)).collect();
        let keyed = self.keyed();
        let offered = self.nine_keys.as_ref().map(|n| n.offered.clone()).unwrap_or_default();
        let keys_shown = self.p.keys_shown;
        let syllables: Vec<Text> = offered
            .iter()
            .map(|o| {
                let k = if keys_shown { keyed.and_then(|k| k.keys_offered(o)) } else { None };
                k.or_else(|| keyed.map(|k| k.shown_offered(o))).unwrap_or_else(|| o.clone())
            })
            .collect();
        let mut s = Snapshot::new(
            commit,
            self.last_read.preedit.clone(),
            shown.iter().map(|c| u16s(&c.text)).collect(),
            self.pager.page(),
            self.pager.has_previous(),
            self.pager.has_next(all.len() as i32) || self.last_read.more_words(),
            handled,
            self.predicting,
        );
        s.hints =
            if hints.iter().any(|h| !h.is_empty()) { hints.iter().map(|h| u16s(h)).collect() } else { Vec::new() };
        // not counted while the decoder has words not yet read
        s.total = if self.last_read.more_words() { -1 } else { all.len() as i32 };
        s.first = self.pager.from();
        s.actionable = !all.is_empty();
        // a key's letter said as one: a screen reader says the syllable a and the letter A alike
        s.syllables_said = if offered.iter().any(|o| super::nine_keys::is_letter(o)) {
            offered
                .iter()
                .zip(&syllables)
                .map(|(o, shown)| match () {
                    _ if super::nine_keys::is_letter(o) => [u16s(LETTER_SAID), o.clone()].concat(),
                    _ if keys_shown => o.clone(),
                    _ => shown.clone(),
                })
                .collect()
        } else if keys_shown {
            offered
        } else {
            Vec::new()
        };
        s.syllables = syllables;
        s.syllables_id = self.nine_keys.as_ref().map_or(0, |n| n.id);
        s.cursor = match &self.held {
            Some(Held { mark: Some(m), places, .. }) => places.preedit_at(m.cursor()) as i32,
            Some(h) => h.places.pieces[self.pieces.len()] as i32,
            None if self.cursor >= self.input.len() => -1,
            None => self.last_read.places.preedit_at(self.cursor) as i32,
        };
        s.preedit_marks = self.last_read.marks.clone();
        let syllables = &self.last_read.places.syllables;
        s.preedit_syllables = syllables.iter().map(|&(a, b, _)| (a as i32, b as i32)).collect();
        s.syllable_listed =
            self.mark().and_then(|m| syllables.iter().position(|s| s.2 == m.at())).map_or(-1, |i| i as i32);
        s
    }

    fn remove_owned(&mut self, c: Option<&Cand>, pinned: bool) -> Option<Snapshot> {
        if let Some(found) = c.and_then(|c| self.common(c)) {
            self.p.common_words.remove(&found.words, &found.text);
            self.read();
            return Some(self.snapshot(Text::new(), true));
        }
        let c = c.filter(|c| !pinned && !self.predicting && c.words.contains(&NO_WORD))?;
        let phrase = self.last_read.placed.get(&c.text)?.clone();
        self.p.phrase_book.remove(&phrase.key, &phrase.value);
        self.read();
        Some(self.snapshot(Text::new(), true))
    }

    fn common(&self, c: &Cand) -> Option<crate::phrase::Found> {
        if !c.words.contains(&NO_WORD) || self.predicting {
            return None;
        }
        self.last_read.common.get(&c.text).cloned()
    }
}

// after 拆字's U only a dictionary word is learned (U盘); what the fallback put together (U你好) never becomes one
fn after_chaizi_u(chaizi: &dyn PartsLookup, input: &[u16], from: usize, c: &Cand) -> bool {
    let key = chaizi.key();
    input.get(from) == Some(&key)
        && (key == crate::pinyin::CAPITAL_U || key == CHAIZI)
        && (if c.words.len() == 1 { c.words[0] } else { NO_WORD }) == NO_WORD
}

/// [PinyinSession::rerank] by [picker].
pub(super) fn reranked(
    picker: Option<&mut Box<dyn SentencePicker + '_>>,
    before: &[u16],
    after: &[u16],
    mut sentences: Vec<Cand>,
    with: usize,
) -> Vec<Cand> {
    let Some(r) = picker.filter(|_| sentences.len() > 1) else { return sentences };
    // one pick a key, over the decoder's order (the large model's count and its agreeing with the first go by it)
    let texts: Vec<Text> = sentences.iter().map(|c| [u16s(&c.text), after.to_vec()].concat()).collect();
    let scores: Vec<f32> = sentences.iter().map(|c| c.score).collect();
    let picked = r.pick(before, &texts, &scores);
    let to = if picked < with { 0 } else { with };
    let c = sentences.remove(picked);
    sentences.insert(to, c);
    sentences
}

impl Session for PinyinSession<'_> {
    fn apply(&mut self, action: &Action) -> Snapshot {
        self.sync();
        let was = self.round();
        let at = self.p.clock.uptime.get();
        let picks = self.space.takes(action, at).then(|| self.space_takes()).flatten();
        let s = match picks {
            Some(i) => {
                self.recording(|r, _| r.settle());
                self.pick(i)
            }
            // still picked while the space after a pick is applied: its endsInput must not read it
            None => self.applied(action),
        };
        // the field's report of the pick's commit is no new step: the next space is still a space
        if !matches!(action, Action::Context(_)) {
            self.space.applied(picks.is_some());
        }
        let now = self.round();
        if now.is_none() {
            return s;
        }
        // a tapped one's next too: a space right after it is still a space
        self.space.round(&was, now, at);
        self.space.marked(s, self.space_takes(), at)
    }

    fn ends_input(&self, c: u16) -> bool {
        !self.reads(c) || !self.p.segmenter.reads_after(self.keys_before(), c)
    }

    // a zhuyin tone with nothing typed is not typed (it would go unseen); a separator only after something typed
    fn reads(&self, c: u16) -> bool {
        let reads_key = self.p.segmenter.reads(c) && (!self.input.is_empty() || ZhuyinKeys::tone_of(c) == 0);
        let one_separates = self.nine_keys.as_ref().is_some_and(|n| n.one_separates);
        let space = b' ' as u16;
        c == space && self.space_takes().is_some()
            || reads_key
            || c == CHAIZI && self.input.is_empty() && self.p.chaizi.key() == c
            || !self.input.is_empty() && separates(c, one_separates)
            || c == space && self.keyed().is_some_and(|k| k.tones_by_space(self.keys_before()))
    }

    fn learning(&self) -> bool {
        self.learning
    }

    fn set_learning(&mut self, on: bool) {
        self.learning = on;
    }

    fn candidates(&mut self, from: i32, count: i32) -> Vec<Choice> {
        self.sync();
        self.read_until((from + count).max(0) as usize, true);
        let all = &self.last_read.candidates;
        let a = (from.max(0) as usize).min(all.len());
        let b = ((from + count).max(0) as usize).min(all.len());
        all[a..b.max(a)]
            .iter()
            .map(|c| Choice { text: u16s(&c.text), hint: u16s(&self.hint(c)), readings: Vec::new() })
            .collect()
    }

    fn offers(&mut self, index: i32) -> Offers {
        self.sync();
        let Some(c) = self.at(index) else { return Offers::NONE };
        if self.predicting {
            return self.prediction_offers(&c);
        }
        if self.common(&c).is_some() {
            return Offers::of(Offer::DeleteCommonWord);
        }
        let phrase = c.words.contains(&NO_WORD) && self.last_read.placed.contains_key(&c.text);
        // a custom phrase is the settings', but deletable here too
        offer_rules::offers_demoting(
            self.learning,
            || self.forgettable(&c),
            || self.pinnable(&c),
            || self.pinned_here(&c).is_some(),
            || self.blockable(&c),
            phrase,
            (index as usize) < self.p.page_size,
            || self.demotion(&c).is_some(),
        )
    }

    // a prediction's code; a candidate the habits ranked, its tier and uses under its level's code
    fn why(&mut self, index: i32) -> Option<Why> {
        self.sync();
        let c = self.at(index)?;
        if self.predicting {
            return self.predictions.why(true, index);
        }
        if let Some(s) = self.longs.borrow().get(&ById(c.clone())) {
            return Some(Why { tier: s.tier, code: self.level_code(&c), long: true, ..Why::default() });
        }
        let r = self.last_read.ranks.get(&ById(c.clone())).cloned();
        // the pin wins, as [place_demoted] ranks it
        let demoted = self.demotion(&c).is_some() && self.pinned_here(&c).is_none();
        if r.is_none() && !demoted {
            return None;
        }
        Some(Why {
            tier: r.as_ref().map(|r| r.tier),
            uses: r.map_or(0, |r| r.uses),
            code: self.level_code(&c),
            demoted,
            ..Why::default()
        })
    }

    fn reading_of(&mut self, index: i32) -> Option<Vec<WordReading>> {
        self.sync();
        let c = self.at(index)?;
        let entries = self.entries(&c, None)?;
        let size = self.p.data.vocabulary.size() as i32;
        Some(
            entries
                .iter()
                .enumerate()
                .map(|(i, e)| {
                    let w = c.words[i];
                    WordReading {
                        text: lossy(&e.text),
                        word: if w < size { w } else { -1 },
                        syllables: e.syllables.clone(),
                    }
                })
                .collect(),
        )
    }

    fn looked_up(&mut self, index: i32) -> Option<Text> {
        self.sync();
        let c = self.at(index)?;
        let text = u16s(&c.text);
        (!self.predicting && self.last_read.aside.contains_key(&c.text) && is_one_han(&text))
            .then(|| self.picked_text())
    }

    fn codes_over(&self, text: &[u16], hint: &[u16]) -> Vec<Text> {
        let Some(code) = self.last_read.direct.as_ref().and_then(|d| d.code_shown(text, hint)) else {
            return Vec::new();
        };
        let mut over = vec![Text::new(); code_point_count(text)];
        over.pop();
        over.push(code.clone());
        over
    }

    fn aux_by_key(&mut self, on: bool) -> Option<Snapshot> {
        self.direct.as_mut()?.by_key = on;
        if self.predicting || self.input.is_empty() || self.held.is_some() {
            return None;
        }
        self.sync();
        self.read();
        Some(self.snapshot(Text::new(), true))
    }

    fn template(&mut self, index: i32) -> Option<String> {
        self.sync();
        self.template_of(&self.at(index)?)
    }

    fn block_scope(&mut self, _index: i32) -> Option<BlockScope> {
        None
    }

    // the decoder's lattice holds the user's counts as they were
    fn rereads(&self) -> bool {
        true
    }

    fn reread(&mut self) -> Option<Snapshot> {
        self.sync();
        if self.input.is_empty() && !self.predicting {
            return None;
        }
        self.reset_decoder();
        Some(self.again())
    }

    fn passed_on(&mut self) {
        self.recorder.passed_on();
        self.drop_context();
    }

    fn before_cursor(&self) -> Text {
        self.recent.clone()
    }

    fn rank_after(&mut self, before: &[u16]) {
        self.take_text(before, true, &[]);
        self.ranked_only = true;
    }

    fn last_commit(&self) -> Option<Commit> {
        self.recorder.last_recorded.clone()
    }

    fn picks_held(&self) -> usize {
        let lead = usize::from(self.mark().is_some_and(|m| m.leads()));
        self.pieces.len() - lead + self.held.as_ref().map_or(0, |h| h.pieces.len())
    }

    fn keys_held(&self) -> usize {
        self.input.len() + self.held.as_ref().map_or(0, |h| h.input.len())
    }

    fn piece_held(&self) -> Option<usize> {
        self.held.as_ref().filter(|h| h.mark.is_none()).map(|_| self.pieces.len())
    }
}

impl LookUpSession for PinyinSession<'_> {
    fn hand_back(&mut self) -> HandedBack {
        self.put_back_read();
        self.sync();
        let keys = self.p.segmenter.typed_or_self(&self.input[self.read_from()..]);
        if !self.pieces.is_empty() {
            let picked = self.commit_raw(true).commit;
            return HandedBack { picked, record: self.last_commit(), keys };
        }
        self.clear();
        HandedBack { picked: Text::new(), record: None, keys }
    }
}

impl<'d> PinyinSession<'d> {
    /// `Context` as the app sends it.
    pub fn context_of(before: &[u16]) -> Action {
        Action::Context(Context::of(before.to_vec()))
    }
}

#[cfg(test)]
mod tests {
    use super::recent_tail;
    use crate::text::u16s;

    #[test]
    fn the_text_kept_never_starts_in_the_middle_of_a_pair() {
        let pairs = "𠀀".repeat(100);
        assert_eq!(recent_tail(&u16s(&format!("a{pairs}b"))), u16s(&format!("{}b", "𠀀".repeat(63))));
        assert_eq!(recent_tail(&u16s(&format!("a{pairs}"))), u16s(&"𠀀".repeat(64)));
    }
}
