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

/// The host's long press for a candidate (`act`): the engine lent back, the event, the index and the engine's text;
/// whether the host sent it. While it runs the learning controls are lent out: a learning op from inside it that acts
/// again panics there (Kotlin's nests), so the host's act sends its event and reads, and does not manage words.
pub type Act<'h, 'd> = &'h mut dyn FnMut(&mut Engines<'d>, i32, i32, &[u16]) -> bool;

/// How the host shows the engine's text (繁體), the engine lent back: the host's conversion asks its blocks again.
pub type Shown<'h, 'd> = &'h dyn Fn(&mut Engines<'d>, &[u16]) -> Text;

// what the host does for a candidate act: how it shows a text, and its long press
struct Host<'h, 'd> {
    shown: Shown<'h, 'd>,
    act: Act<'h, 'd>,
}

impl<'d> Engines<'d> {
    /// `Engines.learning` with the host showing texts as the engine has them: [op] in [im] (None: the settings).
    pub fn apply(&mut self, im: Option<&str>, op: &LearningOp) -> LearningResult {
        let pressed = im.map(str::to_string);
        let mut act = |e: &mut Engines<'d>, event: i32, index: i32, _: &[u16]| {
            pressed.as_deref().is_some_and(|im| e.press_shown(im, event, index))
        };
        self.learning_with(im, op, &|_, t: &[u16]| t.to_vec(), &mut act)
    }

    /// `Engines.learning`: [op] in [im] (None: the settings); [shown] the text as the host shows it (繁體), which
    /// the op names; [act] has the host send a long press's event for a candidate, with this engine lent back, as
    /// the host's answer to it comes through the doors again.
    pub fn learning_with(
        &mut self,
        im: Option<&str>,
        op: &LearningOp,
        shown: Shown<'_, 'd>,
        act: Act<'_, 'd>,
    ) -> LearningResult {
        // what was said is learning data too: a clear forgets it
        if matches!(op, LearningOp::ClearRecent(_) | LearningOp::ClearLearned(_)) {
            self.voice.end();
        }
        let out = self.op(im, op, &mut Host { shown, act });
        self.forgotten();
        out
    }

    fn op(&mut self, im: Option<&str>, op: &LearningOp, host: &mut Host<'_, 'd>) -> LearningResult {
        match op {
            LearningOp::OnCandidate(o) => im.map_or(LearningResult::Unavailable, |im| self.on_candidate(im, o, host)),
            LearningOp::OnPage(o) => im.map_or(LearningResult::Unavailable, |im| {
                let first = self.desk.keyboards.get(&self.shown_session(im)).map_or(0, |k| k.first());
                self.on_candidate(im, &o.at(first + o.index, None), host)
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
                let refused = self.refused() as i32;
                let read = self.parts.lexicon.borrow_mut().lists_read();
                self.with_log(|l| LearningResult::Saving {
                    saving: l.saving(),
                    // a list that did not read is read again only by an engine opened anew
                    rewrites: read && l.takes_rewrites(),
                    whole: read && l.unwritten() == 0,
                    refused,
                })
            }
            LearningOp::ListItems(what) => LearningResult::Listed(self.with_log(|l| listed(l, *what))),
            LearningOp::RemoveItems(items) => {
                let (_, kept) = self.only_kept(|e| e.with_log(|l| remove(l, items)));
                if kept { LearningResult::Done(NO_UNDO) } else { LearningResult::Failed }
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

    // the controls lent out for [f], which may reach the learner again through a session; back even if [f] panics,
    // so a host that catches it can go on
    fn with_control<T>(&mut self, f: impl FnOnce(&mut Self, &mut LearningControl) -> T) -> T {
        struct Lent<'a, 'd> {
            engines: &'a mut Engines<'d>,
            control: Option<LearningControl>,
        }
        impl Drop for Lent<'_, '_> {
            fn drop(&mut self) {
                if let Some(c) = self.control.take() {
                    self.engines.parts.learner.borrow_mut().put_control(c);
                }
            }
        }
        let control = self.parts.learner.borrow_mut().take_control();
        let mut lent = Lent { engines: self, control: Some(control) };
        let Lent { engines, control } = &mut lent;
        f(engines, control.as_mut().expect("lent"))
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
        let refused = self.refused();
        let token = self.with_control(|e, c| c.undoable(|| {}, || e.remove_words(words)));
        self.undo = Some((token, inverse));
        if self.refused() == refused {
            return LearningResult::Done(token);
        }
        // one file took its part (a list) and another refused its own (the record): taken back whole, so 没改成
        // is true of every part
        if self.with_control(|_, c| c.undo(token)) {
            self.inverse(token);
        }
        LearningResult::Failed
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
    fn act(&mut self, host: &mut Host<'_, 'd>, event: i32, index: i32, text: &[u16]) -> bool {
        (host.act)(self, event, index, text)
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

    fn on_candidate(&mut self, im: &str, as_shown: &OnCandidate, host: &mut Host<'_, 'd>) -> LearningResult {
        if !self.desk.sessions.contains_key(&self.shown_session(im)) {
            return LearningResult::Unavailable;
        }
        // `engines`: the engine's text, which must match, not a look-alike; menus are asked with the shown text
        let Some(text) = self.shown_candidate(im, as_shown.index) else { return LearningResult::Unavailable };
        let asked = matches!(as_shown.act, CandidateAct::Menu | CandidateAct::Report);
        if text != as_shown.text && !(asked && (host.shown)(self, &text) == as_shown.text) {
            return LearningResult::Unavailable;
        }
        let op = as_shown.at(as_shown.index, Some(text));
        let offers = self.shown_offers(im, op.index);
        match op.act {
            CandidateAct::Menu => LearningResult::Menu(self.menu(im, &op)),
            CandidateAct::Delete if offers.has(Offer::Forget) => self.delete_alike(im, &op, host),
            CandidateAct::Block if offers.has(Offer::Block) => self.block_alike(im, &op, host),
            CandidateAct::Delete | CandidateAct::Block => LearningResult::Unavailable,
            CandidateAct::Pin => self.event_op(&op, offers.has(Offer::Pin), event::PIN, host),
            CandidateAct::Unpin if offers.has(Offer::DeletePhrase) || offers.has(Offer::DeleteCommonWord) => {
                // a phrase file holds it, not the record: no undo
                if self.act(host, event::UNPIN, op.index, &op.text) {
                    LearningResult::Done(NO_UNDO)
                } else {
                    LearningResult::Unavailable
                }
            }
            CandidateAct::Unpin => self.event_op(&op, offers.has(Offer::Unpin), event::UNPIN, host),
            CandidateAct::Demote => self.event_op(&op, offers.has(Offer::Demote), event::DEMOTE, host),
            CandidateAct::Undemote => self.event_op(&op, offers.has(Offer::Undemote), event::UNDEMOTE, host),
            CandidateAct::NoPredict => self.no_predict(im, &op),
            CandidateAct::Report => LearningResult::Text(u16s(&self.report(im))),
        }
    }

    fn event_op(&mut self, op: &OnCandidate, offered: bool, e: i32, host: &mut Host<'_, 'd>) -> LearningResult {
        let index = op.index;
        let token = self.acted(|s| (offered && s.act(host, e, index, &op.text), ()), |_, _| Inverse::None, |_| false);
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

    // `alike`: the shown list's candidates that look like the pressed one once shown (国家 and a dictionary's own
    // 國家), so a block or delete removes it in every form; each at its index with the engine's text, pressed first
    fn alike(&mut self, im: &str, op: &OnCandidate, shown: Shown<'_, 'd>) -> Vec<(i32, Text)> {
        let pressed = (op.index, op.text.clone());
        let name = self.shown_session(im);
        let list: Vec<Text> = match self.desk.sessions.get_mut(&name) {
            Some(s) => s.candidates(0, ALIKE_SCAN).into_iter().map(|c| c.text).collect(),
            None => Vec::new(),
        };
        let as_shown = shown(self, &op.text);
        if as_shown == op.text && list.iter().all(|t| shown(self, t) == *t) {
            return vec![pressed];
        }
        let others = list
            .into_iter()
            .enumerate()
            .filter(|(i, t)| *i as i32 != op.index && *t != op.text && shown(self, t) == as_shown)
            .map(|(i, t)| (i as i32, t));
        std::iter::once(pressed).chain(others).collect()
    }

    fn delete_alike(&mut self, im: &str, op: &OnCandidate, host: &mut Host<'_, 'd>) -> LearningResult {
        let all = self.alike(im, op, host.shown);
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
                let done = s.act_on(im, &all, Offer::Forget, event::FORGET, host);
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

    fn block_alike(&mut self, im: &str, op: &OnCandidate, host: &mut Host<'_, 'd>) -> LearningResult {
        let all = self.alike(im, op, host.shown);
        let texts: Vec<Text> = all.iter().map(|(_, t)| t.clone()).collect();
        let blocked_of = |e: &Self| -> Vec<Entry> {
            let lexicon = e.parts.lexicon.borrow();
            texts.iter().flat_map(|t| lexicon.blocked_of(t)).collect()
        };
        let before = blocked_of(self);
        let first = texts[0].clone();
        let token = self.acted(
            |s| {
                let done = s.act_on(im, &all, Offer::Block, event::BLOCK, host);
                (done.contains(&first), done)
            },
            |s, _| Inverse::Unblock(blocked_of(s).into_iter().filter(|e| !before.contains(e)).collect()),
            |done| !done.is_empty(),
        );
        token.map_or(LearningResult::Unavailable, LearningResult::Done)
    }

    // `actOn`: [event] on each still where the list had it, last first; the texts done
    fn act_on(&mut self, im: &str, words: &[(i32, Text)], offer: Offer, e: i32, host: &mut Host<'_, 'd>) -> Vec<Text> {
        let mut sorted = words.to_vec();
        sorted.sort_by_key(|w| std::cmp::Reverse(w.0));
        let mut done = Vec::new();
        for (at, t) in sorted {
            if !self.desk.sessions.contains_key(&self.shown_session(im)) {
                break;
            }
            if self.shown_candidate(im, at).as_ref() == Some(&t)
                && self.shown_offers(im, at).has(offer)
                && self.act(host, e, at, &t)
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
pub fn shown_keys(code: &Code) -> String {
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

#[cfg(test)]
mod tests {
    use super::super::dump::{DumpBlobs, with_engines};
    use super::*;
    use crate::data::PinyinData;
    use std::path::PathBuf;

    pub(super) fn fixture<R>(f: impl FnOnce(&mut Engines<'_>) -> R) -> R {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity");
        let buf = std::fs::read(dir.join("fixture.data")).expect("fixture.data");
        let data = PinyinData::open(&buf, true).expect("the fixture opens");
        let blobs = DumpBlobs(Some(dir.join("engine/files")));
        with_engines(&data, &blobs, f)
    }

    // typed till the pinyin session shows at least two candidates: their texts
    fn typed(e: &mut Engines<'_>) -> Vec<Text> {
        for c in "ni".chars() {
            e.on_event(im::PINYIN, event::CHAR, c as i32, true, None);
        }
        let shown: Vec<Text> = e.candidates(im::PINYIN, 0, 10).into_iter().map(|c| c.text).collect();
        assert!(shown.len() >= 2, "{shown:?}");
        shown
    }

    // the first shown candidate the session offers to pin, and its text
    fn pinnable(e: &mut Engines<'_>, shown: &[Text]) -> (i32, Text) {
        let i = (0..shown.len() as i32).find(|&i| e.offers(im::PINYIN, i).has(Offer::Pin)).expect("one to pin");
        (i, shown[i as usize].clone())
    }

    fn pin(index: i32, text: Text) -> LearningOp {
        LearningOp::OnCandidate(OnCandidate::new(CandidateAct::Pin, index, text))
    }

    #[test]
    fn the_act_reaches_the_doors_again_with_the_engine_lent() {
        fixture(|e| {
            let shown = typed(e);
            let mut asked = Vec::new();
            let mut act = |e: &mut Engines<'_>, event: i32, index: i32, text: &[u16]| {
                // as the host answers a long press: the key through the typing door, then what follows reads
                e.on_event(im::PINYIN, event, index, true, None);
                asked.push((event, index, text.to_vec(), e.table_keyboard(im::PINYIN).is_none(), e.ink_ended()));
                true
            };
            let (i, text) = pinnable(e, &shown);
            let r = e.learning_with(Some(im::PINYIN), &pin(i, text.clone()), &|_, t: &[u16]| t.to_vec(), &mut act);
            assert!(matches!(r, LearningResult::Done(t) if t != NO_UNDO), "{r:?}");
            assert_eq!(asked.len(), 1);
            assert_eq!((asked[0].0, asked[0].1, &asked[0].2), (event::PIN, i, &text));
        });
    }

    #[test]
    fn a_panic_in_the_act_gives_the_controls_back() {
        fixture(|e| {
            let shown = typed(e);
            let (i, text) = pinnable(e, &shown);
            let op = pin(i, text);
            let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                e.learning_with(Some(im::PINYIN), &op, &|_, t: &[u16]| t.to_vec(), &mut |_, _, _, _| panic!("the host"))
            }));
            assert!(panicked.is_err());
            // not "not lent twice": the controls are back and the next act goes through
            let r = e.apply(Some(im::PINYIN), &op);
            assert!(matches!(r, LearningResult::Done(_)), "{r:?}");
            let typed = e.on_event(im::PINYIN, event::CHAR, 'n' as i32, true, None);
            assert!(typed.handled);
        });
    }

    #[test]
    fn a_menu_is_asked_by_the_shown_text_an_act_by_the_engines() {
        fixture(|e| {
            let shown = typed(e);
            let first = shown[0].clone();
            let mut marked = first.clone();
            marked.push(u16::from(b'*'));
            let shows = |_: &mut Engines<'_>, t: &[u16]| if *t == *first { marked.clone() } else { t.to_vec() };
            let menu = LearningOp::OnCandidate(OnCandidate::new(CandidateAct::Menu, 0, marked.clone()));
            let r = e.learning_with(Some(im::PINYIN), &menu, &shows, &mut |_, _, _, _| true);
            assert!(matches!(&r, LearningResult::Menu(m) if m.text == first), "the engine's text: {r:?}");
            let mut acted = Vec::new();
            let r = e.learning_with(Some(im::PINYIN), &pin(0, marked.clone()), &shows, &mut |_, _, i, t| {
                acted.push((i, t.to_vec()));
                true
            });
            assert!(matches!(r, LearningResult::Unavailable), "an act names the engine's text: {r:?}");
            assert!(acted.is_empty());
        });
    }

    #[test]
    fn closed_it_types_again() {
        fixture(|e| {
            let shown = typed(e);
            e.close();
            assert!(e.candidates(im::PINYIN, 0, 10).is_empty(), "sessions remade at next use");
            assert!(!e.read_ahead(&mut || false), "nothing to read ahead without a model");
            assert_eq!(typed(e), shown);
            let (i, text) = pinnable(e, &shown);
            assert!(matches!(e.apply(Some(im::PINYIN), &pin(i, text)), LearningResult::Done(_)), "the record reopened");
        });
    }

    #[test]
    fn a_block_takes_the_look_alikes_too() {
        fixture(|e| {
            let shown = typed(e);
            // every candidate shown as one text: each is the pressed one's look-alike
            let same = |_: &mut Engines<'_>, _: &[u16]| u16s("同");
            let mut acted = Vec::new();
            let op = LearningOp::OnCandidate(OnCandidate::new(CandidateAct::Block, 0, shown[0].clone()));
            e.learning_with(Some(im::PINYIN), &op, &same, &mut |_, event, i, t| {
                acted.push((event, i, t.to_vec()));
                false
            });
            let distinct: std::collections::HashSet<&Text> = shown.iter().filter(|t| **t != shown[0]).collect();
            assert!(acted.len() > 1, "{acted:?}");
            assert!(acted.iter().all(|a| a.0 == event::BLOCK));
            // last first, so an act leaves earlier places as they were
            assert!(acted.windows(2).all(|w| w[0].1 > w[1].1), "{acted:?}");
            assert!(acted.iter().filter(|a| a.2 != shown[0]).count() <= distinct.len());
        });
    }
}

#[cfg(test)]
mod saves {
    use super::super::lexicon::Additions;
    use super::tests::fixture;
    use crate::phrase::{CommonWords, CustomPhrases};
    use std::cell::RefCell;
    use std::rc::Rc;

    // `savePhrases`, `saveCommonWords`: the keyboard's edit handed out; a refusal leaves the book as it was
    #[test]
    fn the_books_save_through_the_additions() {
        fixture(|e| {
            let saved: Rc<RefCell<Vec<String>>> = Rc::default();
            let refuse = Rc::new(std::cell::Cell::new(false));
            let (s1, s2, r1) = (saved.clone(), saved.clone(), refuse.clone());
            let additions = Additions {
                phrases: "nh,1=你好\n".into(),
                common_words: "你好 ni hao\n".into(),
                save_phrases: Some(Rc::new(move |p: &CustomPhrases| {
                    if r1.get() {
                        return Err(std::io::Error::other("refused"));
                    }
                    s1.borrow_mut().push(CustomPhrases::format(&p.all()));
                    Ok(())
                })),
                save_common_words: Some(Rc::new(move |w: &CommonWords| {
                    s2.borrow_mut().push(w.format());
                    Ok(())
                })),
                ..Additions::default()
            };
            e.reload(additions);
            let book = e.lexicon().borrow().phrases(true);
            book.pin("nh", "您好");
            assert_eq!(saved.borrow().len(), 1);
            assert!(saved.borrow()[0].contains("您好"), "{:?}", saved.borrow());
            refuse.set(true);
            let before = book.phrases().all().len();
            book.remove("nh", "你好");
            assert_eq!(book.phrases().all().len(), before, "refused: kept");
            assert_eq!(saved.borrow().len(), 1);
            let words = e.lexicon().borrow().common_words();
            words.remove(&["你好".to_string()], "");
            assert_eq!(saved.borrow().len(), 2);
            // habits off: a fresh book, saving nothing
            e.lexicon().borrow().phrases(false).pin("nh", "你好");
            assert_eq!(saved.borrow().len(), 2);
        });
    }
}

#[cfg(test)]
mod homophones {
    use super::tests::fixture;
    use crate::text::u16s;
    use crate::voice::homophones::{CharTable, VoiceHomophones, Word, char_readings, char_table};
    use std::collections::{HashMap, HashSet};
    use std::sync::Arc;

    #[test]
    fn the_copied_readings_are_the_data_s() {
        let buf =
            std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/engine-ops/voice.data")).expect("voice.data");
        let data = crate::PinyinData::open(&buf, true).expect("it opens");
        let table = char_table(&data);
        assert!(table.len() > 100, "{}", table.len());
        for c in 0..=u16::MAX {
            assert_eq!(table.get(&c).cloned(), char_readings(&data, c), "{c:#x}");
        }
        assert!(fixture(|e| e.parts.assets.voice_chars().len() == char_table(e.parts.assets.pinyin).len()));
    }

    // the decoder's thread reads them, and keeps the last after the engine is remade
    #[test]
    fn homophones_cross_threads_as_a_value() {
        let heard = u16s("东亚");
        let chars: CharTable = HashMap::from([(heard[0], vec![101]), (heard[1], vec![202])]);
        let word = Word { text: u16s("冬压"), readings: vec![vec![101], vec![202]], bonus: f32::INFINITY };
        let h = VoiceHomophones::new(vec![word], HashSet::from([u16s("冬压")]), Some(Arc::new(chars)), 1);
        fn sendable<T: Send + Sync>(_: &T) {}
        sendable(&h);
        let here = h.candidates(&heard).len();
        let there = std::thread::spawn(move || h.candidates(&heard).len()).join().expect("read on another thread");
        assert_eq!((here, there), (1, 1));
    }
}

#[cfg(test)]
mod merged {
    use super::super::assets::MergedFiles;
    use super::super::dump::{DumpBlobs, with_engines_over};
    use super::super::lexicon::{Additions, MergedRef};
    use crate::data::{Bytes, PinyinData};
    use crate::user::dictionary_compiler::compile;
    use std::cell::Cell;
    use std::path::PathBuf;
    use std::rc::Rc;

    struct One(Bytes);

    impl MergedFiles for One {
        fn map(&self, path: &str) -> std::io::Result<&Bytes> {
            if path == "m" { Ok(&self.0) } else { Err(std::io::Error::other(format!("no {path}"))) }
        }
    }

    // `UserAdditions.dictionary`/`unknown`: another stamp is a file being made again, unknown and not told; one that
    // fails to open is told once per additions; new dictionaries drop the user's model
    #[test]
    fn the_merged_file_opens_once_per_additions_and_only_at_its_stamp() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity");
        let buf = std::fs::read(dir.join("fixture.data")).expect("fixture.data");
        let data = PinyinData::open(&buf, true).expect("the fixture opens");
        let blobs = DumpBlobs(Some(dir.join("engine/files")));
        let file = One(compile(&[&["你好 ni'hao 0"]], "s1", "", &|_, _| false, &["d"]).expect("compiled").bytes.into());
        with_engines_over(&data, &blobs, Some(&file), |e| {
            let told = Rc::new(Cell::new(0));
            let at = |path: &str, stamp: &str, dictionaries: &str| {
                let t = told.clone();
                Additions {
                    dictionary: Some(MergedRef { path: path.into(), stamp: stamp.into() }),
                    dictionaries: dictionaries.into(),
                    merged_unreadable: Some(Rc::new(move || t.set(t.get() + 1))),
                    ..Additions::default()
                }
            };
            e.reload(at("m", "s1", "d"));
            let lexicon = e.lexicon().clone();
            assert_eq!(lexicon.borrow_mut().dictionary().map(|f| f.size), Some(1));
            assert!(!lexicon.borrow_mut().dictionary_unknown());
            e.reload(at("m", "s2", "d"));
            assert!(lexicon.borrow_mut().dictionary().is_none());
            assert!(lexicon.borrow_mut().dictionary_unknown(), "being made again");
            e.reload(at("gone", "s1", "d"));
            assert!(lexicon.borrow_mut().dictionary().is_none() && lexicon.borrow_mut().dictionary().is_none());
            assert_eq!(told.get(), 1, "told once per additions");
            e.reload(at("m", "s1", "d"));
            let learner = e.learner().clone();
            lexicon.borrow_mut().user(&mut learner.borrow_mut());
            let made = lexicon.borrow().made();
            e.reload(at("m", "s1", "d"));
            lexicon.borrow_mut().user(&mut learner.borrow_mut());
            assert_eq!(lexicon.borrow().made(), made, "the same dictionaries: the model kept");
            e.reload(at("m", "s1", "d,e"));
            lexicon.borrow_mut().user(&mut learner.borrow_mut());
            assert!(lexicon.borrow().made() > made, "others: made again");
        });
    }
}

// what the disk refuses of a removal stays (`only_kept`), counted once in `refused()`, and a removal half
// taken is taken back whole
#[cfg(test)]
mod kept {
    use super::super::dump::{DumpBlobs, with_engines_in};
    use super::super::{UserWord, UserWordKind};
    use super::*;
    use crate::data::PinyinData;
    use crate::platform::{StdFiles, UserFiles};
    use crate::user::word_lists::{ADDED, BLOCKED};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("youmo-kept-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    // a file whose place a directory with something in it takes: neither written nor replaced
    fn refuse(at: &Path) {
        std::fs::create_dir_all(at.join("x")).unwrap();
    }

    fn engines<R>(dir: &Path, f: impl FnOnce(&mut Engines<'_>) -> R) -> R {
        let parity = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity");
        let buf = std::fs::read(parity.join("fixture.data")).expect("fixture.data");
        let data = PinyinData::open(&buf, true).expect("the fixture opens");
        let files: Arc<dyn UserFiles> = Arc::new(StdFiles::new(dir));
        with_engines_in(&data, &DumpBlobs(Some(parity.join("engine/files"))), files, f)
    }

    fn word(e: &mut Engines<'_>, kind: UserWordKind, text: &str) -> Option<UserWord> {
        e.user_words(kind).into_iter().find(|w| w.text == u16s(text))
    }

    #[test]
    fn a_list_refused_keeps_the_word_counted_once_and_written_once_it_can_be() {
        let dir = temp("list");
        engines(&dir, |e| {
            assert!(e.block_word("你你", "ni'ni") && e.block_word("好好", "hao'hao"));
            refuse(&dir.join(format!("{BLOCKED}.new")));
            let refused = e.refused();
            let one = word(e, UserWordKind::Blocked, "你你").expect("blocked");
            assert!(matches!(e.apply(None, &LearningOp::RemoveWords(vec![one])), LearningResult::Failed));
            assert!(word(e, UserWordKind::Blocked, "你你").is_some(), "kept in memory as on the disk");
            assert_eq!(e.refused(), refused + 1);
            // the flag back off: a removal outside it is the user's in memory, though the disk refuses it too
            let two = word(e, UserWordKind::Blocked, "好好").expect("blocked");
            e.lexicon().borrow_mut().unblock(&super::super::queries::entries_of(&[two], UserWordKind::Blocked));
            assert!(word(e, UserWordKind::Blocked, "好好").is_none());
            assert_eq!(e.refused(), refused + 2);
            std::fs::remove_dir_all(dir.join(format!("{BLOCKED}.new"))).unwrap();
            assert!(e.lexicon().borrow_mut().save_lists(), "nothing left unwritten");
            let file = std::fs::read_to_string(dir.join(BLOCKED)).unwrap();
            assert!(file.contains("你你") && !file.contains("好好"), "{file}");
        });
    }

    #[test]
    fn a_removal_the_record_refuses_is_taken_back_whole() {
        let dir = temp("record");
        // the record never opens: each of its writes refused
        refuse(&dir.join(crate::learn::log::FILE));
        engines(&dir, |e| {
            assert!(e.add_word("你你", "ni'ni"));
            let added = word(e, UserWordKind::Added, "你你").expect("added");
            let refused = e.refused();
            // its list takes the removal, the record refuses to forget it: neither done
            assert!(matches!(e.apply(None, &LearningOp::RemoveWords(vec![added])), LearningResult::Failed));
            assert!(e.refused() > refused);
            assert!(word(e, UserWordKind::Added, "你你").is_some(), "back in memory");
            assert!(std::fs::read_to_string(dir.join(ADDED)).unwrap().contains("你你"), "back on the disk");
        });
    }
}
