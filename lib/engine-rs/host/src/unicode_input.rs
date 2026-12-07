// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `UnicodeInput` and `UnicodeStrings` (ime-core `host/UnicodeInput.kt`).

use std::sync::{Arc, OnceLock};

use youmo_engine::text::{Text, code_points, u16s};

use crate::FormattedText;
use crate::charselect::{CharNames, CharSelectData};
use crate::formatted_text::TextFormatFlag;
use crate::input_context::{Capability, InputContext};
use crate::key::{InvokeActionEvent, Key, KeyEvent, KeyStates, KeySyms};
use crate::panel::{LayoutHint, TempOwner};
use crate::temp_mode::{
    TempCandidate, TempCandidateList, TempComment, TempEvent, TempInputBuffer, TempMode, TempPanel, key_to_label,
    push_code_point, temp_keys,
};

/// `UnicodeStrings`: the mode's texts, translated by the app.
#[derive(Clone, Debug)]
pub struct UnicodeStrings {
    pub aux: String,
    pub hint: String,
    pub names: CharNames,
}

impl Default for UnicodeStrings {
    fn default() -> Self {
        Self {
            aux: "Unicode: ".into(),
            hint: "(Type to search unicode by code or description)".into(),
            names: CharNames::default(),
        }
    }
}

/// Runs a job off the host thread.
pub type Background = Box<dyn Fn(Box<dyn FnOnce() + Send>) + Send>;

/// The index is built on its own thread; a key typed meanwhile waits on it.
pub fn own_thread() -> Background {
    Box::new(|job| {
        let _ = std::thread::Builder::new().name("host-unicode".into()).spawn(job);
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    Off,
    Search,
    Direct,
}

#[derive(Default)]
struct State {
    active: bool,
    mode: Mode,
    buffer: Option<TempInputBuffer>,
    list: Option<TempCandidateList>,
}

impl State {
    fn buffer(&mut self) -> &mut TempInputBuffer {
        self.buffer.get_or_insert_with(|| TempInputBuffer::new(MAX_SIZE))
    }
}

fn state(ic: &mut InputContext) -> &mut State {
    ic.property::<State>()
}

const MAX_SIZE: usize = 30;
const CLIPBOARD_LIMIT: usize = 20;
const COMMIT_KEYS: [i32; 4] = [KeySyms::SPACE, KeySyms::KP_SPACE, KeySyms::RETURN, KeySyms::KP_ENTER];
/// `TriggerKey` and `DirectUnicodeMode` defaults.
pub const SEARCH_KEY: Key = Key::new('U' as i32, KeyStates::CTRL_ALT_SHIFT);
pub const DIRECT_KEY: Key = Key::new('U' as i32, KeyStates::CTRL | KeyStates::SHIFT);

/// Alt+1 … Alt+0.
fn search_labels() -> Vec<Text> {
    (1..=10).map(|i| key_to_label(Key::new(KeySyms::DIGIT_0 + i % 10, KeyStates::ALT))).collect()
}

/// `utf8::UCS4IsValid`, on fcitx's unsigned value.
pub fn is_valid(code: u32) -> bool {
    code < 0x110000 && code & 0xFFFF_F800 != 0xD800
}

/// `bufferIsValid`: as `std::stoi` reads it (past `int`, invalid), and a character; None when not.
pub fn code_of(hex: &[u16]) -> Option<u32> {
    let s = String::from_utf16(hex).ok()?;
    if s.starts_with(['+', '-']) {
        return None;
    }
    let v = u128::from_str_radix(&s, 16).ok()?;
    if v > i32::MAX as u128 {
        return None;
    }
    Some(v as u32).filter(|&c| is_valid(c))
}

/// 2–6 hex digits, at least one a digit (so "face" stays a word); no control character ("1b" would commit an escape).
pub fn bare_code_of(text: &[u16]) -> Option<u32> {
    let is = |c: u16, lo: u8, hi: u8| (lo as u16..=hi as u16).contains(&c);
    if !(2..=6).contains(&text.len()) || !text.iter().any(|&c| is(c, b'0', b'9')) {
        return None;
    }
    if !text.iter().all(|&c| is(c, b'0', b'9') || is(c, b'a', b'f') || is(c, b'A', b'F')) {
        return None;
    }
    code_of(text).filter(|&c| !(c < 0x20 || (0x7f..=0x9f).contains(&c)))
}

/// `isHexKey`.
fn is_hex_key(key: Key) -> bool {
    key.is_digit()
        || (key.is_uaz() || key.is_laz()) && char::from_u32(key.sym as u32).is_some_and(|c| c.is_ascii_hexdigit())
}

fn chars(c: u32) -> Text {
    let mut t = Text::new();
    if c != 0 {
        push_code_point(&mut t, c);
    }
    t
}

/// fcitx's unicode temp mode: Ctrl+Alt+Shift+U searches characters by name, alias or code; Ctrl+Shift+U types a
/// hex code. Opened with nothing typed, the search lists the latest clipboard text's characters (fcitx's editor
/// selection and X primary selection have no source here). When `load_data` gives None the mode never starts.
pub struct UnicodeInput {
    load_data: Box<dyn Fn() -> Option<Vec<u8>> + Send>,
    clipboard: Box<dyn Fn() -> Text + Send>,
    strings: UnicodeStrings,
    background: Background,
    // read at the first trigger, as fcitx does: nothing held till Unicode is used
    data: OnceLock<Option<Arc<CharSelectData>>>,
}

impl UnicodeInput {
    pub fn new(
        load_data: Box<dyn Fn() -> Option<Vec<u8>> + Send>,
        clipboard: Box<dyn Fn() -> Text + Send>,
        strings: UnicodeStrings,
        background: Background,
    ) -> Self {
        Self { load_data, clipboard, strings, background, data: OnceLock::new() }
    }

    // data that does not read leaves the mode off, where Kotlin's constructor throws
    fn data(&self) -> Option<&Arc<CharSelectData>> {
        self.data
            .get_or_init(|| {
                let d = Arc::new(CharSelectData::new((self.load_data)()?, self.strings.names.clone()).ok()?);
                let p = d.clone();
                (self.background)(Box::new(move || p.prepare()));
                Some(d)
            })
            .as_ref()
    }

    /// The keyboard's button: search.
    pub fn start(&mut self, ic: &mut InputContext, out: &mut Vec<TempEvent>) -> bool {
        self.start_in(ic, Mode::Search, out)
    }

    fn start_in(&mut self, ic: &mut InputContext, mode: Mode, out: &mut Vec<TempEvent>) -> bool {
        if self.data().is_none() {
            return false;
        }
        let s = state(ic);
        s.mode = mode;
        s.active = true;
        self.update_ui(ic, true, out);
        true
    }

    /// `handleSearch`.
    fn handle_search(&mut self, ic: &mut InputContext, key: Key, out: &mut Vec<TempEvent>) -> bool {
        let s = state(ic);
        if let Some(list) = s.list.as_mut() {
            let idx = temp_keys::digit_selection(key, KeyStates::ALT);
            if idx >= 0 {
                if idx < list.size() {
                    let g = list.global(idx) as usize;
                    self.select(ic, g, out);
                }
                return true;
            }
            if temp_keys::check(key, temp_keys::PREV_PAGE) {
                if list.has_prev() {
                    list.prev();
                    self.show(ic, false, out);
                    return true;
                }
                if list.used_next_before() {
                    return true;
                }
            }
            let enter = (key.sym == KeySyms::RETURN || key.sym == KeySyms::KP_ENTER) && key.states == 0;
            if temp_keys::check(key, temp_keys::NEXT_PAGE) {
                list.next();
            } else if temp_keys::check(key, temp_keys::PREV_CANDIDATE) {
                list.prev_candidate();
            } else if temp_keys::check(key, temp_keys::NEXT_CANDIDATE) {
                list.next_candidate();
            } else if enter {
                if list.total_size() > 0 && list.cursor_index() >= 0 {
                    let g = list.global(list.cursor_index()) as usize;
                    self.select(ic, g, out);
                }
                return true;
            } else {
                return self.search_typing(ic, key, out);
            }
            self.show(ic, false, out);
            return true;
        }
        self.search_typing(ic, key, out)
    }

    fn search_typing(&mut self, ic: &mut InputContext, key: Key, out: &mut Vec<TempEvent>) -> bool {
        if key.is_modifier() || key.has_modifier() {
            return false;
        }
        let b = state(ic).buffer();
        match key.sym {
            KeySyms::ESCAPE => self.reset(ic, out),
            KeySyms::BACKSPACE => {
                if b.is_empty() {
                    self.reset(ic, out);
                } else if b.backspace() {
                    if b.is_empty() {
                        self.reset(ic, out);
                    } else {
                        self.update_ui(ic, false, out);
                    }
                }
            }
            _ => {
                let chr = KeySyms::to_unicode(key.sym);
                let typed = if chr == 0 || KeySyms::is_private_use(chr) { Text::new() } else { chars(chr as u32) };
                b.type_text(&typed);
                self.update_ui(ic, false, out);
            }
        }
        true
    }

    /// `handleDirect`: every key is used.
    fn handle_direct(&mut self, ic: &mut InputContext, key: Key, out: &mut Vec<TempEvent>) -> bool {
        if key.is_modifier() || key.has_modifier() {
            return true;
        }
        let b = state(ic).buffer();
        if key.sym == KeySyms::ESCAPE {
            self.reset(ic, out);
            return true;
        }
        if key.sym == KeySyms::BACKSPACE {
            if b.backspace() {
                self.update_ui(ic, false, out);
            } else {
                self.reset(ic, out);
            }
            return true;
        }
        if is_hex_key(key) {
            if !b.type_text(&chars(KeySyms::to_unicode(key.sym) as u32)) {
                return true;
            }
            if code_of(&b.user_input()).is_some() {
                self.update_ui(ic, false, out);
            } else {
                b.backspace();
            }
            return true;
        }
        if COMMIT_KEYS.contains(&key.sym) && !b.is_empty() {
            let value = code_of(&b.user_input());
            if let Some(v) = value.filter(|&v| v != 0) {
                out.push(TempEvent::Commit(chars(v)));
            }
            self.reset(ic, out);
        }
        self.update_ui(ic, false, out);
        true
    }

    /// `updateUI`: rebuilds the list.
    fn update_ui(&mut self, ic: &mut InputContext, trigger: bool, out: &mut Vec<TempEvent>) {
        let data = self.data().cloned();
        let clipboard = &self.clipboard;
        let s = state(ic);
        let input = s.buffer().user_input();
        s.list = if s.mode != Mode::Search {
            None
        } else if !input.is_empty() {
            let d = data.expect("data read at the trigger");
            let found = d.find(&String::from_utf16_lossy(&input)).into_iter().filter(|&c| is_valid(c));
            // a bare code too, first: the 14 and 18 keys type no "U+"
            let bare = bare_code_of(&input);
            let chars_found: Vec<u32> = bare.into_iter().chain(found.filter(|&c| Some(c) != bare)).collect();
            let words = chars_found
                .into_iter()
                // the name looked up only for the candidates sent: a prefix matches thousands
                .map(|c| TempCandidate::new(chars(c), TempComment::Name(d.clone(), c), true, false))
                .collect();
            Some(list(words, search_labels()))
        } else if trigger {
            Some(list(clipboard_chars(&clipboard(), &data.expect("data read at the trigger")), Vec::new()))
        } else {
            None
        };
        self.show(ic, trigger, out);
    }

    fn show(&self, ic: &mut InputContext, trigger: bool, out: &mut Vec<TempEvent>) {
        // capabilityFlags(), masked as setEnablePreedit left it
        let client = ic.has(Capability::PREEDIT);
        let s = state(ic);
        let input = s.buffer().user_input();
        let panel = match s.mode {
            Mode::Direct => {
                let format = TextFormatFlag::DONT_COMMIT | if client { TextFormatFlag::UNDERLINE } else { 0 };
                let segments: Vec<Text> = [u16s("U+"), input].into_iter().filter(|t| !t.is_empty()).collect();
                let cursor = segments.iter().map(|t| t.len() as i32).sum();
                let preedit = FormattedText { flags: vec![format; segments.len()], strings: segments, cursor };
                if client {
                    TempPanel { client_preedit: preedit, ..TempPanel::default() }
                } else {
                    TempPanel { preedit, ..TempPanel::default() }
                }
            }
            Mode::Search => {
                let cursor = if input.is_empty() { -1 } else { s.buffer().cursor_in_string() };
                let mut aux = u16s(&self.strings.aux);
                if trigger {
                    aux.extend(u16s(&self.strings.hint));
                }
                TempPanel {
                    preedit: temp_keys::text(input, 0, cursor),
                    aux_up: temp_keys::text(aux, 0, -1),
                    candidates: s.list.as_ref().map(|_| TempOwner::Unicode),
                    ..TempPanel::default()
                }
            }
            Mode::Off => TempPanel::default(),
        };
        out.push(TempEvent::ShowPanel(panel));
    }
}

fn list(words: Vec<TempCandidate>, labels: Vec<Text>) -> TempCandidateList {
    let mut l = TempCandidateList::new(words, temp_keys::PAGE_SIZE, labels, LayoutHint::Vertical, false);
    if l.total_size() > 0 {
        l.set_global_cursor_index(0);
    }
    l
}

/// Up to 21 distinct characters, each with its code and name.
fn clipboard_chars(text: &[u16], d: &CharSelectData) -> Vec<TempCandidate> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    // a lone surrogate is no character (fcitx skips invalid UTF-8); a nameless one shows its code alone
    for c in code_points(text).filter(|&c| seen.insert(c) && !(0xD800..=0xDFFF).contains(&c)) {
        let name = d.name(c);
        let comment = if name.is_empty() { format!("U+{c:04X}") } else { format!("U+{c:04X} {name}") };
        out.push(TempCandidate::new(chars(c), TempComment::Text(u16s(&comment)), false, false));
        if out.len() > CLIPBOARD_LIMIT {
            break;
        }
    }
    out
}

impl TempMode for UnicodeInput {
    fn owner(&self) -> TempOwner {
        TempOwner::Unicode
    }

    fn is_active(&self, ic: &InputContext) -> bool {
        ic.property_if_made::<State>().is_some_and(|s| s.active)
    }

    /// `triggerTempMode`.
    fn trigger(&mut self, ic: &mut InputContext, e: &KeyEvent, out: &mut Vec<TempEvent>) -> bool {
        if e.release {
            return false;
        }
        let mode = if temp_keys::check(e.key(), SEARCH_KEY) {
            Mode::Search
        } else if temp_keys::check(e.key(), DIRECT_KEY) {
            Mode::Direct
        } else {
            return false;
        };
        self.start_in(ic, mode, out)
    }

    fn key_event(&mut self, ic: &mut InputContext, e: &KeyEvent, out: &mut Vec<TempEvent>) -> bool {
        if e.release {
            return false;
        }
        if state(ic).mode == Mode::Search {
            self.handle_search(ic, e.key(), out)
        } else {
            self.handle_direct(ic, e.key(), out)
        }
    }

    /// fcitx's default takes it and does nothing.
    fn invoke_action(&mut self, _: &mut InputContext, _: &InvokeActionEvent, _: &mut Vec<TempEvent>) -> bool {
        true
    }

    /// `UnicodeState::reset`.
    fn reset(&mut self, ic: &mut InputContext, out: &mut Vec<TempEvent>) {
        let s = state(ic);
        s.active = false;
        s.mode = Mode::Off;
        s.buffer().clear();
        s.list = None;
        out.push(TempEvent::ShowPanel(TempPanel::default()));
    }

    fn list<'a>(&self, ic: &'a InputContext) -> Option<&'a TempCandidateList> {
        ic.property_if_made::<State>().and_then(|s| s.list.as_ref())
    }

    fn list_mut<'a>(&self, ic: &'a mut InputContext) -> Option<&'a mut TempCandidateList> {
        state(ic).list.as_mut()
    }

    fn select(&mut self, ic: &mut InputContext, global_index: usize, out: &mut Vec<TempEvent>) {
        let Some(c) = self.list(ic).and_then(|l| l.candidates.get(global_index)).filter(|c| c.selectable) else {
            return;
        };
        out.push(TempEvent::Commit(c.text.clone()));
        self.reset(ic, out);
    }
}
