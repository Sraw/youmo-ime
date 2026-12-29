// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The input methods behind one door (`Engines.kt`, `EnginesHost.kt`, `FieldContext.kt`): each session made at first
//! use, the pairs routing pinyin's and 双拼's keyboards, the field's context, 候选词注音 on what is shown. One thread
//! owns it: it holds `Rc`s, so the compiler keeps it where it was made, which Kotlin's `HostThread` checks at run time.

use super::assets::EngineAssets;
use super::factory::{self, Parts};
use super::keyboard::{
    AGAIN, CUSTOM_BLOCK, Keyboard, LOOKUP, PLACES, RECALL, SHUANGPIN_OWN, SHUANGPIN_PLACES, TABLE_LOOKUP, event,
    filter_act, table_board_of,
};
use super::keyboard_pair::{Boards, KeyboardPair, table_keyed};
use super::learner::{Learner, OnError};
use super::lexicon::{Additions, Lexicon};
use super::settings::EngineSettings;
use super::{EngineSession, UserWord, UserWordKind, im};
use crate::glide::GlideLayout;
use crate::handwriting::session::NO_PIECE;
use crate::lattice::UserWords;
use crate::learn::clock::LearnClock;
use crate::learn::control::learning_op::{LearningOp, LearningResult};
use crate::pinyin::NineKeyLetters;
use crate::pinyin::own_schemes::OwnSchemes;
use crate::pinyin::scheme_file;
use crate::platform::UserFiles;
use crate::reading::ReadingStyle;
use crate::session::{Action, Choice, Clock, Context, GlidePath, Offer, Offers, Snapshot};
use crate::text::{Text, code_point_count, lossy, offset_back_by_code_points, u16s};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

/// `host.EngineHost`: the typing door and the management door, as the app's addon calls them.
pub trait EngineHost {
    /// A key or act on [im] ([event] numbers); nothing picked is learned unless [learning].
    fn event(&mut self, im: &str, event: i32, arg: i32, learning: bool, payload: Option<&Action>) -> Snapshot;
    /// None if [im] has no session yet.
    fn candidates(&mut self, im: &str, from: i32, count: i32) -> Vec<Choice>;
    fn offers(&mut self, im: &str, index: i32) -> Offers;
    /// [count] candidates' variables texts from the [from]th (`Session::template`), None for one of none; empty where
    /// none has any.
    fn templates(&mut self, _im: &str, _from: i32, _count: i32) -> Vec<Option<String>> {
        Vec::new()
    }
    /// [template] as it is now.
    fn filled(&mut self, _template: &str) -> Option<String> {
        None
    }
    fn settings(&mut self, settings: EngineSettings);
    /// The management door (`Engines.learning`): [op] in [im], the input method in use (None: the settings).
    fn learning(&mut self, im: Option<&str>, op: &LearningOp) -> LearningResult;
    /// Whether the user of [im] is to be told that its candidates follow their picks since the upgrade.
    fn order_notice_due(&mut self, _im: &str) -> bool {
        false
    }
    /// They were told, which is once.
    fn order_notice_told(&mut self) {}
}

/// The sessions and the keyboards over them, by session name; ordered so a walk over them is the same each run.
#[derive(Default)]
pub(super) struct Desk<'d> {
    pub keyboards: BTreeMap<String, Keyboard>,
    pub sessions: BTreeMap<String, Box<dyn EngineSession + 'd>>,
}

/// What a session is made from (`SessionFactory`'s inputs).
pub(super) struct Maker<'a, 'd> {
    pub settings: &'a EngineSettings,
    pub parts: &'a Parts<'d>,
}

impl<'d> Desk<'d> {
    // `session`: made at first use; one whose file cannot be read stands in as unported, where the door did not
    // make it first
    fn session(&mut self, im: &str, m: &Maker<'_, 'd>) -> &mut Box<dyn EngineSession + 'd> {
        self.sessions.entry(im.to_string()).or_insert_with(|| factory::make_unchecked(im, m.settings, m.parts))
    }

    // [session] made now if not yet, Err where a file it needs cannot be read (and nothing kept)
    fn made(&mut self, im: &str, m: &Maker<'_, 'd>) -> Result<(), super::LoadError> {
        if !self.sessions.contains_key(im) {
            let s = factory::make(im, m.settings, m.parts)?;
            self.sessions.insert(im.to_string(), s);
        }
        Ok(())
    }

    // `keyboard`: made over its session at first use
    fn keyboard(&mut self, im: &str, m: &Maker<'_, 'd>) -> (&mut Keyboard, &mut dyn EngineSession) {
        self.session(im, m);
        let k = self.keyboards.entry(im.to_string()).or_insert_with(|| Keyboard::new(im::keyed(im)));
        (k, self.sessions.get_mut(im).expect("made above").as_mut())
    }
}

/// [Boards] over the desk, making what a pair asks for.
struct Board<'a, 'd> {
    desk: &'a mut Desk<'d>,
    maker: Maker<'a, 'd>,
    // the last commit and the session it is of, where a field is told: a table's others are told it as written
    wrote: Option<&'a (String, Text)>,
}

impl Boards for Board<'_, '_> {
    fn event(&mut self, name: &str, event: i32, arg: i32, learning: bool, payload: Option<&Action>) -> Snapshot {
        let (k, s) = self.desk.keyboard(name, &self.maker);
        k.on_event(s, event, arg, learning, payload)
    }

    fn showing(&self, name: &str) -> Option<&Snapshot> {
        self.desk.keyboards.get(name).map(Keyboard::showing)
    }

    fn context(&mut self, name: &str, c: &Context, learning: bool) -> bool {
        let (k, s) = self.desk.keyboard(name, &self.maker);
        match self.wrote.filter(|w| im::types_table(name) && w.0 != name) {
            Some(w) => k.context(s, &Context { wrote: w.1.clone(), ..c.clone() }, learning),
            None => k.context(s, c, learning),
        }
    }

    fn reads(&self, name: &str, c: u16) -> bool {
        self.desk.sessions.get(name).is_some_and(|s| s.reads(c))
    }

    fn written_after(&mut self, name: &str, wrote: &[u16]) {
        if let Some(s) = self.desk.sessions.get_mut(name) {
            s.written_after(wrote);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Left {
    Nothing,
    Typed,
    Predicted,
}

impl Left {
    fn by(s: &Snapshot) -> Self {
        match (s.predicting, s.preedit.is_empty() && s.candidates.is_empty()) {
            (_, true) => Left::Nothing,
            (true, _) => Left::Predicted,
            _ => Left::Typed,
        }
    }
}

/// `Engines`.
pub struct Engines<'d> {
    pub(super) parts: Parts<'d>,
    settings: EngineSettings,
    // whether the settings name a layout's own keyboard, which reads its codes
    own_keys: Option<Rc<NineKeyLetters>>,
    // whether the last field told types pinyin, whose imported words [warm_up](Self::warm_up) then sorts
    pinyin_field: bool,
    // counts the settings set, for what is cached while they stay
    pub(super) settings_made: u64,
    pub(super) last_table_keyboard: Option<(super::table_doors::LastTableKeyboard, super::table_doors::TableKeyboard)>,
    pub(super) desk: Desk<'d>,
    pinyin: KeyboardPair,
    shuangpin: KeyboardPair,
    // a table's from its first key of several letters on
    tables: BTreeMap<&'static str, KeyboardPair>,
    // 双拼's scheme as last asked for, and a user's file's stat as it was read
    scheme_asked: String,
    scheme_seen: Option<(u64, i64)>,
    /// The undo of the last act the management door made undoable, run when the record takes it back.
    pub(super) undo: Option<(i64, super::learning_ops::Inverse)>,
    /// The added words an edit leaves, the one it made among them, spared where the record forgets their text.
    pub(super) edited: Vec<crate::user::Entry>,
    // the latest handwriting piece ended by a dropped session, so the replacement does not let a late reading in
    ink_ended_before: i32,
    // what the last answer left shown, and whether the habits changed over it: [Engines::set_use_habits]
    left: Left,
    habits_due: bool,
    // whether the last key's field learns, and the text before the cursor as last told and written since, None once it
    // is not known; [owed]: sessions remade for the habits have not been told it
    learns: bool,
    told: Option<(Context, bool)>,
    owed: bool,
    // the last commit, and whose
    wrote_last: (String, Text),
    pub(super) upkeep: super::upkeep::Upkeep<'d>,
    // 语音先问再记 follows voice text as the user edits it; on Engines, not a session, since adding a word drops sessions
    pub(super) voice: super::voice::VoiceGlue,
}

impl<'d> Engines<'d> {
    /// [files]: where the user's data lives (memory only if None); [learn_clock] the record's time; [clock] the
    /// sessions' uptime and wall time, both set by the owner. Started as [Engines::started] with no install file.
    pub fn new(
        assets: Rc<EngineAssets<'d>>,
        files: Option<Arc<dyn UserFiles>>,
        additions: Option<Additions>,
        learn_clock: Arc<dyn LearnClock>,
        clock: Rc<Clock>,
        on_error: OnError,
    ) -> Self {
        Self::unstarted(assets, files, additions, learn_clock, clock, on_error).started(super::upkeep::Start::default())
    }

    /// As [Engines::new], for [Engines::started] to start.
    pub fn unstarted(
        assets: Rc<EngineAssets<'d>>,
        files: Option<Arc<dyn UserFiles>>,
        additions: Option<Additions>,
        learn_clock: Arc<dyn LearnClock>,
        clock: Rc<Clock>,
        on_error: OnError,
    ) -> Self {
        let learner = Learner::new(files.clone(), learn_clock, on_error.clone());
        let lexicon = Lexicon::new(assets.clone(), files, additions, on_error);
        let parts = Parts::new(assets, lexicon, learner, clock);
        Engines {
            parts,
            settings: EngineSettings::default(),
            own_keys: None,
            pinyin_field: false,
            settings_made: 0,
            last_table_keyboard: None,
            desk: Desk::default(),
            pinyin: KeyboardPair::pinyin(),
            shuangpin: KeyboardPair::shuangpin(),
            tables: BTreeMap::new(),
            scheme_asked: String::new(),
            scheme_seen: None,
            undo: None,
            edited: Vec::new(),
            ink_ended_before: NO_PIECE,
            left: Left::Nothing,
            habits_due: false,
            learns: false,
            told: None,
            owed: false,
            wrote_last: Default::default(),
            upkeep: Default::default(),
            voice: Default::default(),
        }
    }

    pub fn settings(&self) -> &EngineSettings {
        &self.settings
    }

    /// `settings =`: changing them remakes the sessions, dropping input, except 候选词注音 alone, which keeps input,
    /// and a layout's own groups alone, which remake only the session typing on them.
    pub fn set_settings(&mut self, mut value: EngineSettings) {
        self.scheme_asked = value.shuangpin.clone();
        let files = self.parts.learner.borrow().files().cloned();
        self.scheme_seen = scheme_stat(files.as_deref(), &self.scheme_asked);
        value.read_scheme(files.as_deref());
        // before the equality: the user's may be the defaults that stood in for them
        let known = self.parts.learner.borrow_mut().set_old_order(super::learner::old_order(&value));
        if known {
            self.take_waiting();
        }
        if value == self.settings {
            return;
        }
        let reading_only = value.same_but_reading(&self.settings);
        let own_keys_only = value.same_but_own_keys(&self.settings);
        let version_changed = value.wubi98 != self.settings.wubi98;
        self.settings = value;
        self.settings_made += 1;
        self.own_keys = self.settings.own_keyboard().map(Rc::new);
        if reading_only {
            return;
        }
        if own_keys_only {
            return self.drop_own_keys();
        }
        self.remake_sessions();
        if version_changed {
            self.parts.tables.version_chosen(self.settings.wubi98);
        }
        self.parts.extensions.drop_if_learned();
    }

    // the settings app may be another process: a scheme edited, or back, is read again as an input ends
    fn scheme_again(&mut self) {
        if !scheme_file::is_id(&self.scheme_asked) {
            return;
        }
        let files = self.parts.learner.borrow().files().cloned();
        if scheme_stat(files.as_deref(), &self.scheme_asked) != self.scheme_seen {
            let asked = EngineSettings { shuangpin: self.scheme_asked.clone(), ..self.settings.clone() };
            self.set_settings(asked);
        }
    }

    /// `invalidate`: every session and what they share remade at next use, input dropped; for changed user words,
    /// model or habits.
    pub fn drop_sessions(&mut self) {
        self.remake_sessions();
        self.parts.extensions.drop_all();
    }

    /// `reload`: the additions read anew (custom phrases, common words, 生僻字屏蔽's choice), every session remade.
    pub fn reload(&mut self, additions: Additions) {
        // one the app has made since is there now
        if additions.indexes_made {
            self.parts.tables.let_go_indexes();
        }
        self.parts.lexicon.borrow_mut().reload(additions);
        self.drop_sessions();
    }

    // `dropSessions`: every session remade at next use
    fn remake_sessions(&mut self) {
        self.left = Left::Nothing;
        if std::mem::take(&mut self.habits_due) {
            self.parts.extensions.drop_all();
        }
        self.ink_ended_before = self.latest_piece();
        self.desk.keyboards.clear();
        self.pinyin.drop_all();
        self.shuangpin.drop_all();
        self.tables.clear();
        self.desk.sessions.clear();
    }

    // the sessions typing on a layout's own groups alone, remade at its next code on the groups told now
    fn drop_own_keys(&mut self) {
        // its handwriting pieces end with it, as in [remake_sessions]
        self.ink_ended_before = self.latest_piece();
        self.pinyin.drop_keyed(im::PINYIN_KEYS_OWN);
        self.shuangpin.drop_keyed(im::SHUANGPIN_KEYS_OWN);
        let tables = im::TABLES.iter().filter_map(|t| im::table_on(t, im::TableBoard::Own));
        for keyed in [im::PINYIN_KEYS_OWN, im::SHUANGPIN_KEYS_OWN].into_iter().chain(tables) {
            self.tables.values_mut().for_each(|p| p.drop_keyed(keyed));
            self.desk.keyboards.remove(keyed);
            self.desk.sessions.remove(keyed);
        }
    }

    fn pair(&self, im: &str) -> Option<&KeyboardPair> {
        match im {
            im::PINYIN => Some(&self.pinyin),
            im::SHUANGPIN => Some(&self.shuangpin),
            _ => self.tables.get(im),
        }
    }

    /// [Keyboard::would_take] of [im]'s session, what it has typed counted where the panel shows something else. Asked
    /// before the key is pressed; a session not made takes nothing.
    pub fn would_take(&self, im: &str, event: i32, arg: i32) -> bool {
        let name = self.pair(im).map_or(im, |p| p.session_of(im));
        let Some(s) = self.desk.sessions.get(name) else { return false };
        match self.desk.keyboards.get(name) {
            Some(k) => k.would_take(s.as_ref(), event, arg),
            None => Keyboard::new(im::keyed(name)).would_take(s.as_ref(), event, arg),
        }
    }

    /// What `c` is to [im]'s session as things are typed: one of its code's keys, and whether what is typed ends with it,
    /// the first candidate going in ([`Session::ends_input`], [`Session::tops`]).
    pub fn reads_next(&self, im: &str, c: u16) -> (bool, bool) {
        let name = self.pair(im).map_or(im, |p| p.session_of(im));
        self.desk.sessions.get(name).map_or((false, false), |s| (s.reads(c), s.ends_input(c) || s.tops(c)))
    }

    // [im]'s table pair, made at the first of its keys of several letters
    fn paired(&mut self, im: &str, event: i32, arg: i32) {
        if event != event::CHAR || table_keyed(im, arg).is_none() {
            return;
        }
        let Some(&table) = im::TABLES.iter().find(|t| **t == im && !self.tables.contains_key(*t)) else { return };
        let told = self.told.clone().map(|(c, learning)| (Context { offers: false, ..c }, learning));
        let full_made = self.desk.keyboards.contains_key(im);
        self.tables.insert(table, KeyboardPair::table(table, full_made, told));
    }

    /// `pairs.shownSession`: a pair's keyed session where it took the last key.
    pub fn shown_session(&self, im: &str) -> String {
        self.pair(im).map_or(im, |p| p.session_of(im)).to_string()
    }

    // [im]'s pair if any and the desk to route on
    fn split(&mut self, im: &str) -> (Option<&mut KeyboardPair>, Board<'_, 'd>) {
        let (pair, board) = self.split_told(im);
        (pair, Board { wrote: None, ..board })
    }

    // [split] for a field told of
    fn split_told(&mut self, im: &str) -> (Option<&mut KeyboardPair>, Board<'_, 'd>) {
        let pair = match im {
            im::PINYIN => Some(&mut self.pinyin),
            im::SHUANGPIN => Some(&mut self.shuangpin),
            _ => self.tables.get_mut(im),
        };
        let maker = Maker { settings: &self.settings, parts: &self.parts };
        (pair, Board { desk: &mut self.desk, maker, wrote: Some(&self.wrote_last) })
    }

    // 联想 of the habits before a flip give way to what is typed next
    fn predicted_go(&mut self) {
        if self.habits_due && self.left == Left::Predicted {
            self.habits_done();
        }
    }

    // the sessions remade for a flip, in the same field
    fn habits_done(&mut self) {
        self.drop_sessions();
        self.owed = true;
    }

    // [im]'s session, made next, told the text of the field it goes on in
    fn pay(&mut self, im: &str) {
        if !std::mem::take(&mut self.owed) {
            return;
        }
        let Some((mut c, learning)) = self.told.clone() else { return };
        c.offers = false;
        let (pair, mut board) = self.split(im);
        match pair {
            Some(p) => p.owe(c, learning),
            None => {
                board.context(im, &c, learning);
            }
        }
    }

    // a key left to the app writes what is not known here, as does another field's reset: both are told of anew
    fn wrote(&mut self, s: &Snapshot) {
        if !s.handled {
            self.told = None;
        }
        let Some((c, _)) = &mut self.told else { return };
        c.wrote = s.commit.clone();
        if s.commit.is_empty() && s.delete_before == 0 {
            return;
        }
        if c.cleared {
            c.before.clear();
        }
        // in code points, as the app deletes
        let deleted = (s.delete_before.max(0) as usize).min(code_point_count(&c.before));
        c.before.truncate(offset_back_by_code_points(&c.before, c.before.len(), deleted));
        c.before.extend(&s.commit);
        c.before.drain(..c.before.len().saturating_sub(Context::HOST_CHARS));
        (c.cleared, c.read_to, c.started, c.selected) = (false, 0, false, false);
    }

    /// `onEvent`: nothing picked is learned unless [learning]; [payload] what the host's key carries.
    pub fn on_event(&mut self, im: &str, event: i32, arg: i32, learning: bool, payload: Option<&Action>) -> Snapshot {
        if event == event::RESET && arg == event::RESET_LEAVE {
            let s = self.on_event(im, event::RESET, 0, learning, payload);
            self.let_go(im);
            return s;
        }
        // the bar's own keys leave what it shows
        let bars = matches!(arg, RECALL | AGAIN | LOOKUP) || TABLE_LOOKUP.has(arg) || filter_act(arg).is_some();
        if event == event::HARD_CHAR || event == event::CHAR && !bars {
            self.predicted_go();
        }
        self.paired(im, event, arg);
        if event != event::RESET {
            self.pay(im);
        }
        self.learns = learning;
        // an act of the long press is the user's say, whatever is learned
        let said =
            matches!(event, event::FORGET | event::PIN | event::UNPIN | event::BLOCK | event::DEMOTE | event::UNDEMOTE);
        let learning = learning && (said || !self.habits_due);
        if im::LATIN_IMS.contains(&im) && !self.habits_due {
            self.sync_latin();
        }
        if self.own_keys.is_none() && event == event::CHAR && is_own_keys_code(arg) {
            return self.swallowed(im);
        }
        self.tell_added(event);
        let voice = self.voice_before(im);
        let own = self.own_keys.clone();
        let full_types = (0..=0xFFFF).contains(&arg) && self.settings.scheme().types(arg as u16);
        let (pair, mut board) = self.split(im);
        let s = match pair {
            Some(p) => p.on_event(&mut board, event, arg, learning, payload, own.as_deref(), full_types),
            None => {
                let sent = if event == event::HARD_CHAR { event::CHAR } else { event };
                board.event(im, sent, arg, learning, payload)
            }
        };
        self.forgotten();
        self.voice_answered(im, event, &s, learning, voice);
        self.left = Left::by(&s);
        self.wrote(&s);
        if !s.commit.is_empty() {
            self.wrote_last = (self.shown_session(im), s.commit.clone());
        }
        if self.habits_due && self.left == Left::Nothing {
            self.habits_done();
        }
        if event == event::RESET {
            self.scheme_again();
        }
        self.annotated(im, s)
    }

    // [event::RESET_LEAVE]; pinyin's stays, as the others read its data
    fn let_go(&mut self, im: &str) {
        if matches!(im, im::PINYIN | im::T9) {
            return;
        }
        let held: Vec<String> = self
            .desk
            .keyboards
            .keys()
            .filter(|n| *n == im || im != im::PINYIN && self.pair(im).is_some_and(|p| p.holds(n)))
            .cloned()
            .collect();
        if im == im::SHUANGPIN {
            self.shuangpin.drop_all();
        }
        self.tables.remove(im);
        // its handwriting pieces end with it, as in [remake_sessions]
        self.ink_ended_before = self.latest_piece();
        for name in held.iter().map(String::as_str).chain([im]) {
            self.desk.keyboards.remove(name);
            self.desk.sessions.remove(name);
        }
        if im == im::STROKE {
            self.parts.assets.drop_strokes();
        }
        self.parts.tables.let_go(im::table_of(im, self.settings.wubi98));
    }

    /// `pairs[im]?.showing`: None for an input method of no pair.
    pub(super) fn pair_showing(&mut self, im: &str) -> Option<Snapshot> {
        let (pair, board) = self.split(im);
        pair.map(|p| p.showing(&board))
    }

    // a layout's own-keyboard code with none told: swallowed, nothing changed, never handed back to be typed
    fn swallowed(&mut self, im: &str) -> Snapshot {
        let (pair, board) = self.split(im);
        let shown = match pair {
            Some(p) => p.showing(&board),
            None => {
                let (k, _) = board.desk.keyboard(im, &board.maker);
                k.showing().clone()
            }
        };
        let s = Snapshot { commit: Text::new(), delete_before: 0, handled: true, picked: false, ..shown };
        self.annotated(im, s)
    }

    // `inkMost`: no list made, the pad asks at every stroke
    fn ink_most(&self, of: impl Fn((i32, i32)) -> i32) -> i32 {
        self.desk.sessions.values().fold(self.ink_ended_before, |m, s| s.pieces().map_or(m, |p| m.max(of(p))))
    }

    // `latestPiece`: a new session starts with it ended, so the pad numbers pieces on across sessions
    fn latest_piece(&self) -> i32 {
        self.ink_most(|(_, latest)| latest)
    }

    /// `inkEnded`: the latest handwriting piece ended over the keys, for the pad to wipe.
    pub fn ink_ended(&self) -> i32 {
        self.ink_most(|(ended, _)| ended)
    }

    /// `ink`: handwriting's session for [ink] (an Ink action), shown if a [keyboard::INK] carried it ([shown]),
    /// else held for the next; [im] is written over.
    pub fn ink(&mut self, ink: &Action, shown: bool, im: &str) {
        let name = self.shown_session(im);
        let (_, board) = self.split(im);
        board.desk.session(&name, &board.maker).ink(ink, shown);
        self.pieces_told();
    }

    /// `inkSent`: after a [keyboard::INK] was sent, ink the session never got is held for the next.
    pub fn ink_sent(&mut self, ink: &Action, im: &str) {
        let name = self.shown_session(im);
        if let Some(s) = self.desk.sessions.get_mut(&name) {
            s.ink_sent(ink);
        }
        self.pieces_told();
    }

    /// `glide`: [im]'s reading of a glide for the [keyboard::GLIDE] sent with it; the nine keys' session for one
    /// over them. None if it does not glide.
    pub fn glide(&mut self, im: &str, g: &GlidePath) -> Option<Action> {
        if !im::glides(im) {
            return None;
        }
        // a table reads no glide over keys of several letters
        if im::is_table(im) && GlideLayout::new(&g.keys).shares_keys {
            return None;
        }
        self.predicted_go();
        self.pay(im);
        let name = self.pair(im).and_then(|p| p.glided_by_path(g)).unwrap_or(im).to_string();
        let (_, board) = self.split(im);
        board.desk.session(&name, &board.maker).glide(g.clone())
    }

    // what a handwriting session made next starts from (`inkEndedBefore`)
    fn pieces_told(&self) {
        self.parts.latest_piece.set(self.latest_piece());
    }

    // before a forget: the record has no word added by hand, and one is the user's to delete all the same
    fn tell_added(&self, event: i32) {
        if event == event::FORGET {
            let log = self.parts.learner.borrow_mut().log();
            super::learner::locked(&log).added = self.parts.lexicon.borrow().added_texts().into_iter().collect();
        }
    }

    // texts the record forgot, off the added words (`changed`'s `unAdd`), once the call that forgot them is done
    pub(super) fn forgotten(&mut self) {
        self.pieces_told();
        let texts = self.parts.learner.borrow().take_forgotten();
        if !texts.is_empty() {
            let mut lexicon = self.parts.lexicon.borrow_mut();
            let added: HashSet<Text> = lexicon.added_texts().into_iter().collect();
            texts.iter().filter(|t| added.contains(*t)).for_each(|t| lexicon.un_add(t, &self.edited));
        }
        self.backup_if_due();
    }

    /// `pressShown`: false with no keyboard made, where a pair would make one just to take it.
    pub fn press_shown(&mut self, im: &str, event: i32, index: i32) -> bool {
        if !self.desk.keyboards.contains_key(&self.shown_session(im)) {
            return false;
        }
        self.tell_added(event);
        let (pair, mut board) = self.split(im);
        match pair {
            Some(p) => {
                p.on_event(&mut board, event, index, true, None, None, false);
            }
            None => {
                if !board.desk.keyboards.contains_key(im) {
                    return false;
                }
                board.event(im, event, index, true, None);
            }
        }
        self.forgotten();
        true
    }

    /// Reads ahead, between keys, the context the last commit left (`contextReads`), till [stop] says so between
    /// steps: whether some is left for another call. Nothing unless the assets read ahead.
    pub fn read_ahead(&mut self, stop: &mut dyn FnMut() -> bool) -> bool {
        self.parts.assets.read_ahead(stop)
    }

    /// `warmUps`: one piece of what the next keys would otherwise make; whether some is left.
    pub fn warm_up(&mut self) -> bool {
        if self.parts.assets.warm_up(self.settings.model_level) {
            return true;
        }
        if self.pinyin_field {
            let home = self.parts.lexicon.borrow().main.clone();
            if let Some(side) = home.borrow().as_ref() {
                side.model.start_words();
            }
        }
        false
    }

    /// `close`: the record closed (reopened and reread at next use), the user's words, English's and the tables
    /// let go, reads ahead given up, every session remade at next use.
    pub fn close(&mut self) {
        self.parts.learner.borrow_mut().close();
        self.parts.lexicon.borrow_mut().drop_user();
        self.parts.tables.closed();
        self.parts.assets.stop_reading();
        self.drop_sessions();
    }

    /// `make`: [im]'s session if not yet. Every door that makes a session (a key, ink, a glide) calls this first: one
    /// made there unasked stands in as unported where its file cannot be read, and this then answers Ok.
    pub fn make(&mut self, im: &str) -> Result<(), super::LoadError> {
        let name = self.shown_session(im);
        let (_, board) = self.split(im);
        board.desk.made(&name, &board.maker)
    }

    /// `candidates`: none if [im] has no session yet.
    pub fn candidates(&mut self, im: &str, from: i32, count: i32) -> Vec<Choice> {
        let name = self.shown_session(im);
        let Some(s) = self.desk.sessions.get_mut(&name) else { return Vec::new() };
        let choices = s.candidates(from, count);
        let off = self.settings.candidate_reading == ReadingStyle::Off;
        if off && !hints_reading(im) {
            return choices;
        }
        let session = !off;
        if session && !self.annotates(im) {
            return choices;
        }
        let mut out = Vec::with_capacity(choices.len());
        for (i, c) in choices.into_iter().enumerate() {
            let (readings, hint) = self.reading_and_hint(im, session, from.saturating_add(i as i32), &c.text, &c.hint);
            out.push(if readings.is_empty() && hint == c.hint { c } else { Choice { text: c.text, hint, readings } });
        }
        out
    }

    /// `offers`: nothing if [im] has no session yet.
    pub fn offers(&mut self, im: &str, index: i32) -> Offers {
        let name = self.shown_session(im);
        let (due, learns, habits) = (self.habits_due, self.learns, self.use_habits());
        let Some(s) = self.desk.sessions.get_mut(&name) else { return Offers::NONE };
        if !due {
            return s.offers(index);
        }
        // the keys since the flip told it that nothing is learned
        s.set_learning(learns);
        let mut offers = s.offers(index);
        if !habits {
            offers.0 &= Offer::Block as u32 | Offer::DeletePhrase as u32 | Offer::DeleteCommonWord as u32;
        }
        offers
    }

    // `annotatedSession != null`: 候选词注音 reads the shown session's candidates (not English's)
    fn annotates(&self, im: &str) -> bool {
        self.desk.sessions.get(&self.shown_session(im)).is_some_and(|s| !s.is_english())
    }

    /// `annotated`: [s] with each candidate's reading and hint; unchanged if none to show.
    fn annotated(&mut self, im: &str, s: Snapshot) -> Snapshot {
        let off = self.settings.candidate_reading == ReadingStyle::Off;
        if off && (!hints_reading(im) || s.hints.iter().all(Vec::is_empty)) {
            return s;
        }
        let session = !off;
        if session && !self.annotates(im) || s.candidates.is_empty() {
            return s;
        }
        let empty = Text::new();
        let both: Vec<(Vec<Text>, Text)> = (0..s.candidates.len())
            .map(|i| {
                let hint = s.hints.get(i).unwrap_or(&empty);
                self.reading_and_hint(im, session, s.first.saturating_add(i as i32), &s.candidates[i], hint)
            })
            .collect();
        let hints: Vec<Text> =
            s.hints.iter().enumerate().map(|(i, h)| both.get(i).map_or_else(|| h.clone(), |b| b.1.clone())).collect();
        let hints = if !off && hints.iter().all(Vec::is_empty) { Vec::new() } else { hints };
        Snapshot { readings: both.into_iter().map(|b| b.0).collect(), hints, ..s }
    }

    /// `readingAndHint`: a pinyin hint that is a reading is drawn above and leaves no hint; while 候选词注音 is on
    /// ([session]) others read as typed.
    fn reading_and_hint(
        &mut self,
        im: &str,
        session: bool,
        index: i32,
        text: &[u16],
        hint: &[u16],
    ) -> (Vec<Text>, Text) {
        let name = self.shown_session(im);
        let codes = self.desk.sessions.get(&name).map_or_else(Vec::new, |s| s.codes_over(text, hint));
        if !codes.is_empty() {
            return (codes, Text::new());
        }
        let style = self.settings.candidate_reading;
        let shown_style = if style == ReadingStyle::Off { ReadingStyle::Pinyin } else { style };
        let above = self.above(im, index, text, hint, shown_style);
        if !above.is_empty() {
            return (above, Text::new());
        }
        let read = if session { self.read(im, index, text, style) } else { Vec::new() };
        (read, hint.to_vec())
    }

    // `above`: a pinyin hint that is a reading, drawn above the candidate
    pub(super) fn above(&mut self, im: &str, index: i32, text: &[u16], hint: &[u16], style: ReadingStyle) -> Vec<Text> {
        if !hints_reading(im) || hint.is_empty() {
            return Vec::new();
        }
        let name = self.shown_session(im);
        if self.desk.sessions.get(&name).is_some_and(|s| !s.codes_over(text, hint).is_empty()) {
            return Vec::new();
        }
        // `hintAbove`: a polyphone hint is read after what was put before it
        let before = if hint.contains(&u16::from(b'/')) {
            self.desk.sessions.get_mut(&name).and_then(|s| s.looked_up(index)).unwrap_or_default()
        } else {
            Text::new()
        };
        let readings = self.parts.assets.candidate_readings();
        texts(readings.of_hint(&lossy(text), &lossy(hint), style, &lossy(&before)))
    }

    // `read`: handwriting's last character gets all its readings, only while handwriting shows; pinyin's own
    // lookups read as typed
    pub(super) fn read(&mut self, im: &str, index: i32, text: &[u16], style: ReadingStyle) -> Vec<Text> {
        let name = self.shown_session(im);
        let Some(s) = self.desk.sessions.get_mut(&name) else { return Vec::new() };
        let before = if s.inking() { s.looked_up(index) } else { None };
        let readings = self.parts.assets.candidate_readings();
        if let Some(before) = before {
            return texts(readings.all_of(&lossy(text), style, &lossy(&before)));
        }
        let words = s.reading_of(index);
        texts(readings.of(&lossy(text), style, words.as_deref()))
    }

    /// `context`: the text before the cursor told to the keyboards ([c]'s offers and host are set here); [im] the
    /// field's starting input method. True where English now offers a word in place of the one before the cursor.
    pub fn context(&mut self, im: &str, c: &Context, learning: bool) -> bool {
        self.voice_context(c, learning);
        self.told = Some((c.clone(), learning));
        let learning = learning && !self.habits_due;
        // its session holds what is let go for another input method
        if im != im::STROKE && self.desk.sessions.remove(im::STROKE).is_some() {
            self.desk.keyboards.remove(im::STROKE);
        }
        self.settle();
        self.pinyin_field = im.starts_with(im::PINYIN) || im.starts_with(im::SHUANGPIN);
        if im == im::STROKE {
            self.parts.assets.want_strokes();
        } else {
            self.parts.assets.drop_strokes();
        }
        // 中英混输 looks English's words up at the first key: its data opened here, its keys warmed between keys
        if im::LATIN_IMS.contains(&im) && self.latin_asks_english() {
            self.parts.assets.english();
        }
        let mut offers = false;
        let held =
            |n: &str| [&self.pinyin, &self.shuangpin].into_iter().chain(self.tables.values()).any(|p| p.holds(n));
        let alone: Vec<String> = self.desk.keyboards.keys().filter(|n| !held(n)).cloned().collect();
        for name in alone {
            let mut kc = c.clone();
            kc.offers = name == im;
            let (_, mut board) = self.split_told(&name);
            let shows = board.context(&name, &kc, learning);
            if name == im && shows && self.desk.sessions.get(&name).is_some_and(|s| s.is_english()) {
                offers = true;
            }
        }
        // a table's or 笔画's, made at its first key, has what is typed first beside this too
        self.owed |= (im::is_table(im) || im == im::STROKE) && !self.desk.keyboards.contains_key(im);
        for pair in [im::PINYIN, im::SHUANGPIN].into_iter().chain(im::TABLES) {
            if self.pair(pair).is_none() {
                continue;
            }
            let mut pc = c.clone();
            pc.offers = im == pair;
            let (p, mut board) = self.split_told(pair);
            p.expect("a pair").context(&mut board, &pc, learning);
        }
        self.forgotten();
        offers
    }

    // `FieldContext.latinAsksEnglish`
    fn latin_asks_english(&self) -> bool {
        self.settings.latin_words
            && self.parts.learner.borrow().use_habits
            && !self.parts.learner.borrow_mut().english_user().words().is_empty()
    }

    // `learner.settle`: a new typing day's counts remade as a field starts, not on a key, once the record is open;
    // what the disk refused tried again
    fn settle(&mut self) {
        if !self.parts.learner.borrow().is_open() {
            return;
        }
        let log = self.parts.learner.borrow_mut().log();
        super::learner::locked(&log).retry();
        let home = self.parts.lexicon.borrow().main.clone();
        if let Some(side) = home.borrow_mut().as_mut() {
            side.settle();
        }
    }

    /// The keyboard goes away: [catch_up](crate::learn::LearnLog::catch_up).
    pub fn put_away(&mut self) {
        if self.parts.learner.borrow().is_open() {
            let log = self.parts.learner.borrow_mut().log();
            super::learner::locked(&log).catch_up();
        }
    }

    pub fn fonts_told(&self) {
        self.parts.assets.fonts_told();
    }

    /// 「用我的输入习惯」.
    pub fn use_habits(&self) -> bool {
        self.parts.learner.borrow().use_habits
    }

    /// `useHabits =`, the switch: sessions are remade when it changes, but not under what is typed, which would be
    /// shown with nothing behind it: that goes on as it was, and is not learned. Turned off it ends what voice was
    /// followed.
    pub fn set_use_habits(&mut self, on: bool) {
        if !on {
            self.voice_edits_end();
        }
        if on == self.use_habits() {
            return;
        }
        self.parts.learner.borrow_mut().use_habits = on;
        if self.left == Left::Nothing {
            self.habits_done();
        } else {
            self.habits_due = true;
        }
    }

    /// `addWord`: false if [text] does not read as [pinyin].
    pub fn add_word(&mut self, text: &str, pinyin: &str) -> bool {
        let added = self.parts.lexicon.borrow_mut().add_word(text, pinyin);
        if added {
            self.drop_sessions();
        }
        added
    }

    /// `blockWord`: false if [text] does not read as [pinyin].
    pub fn block_word(&mut self, text: &str, pinyin: &str) -> bool {
        let blocked = {
            let mut learner = self.parts.learner.borrow_mut();
            self.parts.lexicon.borrow_mut().block_word(text, pinyin, &mut learner)
        };
        if blocked {
            self.drop_sessions();
        }
        blocked
    }

    /// `userWords(kind)`: added and learned dated as the record has them, blocked as listed.
    pub fn user_words(&mut self, kind: UserWordKind) -> Vec<UserWord> {
        let mut learner = self.parts.learner.borrow_mut();
        let words = self.parts.lexicon.borrow_mut().user_words(kind, &mut learner);
        if kind == UserWordKind::Blocked {
            return words;
        }
        let log = learner.log();
        let l = super::learner::locked(&log);
        crate::learn::control::lexicon_view::dated(l.state(), &words)
    }

    /// `userWordCounts`.
    pub fn user_word_counts(&mut self) -> HashMap<UserWordKind, usize> {
        let mut learner = self.parts.learner.borrow_mut();
        self.parts.lexicon.borrow_mut().user_word_counts(&mut learner)
    }

    /// The learner, for the management door and the dumps.
    pub fn learner(&self) -> &Rc<RefCell<Learner>> {
        &self.parts.learner
    }

    pub fn lexicon(&self) -> &Rc<RefCell<Lexicon<'d>>> {
        &self.parts.lexicon
    }
}

impl EngineHost for Engines<'_> {
    fn event(&mut self, im: &str, event: i32, arg: i32, learning: bool, payload: Option<&Action>) -> Snapshot {
        self.on_event(im, event, arg, learning, payload)
    }

    fn candidates(&mut self, im: &str, from: i32, count: i32) -> Vec<Choice> {
        Engines::candidates(self, im, from, count)
    }

    fn offers(&mut self, im: &str, index: i32) -> Offers {
        Engines::offers(self, im, index)
    }

    fn templates(&mut self, im: &str, from: i32, count: i32) -> Vec<Option<String>> {
        let name = self.shown_session(im);
        let Some(s) = self.desk.sessions.get_mut(&name) else { return Vec::new() };
        let found: Vec<_> = (0..count).map(|i| s.template(from.saturating_add(i))).collect();
        if found.iter().any(Option::is_some) { found } else { Vec::new() }
    }

    fn filled(&mut self, template: &str) -> Option<String> {
        self.parts.clock.typed(template)
    }

    fn settings(&mut self, settings: EngineSettings) {
        self.set_settings(settings);
    }

    fn learning(&mut self, im: Option<&str>, op: &LearningOp) -> LearningResult {
        self.apply(im, op)
    }

    fn order_notice_due(&mut self, im: &str) -> bool {
        // learned under the 五笔 typed with, 86's or 98's
        let of = (im == im::STROKE || im::is_table(im)).then(|| Engines::settings(self).table_of(im));
        of.is_some_and(|im| self.parts.learner.borrow_mut().order_notice_due(im))
    }

    fn order_notice_told(&mut self) {
        self.parts.learner.borrow_mut().order_notice_told();
    }
}

/// `OwnKeysTurn.isCode`: a layout's own keyboard's code, or a tap of one with its place.
pub fn is_own_keys_code(c: i32) -> bool {
    [CUSTOM_BLOCK, PLACES, SHUANGPIN_OWN, SHUANGPIN_PLACES].iter().any(|b| b.has(c))
        || table_board_of(c) == Some(im::TableBoard::Own)
}

// whether a hint of [im]'s may be a reading, which is drawn above the candidate; a table's is a code
fn hints_reading(im: &str) -> bool {
    matches!(im, im::PINYIN | im::SHUANGPIN)
}

// a user's scheme's file as it is now; None for the app's own
fn scheme_stat(files: Option<&dyn UserFiles>, id: &str) -> Option<(u64, i64)> {
    files.filter(|_| scheme_file::is_id(id)).and_then(|f| OwnSchemes::new(f).stat(id))
}

fn texts(strings: Vec<String>) -> Vec<Text> {
    strings.iter().map(|s| u16s(s)).collect()
}

#[cfg(test)]
mod tests {
    use super::super::learning_ops::tests::fixture;
    use super::*;

    #[test]
    fn what_a_commit_takes_back_past_the_bmp_is_whole_in_the_text_kept_for_a_flip() {
        for (before, deleted, after) in
            [("你𠮷", 1, "你好"), ("你𠮷𠀾", 2, "你好"), ("𠮷你", 1, "𠮷好"), ("𠮷", 9, "好")]
        {
            fixture(|e| {
                e.told = Some((Context::of(u16s(before)), true));
                let s = Snapshot::new(u16s("好"), Text::new(), Vec::new(), 0, false, false, true, false);
                e.wrote(&Snapshot { delete_before: deleted, ..s });
                let (c, _) = e.told.clone().expect("known still");
                assert_eq!(lossy(&c.before), after, "{deleted} of {before}");
            });
        }
    }
}
