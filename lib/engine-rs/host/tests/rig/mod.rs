// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! TempModeRig (ime-core tests): the two temp modes registered as fcitx loads them, a recording engine, a host
//! keeping commits and the last panel; the key phases are KeyPipeline's with no hooks.
#![allow(dead_code)]

use std::sync::Arc;

use youmo_engine::text::lossy;
use youmo_host::input_context::{InputContext, InputState};
use youmo_host::key::{InvokeAction, InvokeActionEvent, Key, KeyEvent};
use youmo_host::quickphrase::{QuickPhrase, QuickPhraseHooks, QuickPhraseStrings};
use youmo_host::quickphrase_book::{QuickPhraseBook, QuickPhraseEntry};
use youmo_host::temp_mode::{TempCandidateList, TempEvent, TempMode, TempPanel, temp_mode_manager};
use youmo_host::unicode_input::{UnicodeInput, UnicodeStrings};

pub struct Rig {
    pub log: Vec<String>,
    /// Past the commit filters, each also in the commits.
    pub as_is: Vec<String>,
    pub engine_keys: Vec<i32>,
    pub panel: TempPanel,
    pub used: Vec<(QuickPhraseEntry, i64)>,
    pub added: usize,
    pub quick_phrase: QuickPhrase,
    pub unicode: UnicodeInput,
    pub ic: InputContext,
}

impl Rig {
    pub fn new(book: Arc<QuickPhraseBook>, data: Option<Vec<u8>>, hooks: QuickPhraseHooks) -> Self {
        Self::with_data(book, Box::new(move || data.clone()), hooks)
    }

    pub fn with_data(
        book: Arc<QuickPhraseBook>,
        data: Box<dyn Fn() -> Option<Vec<u8>> + Send>,
        hooks: QuickPhraseHooks,
    ) -> Self {
        let mut ic = InputContext::new(1, InputState::default());
        ic.has_focus = true;
        Self {
            log: Vec::new(),
            as_is: Vec::new(),
            engine_keys: Vec::new(),
            panel: TempPanel::default(),
            used: Vec::new(),
            added: 0,
            quick_phrase: QuickPhrase::new(Box::new(move || book.clone()), QuickPhraseStrings::default(), hooks),
            unicode: UnicodeInput::new(data, UnicodeStrings::default(), Box::new(|job| job())),
            ic,
        }
    }

    fn apply(&mut self, events: Vec<TempEvent>) {
        for e in events {
            match e {
                TempEvent::Commit(t) => self.log.push(format!("commit {}", lossy(&t))),
                TempEvent::CommitAsIs(t) => {
                    self.as_is.push(lossy(&t));
                    self.log.push(format!("commit {}", lossy(&t)));
                }
                TempEvent::ShowPanel(p) => self.panel = p,
                TempEvent::Used(entry, at) => self.used.push((entry, at)),
                TempEvent::Add => self.added += 1,
            }
        }
    }

    /// `KeyPipeline.dispatch` with no hooks.
    pub fn dispatch(&mut self, mut e: KeyEvent) -> KeyEvent {
        let mut out = Vec::new();
        {
            let mut modes: [&mut dyn TempMode; 2] = [&mut self.quick_phrase, &mut self.unicode];
            temp_mode_manager::key_event(&mut modes, &mut self.ic, &mut e, None, &mut out);
            if !e.filtered() {
                if !e.release {
                    self.engine_keys.push(e.key().sym);
                }
                temp_mode_manager::check_trigger(&mut modes, &mut self.ic, &mut e, &mut out);
            }
        }
        self.apply(out);
        if !e.accepted() {
            self.log.push(format!("back {:x}", e.orig_key().sym));
        }
        e
    }

    /// `KeyPipeline.invokeAction`; the recording engine takes none.
    pub fn invoke_action(&mut self, action: InvokeAction, cursor: i32) -> InvokeActionEvent {
        let mut e = InvokeActionEvent::new(action, cursor);
        let mut out = Vec::new();
        let mut modes: [&mut dyn TempMode; 2] = [&mut self.quick_phrase, &mut self.unicode];
        temp_mode_manager::invoke_action(&mut modes, &mut self.ic, &mut e, &mut out);
        self.apply(out);
        e
    }

    pub fn press_with(&mut self, sym: i32, states: i32) -> KeyEvent {
        self.dispatch(KeyEvent::new(Key::new(sym, states), false, false, -1, None))
    }

    pub fn press(&mut self, sym: i32) -> KeyEvent {
        self.press_with(sym, 0)
    }

    pub fn release(&mut self, sym: i32, states: i32) -> KeyEvent {
        self.dispatch(KeyEvent::new(Key::new(sym, states), true, false, -1, None))
    }

    pub fn type_text(&mut self, s: &str) {
        for c in s.encode_utf16() {
            self.press(c as i32);
        }
    }

    pub fn refresh(&mut self) {
        let mut out = Vec::new();
        self.quick_phrase.refresh(&mut self.ic, &mut out);
        self.apply(out);
    }

    #[allow(dead_code, reason = "the suites that turn no folder have it too")]
    pub fn turn_folder(&mut self, next: bool) {
        let mut out = Vec::new();
        self.quick_phrase.turn_folder(&mut self.ic, next, &mut out);
        self.apply(out);
    }

    pub fn reload(&mut self, book: Arc<QuickPhraseBook>) {
        self.quick_phrase.reload(Box::new(move || book.clone()));
    }

    pub fn preedit(&self) -> String {
        lossy(&self.panel.preedit.text())
    }

    pub fn client_preedit(&self) -> String {
        lossy(&self.panel.client_preedit.text())
    }

    pub fn aux(&self) -> String {
        lossy(&self.panel.aux_up.text())
    }

    fn mode(&self) -> Option<&dyn TempMode> {
        use youmo_host::panel::TempOwner;
        match self.panel.candidates? {
            TempOwner::QuickPhrase => Some(&self.quick_phrase),
            TempOwner::Unicode => Some(&self.unicode),
            TempOwner::Punctuation => None,
        }
    }

    /// The panel's list.
    pub fn list(&self) -> Option<&TempCandidateList> {
        self.mode()?.list(&self.ic)
    }

    pub fn page(&self) -> Vec<String> {
        self.list().map_or(Vec::new(), |l| (0..l.size()).map(|i| lossy(&l.candidate(i).text)).collect())
    }

    pub fn comments(&self) -> Vec<String> {
        self.list().map_or(Vec::new(), |l| (0..l.size()).map(|i| lossy(&l.candidate(i).comment())).collect())
    }

    /// As the panel's list picks it; false for none.
    pub fn tap(&mut self, global_index: usize) -> bool {
        let Some(owner) = self.panel.candidates else { return false };
        if self.list().is_none_or(|l| global_index >= l.candidates.len()) {
            return false;
        }
        let mut out = Vec::new();
        use youmo_host::panel::TempOwner;
        match owner {
            TempOwner::QuickPhrase => self.quick_phrase.select(&mut self.ic, global_index, &mut out),
            TempOwner::Unicode => self.unicode.select(&mut self.ic, global_index, &mut out),
            TempOwner::Punctuation => {}
        }
        self.apply(out);
        true
    }

    pub fn commits(&self) -> Vec<String> {
        self.log.iter().filter_map(|l| l.strip_prefix("commit ").map(str::to_string)).collect()
    }
}

/// The app's Unicode data.
pub fn unicode_data() -> Vec<u8> {
    let repo = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    std::fs::read(repo.join("app/src/main/host-assets/pkgdata/unicode/charselectdata")).unwrap()
}

pub fn no_book() -> Arc<QuickPhraseBook> {
    Arc::new(QuickPhraseBook::default())
}
