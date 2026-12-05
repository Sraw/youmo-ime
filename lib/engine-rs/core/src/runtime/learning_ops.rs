// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The management door (`LearningOps.kt`): the user's controls over learning on the shown session, the user's words
//! and the record, made undoable by [LearningControl]. A candidate act goes through the keyboard's long-press event
//! as the host would send it; backups go to [Engines::backup].

use super::engines::Engines;
use super::im;
use super::keyboard::event;
use crate::learn::control::LearningControl;
use crate::learn::control::learning_control::{ALL, TakenBack};
use crate::learn::control::learning_op::{
    BlockScope, CandidateAct, LearningOp, LearningResult, Listed, ListedItem, Menu, MenuItem, NO_UNDO, OnCandidate,
    Overview, Why, WordKind,
};
use crate::learn::record::{Code, kinds};
use crate::learn::{LearnLog, LearnRecord};
use crate::pinyin::{NineKeyLetters, ZhuyinKeys};
use crate::session::{Offer, Offers};
use crate::text::{Text, code_point_count, lossy, u16s};
use crate::user::Entry;
use std::io;

/// What a taken-back act undoes outside the record (`inverse`): data, since the lexicon is not `Send`.
pub enum Inverse {
    None,
    /// Deleted added words back where they were, voice's 总是换 with them.
    ReAdd {
        added: Vec<(usize, Entry)>,
        always: Vec<String>,
    },
    /// Words a block listed, unlisted.
    Unblock(Vec<Entry>),
    /// Words the lexicon page removed, back: added where they were, blocked again, English's blocked again.
    Removed {
        added: Vec<(usize, Entry)>,
        always: Vec<String>,
        blocked: Vec<Entry>,
        english: Vec<Text>,
    },
}

// a page or two: enough to see where the word went
const REPORTED: i32 = 20;
// how far to look for look-alikes: past any page the menu is on
const ALIKE_SCAN: i32 = 200;

impl<'d> Engines<'d> {
    /// `Engines.learning` with the host showing texts as the engine has them: [op] in [im] (None: the settings).
    pub fn apply(&mut self, im: Option<&str>, op: &LearningOp) -> LearningResult {
        // what was said is learning data too: a clear forgets it
        if matches!(op, LearningOp::ClearRecent(_) | LearningOp::ClearLearned(_)) {
            self.voice.end();
        }
        let out = self.op(im, op);
        self.forgotten();
        out
    }

    fn op(&mut self, im: Option<&str>, op: &LearningOp) -> LearningResult {
        match op {
            LearningOp::OnCandidate(o) => im.map_or(LearningResult::Unavailable, |im| self.on_candidate(im, o)),
            LearningOp::OnPage(o) => im.map_or(LearningResult::Unavailable, |im| {
                let first = self.desk.keyboards.get(&self.shown_session(im)).map_or(0, |k| k.first());
                self.on_candidate(im, &o.at(first + o.index, None))
            }),
            LearningOp::Undo(token) => self.undo_op(im, *token),
            LearningOp::UseHabits(on) => {
                self.habits_to(*on);
                LearningResult::Done(NO_UNDO)
            }
            LearningOp::ClearRecent(span) => {
                self.cleared(|c, invalidate| Ok(c.clear_recent(*span, invalidate)?.map(LearningResult::Cleared)))
            }
            LearningOp::ClearLearned(all) => self.clear_learned(*all),
            LearningOp::Overview => self.overview(),
            LearningOp::Saving => {
                self.with_log(|l| LearningResult::Saving { saving: l.saving(), rewrites: l.takes_rewrites() })
            }
            LearningOp::ListItems(what) => LearningResult::Listed(self.with_log(|l| listed(l, *what))),
            LearningOp::RemoveItems(items) => {
                self.with_log(|l| remove(l, items));
                LearningResult::Done(NO_UNDO)
            }
            LearningOp::VoiceAlways { text, on } => {
                self.parts.lexicon.borrow_mut().set_voice_always(&lossy(text), *on);
                LearningResult::Done(NO_UNDO)
            }
            LearningOp::ResetTableOrder(im) => {
                let wubi98 = self.settings().wubi98;
                self.parts.learner.borrow_mut().reset_table_order(&lossy(im), wubi98);
                self.drop_sessions();
                LearningResult::Done(NO_UNDO)
            }
            LearningOp::RemoveWords(words) => self.remove_words_op(words),
            LearningOp::RestoreCorrection(texts) => {
                self.restore_english_correction(texts);
                LearningResult::Done(NO_UNDO)
            }
            LearningOp::Backup(b) => LearningResult::Backup(self.backup(b)),
        }
    }

    fn with_log<T>(&mut self, f: impl FnOnce(&mut LearnLog) -> T) -> T {
        let log = self.parts.learner.borrow_mut().log();
        let mut l = super::learner::locked(&log);
        f(&mut l)
    }

    // the controls lent out for [f], which may reach the learner again through a session
    fn with_control<T>(&mut self, f: impl FnOnce(&mut Self, &mut LearningControl) -> T) -> T {
        let mut control = self.parts.learner.borrow_mut().take_control();
        let out = f(self, &mut control);
        self.parts.learner.borrow_mut().put_control(control);
        out
    }

    // `cleared`: sessions remade after a clear, done or failed; backups holding what is forgotten go before the
    // rewrite and a fresh one after, even if the rewrite failed
    fn cleared(
        &mut self,
        clear: impl FnOnce(&mut LearningControl, &mut dyn FnMut(i32)) -> io::Result<Option<LearningResult>>,
    ) -> LearningResult {
        let result = self.with_control(|e, c| {
            let mut invalidate = |m: i32| e.backups_invalidate(m);
            match clear(c, &mut invalidate) {
                Ok(r) => r,
                Err(err) => {
                    (c.on_error)(err);
                    Some(LearningResult::Failed)
                }
            }
        });
        let Some(result) = result else { return LearningResult::Unavailable };
        self.drop_sessions();
        self.backups_save_if_on();
        result
    }

    fn clear_learned(&mut self, all: bool) -> LearningResult {
        let lexicon = self.parts.lexicon.clone();
        self.cleared(|c, invalidate| {
            if !c.clear_learned(all, invalidate)? {
                return Ok(None);
            }
            // the lists only once the record is cleared: a failed clear forgets nothing
            if all {
                lexicon.borrow_mut().clear_lists();
            }
            Ok(Some(LearningResult::Cleared(ALL)))
        })
    }

    // `undo`: a session that cannot reread the record is remade
    fn undo_op(&mut self, im: Option<&str>, token: i64) -> LearningResult {
        match self.with_control(|_, c| c.take_back(token)) {
            TakenBack::Done => self.inverse(token),
            TakenBack::Gone => return LearningResult::Unavailable,
            TakenBack::Failed => return LearningResult::Failed,
        }
        let rereads = im.and_then(|im| self.desk.sessions.get(&self.shown_session(im)).map(|s| s.rereads()));
        if rereads == Some(false) {
            self.drop_sessions();
        }
        LearningResult::Done(NO_UNDO)
    }

    // the undo kept for [token], run once the record took the act back
    fn inverse(&mut self, token: i64) {
        let Some((t, inverse)) = self.undo.take() else { return };
        if t != token {
            return;
        }
        let mut lexicon = self.parts.lexicon.borrow_mut();
        match inverse {
            Inverse::None => {}
            Inverse::ReAdd { added, always } => {
                lexicon.re_add(&added);
                lexicon.put_voice_always(&always, true);
            }
            Inverse::Unblock(entries) => lexicon.unblock(&entries),
            Inverse::Removed { added, always, blocked, english } => {
                lexicon.re_add(&added);
                lexicon.put_voice_always(&always, true);
                lexicon.re_block(&blocked, &mut self.parts.learner.borrow_mut());
                lexicon.english_blocks().borrow_mut().block(&english);
                drop(lexicon);
                self.drop_sessions();
            }
        }
    }

    // `removeWords`: undoable, voice's 总是换 going with a deleted word and back with it; English's blocked now
    // blocked again on undo, as written ("The" is not listed where "the" is)
    fn remove_words_op(&mut self, words: &[super::UserWord]) -> LearningResult {
        use super::UserWordKind::{Added, Blocked};
        let inverse = {
            let mut lexicon = self.parts.lexicon.borrow_mut();
            let added = lexicon.added_places(&super::queries::entries_of(words, Added));
            let always: Vec<String> = lexicon
                .voice_always()
                .into_iter()
                .filter(|t| words.iter().any(|w| w.kind == Added && w.text == u16s(t)))
                .collect();
            let now = lexicon.english_blocks().borrow().blocked();
            let english = words
                .iter()
                .filter(|w| w.kind == Blocked && w.pinyin.is_empty() && now.contains(&w.text))
                .map(|w| w.text.clone())
                .collect();
            Inverse::Removed { added, always, blocked: super::queries::entries_of(words, Blocked), english }
        };
        let token = self.with_control(|e, c| c.undoable(|| {}, || e.remove_words(words)));
        self.undo = Some((token, inverse));
        LearningResult::Done(token)
    }

    /// `acted`: [act] made undoable, its token or None where the host did nothing; if not done but [wrote], taken
    /// back at once. [inverse] is made once the act is done.
    fn acted<S>(
        &mut self,
        act: impl FnOnce(&mut Self) -> (bool, S),
        inverse: impl FnOnce(&mut Self, &S) -> Inverse,
        wrote: impl FnOnce(&S) -> bool,
    ) -> Option<i64> {
        let (token, did, state) = self.with_control(|e, c| {
            let mut out = None;
            let token = c.undoable(|| {}, || out = Some(act(e)));
            let (did, state) = out.expect("the act ran");
            (token, did, state)
        });
        let inv = inverse(self, &state);
        self.undo = Some((token, inv));
        if !did && wrote(&state) && self.with_control(|_, c| c.undo(token)) {
            self.inverse(token);
        }
        did.then_some(token)
    }

    // the act of a long press: the host's event for the shown candidate
    fn act(&mut self, im: &str, event: i32, index: i32) -> bool {
        self.press_shown(im, event, index)
    }

    fn shown_candidate(&mut self, im: &str, index: i32) -> Option<Text> {
        let name = self.shown_session(im);
        let s = self.desk.sessions.get_mut(&name)?;
        s.candidates(index, 1).into_iter().next().map(|c| c.text)
    }

    fn shown_offers(&mut self, im: &str, index: i32) -> Offers {
        let name = self.shown_session(im);
        self.desk.sessions.get_mut(&name).map_or(Offers::NONE, |s| s.offers(index))
    }

    fn shown_why(&mut self, im: &str, index: i32) -> Option<Why> {
        let name = self.shown_session(im);
        self.desk.sessions.get_mut(&name)?.why(index)
    }

    fn on_candidate(&mut self, im: &str, as_shown: &OnCandidate) -> LearningResult {
        if !self.desk.sessions.contains_key(&self.shown_session(im)) {
            return LearningResult::Unavailable;
        }
        // `engines`: the engine's text, which must match, not a look-alike
        let Some(text) = self.shown_candidate(im, as_shown.index) else { return LearningResult::Unavailable };
        if text != as_shown.text {
            return LearningResult::Unavailable;
        }
        let op = as_shown.at(as_shown.index, Some(text));
        let offers = self.shown_offers(im, op.index);
        match op.act {
            CandidateAct::Menu => LearningResult::Menu(self.menu(im, &op)),
            CandidateAct::Delete if offers.has(Offer::Forget) => self.delete_alike(im, &op),
            CandidateAct::Block if offers.has(Offer::Block) => self.block_alike(im, &op),
            CandidateAct::Delete | CandidateAct::Block => LearningResult::Unavailable,
            CandidateAct::Pin => self.event_op(im, &op, offers.has(Offer::Pin), event::PIN),
            CandidateAct::Unpin if offers.has(Offer::DeletePhrase) || offers.has(Offer::DeleteCommonWord) => {
                // a phrase file holds it, not the record: no undo
                if self.act(im, event::UNPIN, op.index) {
                    LearningResult::Done(NO_UNDO)
                } else {
                    LearningResult::Unavailable
                }
            }
            CandidateAct::Unpin => self.event_op(im, &op, offers.has(Offer::Unpin), event::UNPIN),
            CandidateAct::Demote => self.event_op(im, &op, offers.has(Offer::Demote), event::DEMOTE),
            CandidateAct::Undemote => self.event_op(im, &op, offers.has(Offer::Undemote), event::UNDEMOTE),
            CandidateAct::NoPredict => self.no_predict(im, &op),
            CandidateAct::Report => LearningResult::Text(u16s(&self.report(im))),
        }
    }

    fn event_op(&mut self, im: &str, op: &OnCandidate, offered: bool, e: i32) -> LearningResult {
        let index = op.index;
        let token = self.acted(|s| (offered && s.act(im, e, index), ()), |_, _| Inverse::None, |_| false);
        token.map_or(LearningResult::Unavailable, LearningResult::Done)
    }

    fn no_predict(&mut self, im: &str, op: &OnCandidate) -> LearningResult {
        let Some(prev) = self.prediction(im, op.index) else { return LearningResult::Unavailable };
        // a whole phrase off everywhere, filed after no word
        let whole = self.shown_why(im, op.index).map(|w| w.whole).unwrap_or_default();
        let log = self.parts.learner.borrow_mut().log();
        let text = op.text.clone();
        let token = self.with_control(|_, c| {
            c.undoable(
                || {},
                || {
                    let mut l = super::learner::locked(&log);
                    if whole.is_empty() { l.no_predict(&prev, &text, true) } else { l.no_predict(&[], &whole, true) }
                },
            )
        });
        LearningResult::Done(token)
    }

    // `prediction`: the word before a prediction at [index], where turning it off is kept
    fn prediction(&mut self, im: &str, index: i32) -> Option<Text> {
        let code = self.shown_why(im, index)?.code?;
        let habits = self.use_habits();
        (kinds::is(&code.kind, kinds::PREDICTION) && !code.keys.is_empty() && habits).then_some(code.keys)
    }

    // `alike`: with texts shown as the engine has them, the pressed one alone; the list looked at as Kotlin does
    fn alike(&mut self, im: &str, op: &OnCandidate) -> Vec<(i32, Text)> {
        let name = self.shown_session(im);
        if let Some(s) = self.desk.sessions.get_mut(&name) {
            s.candidates(0, ALIKE_SCAN);
        }
        vec![(op.index, op.text.clone())]
    }

    fn delete_alike(&mut self, im: &str, op: &OnCandidate) -> LearningResult {
        let all = self.alike(im, op);
        let whole = self.shown_why(im, op.index).map(|w| w.whole).unwrap_or_default();
        let texts: Vec<Text> = all.iter().map(|(_, t)| t.clone()).collect();
        // a whole phrase takes no word with it; look-alikes are words even when the pressed one is a phrase's rest
        let words = if whole.is_empty() { &texts[..] } else { &texts[1..] };
        let added = {
            let lexicon = self.parts.lexicon.borrow();
            let entries: Vec<Entry> = words.iter().flat_map(|t| lexicon.added_of(t)).collect();
            lexicon.added_places(&entries)
        };
        let always: Vec<String> =
            self.parts.lexicon.borrow().voice_always().into_iter().filter(|a| texts.contains(&u16s(a))).collect();
        let first = texts[0].clone();
        let token = self.acted(
            |s| {
                let done = s.act_on(im, &all, Offer::Forget, event::FORGET);
                (done.contains(&first), done)
            },
            |_, done| Inverse::ReAdd {
                added: added.into_iter().filter(|(_, e)| done.contains(&e.text)).collect(),
                always,
            },
            |done| !done.is_empty(),
        );
        token.map_or(LearningResult::Unavailable, LearningResult::Done)
    }

    fn block_alike(&mut self, im: &str, op: &OnCandidate) -> LearningResult {
        let all = self.alike(im, op);
        let texts: Vec<Text> = all.iter().map(|(_, t)| t.clone()).collect();
        let blocked_of = |e: &Self| -> Vec<Entry> {
            let lexicon = e.parts.lexicon.borrow();
            texts.iter().flat_map(|t| lexicon.blocked_of(t)).collect()
        };
        let before = blocked_of(self);
        let first = texts[0].clone();
        let token = self.acted(
            |s| {
                let done = s.act_on(im, &all, Offer::Block, event::BLOCK);
                (done.contains(&first), done)
            },
            |s, _| Inverse::Unblock(blocked_of(s).into_iter().filter(|e| !before.contains(e)).collect()),
            |done| !done.is_empty(),
        );
        token.map_or(LearningResult::Unavailable, LearningResult::Done)
    }

    // `actOn`: [event] on each still where the list had it, last first; the texts done
    fn act_on(&mut self, im: &str, words: &[(i32, Text)], offer: Offer, e: i32) -> Vec<Text> {
        let mut sorted = words.to_vec();
        sorted.sort_by_key(|w| std::cmp::Reverse(w.0));
        let mut done = Vec::new();
        for (at, t) in sorted {
            if !self.desk.sessions.contains_key(&self.shown_session(im)) {
                break;
            }
            if self.shown_candidate(im, at).as_ref() == Some(&t)
                && self.shown_offers(im, at).has(offer)
                && self.act(im, e, at)
            {
                done.push(t);
            }
        }
        done
    }

    fn menu(&mut self, im: &str, op: &OnCandidate) -> Menu {
        let offers = self.shown_offers(im, op.index);
        let why = self.shown_why(im, op.index);
        let mut items: Vec<MenuItem> = [
            (Offer::Forget, MenuItem::Delete),
            (Offer::Block, MenuItem::Block),
            (Offer::Pin, MenuItem::Pin),
            (Offer::Unpin, MenuItem::Unpin),
            (Offer::Demote, MenuItem::Demote),
            (Offer::Undemote, MenuItem::Undemote),
            (Offer::DeletePhrase, MenuItem::DeletePhrase),
            (Offer::DeleteCommonWord, MenuItem::DeleteCommonWord),
        ]
        .into_iter()
        .filter(|(o, _)| offers.has(*o))
        .map(|(_, m)| m)
        .collect();
        if self.prediction(im, op.index).is_some() {
            items.push(MenuItem::NoPredict);
        }
        let text_only = |m: &MenuItem| matches!(m, MenuItem::DeletePhrase | MenuItem::DeleteCommonWord);
        if im != im::ENGLISH && items.iter().any(|m| !text_only(m)) && why.is_some() {
            items.push(MenuItem::Why);
        }
        let under_code = im::is_table(im)
            && !why.as_ref().and_then(|w| w.code.as_ref()).is_some_and(|c| kinds::is(&c.kind, kinds::PREDICTION));
        let name = self.shown_session(im);
        let scope = self.desk.sessions.get_mut(&name).and_then(|s| s.block_scope(op.index));
        let scope = scope.unwrap_or(if under_code { BlockScope::UnderCode } else { BlockScope::Everywhere });
        Menu { text: op.text.clone(), kind: self.kind_of(im, &op.text), items, why, scope }
    }

    fn kind_of(&mut self, im: &str, text: &[u16]) -> WordKind {
        if !self.parts.lexicon.borrow().added_of(text).is_empty() {
            return WordKind::Added;
        }
        let im = u16s(self.settings().table_of(im));
        self.with_log(|l| {
            let state = l.state();
            if state.mine.contains_key(text) || state.table_words.keys().any(|k| k.0 == im && k.2 == text) {
                WordKind::Mine
            } else if !state.imports.places_of(text).is_empty() {
                WordKind::Imported
            } else {
                WordKind::Dictionary
            }
        })
    }

    // `report`: the visible candidates with tier and uses, and the keys typed; never the text before them
    fn report(&mut self, im: &str) -> String {
        let mut out = format!("youmo learning report 1\nim {im}\n");
        let name = self.shown_session(im);
        let Some(s) = self.desk.sessions.get_mut(&name) else { return out };
        let shown = s.candidates(0, REPORTED);
        let code = (0..shown.len() as i32).find_map(|i| s.why(i).and_then(|w| w.code));
        if let Some(code) = code {
            let pred = kinds::is(&code.kind, kinds::PREDICTION);
            let keys = if pred { String::new() } else { format!(" {}", shown_keys(&code)) };
            out.push_str(&format!("code {}{keys}\n", lossy(&code.kind)));
        }
        for (i, c) in shown.iter().enumerate() {
            let why = s.why(i as i32);
            // a sentence of the user's own is not pasted to the developers, only its length
            let text = if why.as_ref().is_some_and(|w| w.long) {
                format!("（长句 {} 字）", code_point_count(&c.text))
            } else {
                lossy(&c.text)
            };
            let tier = why.as_ref().and_then(|w| w.tier).map_or("?", |t| t.name());
            let uses = why.as_ref().map_or(0, |w| w.uses);
            out.push_str(&format!("{} {text} {tier} {uses}\n", i + 1));
        }
        out
    }

    fn overview(&mut self) -> LearningResult {
        let counts = self.user_word_counts();
        let habits = self.use_habits();
        let count = |k| counts.get(&k).copied().unwrap_or(0) as i32;
        let (added, blocked) = (count(super::UserWordKind::Added), count(super::UserWordKind::Blocked));
        self.with_log(|l| {
            let state = l.state();
            LearningResult::Overview(Overview {
                mine: state.mine.len() as i32,
                added,
                pinned: state.pins.len() as i32,
                blocked,
                no_predict: state.no_predict.len() as i32,
                habits,
                saving: l.saving(),
                demoted: state.demoted.values().map(|s| s.len() as i32).sum(),
            })
        })
    }
}

/// `Kinds.shownKeys`: a grouped keyboard's keys as its letters, zhuyin's as symbols and tone marks, others as stored.
fn shown_keys(code: &Code) -> String {
    if code.kind == u16s(kinds::ZHUYIN_NINE) {
        return zhuyin_shown(&code.keys, " ");
    }
    if code.kind == u16s(kinds::ZHUYIN_DACHEN) {
        return zhuyin_shown(&code.keys, "");
    }
    let Some(tag) = kinds::keys_tag(&code.kind) else { return lossy(&code.keys) };
    let keys = if code.kind.starts_with(&u16s("qk:")) {
        NineKeyLetters::filed_as(&tag)
    } else {
        [NineKeyLetters::g18(), NineKeyLetters::g14(), NineKeyLetters::nine_sp()]
            .into_iter()
            .find(|k| u16s(&k.tag()) == tag)
            .cloned()
    };
    let Some(keys) = keys else { return lossy(&code.keys) };
    let shown: Vec<String> = code
        .keys
        .iter()
        .map(|&c| {
            let letters = keys.letters(c);
            if letters.is_empty() { lossy(&[c]) } else { lossy(letters) }
        })
        .collect();
    shown.join(" ")
}

/// `ZhuyinKeys.shown`: each key as its tone mark, its group's symbols or its symbol.
fn zhuyin_shown(keys: &[u16], by: &str) -> String {
    let shown: Vec<String> = keys
        .iter()
        .map(|&c| {
            let tone = ZhuyinKeys::tone_of(c);
            let group = ZhuyinKeys::nine().letters(c);
            if tone > 0 {
                lossy(&[ZhuyinKeys::mark(tone)])
            } else if !group.is_empty() {
                lossy(group)
            } else {
                lossy(&[ZhuyinKeys::symbol_of(c).unwrap_or(c)])
            }
        })
        .collect();
    shown.join(by)
}

// `listed`: a lexicon page list, sorted as the page shows it
fn listed(l: &LearnLog, what: Listed) -> Vec<ListedItem> {
    let state = l.state();
    let item = |code: Option<Code>, prev: Text, text: Text, reading: Text, blocked: bool| ListedItem {
        code,
        prev,
        text,
        reading,
        blocked,
        demoted: false,
    };
    match what {
        Listed::Pins => {
            let mut pins: Vec<_> = state.pins.iter().collect();
            pins.sort_by(|a, b| (&a.0.kind, &a.0.keys).cmp(&(&b.0.kind, &b.0.keys)));
            pins.into_iter()
                .map(|(code, w)| item(Some(code.clone()), Text::new(), w.text.clone(), w.reading.clone(), false))
                .collect()
        }
        Listed::NoPredict => {
            let mut off: Vec<_> = state.no_predict.iter().collect();
            off.sort();
            off.into_iter().map(|(prev, text)| item(None, prev.clone(), text.clone(), Text::new(), false)).collect()
        }
        Listed::TableBlocks => {
            let mut blocks: Vec<_> = state.table_blocks.iter().collect();
            blocks.sort_by(|a, b| a.0.cmp(b.0));
            blocks
                .into_iter()
                .flat_map(|((im, code), texts)| {
                    let mut texts: Vec<&Text> = texts.iter().collect();
                    texts.sort();
                    let code = Code::new(kinds::table(im), code.clone());
                    texts.into_iter().map(move |t| item(Some(code.clone()), Text::new(), t.clone(), Text::new(), true))
                })
                .collect()
        }
        Listed::Demoted => {
            let mut codes: Vec<_> = state.demoted.iter().collect();
            codes.sort_by(|a, b| a.0.cmp(b.0));
            codes
                .into_iter()
                .flat_map(|(code, set)| {
                    let mut set: Vec<_> = set.iter().collect();
                    set.sort_by(|a, b| (&a.text, &a.reading).cmp(&(&b.text, &b.reading)));
                    set.into_iter().map(move |w| ListedItem {
                        demoted: true,
                        ..item(Some(code.clone()), Text::new(), w.text.clone(), w.reading.clone(), false)
                    })
                })
                .collect()
        }
    }
}

// `remove`: items off their lists
fn remove(l: &mut LearnLog, items: &[ListedItem]) {
    for item in items {
        match &item.code {
            None => l.no_predict(&item.prev, &item.text, false),
            Some(code) if item.blocked => {
                let (im, keys, text) = (kinds::table_of(&code.kind), code.keys.clone(), item.text.clone());
                l.event(|minute, _| LearnRecord::TableBlock { minute, im, code: keys, text, on: false });
            }
            Some(code) if item.demoted => l.demote(code, &item.text, &item.reading, false),
            Some(code) => l.pin(code, &item.text, &item.reading, false),
        }
    }
}
