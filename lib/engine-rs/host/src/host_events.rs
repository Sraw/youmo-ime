// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `HostEvent` and `Persist` (ime-core `host/HostEvents.kt`, `HostCore.kt`): what the host core tells the platform,
//! returned in order from each entry point instead of called back.

use youmo_engine::text::Text;

use crate::FormattedText;
use crate::input_contexts::SwitchReason;
use crate::panel::LayoutHint;
use crate::profile::Profile;
use crate::quickphrase_book::QuickPhraseEntry;
use crate::status_area::StatusEntry;

/// `CandidateEntry` (`CandidateWord`): text and comment through the output filters; `readings` one per code point.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CandidateEntry {
    pub label: Text,
    pub text: Text,
    pub comment: Text,
    pub readings: Vec<Text>,
    /// Of variables: what it says now. `text` names it to a pick, whatever it says by then.
    pub now: Option<CandidateNow>,
}

/// What a candidate of variables says at the moment asked, and the variables text it is filled in from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CandidateNow {
    pub text: Text,
    pub template: String,
}

/// Host state that belongs in a config file, told as it changes.
#[derive(Clone, Debug, PartialEq)]
pub enum Persist {
    ProfileChanged(Profile),
    /// A module's file ([`crate::module_configs`]'s paths); its text from `ChineseModules::conf`.
    ConfChanged(String),
}

/// One per frontend callback. Input methods go by name: the platform looks up the rest of the entry.
#[derive(Clone, Debug, PartialEq)]
pub enum HostEvent {
    Commit(Text, i32),
    ClientPreedit(FormattedText),
    InputPanel {
        preedit: FormattedText,
        aux_up: FormattedText,
        aux_down: FormattedText,
        quick_phrase: bool,
        /// `preedit` is the session's code: what 编码行 输入框里 may write into the field.
        code: bool,
        /// The syllables of `preedit` a tap lists, each its first and last place, and which is listed, -1 for none.
        code_syllables: Vec<(i32, i32)>,
        syllable_listed: i32,
    },
    /// `updateCandidatesBulk`'s first 16; `predicting`: 联想's with nothing typed; `lead`: drawn as the first, -1 none.
    Candidates {
        total: i32,
        candidates: Vec<CandidateEntry>,
        predicting: bool,
        lead: i32,
        lead_in: i64,
    },
    /// `updateCandidatesPaged`, for the hardware keyboard's window.
    Paged {
        candidates: Vec<CandidateEntry>,
        cursor_index: i32,
        /// As [Candidates](Self::Candidates)'s, of [cursor_index].
        lead_in: i64,
        has_prev: bool,
        has_next: bool,
        layout_hint: LayoutHint,
    },
    /// Not taken, or forwarded (timestamp -1).
    Key {
        sym: i32,
        states: i32,
        unicode: i32,
        up: bool,
        timestamp: i32,
    },
    DeleteSurrounding(i32, i32),
    /// Or the group changed under an unfocused one.
    InputMethodChanged(String),
    /// `InputContextSwitchInputMethod` on the active context: the reason and the old input method.
    SwitchInputMethod(SwitchReason, String),
    /// `punctuation`: the keys' marks, computed with the status; `full_width`: keys type full width too.
    StatusArea {
        entries: Vec<StatusEntry>,
        im: String,
        punctuation: Vec<(Text, Text)>,
        full_width: bool,
    },
    /// After a letter or digit with "half width after a letter or number" on; empty, none.
    PunctuationAsTyped(Vec<String>),
    Tip(String),
    /// Kotlin's `QuickPhraseHooks.used`, a callback there: an entry committed, at that time.
    QuickPhraseUsed(QuickPhraseEntry, i64),
    /// `QuickPhraseHooks.add`: ＋添加 tapped.
    QuickPhraseAdd,
    /// Kotlin's `persist` callback, here in the same stream.
    Persist(Persist),
}

impl HostEvent {
    pub const EMPTY_PANEL: HostEvent = HostEvent::InputPanel {
        preedit: FormattedText::EMPTY,
        aux_up: FormattedText::EMPTY,
        aux_down: FormattedText::EMPTY,
        quick_phrase: false,
        code: false,
        code_syllables: Vec::new(),
        syllable_listed: -1,
    };
}
