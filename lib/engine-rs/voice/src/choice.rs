// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What of a heard stretch is typed (`VoiceChoice`): the hypotheses reranked, the first with no blocked word standing in
//! it; if each has one, the stretch searched again with them blocked. Before that, those with a character 生僻字屏蔽
//! holds back are dropped, unless each has one. The user's words go in where the word model takes them.

use crate::blocking;
use crate::jtext::{Text, region_matches, take_last, u16s};
use crate::marks::unseamed;
use std::collections::HashMap;
use std::sync::Arc;
use youmo_engine::voice::homophones::{Span, VoiceHomophones};
use youmo_engine::voice::rerank::{self, Hypothesis};

/// Asked of the pinyin engine.
pub trait Language {
    /// Engines.wordBoundaries; none for some if it cannot say.
    fn boundaries(&mut self, texts: &[Text]) -> HashMap<Text, Vec<i32>>;
    /// Engines.logProbs; none if it cannot say.
    fn log_probs(&mut self, texts: &[Text]) -> Option<Vec<f32>>;
    /// Engines.voicePick; none if it cannot say.
    fn pick(
        &mut self,
        _homophones: &VoiceHomophones,
        _text: &[u16],
        _before: &[u16],
        _blocked: &[Text],
    ) -> Option<Text> {
        None
    }
    /// Engines.voiceStretches: a talk's stretches as kept, for 记住 to judge a word where voice did.
    fn stretches(&mut self, _texts: &[Text]) {}
    /// Engines.voiceAlike: other writings that sound as [text] does.
    fn alike(&mut self, _text: &[u16]) -> Vec<Text> {
        Vec::new()
    }
}

/// [scores] none for some; [text] the best as it writes it, the one hypothesis if it gives none.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub nbest: Vec<Text>,
    pub scores: Vec<f32>,
    pub text: Text,
}

/// [search_blocked] hears the stretch again with [blocked] blocked in the search.
pub fn choose(
    heard: &Heard,
    blocked: &[Text],
    language: &mut dyn Language,
    held: &dyn Fn(&[u16]) -> bool,
    search_blocked: impl FnOnce() -> Heard,
) -> Text {
    let mut all: Vec<Hypothesis> = heard
        .nbest
        .iter()
        .enumerate()
        .map(|(i, t)| Hypothesis { text: t.clone(), score: heard.scores.get(i).copied().unwrap_or(0.0) })
        .collect();
    if all.is_empty() {
        all.push(Hypothesis { text: heard.text.clone(), score: 0.0 });
    }
    let hypotheses = rerank::distinct(&all);
    // the best first, the rest as the recognizer has them
    let candidates = rerank::candidates(&hypotheses);
    let best_at = if candidates.len() < 2 {
        0
    } else {
        let bares: Vec<Text> = candidates.iter().map(|h| rerank::bare(&h.text)).collect();
        let lp = language.log_probs(&bares);
        let best = rerank::best(&candidates, lp.as_deref());
        // the same object among the hypotheses: distinct texts, so the text tells it
        hypotheses.iter().position(|h| h.text == best.text).expect("a candidate is a hypothesis")
    };
    // held back whether or not the user blocked anything
    let mut texts = vec![hypotheses[best_at].text.clone()];
    texts.extend(hypotheses.iter().enumerate().filter(|(i, _)| *i != best_at).map(|(_, h)| h.text.clone()));
    let texts = unheld(texts, held);
    if blocked.is_empty() {
        return texts[0].clone();
    }
    if let Some(t) = first_unblocked(&texts, blocked, language, None, false) {
        return t;
    }
    let again = search_blocked();
    let nbest = unheld(if again.nbest.is_empty() { vec![again.text.clone()] } else { again.nbest.clone() }, held);
    let first = if held(&again.text) { nbest[0].clone() } else { again.text.clone() };
    // the search blocks a word as the model spells it: one written in other tokens, with letters (A股) or too long for
    // it can still win, and is taken out as Fun-ASR's is
    first_unblocked(&nbest, blocked, language, Some(&first), true).unwrap_or_else(|| {
        let text = blocking::typed(&first);
        let boundaries = language.boundaries(std::slice::from_ref(&text)).remove(&text);
        blocking::deleted(&first, &blocking::standing(&first, blocked, boundaries.as_deref()))
    })
}

// the first alone if each has
fn unheld(texts: Vec<Text>, held: &dyn Fn(&[u16]) -> bool) -> Vec<Text> {
    let kept: Vec<Text> = texts.iter().filter(|t| !held(t)).cloned().collect();
    if kept.is_empty() { texts.into_iter().take(1).collect() } else { kept }
}

// VoiceBlocking.pick, [last] as there; only the splits it reads asked for
fn first_unblocked(
    nbest: &[Text],
    blocked: &[Text],
    language: &mut dyn Language,
    first: Option<&Text>,
    last: bool,
) -> Option<Text> {
    let first = first.unwrap_or(&nbest[0]);
    if blocking::suspects(nbest, blocked).is_empty() {
        return Some(first.clone());
    }
    // below the first, short of the last search, one with a blocked word at all is not taken: its split unread
    let split = blocking::suspects(if last { nbest } else { &nbest[..1] }, blocked);
    let boundaries = if split.is_empty() { HashMap::new() } else { language.boundaries(&split) };
    blocking::pick(nbest, blocked, &boundaries, last).map(|i| if i == 0 { first.clone() } else { nbest[i].clone() })
}

/// [text], a stretch [choose] chose, with the user's words put in where the word model after [before] takes them; as
/// it is if none reads alike or the engine cannot say.
pub fn pick(
    text: &[u16],
    before: &[u16],
    homophones: &VoiceHomophones,
    blocked: &[Text],
    language: &mut dyn Language,
) -> Text {
    if homophones.candidates(text).is_empty() {
        return text.to_vec();
    }
    language.pick(homophones, text, before, blocked).unwrap_or_else(|| text.to_vec())
}

/// Into [into], the words of [homophones] [said] has where [text] has what voice heard.
pub fn put_in(homophones: &VoiceHomophones, text: &[u16], said: &[u16], into: &mut Vec<Text>) {
    if said == text {
        return;
    }
    for span in homophones.candidates(text) {
        let word = &homophones.word(&span).text;
        if region_matches(said, span.from(), word, word.len()) && !region_matches(text, span.from(), word, word.len()) {
            add(into, word);
        }
    }
}

// a LinkedHashSet's add
fn add(into: &mut Vec<Text>, word: &[u16]) {
    if !into.iter().any(|w| w == word) {
        into.push(word.to_vec());
    }
}

/// The words [text] has as they are, as a recognizer told of them writes them (`VoiceHomophones.writtenIn`).
pub fn written_in(homophones: &VoiceHomophones, text: &[u16]) -> Vec<Text> {
    if text.len() < 2 {
        return Vec::new();
    }
    homophones.words().iter().filter(|w| crate::jtext::contains(text, &w.text)).map(|w| w.text.clone()).collect()
}

/// One talk's user words: each closed stretch chosen after the one kept before it, what shows meanwhile ([Live]), the
/// stretches kept for 记住's judging.
pub struct Talk {
    homophones: Arc<VoiceHomophones>,
    blocked: Vec<Text>,
    live: Live,
    before: Text,
    /// The words put in, closed or shown, for the polish to keep.
    pub put_in: Vec<Text>,
    /// Words Fun-ASR's prompt may tell of, each kept too where a stretch has it as written.
    told: Option<Arc<VoiceHomophones>>,
    /// As kept, none empty.
    pub stretches: Vec<Text>,
}

impl Talk {
    pub fn new(homophones: Arc<VoiceHomophones>, blocked: Vec<Text>, told: Option<Arc<VoiceHomophones>>) -> Self {
        Talk {
            live: Live::new(homophones.clone(), blocked.clone()),
            homophones,
            blocked,
            before: Text::new(),
            put_in: Vec::new(),
            told,
            stretches: Vec::new(),
        }
    }

    pub fn chosen(&mut self, text: &[u16], language: &mut dyn Language) -> Text {
        let out = pick(text, &self.before, &self.homophones, &self.blocked, language);
        put_in(&self.homophones, text, &out, &mut self.put_in);
        if let Some(words) = &self.told {
            for w in written_in(words, &out) {
                add(&mut self.put_in, &w);
            }
        }
        out
    }

    pub fn shows(&mut self, text: &[u16]) -> Text {
        self.live.pick(text, &self.before, &mut self.put_in)
    }

    /// The live pick asks the engine on the side: [Talk::ask_step] until it says done, each show shown.
    pub fn launched(&mut self) -> bool {
        std::mem::take(&mut self.live.launched)
    }

    pub fn ask_step(&mut self, language: &mut dyn Language) -> Ask {
        self.live.ask_step(language, &mut self.put_in)
    }

    /// A stretch closed as it is typed: the next one's before; what showed of it no longer updated.
    pub fn kept(&mut self, text: &[u16]) {
        self.live.closed();
        // as typed: the field never has the seam's mark
        let typed = unseamed(text);
        if typed.is_empty() {
            return;
        }
        self.before = typed.clone();
        self.stretches.push(typed);
    }

    /// Nothing asked from here, no answer shown; what is known still shows.
    pub fn stop(&mut self) {
        self.live.stop();
    }
}

/// One step of the live pick's ask on the side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// No more to ask.
    Done,
    /// Asked; nothing to show.
    Asked,
    Show(Text),
}

/// [pick] for what shows while a stretch is said, shown before the engine answers: each place a word may go is answered
/// once for the same few characters around it and the word, in a talk; the engine is asked after (the owner's
/// [Live::ask_step], which waits for it), one ask at a time, the latest text only, and its answer shown if that text is
/// still what shows. Once the engine could not say, none asked.
pub struct Live {
    homophones: Arc<VoiceHomophones>,
    blocked: Vec<Text>,
    silent: bool,
    stopped: bool,
    answers: HashMap<Text, bool>,
    // the stretch's last answer at a place, shown till its own comes: the word does not come and go as it grows
    last_at: HashMap<(usize, Text), bool>,
    current: Option<(Text, Text)>,
    wanted: Option<(Text, Text)>,
    asking: bool,
    /// An ask was launched: the owner runs [Live::ask_step] later, on its one thread.
    pub launched: bool,
}

// about two words each side
const CONTEXT: usize = 4;

impl Live {
    pub fn new(homophones: Arc<VoiceHomophones>, blocked: Vec<Text>) -> Self {
        Live {
            homophones,
            blocked,
            silent: false,
            stopped: false,
            answers: HashMap::new(),
            last_at: HashMap::new(),
            current: None,
            wanted: None,
            asking: false,
            launched: false,
        }
    }

    pub fn pick(&mut self, text: &[u16], before: &[u16], put_in: &mut Vec<Text>) -> Text {
        self.current = None;
        let spans = self.homophones.candidates(text);
        if spans.is_empty() {
            return text.to_vec();
        }
        let mut out = text.to_vec();
        let mut put: Vec<&Span> = Vec::new();
        let mut unknown = false;
        for span in &spans {
            let word = &self.homophones.word(span).text;
            let known = self.answers.get(&key(text, before, span, word)).copied();
            if known.is_none() {
                unknown = true;
            }
            let shown = known.or_else(|| self.last_at.get(&(span.from(), word.clone())).copied());
            if shown == Some(true) && !put.iter().any(|p| p.from() < span.to() && span.from() < p.to()) {
                out[span.from()..span.from() + word.len()].copy_from_slice(word);
                put.push(span);
                add(put_in, word);
            }
        }
        // stopped or silent, what is known still shows: a word put in does not go back to what was heard
        if unknown && !self.silent && !self.stopped {
            self.current = Some((text.to_vec(), before.to_vec()));
            self.wanted = Some((text.to_vec(), before.to_vec()));
            if !self.asking {
                self.asking = true;
                self.launched = true;
            }
        }
        out
    }

    pub fn closed(&mut self) {
        self.current = None;
        self.wanted = None;
        self.last_at.clear();
    }

    pub fn stop(&mut self) {
        self.stopped = true;
        self.current = None;
        self.wanted = None;
    }

    pub fn ask_step(&mut self, language: &mut dyn Language, put_in: &mut Vec<Text>) -> Ask {
        let next = if self.stopped { None } else { self.wanted.take() };
        let Some((text, before)) = next else {
            self.asking = false;
            return Ask::Done;
        };
        let Some(said) = language.pick(&self.homophones, &text, &before, &self.blocked) else {
            self.silent = true;
            self.asking = false;
            return Ask::Done;
        };
        let is_current = self.current.as_ref().is_some_and(|(t, b)| *t == text && *b == before);
        for span in self.homophones.candidates(&text) {
            let word = self.homophones.word(&span).text.clone();
            let put = region_matches(&said, span.from(), &word, word.len());
            self.answers.insert(key(&text, &before, &span, &word), put);
            if is_current {
                self.last_at.insert((span.from(), word), put);
            }
        }
        if !self.stopped && is_current {
            self::put_in(&self.homophones, &text, &said, put_in);
            return Ask::Show(said);
        }
        Ask::Asked
    }
}

// the word model reads a place by what is around it: the same characters about it, the same answer
fn key(text: &[u16], before: &[u16], span: &Span, word: &[u16]) -> Text {
    let tail = take_last(before, CONTEXT);
    let all = [tail, text].concat();
    let from = (tail.len() + span.from()).saturating_sub(CONTEXT);
    let to = all.len().min(tail.len() + span.to() + CONTEXT);
    let mut out = all[from..to].to_vec();
    out.push(0);
    out.extend(u16s(&(span.from() + tail.len() - from).to_string()));
    out.push(0);
    out.extend_from_slice(word);
    out
}
