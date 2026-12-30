// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The host door: the Rust `HostCore` (lib/engine-rs/host) behind one object on the host thread, typing into a
//! [RustEngine] through its own door. Each entry brings the time, runs the timers due by then, and returns the
//! events it made in order; questions return their answer and leave any event for the next entry.

use crate::bound::ThreadBound;
use crate::convert::{nine_keys, rs_settings};
use crate::{EngineError, RsAction, RsNineKeys, RsSettings, RustEngine, Time, Utf16};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicI32, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use youmo_engine::learn::clock::wall_time;
use youmo_engine::learn::control::{LearningOp, LearningResult};
use youmo_engine::phrase::Now;
use youmo_engine::pinyin::NineKeyLetters;
use youmo_engine::runtime::engines::EngineHost;
use youmo_engine::runtime::settings::EngineSettings;
use youmo_engine::session::{Action, Choice, Offers, Snapshot};
use youmo_engine::text::Text;
use youmo_host::FormattedText;
use youmo_host::charselect::CharNames;
use youmo_host::chinese_converter::{ChineseConverter, OpenCcData};
use youmo_host::chinese_modules::{ChineseModules, ModuleFiles, ModuleInputs};
use youmo_host::engine_options::EngineOptions;
use youmo_host::host_core::Retyping;
use youmo_host::host_core::{HostCore, HostSetup};
use youmo_host::host_events::{CandidateEntry, HostEvent, Persist};
use youmo_host::input_contexts::SwitchReason;
use youmo_host::key::Key;
use youmo_host::key_router::{HostStrings, Typed};
use youmo_host::panel::LayoutHint;
use youmo_host::profile::Profile;
use youmo_host::punctuation::{PunctuationConfig, PunctuationProfile};
use youmo_host::quickphrase::{QuickPhraseHooks, QuickPhraseStrings};
use youmo_host::quickphrase_book::{Found, QuickPhraseBook, QuickPhraseEntry};
use youmo_host::quickphrase_table::{PkgDataDir, QuickPhraseTable};
use youmo_host::status_area::StatusEntry;
use youmo_host::unicode_input::UnicodeStrings;

/// The engine as the host types into it: each call one crossing of [RustEngine]'s door at the entry's time.
struct EngineDoor {
    engine: Arc<RustEngine>,
    time: Rc<Cell<Time>>,
    answered: Rc<RefCell<Option<RsAnswered>>>,
    overlay: Rc<RefCell<Overlay>>,
}

/// What only the platform knows about the settings, laid over the host's before they reach the engine.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsPlatformFacts {
    /// The nine keys' letters as the user set them.
    pub nine_keys: RsNineKeys,
    /// Whether the text pack has 五笔 98's tables: without them 98 chosen types 86's.
    pub has_wubi98: bool,
}

struct Overlay {
    facts: RsPlatformFacts,
    // the settings the engine took since the last entry returned (a question's timers' too), for the platform's copy
    sent: Option<RsSettings>,
}

impl Overlay {
    fn new() -> Self {
        let facts = RsPlatformFacts { nine_keys: RsNineKeys::Named { name: "standard".into() }, has_wubi98: true };
        Overlay { facts, sent: None }
    }
}

// a door refused (closed, off its thread, a panic inside) is a panic to the router, which catches it as Kotlin's
// catches the throw: the key answered by nothing, the failure counted. Unwound, not panicked: the panic hook would
// capture a backtrace on every key once the door refuses.
fn or_panic<R>(r: Result<R, EngineError>) -> R {
    r.unwrap_or_else(|e| std::panic::resume_unwind(Box::new(format!("the engine's door: {e}"))))
}

impl EngineHost for EngineDoor {
    fn event(&mut self, im: &str, event: i32, arg: i32, learning: bool, payload: Option<&Action>) -> Snapshot {
        let made = self.engine.call(Some(&self.time.get()), |e, _| {
            e.make(im)?;
            Ok(e.on_event(im, event, arg, learning, payload))
        });
        let made = made.and_then(|r| r);
        *self.answered.borrow_mut() = Some(RsAnswered::of(im, &made));
        or_panic(made)
    }

    fn candidates(&mut self, im: &str, from: i32, count: i32) -> Vec<Choice> {
        or_panic(self.engine.call(None, |e, _| e.candidates(im, from, count)))
    }

    fn offers(&mut self, im: &str, index: i32) -> Offers {
        or_panic(self.engine.call(None, |e, _| e.offers(im, index)))
    }

    fn templates(&mut self, im: &str, from: i32, count: i32) -> Vec<Option<String>> {
        or_panic(self.engine.call(None, |e, _| e.templates(im, from, count)))
    }

    fn filled(&mut self, template: &str) -> Option<String> {
        or_panic(self.engine.call(Some(&self.time.get()), |e, _| e.filled(template)))
    }

    fn settings(&mut self, mut settings: EngineSettings) {
        let facts = self.overlay.borrow().facts.clone();
        settings.nine_keys = nine_keys(&facts.nine_keys);
        settings.wubi98 &= facts.has_wubi98;
        let sent = rs_settings(&settings, facts.nine_keys);
        or_panic(self.engine.settings(settings));
        self.overlay.borrow_mut().sent = Some(sent);
    }

    fn learning(&mut self, im: Option<&str>, op: &LearningOp) -> LearningResult {
        or_panic(self.engine.call(Some(&self.time.get()), |e, _| e.apply(im, op)))
    }

    fn order_notice_due(&mut self, im: &str) -> bool {
        or_panic(self.engine.call(Some(&self.time.get()), |e, _| e.order_notice_due(im)))
    }

    fn order_notice_told(&mut self) {
        or_panic(self.engine.call(Some(&self.time.get()), |e, _| e.order_notice_told()));
    }
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsHostSetup {
    /// The profile file's text; none: the default group.
    pub profile: Option<String>,
    pub first_run: bool,
    pub show_input_method_information: bool,
    /// 性能档位 自动 on this device, `ModelLevel` by its Kotlin name.
    pub auto_level: String,
    /// The app's translations; none: fcitx's English.
    pub strings: Option<RsHostStrings>,
}

/// `HostStrings` as the app translates them.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsHostStrings {
    pub default_group: String,
    pub half: String,
    /// In `Offer::ALL`'s order: forget, pin, unpin, block, delete phrase, delete common word, demote, undemote.
    pub offers: Vec<String>,
    /// "summary: body" per `Tip`: punctuation on, off, traditional on, simplified on.
    pub tips: Vec<String>,
    pub quick_phrase_aux: String,
    pub quick_phrase_add: String,
    pub quick_phrase_hint: String,
    pub unicode_aux: String,
    pub unicode_hint: String,
    /// In `CharNames`' order: CJK ideograph, Hangul syllable, non-private high surrogate, private high surrogate,
    /// low surrogate, private use, Tangut ideograph, plane 15 private use, plane 16 private use, not assigned.
    pub char_names: Vec<String>,
}

impl From<RsHostStrings> for HostStrings {
    fn from(r: RsHostStrings) -> Self {
        let english = HostStrings::english();
        // one missing keeps fcitx's English, never a panic at the host's making
        let fill = |given: Vec<String>, mut out: Vec<String>| {
            for (o, g) in out.iter_mut().zip(given) {
                *o = g;
            }
            out
        };
        let offers = fill(r.offers, english.offers.to_vec());
        let tips = fill(r.tips, english.tips.to_vec());
        let mut n = r.char_names.into_iter();
        let d = UnicodeStrings::default().names;
        // the platforms' strings are printf's (Android's resources); CharSelectData fills "{}"
        let mut next = |or: String| n.next().map_or(or, |s| s.replacen("%X", "{}", 1).replacen("%s", "{}", 1));
        let names = CharNames {
            cjk_ideograph: next(d.cjk_ideograph),
            hangul_syllable: next(d.hangul_syllable),
            non_private_high_surrogate: next(d.non_private_high_surrogate),
            private_high_surrogate: next(d.private_high_surrogate),
            low_surrogate: next(d.low_surrogate),
            private_use: next(d.private_use),
            tangut_ideograph: next(d.tangut_ideograph),
            plane15_private_use: next(d.plane15_private_use),
            plane16_private_use: next(d.plane16_private_use),
            not_assigned: next(d.not_assigned),
        };
        HostStrings {
            default_group: r.default_group,
            half: r.half,
            offers: offers.try_into().unwrap_or(english.offers),
            tips: tips.try_into().unwrap_or(english.tips),
            quick_phrase: QuickPhraseStrings {
                aux: r.quick_phrase_aux,
                add: r.quick_phrase_add,
                empty_hint: r.quick_phrase_hint,
            },
            unicode: UnicodeStrings { aux: r.unicode_aux, hint: r.unicode_hint, names },
        }
    }
}

/// The engine's last answer in an entry, for what the platform shows beside the host (the syllable bar, the English
/// keyboard's state); [failure] when the door refused it or the engine panicked, for the platform to say why (a pack
/// missing or damaged) as it did when it called the engine itself.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsAnswered {
    pub im: String,
    pub failure: Option<EngineError>,
    pub typing: bool,
    pub predicting: bool,
    pub syllables: Vec<Utf16>,
    pub syllables_id: i32,
    pub syllables_said: Vec<Utf16>,
    /// 展开候选's bar: lone characters only.
    pub singles_only: bool,
    /// The candidate bar's 形: shown, and lit (an aux code being typed).
    pub aux_code_offered: bool,
    pub aux_code_on: bool,
    /// [typing] is of what is written over the keys.
    pub inking: bool,
}

impl RsAnswered {
    fn of(im: &str, made: &Result<Snapshot, EngineError>) -> Self {
        let utf16 = |v: &[Text]| v.iter().cloned().map(Utf16).collect();
        let s = made.as_ref().ok();
        RsAnswered {
            im: im.to_owned(),
            failure: made.as_ref().err().cloned(),
            typing: s.is_some_and(|s| !s.preedit.is_empty()),
            predicting: s.is_some_and(|s| s.predicting),
            syllables: s.map_or_else(Vec::new, |s| utf16(&s.syllables)),
            syllables_id: s.map_or(0, |s| s.syllables_id),
            syllables_said: s.map_or_else(Vec::new, |s| utf16(&s.syllables_said)),
            singles_only: s.is_some_and(|s| s.singles_only),
            aux_code_offered: s.is_some_and(|s| s.aux_code_offered),
            aux_code_on: s.is_some_and(|s| s.aux_code_on),
            inking: s.is_some_and(|s| s.inking),
        }
    }
}

/// What [RustHost::clear_typed] dropped, to be typed again by [RustHost::retype].
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsRetyping {
    pub im: String,
    /// None: kept back (a sensitive field's).
    pub keys: Option<Vec<RsTyped>>,
    pub keyboard: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsTyped {
    pub event: i32,
    pub arg: i32,
    pub payload: Option<RsAction>,
}

impl From<Retyping> for RsRetyping {
    fn from(r: Retyping) -> Self {
        let typed = |t: Typed| RsTyped { event: t.event, arg: t.arg, payload: t.payload.map(Into::into) };
        RsRetyping { im: r.im, keys: r.keys.map(|k| k.into_iter().map(typed).collect()), keyboard: r.keyboard }
    }
}

impl From<RsRetyping> for Retyping {
    fn from(r: RsRetyping) -> Self {
        let typed = |t: RsTyped| Typed { event: t.event, arg: t.arg, payload: t.payload.map(Into::into) };
        Retyping { im: r.im, keys: r.keys.map(|k| k.into_iter().map(typed).collect()), keyboard: r.keyboard }
    }
}

/// A quick input entry as its list shows it.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsQuickPhraseFound {
    pub key: String,
    pub content: String,
    pub mine: bool,
    pub note: String,
    pub folder: String,
    /// 使用变量: [content] is what it is filled in from.
    pub variables: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsQuickPhraseEntry {
    pub key: String,
    pub content: String,
    pub note: String,
    pub folder: String,
    /// 使用变量.
    pub variables: bool,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsQuickPhraseUsed {
    pub entry: RsQuickPhraseEntry,
    pub at: i64,
}

/// What the module files say, given at the host's making and again at each [RustHost::reload_modules].
#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsModuleFiles {
    /// `punc.mb.zh_CN`'s text.
    pub punctuation: String,
    pub punctuation_enabled: bool,
    pub punctuation_enabled_in_terminal: bool,
    pub half_width_after_latin_or_number: bool,
    pub type_paired_together: bool,
    pub chttrans_enabled: Vec<String>,
    /// Quick input's data directories, the user's before the app's: each file's bytes by its path in the directory
    /// (`data/QuickPhrase.mb`, `data/quickphrase.d/…`).
    pub quick_phrase_dirs: Vec<HashMap<String, Vec<u8>>>,
    pub mine: Vec<RsQuickPhraseEntry>,
    pub used: Vec<RsQuickPhraseUsed>,
}

/// The modules' large data, asked where first needed (the first 繁體 text, Unicode's first trigger), on the host's
/// thread, each at most once: not read while the host opens. A read that fails answers none, the app saying why.
#[cfg_attr(feature = "binding", uniffi::export(with_foreign))]
pub trait RsModuleData: Send + Sync {
    /// OpenCC's s2tw, as `OpenCcData::write` lays it out; none: 繁體 shows 简体.
    fn converter(&self) -> Option<Vec<u8>>;
    /// `charselectdata`; none: no Unicode input.
    fn char_select_data(&self) -> Option<Vec<u8>>;
}

#[derive(Clone)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsModuleInputs {
    pub files: RsModuleFiles,
    /// None: no converter, no Unicode input.
    pub data: Option<Arc<dyn RsModuleData>>,
    /// Quick input's book and Unicode's index built on a thread of their own, as the app's are; off in tests, where
    /// they are built where first needed.
    pub background: bool,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsFormattedText {
    pub strings: Vec<Utf16>,
    pub flags: Vec<i32>,
    pub cursor: i32,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsCandidateEntry {
    pub label: Utf16,
    pub text: Utf16,
    pub comment: Utf16,
    pub readings: Vec<Utf16>,
    /// Of variables: what it says now; [text] still names it to a pick.
    pub now: Option<RsCandidateNow>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsCandidateNow {
    pub text: Utf16,
    /// The variables text it is filled in from, which tells when it may say another thing.
    pub template: String,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsStatusEntry {
    pub id: i32,
    pub name: String,
    pub icon: String,
    pub short_text: String,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsTextPair {
    pub key: Utf16,
    pub value: Utf16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsSwitchReason {
    Trigger,
    Deactivate,
    AltTrigger,
    Activate,
    Enumerate,
    GroupChange,
    CapabilityChanged,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsLayoutHint {
    NotSet,
    Vertical,
    Horizontal,
}

/// `HostEvent`, one per frontend callback.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsHostEvent {
    Commit {
        text: Utf16,
        cursor: i32,
    },
    ClientPreedit {
        text: RsFormattedText,
    },
    InputPanel {
        preedit: RsFormattedText,
        aux_up: RsFormattedText,
        aux_down: RsFormattedText,
        quick_phrase: bool,
        code: bool,
        code_syllables: Vec<crate::Range>,
        syllable_listed: i32,
    },
    Candidates {
        total: i32,
        candidates: Vec<RsCandidateEntry>,
        predicting: bool,
        lead: i32,
        lead_in: i64,
    },
    Paged {
        candidates: Vec<RsCandidateEntry>,
        cursor_index: i32,
        lead_in: i64,
        has_prev: bool,
        has_next: bool,
        layout_hint: RsLayoutHint,
    },
    Key {
        sym: i32,
        states: i32,
        unicode: i32,
        up: bool,
        timestamp: i32,
    },
    DeleteSurrounding {
        before: i32,
        after: i32,
    },
    InputMethodChanged {
        im: String,
    },
    SwitchInputMethod {
        reason: RsSwitchReason,
        old_input_method: String,
    },
    StatusArea {
        entries: Vec<RsStatusEntry>,
        im: String,
        punctuation: Vec<RsTextPair>,
        full_width: bool,
    },
    PunctuationAsTyped {
        marks: Vec<String>,
    },
    Tip {
        text: String,
    },
    QuickPhraseUsed {
        entry: RsQuickPhraseEntry,
        at: i64,
    },
    QuickPhraseAdd,
    /// The profile changed: its file's text to write.
    ProfileChanged {
        text: String,
    },
    /// A module's file changed: `RustHost.conf` gives its text.
    ConfChanged {
        path: String,
    },
}

/// An entry's answer (false where it has none) and the events it made, in order.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsHostOut {
    pub answer: bool,
    pub events: Vec<RsHostEvent>,
    pub answered: Option<RsAnswered>,
    /// The settings the engine took, the platform's facts laid over: the platform's copy of them, not sent again.
    pub settings: Option<RsSettings>,
    /// When the host's next timer is due (uptime ms), for the platform's one timer: no crossing of its own after each entry.
    pub next_due: Option<i64>,
}

struct HostState {
    engine: Arc<RustEngine>,
    core: HostCore<'static>,
    time: Rc<Cell<Time>>,
    answered: Rc<RefCell<Option<RsAnswered>>>,
    overlay: Rc<RefCell<Overlay>>,
    now: Arc<TimeSet>,
    background: bool,
}

impl HostState {
    // the clocks at [t], the timers due by then run each at its own time, as the platform's clock would have
    fn at(&mut self, t: Time) {
        while let Some(due) = self.core.next_due().filter(|d| *d <= t.uptime) {
            self.set(Time { now: t.now - (t.uptime - due), uptime: due, ..t });
            self.core.advance_to(due);
        }
        self.set(t);
        self.core.advance_to(t.uptime);
    }

    fn set(&self, t: Time) {
        self.time.set(t);
        self.now.set(&t);
    }
}

/// The time the platform last gave, for what asks it from inside the host.
#[derive(Default)]
struct TimeSet {
    ms: AtomicI64,
    offset: AtomicI32,
}

impl TimeSet {
    fn set(&self, t: &Time) {
        self.ms.store(t.now, Ordering::SeqCst);
        self.offset.store(t.offset, Ordering::SeqCst);
    }

    fn calendar(&self) -> Now {
        let local = self.ms.load(Ordering::SeqCst) + i64::from(self.offset.load(Ordering::SeqCst));
        let [year, month, day, hour, minute, second] = wall_time(local);
        Now::new(year, month, day, hour, minute, second)
    }
}

/// The host made, and what its making told.
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsHostMade {
    pub host: Arc<RustHost>,
    pub events: Vec<RsHostEvent>,
}

#[cfg_attr(feature = "binding", derive(uniffi::Object))]
pub struct RustHost {
    // taken by close_host on the host's thread: dropped on a cleaner's, it would be leaked with the engine it holds
    inner: ThreadBound<RefCell<Option<HostState>>>,
}

fn ft(f: FormattedText) -> RsFormattedText {
    let FormattedText { strings, flags, cursor } = f;
    RsFormattedText { strings: strings.into_iter().map(Utf16).collect(), flags, cursor }
}

fn entries(list: Vec<CandidateEntry>) -> Vec<RsCandidateEntry> {
    list.into_iter().map(RsCandidateEntry::from).collect()
}

fn pairs(list: Vec<(Text, Text)>) -> Vec<RsTextPair> {
    list.into_iter().map(|(k, v)| RsTextPair { key: Utf16(k), value: Utf16(v) }).collect()
}

impl From<CandidateEntry> for RsCandidateEntry {
    fn from(c: CandidateEntry) -> Self {
        let CandidateEntry { label, text, comment, readings, now } = c;
        RsCandidateEntry {
            label: Utf16(label),
            text: Utf16(text),
            comment: Utf16(comment),
            readings: readings.into_iter().map(Utf16).collect(),
            now: now.map(|n| RsCandidateNow { text: Utf16(n.text), template: n.template }),
        }
    }
}

impl From<StatusEntry> for RsStatusEntry {
    fn from(s: StatusEntry) -> Self {
        let StatusEntry { id, name, icon, short_text, active } = s;
        RsStatusEntry { id, name, icon, short_text, active }
    }
}

impl From<QuickPhraseEntry> for RsQuickPhraseEntry {
    fn from(e: QuickPhraseEntry) -> Self {
        let QuickPhraseEntry { key, content, note, folder, variables } = e;
        RsQuickPhraseEntry { key, content, note, folder, variables }
    }
}

impl From<RsQuickPhraseEntry> for QuickPhraseEntry {
    fn from(e: RsQuickPhraseEntry) -> Self {
        let RsQuickPhraseEntry { key, content, note, folder, variables } = e;
        QuickPhraseEntry { key, content, note, folder, variables }
    }
}

impl From<SwitchReason> for RsSwitchReason {
    fn from(r: SwitchReason) -> Self {
        match r {
            SwitchReason::Trigger => RsSwitchReason::Trigger,
            SwitchReason::Deactivate => RsSwitchReason::Deactivate,
            SwitchReason::AltTrigger => RsSwitchReason::AltTrigger,
            SwitchReason::Activate => RsSwitchReason::Activate,
            SwitchReason::Enumerate => RsSwitchReason::Enumerate,
            SwitchReason::GroupChange => RsSwitchReason::GroupChange,
            SwitchReason::CapabilityChanged => RsSwitchReason::CapabilityChanged,
            SwitchReason::Other => RsSwitchReason::Other,
        }
    }
}

impl From<HostEvent> for RsHostEvent {
    fn from(e: HostEvent) -> Self {
        match e {
            HostEvent::Commit(text, cursor) => RsHostEvent::Commit { text: Utf16(text), cursor },
            HostEvent::ClientPreedit(text) => RsHostEvent::ClientPreedit { text: ft(text) },
            HostEvent::InputPanel {
                preedit,
                aux_up,
                aux_down,
                quick_phrase,
                code,
                code_syllables,
                syllable_listed,
            } => RsHostEvent::InputPanel {
                preedit: ft(preedit),
                aux_up: ft(aux_up),
                aux_down: ft(aux_down),
                quick_phrase,
                code,
                code_syllables: code_syllables.into_iter().map(|(first, last)| crate::Range { first, last }).collect(),
                syllable_listed,
            },
            HostEvent::Candidates { total, candidates, predicting, lead, lead_in } => {
                RsHostEvent::Candidates { total, candidates: entries(candidates), predicting, lead, lead_in }
            }
            HostEvent::Paged { candidates, cursor_index, lead_in, has_prev, has_next, layout_hint } => {
                RsHostEvent::Paged {
                    candidates: entries(candidates),
                    cursor_index,
                    lead_in,
                    has_prev,
                    has_next,
                    layout_hint: match layout_hint {
                        LayoutHint::NotSet => RsLayoutHint::NotSet,
                        LayoutHint::Vertical => RsLayoutHint::Vertical,
                        LayoutHint::Horizontal => RsLayoutHint::Horizontal,
                    },
                }
            }
            HostEvent::Key { sym, states, unicode, up, timestamp } => {
                RsHostEvent::Key { sym, states, unicode, up, timestamp }
            }
            HostEvent::DeleteSurrounding(before, after) => RsHostEvent::DeleteSurrounding { before, after },
            HostEvent::InputMethodChanged(im) => RsHostEvent::InputMethodChanged { im },
            HostEvent::SwitchInputMethod(reason, old) => {
                RsHostEvent::SwitchInputMethod { reason: reason.into(), old_input_method: old }
            }
            HostEvent::StatusArea { entries, im, punctuation, full_width } => RsHostEvent::StatusArea {
                entries: entries.into_iter().map(Into::into).collect(),
                im,
                punctuation: pairs(punctuation),
                full_width,
            },
            HostEvent::PunctuationAsTyped(marks) => RsHostEvent::PunctuationAsTyped { marks },
            HostEvent::Tip(text) => RsHostEvent::Tip { text },
            HostEvent::QuickPhraseUsed(entry, at) => RsHostEvent::QuickPhraseUsed { entry: entry.into(), at },
            HostEvent::QuickPhraseAdd => RsHostEvent::QuickPhraseAdd,
            HostEvent::Persist(Persist::ProfileChanged(p)) => RsHostEvent::ProfileChanged { text: p.text() },
            HostEvent::Persist(Persist::ConfChanged(path)) => RsHostEvent::ConfChanged { path },
        }
    }
}

// quick input's data directory as the platform gave it: the host asks the platform nothing, since a callback through
// UniFFI reaches the handle of whichever class loader registered last (Robolectric's sandboxes; HostSandboxesTest)
struct GivenDir(HashMap<String, Vec<u8>>);

impl PkgDataDir for GivenDir {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.get(path).cloned()
    }

    fn list(&self, dir: &str) -> Vec<String> {
        let prefix = format!("{dir}/");
        self.0.keys().filter_map(|p| p.strip_prefix(&prefix)).filter(|n| !n.contains('/')).map(String::from).collect()
    }
}

/// A value made once: on a thread of its own from the start (`background`), else where first asked for. A making
/// that panicked is none from then on, not a panic at each asking.
struct Later<T> {
    made: OnceLock<Option<T>>,
    make: Mutex<Option<Box<dyn FnOnce() -> T + Send>>>,
    thread: Mutex<Option<std::thread::JoinHandle<T>>>,
}

impl<T: Clone + Send + 'static> Later<T> {
    fn new(background: bool, make: impl FnOnce() -> T + Send + 'static) -> Arc<Self> {
        let (make, thread) = if background {
            (None, Some(std::thread::Builder::new().name("host-later".into()).spawn(make).expect("a thread")))
        } else {
            (Some(Box::new(make) as Box<dyn FnOnce() -> T + Send>), None)
        };
        Arc::new(Later { made: OnceLock::new(), make: Mutex::new(make), thread: Mutex::new(thread) })
    }

    fn get(&self) -> Option<T> {
        self.made
            .get_or_init(|| {
                if let Some(t) = self.thread.lock().expect("unpoisoned").take() {
                    return t.join().ok();
                }
                let make = self.make.lock().expect("unpoisoned").take();
                make.and_then(|m| std::panic::catch_unwind(std::panic::AssertUnwindSafe(m)).ok())
            })
            .clone()
    }
}

// quick input's book made [Later], else read where first needed
fn files(f: RsModuleFiles, background: bool) -> ModuleFiles {
    let dirs = f.quick_phrase_dirs;
    let mine: Vec<QuickPhraseEntry> = f.mine.into_iter().map(Into::into).collect();
    let used: HashMap<QuickPhraseEntry, i64> = f.used.into_iter().map(|u| (u.entry.into(), u.at)).collect();
    let book = Later::new(background, move || {
        let dirs: Vec<GivenDir> = dirs.into_iter().map(GivenDir).collect();
        let dirs: Vec<&dyn PkgDataDir> = dirs.iter().map(|d| d as &dyn PkgDataDir).collect();
        Arc::new(QuickPhraseBook::new(QuickPhraseTable::load(&dirs), mine, used))
    });
    ModuleFiles {
        punctuation_profile: PunctuationProfile::parse(&f.punctuation),
        punctuation_config: PunctuationConfig {
            enabled: f.punctuation_enabled,
            enabled_in_terminal: f.punctuation_enabled_in_terminal,
            half_width_after_latin_or_number: f.half_width_after_latin_or_number,
            type_paired_together: f.type_paired_together,
        },
        chttrans_enabled: f.chttrans_enabled,
        quick_phrases: Box::new(move || {
            book.get().unwrap_or_else(|| {
                Arc::new(QuickPhraseBook::new(QuickPhraseTable::load(&[]), Vec::new(), HashMap::new()))
            })
        }),
    }
}

fn inputs(m: RsModuleInputs, engine: &Arc<RustEngine>, now: &Arc<TimeSet>) -> ModuleInputs {
    let f = files(m.files, m.background);
    let mut inputs = ModuleInputs::new(f.punctuation_profile);
    inputs.punctuation_config = f.punctuation_config;
    inputs.chttrans_enabled = f.chttrans_enabled;
    inputs.quick_phrases = f.quick_phrases;
    let data = m.data;
    let d = data.clone();
    inputs.converter = Box::new(move || {
        let data = OpenCcData::read(asked(&d, |d| d.converter())?).ok()?;
        ChineseConverter::s2tw(&data).ok()
    });
    let e = engine.clone();
    inputs.withheld = Box::new(move |t| e.withheld(Utf16(t.to_vec())).unwrap_or(true));
    let e = engine.clone();
    inputs.withheld_of = Some(Box::new(move |ts| {
        e.withheld_of(ts.iter().cloned().map(Utf16).collect()).unwrap_or_else(|_| vec![true; ts.len()])
    }));
    let (ms, local) = (now.clone(), now.clone());
    inputs.quick_phrase_hooks = QuickPhraseHooks {
        now: Box::new(move || ms.ms.load(Ordering::SeqCst)),
        calendar: Box::new(move || local.calendar()),
        ..Default::default()
    };
    // asked once (UnicodeInput keeps what it made), as the converter is
    inputs.char_select_data = Box::new(move || asked(&data, |d| d.char_select_data()));
    let background = m.background;
    inputs.background = Box::new(move |job| {
        if background {
            std::thread::spawn(job);
        } else {
            job();
        }
    });
    inputs
}

// a foreign read that threw past the app's own catch (a panic here) is a read that failed, the host's entry going on
fn asked(data: &Option<Arc<dyn RsModuleData>>, read: impl Fn(&dyn RsModuleData) -> Option<Vec<u8>>) -> Option<Vec<u8>> {
    let d = data.as_deref()?;
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| read(d))).ok().flatten()
}

/// The host over [engine], on the thread that calls it after: the engine's own, else OffThread. Close it with
/// [RustHost::close_host] before the engine.
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn open_host(
    engine: Arc<RustEngine>,
    time: Time,
    setup: RsHostSetup,
    modules: Option<RsModuleInputs>,
) -> Result<RsHostMade, EngineError> {
    // made on another thread it would open fine, then every key fail inside the router where no one sees it
    engine.inner.get()?;
    let strings = setup.strings.map_or_else(HostStrings::english, Into::into);
    let available = HostSetup::available();
    let mut host = HostSetup::new(Profile::load(setup.profile.as_deref(), &available, &strings.default_group));
    host.first_run = setup.first_run;
    host.show_input_method_information = setup.show_input_method_information;
    host.auto_level = crate::convert::model_level(&setup.auto_level);
    let cell = Rc::new(Cell::new(time));
    let now = Arc::new(TimeSet::default());
    now.set(&time);
    let background = modules.as_ref().is_some_and(|m| m.background);
    let modules = modules.map(|m| ChineseModules::new(inputs(m, &engine, &now), &strings));
    host.strings = strings;
    let answered = Rc::new(RefCell::new(None));
    let overlay = Rc::new(RefCell::new(Overlay::new()));
    let door =
        EngineDoor { engine: engine.clone(), time: cell.clone(), answered: answered.clone(), overlay: overlay.clone() };
    let mut core = HostCore::new(Box::new(door), host, modules);
    let events = core.take_events().into_iter().map(Into::into).collect();
    let state = HostState { engine, core, time: cell, answered, overlay, now, background };
    let host = RustHost { inner: ThreadBound::new(RefCell::new(Some(state))) };
    Ok(RsHostMade { host: Arc::new(host), events })
}

#[cfg_attr(feature = "binding", uniffi::export)]
impl RustHost {
    /// The uptime of the next timer, for the platform to call [tick] at.
    pub fn next_due(&self) -> Result<Option<i64>, EngineError> {
        self.ask(|c| c.next_due())
    }

    /// The timers due by [time] run.
    pub fn tick(&self, time: Time) -> Result<RsHostOut, EngineError> {
        self.run(time, |_| false)
    }

    pub fn activate(&self, time: Time, uid: i32) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.activate(uid))
    }

    pub fn deactivate(&self, time: Time, uid: i32) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.deactivate(uid))
    }

    pub fn focus(&self, time: Time, focus: bool) -> Result<RsHostOut, EngineError> {
        let out = self.act(time, |c| c.focus(focus));
        // hidden, or another field come to
        if !focus && let Ok(s) = self.state() {
            s.engine.put_away(&time);
        }
        out
    }

    pub fn focus_out_in(&self, time: Time) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.focus_out_in())
    }

    pub fn set_capabilities(&self, time: Time, flags: i64) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.set_capabilities(flags))
    }

    /// A key from the app; the answer whether the host took it (else it went back as a `Key` event).
    #[allow(clippy::too_many_arguments)]
    pub fn send_key(
        &self,
        time: Time,
        sym: i32,
        states: i32,
        release: bool,
        is_virtual: bool,
        timestamp: i32,
        payload: Option<RsAction>,
    ) -> Result<RsHostOut, EngineError> {
        let payload: Option<Action> = payload.map(Into::into);
        self.run(time, |c| c.send_key(Key::new(sym, states), release, is_virtual, timestamp, payload))
    }

    pub fn select(&self, time: Time, index: i32, text: String) -> Result<RsHostOut, EngineError> {
        self.run(time, |c| c.select(index, &text))
    }

    pub fn commit_first(&self, time: Time) -> Result<RsHostOut, EngineError> {
        self.run(time, |c| c.commit_first())
    }

    pub fn trigger_quick_phrase(&self, time: Time) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.trigger_quick_phrase())
    }

    /// For engine-binding's host scripts alone: the app never asks it.
    pub fn refresh_quick_phrase(&self, time: Time) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.refresh_quick_phrase())
    }

    /// `reloadConfig`'s module files, read anew by the platform: quick input's book is made again (on a thread of
    /// its own if the host's was), its open list redrawn from it. Kotlin's app-side steps have no event here, so
    /// afterwards the platform asks `punctuation_keys`/`start_punctuation_keys` again, publishes the traditional list
    /// from the `chttrans_enabled` it just read, and calls `configure` itself.
    pub fn reload_modules(&self, time: Time, read: RsModuleFiles) -> Result<RsHostOut, EngineError> {
        let background = self.state()?.background;
        self.act(time, |c| c.reload_modules(files(read, background)))
    }

    pub fn trigger_unicode(&self, time: Time) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.trigger_unicode())
    }

    pub fn activate_action(&self, time: Time, id: i32) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.activate_action(id))
    }

    /// [options] the engine options' file text; [stand_in]: not the user's, which are not read (yet) or did not read.
    pub fn configure(&self, time: Time, options: String, stand_in: bool) -> Result<RsHostOut, EngineError> {
        let mut o = EngineOptions::new();
        o.load(&options);
        o.stand_in = stand_in;
        self.act(time, |c| c.configure(&o))
    }

    pub fn set_own_keys(&self, time: Time, own: Option<Vec<String>>) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.set_own_keys(own))
    }

    pub fn set_sentence_caps(&self, time: Time, on: bool) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.set_sentence_caps(on))
    }

    /// Laid over every settings sent from now on; changed, the last ones are sent again with them.
    pub fn set_platform_facts(&self, time: Time, facts: RsPlatformFacts) -> Result<RsHostOut, EngineError> {
        let overlay = self.state()?.overlay.clone();
        let changed = overlay.borrow().facts != facts;
        overlay.borrow_mut().facts = facts;
        self.act(time, |c| {
            if changed {
                c.resend_settings();
            }
        })
    }

    pub fn reset(&self, time: Time, drop: bool) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.reset(drop))
    }

    pub fn cursor_left(&self, time: Time) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.cursor_left())
    }

    pub fn commit_code(&self, time: Time) -> Result<RsHostOut, EngineError> {
        self.run(time, |c| c.commit_code())
    }

    pub fn drop_predictions(&self, time: Time) -> Result<RsHostOut, EngineError> {
        self.run(time, |c| c.drop_predictions())
    }

    /// Whether to say now that the candidates of the input method in use follow the user's picks since the upgrade
    /// ([HostCore::order_notice_due]).
    pub fn order_notice_due(&self, time: Time) -> Result<RsHostOut, EngineError> {
        self.run(time, |c| c.order_notice_due())
    }

    /// It was said, and is not said again ([HostCore::order_notice_told]).
    pub fn order_notice_told(&self, time: Time) -> Result<RsHostOut, EngineError> {
        self.run(time, |c| {
            c.order_notice_told();
            true
        })
    }

    pub fn move_cursor(&self, time: Time, position: i32) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.move_cursor(position))
    }

    /// The tap that lists the syllable it falls in.
    pub fn tap_code(&self, time: Time, position: i32) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.tap_code(position))
    }

    pub fn trigger_candidate_action(
        &self,
        time: Time,
        index: i32,
        id: i32,
        text: String,
    ) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.trigger_candidate_action(index, id, &text))
    }

    pub fn act_on_candidate(&self, time: Time, index: i32, id: i32, text: String) -> Result<RsHostOut, EngineError> {
        self.run(time, |c| c.act_on_candidate(index, id, &text))
    }

    pub fn set_candidate_paging_mode(&self, time: Time, mode: i32) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.set_candidate_paging_mode(mode))
    }

    pub fn offset_candidate_page(&self, time: Time, delta: i32) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.offset_candidate_page(delta))
    }

    pub fn toggle(&self, time: Time) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.toggle())
    }

    pub fn enumerate(&self, time: Time, forward: bool) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.enumerate(forward))
    }

    pub fn set_current_input_method(&self, time: Time, name: String) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.set_current_input_method(&name))
    }

    pub fn switch_input_method(&self, time: Time, name: String) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.switch_input_method(&name))
    }

    pub fn set_input_methods(&self, time: Time, list: Vec<String>) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.set_input_methods(&list))
    }

    /// Quick input's settings, read by its keys: the nine keys' letters (2's first), the layout's own groups in
    /// use, and whether the user's own entries are listed (not with the habits off).
    pub fn set_quick_phrase_hooks(
        &self,
        nine_keys: Vec<String>,
        own_keys: Option<Vec<String>>,
        with_mine: bool,
    ) -> Result<(), EngineError> {
        let mut s = self.state()?;
        if let Some(m) = s.core.modules_mut() {
            let keys: Vec<&str> = nine_keys.iter().map(String::as_str).collect();
            m.quick_phrase.hooks.nine_keys = NineKeyLetters::of(&keys);
            m.quick_phrase.hooks.own_keys =
                own_keys.map(|g| NineKeyLetters::custom(&g.iter().map(String::as_str).collect::<Vec<_>>()));
            m.quick_phrase.hooks.with_mine = with_mine;
        }
        Ok(())
    }

    /// 清除: what is typed dropped, to be typed again; none with nothing typed. [keyboard]: the one it is typed on.
    pub fn clear_typed(&self, time: Time, keyboard: Option<String>) -> Result<RsClearedOut, EngineError> {
        let mut cleared = None;
        let out = self.act(time, |c| cleared = c.clear_typed(|_| keyboard).map(Into::into))?;
        Ok(RsClearedOut { typing: cleared, out })
    }

    /// [typing] typed again; answers false where the input method or [keyboard] changed since.
    pub fn retype(&self, time: Time, typing: RsRetyping, keyboard: Option<String>) -> Result<RsHostOut, EngineError> {
        let typing: Retyping = typing.into();
        self.run(time, |c| c.retype(&typing, keyboard.as_deref()))
    }

    /// Quick input's entry at [index] of its open list; none for ＋添加 or none shown.
    pub fn quick_phrase_at(&self, index: i32) -> Result<Option<RsQuickPhraseFound>, EngineError> {
        self.ask(|c| {
            let Found { key, content, mine, note, folder, variables, .. } =
                c.quick_phrase_at(usize::try_from(index).ok()?)?;
            Some(RsQuickPhraseFound { key, content, mine, note, folder, variables })
        })
    }

    /// The folders quick input's open list can be viewed by ("" 未分类): none where its entries are all in one.
    pub fn quick_list_folders(&self) -> Result<Vec<String>, EngineError> {
        self.ask(|c| c.quick_list_folders())
    }

    /// The candidates of quick input's open list whose entries are in [folder], ＋添加 last.
    pub fn quick_list_rows(&self, folder: String) -> Result<Vec<i32>, EngineError> {
        self.ask(|c| c.quick_list_rows(&folder).into_iter().map(|i| i as i32).collect())
    }

    pub fn is_empty(&self) -> Result<bool, EngineError> {
        self.ask(|c| c.is_empty())
    }

    pub fn candidates(&self, time: Time, offset: i32, limit: i32) -> Result<Vec<RsCandidateEntry>, EngineError> {
        self.ask_at(time, |c| entries(c.candidates(offset, limit)))
    }

    /// What candidate [index] says now, of variables; none for another.
    pub fn candidate_now(&self, time: Time, index: i32) -> Result<Option<Utf16>, EngineError> {
        self.ask_at(time, |c| c.candidate_now(index).map(Utf16))
    }

    /// As [Self::candidate_now], [index] as [Self::candidates] counts whatever is paged.
    pub fn candidate_of_all_now(&self, time: Time, index: i32) -> Result<Option<Utf16>, EngineError> {
        self.ask_at(time, |c| c.candidate_of_all_now(index).map(Utf16))
    }

    /// The actions on candidate [index]: id and text.
    pub fn candidate_actions(&self, time: Time, index: i32) -> Result<Vec<RsCandidateAction>, EngineError> {
        self.ask_at(time, |c| {
            c.candidate_actions(index).into_iter().map(|(id, text)| RsCandidateAction { id, text }).collect()
        })
    }

    pub fn status_area(&self) -> Result<Vec<RsStatusEntry>, EngineError> {
        self.ask(|c| c.status_area().into_iter().map(Into::into).collect())
    }

    pub fn punctuation_keys(&self) -> Result<Vec<RsTextPair>, EngineError> {
        self.ask(|c| pairs(c.punctuation_keys()))
    }

    pub fn start_punctuation_keys(&self) -> Result<Vec<RsTextPair>, EngineError> {
        self.ask(|c| pairs(c.start_punctuation_keys()))
    }

    pub fn chinese_punctuation_keys(&self) -> Result<Vec<RsTextPair>, EngineError> {
        self.ask(|c| pairs(c.chinese_punctuation_keys()))
    }

    pub fn current_input_method(&self) -> Result<String, EngineError> {
        self.ask(|c| c.current_input_method())
    }

    /// [text] as the field would show it (繁體 converted).
    pub fn shown_text(&self, time: Time, text: String) -> Result<Utf16, EngineError> {
        self.ask_at(time, |c| Utf16(c.shown_text(&text)))
    }

    /// The profile file's text.
    pub fn profile(&self) -> Result<String, EngineError> {
        self.ask(|c| c.profile().text())
    }

    /// A module's file's text to write, merged over [old] (its text now, if any); none if it has no such file.
    pub fn conf(&self, path: String, old: Option<String>) -> Result<Option<String>, EngineError> {
        self.ask(|c| c.conf(&path, old.as_deref()))
    }

    /// The engine calls that failed inside a key, by call and input method, for the platform to report.
    pub fn failures(&self) -> Result<HashMap<String, u64>, EngineError> {
        self.ask(|c| c.router.engine.failures.clone())
    }

    /// The host let go, with the engine it holds: every entry answers Closed after. On the host's thread, before the
    /// engine's close; called back from inside an entry, Reentry.
    pub fn close_host(&self) -> Result<(), EngineError> {
        let state = self.inner.get()?.try_borrow_mut().map_err(|_| EngineError::Reentry)?.take();
        drop(state);
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsClearedOut {
    pub typing: Option<RsRetyping>,
    pub out: RsHostOut,
}

/// A candidate's action as the panel lists it.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsCandidateAction {
    pub id: i32,
    pub text: String,
}

impl RustHost {
    fn state(&self) -> Result<std::cell::RefMut<'_, HostState>, EngineError> {
        // a listener calling back into the host while one of its entries runs
        let s = self.inner.get()?.try_borrow_mut().map_err(|_| EngineError::Reentry)?;
        std::cell::RefMut::filter_map(s, Option::as_mut).map_err(|_| EngineError::Closed)
    }

    /// Whether a hardware key would do anything here ([HostCore::would_take]), [engine] the host's; changes nothing.
    pub fn would_take(&self, engine: &RustEngine, sym: i32, states: i32, release: bool) -> Result<bool, EngineError> {
        self.ask(|c| {
            c.would_take(Key::new(sym, states), release, |im, e, arg| engine.would_take(im, e, arg).unwrap_or(false))
        })
    }

    /// With an input method's candidates for what is typed on show: whether [c] is one of its code's keys, and whether
    /// what is typed ends with it ([HostCore::composing], [Engines::reads_next]); None with anything else on show.
    pub fn reads_next(&self, engine: &RustEngine, c: u16) -> Result<Option<(bool, bool)>, EngineError> {
        self.ask(|h| h.composing())?.map(|im| engine.reads_next(&im, c)).transpose()
    }

    // [f] at [time], with the events it made (the timers' due by then first)
    fn run(&self, time: Time, f: impl FnOnce(&mut HostCore<'static>) -> bool) -> Result<RsHostOut, EngineError> {
        let mut s = self.state()?;
        s.at(time);
        s.answered.borrow_mut().take();
        let answer = f(&mut s.core);
        let answered = s.answered.borrow_mut().take();
        let settings = s.overlay.borrow_mut().sent.take();
        let events = s.core.take_events().into_iter().map(Into::into).collect();
        let next_due = s.core.next_due();
        Ok(RsHostOut { answer, events, answered, settings, next_due })
    }

    /// A computer's English, `Some(autocorrect)` ([`HostCore::set_desk_english`]); no platform binding has it.
    pub fn set_desk_english(&self, time: Time, desk: Option<bool>) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.set_desk_english(desk))
    }

    /// The folder quick input's open list is viewed by; no platform binding has it.
    pub fn quick_list_folder(&self) -> Result<Option<String>, EngineError> {
        self.ask(|c| c.quick_list_folder())
    }

    /// The open list of the next folder, or the one before; no platform binding has it.
    pub fn turn_quick_folder(&self, time: Time, next: bool) -> Result<RsHostOut, EngineError> {
        self.act(time, |c| c.turn_quick_folder(next))
    }

    fn act(&self, time: Time, f: impl FnOnce(&mut HostCore<'static>)) -> Result<RsHostOut, EngineError> {
        self.run(time, |c| {
            f(c);
            false
        })
    }

    // a question that may call the engine: at [time] (the timers due by then run first, so a later one's clock
    // never goes back), its events left for the next entry
    fn ask_at<R>(&self, time: Time, f: impl FnOnce(&mut HostCore<'static>) -> R) -> Result<R, EngineError> {
        let mut s = self.state()?;
        s.at(time);
        Ok(f(&mut s.core))
    }

    fn ask<R>(&self, f: impl FnOnce(&HostCore<'static>) -> R) -> Result<R, EngineError> {
        Ok(f(&self.state()?.core))
    }
}

#[cfg(test)]
#[path = "host_tests.rs"]
mod tests;
