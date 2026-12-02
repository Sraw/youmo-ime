// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Each input method's session from the settings and the user's habits (`SessionFactory.kt`). The pinyin family,
//! 笔画查字 over full pinyin and 双拼, and English are made here; tables and 笔画 are reached through [Seams], and an
//! [Unported] session stands in where no seam answers. Glide and handwriting over the keys are not put round them
//! yet: [Typing] answers a stroke filter and ending input as they would with nothing to act on.

use super::assets::EngineAssets;
use super::keyboard_pair::letters_of;
use super::learner::Learner;
use super::lexicon::{Home, Lexicon};
use super::settings::EngineSettings;
use super::{EngineSession, im};
use crate::english::{EnglishParts, EnglishPhrases, EnglishSession, EnglishUser};
use crate::lattice::CoarseWords;
use crate::learn::Commit;
use crate::learn::record::{Code, kinds};
use crate::learn::{Habits, LearnTo};
use crate::phrase::{CommonWordBook, KeyedParts, Now, PartsLookup, ShuangpinParts, Spelling};
use crate::pinyin::{
    CAPITAL_U, CHAIZI, GroupedShuangpinSegmenter, LatinSource, NineKeyLetters, PinyinSegmenter, ShuangpinScheme,
    ShuangpinSegmenter, T9Segmenter, ZhuyinKeys, syllables,
};
use crate::reading::ReadingTable;
use crate::reading::WordReading;
use crate::session::{
    Action, BlockScope, Choice, Clock, HandedBack, Keys, NoParts, Offers, PinyinParts, PinyinSession, Session,
    Snapshot, Why,
};
use crate::stroke::lookup::{self, StrokeLookup};
use crate::text::{Text, u16s};
use crate::user::Entry;
use crate::user::UserModel;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::OnceLock;

/// What every session is made of: the shared data, the user's words, the record, the clock.
#[derive(Clone)]
pub struct Parts<'d> {
    pub assets: Rc<EngineAssets<'d>>,
    pub lexicon: Rc<RefCell<Lexicon<'d>>>,
    pub learner: Rc<RefCell<Learner>>,
    pub clock: Rc<Clock>,
}

/// The construction seams for the input methods whose sessions other parts port (`SessionFactory.table`,
/// `EnglishSession(...)`, `stroke`): each gets the same parts the Kotlin factory passes; None where not ported yet.
pub trait Seams<'d> {
    /// A table's session (`table(im, s)`): its dictionary, options from [settings], the shared language.
    fn table(&self, _im: &str, _settings: &EngineSettings, _parts: &Parts<'d>) -> Option<Box<dyn EngineSession + 'd>> {
        None
    }

    /// 笔画's (`stroke(s)`): its index and words, a table's language, learning under the strokes.
    fn stroke(&self, _settings: &EngineSettings, _parts: &Parts<'d>) -> Option<Box<dyn EngineSession + 'd>> {
        None
    }
}

/// No seam answers: every other input method is [Unported].
pub struct NoSeams;

impl Seams<'_> for NoSeams {}

/// `coarse.txt`: the words never offered unasked (`CoarseWords.LIST`).
pub fn coarse_list() -> &'static [String] {
    static LIST: OnceLock<Vec<String>> = OnceLock::new();
    LIST.get_or_init(|| {
        include_str!("../../../../ime-core/src/main/resources/org/fcitx/fcitx5/android/engine/lattice/coarse.txt")
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(str::to_string)
            .collect()
    })
}

/// `SessionFactory.make`: [im]'s session; an [Unported] one where neither this port nor a seam makes it.
pub fn make<'d>(im: &str, s: &EngineSettings, parts: &Parts<'d>, seams: &dyn Seams<'d>) -> Box<dyn EngineSession + 'd> {
    let made: Option<Box<dyn EngineSession + 'd>> = match im {
        im::STROKE => seams.stroke(s, parts),
        im::ENGLISH => Some(Box::new(english(s, parts))),
        _ if im::is_table(im) => seams.table(im, s, parts),
        _ => pinyin_family(im, s, parts).map(|p| over_pinyin(im, p, s, parts)),
    };
    made.unwrap_or_else(|| Box::new(Unported { im: im.to_string(), learning: true }))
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
}

// `strokeLookup` where Kotlin puts one: full pinyin's u; full 双拼's capital U, but 乱序17's screen has no p
fn over_pinyin<'d>(im: &str, typing: Typing<'d>, s: &EngineSettings, parts: &Parts<'d>) -> Box<dyn EngineSession + 'd> {
    let key = match im {
        im::PINYIN => lookup::KEY,
        im::SHUANGPIN if s.chaizi && s.scheme_name() != "LUAN17" => CAPITAL_U,
        _ => return Box::new(typing),
    };
    Box::new(stroke_lookup(typing, key, s, parts))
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
    fn end_input(&mut self) -> Option<Snapshot> {
        self.pinyin.writes_on_keys.then(|| self.apply(&Action::Reset))
    }
}

// the pinyin family's keyboards, None for any other name
fn pinyin_family<'d>(im: &str, s: &EngineSettings, parts: &Parts<'d>) -> Option<Typing<'d>> {
    let assets = &parts.assets;
    let latin: Vec<&'d dyn LatinSource> = Vec::new();
    let latin = if s.latin_words { with_latin(assets) } else { latin };
    let keys = |letters: &NineKeyLetters, latin: Vec<&'d dyn LatinSource>| {
        Keys::Keyed(Box::new(T9Segmenter::new(&s.fuzzy, false, letters, s.typos).with_latin(latin)))
    };
    let full = u16s(kinds::FULL);
    let typing = match im {
        im::PINYIN => {
            let seg = PinyinSegmenter::with(&s.fuzzy, s.typos, s.typos).with_latin(latin);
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
        im::SHUANGPIN_KEYS18 | im::SHUANGPIN_KEYS14 | im::SHUANGPIN_NINE => {
            let letters = letters_of(im);
            let seg = GroupedShuangpinSegmenter::new(s.scheme(), letters, &s.fuzzy, true)
                .with_neighbours(s.typos)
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
                .with_neighbours(s.typos)
                .with_latin(latin)
                .with_capital_u(capital_u);
            let chaizi: Box<dyn PartsLookup + 'd> = if capital_u {
                Box::new(ShuangpinParts::new(s.scheme(), FullParts::new(parts)))
            } else {
                Box::new(NoParts)
            };
            let mut spec = Spec::new(Keys::Plain(Box::new(seg)), true, chaizi, kinds::shuangpin(&u16s(&s.shuangpin)));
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
    p.chaizi = spec.chaizi;
    p.block = Some(block_with(parts));
    let added = if habits { lexicon.added_texts() } else { Vec::new() };
    let lex = parts.lexicon.clone();
    p.added_words = if habits { Box::new(move || lex.borrow().added_texts()) } else { Box::new(Vec::new) };
    let words: Vec<String> = coarse_list().iter().filter(|w| !added.contains(&u16s(w))).cloned().collect();
    let index = assets.index;
    p.coarse = CoarseWords::of(&words, |w| index.find(&u16s(w)));
    p.learn_to = LearnTo { habits: learner.habits_now(), kind: spec.kind, ..LearnTo::default() };
    p.reranker = assets.picker(s.model_level, im::NINE_KEYS.contains(&im));
    drop(lexicon);
    drop(learner);
    Typing::new(im, PinyinSession::new(p, None), home)
}

// the session's `block`, as PinyinSession takes it
type BlockWith<'d> = Box<dyn FnMut(&mut UserModel<'d>, &Entry) + 'd>;

// `lexicon::block`: the lent model blocked by the session's call, the other at home, the lists and pins
fn block_with<'d>(parts: &Parts<'d>) -> BlockWith<'d> {
    let (lexicon, learner) = (parts.lexicon.clone(), parts.learner.clone());
    Box::new(move |m: &mut UserModel<'d>, e: &Entry| {
        let entries = [e.clone()];
        lexicon.borrow_mut().list_blocked(&entries);
        m.block(e);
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
    Box::new(KeyedChaizi { parts: parts.clone(), letters: letters.clone(), scheme, table: RefCell::new(None) })
}

/// A pinyin-family session as the engine holds it: its user model lent from [Home] for each call; over it, the
/// wrappers Kotlin puts round it (StrokeFilter, InkOver) as far as they act without their ported parts: a stroke
/// with no stroke data shows what was shown, and ending input is a reset with nothing written over the keys.
pub struct Typing<'d> {
    session: PinyinSession<'d>,
    home: Home<'d>,
    filters: bool,
    writes_on_keys: bool,
    under: Option<Snapshot>,
}

impl<'d> Typing<'d> {
    fn new(im: &str, session: PinyinSession<'d>, home: Home<'d>) -> Self {
        Typing {
            session,
            home,
            filters: im::filters_by_strokes(im),
            writes_on_keys: im::writes_on_keys(im),
            under: None,
        }
    }

    // the model lent for one call, its learning applied as it comes home
    fn lent<T>(&mut self, f: impl FnOnce(&mut PinyinSession<'d>) -> T) -> T {
        self.session.user = self.home.borrow_mut().take();
        let out = f(&mut self.session);
        if let Some(mut side) = self.session.user.take() {
            side.sync();
            *self.home.borrow_mut() = Some(side);
        }
        out
    }

    /// `PinyinSession.heldBack`, for a glide's word the session held back.
    pub fn session(&mut self) -> &mut PinyinSession<'d> {
        &mut self.session
    }
}

impl Session for Typing<'_> {
    fn apply(&mut self, action: &Action) -> Snapshot {
        if self.filters && matches!(action, Action::Stroke(_)) {
            // StrokeFilter.unchanged: no stroke data, nothing to filter by
            return match &self.under {
                Some(u) => Snapshot { commit: Text::new(), delete_before: 0, handled: true, ..u.clone() },
                None => super::keyboard_pair::nothing(),
            };
        }
        let out = self.lent(|s| s.apply(action));
        if self.filters {
            self.under = Some(out.clone());
        }
        out
    }

    fn reads(&self, c: u16) -> bool {
        self.session.reads(c)
    }

    fn ends_input(&self, c: u16) -> bool {
        self.session.ends_input(c)
    }

    fn takes_every_character(&self) -> bool {
        self.session.takes_every_character()
    }

    fn picks_by_digit(&self) -> bool {
        self.session.picks_by_digit()
    }

    fn learning(&self) -> bool {
        self.session.learning()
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

    fn reading_of(&mut self, index: i32) -> Option<Vec<WordReading>> {
        self.lent(|s| s.reading_of(index))
    }

    fn looked_up(&mut self, index: i32) -> Option<Text> {
        self.lent(|s| s.looked_up(index))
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

    fn hand_back(&mut self) -> HandedBack {
        self.lent(|s| s.hand_back())
    }
}

impl EngineSession for Typing<'_> {
    fn end_input(&mut self) -> Option<Snapshot> {
        self.writes_on_keys.then(|| self.apply(&Action::Reset))
    }
}

/// A session this port does not make yet: shows nothing and takes no key, so the host types it.
pub struct Unported {
    pub im: String,
    learning: bool,
}

impl Session for Unported {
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

impl EngineSession for Unported {}
