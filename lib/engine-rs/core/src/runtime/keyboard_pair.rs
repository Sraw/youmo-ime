// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! An input method's keyboards in one (`KeyboardPair.kt`): grouped keys' codes and offered syllables go to their own
//! keyed session, made at first use; letters and hardware keys to the full one. Routed by the key itself, so a code
//! typed before the keyboard is remade still reaches its grouped session.

use super::im;
use super::keyboard::{
    self, CHAIZI_U, LETTERS, PINYIN_18, PINYIN_NINE, PLACES, SHUANGPIN_14, SHUANGPIN_OWN, SHUANGPIN_PLACES,
    SHUANGPIN_TAPS, SHUANGPIN_TAPS_18, SHUANGPIN_TAPS_NINE, SYLLABLES, event,
};
use super::keyboard::{CUSTOM_BLOCK, TAPS, TAPS_18, ZHUYIN_FULL, ZHUYIN_NINE};
use crate::glide::GlideLayout;
use crate::pinyin::NineKeyLetters;
use crate::session::{Action, Context, GlidePath, Snapshot};
use crate::text::Text;

/// The keyboards a pair routes to, kept by the engine under their session names; one asked for is made.
pub trait Boards {
    /// [event] to [name]'s keyboard, made if not yet.
    fn event(&mut self, name: &str, event: i32, arg: i32, learning: bool, payload: Option<&Action>) -> Snapshot;
    /// [name]'s keyboard's last snapshot; None if not made.
    fn showing(&self, name: &str) -> Option<&Snapshot>;
    /// `Keyboard.context` on [name]'s keyboard, made if not yet.
    fn context(&mut self, name: &str, c: &Context, learning: bool) -> bool;
    /// Whether [name]'s session, if made, reads [c] now.
    fn reads(&self, name: &str, c: u16) -> bool;
    /// `Session.written_after` on [name]'s session, if made.
    fn written_after(&mut self, name: &str, wrote: &[u16]);
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Of {
    Pinyin,
    Shuangpin,
    Table,
}

/// `KeyboardPair`: routing state; the keyboards themselves are the engine's.
#[derive(Clone, Debug)]
pub struct KeyboardPair {
    name: &'static str,
    of: Of,
    glide_keyed: Option<&'static str>,
    full_made: bool,
    // in the order made, as the LinkedHashMap
    made: Vec<String>,
    active: Option<String>,
    // the last context told, for a keyed session made after it
    last_context: Option<(Context, bool)>,
    // [KeyboardPair::owe]
    owed: bool,
}

/// `KeyboardPair.NOTHING`.
pub fn nothing() -> Snapshot {
    Snapshot { handled: true, ..keyboard::idle() }
}

impl KeyboardPair {
    /// `pinyin`: 14 keys, 18 keys, a layout's own groups, the nine keys, 注音九键 and 大千, each to its keyed session.
    pub fn pinyin() -> Self {
        Self::new(im::PINYIN, Of::Pinyin, Some(im::T9))
    }

    /// `shuangpin`: the 18, 14 and nine keys and a layout's own groups, each to its session.
    pub fn shuangpin() -> Self {
        Self::new(im::SHUANGPIN, Of::Shuangpin, None)
    }

    /// Table [name]'s 26 keys and those of several letters. [full_made]: the 26 keys have typed already, as a table has
    /// no pair until the first key of the others; [told] the field, for the session made next.
    pub fn table(name: &'static str, full_made: bool, told: Option<(Context, bool)>) -> Self {
        KeyboardPair { full_made, last_context: told, ..Self::new(name, Of::Table, None) }
    }

    fn new(name: &'static str, of: Of, glide_keyed: Option<&'static str>) -> Self {
        KeyboardPair {
            name,
            of,
            glide_keyed,
            full_made: false,
            made: Vec::new(),
            active: None,
            last_context: None,
            owed: false,
        }
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    fn keyed_of(&self, c: i32, own: Option<&NineKeyLetters>) -> Option<&'static str> {
        match self.of {
            Of::Pinyin => pinyin_keyed(c, own),
            Of::Shuangpin => shuangpin_keyed(c, own),
            Of::Table => table_keyed(self.name, c),
        }
    }

    /// `keyedActive`.
    pub fn keyed_active(&self) -> bool {
        self.active.is_some()
    }

    /// `sessionOf`: the keyed one's where it took the last key.
    pub fn session_of<'a>(&'a self, im: &'a str) -> &'a str {
        if im == self.name { self.active.as_deref().unwrap_or(im) } else { im }
    }

    /// `drop`: all dropped, remade at the next key.
    pub fn drop_all(&mut self) {
        self.full_made = false;
        self.made.clear();
        self.active = None;
        self.last_context = None;
        self.owed = false;
    }

    /// The field [c] of the sessions dropped, told to the next one made, full or keyed.
    pub fn owe(&mut self, c: Context, learning: bool) {
        self.last_context = Some((c, learning));
        self.owed = true;
    }

    /// `dropKeyed`.
    pub fn drop_keyed(&mut self, keyed: &str) {
        self.made.retain(|m| m != keyed);
        if self.active.as_deref() == Some(keyed) {
            self.active = None;
        }
    }

    /// `holds`: whether [session] is this pair's and made.
    pub fn holds(&self, session: &str) -> bool {
        (session == self.name && self.full_made) || self.made.iter().any(|m| m == session)
    }

    /// `showing`: the active keyboard's snapshot, nothing if none made.
    pub fn showing(&self, b: &dyn Boards) -> Snapshot {
        let shown = match &self.active {
            Some(k) => self.made.iter().any(|m| m == k).then(|| b.showing(k)).flatten(),
            None => self.full_made.then(|| b.showing(self.name)).flatten(),
        };
        shown.cloned().unwrap_or_else(nothing)
    }

    /// `onEvent`; [own] is the layout's own keyboard if one is told; [full_types] whether full's scheme types [arg]
    /// (双拼's hardware non-letter).
    #[allow(clippy::too_many_arguments)]
    pub fn on_event(
        &mut self,
        b: &mut dyn Boards,
        event: i32,
        arg: i32,
        learning: bool,
        payload: Option<&Action>,
        own: Option<&NineKeyLetters>,
        full_types: bool,
    ) -> Snapshot {
        if event == event::RESET {
            return self.reset(b, arg, learning);
        }
        // with nothing shown Escape is the app's; with 联想 shown the first closes them
        if event == event::ESCAPE && !self.shows(b, self.keyed_active()) {
            // a table's 26 keys are not made for this alone; to its others Escape is 重输, never the app's
            if let Some(k) = self.active.clone().filter(|_| self.of == Of::Table) {
                return b.event(&k, event::OTHER, arg, learning, None);
            }
            self.full_made = true;
            return b.event(self.name, event, arg, learning, None);
        }
        if event == event::HARD_CHAR {
            let composing = match &self.active {
                None => true,
                Some(k) => b.showing(k).is_some_and(composing),
            };
            let hard = full_types && composing;
            return self.route(b, event::CHAR, arg, learning, hard, payload, own);
        }
        self.route(b, event, arg, learning, false, payload, own)
    }

    #[allow(clippy::too_many_arguments)]
    fn route(
        &mut self,
        b: &mut dyn Boards,
        event: i32,
        arg: i32,
        learning: bool,
        to_full: bool,
        payload: Option<&Action>,
        own: Option<&NineKeyLetters>,
    ) -> Snapshot {
        let char = event == event::CHAR;
        let keyed = if char { self.keyed_of(arg, own) } else { None };
        let syllable = char && keyed.is_none() && (0..=0xFFFF).contains(&arg) && SYLLABLES.has(arg);
        let full = || if self.full_made { b.showing(self.name) } else { None };
        // a syllable from a stale strip: nothing to take or commit; 乱序17's full keys have a strip of their own
        if syllable && !self.keyed_active() && full().is_none_or(|s| s.syllables.is_empty()) {
            let shown = full().cloned();
            let s = shown.unwrap_or_else(nothing);
            return Snapshot { commit: Text::new(), delete_before: 0, handled: true, ..s };
        }
        let glide = char && arg == keyboard::GLIDE;
        let letter = char && !syllable && (is_letter(arg) || glide);
        let glided = match payload {
            Some(Action::Glide { glide: Some(g), .. }) if glide => self.glided_by(shares_keys(g)),
            _ => None,
        };
        let starts = if char && keyed.is_none() && !to_full { self.starts_on_full(b, arg) } else { None };
        let target: Option<String> = match keyed.or(glided) {
            Some(k) => Some(k.to_string()),
            None if to_full || letter || starts.is_some() => None,
            None => self.active.clone(),
        };
        let out = self.to(b, target, event, arg, learning, payload);
        if let Some((left, mark)) = starts.filter(|_| !out.handled) {
            // it started nothing and is written: what was typed a character at a time before it is whole
            b.written_after(&left, &[mark]);
        }
        if !out.commit.is_empty() {
            self.last_context = None;
        }
        out
    }

    // a mark that starts a table's code or lookup, and the session of its grouped keys, which send theirs as codes, where
    // they type nothing; any other mark stays theirs, ending what they typed
    fn starts_on_full(&self, b: &dyn Boards, arg: i32) -> Option<(String, u16)> {
        let mark = u8::try_from(arg).ok().filter(|c| self.of == Of::Table && c.is_ascii_punctuation())?;
        let keyed = self.active.as_ref().filter(|k| !b.showing(k).is_some_and(composing))?;
        b.reads(keyed, mark.into()).then(|| (keyed.clone(), mark.into()))
    }

    fn reset(&mut self, b: &mut dyn Boards, arg: i32, learning: bool) -> Snapshot {
        // the field told of may be left
        self.owed = false;
        self.last_context = None;
        let from_full = if self.of == Of::Table && !self.full_made {
            keyboard::idle()
        } else {
            self.full_made = true;
            b.event(self.name, event::RESET, arg, learning, None)
        };
        let mut from_active = None;
        for n in self.made.clone() {
            let s = b.event(&n, event::RESET, arg, learning, None);
            if Some(&n) == self.active.as_ref() {
                from_active = Some(s);
            }
        }
        from_active.unwrap_or(from_full)
    }

    // [event] to keyed [target] or full (None), committing the previous one's input before it
    fn to(
        &mut self,
        b: &mut dyn Boards,
        target: Option<String>,
        event: i32,
        arg: i32,
        learning: bool,
        payload: Option<&Action>,
    ) -> Snapshot {
        let left = if target != self.active { Some(self.leave(b, learning)) } else { None };
        self.active = target.clone();
        let existed = match &target {
            Some(t) => self.made.contains(t),
            None => self.full_made,
        };
        let name = self.keyboard(b, target.as_deref());
        if left.is_some() && existed {
            b.event(&name, event::RESET, 0, learning, None);
        }
        let sent = sent(target.is_some(), event, arg);
        let next = b.event(&name, sent, arg, learning, payload);
        match left {
            Some(l) => merged(&l, next),
            None => next,
        }
    }

    /// `glidedBy(layout)` for [g]'s.
    pub fn glided_by_path(&self, g: &GlidePath) -> Option<&'static str> {
        self.glided_by(shares_keys(g))
    }

    /// `glidedBy`: the nine keys' session for a glide over a layout sharing keys.
    pub fn glided_by(&self, shares_keys: bool) -> Option<&'static str> {
        self.glide_keyed.filter(|_| shares_keys)
    }

    /// `context`: to both; [c]'s offers for the active one alone. Whether it offers candidates now.
    pub fn context(&mut self, b: &mut dyn Boards, c: &Context, learning: bool) -> bool {
        let full = self.full_made.then(|| {
            let mut fc = c.clone();
            fc.offers = c.offers && !self.keyed_active();
            b.context(self.name, &fc, learning)
        });
        let mut keyed = None;
        for n in self.made.clone() {
            let mut kc = c.clone();
            kc.offers = c.offers && Some(&n) == self.active.as_ref();
            let offers = b.context(&n, &kc, learning);
            if Some(&n) == self.active.as_ref() {
                keyed = Some(offers);
            }
        }
        let mut later = c.clone();
        later.offers = false;
        self.last_context = Some((later, learning));
        if self.keyed_active() { keyed == Some(true) } else { full == Some(true) }
    }

    // the keyboard's name, made with the last context if keyed and new
    fn keyboard(&mut self, b: &mut dyn Boards, keyed: Option<&str>) -> String {
        match keyed {
            None => {
                self.full_made = true;
                if std::mem::take(&mut self.owed)
                    && let Some((c, learning)) = &self.last_context
                {
                    b.context(self.name, c, *learning);
                }
                self.name.to_string()
            }
            Some(k) => {
                if !self.made.iter().any(|m| m == k) {
                    self.made.push(k.to_string());
                    if let Some((c, learning)) = &self.last_context {
                        b.context(k, c, *learning);
                    }
                }
                k.to_string()
            }
        }
    }

    // read off the keyboard: its context may show or drop predictions since its last key
    fn shows(&self, b: &dyn Boards, keyed_one: bool) -> bool {
        let shown = if keyed_one {
            self.active.as_ref().filter(|a| self.made.contains(a)).and_then(|a| b.showing(a))
        } else if self.full_made {
            b.showing(self.name)
        } else {
            None
        };
        shown.is_some_and(|s| !s.preedit.is_empty() || !s.candidates.is_empty())
    }

    // the active one leaving: its input committed as typed, then reset as for text another wrote
    fn leave(&mut self, b: &mut dyn Boards, learning: bool) -> Snapshot {
        let was = match &self.active {
            Some(k) => self.made.contains(k).then(|| k.clone()),
            None => self.full_made.then(|| self.name.to_string()),
        };
        let Some(was) = was else { return nothing() };
        let out = if b.showing(&was).is_some_and(composing) {
            b.event(&was, event::ENTER, 0, learning, None)
        } else {
            nothing()
        };
        b.event(&was, event::RESET, 0, learning, None);
        out
    }
}

fn composing(s: &Snapshot) -> bool {
    !s.preedit.is_empty() && !s.predicting
}

// a hardware digit while the 14 keys type picks, as full pinyin's does
fn sent(to_keyed: bool, event: i32, arg: i32) -> i32 {
    if to_keyed && event == event::CHAR && (b'0' as i32..=b'9' as i32).contains(&arg) { event::KEYPAD } else { event }
}

/// `isLetter`: a to z, either case.
pub fn is_letter(c: i32) -> bool {
    (b'a' as i32..=b'z' as i32).contains(&c) || (b'A' as i32..=b'Z' as i32).contains(&c)
}

/// `pinyinsChaizi`.
pub fn pinyins_chaizi(c: i32) -> bool {
    keyboard::chaizi_im(c) == im::PINYIN
}

// `GlideLayout.sharesKeys` of the layout [g] was drawn over
fn shares_keys(g: &GlidePath) -> bool {
    GlideLayout::new(&g.keys).shares_keys
}

/// `pinyinKeyed`: None for none.
pub fn pinyin_keyed(c: i32, own: Option<&NineKeyLetters>) -> Option<&'static str> {
    Some(match c {
        _ if CHAIZI_U.has(c) => return pinyins_chaizi(c).then(|| keyboard::chaizi_session(c)),
        _ if TAPS.has(c) => im::PINYIN_KEYS,
        _ if PINYIN_18.has(c) || TAPS_18.has(c) => im::PINYIN_KEYS18,
        _ if PLACES.has(c) || CUSTOM_BLOCK.has(c) => im::PINYIN_KEYS_OWN,
        _ if ZHUYIN_NINE.has(c) => im::ZHUYIN_NINE,
        _ if ZHUYIN_FULL.has(c) => im::ZHUYIN,
        _ if PINYIN_NINE.has(c) || LETTERS.has(c) => im::T9,
        _ if keyboard::keyboard_of_code(c, own).is_some_and(|k| *k == *NineKeyLetters::g14()) => im::PINYIN_KEYS,
        _ => return None,
    })
}

/// `shuangpinKeyed`: None for none.
pub fn shuangpin_keyed(c: i32, own: Option<&NineKeyLetters>) -> Option<&'static str> {
    if CHAIZI_U.has(c) {
        return (!pinyins_chaizi(c)).then(|| keyboard::chaizi_session(c));
    }
    if SHUANGPIN_14.has(c) || SHUANGPIN_TAPS.has(c) {
        return Some(im::SHUANGPIN_KEYS14);
    }
    if SHUANGPIN_OWN.has(c) || SHUANGPIN_PLACES.has(c) {
        return Some(im::SHUANGPIN_KEYS_OWN);
    }
    if SHUANGPIN_TAPS_18.has(c) {
        return Some(im::SHUANGPIN_KEYS18);
    }
    if SHUANGPIN_TAPS_NINE.has(c) {
        return Some(im::SHUANGPIN_NINE);
    }
    let k = keyboard::keyboard_of_code(c, own)?;
    if *k == *NineKeyLetters::g18() {
        Some(im::SHUANGPIN_KEYS18)
    } else if *k == *NineKeyLetters::nine_sp() {
        Some(im::SHUANGPIN_NINE)
    } else {
        None
    }
}

/// Table [im]'s session for its code [c]; None for any other.
pub fn table_keyed(im: &str, c: i32) -> Option<&'static str> {
    keyboard::table_board_of(c).and_then(|board| im::table_on(im, board))
}

/// `lettersOf`: a keyed 双拼 session's groups, but for a layout's own.
pub fn letters_of(name: &str) -> &'static NineKeyLetters {
    match name {
        im::SHUANGPIN_KEYS18 => NineKeyLetters::g18(),
        im::SHUANGPIN_KEYS14 => NineKeyLetters::g14(),
        _ => NineKeyLetters::nine_sp(),
    }
}

/// `merged`: [left]'s commit and deletion then [next]'s; [next] deleting more than [left] committed deletes on
/// before it.
pub fn merged(left: &Snapshot, next: Snapshot) -> Snapshot {
    let kept = left.commit.len() as i64 - next.delete_before as i64;
    if kept >= 0 {
        let mut commit = left.commit[..kept as usize].to_vec();
        commit.extend_from_slice(&next.commit);
        Snapshot { commit, delete_before: left.delete_before, ..next }
    } else {
        Snapshot { delete_before: left.delete_before - kept as i32, ..next }
    }
}
