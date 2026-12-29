// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `QuickPhrase` and `QuickPhraseHooks` (ime-core `host/QuickPhrase.kt`).

use std::collections::HashSet;
use std::sync::Arc;

use youmo_engine::phrase::{Now, Rate, TextVariables};
use youmo_engine::pinyin::NineKeyLetters;
use youmo_engine::text::{Text, u16s};

use crate::formatted_text::TextFormatFlag;
use crate::input_context::{Capability, InputContext};
use crate::key::{InvokeAction, InvokeActionEvent, Key, KeyEvent, KeyStates, KeySyms};
use crate::panel::{LayoutHint, TempOwner};
use crate::quickphrase_book::{Found, QuickPhraseBook, QuickPhraseEntry, excerpt};
use crate::quickphrase_keys;
use crate::temp_mode::{
    TempCandidate, TempCandidateList, TempComment, TempEvent, TempInputBuffer, TempMode, TempPanel, key_to_label,
    push_code_point, temp_keys,
};

/// `QuickPhraseHooks`' questions, set by the host as its settings change; its `used` and `add` are
/// [`TempEvent::Used`] and [`TempEvent::Add`].
pub struct QuickPhraseHooks {
    /// What the nine keys' digits are in a key (`QuickPhraseKeys`).
    pub nine_keys: NineKeyLetters,
    /// The layout's own grouped keyboard in use (`NineKeyLetters.current`).
    pub own_keys: Option<NineKeyLetters>,
    /// Not with the habits off (借手机): a notebook is private.
    pub with_mine: bool,
    pub now: Box<dyn Fn() -> i64 + Send>,
    /// [`Self::now`] in the user's zone, for an entry's variables.
    pub calendar: Box<dyn Fn() -> Now + Send>,
}

/// `QuickPhraseHooks.NONE`.
impl Default for QuickPhraseHooks {
    fn default() -> Self {
        Self {
            nine_keys: NineKeyLetters::standard().clone(),
            own_keys: None,
            with_mine: true,
            now: Box::new(|| {
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
            }),
            calendar: Box::new(|| Now::new(2026, 1, 1, 0, 0, 0)),
        }
    }
}

/// `QuickPhrase`'s texts, translated by the app.
#[derive(Clone, Debug)]
pub struct QuickPhraseStrings {
    pub aux: String,
    pub add: String,
    pub empty_hint: String,
}

impl Default for QuickPhraseStrings {
    fn default() -> Self {
        Self {
            aux: "Quick Phrase: ".into(),
            add: "+ Add".into(),
            empty_hint: "type a key, or tap + Add for your own".into(),
        }
    }
}

/// The book, first asked at the first lookup, so the caller can load it off the host thread.
pub type BookSource = Box<dyn Fn() -> Arc<QuickPhraseBook> + Send>;

#[derive(Default)]
struct State {
    active: bool,
    typed: bool,
    hint: Text,
    buffer: TempInputBuffer,
    // in step with buffer: edited through the methods below
    keys: Vec<HashSet<u32>>,
    list: Option<TempCandidateList>,
    // one for each candidate; None for ＋添加
    found: Vec<Option<Found>>,
    // the book's, while the user's entries are listed (nothing typed)
    folders: Vec<String>,
    // the one the list is viewed by; None: all together
    folder: Option<String>,
}

impl State {
    fn fresh() -> Self {
        Self { buffer: TempInputBuffer::new(MAX_SIZE), ..Self::default() }
    }

    fn backspace(&mut self) -> bool {
        let done = self.buffer.backspace();
        if done {
            self.keys.remove(self.buffer.cursor());
        }
        done
    }

    fn delete(&mut self) -> bool {
        let done = self.buffer.del();
        if done {
            self.keys.remove(self.buffer.cursor());
        }
        done
    }

    fn type_key(&mut self, shown: u32, can: HashSet<u32>) -> bool {
        let mut t = Text::new();
        push_code_point(&mut t, shown);
        let done = self.buffer.type_text(&t);
        if done {
            self.keys.insert(self.buffer.cursor() - 1, can);
        }
        done
    }

    fn nothing_typed_or_lit(&self) -> bool {
        self.buffer.is_empty() && self.list.as_ref().map_or(-1, |l| l.cursor_index()) < 0
    }
}

/// `IcProperty { State() }`: the buffer's size is set on first ask.
#[derive(Default)]
struct QuickPhraseIc(Option<State>);

fn state(ic: &mut InputContext) -> &mut State {
    ic.property::<QuickPhraseIc>().0.get_or_insert_with(State::fresh)
}

fn state_ref(ic: &InputContext) -> Option<&State> {
    ic.property_if_made::<QuickPhraseIc>().and_then(|s| s.0.as_ref())
}

const MAX_SIZE: usize = 30;

/// `TriggerKey` default.
pub const TRIGGER_KEYS: [Key; 2] =
    [Key::new(temp_keys::GRAVE, KeyStates::SUPER), Key::new(temp_keys::SEMICOLON, KeyStates::SUPER)];

/// `setSelectionKeys`.
fn selection_labels() -> Vec<Text> {
    (1..=10).map(|i| key_to_label(Key::of(KeySyms::DIGIT_0 + i % 10))).collect()
}

/// Quick input, fcitx's quick phrase temp mode ported: only the built-in table's matches (no callback providers,
/// so every match commits, the digits select) and no compose (Android's fcitx has no xkb). Added: the user's
/// entries listed with nothing typed, multi-letter keys (`QuickPhraseKeys`), entries committed as is.
pub struct QuickPhrase {
    book: BookSource,
    strings: QuickPhraseStrings,
    pub hooks: QuickPhraseHooks,
}

impl QuickPhrase {
    pub fn new(book: BookSource, strings: QuickPhraseStrings, hooks: QuickPhraseHooks) -> Self {
        Self { book, strings, hooks }
    }

    /// A lookup before it is read waits for it.
    pub fn reload(&mut self, book: BookSource) {
        self.book = book;
    }

    /// If the mode is on in `ic`; what is typed, the page and the lit one stay.
    pub fn refresh(&mut self, ic: &mut InputContext, out: &mut Vec<TempEvent>) {
        let s = state(ic);
        if s.active {
            let kept = s.list.take();
            self.update_ui(ic, kept, out);
        }
    }

    /// None for ＋添加, or none.
    pub fn entry_at(&self, ic: &InputContext, global_index: usize) -> Option<Found> {
        state_ref(ic).filter(|s| s.active).and_then(|s| s.found.get(global_index).cloned().flatten())
    }

    /// The folders the open list can be viewed by one at a time ("" 未分类), the settings page's order: none where its
    /// entries are all in one, or a key is typed.
    pub fn list_folders(&self, ic: &InputContext) -> Vec<String> {
        let folders = state_ref(ic).filter(|s| s.active).map(|s| s.folders.clone()).unwrap_or_default();
        if folders.len() < 2 { Vec::new() } else { folders }
    }

    /// The candidates of the open list whose entries are in `folder`, ＋添加 last, as they are now.
    pub fn list_rows(&self, ic: &InputContext, folder: &str) -> Vec<usize> {
        let Some(s) = state_ref(ic).filter(|s| s.active) else { return Vec::new() };
        let of = |f: &Option<Found>| f.as_ref().is_none_or(|f| f.folder == folder);
        s.found.iter().enumerate().filter(|(_, f)| of(f)).map(|(i, _)| i).collect()
    }

    /// The folder [turn_folder](Self::turn_folder) has the open list viewed by; None: all together.
    pub fn list_folder(&self, ic: &InputContext) -> Option<String> {
        state_ref(ic).filter(|s| s.active).and_then(|s| s.folder.clone())
    }

    /// The open list of the next of [list_folders](Self::list_folders) alone, or the one before, all together coming
    /// before the first and after the last. For a list turned by keys: its pages and its lit entry are the folder's.
    pub fn turn_folder(&mut self, ic: &mut InputContext, next: bool, out: &mut Vec<TempEvent>) {
        let folders = self.list_folders(ic);
        if folders.is_empty() {
            return;
        }
        let s = state(ic);
        let now = s.folder.as_ref().and_then(|f| folders.iter().position(|g| g == f)).map_or(0, |i| i + 1);
        let places = folders.len() + 1;
        let to = (now + if next { 1 } else { places - 1 }) % places;
        s.folder = to.checked_sub(1).map(|i| folders[i].clone());
        self.update_ui(ic, None, out);
    }

    /// `QuickPhraseTempMode::trigger`; fcitx's text/prefix/key arguments only come from pinyin's hand-off, never here.
    pub fn start(&mut self, ic: &mut InputContext, out: &mut Vec<TempEvent>) {
        let s = state(ic);
        s.typed = false;
        s.active = true;
        s.folder = None;
        s.buffer.clear();
        s.keys.clear();
        self.update_ui(ic, None, out);
    }

    /// `updateUI`; `kept`'s page and lit candidate are kept where they still are.
    fn update_ui(&mut self, ic: &mut InputContext, kept: Option<TempCandidateList>, out: &mut Vec<TempEvent>) {
        let book = (self.book)();
        let with_mine = self.hooks.with_mine;
        let now = (self.hooks.calendar)();
        let s = state(ic);
        let empty = s.buffer.is_empty();
        // its last entry was deleted
        s.folder = s.folder.take().filter(|f| book.folders().contains(f));
        let of = |e: &&QuickPhraseEntry| s.folder.as_ref().is_none_or(|f| e.folder == *f);
        let found: Vec<Option<Found>> = if empty {
            let mine = || book.mine().iter().filter(of).map(|e| Some(Found::of(e))).chain([None]).collect();
            // the built-in tables are thousands, not listed
            if with_mine { mine() } else { Vec::new() }
        } else {
            book.find(&s.keys, with_mine).into_iter().map(Some).collect()
        };
        s.list = if found.is_empty() {
            None
        } else {
            let words =
                found.iter().map(|f| f.as_ref().map_or_else(|| self.add_candidate(), |f| candidate(f, &now))).collect();
            let mut list =
                TempCandidateList::new(words, temp_keys::PAGE_SIZE, selection_labels(), LayoutHint::NotSet, true);
            if list.total_size() > 0 && !empty {
                list.set_global_cursor_index(0);
            }
            if let Some(old) = kept {
                keep(&mut list, &old);
            }
            Some(list)
        };
        s.found = found;
        s.folders = if empty && with_mine { book.folders().to_vec() } else { Vec::new() };
        let none_yet = with_mine && book.mine().is_empty();
        s.hint = if empty && none_yet { u16s(&self.strings.empty_hint) } else { Text::new() };
        self.show(ic, out);
    }

    fn add_candidate(&self) -> TempCandidate {
        TempCandidate::new(u16s(&self.strings.add), TempComment::Text(Text::new()), true, false)
    }

    fn show(&self, ic: &mut InputContext, out: &mut Vec<TempEvent>) {
        // capabilityFlags(), the preedit flag masked as setEnablePreedit left it
        let client = ic.has(Capability::PREEDIT);
        let s = state(ic);
        let format = if client { TextFormatFlag::UNDERLINE } else { TextFormatFlag::NO_FLAG };
        let input = s.buffer.user_input();
        let preedit = crate::FormattedText {
            flags: if input.is_empty() { vec![] } else { vec![format] },
            strings: if input.is_empty() { vec![] } else { vec![input] },
            cursor: s.buffer.cursor_in_string(),
        };
        let mut aux = u16s(&self.strings.aux);
        if !s.typed {
            aux.extend_from_slice(&s.hint);
        }
        let aux = temp_keys::text(aux, 0, -1);
        let candidates = s.list.as_ref().map(|_| TempOwner::QuickPhrase);
        let panel = if client {
            TempPanel { client_preedit: preedit, aux_up: aux, candidates, quick_phrase: true, ..TempPanel::default() }
        } else {
            TempPanel { preedit, aux_up: aux, candidates, quick_phrase: true, ..TempPanel::default() }
        };
        out.push(TempEvent::ShowPanel(panel));
    }

    fn select_page(&mut self, ic: &mut InputContext, index: i32, out: &mut Vec<TempEvent>) {
        let global = state(ic).list.as_ref().map(|l| l.global(index));
        if let Some(g) = global {
            self.select(ic, g as usize, out);
        }
    }
}

/// What a key does to the list, done to it as far as the list goes.
enum ListStep {
    Select(i32),
    Show,
    Used,
    Pass,
}

fn list_step(s: &mut State, key: Key) -> ListStep {
    let empty = s.buffer.is_empty();
    let Some(list) = s.list.as_mut() else { return ListStep::Pass };
    // nothing typed, a digit is a key's: the list is the whole notebook, not a page
    let idx = if empty { -1 } else { temp_keys::digit_selection(key, 0) };
    if idx >= 0 && idx < list.size() {
        return ListStep::Select(idx);
    }
    if key.sym == KeySyms::SPACE && key.states == 0 && list.total_size() > 0 {
        let lit = list.cursor_index();
        return if lit >= 0 { ListStep::Select(lit) } else { ListStep::Used };
    }
    if temp_keys::check(key, temp_keys::PREV_PAGE) {
        if list.has_prev() {
            list.prev();
            return ListStep::Show;
        }
        if list.used_next_before() {
            return ListStep::Used;
        }
    }
    if temp_keys::check(key, temp_keys::NEXT_PAGE) {
        if list.has_next() {
            list.next();
            return ListStep::Show;
        }
        if list.used_next_before() {
            return ListStep::Used;
        }
    }
    if list.total_size() > 0 && temp_keys::check(key, temp_keys::PREV_CANDIDATE) {
        list.prev_candidate();
        return ListStep::Show;
    }
    if list.total_size() > 0 && temp_keys::check(key, temp_keys::NEXT_CANDIDATE) {
        list.next_candidate();
        return ListStep::Show;
    }
    ListStep::Pass
}

fn keep(list: &mut TempCandidateList, old: &TempCandidateList) {
    while list.current_page() < old.current_page() && list.has_next() {
        list.next();
    }
    if old.global_cursor_index() >= 0 {
        list.set_global_cursor_index(old.global_cursor_index().min(list.total_size() - 1));
    }
}

fn candidate(f: &Found, now: &Now) -> TempCandidate {
    if !f.mine {
        return TempCandidate::new(u16s(&f.content), TempComment::Text(u16s(&f.key)), true, false);
    }
    // as is, so no traditional; its note tells `#wz` 百度 from `#wz` 新浪
    let note = if f.note.is_empty() { &f.key } else { &f.note };
    let text = u16s(&excerpt::of(&f.typed(now), excerpt::WIDTH));
    let template = Some(&f.content).filter(|t| f.variables && TextVariables::rate(t) != Rate::Still).cloned();
    TempCandidate::new(text, TempComment::Text(u16s(note)), true, true).of(template)
}

impl QuickPhrase {
    /// An entry of variables, `content`, as the list shows it now.
    pub fn listed(&self, content: &str) -> Text {
        u16s(&excerpt::of(&TextVariables::expand(content, &(self.hooks.calendar)()), excerpt::WIDTH))
    }
}

impl TempMode for QuickPhrase {
    fn owner(&self) -> TempOwner {
        TempOwner::QuickPhrase
    }

    /// A key reads its code (`QuickPhraseKeys`), not the letter `TempModeManager` would make it.
    fn reads_codes(&self) -> bool {
        true
    }

    fn is_active(&self, ic: &InputContext) -> bool {
        state_ref(ic).is_some_and(|s| s.active)
    }

    fn triggered_by(&self, key: Key) -> bool {
        TRIGGER_KEYS.iter().any(|&t| temp_keys::check(key, t))
    }

    /// `triggerTempMode`.
    fn trigger(&mut self, ic: &mut InputContext, e: &KeyEvent, out: &mut Vec<TempEvent>) -> bool {
        if e.release || !self.triggered_by(e.key()) {
            return false;
        }
        self.start(ic, out);
        true
    }

    /// `keyEvent`: true when the key was used.
    fn key_event(&mut self, ic: &mut InputContext, e: &KeyEvent, out: &mut Vec<TempEvent>) -> bool {
        if e.release {
            return false;
        }
        let key = e.key();
        // nothing typed or lit: Space leaves and types itself, never a whole entry by mistake
        if key.sym == KeySyms::SPACE && key.states == 0 && state(ic).nothing_typed_or_lit() {
            self.reset(ic, out);
            out.push(TempEvent::Commit(u16s(" ")));
            return true;
        }
        match list_step(state(ic), key) {
            ListStep::Select(i) => {
                self.select_page(ic, i, out);
                return true;
            }
            ListStep::Show => {
                self.show(ic, out);
                return true;
            }
            ListStep::Used => return true,
            ListStep::Pass => {}
        }
        if key.is_modifier() || key.has_modifier() {
            return false;
        }
        let s = state(ic);
        match key.sym {
            KeySyms::ESCAPE => {
                self.reset(ic, out);
                return true;
            }
            KeySyms::RETURN | KeySyms::KP_ENTER => {
                if !s.buffer.is_empty() {
                    out.push(TempEvent::Commit(s.buffer.user_input()));
                }
                self.reset(ic, out);
                return true;
            }
            KeySyms::BACKSPACE | KeySyms::DELETE => {
                let back = key.sym == KeySyms::BACKSPACE;
                if s.buffer.is_empty() {
                    self.reset(ic, out);
                } else if if back { s.backspace() } else { s.delete() } {
                    if s.buffer.is_empty() {
                        self.reset(ic, out);
                    } else {
                        self.update_ui(ic, None, out);
                    }
                }
                return true;
            }
            _ => {}
        }
        if !s.buffer.is_empty() {
            let (cursor, size) = (s.buffer.cursor() as i32, s.buffer.size() as i32);
            let move_to = match key.sym {
                temp_keys::HOME | temp_keys::KP_HOME => 0,
                temp_keys::END | temp_keys::KP_END => size,
                temp_keys::LEFT | temp_keys::KP_LEFT => (cursor - 1).max(0),
                temp_keys::RIGHT | temp_keys::KP_RIGHT => (cursor + 1).min(size),
                _ => -1,
            };
            if move_to >= 0 {
                s.buffer.set_cursor(move_to);
                self.update_ui(ic, None, out);
                return true;
            }
        }
        let chr = KeySyms::to_unicode(key.sym);
        if chr == 0 {
            s.buffer.type_text(&[]);
        } else {
            // a keyboard's own code that is no key's types nothing and leaves the mode untouched
            let Some(typed) = quickphrase_keys::of(chr, &self.hooks.nine_keys, self.hooks.own_keys.as_ref()) else {
                return true;
            };
            s.type_key(typed.shown, typed.can);
        }
        s.typed = true;
        self.update_ui(ic, None, out);
        true
    }

    /// `invokeAction`: a tap in what is typed, in the field or the code row, moves the buffer's cursor; any other action
    /// leaves the mode.
    fn invoke_action(&mut self, ic: &mut InputContext, e: &InvokeActionEvent, out: &mut Vec<TempEvent>) -> bool {
        if e.cursor < 0 || e.action != InvokeAction::LeftClick {
            self.reset(ic, out);
            return true;
        }
        state(ic).buffer.set_cursor(e.cursor);
        self.update_ui(ic, None, out);
        true
    }

    /// `reset`.
    fn reset(&mut self, ic: &mut InputContext, out: &mut Vec<TempEvent>) {
        let s = state(ic);
        s.active = false;
        s.typed = false;
        s.buffer.clear();
        s.keys.clear();
        s.found = Vec::new();
        s.list = None;
        out.push(TempEvent::ShowPanel(TempPanel::default()));
    }

    fn list<'a>(&self, ic: &'a InputContext) -> Option<&'a TempCandidateList> {
        state_ref(ic).and_then(|s| s.list.as_ref())
    }

    fn list_mut<'a>(&self, ic: &'a mut InputContext) -> Option<&'a mut TempCandidateList> {
        state(ic).list.as_mut()
    }

    fn select(&mut self, ic: &mut InputContext, global_index: usize, out: &mut Vec<TempEvent>) {
        let Some(found) = state(ic).found.get(global_index).cloned() else { return };
        match found {
            None => {
                self.reset(ic, out);
                out.push(TempEvent::Add);
            }
            Some(f) if !f.mine => {
                out.push(TempEvent::Commit(u16s(&f.content)));
                self.reset(ic, out);
            }
            Some(f) => {
                out.push(TempEvent::CommitAsIs(u16s(&f.typed(&(self.hooks.calendar)()))));
                // a password field's use is not kept: nothing typed in one leaves a trace
                if !ic.has(Capability::PASSWORD_OR_SENSITIVE) {
                    let at = (self.hooks.now)();
                    let entry = f.entry();
                    (self.book)().use_entry(&entry, at);
                    out.push(TempEvent::Used(entry, at));
                }
                self.reset(ic, out);
            }
        }
    }
}
