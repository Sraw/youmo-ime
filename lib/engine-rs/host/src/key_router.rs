// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `KeyRouter`: the native `androidengine` addon ported (tag `native-last`): keys to engine events, snapshots shown,
//! Chinese punctuation. A session that panics is handled as `engineEventCallback` did: the key goes to the app,
//! the panel cleared, the session reset unless it never answered.
//!
//! The engine's candidate list ([`EngineCandidateList`]) and a punctuation key's marks ([`PunctuationMarks`]) live in
//! the context; the panel names which ([`PanelList`]). What the router asks of the host core is [`RouterHost`].

use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};

use youmo_engine::runtime::engines::EngineHost;
use youmo_engine::runtime::im;
use youmo_engine::runtime::keyboard::{self, CUSTOM_BLOCK, STROKES, event};
use youmo_engine::runtime::keyboard_pair;
use youmo_engine::session::{Action, Choice, Offer, Offers, Snapshot};
use youmo_engine::text::{Text, code_point_count, code_points, u16s};

use crate::formatted_text::{FormattedText, TextFormatFlag};
use crate::input_context::{Capability, InputContext};
use crate::key::{InvokeAction, InvokeActionEvent, Key, KeyEvent, KeyStates, KeySyms};
use crate::panel::{PanelList, TempOwner};
use crate::quickphrase::QuickPhraseStrings;
use crate::status_area::Tip;
use crate::temp_mode::{TempCandidate, TempCandidateList, TempComment, push_code_point, temp_keys};
use crate::unicode_input::UnicodeStrings;

/// The texts fcitx took from gettext, as the router and the panel need them (`HostStrings`).
#[derive(Clone, Debug)]
pub struct HostStrings {
    /// fcitx's `_("Default")`, the first group's name on a new install.
    pub default_group: String,
    /// chinese-addons' `(Half)`, beside a punctuation key's own mark.
    pub half: String,
    /// A long press's offers' labels, by [`Offer`] in [`Offer::ALL`]'s order.
    pub offers: [String; 8],
    /// "summary: body" per [`Tip`], in its order.
    pub tips: [String; 4],
    pub quick_phrase: QuickPhraseStrings,
    pub unicode: UnicodeStrings,
}

impl HostStrings {
    /// fcitx's own English, for tests and replays.
    pub fn english() -> Self {
        let offers = [
            "Forget word",
            "Pin to top as custom phrase",
            "Delete from custom phrase",
            "Never show this word",
            "Delete from custom phrase",
            "Delete from common words",
            "Move past the first page",
            "Stop moving past the first page",
        ];
        let tips = [
            "Punctuation: Full width punctuation is enabled.",
            "Punctuation: Full width punctuation is disabled.",
            "Switch to Traditional Chinese: Traditional Chinese is enabled.",
            "Switch to Simplified Chinese: Simplified Chinese is enabled.",
        ];
        Self {
            default_group: "Default".into(),
            half: "(Half)".into(),
            offers: offers.map(String::from),
            tips: tips.map(String::from),
            quick_phrase: QuickPhraseStrings::default(),
            unicode: UnicodeStrings::default(),
        }
    }

    pub fn tip(&self, tip: Tip) -> &str {
        &self.tips[tip as usize]
    }

    pub fn offer(&self, offer: Offer) -> &str {
        let i = Offer::ALL.iter().position(|&o| o == offer).unwrap_or(0);
        &self.offers[i]
    }
}

/// What the router asks of the host core (`HostServices`, `EnginePunctuation`), for the context it is given.
pub trait RouterHost {
    fn engine(&mut self) -> &mut dyn EngineHost;
    /// Through the commit filters, out at once.
    fn commit(&mut self, ic: &mut InputContext, text: Text, cursor: i32);
    fn delete_surrounding(&mut self, ic: &mut InputContext, before: i32, after: i32);
    /// The forward listeners see it, then the application.
    fn forward_key(&mut self, ic: &mut InputContext, key: Key);
    fn update_preedit(&mut self, ic: &mut InputContext);
    fn update_panel(&mut self, ic: &mut InputContext);
    /// None while punctuation is not plugged in; else a key's marks, empty when off.
    fn punctuation_candidates(&mut self, _unicode: i32) -> Option<Vec<Text>> {
        None
    }
    /// The key's mark and, for a pair, its other half.
    fn punctuation_get(&mut self, _unicode: i32) -> (Text, Text) {
        (Text::new(), Text::new())
    }
    /// `pushPunctuationV2`: a pair typed a half at a time turns over; empty when it types nothing.
    fn punctuation_push(&mut self, _ic: &mut InputContext, _unicode: i32) -> (Text, Text) {
        (Text::new(), Text::new())
    }
    /// The size of a temp mode's list on the panel.
    fn temp_list_size(&mut self, _ic: &InputContext, _owner: TempOwner) -> usize {
        0
    }
}

/// The engine options the router reads (`AndroidEngineConfig`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouterOptions {
    pub page_size: i32,
    pub english_suggest: bool,
    /// A computer's: English suggests on its hardware keys too, Escape puts the word in, Tab picks.
    pub hardware_english: bool,
    /// 拆字 is on: a picked U begins it.
    pub chaizi: bool,
}

impl Default for RouterOptions {
    fn default() -> Self {
        Self { page_size: DEFAULT_PAGE_SIZE, english_suggest: true, hardware_english: false, chaizi: true }
    }
}

/// A key as the engine got it, for 清除's undo.
#[derive(Clone, Debug, PartialEq)]
pub struct Typed {
    pub event: i32,
    pub arg: i32,
    pub payload: Option<Action>,
}

/// The 拼 key's own label, shown before a table's pinyin lookup.
pub const LOOKING_UP: &str = "拼";
/// `AndroidEngineConfig::pageSize`'s default.
pub const DEFAULT_PAGE_SIZE: i32 = 7;
/// The character the keyboard sends after a glide (`Keyboard.GLIDE`): never text.
pub const GLIDE_CHAR: i32 = 0xF0101;
const CHUNK: i32 = Action::SHOWN_CHUNK;
// `ShuangpinSegmenter.CAPITAL_U`: a locked U is 双拼's 拆字
const CAPITAL_U: i32 = b'U' as i32;
const LABEL_KEYS: usize = 10;
const SPACE: i32 = 0x20;
const DEL: i32 = 0x7f;
const LETTERS: i32 = 26;
// the char Session reads as Backspace for TYPED (`'\b'`)
const ERASED: i32 = 8;
const SHORTCUT: i32 = KeyStates::CTRL | KeyStates::ALT | KeyStates::SUPER | KeyStates::HYPER;
// what 九键英文 sends where English spells words, and the letters a long press pins
const NINE_KEYS_FIRST: i32 = 0xF0040;
const NINE_LETTERS_FIRST: i32 = 0xF0060;
const NINE_KEYS_END: i32 = NINE_LETTERS_FIRST + 2 * LETTERS;
// Keyboard's INK to its STROKES
const NO_KEYS_FIRST: i32 = 0xF0100;
const NO_KEYS_END: i32 = 0xF0120;
// what these type does not hang on the candidates shown
const RETYPED: [i32; 8] = [
    event::CHAR,
    event::HARD_CHAR,
    event::KEYPAD,
    event::BACKSPACE,
    event::CURSOR,
    event::TAP,
    event::PAGE_UP,
    event::PAGE_DOWN,
];

/// `offerActions`: a long press's offers, in the menu's order.
pub const OFFER_ACTIONS: [(Offer, i32); 8] = [
    (Offer::Forget, event::FORGET),
    (Offer::Pin, event::PIN),
    (Offer::Unpin, event::UNPIN),
    (Offer::Block, event::BLOCK),
    (Offer::Demote, event::DEMOTE),
    (Offer::Undemote, event::UNDEMOTE),
    // a custom phrase (a built-in date too) goes by the unpin's event
    (Offer::DeletePhrase, event::UNPIN),
    (Offer::DeleteCommonWord, event::UNPIN),
];

/// `ListedInputMethod.chinese`.
pub fn is_chinese(im_name: &str) -> bool {
    im::CHINESE.contains(&im_name)
}

/// `composesText`: what `im_name` types is the text itself, shown in the app.
pub fn composes_text(im_name: &str) -> bool {
    im_name == im::ENGLISH
}

/// `InputMethodCatalog.isCode`: a grouped keyboard's code, never text for a field.
pub fn is_code(c: i32) -> bool {
    let nine_key_codes = keyboard::G18_FIRST..=keyboard::NINE_SP_FIRST + 8;
    nine_key_codes.contains(&c)
        || CUSTOM_BLOCK.has(c)
        || keyboard::is_tap(c)
        || (keyboard::PINYIN_NINE.0..keyboard::SHUANGPIN_OWN.1).contains(&c)
        || keyboard::table_board_of(c).is_some()
}

/// `InputMethodCatalog.readsCode`: a code belongs to one keyboard, so one another input method gets is dropped.
pub fn reads_code(im_name: &str, c: i32) -> bool {
    use keyboard::*;
    if CHAIZI_U.has(c) {
        return im_name == chaizi_im(c);
    }
    if table_board_of(c).is_some() {
        return im::is_table(im_name);
    }
    if [SHUANGPIN_PLACES, SHUANGPIN_TAPS, SHUANGPIN_TAPS_18, SHUANGPIN_TAPS_NINE].iter().any(|b| b.has(c)) {
        return im_name == im::SHUANGPIN;
    }
    if is_tap(c)
        || CUSTOM_BLOCK.has(c)
        || PINYIN_NINE.has(c)
        || PINYIN_18.has(c)
        || ZHUYIN_NINE.has(c)
        || ZHUYIN_FULL.has(c)
    {
        return im_name == im::PINYIN;
    }
    if SHUANGPIN_14.has(c) || SHUANGPIN_OWN.has(c) {
        return im_name == im::SHUANGPIN;
    }
    if STROKE_KEYS.has(c) || c == STROKE_ZERO {
        return im_name == im::STROKE;
    }
    match keyboard_of_code(c, None) {
        None => false,
        Some(k) if *k == *youmo_engine::pinyin::NineKeyLetters::g14() => im_name == im::PINYIN,
        Some(_) => im_name == im::SHUANGPIN,
    }
}

/// `EngineWord`: picking sends its index among all candidates.
#[derive(Clone, Debug, PartialEq)]
pub struct EngineWord {
    pub index: i32,
    pub text: Text,
    pub comment: Text,
    pub readings: Vec<Text>,
    /// The variables text it was filled in from.
    pub template: Option<String>,
}

/// `EngineCandidateList`: a snapshot's candidates as one scrolling list, the rest fetched in chunks as asked;
/// `candidate(i)` is the `(first + i)`th of all. Kept in the context; reached through [`KeyRouter`].
#[derive(Clone, Debug, Default)]
pub struct EngineCandidateList {
    im: String,
    total: i32,
    actionable: bool,
    pub predicting: bool,
    composing: bool,
    offset: i32,
    words: Vec<EngineWord>,
    size: usize,
    labels: Vec<Text>,
    before: Option<Vec<EngineWord>>,
    // the index a long press's offers were asked for
    asked: Option<i32>,
    space_marks: bool,
    space_picks: i32,
    pub lead_in: i64,
}

impl EngineCandidateList {
    fn new(im_name: &str, s: &Snapshot) -> Self {
        let offset = s.first.max(0);
        let words: Vec<EngineWord> = s
            .candidates
            .iter()
            .enumerate()
            .map(|(i, text)| EngineWord {
                index: offset + i as i32,
                text: text.clone(),
                comment: s.hints.get(i).cloned().unwrap_or_default(),
                readings: s.readings.get(i).cloned().unwrap_or_default(),
                template: None,
            })
            .collect();
        let size = words.len();
        let labels = (0..size)
            .map(|i| match s.labels.get(i) {
                Some(&c) => vec![c],
                None => u16s(&((i + 1) % LABEL_KEYS).to_string()),
            })
            .collect();
        let composing = !s.preedit.is_empty();
        Self {
            im: im_name.to_string(),
            total: s.total,
            actionable: s.actionable,
            predicting: s.predicting,
            composing,
            offset,
            words,
            size,
            labels,
            before: None,
            asked: None,
            space_marks: s.space_marks,
            space_picks: s.space_picks,
            lead_in: if composing { 0 } else { s.space_picks_in },
        }
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn label(&self, index: usize) -> Text {
        self.labels.get(index).cloned().unwrap_or_default()
    }

    pub fn candidate(&self, index: usize) -> Option<&EngineWord> {
        if index < self.size { self.words.get(index) } else { None }
    }

    /// What space would pick; -1 none.
    pub fn cursor_index(&self) -> i32 {
        if self.composing {
            0
        } else if self.space_marks {
            self.space_picks
        } else {
            -1
        }
    }

    /// What space commits, in the bar's list of all (a page turned: its first); nothing typed and no 空格上屏联想词, none.
    pub fn lead(&self) -> i32 {
        let c = self.cursor_index();
        if c >= 0 { self.offset + c } else { -1 }
    }

    /// -1 while not counted.
    pub fn total_size(&self) -> i32 {
        self.total
    }

    /// Pages turn only while composing, as PageUp/PageDown do.
    pub fn pageable(&self) -> bool {
        self.composing
    }

    pub fn has_prev(&self) -> bool {
        self.offset > 0
    }

    pub fn has_next(&mut self, engine: &mut Engine, host: &mut dyn EngineHost) -> bool {
        let after = self.offset + self.size as i32;
        if self.total >= 0 { after < self.total } else { self.candidate_from_all(after, engine, host).is_some() }
    }

    pub fn candidate_from_all(
        &mut self,
        index: i32,
        engine: &mut Engine,
        host: &mut dyn EngineHost,
    ) -> Option<EngineWord> {
        // a total of -1: the session has not counted them, so ask until it runs out
        if index < 0 || (self.total >= 0 && index >= self.total) {
            return None;
        }
        if index < self.offset {
            // asked once: a failed fetch is not retried for each index
            if self.before.is_none() {
                let fetched = engine.fetch(host, &self.im, 0, self.offset);
                let mut before: Vec<_> = fetched.into_iter().enumerate().map(|(i, c)| word(i as i32, c)).collect();
                engine.fill_templates(host, &self.im, &mut before);
                self.before = Some(before);
            }
            return self.before.as_ref().and_then(|b| b.get(index as usize).cloned());
        }
        while self.offset + self.words.len() as i32 <= index {
            let from = self.offset + self.words.len() as i32;
            let count = CHUNK.max(index.saturating_add(1).saturating_sub(from));
            let more = engine.fetch(host, &self.im, from, count);
            if (more.len() as i32) < count {
                self.total = from + more.len() as i32;
            }
            let had = self.words.len();
            for c in more {
                let at = self.offset + self.words.len() as i32;
                self.words.push(word(at, c));
            }
            engine.fill_templates(host, &self.im, &mut self.words[had..]);
            if self.total >= 0 && index >= self.total {
                return None;
            }
        }
        self.words.get((index - self.offset) as usize).cloned()
    }

    /// A long press's offers for `word`, as `(event, label)`: asked on the press, checked again on choice.
    pub fn actions(
        &mut self,
        word: &EngineWord,
        engine: &mut Engine,
        host: &mut dyn EngineHost,
        strings: &HostStrings,
    ) -> Vec<(i32, String)> {
        if !self.actionable {
            return Vec::new();
        }
        self.asked = Some(word.index);
        let offered = engine.offers(host, &self.im, word.index);
        OFFER_ACTIONS
            .iter()
            .filter(|(o, _)| offered.has(*o))
            .map(|&(o, id)| (id, strings.offer(o).to_string()))
            .collect()
    }
}

fn word(index: i32, c: Choice) -> EngineWord {
    EngineWord { index, text: c.text, comment: c.hint, readings: c.readings, template: None }
}

/// A punctuation key's marks on offer: the list, each word's `(mark, after, key pushed again)`.
#[derive(Clone, Debug, Default)]
pub struct PunctuationMarks {
    pub list: Option<TempCandidateList>,
    words: Vec<(Text, Text, i32)>,
}

/// The engine door with the router's failure handling (`call`, `fetch`, `offers`, `failed`).
#[derive(Debug, Default)]
pub struct Engine {
    // input methods whose session has answered: one that never did has nothing to drop
    answered: HashSet<String>,
    /// Failures by call/im/event: counted, never a message or argument (an argument is what was typed).
    pub failures: HashMap<String, u64>,
}

impl Engine {
    fn call(
        &mut self,
        host: &mut dyn EngineHost,
        im_name: &str,
        ev: i32,
        arg: i32,
        learning: bool,
        payload: Option<&Action>,
    ) -> Option<Snapshot> {
        match catch_unwind(AssertUnwindSafe(|| host.event(im_name, ev, arg, learning, payload))) {
            Ok(s) => {
                // every key passes here: no String once the name is in
                if !self.answered.contains(im_name) {
                    self.answered.insert(im_name.to_owned());
                }
                Some(s)
            }
            Err(_) => {
                self.failed("onEvent", im_name, ev);
                // the session must be reset with its cleared panel, or its state comes back; one failing to reset is skipped till it answers
                if ev != event::RESET && self.answered.contains(im_name) {
                    let reset = || host.event(im_name, event::RESET, event::RESET_DROP, learning, None);
                    if catch_unwind(AssertUnwindSafe(reset)).is_err() {
                        self.failed("onEvent", im_name, event::RESET);
                        self.answered.remove(im_name);
                    }
                }
                None
            }
        }
    }

    fn failed(&mut self, call: &str, im_name: &str, ev: i32) {
        let at = if ev < 0 { String::new() } else { format!(" {ev}") };
        *self.failures.entry(format!("{call} {im_name}{at}")).or_default() += 1;
    }

    fn fetch(&mut self, host: &mut dyn EngineHost, im_name: &str, from: i32, count: i32) -> Vec<Choice> {
        catch_unwind(AssertUnwindSafe(|| host.candidates(im_name, from, count))).unwrap_or_else(|_| {
            self.failed("candidates", im_name, -1);
            Vec::new()
        })
    }

    // `words`, one after another in the list, each told the variables text it was filled in from
    fn fill_templates(&mut self, host: &mut dyn EngineHost, im_name: &str, words: &mut [EngineWord]) {
        let Some(first) = words.first() else { return };
        let asked = AssertUnwindSafe(|| host.templates(im_name, first.index, words.len() as i32));
        let found = catch_unwind(asked).unwrap_or_else(|_| {
            self.failed("templates", im_name, -1);
            Vec::new()
        });
        for (w, t) in words.iter_mut().zip(found) {
            w.template = t;
        }
    }

    /// Where the engine has `text` now: `index` if still there, else its first place up to a chunk past it, -1 if gone.
    fn now(&mut self, host: &mut dyn EngineHost, im_name: &str, index: i32, text: &[u16]) -> i32 {
        if self.fetch(host, im_name, index, 1).first().is_some_and(|c| c.text == text) {
            return index;
        }
        self.fetch(host, im_name, 0, index.saturating_add(CHUNK))
            .iter()
            .position(|c| c.text == text)
            .map_or(-1, |i| i as i32)
    }

    fn offers(&mut self, host: &mut dyn EngineHost, im_name: &str, index: i32) -> Offers {
        catch_unwind(AssertUnwindSafe(|| host.offers(im_name, index))).unwrap_or_else(|_| {
            self.failed("offers", im_name, -1);
            Offers::NONE
        })
    }
}

/// The router: the engine's events per key, what comes back shown.
#[derive(Debug)]
pub struct KeyRouter {
    pub options: RouterOptions,
    pub strings: HostStrings,
    pub engine: Engine,
    // English without suggestions: the last key was a glide the session took, its word held; cleared by any
    // other key, a reset or activate. Not per context: keys reach only the focused one and focus changes reset.
    glided_as_is: bool,
    // what was typed since nothing was, for 清除's undo; None once part was committed or a candidate acted on
    typed: Option<Vec<Typed>>,
    // a Chinese input method left the key to the app: told what it typed once that is known
    passed: bool,
}

impl Default for HostStrings {
    fn default() -> Self {
        Self::english()
    }
}

impl Default for KeyRouter {
    fn default() -> Self {
        Self::new(HostStrings::english())
    }
}

impl KeyRouter {
    pub fn new(strings: HostStrings) -> Self {
        Self {
            options: RouterOptions::default(),
            strings,
            engine: Engine::default(),
            glided_as_is: false,
            typed: Some(Vec::new()),
            passed: false,
        }
    }

    /// `AndroidEngine::activate`.
    pub fn activate(&mut self, ic: &mut InputContext, im_name: &str, sv: &mut dyn RouterHost) {
        ic.preedit_enabled = composes_text(im_name);
        self.glided_as_is = false;
        self.send(ic, im_name, event::RESET, 0, None, sv);
    }

    /// `AndroidEngine::reset`: handwriting's text put in, or with `drop` dropped (清除, the backspace swipe).
    pub fn reset(&mut self, ic: &mut InputContext, im_name: &str, drop: bool, sv: &mut dyn RouterHost) {
        self.glided_as_is = false;
        self.send(ic, im_name, event::RESET, if drop { event::RESET_DROP } else { 0 }, None, sv);
    }

    /// 联想's ×: drops the predictions shown, not the setting nor the context; false if none show.
    pub fn drop_predictions(&mut self, ic: &mut InputContext, im_name: &str, sv: &mut dyn RouterHost) -> bool {
        let predicting = Self::predicting(ic);
        if predicting {
            self.send(ic, im_name, event::DROP_PREDICTIONS, 0, None, sv);
        }
        predicting
    }

    /// Whether the list shown is of what may come next, nothing typed.
    pub fn predicting(ic: &mut InputContext) -> bool {
        ic.panel.candidate_list == Some(PanelList::Engine)
            && ic.property_if_made::<EngineCandidateList>().is_some_and(|l| l.predicting)
    }

    /// `AndroidEngine::deactivate`: `switching` keeps what was typed, as libime's pinyin does; losing focus drops it.
    pub fn deactivate(&mut self, ic: &mut InputContext, im_name: &str, switching: bool, sv: &mut dyn RouterHost) {
        if switching {
            self.enter(ic, im_name, sv);
        }
        self.reset(ic, im_name, false, sv);
    }

    /// What `im_name` shows committed as Return commits it, marks on offer taken first.
    pub fn enter(&mut self, ic: &mut InputContext, im_name: &str, sv: &mut dyn RouterHost) {
        self.end_punctuation(ic, im_name, true, sv);
        self.send(ic, im_name, event::ENTER, 0, None, sv);
    }

    /// Whether a swipe's or a long press's `key` goes in as it is after what is typed ([`KeyStates::PICKED`]): only a tap
    /// types a code. Not U, which begins 拆字, nor 二笔's `/`, a code no key of its keyboard has.
    pub fn types_picked(&self, im_name: &str, key: Key) -> bool {
        let cp = KeySyms::to_unicode(key.sym);
        let ascii = (SPACE + 1..DEL).contains(&cp);
        let begins = cp == CAPITAL_U && self.options.chaizi && [im::PINYIN, im::SHUANGPIN].contains(&im_name);
        is_chinese(im_name) && ascii && !begins && !(im_name == im::ERBI && cp == '/' as i32)
    }

    /// `KeyEngine.keyEvent`, `im_name` the context's input method: androidengine's branches one for one, in its order.
    pub fn key_event(&mut self, ic: &mut InputContext, im_name: &str, e: &mut KeyEvent, sv: &mut dyn RouterHost) {
        if e.release {
            return;
        }
        self.passed = false;
        let key = e.key();
        if key.is_modifier() {
            return;
        }
        // shortcuts are the app's: a mark on offer goes in first, so the app's action (a paste) comes after it
        if key.states & SHORTCUT != 0 {
            self.end_punctuation(ic, im_name, true, sv);
            // a computer's English letters are typed as far as the person sees: in before the program's shortcut
            // (Ctrl+Enter sends), which the program still gets
            if !is_chinese(im_name) && !e.is_virtual && self.options.hardware_english && english_typed(ic) {
                self.send(ic, im_name, event::ENTER, 0, None, sv);
                return;
            }
            // it may start quick phrase's or Unicode's code, shown above the candidates; not with English's word
            // in the app, which would stay there as composing text
            if ic.panel.client_preedit.is_empty() {
                ic.preedit_enabled = false;
            }
            return;
        }
        // Backspace takes back a punctuation key's marks on offer; any other key takes the first
        if key.sym == KeySyms::BACKSPACE && self.end_punctuation(ic, im_name, false, sv) {
            e.filter_and_accept();
            return;
        }
        let picks = key.sym == KeySyms::SPACE || key.sym == KeySyms::RETURN || key.sym == KeySyms::KP_ENTER;
        if picks && self.end_punctuation(ic, im_name, true, sv) {
            e.filter_and_accept();
            return;
        }
        self.end_punctuation(ic, im_name, true, sv);
        // grouped keyboards' codes, taps with places and strokes are never let through (the app would type them):
        // read by the input method whose keyboard it is, swallowed by any other (a switch not yet caught up)
        let cp = KeySyms::to_unicode(key.sym);
        let stroke = STROKES.has(cp);
        let code = is_code(cp) || stroke;
        let reads = if stroke { im::filters_by_strokes(im_name) } else { reads_code(im_name, cp) };
        if code && !reads {
            e.filter_and_accept();
            return;
        }
        let chinese = is_chinese(im_name);
        // 九键's 重输, the screen's Clear: the input method's Escape, never the app's; an Escape key (a layout's, a
        // hardware one) the input method leaves is the app's
        let retype = e.is_virtual && key.sym == KeySyms::CLEAR;
        if !chinese && !e.is_virtual && self.options.hardware_english && english_typed(ic) {
            // Escape keeps the letters and closes the bar; Tab picks the best word other than them, else goes on
            if key.sym == KeySyms::ESCAPE {
                self.send(ic, im_name, event::ENTER, 0, None, sv);
                e.filter_and_accept();
                return;
            }
            if key.sym == KeySyms::TAB {
                if self.send(ic, im_name, event::CHAR, b'\t' as i32, None, sv) {
                    e.filter_and_accept();
                }
                return;
            }
        }
        if !chinese && !self.suggests_english(ic, e.is_virtual) {
            if retype {
                e.filter_and_accept();
            } else {
                self.as_is(ic, im_name, e, sv);
            }
            return;
        }
        if e.picked {
            // the predictions it goes past end, what came before them stays
            if Self::predicting(ic) {
                self.send(ic, im_name, event::DROP_PREDICTIONS, 0, None, sv);
            }
            if self.push_punctuation(ic, im_name, key, sv) {
                e.filter_and_accept();
            } else {
                self.passed = self.engine.answered.contains(im_name);
            }
            return;
        }
        // a hardware - and = turn pages while typing; otherwise they are marks
        let page_key = key.sym == KeySyms::MINUS || key.sym == KeySyms::EQUAL;
        let typing = !ic.panel.client_preedit.is_empty() || !ic.panel.preedit.is_empty();
        if chinese && page_key && typing && !e.is_virtual {
            let ev = if key.sym == KeySyms::MINUS { event::PAGE_UP } else { event::PAGE_DOWN };
            if self.send(ic, im_name, ev, 0, None, sv) {
                e.filter_and_accept();
                return;
            }
        }
        let (what, arg) = if retype { (event::ESCAPE, 0) } else { event_of(key) };
        // 双拼's pair tells a hardware ; (微软's ing) from the screen's mark: KeyboardPair
        let sent = if what == event::CHAR && !e.is_virtual && im_name == im::SHUANGPIN && !keyboard_pair::is_letter(arg)
        {
            event::HARD_CHAR
        } else {
            what
        };
        // normalize() drops Caps Lock from the key: only the key as it came tells a locked U from ⇧'s, 双拼's 拆字
        let capital_u = what == event::CHAR && arg == CAPITAL_U;
        let locked = capital_u && im_name == im::SHUANGPIN && e.orig_key().states & KeyStates::CAPS_LOCK != 0;
        let payload = if locked {
            let mut k = match &e.payload {
                Some(a @ Action::Key { .. }) => a.clone(),
                _ => Action::key(arg as u16),
            };
            if let Action::Key { caps_lock, .. } = &mut k {
                *caps_lock = true;
            }
            Some(k)
        } else {
            e.payload.clone()
        };
        // pinyin failing to take a code (its session not made) still swallows it
        if self.send(ic, im_name, sent, arg, payload, sv)
            || code
            || retype
            || (what == event::CHAR && chinese && self.push_punctuation(ic, im_name, key, sv))
        {
            e.filter_and_accept();
            return;
        }
        // a hardware key's text the app reports as any it wrote itself
        self.passed = chinese
            && e.is_virtual
            && matches!(what, event::CHAR | event::KEYPAD)
            && cp >= SPACE
            && cp != DEL
            && self.engine.answered.contains(im_name);
    }

    /// Whether [`key_event`](Self::key_event) has anything to do with the press of a hardware `key`, normalized: takes
    /// it, or ends what is shown. `session` as [`HostCore::would_take`](crate::host_core::HostCore::would_take)'s;
    /// `marks`: whether the character types a Chinese mark; `english`: whether English suggests on this key.
    pub fn would_take(
        ic: &InputContext,
        im_name: &str,
        key: Key,
        shows: bool,
        english: bool,
        session: impl FnOnce(&str, i32, i32) -> bool,
        marks: impl FnOnce(i32) -> bool,
    ) -> bool {
        if key.is_modifier() {
            return false;
        }
        if key.states & SHORTCUT != 0 {
            let english_word = english && !is_chinese(im_name) && english_typed(ic);
            return english_word || ic.panel.candidate_list == Some(PanelList::Temp(TempOwner::Punctuation));
        }
        if shows || !is_chinese(im_name) {
            // a word still typed ends on the next key, shown or not (past every suggestion, under quick input left):
            // the session says so to Return, which it takes only then
            let letter = u8::try_from(KeySyms::to_unicode(key.sym)).is_ok_and(|c| c.is_ascii_alphabetic());
            return shows || english && (letter || session(im_name, event::ENTER, 0));
        }
        // a temp mode left again leaves a panel with nothing on it over what is still typed
        let (event, arg) = event_of(key);
        session(im_name, event, arg) || event == event::CHAR && marks(arg)
    }

    /// English without suggestions: the keys type themselves, what was typed going in first.
    fn as_is(&mut self, ic: &mut InputContext, im_name: &str, e: &mut KeyEvent, sv: &mut dyn RouterHost) {
        let key = e.key();
        let unicode = KeySyms::to_unicode(key.sym);
        // swallowed whatever the session does: let through, the app would type the private-use char. No Enter
        // first: it would have the session forget the char before the cursor
        if unicode == GLIDE_CHAR {
            let payload = e.payload.clone();
            self.glided_as_is = self.send(ic, im_name, event::CHAR, GLIDE_CHAR, payload, sv);
            e.filter_and_accept();
            return;
        }
        // never let through (private-use char); a letter a long press pinned is typed in its case
        if (NINE_KEYS_FIRST..NINE_KEYS_END).contains(&unicode) {
            if unicode >= NINE_LETTERS_FIRST {
                let n = unicode - NINE_LETTERS_FIRST;
                let first = if n >= LETTERS { b'A' } else { b'a' };
                sv.commit(ic, vec![first as u16 + (n % LETTERS) as u16], -1);
            }
            e.filter_and_accept();
            return;
        }
        // nor the codes sent for no key (a candidate's act undone, another input method's), with nothing shown to change
        if (NO_KEYS_FIRST..NO_KEYS_END).contains(&unicode) {
            e.filter_and_accept();
            return;
        }
        // right after a glide, Backspace and other chars are the session's; an ASCII letter types itself
        let after_glide = std::mem::take(&mut self.glided_as_is);
        let letter = (b'a' as i32..=b'z' as i32).contains(&unicode) || (b'A' as i32..=b'Z' as i32).contains(&unicode);
        let mark = unicode >= SPACE && unicode != DEL && !letter;
        let erases = key.sym == KeySyms::BACKSPACE;
        if !after_glide || (!erases && !mark) {
            // the char a screen key types, for the session's context; never from a password field or a hardware key
            let told = (mark || letter || erases) && e.is_virtual && !ic.has(Capability::PASSWORD_OR_SENSITIVE);
            if told {
                self.send(ic, im_name, event::TYPED, if erases { ERASED } else { unicode }, None, sv);
            } else {
                self.send(ic, im_name, event::ENTER, 0, None, sv);
            }
            return;
        }
        if self.send(ic, im_name, if erases { event::BACKSPACE } else { event::CHAR }, unicode, None, sv) {
            e.filter_and_accept();
        }
        // put away through the session, so its keyboard knows the panel is empty
        if ic.panel.candidate_list == Some(PanelList::Engine) {
            self.send(ic, im_name, event::TYPED, 0, None, sv);
        }
    }

    pub(crate) fn suggests_english(&self, ic: &InputContext, is_virtual: bool) -> bool {
        self.options.english_suggest
            && (is_virtual || self.options.hardware_english)
            && !ic.has(Capability::NO_WORD_HINTS)
    }

    /// `AndroidEngine::invokeActionImpl`: a tap in the composed text moves the session's cursor; untaken, it does
    /// nothing (fcitx's default would lose the code).
    pub fn invoke_action(
        &mut self,
        ic: &mut InputContext,
        im_name: &str,
        e: &mut InvokeActionEvent,
        sv: &mut dyn RouterHost,
    ) {
        if e.action != InvokeAction::LeftClick || e.cursor < 0 {
            return;
        }
        let ev = if e.lists { event::TAP } else { event::CURSOR };
        let taken = self.send(ic, im_name, ev, e.cursor, None, sv);
        // read after send, which sets it
        if taken || !ic.has(Capability::PREEDIT) {
            e.filter();
        }
    }

    /// `AndroidEngine::send`: `ev` to `im_name`'s session, and what comes back shown; whether it took it.
    pub fn send(
        &mut self,
        ic: &mut InputContext,
        im_name: &str,
        ev: i32,
        arg: i32,
        payload: Option<Action>,
        sv: &mut dyn RouterHost,
    ) -> bool {
        ic.preedit_enabled = composes_text(im_name);
        let learning = !ic.has(Capability::PASSWORD_OR_SENSITIVE);
        let s = self.engine.call(sv.engine(), im_name, ev, arg, learning, payload.as_ref()).unwrap_or_else(unhandled);
        let handled = s.handled;
        self.keep(Typed { event: ev, arg, payload }, &s);
        if !matches!(ev, event::CURSOR | event::TAP) || handled {
            self.show(ic, im_name, s, sv);
        }
        handled
    }

    fn keep(&mut self, key: Typed, s: &Snapshot) {
        self.typed = if s.preedit.is_empty() {
            Some(Vec::new())
        } else if !s.commit.is_empty() {
            None
        } else if self.typed.is_none() || !s.handled {
            self.typed.take()
        } else if !s.picked && RETYPED.contains(&key.event) {
            // an action or pick by index could land on another word once reordered: never typed again
            let mut log = self.typed.take();
            log.as_mut().unwrap().push(key);
            log
        } else {
            None
        };
    }

    /// 清除: the keys that typed it, for [`Self::retype`]; None when a part was chosen or in a password.
    pub fn clear_typed(&mut self, ic: &mut InputContext, im_name: &str, sv: &mut dyn RouterHost) -> Option<Vec<Typed>> {
        let keys = self.typed.clone().filter(|k| !k.is_empty() && !ic.has(Capability::PASSWORD_OR_SENSITIVE));
        self.reset(ic, im_name, true, sv);
        keys
    }

    pub fn retype(&mut self, ic: &mut InputContext, im_name: &str, keys: &[Typed], sv: &mut dyn RouterHost) {
        self.reset(ic, im_name, false, sv);
        for k in keys {
            self.send(ic, im_name, k.event, k.arg, k.payload.clone(), sv);
        }
    }

    /// `AndroidEngine::pushSettings`.
    pub fn settings(&mut self, settings: youmo_engine::runtime::settings::EngineSettings, sv: &mut dyn RouterHost) {
        let host = sv.engine();
        if catch_unwind(AssertUnwindSafe(|| host.settings(settings))).is_err() {
            self.engine.failed("configure", "", -1);
        }
    }

    /// `AndroidEngine::show`.
    fn show(&mut self, ic: &mut InputContext, im_name: &str, s: Snapshot, sv: &mut dyn RouterHost) {
        let unchanged = !s.handled
            && s.delete_before <= 0
            && s.commit.is_empty()
            && s.preedit.is_empty()
            && s.candidates.is_empty()
            && ic.panel.is_empty(list_size(ic, sv));
        if unchanged {
            return;
        }
        // English's space after a word, moved behind the punctuation typed next
        if s.delete_before > 0 {
            sv.delete_surrounding(ic, s.delete_before, 0);
        }
        if !s.commit.is_empty() {
            sv.commit(ic, s.commit.clone(), -1);
        }
        ic.panel.reset();
        if !s.preedit.is_empty() {
            show_preedit(ic, &s.preedit, s.cursor, &s.preedit_marks);
        }
        // the code on the panel, not in the field: the app may write it there
        ic.panel.code = !ic.panel.preedit.is_empty();
        if ic.panel.code {
            ic.panel.code_syllables.clone_from(&s.preedit_syllables);
            ic.panel.syllable_listed = usize::try_from(s.syllable_listed).ok();
        }
        if s.looking_up {
            ic.panel.aux_up = temp_keys::text(u16s(LOOKING_UP), 0, -1);
        }
        if !s.candidates.is_empty() {
            let mut list = EngineCandidateList::new(im_name, &s);
            self.engine.fill_templates(sv.engine(), im_name, &mut list.words);
            *ic.property::<EngineCandidateList>() = list;
            ic.panel.candidate_list = Some(PanelList::Engine);
        }
        sv.update_preedit(ic);
        sv.update_panel(ic);
    }

    fn clear_panel(ic: &mut InputContext, sv: &mut dyn RouterHost) {
        ic.panel.reset();
        sv.update_preedit(ic);
        sv.update_panel(ic);
    }

    /// Whether the last key was left for the app to type, asked once.
    pub fn take_passed(&mut self) -> bool {
        std::mem::take(&mut self.passed)
    }

    /// `text` went into the field after a key the Chinese session passed on.
    pub fn app_typed(&mut self, ic: &mut InputContext, im_name: &str, text: &[u16], sv: &mut dyn RouterHost) {
        if !is_chinese(im_name) || ic.has(Capability::PASSWORD_OR_SENSITIVE) {
            return;
        }
        for c in code_points(text) {
            self.engine.call(sv.engine(), im_name, event::TYPED, c as i32, true, None);
        }
    }

    /// `commitPunctuation`: `text`, then `after` (a pair's other half), the cursor between.
    fn commit_punctuation(
        &mut self,
        ic: &mut InputContext,
        im_name: &str,
        text: &[u16],
        after: &[u16],
        sv: &mut dyn RouterHost,
    ) {
        self.app_typed(ic, im_name, text, sv);
        let length = code_point_count(text);
        let both = [text, after].concat();
        if !after.is_empty() && ic.has(Capability::COMMIT_STRING_WITH_CURSOR) && length != 0 {
            sv.commit(ic, both, length as i32);
        } else {
            sv.commit(ic, both, -1);
            for _ in 0..code_point_count(after) {
                sv.forward_key(ic, Key::of(KeySyms::LEFT));
            }
        }
    }

    /// `AndroidEngine::pushPunctuation`: a key with several marks offers them all, the first going in unless another is picked.
    fn push_punctuation(&mut self, ic: &mut InputContext, im_name: &str, key: Key, sv: &mut dyn RouterHost) -> bool {
        let unicode = KeySyms::to_unicode(key.sym);
        let Some(marks) = sv.punctuation_candidates(unicode) else { return false };
        if key.is_key_pad() {
            return false;
        }
        let (text, after) = sv.punctuation_push(ic, unicode);
        if text.is_empty() {
            return false;
        }
        if marks.len() < 2 {
            self.commit_punctuation(ic, im_name, &text, &after, sv);
            return true;
        }
        let mut typed = Text::new();
        push_code_point(&mut typed, unicode as u32);
        let pair = !sv.punctuation_get(unicode).1.is_empty();
        // a half typed alone opened or closed the pair; each push turns it over, so a second turns it back
        let turns = pair && after.is_empty();
        if turns {
            sv.punctuation_push(ic, unicode);
        }
        let both = [text.as_slice(), &after].concat();
        let mut words = vec![(text.clone(), after.clone(), both == typed, if turns { unicode } else { 0 })];
        // that entry is the whole first card: the marks list a pair's two halves apart
        for m in marks.iter().skip(if pair { 2 } else { 1 }) {
            words.push((m.clone(), Text::new(), *m == typed, 0));
        }
        let half = u16s(&self.strings.half);
        let candidates = words
            .iter()
            .map(|(m, a, h, _)| {
                let comment = TempComment::Text(if *h { half.clone() } else { Text::new() });
                TempCandidate::new([m.as_slice(), a].concat(), comment, true, false)
            })
            .collect();
        let mut list =
            TempCandidateList::new(candidates, self.options.page_size, Vec::new(), Default::default(), false);
        list.set_global_cursor_index(0);
        ic.panel.reset();
        show_preedit(ic, &both, -1, &[]);
        ic.panel.candidate_list = Some(PanelList::Temp(TempOwner::Punctuation));
        *ic.property::<PunctuationMarks>() =
            PunctuationMarks { list: Some(list), words: words.into_iter().map(|(m, a, _, k)| (m, a, k)).collect() };
        sv.update_preedit(ic);
        sv.update_panel(ic);
        true
    }

    /// A punctuation mark on offer picked, by its index among all.
    pub fn select_punctuation(&mut self, ic: &mut InputContext, im_name: &str, index: usize, sv: &mut dyn RouterHost) {
        let Some((mark, after, key)) =
            ic.property_if_made::<PunctuationMarks>().and_then(|m| m.words.get(index).cloned())
        else {
            return;
        };
        if key != 0 {
            sv.punctuation_push(ic, key);
        }
        self.commit_punctuation(ic, im_name, &mark, &after, sv);
        // last: the list that holds this word goes with the panel
        Self::clear_panel(ic, sv);
    }

    /// `endPunctuation`: `take` commits the first mark on offer, else none goes in; whether there were.
    fn end_punctuation(&mut self, ic: &mut InputContext, im_name: &str, take: bool, sv: &mut dyn RouterHost) -> bool {
        if ic.panel.candidate_list != Some(PanelList::Temp(TempOwner::Punctuation)) {
            return false;
        }
        if take {
            self.select_punctuation(ic, im_name, 0, sv);
        } else {
            Self::clear_panel(ic, sv);
        }
        true
    }

    /// `EngineWord.select`: the engine may have read on since the list was fetched: the word shown is picked where it is now.
    pub fn pick(&mut self, ic: &mut InputContext, word: &EngineWord, sv: &mut dyn RouterHost) {
        let Some(im_name) = ic.property_if_made::<EngineCandidateList>().map(|l| l.im.clone()) else { return };
        let at = self.engine.now(sv.engine(), &im_name, word.index, &word.text);
        if at >= 0 {
            self.send(ic, &im_name, event::PICK, at, Some(Action::Shown(word.text.clone())), sv);
        }
    }

    /// What is typed goes in for the user ([`event::COMMIT_FIRST`]): `word` first, None where nothing is listed.
    pub fn commit_first(
        &mut self,
        ic: &mut InputContext,
        im_name: &str,
        word: Option<&EngineWord>,
        sv: &mut dyn RouterHost,
    ) -> bool {
        let typing = !ic.panel.client_preedit.is_empty() || !ic.panel.preedit.is_empty();
        let at = word.map_or(-1, |w| self.engine.now(sv.engine(), im_name, w.index, &w.text));
        if at < 0 && !typing {
            return false;
        }
        // the word shown gone from the list: what is typed goes in all the same, by the first there is
        self.send(ic, im_name, event::COMMIT_FIRST, at.max(0), None, sv);
        true
    }

    /// The engine list's `prev`/`next`.
    pub fn turn_page(&mut self, ic: &mut InputContext, next: bool, sv: &mut dyn RouterHost) {
        let Some(im_name) = ic.property_if_made::<EngineCandidateList>().map(|l| l.im.clone()) else { return };
        self.send(ic, &im_name, if next { event::PAGE_DOWN } else { event::PAGE_UP }, 0, None, sv);
    }

    /// The engine list's `candidateFromAll`.
    pub fn candidate_from_all(
        &mut self,
        ic: &mut InputContext,
        index: i32,
        sv: &mut dyn RouterHost,
    ) -> Option<EngineWord> {
        let list = ic.property::<EngineCandidateList>();
        list.candidate_from_all(index, &mut self.engine, sv.engine())
    }

    /// The engine list's `hasNext`.
    pub fn has_next(&mut self, ic: &mut InputContext, sv: &mut dyn RouterHost) -> bool {
        ic.property::<EngineCandidateList>().has_next(&mut self.engine, sv.engine())
    }

    /// The engine list's `actions`: `(event, label)`s.
    pub fn actions(&mut self, ic: &mut InputContext, word: &EngineWord, sv: &mut dyn RouterHost) -> Vec<(i32, String)> {
        ic.property::<EngineCandidateList>().actions(word, &mut self.engine, sv.engine(), &self.strings)
    }

    /// The engine list's `triggerAction`: only what the session still offers, on the candidate the list offered it for.
    pub fn trigger_action(&mut self, ic: &mut InputContext, word: &EngineWord, id: i32, sv: &mut dyn RouterHost) {
        let Some(list) = ic.property_if_made::<EngineCandidateList>() else { return };
        let (im_name, actionable, asked) = (list.im.clone(), list.actionable, list.asked);
        let offer: Vec<Offer> = OFFER_ACTIONS.iter().filter(|(_, e)| *e == id).map(|(o, _)| *o).collect();
        if !actionable || asked != Some(word.index) || offer.is_empty() {
            return;
        }
        let offered = self.engine.offers(sv.engine(), &im_name, word.index);
        if !offer.iter().any(|o| offered.has(*o)) {
            return;
        }
        // the offers were asked of this index: acted on only while it still holds the word
        if self.engine.now(sv.engine(), &im_name, word.index, &word.text) != word.index {
            return;
        }
        // the snapshot that comes back replaces the list
        self.send(ic, &im_name, id, word.index, Some(Action::Shown(word.text.clone())), sv);
    }
}

/// The size of the list the panel names; a temp mode's is the host's to tell.
fn list_size(ic: &InputContext, sv: &mut dyn RouterHost) -> usize {
    match ic.panel.candidate_list {
        None => 0,
        Some(PanelList::Engine) => ic.property_if_made::<EngineCandidateList>().map_or(0, |l| l.size),
        Some(PanelList::Temp(TempOwner::Punctuation)) => {
            ic.property_if_made::<PunctuationMarks>().and_then(|m| m.list.as_ref()).map_or(0, |l| l.size() as usize)
        }
        Some(PanelList::Temp(owner)) => sv.temp_list_size(ic, owner),
    }
}

fn event_of(key: Key) -> (i32, i32) {
    match key.sym {
        KeySyms::BACKSPACE => (event::BACKSPACE, 0),
        KeySyms::RETURN | KeySyms::KP_ENTER => (event::ENTER, 0),
        KeySyms::ESCAPE => (event::ESCAPE, 0),
        KeySyms::PAGE_UP => (event::PAGE_UP, 0),
        KeySyms::PAGE_DOWN => (event::PAGE_DOWN, 0),
        _ => {
            let unicode = KeySyms::to_unicode(key.sym);
            // a control character is a key like an arrow; a keypad's is told apart (the nine keys read 2 as abc)
            if unicode >= SPACE && unicode != DEL {
                (if key.is_key_pad() { event::KEYPAD } else { event::CHAR }, unicode)
            } else {
                (event::OTHER, key.sym)
            }
        }
    }
}

/// `showPreedit`: `cursor` in UTF-16 units (-1 or past its end: the end); in the app with the Preedit
/// capability, else above the candidates; `marks` as [`TextFormatFlag::CORRECTED`] pieces.
fn show_preedit(ic: &mut InputContext, text: &[u16], cursor: i32, marks: &[(i32, i32)]) {
    let client = ic.has(Capability::PREEDIT);
    let len = text.len() as i32;
    let at = if cursor < 0 || cursor >= len { len } else { cursor };
    let flag = if client { TextFormatFlag::UNDERLINE } else { 0 };
    let preedit =
        if marks.is_empty() { FormattedText::of(text.to_vec(), flag, at) } else { marked(text, marks, flag, at) };
    if client {
        ic.panel.client_preedit = preedit;
    } else {
        ic.panel.preedit = preedit;
    }
}

// pieces in order; one out of order or past the text is dropped
fn marked(text: &[u16], marks: &[(i32, i32)], flag: i32, cursor: i32) -> FormattedText {
    let mut out = FormattedText { strings: Vec::new(), flags: Vec::new(), cursor };
    let mut at = 0usize;
    for &(first, last) in marks {
        if first < at as i32 || last >= text.len() as i32 || last < first {
            continue;
        }
        let (first, last) = (first as usize, last as usize);
        if first > at {
            out.strings.push(text[at..first].to_vec());
            out.flags.push(flag);
        }
        out.strings.push(text[first..=last].to_vec());
        out.flags.push(flag | TextFormatFlag::CORRECTED);
        at = last + 1;
    }
    if at < text.len() {
        out.strings.push(text[at..].to_vec());
        out.flags.push(flag);
    }
    out
}

// what a session that cannot load, or failed, answers: the key is not taken, nothing shown
fn unhandled() -> Snapshot {
    Snapshot::new(Text::new(), Text::new(), Vec::new(), 0, false, false, false, false)
}

// an English word being typed, in the program or on the bar
fn english_typed(ic: &InputContext) -> bool {
    !ic.panel.client_preedit.is_empty() || !ic.panel.preedit.is_empty()
}
