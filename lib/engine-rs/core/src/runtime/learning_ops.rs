// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The management door (`LearningOps.kt`): the user's controls over learning on the shown session, the user's words
//! and the record, made undoable by [LearningControl]. A candidate act goes through the keyboard's long-press event
//! as the host would send it; backups go to [Engines::backup].

use super::engines::Engines;
use super::im;
use super::keyboard::event;
use super::lexicon::Lexicon;
use super::removal::Removal;
use crate::learn::backup::restore_stash;
use crate::learn::control::LearningControl;
use crate::learn::control::learning_control::{ALL, TakenBack};
use crate::learn::control::learning_op::{
    BlockScope, CandidateAct, LearningOp, LearningResult, Listed, ListedItem, Menu, MenuItem, NO_UNDO, OnCandidate,
    Overview, Why, WordKind,
};
use crate::learn::record::{Code, kinds};
use crate::learn::{LearnLog, LearnRecord};
use crate::pinyin::{NineKeyLetters, ZhuyinKeys};
use crate::platform::{self, UserFiles};
use crate::session::{Offer, Offers};
use crate::text::{Text, code_point_count, lossy, u16s};
use crate::user::{Entry, word_lists};
use std::collections::HashSet;
use std::io;
use std::sync::Arc;
use std::time::Duration;

/// What a taken-back act undoes outside the record (`inverse`): data, since the lexicon is not `Send`.
pub enum Inverse {
    None,
    /// Deleted added words back where they were, voice's 总是换 with them.
    ReAdd {
        added: Vec<(usize, Entry)>,
        always: Vec<String>,
    },
    /// Words a block listed, unlisted.
    Unblock {
        entries: Vec<Entry>,
        english: Vec<Text>,
    },
    /// Words the lexicon page removed, back: added where they were, blocked again, English's blocked again.
    Removed(Removal),
}

/// How long a page that says whether learning is saved waits for the write under way; past it, as last known.
const SAID_WITHIN: Duration = Duration::from_millis(200);

/// There while a 「全部清空」 runs, so that one killed is done again at the next start.
const CLEARING: &str = "learn.clearing";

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
            LearningOp::UndoGone(token) => {
                self.undo_gone(*token);
                LearningResult::Done(NO_UNDO)
            }
            LearningOp::UseHabits(on) => {
                self.set_use_habits(*on);
                LearningResult::Done(NO_UNDO)
            }
            LearningOp::ClearRecent(span) => {
                self.cleared(|c, invalidate| Ok(c.clear_recent(*span, invalidate)?.map(LearningResult::Cleared)))
            }
            LearningOp::ClearLearned(all) => self.clear_learned(*all),
            LearningOp::Overview => self.overview(),
            LearningOp::Saving => {
                self.with_log(|l| l.settle(SAID_WITHIN));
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
            LearningOp::RemoveWords(words) => self.remove_words_op(words),
            LearningOp::ForgetEnglish(texts) => {
                let rows = self.with_control(|_, c| c.english_rows_of(&texts.iter().cloned().collect()));
                self.removed(Removal { rows, ..Removal::default() }, |e| e.forget_english_words(texts))
            }
            LearningOp::EditWord { word, text, pinyin } => {
                let refused = self.refused();
                match self.edit_word(std::slice::from_ref(word), &lossy(text), &lossy(pinyin)) {
                    false => LearningResult::Unavailable,
                    true if self.refused() == refused => LearningResult::Done(NO_UNDO),
                    true => LearningResult::Failed,
                }
            }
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
        // a deletion's undo would bring back what was cleared
        self.undo = None;
        self.drop_sessions();
        self.backups_save_if_on();
        result
    }

    /// A 「全部清空」 killed half way done again: the record and the word lists are files of their own. Not tried a third
    /// time where the disk refuses it: it would take what was learned since.
    pub(super) fn finish_clear(&mut self) {
        let left = self.parts.learner.borrow().files().map(|d| d.file(CLEARING));
        if left.is_some_and(|f| f.length() > 0) {
            self.clear_learned(true);
        }
    }

    fn clear_learned(&mut self, all: bool) -> LearningResult {
        let files = self.parts.learner.borrow().files().filter(|_| all).cloned();
        let clearing = files.as_ref().map(|d| d.file(CLEARING));
        let on_error = self.parts.learner.borrow().on_error().clone();
        if let Some(Err(e)) = clearing.as_ref().map(|f| platform::write(&**f, b"all\n")) {
            on_error(e);
        }
        let result = self.clear_files(all, files);
        // done or failed; one that stayed would clear again at the next start
        if let Some(f) = clearing.filter(|f| f.taken() && !f.delete())
            && let Err(e) = f.truncate(0)
        {
            on_error(e);
        }
        result
    }

    fn clear_files(&mut self, all: bool, files: Option<Arc<dyn UserFiles>>) -> LearningResult {
        let (lexicon, learner) = (self.parts.lexicon.clone(), self.parts.learner.clone());
        self.cleared(|c, invalidate| {
            let mut waiting = Ok(());
            let cleared = c.clear_learned(all, &mut |minute| {
                invalidate(minute);
                waiting = files.as_ref().map_or(Ok(()), |f| restore_stash::drop_pending(&**f));
            })?;
            if !cleared {
                return Ok(None);
            }
            // the lists only once the record is cleared: a failed clear forgets nothing
            let mut lists = true;
            if all {
                lists = lexicon.borrow_mut().clear_lists();
                learner.borrow_mut().order_notice_told();
            }
            waiting?;
            Ok(Some(if lists { LearningResult::Cleared(ALL) } else { LearningResult::Failed }))
        })
    }

    // `undo`: a session that cannot reread the record is remade
    fn undo_op(&mut self, im: Option<&str>, token: i64) -> LearningResult {
        if let Some((_, Inverse::Removed(removal))) =
            self.undo.take_if(|(t, i)| *t == token && matches!(i, Inverse::Removed(_)))
        {
            return match self.put_back(&removal) {
                TakenBack::Done => LearningResult::Done(NO_UNDO),
                TakenBack::Gone | TakenBack::Full => LearningResult::Unavailable,
                TakenBack::Failed => {
                    // to be asked again
                    self.undo = Some((token, Inverse::Removed(removal)));
                    LearningResult::Failed
                }
            };
        }
        match self.with_control(|_, c| c.take_back(token)) {
            TakenBack::Done => self.inverse(token),
            TakenBack::Gone | TakenBack::Full => return LearningResult::Unavailable,
            TakenBack::Failed => return LearningResult::Failed,
        }
        let rereads = im.and_then(|im| self.desk.sessions.get(&self.shown_session(im)).map(|s| s.rereads()));
        if rereads == Some(false) {
            self.drop_sessions();
        }
        LearningResult::Done(NO_UNDO)
    }

    /// Whether [LearningOp::Undo] of [token] can still take its act back: what was typed since does not matter, another
    /// act of the user's does.
    pub fn undo_holds(&mut self, token: i64) -> bool {
        let removal = matches!(&self.undo, Some((t, Inverse::Removed(_))) if *t == token);
        removal || self.with_control(|_, c| c.holds(token))
    }

    // the removal, by far the most of an undo, is a copy of the words' whole history
    fn undo_gone(&mut self, token: i64) -> Option<Inverse> {
        self.with_control(|_, c| c.forget(token));
        self.undo.take_if(|(t, _)| *t == token).map(|(_, i)| i)
    }

    // the undo kept for [token], run once the record took the act back
    fn inverse(&mut self, token: i64) {
        let Some((t, inverse)) = self.undo.take() else { return };
        if t == token {
            self.invert(inverse);
        }
    }

    fn invert(&mut self, inverse: Inverse) {
        let mut lexicon = self.parts.lexicon.borrow_mut();
        match inverse {
            Inverse::None => {}
            Inverse::ReAdd { added, always } => {
                lexicon.re_add(&added);
                lexicon.put_voice_always(&always, true);
            }
            Inverse::Unblock { entries, english } => {
                lexicon.unblock(&entries);
                lexicon.english_blocks().borrow_mut().unblock(&english);
            }
            Inverse::Removed(removal) => {
                drop(lexicon);
                self.relist(&removal);
            }
        }
    }

    // what [r] took off the lists, on them again, any pins of the blocked still on; what was not there, as [r] has it
    fn relist(&mut self, r: &Removal) -> Removal {
        let mut lexicon = self.parts.lexicon.borrow_mut();
        let blocked = r.blocked.iter().filter(|e| !lexicon.blocked_of(&e.text).contains(e)).cloned().collect();
        let now = lexicon.english_blocks().borrow().blocked();
        let english = r.english.iter().filter(|t| !now.contains(*t)).cloned().collect();
        let added = lexicon.re_add(&r.added).into_iter().map(|e| (0, e)).collect();
        lexicon.put_voice_always(&r.always, true);
        if !r.blocked.is_empty() {
            lexicon.block_listed(&r.blocked, &mut self.parts.learner.borrow_mut());
        }
        lexicon.english_blocks().borrow_mut().block(&r.english);
        drop(lexicon);
        self.drop_sessions();
        Removal { added, blocked, english, ..Removal::default() }
    }

    /// [LearningOp::RemoveWords] with what [put_back](Self::put_back) takes to undo it, later and in another process;
    /// None where the disk refused it, nothing removed. That is the caller's to keep: no [LearningOp::Undo] is left.
    pub fn remove_kept(&mut self, words: &[super::UserWord]) -> Option<Removal> {
        self.kept(&LearningOp::RemoveWords(words.to_vec()))
    }

    fn kept(&mut self, removal: &LearningOp) -> Option<Removal> {
        let LearningResult::Done(token) = self.apply(None, removal) else { return None };
        match self.undo_gone(token) {
            Some(Inverse::Removed(removal)) => Some(removal),
            _ => None,
        }
    }

    /// [LearningOp::ForgetEnglish] with what [put_back](Self::put_back) takes to undo it, as
    /// [remove_kept](Self::remove_kept). English leaves no mark of a word forgotten: once the record is folded, one learned
    /// anew by then stays as it is, and a clear since is for the caller to know of.
    pub fn forget_english_kept(&mut self, texts: &[Text]) -> Option<Removal> {
        self.kept(&LearningOp::ForgetEnglish(texts.to_vec()))
    }

    /// The words of [r] as they were: listed where they were, with their uses, last days and marks, and what was
    /// learned since kept. The lists first, as the record's rewrite is what a later try looks for; not done, neither
    /// has them. Unpinned last, as a pin put on since cannot be put back with the lists.
    pub fn put_back(&mut self, r: &Removal) -> TakenBack {
        self.put_back_within(r, usize::MAX)
    }

    /// [put_back](Self::put_back); [TakenBack::Full] for an import that would leave more than [most] imported words not
    /// the user's.
    pub fn put_back_within(&mut self, r: &Removal, most: usize) -> TakenBack {
        if !r.imports.is_empty() {
            let done = self.import_again(&r.imports, most);
            self.drop_sessions();
            self.forgotten();
            return done;
        }
        let always = self.parts.lexicon.borrow().voice_always();
        let back = self.relist(r);
        let listed = self.parts.lexicon.borrow_mut().save_lists();
        let done = if listed { self.with_control(|_, c| c.take_out(&r.records, &r.rows)) } else { TakenBack::Failed };
        if done != TakenBack::Done {
            let mut lexicon = self.parts.lexicon.borrow_mut();
            let added: Vec<_> = back.added.into_iter().map(|(_, e)| e).collect();
            lexicon.un_add_all(&added);
            lexicon.put_voice_always(&always, false);
            lexicon.unblock(&back.blocked);
            lexicon.english_blocks().borrow_mut().unblock(&back.english);
        } else if !r.blocked.is_empty() {
            Lexicon::unpin(&r.blocked, &mut self.parts.learner.borrow_mut());
        }
        self.drop_sessions();
        self.forgotten();
        done
    }

    /// [old] made the added word [text] [pinyin]: false if it does not read so. The new one first, and the old off
    /// only once that is kept, so that a kill between leaves both. Where the disk refuses either, the old alone stays;
    /// nothing is changed where an old one reads so already.
    pub fn edit_word(&mut self, old: &[super::UserWord], text: &str, pinyin: &str) -> bool {
        let Some(new) = word_lists::entry(text, pinyin) else { return false };
        if old.iter().any(|w| word_lists::entry(&lossy(&w.text), &lossy(&w.pinyin)).as_ref() == Some(&new)) {
            return true;
        }
        let refused = self.refused();
        let (there, blocked) = {
            let lexicon = self.parts.lexicon.borrow();
            (lexicon.added_of(&new.text).contains(&new), lexicon.blocked_of(&new.text))
        };
        self.add_word(text, pinyin);
        // a learned word goes by its text, which the new one may share and the user's others of other readings do
        let gone = super::queries::entries_of(old, super::UserWordKind::Added);
        let mut stays: Vec<_> = old.iter().flat_map(|w| self.parts.lexicon.borrow().added_of(&w.text)).collect();
        stays.retain(|e| !gone.contains(e));
        stays.push(new.clone());
        self.edited = stays;
        let done = self.refused() == refused && (old.is_empty() || self.remove_kept(old).is_some());
        self.edited.clear();
        if !done {
            let mut lexicon = self.parts.lexicon.borrow_mut();
            if !there {
                lexicon.un_add_all(&[new]);
            }
            lexicon.re_block(&blocked, &mut self.parts.learner.borrow_mut());
            drop(lexicon);
            self.drop_sessions();
        }
        true
    }

    // `removeWords`: undoable, voice's 总是换 going with a deleted word and back with it; English's blocked now
    // blocked again on undo, as written ("The" is not listed where "the" is)
    fn remove_words_op(&mut self, words: &[super::UserWord]) -> LearningResult {
        use super::UserWordKind::{Added, Blocked, Learned};
        // a word blocked under several readings is listed under each: any of them unblocks it, for one left would keep
        // it out of the tables and 笔画
        let given: HashSet<Text> = words.iter().filter(|w| w.kind == Blocked).map(|w| w.text.clone()).collect();
        let mut words = words.to_vec();
        if !given.is_empty() {
            words.retain(|w| w.kind != Blocked || w.pinyin.is_empty());
            let listed = self.user_words(Blocked);
            words.extend(listed.into_iter().filter(|w| !w.pinyin.is_empty() && given.contains(&w.text)));
        }
        let words = &words[..];
        let texts = words.iter().filter(|w| w.kind != Blocked).map(|w| w.text.clone()).collect();
        let rows = self.with_control(|_, c| c.rows_of(texts));
        let removal = {
            let mut lexicon = self.parts.lexicon.borrow_mut();
            // a learned word goes as a text, off the added words too
            let learned: Vec<Text> = words.iter().filter(|w| w.kind == Learned).map(|w| w.text.clone()).collect();
            let added = lexicon.added_places(&super::queries::entries_of(words, Added), &learned);
            let texts: HashSet<&Text> = added.iter().map(|(_, e)| &e.text).collect();
            let always = lexicon.voice_always().into_iter().filter(|t| texts.contains(&u16s(t))).collect();
            let now = lexicon.english_blocks().borrow().blocked();
            let english = words
                .iter()
                .filter(|w| w.kind == Blocked && w.pinyin.is_empty() && now.contains(&w.text))
                .map(|w| w.text.clone())
                .collect();
            let blocked = super::queries::entries_of(words, Blocked);
            Removal { records: Vec::new(), imports: Vec::new(), rows, added, always, blocked, english }
        };
        self.removed(removal, |e| e.remove_words(words))
    }

    // [act] took off what [removal] puts back
    fn removed<T>(&mut self, mut removal: Removal, act: impl FnOnce(&mut Self) -> T) -> LearningResult {
        let refused = self.refused();
        let token = self.with_control(|e, c| c.undoable(|| {}, || drop(act(e))));
        removal.records = self.with_control(|_, c| c.written(token)).unwrap_or_default();
        self.undo = Some((token, Inverse::Removed(removal)));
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
        self.offers(im, index)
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
        let added = self.parts.lexicon.borrow().added_places(&[], words);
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
        // English's words are a list of their own; as written there, which the shown text need not be (The for the)
        let english_of = |e: &Self| -> Vec<Text> {
            let blocks = e.parts.lexicon.borrow_mut().english_blocks();
            blocks.borrow().blocked()
        };
        let (before, english_before) = (blocked_of(self), english_of(self));
        let first = texts[0].clone();
        let token = self.acted(
            |s| {
                let done = s.act_on(im, &all, Offer::Block, event::BLOCK, host);
                (done.contains(&first), done)
            },
            |s, _| Inverse::Unblock {
                entries: blocked_of(s).into_iter().filter(|e| !before.contains(e)).collect(),
                english: english_of(s).into_iter().filter(|t| !english_before.contains(t)).collect(),
            },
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
            l.settle(SAID_WITHIN);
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
    // a layout's own groups may be written as 双拼's nine keys are filed: the codes tell them apart
    let nine_sp = kinds::is_shuangpin(&code.kind) && u16s(&NineKeyLetters::nine_sp().tag()) == tag;
    let nine_sp = nine_sp.then(|| NineKeyLetters::nine_sp().clone());
    let keys: Vec<NineKeyLetters> = nine_sp.into_iter().chain(NineKeyLetters::filed_as(&tag)).collect();
    if keys.is_empty() {
        return lossy(&code.keys);
    }
    let shown: Vec<String> = code
        .keys
        .iter()
        .map(|&c| {
            let letters = keys.iter().map(|k| k.letters(c)).find(|l| !l.is_empty()).unwrap_or_default();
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
pub(super) mod tests {
    use super::super::assets::files::SENTENCE_MODEL;
    use super::super::assets::{Blobs, Bytes};
    use super::super::dump::{DumpBlobs, with_engines};
    use super::super::settings::ModelLevel;
    use super::*;
    use crate::data::PinyinData;
    use crate::session::habit_order::PUT_FIRST;
    use std::path::PathBuf;

    pub(in crate::runtime) fn fixture<R>(f: impl FnOnce(&mut Engines<'_>) -> R) -> R {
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

    // the candidates of [keys] typed afresh, as texts
    fn shown_for(e: &mut Engines<'_>, keys: &str) -> Vec<String> {
        e.on_event(im::PINYIN, event::RESET, event::RESET_DROP, true, None);
        for c in keys.chars() {
            e.on_event(im::PINYIN, event::CHAR, c as i32, true, None);
        }
        e.candidates(im::PINYIN, 0, 30).into_iter().map(|c| String::from_utf16_lossy(&c.text)).collect()
    }

    // the fixture's files with a sentence model, at medium: a picker reorders the sentences
    struct WithModel(DumpBlobs);

    impl Blobs for WithModel {
        fn load(&self, name: &str) -> io::Result<Bytes> {
            let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity");
            match name {
                SENTENCE_MODEL => std::fs::read(dir.join("rerank/model-a.safetensors")).map(Into::into),
                _ => self.0.load(name),
            }
        }
    }

    // the sentence model picks 丅下 over the decoder's first on `aan`: after a word added by hand, not over it
    // @Uat("WD-78")
    #[test]
    fn a_word_added_over_the_whole_input_stays_first_over_the_models_pick() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity");
        let buf = std::fs::read(dir.join("fixture.data")).expect("fixture.data");
        let data = PinyinData::open(&buf, true).expect("the fixture opens");
        let blobs = WithModel(DumpBlobs(Some(dir.join("engine/files"))));
        with_engines(&data, &blobs, |e| {
            let mut s = e.settings().clone();
            s.model_level = ModelLevel::Medium;
            e.set_settings(s);
            let before = shown_for(e, "aan");
            assert_eq!(before[..2], ["丅下", "一下"], "the model's pick first");
            assert!(e.add_word("乭乊", "a'an"));
            let after = shown_for(e, "aan");
            assert_eq!(after[0], "乭乊", "{after:?}");
            assert!(before[..2].contains(&after[1]), "{after:?}");
        });
    }

    // the sentences of [shown] (three characters or more): the first [n] all [with]
    fn with_ahead(shown: &[String], with: impl Fn(&str) -> bool, n: usize) {
        let sentences: Vec<&String> = shown.iter().filter(|t| t.chars().count() >= 3).collect();
        assert!(sentences.len() >= n && sentences[..n].iter().all(|t| with(t)), "{shown:?}");
    }

    // 乲乇 picked twice after 亭: a first after its word, put in where 亭 is before it, the decoder's own after
    #[test]
    fn a_first_after_its_word_goes_first_the_decoders_sentences_after() {
        fixture(|e| {
            let pick = |e: &mut Engines<'_>, t: &str| {
                let shown = e.candidates(im::PINYIN, 0, 30);
                let i = shown.iter().position(|c| String::from_utf16_lossy(&c.text) == t).expect("shown");
                e.on_event(im::PINYIN, event::PICK, i as i32, true, None);
            };
            assert_eq!(shown_for(e, "wonihao")[0], "亭乲义");
            for _ in 0..2 {
                shown_for(e, "wonihao");
                pick(e, "亭");
                pick(e, "乲乇");
            }
            let after = shown_for(e, "wonihao");
            assert_eq!(after[0], "亭乲乇", "{after:?}");
            assert!(after.contains(&"亭乲义".to_string()), "{after:?}");
            with_ahead(&after, |t| t.starts_with("亭乲乇"), 1);
        });
    }

    // two with the word go first, the rest with it mixed in with the decoder's own, the model picking
    // 乲义一乲 of them
    // @Uat("PY-343", "WD-79")
    #[test]
    fn two_with_the_word_go_first_the_rest_with_the_decoders_own() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity");
        let buf = std::fs::read(dir.join("fixture.data")).expect("fixture.data");
        let data = PinyinData::open(&buf, true).expect("the fixture opens");
        let blobs = WithModel(DumpBlobs(Some(dir.join("engine/files"))));
        with_engines(&data, &blobs, |e| {
            let mut s = e.settings().clone();
            s.model_level = ModelLevel::Medium;
            e.set_settings(s);
            assert!(e.add_word("乭乇", "ni'hao"));
            let after = shown_for(e, "nihaoani");
            with_ahead(&after, |t| t.starts_with("乭乇"), PUT_FIRST);
            let sentences: Vec<&String> = after.iter().filter(|t| t.chars().count() >= 3).collect();
            assert_eq!(sentences[PUT_FIRST], "乲义一乲", "{after:?}");
            assert!(sentences[PUT_FIRST..].iter().any(|t| t.starts_with("乭乇")), "{after:?}");
        });
    }

    // 亰丌 pinned reads xian as xi an, its ends on the decoder's first 亶下's: put in, it still goes after that one;
    // over the whole of xian it is first, split otherwise than the decoder's 亶 or not
    #[test]
    fn a_sentence_put_in_split_otherwise_goes_after_the_one_it_was_made_of() {
        fixture(|e| {
            let shown = shown_for(e, "xian");
            assert_eq!(shown[0], "亶", "the decoder's first");
            let i = shown.iter().position(|t| t == "亰丌").expect("shown");
            e.on_event(im::PINYIN, event::PIN, i as i32, true, None);
            let whole = shown_for(e, "xian");
            assert_eq!(whole[0], "亰丌", "{whole:?}");
            let after = shown_for(e, "xianma");
            assert_eq!(after[0], "亶下", "{after:?}");
        });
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

    // @Uat("WD-46")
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

    // @Uat("WD-46")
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

    // @Uat("WD-46")
    #[test]
    fn english_words_the_record_refuses_to_forget_stay_and_are_offered_no_undo() {
        let dir = temp("english-record");
        refuse(&dir.join(crate::learn::log::FILE));
        engines(&dir, |e| {
            let words = [u16s("zork"), u16s("youmo")];
            let user = e.parts.learner.borrow_mut().english_user();
            words.iter().for_each(|w| user.add(w));
            assert_eq!(e.english_words().len(), 2);
            assert_eq!(e.forget_english_kept(&words), None);
            assert_eq!(e.english_words().len(), 2, "back in memory");
        });
    }

    // @Uat("WD-132")
    #[test]
    fn english_words_forgotten_are_put_back_whole_once_the_record_is_folded() {
        let dir = temp("english-folded");
        let file = dir.join(crate::learn::log::FILE);
        let settled = |e: &mut Engines<'_>| {
            let log = e.parts.learner.borrow_mut().log();
            crate::runtime::learner::locked(&log).settled().unwrap();
        };
        let state = || crate::learn::log::replay(&std::fs::read(&file).unwrap());
        let words = ["zork", "frob", "wug"].map(u16s);
        let commit = |e: &mut Engines<'_>, prev: Option<&Text>, word: &Text, how| {
            e.parts.learner.borrow_mut().english_user().commit(prev.map(|p| &p[..]), word, word, how).unwrap();
        };
        let [zork, frob, wug] = &words;
        let (before, gone) = engines(&dir, |e| {
            commit(e, None, zork, crate::learn::EnCommit::REVERTED);
            commit(e, Some(zork), frob, crate::learn::EnCommit::PICKED);
            commit(e, Some(frob), zork, crate::learn::EnCommit::PICKED);
            commit(e, Some(zork), wug, crate::learn::EnCommit::PICKED);
            settled(e);
            let before = state();
            let gone = e.forget_english_kept(std::slice::from_ref(zork)).unwrap();
            settled(e);
            (before, gone)
        });
        let mut folded = Vec::new();
        assert!(crate::learn::log::fold(&std::fs::read(&file).unwrap(), i32::MAX, &mut folded).unwrap());
        std::fs::write(&file, &folded).unwrap();
        assert!(!state().en_words.contains_key(zork));
        let gone = Removal::of(&gone.text()).unwrap();
        engines(&dir, |e| {
            e.forget_english_words(std::slice::from_ref(wug));
            commit(e, None, zork, crate::learn::EnCommit::PICKED);
            assert_eq!(e.put_back(&gone), TakenBack::Done);
            settled(e);
        });
        let (now, zork_was) = (state(), &before.en_words[zork]);
        let uses = |s: &crate::learn::LearnState| {
            let u = &s.en_words[zork].uses;
            (0..u.len()).map(|i| u.count(i)).sum::<i32>()
        };
        assert_eq!(now.en_words[zork].flags, zork_was.flags, "never corrected");
        assert_eq!(uses(&now), uses(&before) + 1, "with its uses, and one typed since");
        let pairs = |s: &crate::learn::LearnState| {
            let mut pairs: Vec<_> = s.en_pairs.keys().map(|(a, b)| (lossy(a), lossy(b))).collect();
            pairs.sort();
            pairs
        };
        assert_eq!(
            pairs(&now),
            [("frob", "zork"), ("zork", "frob")].map(|(a, b)| (a.to_string(), b.to_string())),
            "not wug's"
        );
        engines(&dir, |e| assert_eq!(e.put_back(&gone), TakenBack::Gone, "there already"));
    }
}
