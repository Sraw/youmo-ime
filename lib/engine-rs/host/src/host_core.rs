// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `HostCore` (ime-core `host/HostCore.kt`): fcitx's `Instance` with `androidfrontend` and `androidengine` on one
//! thread. Every entry point is one event; what it tells the platform waits in order for [`HostCore::take_events`].
//! Timers run on the host's own clock, moved by [`HostCore::advance`].

use youmo_engine::reading::ReadingStyle;
use youmo_engine::runtime::engines::EngineHost;
use youmo_engine::runtime::im;
use youmo_engine::runtime::keyboard::RECALL;
use youmo_engine::runtime::settings::{EngineSettings, ModelLevel, own_of};
use youmo_engine::text::{Text, u16s};

use crate::ModuleEvent;
use crate::chinese_modules::{ChineseModules, ModuleFiles};
use crate::chttrans::CurrentIm;
use crate::engine_options::EngineOptions;
use crate::formatted_text::{FormattedText, TextFormatFlag};
use crate::host_events::{CandidateEntry, CandidateNow, HostEvent, Persist};
use crate::input_context::{Capability, InputContext};
use crate::input_contexts::{DEFAULT_CAPACITY, InputContexts, Switch, SwitchReason};
use crate::key::{ForwardKeyEvent, InvokeAction, InvokeActionEvent, Key, KeyEvent, KeyStates, KeySyms, UNICODE};
use crate::key_pipeline::{KeyPipeline, KeyStages};
use crate::key_router::{
    self, EngineCandidateList, EngineWord, HostStrings, KeyRouter, PunctuationMarks, RouterHost, RouterOptions, Typed,
    is_chinese,
};
use crate::module_configs;
use crate::panel::{LayoutHint, PanelList, TempOwner};
use crate::profile::Profile;
use crate::status_area::StatusEntry;
use crate::temp_mode::{TempCandidateList, TempEvent, TempMode, TempPanel, temp_mode_manager};

/// How long the input method's name shows.
pub const INFO_MILLIS: i64 = 1000;
/// The group change's overlay delay.
pub const GROUP_INFO_DELAY: i64 = 30;
const BULK_FIRST: i32 = 16;

fn current_im(name: &str) -> CurrentIm<'_> {
    CurrentIm {
        name: Some(name),
        language: im::listed(name).map(|l| if key_router::is_chinese(l.id) { "zh_CN" } else { "en" }),
    }
}

/// What the host core is made with besides the engine and the modules.
pub struct HostSetup {
    pub profile: Profile,
    /// What the engines list (`InputMethodManager::entries_`).
    pub available: Vec<String>,
    pub strings: HostStrings,
    /// The app's first run: pinyin goes first in the group.
    pub first_run: bool,
    /// `ShowInputMethodInformation` (off in the instrumented tests).
    pub show_input_method_information: bool,
    /// 性能档位 自动 on this device.
    pub auto_level: ModelLevel,
}

impl HostSetup {
    /// What the engines list, as [Self::new] takes it.
    pub fn available() -> Vec<String> {
        im::LISTED.iter().map(|l| l.id.to_string()).collect()
    }

    pub fn new(profile: Profile) -> Self {
        Self {
            profile,
            available: Self::available(),
            strings: HostStrings::english(),
            first_run: false,
            show_input_method_information: true,
            auto_level: ModelLevel::High,
        }
    }
}

/// `clearTyped`'s answer: `keys` None when it cannot be typed again; `keyboard` the app's token for the keyboard.
#[derive(Clone, Debug, PartialEq)]
pub struct Retyping {
    pub im: String,
    pub keys: Option<Vec<Typed>>,
    pub keyboard: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Task {
    HideInfo(i32, u64),
    GroupInfo,
}

#[derive(Debug)]
struct Timer {
    at: i64,
    seq: u64,
    task: Task,
}

// `Overlay`: the name this put up and its timer
#[derive(Default)]
struct Overlay {
    timer: Option<u64>,
    last: String,
}

// a panel candidate (`PanelCandidate`), its list's owner kept to pick it
#[derive(Clone, Debug)]
enum Word {
    Engine(EngineWord),
    Temp { owner: TempOwner, index: usize, text: Text, comment: Text, as_is: bool, template: Option<String> },
}

impl Word {
    fn text(&self) -> &Text {
        match self {
            Word::Engine(w) => &w.text,
            Word::Temp { text, .. } => text,
        }
    }

    fn comment(&self) -> &Text {
        match self {
            Word::Engine(w) => &w.comment,
            Word::Temp { comment, .. } => comment,
        }
    }

    fn as_is(&self) -> bool {
        matches!(self, Word::Temp { as_is: true, .. })
    }

    fn template(&self) -> Option<&String> {
        match self {
            Word::Engine(w) => w.template.as_ref(),
            Word::Temp { template, .. } => template.as_ref(),
        }
    }

    fn readings(&self) -> &[Text] {
        match self {
            Word::Engine(w) => &w.readings,
            Word::Temp { .. } => &[],
        }
    }
}

// everything but the contexts and the router, so the router's host can borrow it while they are borrowed
struct Shared<'e> {
    // may borrow: the Rust `Engines` borrow their data and are not Send
    engine: Box<dyn EngineHost + 'e>,
    modules: Option<ChineseModules>,
    pipeline: KeyPipeline<i32>,
    events: Vec<HostEvent>,
    strings: HostStrings,
    status_dirty: bool,
}

impl Shared<'_> {
    fn modules_told(&mut self, ic: &mut InputContext, im: &str, active: Option<i32>, told: Vec<ModuleEvent<i32>>) {
        for e in told {
            match e {
                ModuleEvent::StatusChanged(c) => {
                    if active == Some(c) {
                        self.status_dirty = true;
                    }
                }
                ModuleEvent::Tip(t) => self.events.push(HostEvent::Tip(self.strings.tip(t).to_string())),
                ModuleEvent::SavePunctuation(_) => {
                    self.events.push(HostEvent::Persist(Persist::ConfChanged(module_configs::PUNCTUATION.into())))
                }
                ModuleEvent::SaveChttrans(_) => {
                    self.events.push(HostEvent::Persist(Persist::ConfChanged(module_configs::CHTTRANS.into())))
                }
                ModuleEvent::AsTyped(c, marks) => {
                    if active == Some(c) {
                        self.events.push(HostEvent::PunctuationAsTyped(marks));
                    }
                }
                // `updateUserInterface(InputPanel)` then `updatePreedit()`
                ModuleEvent::PanelChanged(c) => {
                    self.pipeline.mark(c);
                    self.update_preedit(ic, im);
                }
            }
        }
    }

    fn filter_commit(&mut self, ic: &mut InputContext, im: &str, active: Option<i32>, text: Text) -> Text {
        let Some(m) = self.modules.as_mut() else { return text };
        let mut told = Vec::new();
        let text = m.commit_filter(ic.uid, current_im(im), text, &mut told);
        self.modules_told(ic, im, active, told);
        text
    }

    fn output_filter(&mut self, uid: i32, im: &str, text: &FormattedText) -> FormattedText {
        match self.modules.as_mut() {
            Some(m) => m.output_filter(uid, current_im(im), text),
            None => text.clone(),
        }
    }

    // `filterOutput(ic, String)`
    fn filter_text(&mut self, uid: i32, im: &str, text: &[u16]) -> Text {
        if text.is_empty() {
            return Text::new();
        }
        self.output_filter(uid, im, &FormattedText::of(text.to_vec(), 0, -1)).text()
    }

    fn update_preedit(&mut self, ic: &mut InputContext, im: &str) {
        if !ic.has(Capability::PREEDIT) {
            return;
        }
        let empty = ic.panel.client_preedit.is_empty();
        if empty && ic.last_preedit_update_is_empty {
            return;
        }
        ic.last_preedit_update_is_empty = empty;
        let shown = self.output_filter(ic.uid, im, &ic.panel.client_preedit);
        self.events.push(HostEvent::ClientPreedit(shown));
    }

    fn hand_back(&mut self, key: Key, release: bool, timestamp: i32) {
        self.events.push(HostEvent::Key {
            sym: key.sym,
            states: key.states,
            unicode: KeySyms::to_unicode(key.sym),
            up: release,
            timestamp,
        });
    }

    fn temp_list<'a>(&self, ic: &'a InputContext, owner: TempOwner) -> Option<&'a TempCandidateList> {
        match owner {
            TempOwner::Punctuation => ic.property_if_made::<PunctuationMarks>().and_then(|m| m.list.as_ref()),
            TempOwner::QuickPhrase => self.modules.as_ref()?.quick_phrase.list(ic),
            TempOwner::Unicode => self.modules.as_ref()?.unicode.list(ic),
        }
    }
}

// the router's host: the context it works on, the input method its filters read, whether it is the active one
struct Sv<'a, 'e> {
    s: &'a mut Shared<'e>,
    im: String,
    active: Option<i32>,
}

impl RouterHost for Sv<'_, '_> {
    fn engine(&mut self) -> &mut dyn EngineHost {
        &mut *self.s.engine
    }

    fn commit(&mut self, ic: &mut InputContext, text: Text, cursor: i32) {
        let text = self.s.filter_commit(ic, &self.im, self.active, text);
        self.s.events.push(HostEvent::Commit(text, cursor));
    }

    fn delete_surrounding(&mut self, _ic: &mut InputContext, before: i32, after: i32) {
        self.s.events.push(HostEvent::DeleteSurrounding(before, after));
    }

    fn forward_key(&mut self, ic: &mut InputContext, key: Key) {
        if let Some(m) = self.s.modules.as_mut() {
            let mut told = Vec::new();
            m.punctuation.forward_key(ic.uid, key, false, &mut told);
            self.s.modules_told(ic, &self.im, self.active, told);
        }
        self.s.hand_back(key, false, -1);
    }

    fn update_preedit(&mut self, ic: &mut InputContext) {
        self.s.update_preedit(ic, &self.im);
    }

    fn update_panel(&mut self, ic: &mut InputContext) {
        self.s.pipeline.mark(ic.uid);
    }

    fn punctuation_candidates(&mut self, unicode: i32) -> Option<Vec<Text>> {
        Some(self.s.modules.as_ref()?.punctuation.get_punctuation_candidates(unicode as u32))
    }

    fn punctuation_get(&mut self, unicode: i32) -> (Text, Text) {
        self.s.modules.as_ref().map_or_else(Default::default, |m| m.punctuation.get_punctuation(unicode as u32))
    }

    fn punctuation_push(&mut self, ic: &mut InputContext, unicode: i32) -> (Text, Text) {
        self.s
            .modules
            .as_mut()
            .map_or_else(Default::default, |m| m.punctuation.push_punctuation_v2(ic.uid, unicode as u32))
    }

    fn temp_list_size(&mut self, ic: &InputContext, owner: TempOwner) -> usize {
        self.s.temp_list(ic, owner).map_or(0, |l| l.size() as usize)
    }
}

pub struct HostCore<'e> {
    pub contexts: InputContexts,
    pub router: KeyRouter,
    s: Shared<'e>,
    profile: Profile,
    available: Vec<String>,
    show_info: bool,
    auto_level: ModelLevel,
    /// 0 the bulk list, else the hardware keyboard's paged window (`setCandidatePagingMode`).
    pub paging_mode: i32,
    scheme: Option<String>,
    reading: Option<ReadingStyle>,
    /// The layout's own grouped keys (`EngineBridge.syncOwnKeys`), into the settings and the temp modes.
    own_keys: Option<Vec<String>>,
    sentence_caps: bool,
    // a computer's English, Some(whether it corrects): [`set_desk_english`](Self::set_desk_english)
    desk_english: Option<bool>,
    settings: Option<EngineSettings>,
    now: i64,
    seq: u64,
    timers: Vec<Timer>,
    group_info_timer: Option<u64>,
}

impl<'e> HostCore<'e> {
    pub fn new(engine: Box<dyn EngineHost + 'e>, setup: HostSetup, modules: Option<ChineseModules>) -> Self {
        let contexts = InputContexts::new(setup.profile.current_group(), DEFAULT_CAPACITY);
        let mut core = Self {
            contexts,
            router: KeyRouter::new(setup.strings.clone()),
            s: Shared {
                engine,
                modules,
                pipeline: KeyPipeline::default(),
                events: Vec::new(),
                strings: setup.strings,
                status_dirty: false,
            },
            profile: setup.profile,
            available: setup.available,
            show_info: setup.show_input_method_information,
            auto_level: setup.auto_level,
            paging_mode: 0,
            scheme: None,
            reading: None,
            own_keys: None,
            sentence_caps: true,
            desk_english: None,
            settings: None,
            now: 0,
            seq: 0,
            timers: Vec::new(),
            group_info_timer: None,
        };
        if setup.first_run && core.available.iter().any(|a| a == im::PINYIN) {
            let mut list = vec![im::PINYIN.to_string()];
            list.extend(core.contexts.group.input_methods.iter().filter(|i| *i != im::PINYIN).cloned());
            core.set_input_methods(&list);
        }
        core
    }

    /// What the entry points told, in order, since the last take.
    pub fn take_events(&mut self) -> Vec<HostEvent> {
        std::mem::take(&mut self.s.events)
    }

    pub fn profile(&self) -> &Profile {
        &self.profile
    }

    pub fn modules(&self) -> Option<&ChineseModules> {
        self.s.modules.as_ref()
    }

    pub fn modules_mut(&mut self) -> Option<&mut ChineseModules> {
        self.s.modules.as_mut()
    }

    /// `f` on the modules (a profile or a file read anew), as one event; what they tell goes out as from a key.
    pub fn with_modules<T>(
        &mut self,
        f: impl FnOnce(&mut ChineseModules, &mut Vec<ModuleEvent<i32>>) -> T,
    ) -> Option<T> {
        self.event(|h| {
            let mut told = Vec::new();
            let r = f(h.s.modules.as_mut()?, &mut told);
            let active = h.contexts.active();
            for e in told {
                let uid = match &e {
                    ModuleEvent::StatusChanged(c) | ModuleEvent::AsTyped(c, _) | ModuleEvent::PanelChanged(c) => *c,
                    // a tip or a file to save needs no context: told with none too
                    _ => match active {
                        Some(uid) => uid,
                        None => {
                            let mut none = InputContext::new(-1, Default::default());
                            h.s.modules_told(&mut none, "", None, vec![e]);
                            continue;
                        }
                    },
                };
                if h.contexts.contains(uid) {
                    h.modules_told(uid, vec![e]);
                }
            }
            Some(r)
        })
    }

    /// The modules' file's text to save (`ChineseModules.conf`).
    pub fn conf(&self, path: &str, old: Option<&str>) -> Option<String> {
        self.s.modules.as_ref()?.conf(path, old)
    }

    // ---- the clock

    /// The host's clock, in milliseconds since it was made.
    pub fn uptime(&self) -> i64 {
        self.now
    }

    /// When the next timer is due, if any.
    pub fn next_due(&self) -> Option<i64> {
        self.timers.iter().map(|t| t.at).min()
    }

    /// Moves the clock `millis` on, as [`Self::advance_to`].
    pub fn advance(&mut self, millis: i64) {
        self.advance_to(self.now + millis);
    }

    /// Sets the clock to `until` (the platform's monotonic milliseconds since it made the core), running each timer
    /// due on the way at its time, in order. The platform calls it before every entry and when [`Self::next_due`]
    /// comes: a timer is set from the clock's time, so one set on a stale clock would go off late.
    pub fn advance_to(&mut self, until: i64) {
        while let Some(i) = (0..self.timers.len())
            .filter(|&i| self.timers[i].at <= until)
            .min_by_key(|&i| (self.timers[i].at, self.timers[i].seq))
        {
            let t = self.timers.remove(i);
            self.now = self.now.max(t.at);
            self.run(t.task);
        }
        self.now = self.now.max(until);
    }

    fn schedule(&mut self, delay: i64, task: Task) -> u64 {
        self.seq += 1;
        self.timers.push(Timer { at: self.now + delay.max(0), seq: self.seq, task });
        self.seq
    }

    fn cancel(&mut self, seq: u64) {
        self.timers.retain(|t| t.seq != seq);
    }

    fn run(&mut self, task: Task) {
        match task {
            Task::HideInfo(uid, serial) => {
                if self.contexts.get(uid).is_some_and(|c| c.serial == serial) {
                    self.event(|h| h.hide_input_method_info(uid));
                }
            }
            Task::GroupInfo => {
                self.group_info_timer = None;
                self.event(|h| {
                    if let Some(uid) = h.contexts.focused() {
                        h.show_input_method_information(uid);
                    }
                });
            }
        }
    }

    // ---- entry points

    /// `activateInputContext`: active (made if new), not focused.
    pub fn activate(&mut self, uid: i32) {
        let made = !self.contexts.contains(uid);
        self.contexts.activate(uid);
        if made && let Some(m) = self.s.modules.as_mut() {
            m.forget(uid);
        }
    }

    /// `deactivateInputContext`.
    pub fn deactivate(&mut self, uid: i32) {
        if !self.contexts.contains(uid) {
            return;
        }
        // its own event: flushed after, no context is active, and the keyboard keeps showing the dropped code
        self.event(|h| {
            if h.contexts.focused() == Some(uid) {
                h.focus_out_ic(uid);
            }
        });
        self.contexts.deactivate(uid);
    }

    /// `focusInputContext`.
    pub fn focus(&mut self, focus: bool) {
        self.event(|h| {
            let Some(uid) = h.contexts.active() else { return };
            let has_focus = h.contexts.get(uid).is_some_and(|c| c.has_focus);
            if focus {
                if has_focus {
                    return;
                }
                if let Some(replaced) = h.contexts.focused() {
                    h.focus_out_ic(replaced);
                }
                h.contexts.focus(uid, true);
                h.activate_input_method(uid);
                h.focus_in(uid);
            } else if has_focus {
                h.focus_out_ic(uid);
            }
        })
    }

    /// `focusOutIn`: out and in again, the engine reset.
    pub fn focus_out_in(&mut self) {
        self.focus(false);
        self.focus(true);
    }

    fn focus_out_ic(&mut self, uid: i32) {
        // now: once its time is up the context may no longer be the active one, and its empty panel goes nowhere
        self.hide_input_method_info(uid);
        // another app bound before this one is left: this one's cleared panel goes nowhere either, so send that one's
        if let Some(active) = self.contexts.active().filter(|&a| a != uid) {
            self.update_panel(active);
        }
        self.contexts.focus(uid, false);
        let Some(ic) = self.contexts.get(uid) else { return };
        if !ic.has(Capability::CLIENT_UNFOCUS_COMMIT) {
            let commit = for_commit(&ic.panel.client_preedit);
            if !commit.is_empty() {
                self.commit(uid, commit, -1);
            }
        }
        self.with_router(uid, |r, ic, im, sv| r.deactivate(ic, im, false, sv));
        KeyStages::focus_out(self, uid);
    }

    /// `setCapabilityFlags`: across the password line, the input method switched out and in.
    pub fn set_capabilities(&mut self, flags: i64) {
        self.event(|h| {
            let Some(uid) = h.contexts.active() else { return };
            let mut out = Vec::new();
            h.contexts.set_capabilities(uid, flags, &mut out);
            h.switched_all(out);
            h.contexts.apply_capabilities(uid);
            h.terminal_told(uid);
        })
    }

    /// A key from the app; whether the host took it (else it went back as a [`HostEvent::Key`]).
    pub fn send_key(
        &mut self,
        key: Key,
        release: bool,
        is_virtual: bool,
        timestamp: i32,
        payload: Option<youmo_engine::session::Action>,
    ) -> bool {
        let Some(uid) = self.contexts.active() else { return false };
        // `RETURN_IF_HAS_NO_FOCUS`: unfocused, the key goes back
        if !self.contexts.get(uid).is_some_and(|c| c.has_focus) {
            self.s.hand_back(key, release, timestamp);
            return false;
        }
        let picked = key.states & KeyStates::PICKED != 0 && !release;
        let key = Key::new(key.sym, key.states & !KeyStates::PICKED);
        // a temp mode reads it as any other key
        let picked = picked && !self.in_temp_mode(uid) && self.with_router(uid, |r, _, im, _| r.types_picked(im, key));
        // a prediction is not what is typed
        if picked && !self.with_router(uid, |_, ic, _, _| KeyRouter::predicting(ic)) {
            self.commit_first();
        }
        let mut e = KeyEvent::new(key, release, is_virtual, timestamp, payload);
        e.picked = picked;
        self.dispatch(uid, &mut e);
        e.accepted()
    }

    /// Whether [`send_key`](Self::send_key) has anything to do with this hardware key: it takes it, or puts in or away
    /// what is shown before the app gets it. Changes nothing. With quick input or Unicode input open it is yes to every
    /// press, theirs to decide. `session`: whether the input method's session would take the event and its argument
    /// ([`Engines::would_take`](youmo_engine::runtime::engines::Engines::would_take)).
    pub fn would_take(&self, key: Key, release: bool, session: impl FnOnce(&str, i32, i32) -> bool) -> bool {
        let Some(ic) = self.focused_active().and_then(|u| self.contexts.get(u)) else { return false };
        let modules = self.s.modules.as_ref();
        if release {
            return false;
        }
        if modules.is_some_and(|m| m.quick_phrase.is_active(ic) || m.unicode.is_active(ic)) {
            return true;
        }
        let im = self.contexts.input_method_of(ic.uid);
        let key = key.normalize();
        let shows = !ic.panel.is_empty(self.list_size(ic));
        let english = self.router.suggests_english(ic, false);
        KeyRouter::would_take(ic, &im, key, shows, english, session, |c| {
            modules.is_some_and(|m| m.punctuation.pushes(ic.uid, c as u32))
        }) || modules.is_some_and(|m| m.would_take(ic.uid, current_im(&im), key))
    }

    /// The input method whose candidates for what is typed are on show; None with any other list or none.
    pub fn composing(&self) -> Option<String> {
        let ic = self.focused_active().and_then(|u| self.contexts.get(u))?;
        let engine = ic.panel.candidate_list == Some(PanelList::Engine);
        let list = ic.property_if_made::<EngineCandidateList>().filter(|l| engine && l.pageable() && l.size() > 0);
        list.map(|_| self.contexts.input_method_of(ic.uid).to_string())
    }

    /// `selectCandidate`: `index` picked if it still shows `text` (empty: not checked).
    pub fn select(&mut self, index: i32, text: &str) -> bool {
        self.event(|h| {
            let Some(uid) = h.contexts.active() else { return false };
            let Some(word) = h.candidate_at(uid, index) else { return false };
            if !h.shows(uid, &word, text) {
                return false;
            }
            h.pick(uid, &word);
            true
        })
    }

    /// What is typed goes in before text typed past the engine (the app's commitAndReset, whose reset follows): the first
    /// candidate, and what a pick and it leave (`event::COMMIT_FIRST`); a temp mode's or a mark's first alone.
    pub fn commit_first(&mut self) -> bool {
        self.event(|h| {
            let Some(uid) = h.contexts.active() else { return false };
            match h.candidate_at(uid, 0) {
                Some(Word::Engine(w)) => h.with_router(uid, |r, ic, im, sv| r.commit_first(ic, im, Some(&w), sv)),
                Some(word) => {
                    h.pick(uid, &word);
                    true
                }
                None if h.in_temp_mode(uid) => false,
                None => h.with_router(uid, |r, ic, im, sv| r.commit_first(ic, im, None, sv)),
            }
        })
    }

    fn in_temp_mode(&mut self, uid: i32) -> bool {
        let (Some(m), Some(ic)) = (self.s.modules.as_mut(), self.contexts.get(uid)) else { return false };
        m.temp_modes().iter().any(|t| t.is_active(ic))
    }

    /// `triggerQuickPhrase`: its code shown above the candidates whatever the input method.
    pub fn trigger_quick_phrase(&mut self) {
        self.event(|h| {
            let Some(uid) = h.contexts.active() else { return };
            if h.s.modules.is_none() {
                return;
            }
            let ic = h.contexts.get_mut(uid).expect("active");
            ic.preedit_enabled = false;
            let mut out = Vec::new();
            let m = h.s.modules.as_mut().expect("checked");
            // the keys go to the first one open, whichever shows
            temp_mode_manager::reset(&mut m.temp_modes(), ic, &mut out);
            m.quick_phrase.start(ic, &mut out);
            h.temp_told(uid, out);
        })
    }

    /// `reloadConfig`'s module files (`KotlinHost.readModuleFilesNow`), as one event: the punctuation table set and its
    /// file's config where it differs (read, not changed: saved only then), chttrans's list, the status shown anew,
    /// and quick input's book, its list redrawn if open, so an entry its card deleted goes at once.
    pub fn reload_modules(&mut self, files: ModuleFiles) {
        let ModuleFiles { punctuation_profile, punctuation_config, chttrans_enabled, quick_phrases } = files;
        self.event(|h| {
            let active = h.contexts.active();
            h.with_modules(|m, out| {
                m.punctuation.set_profile(punctuation_profile, out);
                if m.punctuation.config() != punctuation_config {
                    m.punctuation.set_config(punctuation_config, out);
                }
                m.chttrans.reload(chttrans_enabled);
                m.retry_converter();
                out.extend(active.map(ModuleEvent::StatusChanged));
                m.quick_phrase.reload(quick_phrases);
            });
            h.refresh_quick_phrase();
        })
    }

    /// Quick input's candidate `index` for a long press's card: None for ＋添加, or none shown.
    pub fn quick_phrase_at(&self, index: usize) -> Option<crate::quickphrase_book::Found> {
        let ic = self.contexts.get(self.contexts.active()?)?;
        self.s.modules.as_ref()?.quick_phrase.entry_at(ic, index)
    }

    /// The folders quick input's open list can be viewed by ("" 未分类): none where its entries are all in one, or a key
    /// is typed.
    pub fn quick_list_folders(&self) -> Vec<String> {
        let Some(ic) = self.contexts.active().and_then(|uid| self.contexts.get(uid)) else { return Vec::new() };
        self.s.modules.as_ref().map(|m| m.quick_phrase.list_folders(ic)).unwrap_or_default()
    }

    /// The candidates of quick input's open list in `folder`, ＋添加 last.
    pub fn quick_list_rows(&self, folder: &str) -> Vec<usize> {
        let Some(ic) = self.contexts.active().and_then(|uid| self.contexts.get(uid)) else { return Vec::new() };
        self.s.modules.as_ref().map(|m| m.quick_phrase.list_rows(ic, folder)).unwrap_or_default()
    }

    /// [QuickPhrase::list_folder](crate::quickphrase::QuickPhrase::list_folder).
    pub fn quick_list_folder(&self) -> Option<String> {
        let ic = self.contexts.get(self.contexts.active()?)?;
        self.s.modules.as_ref()?.quick_phrase.list_folder(ic)
    }

    /// [QuickPhrase::turn_folder](crate::quickphrase::QuickPhrase::turn_folder).
    pub fn turn_quick_folder(&mut self, next: bool) {
        self.event(|h| {
            let Some(uid) = h.contexts.active() else { return };
            let Some(m) = h.s.modules.as_mut() else { return };
            let mut out = Vec::new();
            m.quick_phrase.turn_folder(h.contexts.get_mut(uid).expect("active"), next, &mut out);
            h.temp_told(uid, out);
        })
    }

    /// Quick input's list reloaded if open, so an entry its card deleted goes at once.
    pub fn refresh_quick_phrase(&mut self) {
        self.event(|h| {
            let Some(uid) = h.contexts.active() else { return };
            let Some(m) = h.s.modules.as_mut() else { return };
            let mut out = Vec::new();
            m.quick_phrase.refresh(h.contexts.get_mut(uid).expect("active"), &mut out);
            h.temp_told(uid, out);
        })
    }

    /// `triggerUnicode`.
    pub fn trigger_unicode(&mut self) {
        self.event(|h| {
            let Some(uid) = h.contexts.active() else { return };
            let Some(m) = h.s.modules.as_mut() else { return };
            let ic = h.contexts.get_mut(uid).expect("active");
            let (mut out, mut shown) = (Vec::new(), Vec::new());
            // quick input ended only where this one opens: its table may be missing
            if m.unicode.start(ic, &mut shown) && m.quick_phrase.is_active(ic) {
                m.quick_phrase.reset(ic, &mut out);
            }
            out.extend(shown);
            h.temp_told(uid, out);
        })
    }

    /// `statusAreaActions`.
    pub fn status_area(&self) -> Vec<StatusEntry> {
        let Some(uid) = self.contexts.active() else { return Vec::new() };
        let im = self.contexts.input_method_of(uid);
        self.s.modules.as_ref().map_or_else(Vec::new, |m| m.entries(uid, current_im(&im)))
    }

    /// `activateAction`.
    pub fn activate_action(&mut self, id: i32) {
        self.event(|h| {
            let Some(uid) = h.contexts.active() else { return };
            let im = h.contexts.input_method_of(uid);
            let Some(m) = h.s.modules.as_mut() else { return };
            let mut told = Vec::new();
            m.activate(uid, current_im(&im), id, &mut told);
            h.modules_told(uid, told);
        })
    }

    /// `AndroidEngine::reloadConfig`/`setConfigForInputMethod`.
    pub fn configure(&mut self, options: &EngineOptions) {
        self.router.options = RouterOptions {
            page_size: options.page_size_value(),
            english_suggest: options.suggests_english(),
            hardware_english: self.desk_english.is_some(),
            chaizi: options.chaizi(),
        };
        let mut settings = options.to_settings(self.auto_level);
        settings.own_keys = self.own_keys.clone();
        settings.english_sentence_caps = self.sentence_caps;
        settings.english_desk = self.desk_english.is_some();
        settings.english_desk_autocorrect = self.desk_english == Some(true);
        let scheme_changed = self.scheme.as_ref().is_some_and(|s| *s != settings.shuangpin);
        self.scheme = Some(settings.shuangpin.clone());
        let reading_changed = self.reading.is_some_and(|r| r != settings.candidate_reading);
        self.reading = Some(settings.candidate_reading);
        self.send_settings(settings);
        // 双拼's keyboard depends on the scheme: re-announce the keyboard shown, as for a switch
        if let Some(uid) = self.contexts.active()
            && scheme_changed
            && self.contexts.input_method_of(uid) == im::SHUANGPIN
        {
            self.s.events.push(HostEvent::InputMethodChanged(im::SHUANGPIN.into()));
        }
        // 候选词注音 alone changed: what is typed stays, and what is on show is read again
        if reading_changed && !self.is_empty() {
            self.send_key(Key::new(UNICODE + RECALL, KeyStates::VIRTUAL), false, true, -1, None);
        }
    }

    /// `EngineBridge.syncOwnKeys`: the layout's own grouped keys where they changed, to the engine and the temp
    /// modes, which read its codes as letters.
    pub fn set_own_keys(&mut self, own: Option<Vec<String>>) {
        if own == self.own_keys {
            return;
        }
        self.own_keys = own;
        if let Some(mut settings) = self.settings.clone() {
            settings.own_keys = self.own_keys.clone();
            self.send_settings(settings);
        } else if let Some(m) = self.s.modules.as_mut() {
            m.quick_phrase.hooks.own_keys = self.own_keys.as_ref().and_then(|g| {
                let g: Vec<&str> = g.iter().map(String::as_str).collect();
                own_of(&g)
            });
        }
    }

    /// 句首自动大写, a setting of the keyboard's own, to the engine where it changed.
    pub fn set_sentence_caps(&mut self, on: bool) {
        self.sentence_caps = on;
        if let Some(mut settings) = self.settings.clone().filter(|s| s.english_sentence_caps != on) {
            settings.english_sentence_caps = on;
            self.send_settings(settings);
        }
    }

    /// A computer's English ([`EngineSettings::english_desk`]), `Some(autocorrect)`; None: a phone's.
    pub fn set_desk_english(&mut self, desk: Option<bool>) {
        if desk == self.desk_english {
            return;
        }
        self.desk_english = desk;
        self.router.options.hardware_english = desk.is_some();
        if let Some(mut settings) = self.settings.clone() {
            settings.english_desk = desk.is_some();
            settings.english_desk_autocorrect = desk == Some(true);
            self.send_settings(settings);
        }
    }

    /// The settings sent last, sent again: what the platform adds to them (its nine keys, its packs) changed.
    pub fn resend_settings(&mut self) {
        if let Some(settings) = self.settings.clone() {
            self.send_settings(settings);
        }
    }

    fn send_settings(&mut self, settings: EngineSettings) {
        if let Some(m) = self.s.modules.as_mut() {
            m.quick_phrase.hooks.own_keys = settings.own_keyboard();
        }
        self.settings = Some(settings.clone());
        let mut sv = Sv { s: &mut self.s, im: String::new(), active: None };
        self.router.settings(settings, &mut sv);
    }

    /// `isInputPanelEmpty`.
    pub fn is_empty(&self) -> bool {
        let Some(ic) = self.contexts.active().and_then(|u| self.contexts.get(u)) else { return true };
        ic.panel.is_empty(self.list_size(ic))
    }

    /// `resetInputContext`: engine, then temp modes and modules; with `drop` what is typed is dropped.
    pub fn reset(&mut self, drop: bool) {
        self.event(|h| {
            let Some(uid) = h.focused_active() else { return };
            h.with_router(uid, |r, ic, im, sv| r.reset(ic, im, drop, sv));
            KeyStages::reset(h, uid);
        })
    }

    /// The cursor left where it was: [reset](Self::reset), but with nothing typed the engine is not reset, which would
    /// have it take the field's text for another's. The host's own state (temp modes, quotes) starts anew all the same.
    pub fn cursor_left(&mut self) {
        let typed = |h: &mut Self| {
            let uid = h.focused_active()?;
            let ic = h.contexts.get_mut(uid)?;
            let idle = ic.panel.preedit.is_empty() && (ic.panel.candidate_list.is_none() || KeyRouter::predicting(ic));
            Some(!idle)
        };
        if typed(self) != Some(false) {
            return self.reset(true);
        }
        self.event(|h| {
            let Some(uid) = h.focused_active() else { return };
            h.with_router(uid, |r, ic, im, sv| r.drop_predictions(ic, im, sv));
            KeyStages::reset(h, uid);
        })
    }

    /// The panel's code committed as Return commits it, no reset; false with none shown.
    pub fn commit_code(&mut self) -> bool {
        self.event(|h| {
            let Some(uid) = h.focused_active() else { return false };
            if h.contexts.get(uid).is_some_and(|c| c.panel.preedit.is_empty()) {
                return false;
            }
            h.with_router(uid, |r, ic, im, sv| r.enter(ic, im, sv));
            true
        })
    }

    /// 联想's predictions put away (the bar's ×), the context kept; false where none show.
    pub fn drop_predictions(&mut self) -> bool {
        self.event(|h| {
            let Some(uid) = h.focused_active() else { return false };
            h.with_router(uid, |r, ic, im, sv| r.drop_predictions(ic, im, sv))
        })
    }

    /// 清除: what is typed dropped, to be typed again; `keyboard` names the keyboard it was typed on.
    pub fn clear_typed(&mut self, keyboard: impl FnOnce(&str) -> Option<String>) -> Option<Retyping> {
        self.event(|h| {
            let uid = h.focused_active()?;
            // 联想's words with nothing typed are not what is typed
            let p = &h.contexts.get(uid)?.panel;
            if p.preedit.is_empty() && p.client_preedit.is_empty() {
                return None;
            }
            let im = h.contexts.input_method_of(uid);
            let keys = h.with_router(uid, |r, ic, im, sv| r.clear_typed(ic, im, sv));
            let keyboard = keyboard(&im);
            KeyStages::reset(h, uid);
            Some(Retyping { im, keys, keyboard })
        })
    }

    /// [`clear_typed`](Self::clear_typed)'s keys typed again on the keyboard they were typed with; false if not possible.
    pub fn retype(&mut self, typing: &Retyping, keyboard: Option<&str>) -> bool {
        self.event(|h| {
            let Some(uid) = h.focused_active() else { return false };
            let Some(keys) = typing.keys.as_ref() else { return false };
            if h.contexts.input_method_of(uid) != typing.im || keyboard != typing.keyboard.as_deref() {
                return false;
            }
            h.with_router(uid, |r, ic, im, sv| r.retype(ic, im, keys, sv));
            true
        })
    }

    /// `repositionCursor`: the cursor put at `position` in the code row.
    pub fn move_cursor(&mut self, position: i32) {
        self.invoke_action(InvokeActionEvent::new(InvokeAction::LeftClick, position));
    }

    /// A tap at `position` in the code row: the cursor there, and the syllable it falls in listed.
    pub fn tap_code(&mut self, position: i32) {
        let mut e = InvokeActionEvent::new(InvokeAction::LeftClick, position);
        e.lists = true;
        self.invoke_action(e);
    }

    fn invoke_action(&mut self, mut e: InvokeActionEvent) {
        self.event(|h| {
            let Some(uid) = h.focused_active() else { return };
            KeyStages::invoke_action(h, uid, &mut e);
            // nobody took it: `defaultInvokeActionBehavior` commits the app's composing text and resets
            if !e.filtered() {
                let commit = for_commit(&h.contexts.get(uid).expect("focused").panel.client_preedit);
                if !commit.is_empty() {
                    h.commit(uid, commit, -1);
                }
                h.with_router(uid, |r, ic, im, sv| r.reset(ic, im, false, sv));
                KeyStages::reset(h, uid);
            }
        })
    }

    /// `getCandidates`.
    pub fn candidates(&mut self, offset: i32, limit: i32) -> Vec<CandidateEntry> {
        let Some(uid) = self.contexts.active() else { return Vec::new() };
        let Some(list) = self.contexts.get(uid).and_then(|c| c.panel.candidate_list) else { return Vec::new() };
        let last = offset.saturating_add(limit);
        let total = self.total_size(uid, list);
        let end = if total < 0 { last } else { total.min(last) };
        let mut words = Vec::new();
        for i in offset..end {
            match self.of_all(uid, i) {
                Some(w) => words.push((Text::new(), w)),
                None => break,
            }
        }
        self.entries(uid, &words)
    }

    /// What candidate `index` says now, of variables; none for another.
    pub fn candidate_now(&mut self, index: i32) -> Option<Text> {
        let uid = self.contexts.active()?;
        let word = self.candidate_at(uid, index)?;
        self.word_now(uid, word)
    }

    /// As [Self::candidate_now], `index` as [Self::candidates] counts whatever is paged.
    pub fn candidate_of_all_now(&mut self, index: i32) -> Option<Text> {
        let uid = self.contexts.active()?;
        let word = self.of_all(uid, index)?;
        self.word_now(uid, word)
    }

    fn word_now(&mut self, uid: i32, word: Word) -> Option<Text> {
        word.template()?;
        self.entries(uid, &[(Text::new(), word)]).pop()?.now.map(|now| now.text)
    }

    /// `getCandidateAction`: `(id, label)`s.
    pub fn candidate_actions(&mut self, index: i32) -> Vec<(i32, String)> {
        let Some(uid) = self.contexts.active() else { return Vec::new() };
        match self.candidate_at(uid, index) {
            Some(Word::Engine(w)) => self.with_router(uid, |r, ic, _, sv| r.actions(ic, &w, sv)),
            _ => Vec::new(),
        }
    }

    /// `triggerCandidateAction`: if `index` still shows `text`.
    pub fn trigger_candidate_action(&mut self, index: i32, id: i32, text: &str) {
        self.event(|h| {
            let Some(uid) = h.contexts.active() else { return };
            let Some(word) = h.candidate_at(uid, index) else { return };
            if let Word::Engine(w) = &word
                && h.shows(uid, &word, text)
            {
                h.with_router(uid, |r, ic, _, sv| r.trigger_action(ic, w, id, sv));
            }
        })
    }

    /// The engine's long-press act `id` on candidate `index` of all, if it shows `text` as this context converts it
    /// and offers `id`.
    pub fn act_on_candidate(&mut self, index: i32, id: i32, text: &str) -> bool {
        self.event(|h| {
            let Some(uid) = h.contexts.active() else { return false };
            let Some(word) = h.of_all(uid, index) else { return false };
            let Word::Engine(w) = &word else { return false };
            let im = h.contexts.input_method_of(uid);
            if text.is_empty() || h.shown(uid, &word) != h.s.filter_text(uid, &im, &u16s(text)) {
                return false;
            }
            if !h.with_router(uid, |r, ic, _, sv| r.actions(ic, w, sv)).iter().any(|a| a.0 == id) {
                return false;
            }
            h.with_router(uid, |r, ic, _, sv| r.trigger_action(ic, w, id, sv));
            true
        })
    }

    /// `setCandidatePagingMode`.
    pub fn set_candidate_paging_mode(&mut self, mode: i32) {
        self.paging_mode = mode;
        if let Some(uid) = self.contexts.active() {
            self.send_candidates(uid);
        }
    }

    /// `offsetCandidatePage`.
    pub fn offset_candidate_page(&mut self, delta: i32) {
        self.event(|h| {
            let Some(uid) = h.contexts.active() else { return };
            let Some(list) = h.contexts.get(uid).and_then(|c| c.panel.candidate_list) else { return };
            let next = delta > 0;
            if delta == 0 || !h.pageable(uid, list) {
                return;
            }
            let can = if next { h.has_next(uid, list) } else { h.has_prev(uid, list) };
            if !can {
                return;
            }
            match list {
                PanelList::Engine => h.with_router(uid, |r, ic, _, sv| r.turn_page(ic, next, sv)),
                PanelList::Temp(owner) => {
                    let ic = h.contexts.get_mut(uid).expect("active");
                    let l = match owner {
                        TempOwner::Punctuation => ic.property::<PunctuationMarks>().list.as_mut(),
                        TempOwner::QuickPhrase => h.s.modules.as_ref().and_then(|m| m.quick_phrase.list_mut(ic)),
                        TempOwner::Unicode => h.s.modules.as_ref().and_then(|m| m.unicode.list_mut(ic)),
                    };
                    if let Some(l) = l {
                        if next { l.next() } else { l.prev() }
                    }
                }
            }
            h.update_panel(uid);
        })
    }

    /// `toggle()` on the most recent context.
    pub fn toggle(&mut self) {
        self.event(|h| {
            let mut out = Vec::new();
            if let Some(uid) = h.contexts.most_recent() {
                h.contexts.toggle(uid, SwitchReason::Trigger, &mut out);
            }
            h.switched_all(out);
            h.changed_profile();
        })
    }

    /// `enumerate(forward)` on the most recent context.
    pub fn enumerate(&mut self, forward: bool) {
        self.event(|h| {
            let mut out = Vec::new();
            if let Some(uid) = h.contexts.most_recent() {
                h.contexts.enumerate(uid, forward, &mut out);
            }
            h.switched_all(out);
            h.changed_profile();
        })
    }

    /// `setInputMethod`: `im` for the active context, local.
    pub fn set_current_input_method(&mut self, name: &str) {
        self.event(|h| {
            let Some(uid) = h.contexts.active() else { return };
            let mut out = Vec::new();
            h.contexts.set_current_input_method(Some(uid), name, true, &mut out);
            h.switched_all(out);
            h.changed_profile();
        })
    }

    /// `setInputMethod`, not local: for the most recent context and the default from then on.
    pub fn switch_input_method(&mut self, name: &str) {
        self.event(|h| {
            let mut out = Vec::new();
            let recent = h.contexts.most_recent();
            h.contexts.set_current_input_method(recent, name, false, &mut out);
            h.switched_all(out);
            h.changed_profile();
        })
    }

    /// `setEnabledInputMethods`: unknown names dropped, the default kept, every focused context switched, saved.
    pub fn set_input_methods(&mut self, list: &[String]) {
        self.event(|h| {
            let mut out = Vec::new();
            h.contexts.set_input_methods(list, &h.available, &mut out);
            h.switched_all(out);
            h.changed_profile();
            // `InputMethodGroupChanged`: the frontend tells an unfocused active context; fcitx shows the name on
            // focused ones 30 ms after
            if let Some(uid) = h.contexts.active()
                && !h.contexts.get(uid).is_some_and(|c| c.has_focus)
            {
                let im = h.contexts.input_method_of(uid);
                h.s.events.push(HostEvent::InputMethodChanged(im));
            }
            if let Some(t) = h.group_info_timer.take() {
                h.cancel(t);
            }
            h.group_info_timer = Some(h.schedule(GROUP_INFO_DELAY, Task::GroupInfo));
        })
    }

    /// On the active context, or before one is focused under the group's first input method.
    pub fn punctuation_keys(&self) -> Vec<(Text, Text)> {
        let Some(m) = self.s.modules.as_ref() else { return Vec::new() };
        match self.contexts.active() {
            Some(uid) => m.punctuation_keys(uid),
            None => self.start_punctuation_keys(),
        }
    }

    /// [`punctuation_keys`](Self::punctuation_keys) for a fresh host (full width off, unsaved).
    pub fn start_punctuation_keys(&self) -> Vec<(Text, Text)> {
        let Some(m) = self.s.modules.as_ref() else { return Vec::new() };
        // a new host's first context takes the group's first input method, not the one now on
        m.punctuation.keys_with(self.contexts.group.input_methods.first().is_some_and(|i| is_chinese(i)))
    }

    /// What each punctuation key types under a Chinese input method, whichever the group's first is: the settings' keys.
    pub fn chinese_punctuation_keys(&self) -> Vec<(Text, Text)> {
        self.s.modules.as_ref().map_or_else(Vec::new, |m| m.punctuation.keys_with(true))
    }

    /// `currentIme`.
    pub fn current_input_method(&self) -> String {
        match self.contexts.active() {
            Some(uid) => self.contexts.input_method_of(uid),
            None => self.contexts.group.input_methods.first().cloned().unwrap_or_default(),
        }
    }

    /// Whether to tell the user now that the candidates of the input method in use follow their picks since the upgrade
    /// from 0.7.3, which is said once ([Self::order_notice_told]): never in a password or incognito field, whose user it
    /// waits for elsewhere.
    pub fn order_notice_due(&mut self) -> bool {
        let Some(uid) = self.focused_active() else { return false };
        if self.contexts.get(uid).is_none_or(|c| c.has(Capability::PASSWORD_OR_SENSITIVE)) {
            return false;
        }
        let im = self.contexts.input_method_of(uid);
        self.s.engine.order_notice_due(&im)
    }

    /// The notice was shown, whatever field and input method are in use by now.
    pub fn order_notice_told(&mut self) {
        self.s.engine.order_notice_told();
    }

    /// [text] filtered as the active context shows a candidate (繁體: chttrans).
    pub fn shown_text(&mut self, text: &str) -> Text {
        let t = u16s(text);
        let Some(uid) = self.contexts.active() else { return t };
        let im = self.contexts.input_method_of(uid);
        self.s.filter_text(uid, &im, &t)
    }

    /// Runs `block` as one event: the panel and status sent once at its end.
    pub fn batch<T>(&mut self, block: impl FnOnce(&mut Self) -> T) -> T {
        self.event(block)
    }

    // ---- inside

    fn focused_active(&self) -> Option<i32> {
        self.contexts.active().filter(|&u| self.contexts.get(u).is_some_and(|c| c.has_focus))
    }

    fn changed_profile(&mut self) {
        let next = self.profile.with(&self.contexts.group);
        if next.groups == self.profile.groups && next.order == self.profile.order {
            return;
        }
        self.profile = next.clone();
        self.s.events.push(HostEvent::Persist(Persist::ProfileChanged(next)));
    }

    // the switches come after the change, all at once: `switched` changes neither group nor state, so each one's new
    // input method is what Kotlin's callback saw
    fn switched_all(&mut self, out: Vec<Switch>) {
        for sw in out {
            self.switched(sw);
        }
    }

    // `InputContextSwitchInputMethod` and its kin
    fn switched(&mut self, sw: Switch) {
        let uid = sw.uid;
        if !self.contexts.get(uid).is_some_and(|c| c.has_focus) {
            return;
        }
        // ReservedFirst: the old engine out (a switch commits what was typed), the new one in
        let old = sw.old_im.clone();
        self.with_router_im(uid, &old, |r, ic, im, sv| r.deactivate(ic, im, true, sv));
        self.contexts.apply_capabilities(uid);
        self.activate_input_method(uid);
        // a capability or group change posts no InputContextSwitchInputMethod: no temp-mode reset, event or overlay
        if matches!(sw.reason, SwitchReason::CapabilityChanged | SwitchReason::GroupChange) {
            return;
        }
        self.switched_input_method(uid);
        if self.contexts.active() == Some(uid) {
            self.s.events.push(HostEvent::SwitchInputMethod(sw.reason, sw.old_im));
        }
        self.show_input_method_information(uid);
    }

    /// `Instance::activateInputMethod`.
    fn activate_input_method(&mut self, uid: i32) {
        let im = self.contexts.input_method_of(uid);
        let chinese = key_router::is_chinese(&im);
        if let Some(m) = self.s.modules.as_mut() {
            let mut told = Vec::new();
            m.activated(uid, chinese, &mut told);
            self.modules_told(uid, told);
        }
        self.with_router(uid, |r, ic, im, sv| r.activate(ic, im, sv));
        if self.contexts.active() == Some(uid) {
            self.s.events.push(HostEvent::InputMethodChanged(im));
        }
    }

    /// `showInputMethodInformation`: the label as the overlay, hidden after a second or by a key.
    fn show_input_method_information(&mut self, uid: i32) {
        if !self.show_info {
            return;
        }
        let im = self.contexts.input_method_of(uid);
        let display = im::listed(&im).map_or(im.clone(), |l| l.label.to_string());
        let Some(ic) = self.contexts.get_mut(uid) else { return };
        let serial = ic.serial;
        ic.panel.overlay_message = display.clone();
        let old = {
            let o = ic.property::<Overlay>();
            o.last = display;
            o.timer.take()
        };
        self.update_panel(uid);
        if let Some(t) = old {
            self.cancel(t);
        }
        let t = self.schedule(INFO_MILLIS, Task::HideInfo(uid, serial));
        if let Some(ic) = self.contexts.get_mut(uid) {
            ic.property::<Overlay>().timer = Some(t);
        }
    }

    /// `InputState::hideInputMethodInfo`: only the overlay this put up.
    fn hide_input_method_info(&mut self, uid: i32) {
        let Some(ic) = self.contexts.get_mut(uid) else { return };
        let o = ic.property::<Overlay>();
        let Some(t) = o.timer.take() else { return };
        let last = o.last.clone();
        let ours = ic.panel.overlay_message == last;
        if ours {
            ic.panel.overlay_message.clear();
        }
        self.cancel(t);
        if ours {
            self.update_panel(uid);
        }
    }

    // a field of the focused app restarted as a terminal, or as none: the focus stays, the marks change
    fn terminal_told(&mut self, uid: i32) {
        let Some(c) = self.contexts.get(uid).filter(|c| c.has_focus) else { return };
        let terminal = c.has(Capability::TERMINAL);
        let Some(m) = self.s.modules.as_mut() else { return };
        let mut told = Vec::new();
        m.punctuation.set_terminal(terminal, &mut told);
        self.modules_told(uid, told);
    }

    fn modules_told(&mut self, uid: i32, told: Vec<ModuleEvent<i32>>) {
        let im = self.contexts.input_method_of(uid);
        let active = self.contexts.active();
        let Some(ic) = self.contexts.get_mut(uid) else { return };
        self.s.modules_told(ic, &im, active, told);
    }

    // what the temp modes asked of their host, in order
    fn temp_told(&mut self, uid: i32, out: Vec<TempEvent>) {
        for e in out {
            match e {
                TempEvent::Commit(t) => self.commit(uid, t, -1),
                TempEvent::CommitAsIs(t) => self.commit_as_is(uid, t),
                TempEvent::ShowPanel(p) => self.show_panel(uid, p),
                TempEvent::Used(entry, at) => self.s.events.push(HostEvent::QuickPhraseUsed(entry, at)),
                TempEvent::Add => self.s.events.push(HostEvent::QuickPhraseAdd),
            }
        }
    }

    // a temp mode's panel replaces the context's whole panel, sent at the event's end
    fn show_panel(&mut self, uid: i32, panel: TempPanel) {
        let im = self.contexts.input_method_of(uid);
        let Some(ic) = self.contexts.get_mut(uid) else { return };
        let p = &mut ic.panel;
        p.reset();
        p.preedit = panel.preedit;
        p.client_preedit = panel.client_preedit;
        p.aux_up = panel.aux_up;
        p.candidate_list = panel.candidates.map(PanelList::Temp);
        p.quick_phrase = panel.quick_phrase;
        self.s.update_preedit(ic, &im);
        self.update_panel(uid);
    }

    fn with_router<T>(
        &mut self,
        uid: i32,
        f: impl FnOnce(&mut KeyRouter, &mut InputContext, &str, &mut dyn RouterHost) -> T,
    ) -> T
    where
        T: Default,
    {
        let im = self.contexts.input_method_of(uid);
        self.with_router_im(uid, &im, f)
    }

    fn with_router_im<T: Default>(
        &mut self,
        uid: i32,
        im: &str,
        f: impl FnOnce(&mut KeyRouter, &mut InputContext, &str, &mut dyn RouterHost) -> T,
    ) -> T {
        let active = self.contexts.active();
        // the filters read the context's input method now, as Kotlin's do: in a switch the new one, not `im`
        let filter_im = self.contexts.input_method_of(uid);
        let Some(ic) = self.contexts.get_mut(uid) else { return T::default() };
        let mut sv = Sv { s: &mut self.s, im: filter_im, active };
        f(&mut self.router, ic, im, &mut sv)
    }

    fn list_size(&self, ic: &InputContext) -> usize {
        match ic.panel.candidate_list {
            None => 0,
            Some(PanelList::Engine) => ic.property_if_made::<EngineCandidateList>().map_or(0, |l| l.size()),
            Some(PanelList::Temp(owner)) => self.s.temp_list(ic, owner).map_or(0, |l| l.size() as usize),
        }
    }

    fn temp_word(&self, uid: i32, owner: TempOwner, index: i32, of_all: bool) -> Option<Word> {
        let ic = self.contexts.get(uid)?;
        let list = self.s.temp_list(ic, owner)?;
        let (c, global) = if of_all {
            (list.candidates.get(usize::try_from(index).ok()?)?, index)
        } else {
            if index < 0 || index >= list.size() {
                return None;
            }
            (list.candidate(index), list.global(index))
        };
        let (text, template) = (c.text.clone(), c.template.clone());
        Some(Word::Temp { owner, index: global as usize, text, comment: c.comment(), as_is: c.as_is, template })
    }

    fn of_all(&mut self, uid: i32, index: i32) -> Option<Word> {
        match self.contexts.get(uid)?.panel.candidate_list? {
            PanelList::Engine => {
                self.with_router(uid, |r, ic, _, sv| r.candidate_from_all(ic, index, sv)).map(Word::Engine)
            }
            PanelList::Temp(owner) => self.temp_word(uid, owner, index, true),
        }
    }

    fn on_page(&self, uid: i32, index: i32) -> Option<Word> {
        let ic = self.contexts.get(uid)?;
        match ic.panel.candidate_list? {
            PanelList::Engine => ic
                .property_if_made::<EngineCandidateList>()?
                .candidate(usize::try_from(index).ok()?)
                .cloned()
                .map(Word::Engine),
            PanelList::Temp(owner) => self.temp_word(uid, owner, index, false),
        }
    }

    // `candidateAt`: on the page when paging, else among all (every list is bulk)
    fn candidate_at(&mut self, uid: i32, index: i32) -> Option<Word> {
        if self.paging_mode == 0 { self.of_all(uid, index) } else { self.on_page(uid, index) }
    }

    fn label(&self, uid: i32, index: usize) -> Text {
        let Some(ic) = self.contexts.get(uid) else { return Text::new() };
        match ic.panel.candidate_list {
            Some(PanelList::Engine) => {
                ic.property_if_made::<EngineCandidateList>().map_or_else(Text::new, |l| l.label(index))
            }
            Some(PanelList::Temp(owner)) => self
                .s
                .temp_list(ic, owner)
                .filter(|l| (index as i32) < l.size())
                .map_or_else(Text::new, |l| l.label(index).to_vec()),
            None => Text::new(),
        }
    }

    fn total_size(&self, uid: i32, list: PanelList) -> i32 {
        let Some(ic) = self.contexts.get(uid) else { return 0 };
        match list {
            PanelList::Engine => ic.property_if_made::<EngineCandidateList>().map_or(0, |l| l.total_size()),
            PanelList::Temp(owner) => self.s.temp_list(ic, owner).map_or(0, |l| l.total_size()),
        }
    }

    fn pageable(&self, uid: i32, list: PanelList) -> bool {
        match list {
            PanelList::Engine => self
                .contexts
                .get(uid)
                .and_then(|c| c.property_if_made::<EngineCandidateList>())
                .is_some_and(|l| l.pageable()),
            PanelList::Temp(_) => true,
        }
    }

    fn has_prev(&self, uid: i32, list: PanelList) -> bool {
        let Some(ic) = self.contexts.get(uid) else { return false };
        match list {
            PanelList::Engine => ic.property_if_made::<EngineCandidateList>().is_some_and(|l| l.has_prev()),
            PanelList::Temp(owner) => self.s.temp_list(ic, owner).is_some_and(|l| l.has_prev()),
        }
    }

    fn has_next(&mut self, uid: i32, list: PanelList) -> bool {
        match list {
            PanelList::Engine => self.with_router(uid, |r, ic, _, sv| r.has_next(ic, sv)),
            PanelList::Temp(owner) => {
                self.contexts.get(uid).and_then(|ic| self.s.temp_list(ic, owner)).is_some_and(|l| l.has_next())
            }
        }
    }

    fn pick(&mut self, uid: i32, word: &Word) {
        match word {
            Word::Engine(w) => self.with_router(uid, |r, ic, _, sv| r.pick(ic, w, sv)),
            Word::Temp { owner: TempOwner::Punctuation, index, .. } => {
                self.with_router(uid, |r, ic, im, sv| r.select_punctuation(ic, im, *index, sv))
            }
            Word::Temp { owner, index, .. } => {
                let Some(m) = self.s.modules.as_mut() else { return };
                let ic = self.contexts.get_mut(uid).expect("active");
                let mut out = Vec::new();
                match owner {
                    TempOwner::QuickPhrase => m.quick_phrase.select(ic, *index, &mut out),
                    _ => m.unicode.select(ic, *index, &mut out),
                }
                self.temp_told(uid, out);
            }
        }
    }

    fn shown(&mut self, uid: i32, word: &Word) -> Text {
        if word.as_is() {
            return word.text().clone();
        }
        let im = self.contexts.input_method_of(uid);
        self.s.filter_text(uid, &im, word.text())
    }

    // the tapped word by its filtered text; an empty text (a key's pick) is not checked
    fn shows(&mut self, uid: i32, word: &Word, text: &str) -> bool {
        text.is_empty() || self.shown(uid, word) == u16s(text)
    }

    // a page's entries, their texts told to the output filters first: 繁體 asks the engine their forms in one call
    fn entries(&mut self, uid: i32, words: &[(Text, Word)]) -> Vec<CandidateEntry> {
        let texts: Vec<Text> = words
            .iter()
            .flat_map(|(label, w)| {
                [Some(label.clone()), (!w.as_is()).then(|| w.text().clone()), Some(w.comment().clone())]
            })
            .flatten()
            .collect();
        let ahead = self.ahead_begin(uid, &texts);
        let im = self.contexts.input_method_of(uid);
        let out = words
            .iter()
            .map(|(label, w)| {
                let text = self.shown(uid, w);
                // 候选词注音's readings kept while each code point still has one (a rewritten phrase gets none)
                let points = char::decode_utf16(text.iter().copied()).count();
                let readings = if w.readings().len() == points { w.readings().to_vec() } else { Vec::new() };
                let label = if label.is_empty() { Text::new() } else { self.s.filter_text(uid, &im, label) };
                let comment = self.s.filter_text(uid, &im, w.comment());
                let now = w.template().map(|t| {
                    let text = match w {
                        Word::Engine(_) => {
                            let filled = self.s.engine.filled(t).map(|f| u16s(&f));
                            filled.map_or_else(|| text.clone(), |f| self.s.filter_text(uid, &im, &f))
                        }
                        Word::Temp { .. } => {
                            self.s.modules.as_ref().map_or_else(|| text.clone(), |m| m.quick_phrase.listed(t))
                        }
                    };
                    CandidateNow { text, template: t.clone() }
                });
                CandidateEntry { label, text, comment, readings, now }
            })
            .collect();
        if ahead {
            self.s.modules.as_mut().expect("ahead").ahead_end();
        }
        out
    }

    fn ahead_begin(&mut self, uid: i32, texts: &[Text]) -> bool {
        let im = self.contexts.input_method_of(uid);
        self.s.modules.as_mut().is_some_and(|m| m.ahead_begin(uid, current_im(&im), texts))
    }

    fn send_candidates(&mut self, uid: i32) {
        let list = self.contexts.get(uid).and_then(|c| c.panel.candidate_list);
        if self.paging_mode != 0 {
            let Some(list) = list else {
                self.s.events.push(HostEvent::Paged {
                    candidates: Vec::new(),
                    cursor_index: -1,
                    lead_in: 0,
                    has_prev: false,
                    has_next: false,
                    layout_hint: LayoutHint::NotSet,
                });
                return;
            };
            let size = self.contexts.get(uid).map_or(0, |c| self.list_size(c));
            let words: Vec<(Text, Word)> =
                (0..size).filter_map(|i| self.on_page(uid, i as i32).map(|w| (self.label(uid, i), w))).collect();
            let page = self.entries(uid, &words);
            let pageable = self.pageable(uid, list);
            let (cursor_index, lead_in, layout_hint) = self.cursor_and_hint(uid, list);
            let has_prev = pageable && self.has_prev(uid, list);
            let has_next = pageable && self.has_next(uid, list);
            self.s.events.push(HostEvent::Paged {
                candidates: page,
                cursor_index,
                lead_in,
                has_prev,
                has_next,
                layout_hint,
            });
            return;
        }
        let Some(list) = list else {
            self.s.events.push(HostEvent::Candidates {
                total: 0,
                candidates: Vec::new(),
                predicting: false,
                lead: 0,
                lead_in: 0,
            });
            return;
        };
        let mut total = self.total_size(uid, list);
        let limit = if total < 0 { BULK_FIRST } else { total.min(BULK_FIRST) };
        let mut words = Vec::new();
        for i in 0..limit {
            match self.of_all(uid, i) {
                Some(w) => words.push((Text::new(), w)),
                None => {
                    total = words.len() as i32;
                    break;
                }
            }
        }
        let candidates = self.entries(uid, &words);
        let ic = self.contexts.get(uid).expect("active");
        let (predicting, lead, lead_in) = match list {
            PanelList::Engine => ic
                .property_if_made::<EngineCandidateList>()
                .map_or((false, 0, 0), |l| (l.predicting, l.lead(), l.lead_in)),
            PanelList::Temp(owner) => {
                let lead = self
                    .s
                    .temp_list(ic, owner)
                    .map_or(-1, |l| if l.cursor_index() >= 0 { l.global_cursor_index() } else { -1 });
                (false, lead, 0)
            }
        };
        self.s.events.push(HostEvent::Candidates { total, candidates, predicting, lead, lead_in });
    }

    // the page's highlighted one, in how many ms it is, and how the page is laid out
    fn cursor_and_hint(&self, uid: i32, list: PanelList) -> (i32, i64, LayoutHint) {
        let none = (-1, 0, LayoutHint::NotSet);
        let Some(ic) = self.contexts.get(uid) else { return none };
        match list {
            PanelList::Engine => ic
                .property_if_made::<EngineCandidateList>()
                .map_or(none, |l| (l.cursor_index(), l.lead_in, LayoutHint::NotSet)),
            PanelList::Temp(owner) => {
                self.s.temp_list(ic, owner).map_or(none, |l| (l.cursor_index(), 0, l.layout_hint))
            }
        }
    }
}

impl KeyStages for HostCore<'_> {
    type Ic = i32;

    fn pipeline(&mut self) -> &mut KeyPipeline<i32> {
        &mut self.s.pipeline
    }

    // ReservedFirst: a press hides the name
    fn pre_key(&mut self, uid: i32, e: &mut KeyEvent) {
        if !e.release {
            self.hide_input_method_info(uid);
        }
    }

    fn temp_key_event(&mut self, uid: i32, e: &mut KeyEvent) {
        let Some(m) = self.s.modules.as_mut() else { return };
        let Some(ic) = self.contexts.get_mut(uid) else { return };
        // the own keys are cloned for the modes' borrow: not on every key, only one a mode takes
        if !m.temp_modes().iter().any(|t| t.is_active(ic)) {
            return;
        }
        let own = m.quick_phrase.hooks.own_keys.clone();
        let mut out = Vec::new();
        temp_mode_manager::key_event(&mut m.temp_modes(), ic, e, own.as_ref(), &mut out);
        self.temp_told(uid, out);
    }

    fn engine_key_event(&mut self, uid: i32, e: &mut KeyEvent) {
        self.with_router(uid, |r, ic, im, sv| r.key_event(ic, im, e, sv));
    }

    fn temp_trigger(&mut self, uid: i32, e: &mut KeyEvent) {
        let Some(m) = self.s.modules.as_mut() else { return };
        let Some(ic) = self.contexts.get_mut(uid) else { return };
        let mut out = Vec::new();
        temp_mode_manager::check_trigger(&mut m.temp_modes(), ic, e, &mut out);
        self.temp_told(uid, out);
    }

    // fullwidth's key hook, punctuation's and chttrans' hotkeys, in that order
    fn post_key(&mut self, uid: i32, e: &mut KeyEvent) {
        let Some(m) = self.s.modules.as_mut() else { return };
        if let Some(t) = m.full_width.key_hook(&m.status_area, uid, e.key(), e.release) {
            e.accept();
            self.commit(uid, t, -1);
        }
        let im = self.contexts.input_method_of(uid);
        let m = self.s.modules.as_mut().expect("checked");
        let mut told = Vec::new();
        let took = m.punctuation.hotkey(&m.status_area, uid, e.key(), e.release, &mut told)
            || m.chttrans.hotkey(&m.status_area, uid, current_im(&im), e.key(), e.release, &mut told);
        if took {
            e.filter_and_accept();
        }
        self.modules_told(uid, told);
    }

    fn key_result(&mut self, uid: i32, e: &KeyEvent) {
        if self.router.take_passed() {
            let wide = self.s.modules.as_ref().and_then(|m| m.full_width.key_hook(&m.status_area, uid, e.key(), false));
            let half = char::from_u32(KeySyms::to_unicode(e.key().sym) as u32).filter(|_| !e.accepted());
            if let Some(text) = wide.or(half.map(|c| c.encode_utf16(&mut [0; 2]).to_vec())) {
                self.with_router(uid, |r, ic, im, sv| r.app_typed(ic, im, &text, sv));
            }
        }
        let Some(m) = self.s.modules.as_mut() else { return };
        let mut told = Vec::new();
        m.punctuation.key_result(uid, e.key(), e.release, e.accepted(), &mut told);
        self.modules_told(uid, told);
    }

    fn forwarded(&mut self, uid: i32, e: &ForwardKeyEvent) {
        let Some(m) = self.s.modules.as_mut() else { return };
        let mut told = Vec::new();
        m.punctuation.forward_key(uid, e.key, e.release, &mut told);
        self.modules_told(uid, told);
    }

    fn temp_invoke_action(&mut self, uid: i32, e: &mut InvokeActionEvent) {
        let Some(m) = self.s.modules.as_mut() else { return };
        let Some(ic) = self.contexts.get_mut(uid) else { return };
        let mut out = Vec::new();
        temp_mode_manager::invoke_action(&mut m.temp_modes(), ic, e, &mut out);
        self.temp_told(uid, out);
    }

    fn engine_invoke_action(&mut self, uid: i32, e: &mut InvokeActionEvent) {
        self.with_router(uid, |r, ic, im, sv| r.invoke_action(ic, im, e, sv));
    }

    fn temp_reset(&mut self, uid: i32) {
        let Some(m) = self.s.modules.as_mut() else { return };
        let Some(ic) = self.contexts.get_mut(uid) else { return };
        let mut out = Vec::new();
        temp_mode_manager::reset(&mut m.temp_modes(), ic, &mut out);
        self.temp_told(uid, out);
    }

    fn on_reset(&mut self, uid: i32) {
        let Some(m) = self.s.modules.as_mut() else { return };
        let mut told = Vec::new();
        m.punctuation.on_reset(uid, &mut told);
        self.modules_told(uid, told);
    }

    fn on_focus_in(&mut self, uid: i32) {
        let terminal = self.contexts.get(uid).is_some_and(|c| c.has(Capability::TERMINAL));
        let Some(m) = self.s.modules.as_mut() else { return };
        let mut told = Vec::new();
        m.punctuation.set_terminal(terminal, &mut told);
        m.punctuation.on_focus_in(uid, &mut told);
        self.modules_told(uid, told);
    }

    fn on_focus_out(&mut self, uid: i32) {
        if let Some(m) = self.s.modules.as_mut() {
            m.punctuation.on_focus_out(uid);
        }
    }

    fn filter_commit(&mut self, uid: i32, text: Text) -> Text {
        let im = self.contexts.input_method_of(uid);
        let active = self.contexts.active();
        let Some(ic) = self.contexts.get_mut(uid) else { return text };
        self.s.filter_commit(ic, &im, active, text)
    }

    fn out_commit(&mut self, _uid: i32, text: Text, cursor: i32) {
        self.s.events.push(HostEvent::Commit(text, cursor));
    }

    fn out_delete_surrounding(&mut self, _uid: i32, before: i32, after: i32) {
        self.s.events.push(HostEvent::DeleteSurrounding(before, after));
    }

    fn out_hand_back(&mut self, _uid: i32, key: Key, release: bool, timestamp: i32) {
        self.s.hand_back(key, release, timestamp);
    }

    /// `InputContextFlushUI`.
    fn out_panel(&mut self, uid: i32) {
        if self.contexts.active() != Some(uid) {
            return;
        }
        let Some(ic) = self.contexts.get(uid) else { return };
        let p = &ic.panel;
        if p.is_empty(self.list_size(ic)) {
            let overlay = if p.overlay_message.is_empty() {
                FormattedText::EMPTY
            } else {
                FormattedText::of(u16s(&p.overlay_message), 0, -1)
            };
            self.s.events.push(HostEvent::InputPanel {
                preedit: FormattedText::EMPTY,
                aux_up: overlay,
                aux_down: FormattedText::EMPTY,
                quick_phrase: false,
                code: false,
                code_syllables: Vec::new(),
                syllable_listed: -1,
            });
        } else {
            let shown = [p.preedit.clone(), p.aux_up.clone(), p.aux_down.clone()];
            let (quick_phrase, code) = (p.quick_phrase, p.code && !p.preedit.is_empty());
            let code_syllables = p.code_syllables.clone();
            let syllable_listed = p.syllable_listed.map_or(-1, |i| i as i32);
            let texts: Vec<Text> = shown.iter().map(FormattedText::text).collect();
            let ahead = self.ahead_begin(uid, &texts);
            let im = self.contexts.input_method_of(uid);
            let [preedit, aux_up, aux_down] = shown.map(|t| self.s.output_filter(uid, &im, &t));
            if ahead {
                self.s.modules.as_mut().expect("ahead").ahead_end();
            }
            self.s.events.push(HostEvent::InputPanel {
                preedit,
                aux_up,
                aux_down,
                quick_phrase,
                code,
                code_syllables,
                syllable_listed,
            });
        }
        self.send_candidates(uid);
    }

    fn out_flushed(&mut self) {
        if !self.s.status_dirty {
            return;
        }
        self.s.status_dirty = false;
        let Some(uid) = self.contexts.active() else { return };
        let im = self.contexts.input_method_of(uid);
        // no modules: the area is empty, still told with the input method (Kotlin's null status area)
        let (entries, punctuation, full_width) = match self.s.modules.as_ref() {
            Some(m) => (m.entries(uid, current_im(&im)), m.punctuation_keys(uid), m.full_width_on(uid)),
            None => Default::default(),
        };
        self.s.events.push(HostEvent::StatusArea { entries, im, punctuation, full_width });
    }
}

// `Text::toStringForCommit`: the segments not DontCommit
fn for_commit(t: &FormattedText) -> Text {
    t.strings
        .iter()
        .enumerate()
        .filter(|(i, _)| t.flags.get(*i).copied().unwrap_or(0) & TextFormatFlag::DONT_COMMIT == 0)
        .flat_map(|(_, s)| s.iter().copied())
        .collect()
}
