// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Voice behind the engine's door (`VoiceEditsGlue.kt` and `EngineAssets`' and `Engines`' voice calls): the user's
//! words as voice's homophones and where they go in, same-sounding writings, and [VoiceEdits] fed the engines' commits,
//! Backspaces and contexts, reading the user's words and the dictionary.

use super::assets::EngineAssets;
use super::engines::Engines;
use super::factory::Parts;
use super::keyboard::event;
use super::queries::{MAX_WORD_CHARS, pinyins_of};
use super::{UserWord, UserWordKind, im};
use crate::data::{NO_WORD, PinyinData, PinyinDictionary};
use crate::learn::Simplifier;
use crate::learn::record::{Commit, Row};
use crate::reading::{ReadingTable, ToneMark};
use crate::session::{Context, Snapshot};
use crate::text::{Text, code_point_count, code_points, is_letter_or_digit, is_whitespace, lossy, take_last};
use crate::user::Entry;
use crate::user::imports::word_text;
use crate::voice::edits::{Ask, Mine, Reply, Takes, VoiceEdits, Words};
use crate::voice::homophones::{self, ADDED_BONUS, ALWAYS, Dictionary, Span, VoiceHomophones, char_readings, reading};
use crate::voice::rerank::bare;
use crate::voice::{last_index_of, region_matches, syllable_ids};
use std::collections::{BTreeSet, HashMap, VecDeque};

// log10 unigram at or above which a dictionary word is too common to cut: a stretch across its edge is not replaced
const COMMON_WORD: f32 = -5.5;
// a few to score: the dictionary has them commonest first
const VOICE_ALIKE: usize = 8;
// the model reads two words back: a few characters are enough
const VOICE_BEFORE: usize = 8;
// characters of stretches kept: more than an edited talk holds
const MAX_STRETCHES: usize = 4000;

/// `EngineAssets.voiceHomophones`: the user's [words] read as typed with the dictionary's tones (any tone its
/// character has where unknown); each character's readings all heard.
pub fn voice_homophones(assets: &EngineAssets, words: &[UserWord]) -> VoiceHomophones {
    VoiceHomophones::of(words, &|w| voice_word_readings(assets, w), assets.voice_chars())
}

/// `EngineAssets.voiceWordReadings`: per character, as voice reads user words; None if its pinyin does not spell it.
pub fn voice_word_readings(assets: &EngineAssets, w: &UserWord) -> Option<Vec<Vec<i32>>> {
    let data = assets.pinyin;
    let syllables = syllable_ids(&w.pinyin);
    if syllables.len() != w.text.len() || syllables.iter().any(|&s| s < 0) {
        return None;
    }
    let id = assets.index.find(&w.text);
    let tones = data.tones.tones(&lossy(&w.text), &syllables, if id == NO_WORD { -1 } else { id });
    let out = syllables
        .iter()
        .enumerate()
        .map(|(k, &s)| {
            let tone = tones.as_ref().and_then(|t| t.get(k).copied()).unwrap_or(ToneMark::NONE);
            if tone != ToneMark::NONE {
                vec![reading(s, tone)]
            } else {
                let of = data.char_readings.of(i32::from(w.text[k]), false);
                of.iter().filter(|r| r.syllable == s).map(|r| reading(r.syllable, r.tone)).collect()
            }
        })
        .collect();
    Some(out)
}

/// `EngineAssets.voicePick`: the user's words put in [text] as [VoiceHomophones::pick] judges, scored as heard: marks
/// and spaces left out.
pub fn voice_pick(assets: &EngineAssets, h: &VoiceHomophones, text: &[u16], before: &[u16], blocked: &[Text]) -> Text {
    let spans = h.candidates(text);
    if spans.is_empty() {
        return text.to_vec();
    }
    let ok = voice_homophones_allowed(assets, h, &spans);
    let allowed: Vec<Span> = spans.into_iter().zip(ok).filter(|(_, ok)| *ok).map(|(s, _)| s).collect();
    if allowed.is_empty() {
        return text.to_vec();
    }
    let after = take_last(&bare(before), VOICE_BEFORE);
    let words = text_words(assets);
    h.pick(text, &allowed, blocked, &mut |texts| texts.iter().map(|t| words.log_prob_after(&bare(t), &after)).collect())
}

fn text_words<'d>(assets: &EngineAssets<'d>) -> crate::lattice::TextWords<'d, 'd, crate::lattice::ModelScores<'d, 'd>> {
    let model = &assets.pinyin.model;
    crate::lattice::TextWords::new(model, assets.index, crate::lattice::ModelScores(model))
}

/// `EngineAssets.voiceHomophonesAllowed`: by the dictionary's words and the model's counts.
pub fn voice_homophones_allowed(assets: &EngineAssets, h: &VoiceHomophones, spans: &[Span]) -> Vec<bool> {
    // readings of the words in them (VoiceHomophones.allowed reads each), one dictionary walk for all
    let mut texts = BTreeSet::new();
    for span in spans {
        let t = span.text();
        for from in 0..t.len().saturating_sub(1) {
            for to in from + 2..=t.len() {
                if assets.index.find(&t[from..to]) != NO_WORD {
                    texts.insert(t[from..to].to_vec());
                }
            }
        }
    }
    let dictionary = AssetWords { assets, texts, readings: Default::default() };
    spans.iter().map(|s| homophones::allowed(s, h.word(s), &dictionary)).collect()
}

struct AssetWords<'a, 'd> {
    assets: &'a EngineAssets<'d>,
    texts: BTreeSet<Text>,
    readings: std::cell::OnceCell<std::collections::BTreeMap<Text, Vec<i32>>>,
}

impl Dictionary for AssetWords<'_, '_> {
    fn is_word(&self, text: &[u16]) -> bool {
        self.assets.index.find(text) != NO_WORD
    }

    fn is_common(&self, text: &[u16]) -> bool {
        let id = self.assets.index.find(text);
        id != NO_WORD && self.assets.pinyin.model.score1(id) >= COMMON_WORD
    }

    fn word_reading(&self, text: &[u16]) -> Option<Vec<i32>> {
        let id = self.assets.index.find(text);
        if id == NO_WORD {
            return None;
        }
        let data = self.assets.pinyin;
        let all =
            self.readings.get_or_init(|| word_text::readings(&data.dictionary, &data.vocabulary, &self.texts, false));
        let syllables = all.get(text)?;
        let tones = data.tones.tones(&lossy(text), syllables, id)?;
        Some(syllables.iter().zip(tones).map(|(&s, t)| reading(s, t)).collect())
    }
}

/// `EngineAssets.voiceAlike`: other writings voice may type for [text]: for a word, the dictionary's words read as it
/// is, tones too, as long; for one character, the common characters of any of its readings. Commonest first.
pub fn voice_alike(assets: &EngineAssets, text: &[u16]) -> Vec<Text> {
    let chars = code_point_count(text);
    if chars == 0 || chars > MAX_WORD_CHARS {
        return Vec::new();
    }
    let data = assets.pinyin;
    let readings: Vec<(Vec<i32>, Option<Vec<i32>>)> = if chars == 1 {
        let cp = code_points(text).next().expect("one") as i32;
        data.char_readings.of(cp, false).iter().map(|r| (vec![r.syllable], Some(vec![r.tone]))).collect()
    } else {
        let Some(p) = pinyins_of(assets, &[text.to_vec()], false).remove(text).flatten() else { return Vec::new() };
        let syllables = syllable_ids(&p);
        if syllables.iter().any(|&s| s < 0) {
            return Vec::new();
        }
        let tones = data.tones.tones(&lossy(text), &syllables, assets.index.find(text));
        vec![(syllables, tones)]
    };
    let mut out: Vec<Text> = Vec::new();
    for (syllables, tones) in readings {
        let node = find(&data.dictionary, &syllables);
        if node < 0 {
            continue;
        }
        for i in 0..data.dictionary.word_count(node) {
            let id = data.dictionary.word(node, i);
            let way = data.vocabulary.utf16(id as usize);
            let alike = way != text
                && code_point_count(&way) == chars
                && (chars > 1 || common_char(assets, data, &way, id))
                && tones.as_ref().is_none_or(|t| data.tones.tones(&lossy(&way), &syllables, id).as_ref() == Some(t));
            if alike && !out.contains(&way) {
                out.push(way);
            }
            if out.len() == VOICE_ALIKE {
                return out;
            }
        }
    }
    out
}

// `PinyinDictionary.find`: the node [syllables] reach from the root, or -1
fn find(dictionary: &PinyinDictionary, syllables: &[i32]) -> i32 {
    let mut node = PinyinDictionary::ROOT;
    for &s in syllables {
        node = dictionary.child(node, s);
        if node < 0 {
            return -1;
        }
    }
    node
}

// a held character's stand-in is one 生僻字屏蔽 never holds back; without the levels, a common word by the model
fn common_char(assets: &EngineAssets, data: &PinyinData, c: &[u16], id: i32) -> bool {
    use crate::data::Level;
    match assets.char_levels() {
        Some(levels) => {
            let cp = code_points(c).next().unwrap_or(0) as i32;
            matches!(levels.of(cp), Some(Level::L1 | Level::L2))
        }
        None => data.model.score1(id) >= COMMON_WORD,
    }
}

/// A place judged (`VoiceEditsGlue.Judged`): [text] as voice read it, the place [at] in it, after [before].
#[derive(Debug, PartialEq)]
pub struct Judged {
    pub text: Text,
    pub at: usize,
    pub before: Text,
}

/// `stretchAt`: the stretch of [talks] (the latest last) that holds the place, found in [text] without marks and
/// spaces.
pub fn stretch_at<'t>(
    talks: impl DoubleEndedIterator<Item = &'t Vec<Text>>,
    text: &[u16],
    at: usize,
    length: usize,
) -> Option<Judged> {
    let kept: Vec<usize> = (0..text.len()).filter(|&i| !bare(&text[i..=i]).is_empty()).collect();
    let bare_text: Text = kept.iter().map(|&i| text[i]).collect();
    let place = kept.iter().position(|&i| i == at)?;
    // the place's length without marks too, as the stretches are searched
    let n = kept.iter().filter(|&&i| i >= at && i < at + length).count();
    let mut end = bare_text.len();
    for talk in talks.rev() {
        for k in (0..talk.len()).rev() {
            let b = bare(&talk[k]);
            if b.is_empty() || end < b.len() {
                continue;
            }
            let Some(i) = last_index_of(&bare_text, &b, end - b.len()) else { continue };
            end = i;
            if place >= i && place + n <= i + b.len() {
                let before = if k > 0 { talk[k - 1].clone() } else { Text::new() };
                return Some(Judged { text: b, at: place - i, before });
            }
        }
    }
    None
}

/// `clauseAt`: a stretch not found as kept (the polish wrote it otherwise): the clause around the place, after what is
/// before it.
pub fn clause_at(text: &[u16], at: usize, length: usize) -> Judged {
    let mut from = at;
    while from > 0 && is_letter_or_digit(u32::from(text[from - 1])) {
        from -= 1;
    }
    let mut to = at + length;
    while to < text.len() && is_letter_or_digit(u32::from(text[to])) {
        to += 1;
    }
    Judged { text: text[from..to].to_vec(), at: at - from, before: text[..from].to_vec() }
}

/// `readingOf`: the syllables [commit] was typed as (`xu jing`), from the session's [record]: rows of the whole
/// commit or its picks; None where they do not spell it.
pub fn reading_of(commit: &[u16], record: Option<&Commit>) -> Option<Text> {
    let rows = &record?.rows;
    if let Some(r) = rows.iter().find(|r| r.whole() && r.words.text == commit) {
        return (!r.words.reading.is_empty()).then(|| r.words.reading.clone());
    }
    let picks: Vec<&Row> = rows.iter().filter(|r| r.flags & Row::PICK != 0).collect();
    let text: Text = picks.iter().flat_map(|r| r.words.text.iter().copied()).collect();
    if text != commit {
        return None;
    }
    let mut out = Text::new();
    for (i, r) in picks.iter().enumerate() {
        if i > 0 {
            out.push(u16::from(b' '));
        }
        out.extend_from_slice(&r.words.reading);
    }
    (!out.iter().all(|&c| is_whitespace(c))).then_some(out)
}

// pinyin's keyboards and handwriting count for edits; tables and English do not
const TYPED: [&str; 3] = [im::PINYIN, im::SHUANGPIN, im::T9];

/// What an edit holds of the user's words and voice's tables, and the talks said (`VoiceEditsGlue`'s fields).
#[derive(Default)]
struct Held {
    // the user's words as an edit read them, and voice's table of them, made once per edit by the word taken off
    user_words: Vec<UserWord>,
    tables: HashMap<Option<Text>, VoiceHomophones>,
    // the last talks' stretches as voice kept them, the latest last: a word judged on the stretch voice judged
    talks: VecDeque<Vec<Text>>,
    // as the field's last context said: a field that does not learn keeps none of what was said in it
    field_learns: bool,
}

/// `VoiceEditsGlue`: [VoiceEdits] wired into [Engines].
pub struct VoiceGlue {
    pub edits: VoiceEdits,
    held: Held,
    // what the word last remembered took the place of, for its undo
    replaced: Option<Replaced>,
}

struct Replaced {
    by: Text,
    text: Text,
    // on the list of added words where it was taken off it
    places: Vec<(usize, Entry)>,
    always: bool,
}

impl Default for VoiceGlue {
    fn default() -> Self {
        let held = Held { field_learns: true, ..Held::default() };
        VoiceGlue { edits: VoiceEdits::new(Simplifier::none()), held, replaced: None }
    }
}

/// [Words] over the engines' parts and what the glue holds.
struct Reader<'a, 'd> {
    held: &'a mut Held,
    parts: &'a Parts<'d>,
}

impl<'d> Reader<'_, 'd> {
    fn homophones(&self, words: &[UserWord]) -> VoiceHomophones {
        voice_homophones(&self.parts.assets, words)
    }

    // the words as VoiceEngine reads them, [replacing] removed (an earlier word at the place would keep it)
    fn without(&self, replacing: Option<&[u16]>) -> Vec<UserWord> {
        let gone = |w: &UserWord| w.kind == UserWordKind::Added && Some(w.text.as_slice()) == replacing;
        self.held.user_words.iter().filter(|w| !gone(w)).cloned().collect()
    }
}

impl Words for Reader<'_, '_> {
    fn readings(&mut self, c: u16) -> Option<Vec<i32>> {
        char_readings(self.parts.assets.pinyin, c)
    }

    fn mine(&mut self) -> Mine {
        // voice is judged on all the words, as VoiceEngine reads them; a table's remembered words are not asked about
        let mut all = Vec::new();
        {
            let mut learner = self.parts.learner.borrow_mut();
            let mut lexicon = self.parts.lexicon.borrow_mut();
            for kind in [UserWordKind::Added, UserWordKind::Learned, UserWordKind::Blocked] {
                all.extend(lexicon.user_words(kind, &mut learner));
            }
        }
        self.held.user_words = all;
        self.held.tables.clear();
        let asked: Vec<&UserWord> = self.held.user_words.iter().filter(|w| w.table.is_empty()).collect();
        let of = |kind: UserWordKind| asked.iter().filter(|w| w.kind == kind).map(|w| w.text.clone()).collect();
        Mine {
            added: of(UserWordKind::Added),
            learned: of(UserWordKind::Learned),
            blocked: of(UserWordKind::Blocked),
            always: asked.iter().filter(|w| w.voice_always).map(|w| w.text.clone()).collect(),
        }
    }

    fn pinyin_of(&mut self, text: &[u16]) -> Option<Text> {
        pinyins_of(&self.parts.assets, &[text.to_vec()], true).remove(text).flatten()
    }

    // as voice would write it with [word] added: judged at the place, on the stretch voice judged after the one before
    // it, else in its clause after what is before it
    fn takes(
        &mut self,
        text: &[u16],
        at: usize,
        heard: &[u16],
        word: &[u16],
        pinyin: &[u16],
        replacing: Option<&[u16]>,
    ) -> Takes {
        if !region_matches(text, at, heard) {
            return Takes::No;
        }
        let key = replacing.map(<[u16]>::to_vec);
        if !self.held.tables.contains_key(&key) {
            let made = self.homophones(&self.without(replacing));
            self.held.tables.insert(key.clone(), made);
        }
        let added = UserWord::new(word.to_vec(), pinyin.to_vec(), UserWordKind::Added);
        let readings = voice_word_readings(&self.parts.assets, &added);
        let judged = stretch_at(self.held.talks.iter(), text, at, heard.len())
            .unwrap_or_else(|| clause_at(text, at, heard.len()));
        let blocked: Vec<Text> =
            self.held.user_words.iter().filter(|w| w.kind == UserWordKind::Blocked).map(|w| w.text.clone()).collect();
        let puts = |this: &Self, always: bool| {
            let base = &this.held.tables[&key];
            let bonus = if always { ALWAYS } else { ADDED_BONUS };
            let table = match (&readings, base.is_empty()) {
                (Some(r), false) => base.with_added(word, r.clone(), bonus),
                _ => {
                    let mut words = this.without(replacing);
                    let mut w = added.clone();
                    w.voice_always = always;
                    words.push(w);
                    this.homophones(&words)
                }
            };
            let out = voice_pick(&this.parts.assets, &table, &judged.text, &judged.before, &blocked);
            region_matches(&out, judged.at, word)
        };
        if puts(self, false) {
            Takes::Yes
        } else if puts(self, true) {
            Takes::IfAlways
        } else {
            Takes::No
        }
    }
}

impl VoiceGlue {
    /// Texts as the field has them read through [simplifier] (`simplify`).
    pub fn with_simplifier(simplifier: Simplifier) -> Self {
        VoiceGlue { edits: VoiceEdits::new(simplifier), ..Self::default() }
    }

    /// As [VoiceGlue::with_simplifier], read at first use.
    pub fn simplified_by(simplify: crate::voice::edits::SimplifyText) -> Self {
        VoiceGlue { edits: VoiceEdits::simplified_by(simplify), ..Self::default() }
    }

    /// `stretches`: a talk's stretches as voice kept them; none kept where the field does not learn.
    pub fn stretches(&mut self, texts: &[Text]) {
        if !self.held.field_learns {
            return;
        }
        self.held.talks.push_back(texts.to_vec());
        while self.held.talks.iter().map(|t| t.iter().map(Vec::len).sum::<usize>()).sum::<usize>() > MAX_STRETCHES {
            self.held.talks.pop_front();
        }
    }

    /// `answered`: [im]'s answer [s] to [ev], a commit or app-taken Backspace; [predicting] 联想 showed, [inking]
    /// handwriting over the keys showed. Nothing is followed without [learning].
    #[allow(clippy::too_many_arguments)]
    fn answered<'d>(
        &mut self,
        parts: &Parts<'d>,
        im: &str,
        ev: i32,
        s: &Snapshot,
        predicting: bool,
        learning: bool,
        reading: Option<&[u16]>,
        inking: bool,
    ) {
        if self.edits.open() {
            // the engine took back text before the cursor (English's correction): not followed
            if !learning || s.delete_before > 0 {
                self.edits.clear();
            } else {
                if ev == event::BACKSPACE && !s.handled && s.commit.is_empty() {
                    self.edits.backspace();
                }
                if !s.commit.is_empty() {
                    let typed = (inking || TYPED.contains(&im)) && !predicting;
                    let mut words = Reader { held: &mut self.held, parts };
                    // handwriting's commits are read by the readings shared with what voice heard
                    self.edits.committed(&mut words, &s.commit, typed, reading.filter(|_| !inking));
                }
            }
        }
        self.release_if_closed();
    }

    /// `context`: as [Engines::context] has it.
    fn context(&mut self, c: &Context, learning: bool) {
        self.held.field_learns = learning;
        if !learning {
            self.held.talks.clear();
        }
        if self.edits.open() {
            if learning { self.edits.context(c) } else { self.edits.clear() }
        }
        self.release_if_closed();
    }

    /// `end`: stops following voice text, releasing what edits read and what was said.
    pub fn end(&mut self) {
        self.edits.clear();
        self.held.talks.clear();
        self.release_if_closed();
    }

    /// `holdsWords`: whether user words or voice tables are held for an edit.
    pub fn holds_words(&self) -> bool {
        !self.held.user_words.is_empty() || !self.held.tables.is_empty()
    }

    // window closed: release the user's words and voice's tables rather than holding them till the next window
    fn release_if_closed(&mut self) {
        if self.edits.open() {
            return;
        }
        self.held.user_words.clear();
        self.held.tables.clear();
    }
}

/// What [Engines::on_event] looks at before a key while voice text is followed.
pub(super) struct Before {
    shown: String,
    record: Option<Commit>,
    predicting: bool,
    inking: bool,
}

impl<'d> Engines<'d> {
    // `onEvent`'s look before the key: only while voice text is followed, as nothing else reads it
    pub(super) fn voice_before(&mut self, im: &str) -> Option<Before> {
        if !self.voice.edits.open() {
            return None;
        }
        // 联想 on show: picking it is no typed word
        let predicting = match self.pair_showing(im) {
            Some(s) => s.predicting,
            None => self.desk.keyboards.get(im).is_some_and(|k| k.showing().predicting),
        };
        let shown = self.shown_session(im);
        let session = self.desk.sessions.get(&shown);
        let record = session.and_then(|s| s.last_commit());
        // handwriting shown before: what this commits is handwriting's, not the input method's
        let inking = session.is_some_and(|s| s.inking());
        Some(Before { shown, record, predicting, inking })
    }

    // `onEvent`'s voice after the key: the session that typed it, shown before or after the event; one shown only
    // after may have a stale record, which readingOf takes only where it spells what went in
    pub(super) fn voice_answered(&mut self, im: &str, ev: i32, s: &Snapshot, learning: bool, before: Option<Before>) {
        let (predicting, inking) = before.as_ref().map_or((false, false), |b| (b.predicting, b.inking));
        let reading = match &before {
            Some(b) if !s.commit.is_empty() => {
                let ids = [b.shown.clone(), self.shown_session(im)];
                let record = ids.iter().find_map(|id| {
                    let r = self.desk.sessions.get(id).and_then(|x| x.last_commit());
                    r.filter(|r| Some(r) != b.record.as_ref())
                });
                reading_of(&s.commit, record.as_ref())
            }
            _ => None,
        };
        self.voice.answered(&self.parts, im, ev, s, predicting, learning, reading.as_deref(), inking);
    }

    pub(super) fn voice_context(&mut self, c: &Context, learning: bool) {
        self.voice.context(c, learning);
    }

    /// `voiceHomophones`.
    pub fn voice_homophones(&mut self, words: &[UserWord]) -> VoiceHomophones {
        voice_homophones(&self.parts.assets, words)
    }

    /// `voicePick`: [VoiceHomophones::pick] on [text] after [before], the stretches the dictionary allows.
    pub fn voice_pick(&mut self, h: &VoiceHomophones, text: &[u16], before: &[u16], blocked: &[Text]) -> Text {
        voice_pick(&self.parts.assets, h, text, before, blocked)
    }

    /// `voiceAlike`: same-sounding writings of [text] for voice to type in its place, less those the user blocked
    /// or 生僻字屏蔽 holds back.
    pub fn voice_alike(&mut self, text: &[u16]) -> Vec<Text> {
        let alike = voice_alike(&self.parts.assets, text);
        let mut lexicon = self.parts.lexicon.borrow_mut();
        alike.into_iter().filter(|t| !lexicon.withheld(t)).collect()
    }

    /// `voiceSaid`: voice's [text] of one talk with [before] the cursor (None: unread), followed as the user edits it
    /// when habits are used; [hinted] the one-time hint was already said.
    pub fn voice_said(&mut self, text: &[u16], before: Option<&[u16]>, hinted: bool) {
        self.voice.edits.hinted = hinted;
        if self.use_habits() {
            self.voice.edits.said(text, before);
        } else {
            self.voice.end();
        }
    }

    /// `voiceStretches`: none kept with habits off.
    pub fn voice_stretches(&mut self, texts: &[Text]) {
        if self.use_habits() {
            self.voice.stretches(texts);
        }
    }

    /// `voicePutIn`.
    pub fn voice_put_in(&mut self, text: &[u16]) -> Reply {
        self.voice.edits.put_in(text)
    }

    /// `voiceConfirm`.
    pub fn voice_confirm(&mut self, before: Option<&[u16]>, after: Option<&[u16]>) -> Option<Ask> {
        self.voice.edits.confirm(before, after)
    }

    /// `voiceEditsEnd`: another field, input finished.
    pub fn voice_edits_end(&mut self) {
        self.voice.end();
    }

    /// `voiceEditsHoldWords`.
    pub fn voice_edits_hold_words(&self) -> bool {
        self.voice.holds_words()
    }

    /// `userWords()`: added, learned (most typed first) and blocked, as voice reads them (not dated).
    pub fn all_user_words(&mut self) -> Vec<UserWord> {
        let mut learner = self.parts.learner.borrow_mut();
        let mut lexicon = self.parts.lexicon.borrow_mut();
        [UserWordKind::Added, UserWordKind::Learned, UserWordKind::Blocked]
            .into_iter()
            .flat_map(|kind| lexicon.user_words(kind, &mut learner))
            .collect()
    }

    /// Texts as the field has them read through [simplifier] for voice's edits (`Engines`' `simplifier`).
    pub fn set_voice_simplifier(&mut self, simplifier: Simplifier) {
        self.voice = VoiceGlue::with_simplifier(simplifier);
    }

    /// `voiceRemember`: 「记住」 tapped: [ask]'s word added (and always put in), then one this window's prompt added
    /// there taken off, one the user had added before no longer always put in; false if it does not read so.
    pub fn voice_remember(&mut self, ask: &Ask) -> bool {
        if !ask.added && !self.add_word(&lossy(&ask.word), &lossy(&ask.pinyin)) {
            return false;
        }
        let word = lossy(&ask.word);
        {
            let mut lexicon = self.parts.lexicon.borrow_mut();
            // one added before and deleted while asked: nothing to mark; one marked meanwhile on the word list is
            // marked
            if ask.always && !lexicon.set_voice_always(&word, true) && !lexicon.voice_always().contains(&word) {
                return false;
            }
            self.voice.replaced = ask.replaces.as_ref().map(|r| {
                let mut old = Replaced { by: ask.word.clone(), text: r.clone(), places: Vec::new(), always: false };
                if self.voice.edits.added_here(r) {
                    old.places = lexicon.added_places(&[], std::slice::from_ref(r));
                    old.always = lexicon.voice_always().contains(&lossy(r));
                    lexicon.un_add(r, &[]);
                } else {
                    old.always = lexicon.set_voice_always(&lossy(r), false);
                }
                old
            });
        }
        self.voice.edits.remembered(ask);
        true
    }

    /// `voiceForget`: 撤销 of [Engines::voice_remember]: off the added words, nothing forgotten; one added before the
    /// ask stays, no longer always put in; the one it took the place of is as it was.
    pub fn voice_forget(&mut self, ask: &Ask) {
        self.voice.edits.forgot(&ask.word);
        let mut lexicon = self.parts.lexicon.borrow_mut();
        if ask.always {
            lexicon.set_voice_always(&lossy(&ask.word), false);
        }
        if let Some(old) = self.voice.replaced.take_if(|r| r.by == ask.word) {
            lexicon.re_add(&old.places);
            if old.always {
                lexicon.set_voice_always(&lossy(&old.text), true);
            }
        }
        if ask.added {
            return;
        }
        lexicon.un_add(&ask.word, &[]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::u16s;

    fn t(s: &str) -> Text {
        u16s(s)
    }

    #[test]
    fn a_place_is_judged_on_the_stretch_voice_kept() {
        let talks = [vec![t("今天天气"), t("我们去徐静家")]];
        let text = t("今天天气，我们去徐静家。");
        let j = stretch_at(talks.iter(), &text, 8, 2).expect("found");
        assert_eq!(j, Judged { text: t("我们去徐静家"), at: 3, before: t("今天天气") });
        assert_eq!(stretch_at(talks.iter(), &t("别的话"), 0, 2), None);
        let c = clause_at(&text, 8, 2);
        assert_eq!(c, Judged { text: t("我们去徐静家"), at: 3, before: t("今天天气，") });
    }
}
