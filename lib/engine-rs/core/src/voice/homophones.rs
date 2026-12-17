// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's words read the same, tones and all, as stretches of what voice heard (`VoiceHomophones.kt`): where one
//! may go in ([VoiceHomophones::candidates], [allowed]) and whether it does ([VoiceHomophones::pick]). Not where it is
//! a word of theirs, holds a dictionary word read otherwise, or is covered by a longer dictionary word or crosses a
//! common one. BMP words of two characters or more; the text keeps its length.

use super::{index_of, is_han};
use crate::data::PinyinData;
use crate::phrase::java_compare;
use crate::pinyin::{Fuzzy, split, syllables};
use crate::runtime::{UserWord, UserWordKind};
use crate::text::Text;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

/// `LEARNED_MIN`: a learned word's count past which it takes part.
pub const LEARNED_MIN: f32 = 3.0;
/// `ADDED_BONUS`: added by hand or with 「记住」.
pub const ADDED_BONUS: f32 = 1.5;
/// `LEARNED_BONUS`: learned by typing.
pub const LEARNED_BONUS: f32 = 1.0;
/// `ALWAYS`: 「总是换」, the model not asked.
pub const ALWAYS: f32 = f32::INFINITY;
/// `MAX_CHOICES`: ways of writing one text scored at most.
pub const MAX_CHOICES: usize = 16;
/// `TONE_STRIDE`: what [reading] multiplies a syllable's id by, for its tone below.
pub const TONE_STRIDE: i32 = 8;

/// `PROMPT_WORDS`: words in Fun-ASR's hotword prompt at most: more lists more wrong ones, and each costs prefill.
pub const PROMPT_WORDS: usize = 5;

/// `PROMPT_FUZZY`: what speech blurs, the accents' and not the keyboard's slips.
const PROMPT_FUZZY: [Fuzzy; 6] = [Fuzzy::ZZh, Fuzzy::CCh, Fuzzy::SSh, Fuzzy::LN, Fuzzy::InIng, Fuzzy::EnEng];

// a syllable and those it is blurred with: each initial and final with its partner of PROMPT_FUZZY
fn blurs(syllable: i32) -> HashSet<i32> {
    let table = syllables();
    let mut out = HashSet::from([syllable]);
    let Some((initial, fin)) = split(table.spelling(syllable)) else { return out };
    let mut initials = vec![initial];
    initials.extend(PROMPT_FUZZY.iter().filter(|f| f.on_initial()).filter_map(|f| f.partner(initial)));
    let mut finals = vec![fin];
    finals.extend(
        PROMPT_FUZZY.iter().filter(|f| !f.on_initial() && f.applies_after(initial)).filter_map(|f| f.partner(fin)),
    );
    for i in &initials {
        for f in &finals {
            let id = table.id(&format!("{i}{f}"));
            if id >= 0 {
                out.insert(id);
            }
        }
    }
    out
}

const MAX_WORD: usize = 12;

/// `reading`: a syllable's id and its tone (1–5).
pub fn reading(syllable: i32, tone: i32) -> i32 {
    syllable * TONE_STRIDE + tone
}

/// `EngineAssets.voiceReadings`: a character's readings as [reading] packs them; None for none.
pub fn char_readings(data: &PinyinData, c: u16) -> Option<Vec<i32>> {
    let of = data.char_readings.of(i32::from(c), false);
    (!of.is_empty()).then(|| of.iter().map(|r| reading(r.syllable, r.tone)).collect())
}

/// Each UTF-16 unit's [char_readings], those with any.
pub type CharTable = HashMap<u16, Vec<i32>>;

/// [CharTable] of [data]: a copy, so the homophones outlive the engine that read them.
pub fn char_table(data: &PinyinData) -> CharTable {
    let listed = &data.char_readings;
    (0..listed.characters())
        .filter_map(|i| u16::try_from(listed.code_point_at(i)).ok())
        .filter_map(|c| char_readings(data, c).map(|r| (c, r)))
        .collect()
}

/// `Word`: [bonus] what the word model's log10 odds against it are outweighed by.
#[derive(Clone, Debug)]
pub struct Word {
    pub text: Text,
    pub readings: Vec<Vec<i32>>,
    pub bonus: f32,
}

/// `Span`: [word] of [run] from [start] to [end], [at] where [run] starts in the text.
#[derive(Clone, Debug)]
pub struct Span {
    pub run: Rc<[u16]>,
    pub start: usize,
    pub end: usize,
    /// Its place in the homophones' words.
    pub word: usize,
    pub at: usize,
}

impl Span {
    /// `text`: what the span covers.
    pub fn text(&self) -> &[u16] {
        &self.run[self.start..self.end]
    }

    pub fn from(&self) -> usize {
        self.at + self.start
    }

    pub fn to(&self) -> usize {
        self.at + self.end
    }

    fn overlaps(&self, o: &Span) -> bool {
        self.from() < o.to() && o.from() < self.to()
    }
}

/// `VoiceHomophones.Dictionary`.
pub trait Dictionary {
    fn is_word(&self, text: &[u16]) -> bool;
    fn is_common(&self, text: &[u16]) -> bool;
    /// One character a reading, None if the dictionary has no such word.
    fn word_reading(&self, text: &[u16]) -> Option<Vec<i32>>;
}

/// `VoiceHomophones`.
#[derive(Clone)]
pub struct VoiceHomophones {
    words: Vec<Word>,
    // every word of the user's: never replaced, nor what is inside one
    own: HashSet<Text>,
    // each character's readings as [reading] packs them, copied once per engine: any thread, any engine's life
    chars: Option<Arc<CharTable>>,
    added: usize,
    by_first: HashMap<i32, Vec<usize>>,
}

impl VoiceHomophones {
    /// `NONE`.
    pub fn none() -> Self {
        Self::new(Vec::new(), HashSet::new(), None, 0)
    }

    /// The value as it crosses a door: [words] in order, the first [added] of them added by the user, [own] every word
    /// of the user's, [chars] each character's readings. Panics, as Kotlin's `of` throws, on [added] past the words
    /// or a word without readings.
    pub fn new(words: Vec<Word>, own: HashSet<Text>, chars: Option<Arc<CharTable>>, added: usize) -> Self {
        assert!(added <= words.len(), "added {added} of {} words", words.len());
        let mut by_first: HashMap<i32, Vec<usize>> = HashMap::new();
        for (i, w) in words.iter().enumerate() {
            for &r in &w.readings[0] {
                let list = by_first.entry(r).or_default();
                if !list.contains(&i) {
                    list.push(i);
                }
            }
        }
        VoiceHomophones { words, own, chars, added, by_first }
    }

    /// `isEmpty`.
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// The words, as Kotlin's private `words`.
    pub fn words(&self) -> &[Word] {
        &self.words
    }

    /// Every word of the user's.
    pub fn own(&self) -> &HashSet<Text> {
        &self.own
    }

    /// How many of [words](Self::words), first, the user added.
    pub fn added(&self) -> usize {
        self.added
    }

    pub fn char_table(&self) -> Option<&Arc<CharTable>> {
        self.chars.as_ref()
    }

    /// `Span.word`: the word a span may go in as.
    pub fn word(&self, span: &Span) -> &Word {
        &self.words[span.word]
    }

    fn chars(&self, c: u16) -> Option<Vec<i32>> {
        self.chars.as_ref().and_then(|t| t.get(&c).cloned())
    }

    /// `of`: [words] in `Engines.userWords`' order; [readings_of] None: takes no part.
    pub fn of(
        words: &[UserWord],
        readings_of: &dyn Fn(&UserWord) -> Option<Vec<Vec<i32>>>,
        chars: Arc<CharTable>,
    ) -> Self {
        let mine: Vec<&UserWord> =
            words.iter().filter(|w| matches!(w.kind, UserWordKind::Added | UserWordKind::Learned)).collect();
        // a table's remembered word is never put in (its code is no reading), yet is the user's own, never replaced
        let mut sorted: Vec<&UserWord> = mine.iter().copied().filter(|w| w.table.is_empty()).collect();
        sorted.sort_by(|a, b| {
            let (x, y) = (a.kind != UserWordKind::Added, b.kind != UserWordKind::Added);
            x.cmp(&y).then_with(|| java_compare(b.count, a.count))
        });
        let mut seen = HashSet::new();
        let taking: Vec<Word> = sorted
            .into_iter()
            .filter(|w| w.kind == UserWordKind::Added || w.count > LEARNED_MIN)
            .filter(|w| w.text.len() >= 2 && w.text.iter().all(|&c| is_han(c)))
            .filter(|w| seen.insert(w.text.clone()))
            .filter_map(|w| {
                let r = readings_of(w)?;
                (r.len() == w.text.len() && r.iter().all(|x| !x.is_empty())).then(|| Word {
                    text: w.text.clone(),
                    readings: r,
                    bonus: bonus_of(w),
                })
            })
            .collect();
        if taking.is_empty() {
            return Self::none();
        }
        let added: HashSet<&Text> = mine.iter().filter(|w| w.kind == UserWordKind::Added).map(|w| &w.text).collect();
        let n = taking.iter().filter(|w| added.contains(&w.text)).count();
        Self::new(taking, mine.iter().map(|w| w.text.clone()).collect(), Some(chars), n)
    }

    /// `candidates`: by where it starts, the longest word first, then as the words have them.
    pub fn candidates(&self, text: &[u16]) -> Vec<Span> {
        let mut out = Vec::new();
        if self.words.is_empty() {
            return out;
        }
        let mut i = 0;
        while i < text.len() {
            if !is_han(text[i]) {
                i += 1;
                continue;
            }
            let mut end = i;
            while end < text.len() && is_han(text[end]) {
                end += 1;
            }
            if end - i >= 2 {
                self.candidates_in(Rc::from(&text[i..end]), i, &mut out);
            }
            i = end;
        }
        out
    }

    fn candidates_in(&self, run: Rc<[u16]>, at: usize, out: &mut Vec<Span>) {
        for start in 0..run.len() - 1 {
            let Some(firsts) = self.chars(run[start]) else { continue };
            let mut found: Vec<usize> = Vec::new();
            let mut seen = HashSet::new();
            for r in firsts {
                for &w in self.by_first.get(&r).into_iter().flatten() {
                    if seen.insert(w) {
                        found.push(w);
                    }
                }
            }
            found.retain(|&w| start + self.words[w].text.len() <= run.len() && self.reads(&run, start, w));
            found.sort_by(|&a, &b| self.words[b].text.len().cmp(&self.words[a].text.len()).then(a.cmp(&b)));
            for w in found {
                let span = Span { run: run.clone(), start, end: start + self.words[w].text.len(), word: w, at };
                if !self.mine(&span) {
                    out.push(span);
                }
            }
        }
    }

    fn reads(&self, run: &[u16], start: usize, w: usize) -> bool {
        let word = &self.words[w];
        if run[start..start + word.text.len()] == *word.text {
            return false;
        }
        for k in 0..word.text.len() {
            let Some(readings) = self.chars(run[start + k]) else { return false };
            if !word.readings[k].iter().any(|r| readings.contains(r)) {
                return false;
            }
        }
        true
    }

    fn mine(&self, span: &Span) -> bool {
        if self.own.contains(span.text()) {
            return true;
        }
        for from in span.end.saturating_sub(MAX_WORD)..=span.start {
            for to in span.end..=span.run.len().min(from + MAX_WORD) {
                if to - from > span.end - span.start && self.own.contains(&span.run[from..to]) {
                    return true;
                }
            }
        }
        false
    }

    /// `alwaysOnly`: only the [ALWAYS] words, for a recognizer that is given the others to listen for.
    pub fn always_only(&self) -> Self {
        let kept: Vec<Word> = self.words.iter().filter(|w| w.bonus == ALWAYS).cloned().collect();
        if kept.len() == self.words.len() {
            return self.clone();
        }
        let added = self.words[..self.added].iter().filter(|w| w.bonus == ALWAYS).count();
        Self::new(kept, self.own.clone(), self.chars.clone(), added)
    }

    /// `promptWords`: the words Fun-ASR is told the speech may hold, at most [max]: those read like a stretch of
    /// [draft]'s Chinese with tones ignored, or with the sounds speech blurs taken as one, and not written in it
    /// already. Read alike first, then the longest, then as the words are.
    pub fn prompt_words(&self, draft: &[u16], max: usize) -> Vec<Text> {
        if self.words.is_empty() {
            return Vec::new();
        }
        let han: Text = draft.iter().copied().filter(|&c| is_han(c)).collect();
        if han.len() < 2 {
            return Vec::new();
        }
        let toneless: Vec<HashSet<i32>> = han
            .iter()
            .map(|&c| self.chars(c).map(|r| r.iter().map(|x| x / TONE_STRIDE).collect()).unwrap_or_default())
            .collect();
        let blurred: Vec<HashSet<i32>> =
            toneless.iter().map(|set| set.iter().flat_map(|&s| blurs(s)).collect()).collect();
        let sounds: Vec<Vec<HashSet<i32>>> = self
            .words
            .iter()
            .map(|w| w.readings.iter().map(|r| r.iter().map(|x| x / TONE_STRIDE).collect()).collect())
            .collect();
        let mut by_first_sound: HashMap<i32, Vec<usize>> = HashMap::new();
        for (i, s) in sounds.iter().enumerate() {
            for &f in &s[0] {
                by_first_sound.entry(f).or_default().push(i);
            }
        }
        // by word: 0 read alike, 1 with the sounds blurred
        let mut hits: HashMap<usize, i32> = HashMap::new();
        let mut written: HashMap<usize, bool> = HashMap::new();
        for start in 0..han.len() - 1 {
            for first in &blurred[start] {
                for &i in by_first_sound.get(first).map(Vec::as_slice).unwrap_or(&[]) {
                    let w = &self.words[i];
                    if hits.get(&i) == Some(&0) || start + w.text.len() > han.len() {
                        continue;
                    }
                    if *written.entry(i).or_insert_with(|| index_of(&han, &w.text, 0).is_some()) {
                        continue;
                    }
                    let s = &sounds[i];
                    if (0..s.len()).all(|k| s[k].iter().any(|x| toneless[start + k].contains(x))) {
                        hits.insert(i, 0);
                    } else if (0..s.len()).all(|k| s[k].iter().any(|x| blurred[start + k].contains(x))) {
                        hits.insert(i, 1);
                    }
                }
            }
        }
        let mut found: Vec<(usize, i32)> = hits.into_iter().collect();
        found.sort_by(|a, b| {
            a.1.cmp(&b.1).then(self.words[b.0].text.len().cmp(&self.words[a.0].text.len())).then(a.0.cmp(&b.0))
        });
        found.into_iter().take(max).map(|(i, _)| self.words[i].text.clone()).collect()
    }

    /// `withAdded`: with [text] added by hand after the others added, at [bonus]; the rest not read again.
    pub fn with_added(&self, text: &[u16], readings: Vec<Vec<i32>>, bonus: f32) -> Self {
        let i = self.words.iter().position(|w| w.text == text);
        if let Some(i) = i
            && i < self.added
            && self.words[i].bonus == bonus
        {
            return self.clone();
        }
        let mut all: Vec<Word> = self.words.iter().filter(|w| w.text != text).cloned().collect();
        let before = if i.is_some_and(|i| i < self.added) { self.added - 1 } else { self.added };
        all.insert(before, Word { text: text.to_vec(), readings, bonus });
        let mut own = self.own.clone();
        own.insert(text.to_vec());
        Self::new(all, own, self.chars.clone(), before + 1)
    }

    /// `pick`: [text] with the user's words put in where the word model takes them: a way of writing it wins over
    /// [text] when its log10 probability plus each word's bonus is higher. [spans] are those [allowed]; [ALWAYS] words
    /// go in first, unasked; none that makes a [blocked] word. [log_probs] scores whole texts, the first [text] with
    /// the [ALWAYS] ones in.
    pub fn pick(
        &self,
        text: &[u16],
        spans: &[Span],
        blocked: &[Text],
        log_probs: &mut dyn FnMut(&[Text]) -> Vec<f32>,
    ) -> Text {
        let mut base = text.to_vec();
        let mut hard: Vec<&Span> = Vec::new();
        for span in spans {
            if self.word(span).bonus != ALWAYS || hard.iter().any(|h| h.overlaps(span)) {
                continue;
            }
            let mut out = base.clone();
            self.put(&mut out, span);
            if !makes_blocked(&out, &[span], blocked) {
                self.put(&mut base, span);
                hard.push(span);
            }
        }
        let first = base.clone();
        let mut free: Vec<&Span> =
            spans.iter().filter(|s| self.word(s).bonus != ALWAYS && !hard.iter().any(|h| h.overlaps(s))).collect();
        free.sort_by_key(|s| s.from());
        let mut choices: Vec<(Text, f32)> = Vec::new();
        for taken in combinations(&free) {
            let mut out = base.clone();
            for span in &taken {
                self.put(&mut out, span);
            }
            if !makes_blocked(&out, &taken, blocked) {
                let bonus: f64 = taken.iter().map(|s| f64::from(self.word(s).bonus)).sum();
                choices.push((out, bonus as f32));
            }
        }
        if choices.is_empty() {
            return first;
        }
        let mut texts = vec![first.clone()];
        texts.extend(choices.iter().map(|c| c.0.clone()));
        let lp = log_probs(&texts);
        let mut best = first;
        let mut best_score = lp[0];
        for (i, (written, bonus)) in choices.into_iter().enumerate() {
            let score = lp[i + 1] + bonus;
            if score > best_score {
                best = written;
                best_score = score;
            }
        }
        best
    }

    fn put(&self, out: &mut [u16], span: &Span) {
        let t = &self.word(span).text;
        out[span.from()..span.from() + t.len()].copy_from_slice(t);
    }
}

fn bonus_of(w: &UserWord) -> f32 {
    if w.kind == UserWordKind::Learned {
        LEARNED_BONUS
    } else if w.voice_always {
        ALWAYS
    } else {
        ADDED_BONUS
    }
}

// a word put in may join what is around it into a blocked one
fn makes_blocked(text: &[u16], taken: &[&Span], blocked: &[Text]) -> bool {
    blocked.iter().any(|b| {
        !b.is_empty()
            && taken.iter().any(|span| {
                let mut i = index_of(text, b, (span.from() + 1).saturating_sub(b.len()));
                let mut hit = false;
                while let Some(at) = i.filter(|&at| at < span.to() && !hit) {
                    hit = at + b.len() > span.from();
                    i = index_of(text, b, at + 1);
                }
                hit
            })
    })
}

/// `combinations`: of [spans] by where they start, those not overlapping, singles first, then by how many,
/// [MAX_CHOICES] at most.
pub fn combinations<'s>(spans: &[&'s Span]) -> Vec<Vec<&'s Span>> {
    fn walk<'s>(spans: &[&'s Span], from: usize, k: usize, taken: &mut Vec<&'s Span>, out: &mut Vec<Vec<&'s Span>>) {
        if taken.len() == k {
            out.push(taken.clone());
            return;
        }
        for i in from..spans.len() {
            if out.len() >= MAX_CHOICES {
                return;
            }
            if taken.last().is_some_and(|t| spans[i].from() < t.to()) {
                continue;
            }
            taken.push(spans[i]);
            walk(spans, i + 1, k, taken, out);
            taken.pop();
        }
    }
    let mut out = Vec::new();
    let mut taken = Vec::new();
    for k in 1..=spans.len() {
        let had = out.len();
        walk(spans, 0, k, &mut taken, &mut out);
        // none of k: none of more
        if out.len() == had || out.len() >= MAX_CHOICES {
            break;
        }
    }
    out
}

/// `allowed`: no dictionary word in [span] read otherwise, no longer word covering it, no common word cut by its
/// edge.
pub fn allowed(span: &Span, word: &Word, dictionary: &dyn Dictionary) -> bool {
    let text = span.text();
    // by the words in it, not each char's readings alone: 那 and 哪 share one, the word 那个 reads otherwise than 哪个
    for from in 0..text.len().saturating_sub(1) {
        for to in from + 2..=text.len() {
            let Some(read) = dictionary.word_reading(&text[from..to]) else { continue };
            if read.len() != to - from {
                return false;
            }
            for (k, &r) in read.iter().enumerate() {
                let tone = r % TONE_STRIDE;
                let ok = word.readings[from + k]
                    .iter()
                    .any(|&it| if tone == 0 { it / TONE_STRIDE == r / TONE_STRIDE } else { it == r });
                if !ok {
                    return false;
                }
            }
        }
    }
    // any word covering it (徐静 in 徐静雨), or a common one cut by its edge (和瑞 of 和瑞典)
    for from in (span.start + 1).saturating_sub(MAX_WORD)..span.end {
        for to in (from + 2).max(span.start + 1)..=span.run.len().min(from + MAX_WORD) {
            if from >= span.start && to <= span.end {
                continue;
            }
            let w = &span.run[from..to];
            let covers = from <= span.start && to >= span.end;
            if if covers { dictionary.is_word(w) } else { dictionary.is_common(w) } {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
#[path = "homophones_tests.rs"]
mod tests;
