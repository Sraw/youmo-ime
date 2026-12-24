// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::field_journal::Record;
use super::nine_keys::NineKeys;
use super::retype::{Match, Matcher, Retype};
use super::{Cand, Context, FieldJournal, PressedKeys, prediction_order};
use crate::data::NO_WORD;
use crate::learn::commit_rows::{self, Pick, Shown};
use crate::learn::habits::Simplify;
use crate::learn::record::kinds;
use crate::learn::{Code, Commit, Habits, LastWord, LearnTo, Row, Word, Words};
use crate::pinyin::{NineKeyLetters, PinyinSegmenter, Segmenter, SyllableGraph, syllables};
use crate::text::{Text, u16s};
use crate::user::{Entry, UserModel};
use std::collections::BTreeMap;
use std::sync::Arc;

/// [Env::segment]'s type.
pub type SegmentWith<'e> = &'e dyn Fn(&[u16]) -> SyllableGraph;

/// What the recorder asks of its session per call; the Kotlin one is handed these once.
pub struct Env<'e, 'd> {
    /// Where a word comes from ([UserModel::origin]).
    pub user: Option<&'e UserModel<'d>>,
    /// In the dictionary or added by hand.
    pub is_word: &'e dyn Fn(&[u16]) -> bool,
    /// Added by hand: one word wherever [split] cuts it.
    pub is_added: &'e dyn Fn(&[u16]) -> bool,
    /// The model's word split (`TextWords.boundaries`).
    pub split: &'e dyn Fn(&[u16]) -> Vec<usize>,
    /// The session's segmenter, to match a retyped commit.
    pub segment: Option<SegmentWith<'e>>,
}

/// `CommitRecorder`: what a pinyin session writes to the learning record besides its model: the keys [pressed]
/// for its input under its kind (连按 letters under theirs, glides as full pinyin), after the word before.
pub struct CommitRecorder {
    pub habits: Arc<dyn Habits>,
    kind: Text,
    /// `takeLayout`: where a bar-taken syllable is kept; empty where the keys have no bar.
    pub take_layout: Text,
    multi_tap_kind: Option<Text>,
    simplify: Simplify,
    pub pressed: PressedKeys,
    journal: FieldJournal,
    recorded: Option<Commit>,
    typed_again: Option<Match>,
    /// `lastRecorded`.
    pub last_recorded: Option<Commit>,
    /// The field cleared itself: no word before the next commit.
    pub cleared: bool,
    /// The text before the cursor as far as kept: the app's, then commits after it.
    pub text: Text,
    /// `firstAtTake`: the first candidate shown when a syllable was first taken.
    pub first_at_take: Option<Text>,
}

impl CommitRecorder {
    pub fn new(to: &LearnTo, letters: Option<&NineKeyLetters>) -> Self {
        let layout = letters.map(|l| u16s(&l.tag()));
        // grouped keys apart from the nine keys' (qk:, not t9:); 注音九键's 连按 is under zy:, never t9m:
        let grouped = layout.is_some() && (letters.is_some_and(|l| l.is_grouped) || kinds::is_zhuyin(&to.kind));
        let kind = match &layout {
            None => to.kind.clone(),
            Some(_) if kinds::is_zhuyin(&to.kind) => to.kind.clone(),
            Some(l) if !grouped => kinds::nine_keys(l),
            Some(l) if kinds::is_shuangpin(&to.kind) => {
                let at = to.kind.iter().position(|&c| c == b':' as u16).map_or(to.kind.len(), |i| i + 1);
                kinds::shuangpin_keys(&to.kind[at..], l)
            }
            Some(l) => kinds::keys(l),
        };
        let take_layout = layout.as_ref().map(|l| kinds::take_layout(&kind, l)).unwrap_or_default();
        let multi_tap_kind = layout.as_ref().filter(|_| !grouped).map(|l| kinds::nine_keys_multi_tap(l));
        CommitRecorder {
            habits: to.habits.clone(),
            kind,
            take_layout,
            multi_tap_kind,
            simplify: to.simplify.clone(),
            pressed: PressedKeys::default(),
            journal: FieldJournal::default(),
            recorded: None,
            typed_again: None,
            last_recorded: None,
            cleared: false,
            text: Text::new(),
            first_at_take: None,
        }
    }

    /// What is taken off the bar over keys that are letters (乱序17's) is counted beside a grouped keyboard's; the
    /// words stay under their own kind.
    pub fn taking_on(mut self, letters: &NineKeyLetters) -> Self {
        let tag = u16s(&letters.tag());
        let at = self.kind.iter().position(|&c| c == b':' as u16).map_or(self.kind.len(), |i| i + 1);
        self.take_layout = kinds::take_layout(&kinds::shuangpin_keys(&self.kind[at..], &tag), &tag);
        self
    }

    fn with_record<T>(&mut self, f: impl FnOnce(&mut FieldJournal, &Record) -> T) -> T {
        let simplify = self.simplify.clone();
        let habits = self.habits.clone();
        let r = Record { habits: habits.as_ref(), simplify: &*simplify };
        f(&mut self.journal, &r)
    }

    pub fn settle(&mut self) {
        self.with_record(|j, r| j.settle(r));
    }

    pub fn backspace(&mut self) {
        self.with_record(|j, r| j.backspace(r));
    }

    pub fn unverify(&mut self) {
        self.journal.unverify();
    }

    pub fn passed_on(&mut self) {
        self.with_record(|j, r| j.passed_on(r));
    }

    pub fn told(&mut self, c: &Context, learning: bool) {
        self.with_record(|j, r| j.told(r, c, learning));
    }

    pub fn followed(&mut self, text: &[u16], learning: bool) {
        self.with_record(|j, r| j.followed(r, text, learning, None));
    }

    pub fn own_context(&mut self, before: &[u16]) {
        self.with_record(|j, r| j.own_context(r, before));
    }

    pub fn learns(&self) -> bool {
        self.habits.learns()
    }

    pub fn forget(&self, text: &[u16]) {
        if self.learns() {
            self.habits.forget(text);
        }
    }

    pub fn forget_phrase(&self, text: &[u16]) {
        if self.learns() {
            self.habits.forget_phrase(text);
        }
    }

    /// `code`: a glide's words as full pinyin; 连按 letters under their kind; else the keys pressed.
    pub fn code(&self, from: usize, to: usize, words: &[Word], slips: &BTreeMap<usize, u16>) -> Code {
        if self.pressed.glided(from, to) {
            let keys = words.iter().flat_map(|w| w.reading.iter().copied()).filter(|&c| c != b' ' as u16).collect();
            return Code::new(u16s(kinds::FULL), keys);
        }
        match &self.multi_tap_kind {
            Some(k) if self.pressed.multi_tap(from, to) => Code::new(k.clone(), self.pressed.keys(from, to, slips)),
            _ => Code::new(self.kind.clone(), self.pressed.keys(from, to, slips)),
        }
    }

    /// `followText`: the app's text before the cursor, which the next commit follows.
    pub fn follow_text(&mut self, text: &[u16], cleared: bool, learning: bool) {
        self.cleared = cleared;
        self.text = if learning { super::pinyin_session::recent_tail(text) } else { Text::new() };
    }

    /// What a word to come may be learned after: of a cleared field nothing, nor the end of its text as the start of a
    /// word that a commit goes on with.
    pub fn learnable_text(&self) -> Text {
        if self.cleared { Text::new() } else { self.text.clone() }
    }

    /// `committed`: what the next commit follows.
    pub fn committed(&mut self, text: &[u16], learning: bool) {
        self.text = if learning {
            let mut all = self.learnable_text();
            all.extend_from_slice(text);
            super::pinyin_session::recent_tail(&all)
        } else {
            Text::new()
        };
        self.cleared = false;
        let recorded = self.recorded.take();
        let again = self.typed_again.take();
        self.with_record(|j, r| j.committed(r, text, recorded.clone(), learning, again.as_ref()));
        self.last_recorded = recorded;
    }

    /// `prev`: the word the next commit follows.
    pub fn prev(&self, env: &Env) -> Text {
        if self.cleared {
            return Text::new();
        }
        let habits = self.habits.clone();
        let h2 = habits.clone();
        let simplify = self.simplify.clone();
        LastWord::new(|t: &[u16]| (env.is_word)(t) || habits.is_word(t))
            .simplify(move |t: &[u16]| simplify(t))
            .split(|t: &[u16]| (env.split)(t))
            .is_mine(move |t: &[u16]| (env.is_added)(t) || h2.is_word(t))
            .of(&self.text)
    }

    /// `textBefore`: simplified, as the record keeps text.
    pub fn text_before(&self) -> Text {
        (self.simplify)(&self.learnable_text())
    }

    /// `commit`: the picks written as one commit, retyping what was deleted just before.
    pub fn commit(&mut self, env: &Env, picks: &[Pick], nine_keys: Option<&NineKeys>) {
        if !self.learns() {
            return;
        }
        let takes = if self.take_layout.is_empty() {
            Vec::new()
        } else {
            nine_keys.map(|n| n.takes(&self.take_layout, &self.pressed)).unwrap_or_default()
        };
        let prev = self.prev(env);
        // a slipped key is learned as the key meant, so the code stays as it reads
        let mut slips = BTreeMap::new();
        for p in picks {
            slips.extend(p.slips.iter().map(|(&k, &v)| (k, v)));
        }
        let origin = |w: &Words| origin(env, w);
        let rows = commit_rows::build(&prev, picks, &|from, to, words| self.code(from, to, words, &slips), &origin);
        // commits deleted whole just before and retyped by this one: corrected to it
        let deleted = self.with_record(|j, r| j.pending(r));
        let again = if deleted.is_empty() {
            None
        } else {
            let kind = self.kind.clone();
            let matcher_of = |row: &Row| -> Option<Matcher<'static>> {
                let segment = env.segment?;
                if row.code.kind == kind {
                    Some(Retype::by_reading(segment(&row.code.keys)))
                } else if row.code.kind == u16s(kinds::FULL) {
                    Some(Retype::by_reading(PinyinSegmenter::new().segment_touched(&row.code.keys, None, None)))
                } else {
                    None
                }
            };
            Some(Retype::matched(&deleted, &prev, &Retype::syllables(&prev, picks), &rows, &matcher_of, &origin))
        };
        let mut all = rows;
        if let Some(a) = &again {
            all.extend(a.rows.iter().cloned());
        }
        self.typed_again = again;
        self.recorded = self.habits.record(all, &takes);
    }

    /// `taking`: notes the first candidate shown before a syllable is taken.
    pub fn taking(&mut self, nine_keys: &NineKeys, candidates: &[Cand], rest: usize, aside: &dyn Fn(&Cand) -> bool) {
        if !nine_keys.any_taken() {
            self.first_at_take = first_shown(candidates, rest, aside).map(|c| u16s(&c.text));
        }
    }

    /// `pin`: pins [text] first, or unpins, under the code [at] computes.
    pub fn pin(&self, text: &[u16], on: bool, at: impl FnOnce() -> (Code, Option<Vec<Entry>>)) {
        if !self.learns() {
            return;
        }
        let (code, entries) = at();
        let reading = Words::new(entries.map(|e| words(&e)).unwrap_or_default()).reading;
        self.habits.pin(&code, text, &reading, on);
    }

    /// 往后排 [text] under the code [at] computes, or puts it back, as [pin](Self::pin).
    pub fn demote(&self, text: &[u16], on: bool, at: impl FnOnce() -> (Code, Option<Vec<Entry>>)) {
        if !self.learns() {
            return;
        }
        let (code, entries) = at();
        let reading = Words::new(entries.map(|e| words(&e)).unwrap_or_default()).reading;
        self.habits.demote(&code, text, &reading, on);
    }

    /// `prediction`: a 联想 pick after [after]; [first] the one shown first, [continued] a whole phrase's rest.
    pub fn prediction(&mut self, text: &[u16], after: &[u16], first: &[u16], continued: &[u16]) {
        // after nothing, no whole phrase either
        if !self.learns() || after.is_empty() {
            return;
        }
        let row = prediction_order::row(text, after, first);
        self.recorded = if continued.is_empty() {
            self.habits.record(vec![row], &[])
        } else {
            self.habits.record_continued(vec![row], continued)
        };
    }

    /// `heldBack`: a glide alternative committed though the session held it back: as a pick from [first].
    pub fn held_back(&mut self, env: &Env, word: Word, first: &[u16]) {
        if !self.learns() {
            return;
        }
        let words = Words::new(vec![word.clone()]);
        let code = Code::new(u16s(kinds::FULL), word.reading.iter().copied().filter(|&c| c != b' ' as u16).collect());
        let corrected = if first != word.text.as_slice() { Row::CORRECTED } else { 0 };
        let origin = origin(env, &words);
        let row = Row {
            flags: Row::PICK | Row::WHOLE | corrected,
            code,
            prev: self.prev(env),
            words,
            how: b'B' as u16,
            origin,
            shown: first.to_vec(),
        };
        let record = self.habits.record(vec![row], &[]);
        // committed by the glide, which the session hears as context next: journaled here as a commit
        self.with_record(|j, r| j.own(r, &word.text, record));
    }

    /// `pick`: [c] picked from [candidates] as learning takes it; [stood]: one's words as they stood before a syllable
    /// was changed alone, None with none so.
    pub fn pick(
        &self,
        c: &Cand,
        from: usize,
        rest: usize,
        words: Option<Vec<Word>>,
        candidates: &[Cand],
        aside: &dyn Fn(&Cand) -> bool,
        text: &dyn Fn(i32) -> Text,
        stood: &dyn Fn(&Cand) -> Option<Vec<Text>>,
        taken: bool,
        first_piece: bool,
        own: bool,
        slips: BTreeMap<usize, u16>,
        in_parts: bool,
    ) -> Option<Pick> {
        if !self.learns() {
            return None;
        }
        let ends = if words.is_some() { c.ends.iter().map(|e| from + e).collect() } else { vec![from + c.end] };
        let first = first_shown(candidates, rest, aside);
        let how = if taken {
            b'H'
        } else if c.end < rest {
            b'C'
        } else if first.is_some_and(|f| std::rc::Rc::ptr_eq(f, c)) {
            // the first of the words shown: a pinned phrase or emoji before it is none
            b'A'
        } else {
            b'B'
        } as u16;
        let over = first_shown(candidates, c.end, aside);
        let reference: Text = if let Some(words) = over.and_then(stood) {
            words.concat()
        } else if taken && first_piece {
            let t = self.first_at_take.clone().unwrap_or_default();
            t[..t.len().min(c.text.encode_utf16().count())].to_vec()
        } else {
            over.map(|s| u16s(&s.text)).unwrap_or_default()
        };
        let shown = first.filter(|s| in_parts || !s.words.contains(&NO_WORD)).map(|s| Shown {
            from,
            texts: stood(s)
                .unwrap_or_else(|| s.words.iter().map(|&w| if w == NO_WORD { Text::new() } else { text(w) }).collect()),
            ends: s.ends.iter().map(|e| from + e).collect(),
        });
        Some(Pick {
            from,
            words: words.unwrap_or_else(|| vec![Word::new(u16s(&c.text), Text::new())]),
            ends,
            how,
            reference,
            shown,
            own,
            slips,
            in_parts,
        })
    }

    pub fn clear(&mut self) {
        self.pressed.clear();
        self.first_at_take = None;
    }
}

/// `origin`: dictionary or user dictionary, added by hand, or neither.
pub fn origin(env: &Env, words: &Words) -> i32 {
    let ids: Vec<i32> = words
        .reading
        .split(|&c| c == b' ' as u16)
        .filter(|p| !p.is_empty())
        .map(|p| syllables().id(&String::from_utf16_lossy(p)))
        .collect();
    let known = if ids.is_empty() || ids.iter().any(|&s| s < 0) {
        None
    } else {
        env.user.map(|u| u.origin(&Entry::new(words.text.clone(), ids)))
    };
    known.unwrap_or(if (env.is_word)(&words.text) { Row::DICTIONARY } else { Row::NONE })
}

/// `firstShown`: the first of [candidates] ending [end] places on, not one [aside].
pub fn first_shown<'c>(candidates: &'c [Cand], end: usize, aside: &dyn Fn(&Cand) -> bool) -> Option<&'c Cand> {
    candidates.iter().find(|c| c.end == end && !aside(c))
}

/// `words`: syllables space-separated.
pub fn words(entries: &[Entry]) -> Vec<Word> {
    entries.iter().map(|e| Word::new(e.text.clone(), e.spelled())).collect()
}

/// `withoutLast`: [text] without its last code point.
pub fn without_last(text: &[u16]) -> Text {
    let n = text.len();
    if n == 0 {
        return Text::new();
    }
    let drop = if n >= 2 && (0xDC00..0xE000).contains(&text[n - 1]) && (0xD800..0xDC00).contains(&text[n - 2]) {
        2
    } else {
        1
    };
    text[..n - drop].to_vec()
}
