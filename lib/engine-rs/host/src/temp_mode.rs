// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `TempMode`, `TempModeManager` (ime-core `host/TempMode.kt`) and `TempModeSupport.kt`: `TempModeHost`,
//! `TempPanel`, `TempCandidate`, `TempCandidateList`, `TempInputBuffer`, `TempKeys`.
//!
//! What a mode asks of the host comes back as [`TempEvent`]s in the order the Kotlin mode makes those calls. A
//! candidate's `select` closure is the owning mode's [`TempMode::select`] at the candidate's global index.

use std::sync::Arc;

use youmo_engine::pinyin::NineKeyLetters;
use youmo_engine::runtime::keyboard::{STROKES, typed_letter};
use youmo_engine::text::{Text, u16s};

use crate::FormattedText;
use crate::charselect::CharSelectData;
use crate::input_context::InputContext;
use crate::key::{InvokeActionEvent, Key, KeyEvent, KeyStates, KeySyms};
use crate::panel::{LayoutHint, TempOwner};
use crate::quickphrase_book::QuickPhraseEntry;

/// `TempModeHost`'s calls and the quick phrase hooks that act (`used`, `add`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TempEvent {
    /// Through the commit filters.
    Commit(Text),
    /// Past the commit filters (traditional, full width): the user's own quick phrase.
    CommitAsIs(Text),
    /// `TempPanel::EMPTY` when it leaves: fcitx resets the panel, and the engine's comes back with its next event.
    ShowPanel(TempPanel),
    /// `QuickPhraseHooks.used`: never in a password field.
    Used(QuickPhraseEntry, i64),
    /// `QuickPhraseHooks.add`.
    Add,
}

/// `TempPanel`: `client_preedit` goes in the editor when the context has `Capability::PREEDIT`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TempPanel {
    pub preedit: FormattedText,
    pub client_preedit: FormattedText,
    pub aux_up: FormattedText,
    /// The mode's list as it is now ([`TempMode::list`]).
    pub candidates: Option<TempOwner>,
    /// The app lists its candidates a row each and opens one long pressed.
    pub quick_phrase: bool,
}

/// `TempCandidate.comment`: computed on read for Unicode's names, a prefix matching thousands.
#[derive(Clone)]
pub enum TempComment {
    Text(Text),
    Name(Arc<CharSelectData>, u32),
}

impl std::fmt::Debug for TempComment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Text(t) => f.debug_tuple("Text").field(t).finish(),
            Self::Name(_, c) => f.debug_tuple("Name").field(c).finish(),
        }
    }
}

/// `TempCandidate`: `selectable` false is display only (`select` null).
#[derive(Clone, Debug)]
pub struct TempCandidate {
    pub text: Text,
    comment: TempComment,
    pub selectable: bool,
    pub as_is: bool,
    /// The variables text `text` was filled in from.
    pub template: Option<String>,
}

impl TempCandidate {
    pub fn new(text: Text, comment: TempComment, selectable: bool, as_is: bool) -> Self {
        Self { text, comment, selectable, as_is, template: None }
    }

    pub fn of(self, template: Option<String>) -> Self {
        Self { template, ..self }
    }

    pub fn comment(&self) -> Text {
        match &self.comment {
            TempComment::Text(t) => t.clone(),
            TempComment::Name(d, c) => u16s(&d.name(*c)),
        }
    }
}

/// `TempCandidateList.REGULAR_LABEL_SIZE`.
pub const REGULAR_LABEL_SIZE: usize = 10;

/// `TempCandidateList`: the part of fcitx's `CommonCandidateList` the temp modes and punctuation use: pages, a
/// global cursor that wraps, paging that resets it or not; no placeholders, `cursorKeepInSamePage` off.
#[derive(Clone, Debug)]
pub struct TempCandidateList {
    pub candidates: Vec<TempCandidate>,
    pub page_size: i32,
    labels: Vec<Text>,
    pub layout_hint: LayoutHint,
    reset_cursor_after_paging: bool,
    current_page: i32,
    global_cursor_index: i32,
    used_next_before: bool,
}

impl TempCandidateList {
    /// `labels`: `key_to_label`'s, padded to 10 with "".
    pub fn new(
        candidates: Vec<TempCandidate>,
        page_size: i32,
        mut labels: Vec<Text>,
        layout_hint: LayoutHint,
        reset_cursor_after_paging: bool,
    ) -> Self {
        while labels.len() < REGULAR_LABEL_SIZE {
            labels.push(Text::new());
        }
        Self {
            candidates,
            page_size,
            labels,
            layout_hint,
            reset_cursor_after_paging,
            current_page: 0,
            global_cursor_index: -1,
            used_next_before: false,
        }
    }

    pub fn current_page(&self) -> i32 {
        self.current_page
    }

    /// -1 for none.
    pub fn global_cursor_index(&self) -> i32 {
        self.global_cursor_index
    }

    /// Up on the first page is still used once Down has been.
    pub fn used_next_before(&self) -> bool {
        self.used_next_before
    }

    pub fn total_size(&self) -> i32 {
        self.candidates.len() as i32
    }

    pub fn size(&self) -> i32 {
        (self.total_size() - self.current_page * self.page_size).clamp(0, self.page_size)
    }

    pub fn total_pages(&self) -> i32 {
        (self.total_size() + self.page_size - 1) / self.page_size
    }

    pub fn has_prev(&self) -> bool {
        self.current_page > 0
    }

    pub fn has_next(&self) -> bool {
        self.current_page + 1 < self.total_pages()
    }

    /// -1 when it is elsewhere or none.
    pub fn cursor_index(&self) -> i32 {
        if self.global_cursor_index >= 0 && self.global_cursor_index / self.page_size == self.current_page {
            self.global_cursor_index % self.page_size
        } else {
            -1
        }
    }

    /// The page's; panics out of range, as Kotlin's `require`.
    pub fn candidate(&self, index: i32) -> &TempCandidate {
        assert!((0..self.size()).contains(&index), "invalid index {index}");
        &self.candidates[(self.current_page * self.page_size + index) as usize]
    }

    /// The page's index as a global one.
    pub fn global(&self, index: i32) -> i32 {
        self.current_page * self.page_size + index
    }

    pub fn label(&self, index: usize) -> &[u16] {
        &self.labels[index]
    }

    pub fn set_global_cursor_index(&mut self, index: i32) {
        assert!(index < self.total_size(), "invalid global index {index}");
        self.global_cursor_index = if index < 0 { -1 } else { index };
    }

    pub fn prev(&mut self) {
        if self.has_prev() {
            self.set_page(self.current_page - 1);
        }
    }

    pub fn next(&mut self) {
        if !self.has_next() {
            return;
        }
        self.set_page(self.current_page + 1);
        self.used_next_before = true;
    }

    pub fn prev_candidate(&mut self) {
        self.move_cursor(true);
    }

    pub fn next_candidate(&mut self) {
        self.move_cursor(false);
    }

    /// `moveCursor` with nothing a placeholder.
    fn move_cursor(&mut self, prev: bool) {
        if self.total_size() <= 0 || self.size() <= 0 {
            return;
        }
        if self.cursor_index() < 0 {
            let at = self.current_page * self.page_size + if prev { self.size() - 1 } else { 0 };
            self.set_global_cursor_index(at);
            return;
        }
        let moved = self.global_cursor_index + if prev { -1 } else { 1 };
        self.global_cursor_index = if moved < 0 {
            self.total_size() - 1
        } else if moved >= self.total_size() {
            0
        } else {
            moved
        };
        self.set_page(self.global_cursor_index / self.page_size);
    }

    /// `setPage` and `fixCursorAfterPaging`.
    fn set_page(&mut self, page: i32) {
        if page == self.current_page {
            return;
        }
        let old = self.cursor_index();
        self.current_page = page;
        if old >= 0 && self.reset_cursor_after_paging {
            self.global_cursor_index = page * self.page_size;
        }
    }
}

/// `keyToLabel` (not Apple) for a character key: modifiers as C-/A-/S-/M-, the character, ". ".
pub fn key_to_label(key: Key) -> Text {
    if key.sym == temp_keys::NONE {
        return Text::new();
    }
    let mut s = String::new();
    for (bit, name) in
        [(KeyStates::CTRL, "C-"), (KeyStates::ALT, "A-"), (KeyStates::SHIFT, "S-"), (KeyStates::SUPER, "M-")]
    {
        if key.states & bit != 0 {
            s.push_str(name);
        }
    }
    let mut out = u16s(&s);
    push_code_point(&mut out, KeySyms::to_unicode(key.sym) as u32);
    out.extend(u16s(". "));
    out
}

/// `appendCodePoint`, a lone surrogate as itself.
pub fn push_code_point(out: &mut Text, c: u32) {
    match char::from_u32(c) {
        Some(ch) => {
            let mut b = [0u16; 2];
            out.extend_from_slice(ch.encode_utf16(&mut b));
        }
        None => out.push(c as u16),
    }
}

/// `TempInputBuffer`: fcitx's `InputBuffer` as the temp modes use it: code points with a cursor, at most `max_size`.
#[derive(Clone, Debug, Default)]
pub struct TempInputBuffer {
    max_size: usize,
    chars: Vec<u32>,
    cursor: usize,
}

impl TempInputBuffer {
    pub fn new(max_size: usize) -> Self {
        Self { max_size, chars: Vec::new(), cursor: 0 }
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn size(&self) -> usize {
        self.chars.len()
    }

    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    pub fn user_input(&self) -> Text {
        let mut out = Text::new();
        for &c in &self.chars {
            push_code_point(&mut out, c);
        }
        out
    }

    /// In UTF-16 units, what [`FormattedText`] counts.
    pub fn cursor_in_string(&self) -> i32 {
        self.chars[..self.cursor].iter().map(|&c| if c >= 0x10000 { 2 } else { 1 }).sum()
    }

    /// `typeImpl`: false past `max_size`; code points as Java's `codePoints` reads them.
    pub fn type_text(&mut self, text: &[u16]) -> bool {
        let typed: Vec<u32> = youmo_engine::text::code_points(text).collect();
        if self.max_size > 0 && typed.len() + self.size() > self.max_size {
            return false;
        }
        let n = typed.len();
        self.chars.splice(self.cursor..self.cursor, typed);
        self.cursor += n;
        true
    }

    pub fn backspace(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor -= 1;
        self.chars.remove(self.cursor);
        true
    }

    pub fn del(&mut self) -> bool {
        if self.cursor >= self.size() {
            return false;
        }
        self.chars.remove(self.cursor);
        true
    }

    /// fcitx's `setCursor` checks the old cursor, so a position past the end ran off the buffer; capped here.
    pub fn set_cursor(&mut self, position: i32) {
        self.cursor = position.clamp(0, self.size() as i32) as usize;
    }

    pub fn clear(&mut self) {
        self.chars.clear();
        self.cursor = 0;
    }
}

/// `TempKeys`: keysyms and checks the temp modes need beyond [`KeySyms`].
pub mod temp_keys {
    use super::*;

    pub const NONE: i32 = 0;
    pub const VOID_SYMBOL: i32 = 0xffffff;
    pub const GRAVE: i32 = 0x0060;
    pub const SEMICOLON: i32 = 0x003b;
    pub const HOME: i32 = 0xff50;
    pub const LEFT: i32 = KeySyms::LEFT;
    pub const UP: i32 = 0xff52;
    pub const RIGHT: i32 = KeySyms::RIGHT;
    pub const DOWN: i32 = 0xff54;
    pub const END: i32 = 0xff57;
    pub const KP_HOME: i32 = 0xff95;
    pub const KP_LEFT: i32 = 0xff96;
    pub const KP_RIGHT: i32 = 0xff98;
    pub const KP_END: i32 = 0xff9c;
    /// fcitx's `DefaultPrevPage` and kin, constants here.
    pub const PREV_PAGE: Key = Key::new(UP, 0);
    pub const NEXT_PAGE: Key = Key::new(DOWN, 0);
    pub const PREV_CANDIDATE: Key = Key::new(KeySyms::TAB, KeyStates::SHIFT);
    pub const NEXT_CANDIDATE: Key = Key::new(KeySyms::TAB, 0);
    /// fcitx's `DefaultPageSize`, a constant here.
    pub const PAGE_SIZE: i32 = 5;

    const HELD: i32 = KeyStates::CTRL_ALT_SHIFT | KeyStates::SUPER | KeyStates::MOD3;

    /// `Key::check` for keys none of which is a modifier: the same sym and Ctrl/Alt/Shift/Super/Mod3.
    pub fn check(key: Key, target: Key) -> bool {
        if target.sym == NONE || target.sym == VOID_SYMBOL {
            return false;
        }
        target.sym == key.sym && target.states == key.states & HELD
    }

    /// `Key::digit`.
    pub fn digit(key: Key) -> i32 {
        if key.states != 0 {
            -1
        } else if (KeySyms::DIGIT_0..=KeySyms::DIGIT_9).contains(&key.sym) {
            key.sym - KeySyms::DIGIT_0
        } else if (KeySyms::KP_0..=KeySyms::KP_9).contains(&key.sym) {
            key.sym - KeySyms::KP_0
        } else {
            -1
        }
    }

    /// `Key::digitSelection`: 1 is 0, …, 0 is 9, with exactly `states` held.
    pub fn digit_selection(key: Key, states: i32) -> i32 {
        if key.states & HELD != states {
            return -1;
        }
        let idx = digit(Key::of(key.sym));
        if idx >= 0 { (idx + 9) % 10 } else { -1 }
    }

    /// `Text::append`.
    pub fn text(s: Text, flags: i32, cursor: i32) -> FormattedText {
        FormattedText::of(s, flags, cursor)
    }
}

/// `TempMode`: fcitx's; while active it gets every key and invoke action ahead of the engine.
pub trait TempMode {
    fn owner(&self) -> TempOwner;

    fn is_active(&self, ic: &InputContext) -> bool;

    /// Whether a press of `key`, normalized, opens it.
    fn triggered_by(&self, key: Key) -> bool;

    /// `e` normalized, untaken before PostInputMethod, releases too; starting, the mode activates and the key is
    /// filtered and accepted.
    fn trigger(&mut self, ic: &mut InputContext, e: &KeyEvent, out: &mut Vec<TempEvent>) -> bool;

    /// False hands it back to the application.
    fn key_event(&mut self, ic: &mut InputContext, e: &KeyEvent, out: &mut Vec<TempEvent>) -> bool;

    /// A tap in the code row.
    fn invoke_action(&mut self, ic: &mut InputContext, e: &InvokeActionEvent, out: &mut Vec<TempEvent>) -> bool;

    /// Focus out, reset or an input method switch while active.
    fn reset(&mut self, ic: &mut InputContext, out: &mut Vec<TempEvent>);

    /// As it came, not as `typed_letter`'s letter.
    fn reads_codes(&self) -> bool {
        false
    }

    /// The list its panel shows.
    fn list<'a>(&self, ic: &'a InputContext) -> Option<&'a TempCandidateList>;

    fn list_mut<'a>(&self, ic: &'a mut InputContext) -> Option<&'a mut TempCandidateList>;

    /// A candidate's `select`, at its global index; a display-only one does nothing.
    fn select(&mut self, ic: &mut InputContext, global_index: usize, out: &mut Vec<TempEvent>);
}

/// `TempModeManager`, over the modes in fcitx's registration order: the first active mode owns the keys.
pub mod temp_mode_manager {
    use super::*;

    /// PreInputMethod: an active mode filters every key; a grouped keyboard's code arrives as its letter (its
    /// private use code is no text), `own` the layout's own grouped keyboard in use.
    pub fn key_event(
        modes: &mut [&mut dyn TempMode],
        ic: &mut InputContext,
        e: &mut KeyEvent,
        own: Option<&NineKeyLetters>,
        out: &mut Vec<TempEvent>,
    ) {
        let Some(mode) = modes.iter_mut().find(|m| m.is_active(ic)) else { return };
        e.filter();
        let code = KeySyms::to_unicode(e.key().sym);
        // a stroke drawn (笔画筛选) filters no mode's: swallowed, the app would type its private-use character
        if STROKES.has(code) {
            e.accept();
            return;
        }
        // 重输 (the nine keys' virtual Clear) is the modes' Escape: as a code it is U+000B, which they would type
        let instead = if e.key().sym == KeySyms::CLEAR {
            Some(KeySyms::ESCAPE)
        } else if mode.reads_codes() {
            None
        } else {
            typed_letter(code, own).map(|l| KeySyms::from_unicode(l as i32))
        };
        // the mode gets a letter's key, its use the one's that came
        let used = match instead {
            None => mode.key_event(ic, e, out),
            Some(sym) => {
                let seen = KeyEvent::new(
                    Key::new(sym, e.orig_key().states),
                    e.release,
                    e.is_virtual,
                    e.timestamp,
                    e.payload.clone(),
                );
                mode.key_event(ic, &seen, out)
            }
        };
        if used {
            e.accept();
        }
    }

    pub fn invoke_action(
        modes: &mut [&mut dyn TempMode],
        ic: &mut InputContext,
        e: &mut InvokeActionEvent,
        out: &mut Vec<TempEvent>,
    ) {
        let Some(mode) = modes.iter_mut().find(|m| m.is_active(ic)) else { return };
        e.filter();
        if mode.invoke_action(ic, e, out) {
            e.accept();
        }
    }

    /// PostInputMethod: the first mode `e` triggers.
    pub fn check_trigger(
        modes: &mut [&mut dyn TempMode],
        ic: &mut InputContext,
        e: &mut KeyEvent,
        out: &mut Vec<TempEvent>,
    ) {
        if modes.iter_mut().any(|m| m.trigger(ic, e, out)) {
            e.filter_and_accept();
        }
    }

    /// Every active mode resets.
    pub fn reset(modes: &mut [&mut dyn TempMode], ic: &mut InputContext, out: &mut Vec<TempEvent>) {
        for m in modes.iter_mut() {
            if m.is_active(ic) {
                m.reset(ic, out);
            }
        }
    }
}
