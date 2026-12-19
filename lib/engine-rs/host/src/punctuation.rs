// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `PunctuationTable`, `PunctuationProfile`, `PunctuationConfig` and `Punctuation`: fcitx's punctuation addon for its
//! one table (zh_CN). Rebuilding state from surrounding text is not ported: the frontend never sends it.

use crate::ModuleEvent;
use crate::key::{Key, KeyStates, KeySyms};
use crate::status_area::{ActionLook, StatusArea, Tip};
use std::collections::HashMap;
use std::hash::Hash;
use youmo_engine::text::{Text, code_points, u16s};

/// `PunctuationTable.Entry` (`PunctuationEntry`): a key's mapping and, for a pair, its altMapping (empty when none).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PunctuationEntry {
    pub key: Text,
    pub mapping: Text,
    pub alt_mapping: Text,
}

impl PunctuationEntry {
    pub fn new(key: &str, mapping: &str, alt_mapping: &str) -> Self {
        Self { key: u16s(key), mapping: u16s(mapping), alt_mapping: u16s(alt_mapping) }
    }
}

/// `PunctuationTable`: `punc.mb.<lang>`, a key (one character) then one or two results per line; the user's file
/// replaces the built-in whole.
pub mod table {
    use super::PunctuationEntry;
    use youmo_engine::text::{Text, code_point_count, u16s};

    /// `parse`, as `PunctuationProfile::load`: split at FCITX_WHITESPACE; kept with 2–3 pieces, one valid UTF-8, a
    /// one-character key. `#` is a key; duplicates kept in order.
    pub fn parse(bytes: &[u8]) -> Vec<PunctuationEntry> {
        bytes.split(|&b| b == b'\n').filter_map(line).collect()
    }

    fn line(bytes: &[u8]) -> Option<PunctuationEntry> {
        let tokens: Vec<&[u8]> = bytes.split(|&b| is_space(b)).filter(|t| !t.is_empty()).collect();
        if tokens.len() != 2 && tokens.len() != 3 {
            return None;
        }
        let decoded: Vec<Option<Text>> = tokens.iter().map(|t| std::str::from_utf8(t).ok().map(u16s)).collect();
        if decoded.iter().all(Option::is_none) {
            return None;
        }
        let key = decoded[0].clone()?;
        if code_point_count(&key) != 1 {
            return None;
        }
        // a piece that is not UTF-8 beside one that is: fcitx keeps its bytes; replaced here
        let text = |i: usize| decoded[i].clone().unwrap_or_else(|| u16s(&String::from_utf8_lossy(tokens[i])));
        Some(PunctuationEntry {
            key,
            mapping: text(1),
            alt_mapping: if tokens.len() > 2 { text(2) } else { Text::new() },
        })
    }

    /// `accepted`, as `PunctuationProfile::set`: no key, no first result, or a multi-character key left out.
    pub fn accepted(entries: Vec<PunctuationEntry>) -> Vec<PunctuationEntry> {
        entries
            .into_iter()
            .filter(|e| !e.key.is_empty() && !e.mapping.is_empty() && code_point_count(&e.key) == 1)
            .collect()
    }

    /// `write`, as `PunctuationProfile::save`: `key result[ alt]`.
    pub fn write(entries: &[PunctuationEntry]) -> Vec<u8> {
        let mut out = Text::new();
        for e in entries {
            out.extend(&e.key);
            out.push(u16::from(b' '));
            out.extend(&e.mapping);
            if !e.alt_mapping.is_empty() {
                out.push(u16::from(b' '));
                out.extend(&e.alt_mapping);
            }
            out.push(u16::from(b'\n'));
        }
        youmo_engine::text::java_encoded(&out).into_bytes()
    }

    fn is_space(b: u8) -> bool {
        b == 0x20 || (0x09..=0x0D).contains(&b)
    }
}

/// `PunctuationProfile`; [entries] as the edit page lists and saves them.
#[derive(Clone, Debug, Default)]
pub struct PunctuationProfile {
    pub entries: Vec<PunctuationEntry>,
    map: HashMap<u32, Vec<usize>>,
}

impl PunctuationProfile {
    /// `parse`: `PunctuationProfile::load` through the app's own reader.
    pub fn parse(text: &str) -> Self {
        Self::from_entries(table::parse(text.as_bytes()))
    }

    /// `load`, as `Punctuation::loadProfiles`: a [user] file replaces [system] wholesale.
    pub fn load(system: &str, user: Option<&str>) -> Self {
        Self::parse(user.unwrap_or(system))
    }

    /// `fromEntries`, as `PunctuationProfile::set`.
    pub fn from_entries(entries: Vec<PunctuationEntry>) -> Self {
        let entries = table::accepted(entries);
        let mut map: HashMap<u32, Vec<usize>> = HashMap::new();
        for (i, e) in entries.iter().enumerate() {
            if let Some(c) = code_points(&e.key).next() {
                map.entry(c).or_default().push(i);
            }
        }
        Self { entries, map }
    }

    /// `punctuation` (`getPunctuation`): the first entry, or an empty pair.
    pub fn punctuation(&self, unicode: u32) -> (Text, Text) {
        match self.map.get(&unicode) {
            Some(list) => {
                let e = &self.entries[list[0]];
                (e.mapping.clone(), e.alt_mapping.clone())
            }
            None => (Text::new(), Text::new()),
        }
    }

    /// `punctuations` (`getPunctuations`): a pair's halves apart; a key of one entry gives only its first, so a lone
    /// pair still alternates.
    pub fn punctuations(&self, unicode: u32) -> Vec<Text> {
        let Some(list) = self.map.get(&unicode) else { return Vec::new() };
        if list.len() == 1 {
            return vec![self.entries[list[0]].mapping.clone()];
        }
        let mut out = Vec::new();
        for &i in list {
            let e = &self.entries[i];
            out.push(e.mapping.clone());
            if !e.alt_mapping.is_empty() {
                out.push(e.alt_mapping.clone());
            }
        }
        out
    }
}

/// `PunctuationConfig` (`conf/punctuation.conf`): [enabled] is the toggle (saved, hidden); the hotkey is fixed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PunctuationConfig {
    pub enabled: bool,
    // off by default, as the app always set it: a Chinese comma after 3 stays one
    pub half_width_after_latin_or_number: bool,
    pub type_paired_together: bool,
}

impl Default for PunctuationConfig {
    fn default() -> Self {
        Self { enabled: true, half_width_after_latin_or_number: false, type_paired_together: false }
    }
}

/// `Punctuation.State` (`PunctuationState`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PunctuationState {
    pub last_punc_stack: HashMap<u32, Text>,
    pub last_is_eng_or_digit: u32,
}

// the context last told: none yet, one, or one now gone (never the same as any other)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Told<C> {
    Nobody,
    To(C),
    Gone,
}

// the one place they are written
const AS_TYPED: [u16; 2] = [b'.' as u16, b',' as u16];

/// `HOTKEY`: Control+period.
pub const HOTKEY: Key = Key::new(b'.' as i32, KeyStates::CTRL);

/// `Punctuation`, its per-context state kept by the context's key until [forget].
#[derive(Debug)]
pub struct Punctuation<C> {
    profile: PunctuationProfile,
    config: PunctuationConfig,
    action: i32,
    states: HashMap<C, PunctuationState>,
    // the marks last told (bit i: AS_TYPED[i] types as itself) and their context; another context is told anew
    told: u32,
    told_for: Told<C>,
    focused: Option<C>,
    // the focused context is a terminal: its toggle is `terminal_on`, off at the start and never saved
    in_terminal: bool,
    terminal_on: bool,
}

impl<C: Copy + Eq + Hash> Punctuation<C> {
    pub const ACTION: &'static str = "punctuation";

    pub fn new(profile: PunctuationProfile, config: PunctuationConfig, area: &mut StatusArea<C>) -> Self {
        Self {
            profile,
            config,
            action: area.register(Self::ACTION),
            states: HashMap::new(),
            told: 0,
            told_for: Told::Nobody,
            focused: None,
            in_terminal: false,
            terminal_on: false,
        }
    }

    pub fn profile(&self) -> &PunctuationProfile {
        &self.profile
    }

    pub fn config(&self) -> PunctuationConfig {
        self.config
    }

    /// The toggle as the focused context has it: a terminal's own, else the saved one.
    pub fn enabled(&self) -> bool {
        if self.in_terminal { self.terminal_on } else { self.config.enabled }
    }

    /// The focused context is a terminal (`Capability::TERMINAL`) or no longer: the keys' marks told anew.
    pub fn set_terminal(&mut self, terminal: bool, out: &mut Vec<ModuleEvent<C>>) {
        if terminal == self.in_terminal {
            return;
        }
        self.in_terminal = terminal;
        if let Some(f) = self.focused {
            out.push(ModuleEvent::StatusChanged(f));
            self.tell(f, false, out);
        }
    }

    pub fn action_id(&self) -> i32 {
        self.action
    }

    pub fn look(&self) -> ActionLook {
        if self.enabled() {
            ActionLook { icon: "fcitx-punc-active", short_text: "Full width punctuation", active: true }
        } else {
            ActionLook { icon: "fcitx-punc-inactive", short_text: "Half width punctuation", active: false }
        }
    }

    /// The status area's tap.
    pub fn activate(&mut self, ic: C, out: &mut Vec<ModuleEvent<C>>) {
        self.set_enabled(!self.enabled(), ic, out);
    }

    pub fn state(&mut self, ic: C) -> &mut PunctuationState {
        self.states.entry(ic).or_default()
    }

    fn last_is_eng_or_digit(&self, ic: C) -> u32 {
        self.states.get(&ic).map_or(0, |s| s.last_is_eng_or_digit)
    }

    /// The context is gone: its state with it.
    pub fn forget(&mut self, ic: C) {
        self.states.remove(&ic);
        if self.told_for == Told::To(ic) {
            self.told_for = Told::Gone;
        }
    }

    /// `setProfile` (`setSubConfig`, `reloadConfig`): the keys' marks go out with the status, sent anew.
    pub fn set_profile(&mut self, profile: PunctuationProfile, out: &mut Vec<ModuleEvent<C>>) {
        self.profile = profile;
        if let Some(f) = self.focused {
            out.push(ModuleEvent::StatusChanged(f));
        }
    }

    /// `setConfig`; the toggle's own state comes in with it.
    pub fn set_config(&mut self, config: PunctuationConfig, out: &mut Vec<ModuleEvent<C>>) {
        self.config = config;
        out.push(ModuleEvent::SavePunctuation(config));
        if let Some(f) = self.focused {
            out.push(ModuleEvent::StatusChanged(f));
            // "half width after a letter or number" may have turned: the keyboard shown anew
            self.tell(f, false, out);
        }
    }

    /// `typesAsItself`: after a letter or digit, `.` and `,` while that option is on.
    pub fn types_as_itself(&self, ic: C, unicode: u32) -> bool {
        self.enabled()
            && self.last_is_eng_or_digit(ic) != 0
            && self.config.half_width_after_latin_or_number
            && AS_TYPED.iter().any(|&c| u32::from(c) == unicode)
    }

    fn tell(&mut self, ic: C, always: bool, out: &mut Vec<ModuleEvent<C>>) {
        let mut now = 0;
        for (i, &c) in AS_TYPED.iter().enumerate() {
            if self.types_as_itself(ic, u32::from(c)) {
                now |= 1 << i;
            }
        }
        // nothing told yet: none is what the keyboard has, no need to tell it
        let same_context = self.told_for == Told::To(ic) || self.told_for == Told::Nobody;
        if now == self.told && same_context && !always {
            return;
        }
        self.told = now;
        self.told_for = Told::To(ic);
        let marks = AS_TYPED
            .iter()
            .enumerate()
            .filter(|(i, _)| now & (1 << i) != 0)
            .map(|(_, &c)| String::from_utf16_lossy(&[c]))
            .collect();
        out.push(ModuleEvent::AsTyped(ic, marks));
    }

    /// `setEnabled`: saved, and the action shown anew; in a terminal its own toggle, not saved.
    pub fn set_enabled(&mut self, enabled: bool, ic: C, out: &mut Vec<ModuleEvent<C>>) {
        if enabled == self.enabled() {
            return;
        }
        if self.in_terminal {
            self.terminal_on = enabled;
            for c in self.focused.into_iter().chain((Some(ic) != self.focused).then_some(ic)) {
                out.push(ModuleEvent::StatusChanged(c));
                self.tell(c, false, out);
            }
            return;
        }
        self.set_config(PunctuationConfig { enabled, ..self.config }, out);
        if Some(ic) != self.focused {
            out.push(ModuleEvent::StatusChanged(ic));
            self.tell(ic, false, out);
        }
    }

    /// `keys`: a key's first mark, none where off or without the toggle; drawn on the keys, sent with the status.
    pub fn keys(&self, area: &StatusArea<C>, ic: C) -> Vec<(Text, Text)> {
        self.marks(self.enabled() && self.in_white_list(area, ic))
    }

    /// `keys(hasToggle)`: before a context exists (the host's start), so by the saved toggle, not a terminal's.
    pub fn keys_with(&self, has_toggle: bool) -> Vec<(Text, Text)> {
        self.marks(self.config.enabled && has_toggle)
    }

    fn marks(&self, on: bool) -> Vec<(Text, Text)> {
        if !on {
            return Vec::new();
        }
        let mut out: Vec<(Text, Text)> = Vec::new();
        for e in &self.profile.entries {
            if !out.iter().any(|(k, _)| *k == e.key) {
                out.push((e.key.clone(), e.mapping.clone()));
            }
        }
        out
    }

    /// `inWhiteList`: the input method put the toggle in its status area.
    pub fn in_white_list(&self, area: &StatusArea<C>, ic: C) -> bool {
        area.contains(ic, self.action)
    }

    /// `commitFilter`: whether the last character committed is an ASCII letter or digit; the text is left as it is.
    pub fn commit_filter(&mut self, ic: C, text: &[u16], out: &mut Vec<ModuleEvent<C>>) {
        let last = text.last().copied().map_or(0, u32::from);
        let letter_or_digit = matches!(char::from_u32(last), Some(c) if c.is_ascii_alphanumeric());
        self.state(ic).last_is_eng_or_digit = if letter_or_digit { last } else { 0 };
        self.tell(ic, false, out);
    }

    /// `keyResult` (`KeyEventResult`): an unaccepted letter or digit press is the last character, any other clears it.
    pub fn key_result(&mut self, ic: C, key: Key, release: bool, accepted: bool, out: &mut Vec<ModuleEvent<C>>) {
        self.on_key(ic, key, release, accepted, out);
    }

    /// `forwardKey`.
    pub fn forward_key(&mut self, ic: C, key: Key, release: bool, out: &mut Vec<ModuleEvent<C>>) {
        self.on_key(ic, key, release, false, out);
    }

    fn on_key(&mut self, ic: C, key: Key, release: bool, accepted: bool, out: &mut Vec<ModuleEvent<C>>) {
        if release || accepted {
            return;
        }
        let unicode =
            if key.is_uaz() || key.is_laz() || key.is_digit() { KeySyms::to_unicode(key.sym) as u32 } else { 0 };
        self.state(ic).last_is_eng_or_digit = unicode;
        self.tell(ic, false, out);
    }

    /// `contextListener.onReset` (`InputContextReset`).
    pub fn on_reset(&mut self, ic: C, out: &mut Vec<ModuleEvent<C>>) {
        let s = self.state(ic);
        s.last_is_eng_or_digit = 0;
        s.last_punc_stack.clear();
        self.tell(ic, false, out);
    }

    pub fn on_focus_in(&mut self, ic: C, out: &mut Vec<ModuleEvent<C>>) {
        self.focused = Some(ic);
        self.tell(ic, true, out);
    }

    pub fn on_focus_out(&mut self, ic: C) {
        if self.focused == Some(ic) {
            self.focused = None;
        }
    }

    /// Whether a press of `key` is [`hotkey`](Self::hotkey)'s.
    pub fn toggled_by(&self, area: &StatusArea<C>, ic: C, key: Key) -> bool {
        key == HOTKEY && self.in_white_list(area, ic)
    }

    /// `hotkey`: Ctrl+. at PostInputMethod toggles and says so; true when it takes the key (filter and accept).
    /// Presses only, in the white list only; `key` as `Key::normalize` leaves it.
    pub fn hotkey(
        &mut self,
        area: &StatusArea<C>,
        ic: C,
        key: Key,
        release: bool,
        out: &mut Vec<ModuleEvent<C>>,
    ) -> bool {
        if release || !self.toggled_by(area, ic, key) {
            return false;
        }
        self.set_enabled(!self.enabled(), ic, out);
        out.push(ModuleEvent::Tip(if self.enabled() { Tip::PunctuationEnabled } else { Tip::PunctuationDisabled }));
        true
    }

    /// `getPunctuation`: the key's first entry, whatever the context; empty when off.
    pub fn get_punctuation(&self, unicode: u32) -> (Text, Text) {
        if self.enabled() { self.profile.punctuation(unicode) } else { (Text::new(), Text::new()) }
    }

    /// `getPunctuationCandidates`.
    pub fn get_punctuation_candidates(&self, unicode: u32) -> Vec<Text> {
        if self.enabled() { self.profile.punctuations(unicode) } else { Vec::new() }
    }

    /// Whether a key typed now is a mark ([`push_punctuation_v2`](Self::push_punctuation_v2) would give one).
    pub fn pushes(&self, ic: C, unicode: u32) -> bool {
        !self.types_as_itself(ic, unicode) && !self.get_punctuation(unicode).0.is_empty()
    }

    /// `pushPunctuationV2`: a pair's halves in turn, or both with "type paired together".
    pub fn push_punctuation_v2(&mut self, ic: C, unicode: u32) -> (Text, Text) {
        if !self.enabled() || self.types_as_itself(ic, unicode) {
            return (Text::new(), Text::new());
        }
        let (first, second) = self.get_punctuation(unicode);
        if second.is_empty() || self.config.type_paired_together {
            return (first, second);
        }
        let state = self.state(ic);
        if state.last_punc_stack.remove(&unicode).is_some() {
            return (second, Text::new());
        }
        state.last_punc_stack.insert(unicode, first.clone());
        (first, Text::new())
    }
}
