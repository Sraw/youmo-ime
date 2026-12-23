// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `ChineseModules` and `ModuleInputs` (ime-core `host/ChineseModules.kt`): the modules the app's fcitx loads, in
//! fcitx's registration order, keyed by the context's uid. The host core runs their hooks in the Kotlin lists' order.

use std::sync::Arc;

use youmo_engine::text::Text;

use crate::ModuleEvent;
use crate::chinese_converter::ChineseConverter;
use crate::chttrans::{Chttrans, Conversion, CurrentIm};
use crate::formatted_text::FormattedText;
use crate::full_width::FullWidth;
use crate::key::Key;
use crate::key_router::HostStrings;
use crate::module_configs;
use crate::punctuation::{Punctuation, PunctuationConfig, PunctuationProfile};
use crate::quickphrase::{BookSource, QuickPhrase, QuickPhraseHooks};
use crate::quickphrase_book::QuickPhraseBook;
use crate::status_area::{StatusArea, StatusEntry};
use crate::temp_mode::TempMode;
use crate::unicode_input::{Background, UnicodeInput, own_thread};

/// Whether the user holds a form back.
pub type Withheld = Box<dyn FnMut(&[u16]) -> bool + Send>;
/// [`Withheld`] of each text, at once.
pub type WithheldOf = Box<dyn FnMut(&[Text]) -> Vec<bool> + Send>;

/// The converter and the Unicode data are read on first need, as fcitx loads OpenCC and `charselectdata` lazily.
pub struct ModuleInputs {
    pub punctuation_profile: PunctuationProfile,
    pub punctuation_config: PunctuationConfig,
    pub chttrans_enabled: Vec<String>,
    pub converter: Box<dyn FnMut() -> Option<ChineseConverter> + Send>,
    /// A character the user blocked or 生僻字屏蔽 holds back: 简繁 leaves its source in place of it.
    pub withheld: Withheld,
    /// `withheld` of each, at once; None asks `withheld` one by one.
    pub withheld_of: Option<WithheldOf>,
    pub quick_phrases: BookSource,
    pub quick_phrase_hooks: QuickPhraseHooks,
    pub char_select_data: Box<dyn Fn() -> Option<Vec<u8>> + Send>,
    pub background: Background,
}

impl ModuleInputs {
    /// `ModuleInputs`' defaults: no converter, no quick phrases, no Unicode data.
    pub fn new(punctuation_profile: PunctuationProfile) -> Self {
        let book = Arc::new(QuickPhraseBook::default());
        Self {
            punctuation_profile,
            punctuation_config: PunctuationConfig::default(),
            chttrans_enabled: Vec::new(),
            converter: Box::new(|| None),
            withheld: Box::new(|_| false),
            withheld_of: None,
            quick_phrases: Box::new(move || book.clone()),
            quick_phrase_hooks: QuickPhraseHooks::default(),
            char_select_data: Box::new(|| None),
            background: own_thread(),
        }
    }
}

/// What the module files say, read anew by `reloadConfig` (`KotlinHost.readModuleFilesNow`): the punctuation table
/// and its file, chttrans's file, quick input's files with the user's own entries.
pub struct ModuleFiles {
    pub punctuation_profile: PunctuationProfile,
    pub punctuation_config: PunctuationConfig,
    pub chttrans_enabled: Vec<String>,
    pub quick_phrases: BookSource,
}

/// `AndroidEngine::activate`'s order.
pub const CHINESE_ACTIONS: [&str; 3] = [Chttrans::ACTION, "punctuation", "fullwidth"];

pub struct ChineseModules {
    pub status_area: StatusArea<i32>,
    pub punctuation: Punctuation<i32>,
    pub full_width: FullWidth,
    pub chttrans: Chttrans,
    pub quick_phrase: QuickPhrase,
    pub unicode: UnicodeInput,
    load_converter: Box<dyn FnMut() -> Option<ChineseConverter> + Send>,
    converter: Option<Option<ChineseConverter>>,
    withheld: Withheld,
    withheld_of: Option<WithheldOf>,
}

impl ChineseModules {
    pub fn new(inputs: ModuleInputs, strings: &HostStrings) -> Self {
        let mut status_area = StatusArea::new();
        // registration order gives the status ids 1..
        let punctuation = Punctuation::new(inputs.punctuation_profile, inputs.punctuation_config, &mut status_area);
        let full_width = FullWidth::new(&mut status_area);
        let chttrans = Chttrans::new(inputs.chttrans_enabled, &mut status_area);
        let quick_phrase =
            QuickPhrase::new(inputs.quick_phrases, strings.quick_phrase.clone(), inputs.quick_phrase_hooks);
        let unicode = UnicodeInput::new(inputs.char_select_data, strings.unicode.clone(), inputs.background);
        Self {
            status_area,
            punctuation,
            full_width,
            chttrans,
            quick_phrase,
            unicode,
            load_converter: inputs.converter,
            converter: None,
            withheld: inputs.withheld,
            withheld_of: inputs.withheld_of,
        }
    }

    /// The temp modes in fcitx's registration order.
    pub fn temp_modes(&mut self) -> [&mut dyn TempMode; 2] {
        [&mut self.quick_phrase, &mut self.unicode]
    }

    /// Whether a press of `key` does something past the engine: opens a temp mode, types a full-width character,
    /// turns a toggle over.
    pub fn would_take(&self, ic: i32, im: CurrentIm, key: Key) -> bool {
        self.quick_phrase.triggered_by(key)
            || self.unicode.triggered_by(key)
            || self.full_width.key_hook(&self.status_area, ic, key, false).is_some()
            || self.punctuation.toggled_by(&self.status_area, ic, key)
            || self.chttrans.toggled_by(&self.status_area, ic, im, key)
    }

    // loaded once chttrans first converts, as Kotlin's `by lazy`
    fn converter_if(&mut self, converts: bool) -> Option<&ChineseConverter> {
        if converts && self.converter.is_none() {
            self.converter = Some((self.load_converter)());
        }
        self.converter.as_ref().and_then(Option::as_ref)
    }

    /// A converter that did not load read again at its next use: its data may be there now (HarmonyOS before the
    /// first unlock has none), where a load per key would not do.
    pub fn retry_converter(&mut self) {
        if matches!(self.converter, Some(None)) {
            self.converter = None;
        }
    }

    /// The commit filters in order: punctuation (notes the last character), full width, chttrans.
    pub fn commit_filter(&mut self, ic: i32, im: CurrentIm, text: Text, out: &mut Vec<ModuleEvent<i32>>) -> Text {
        self.punctuation.commit_filter(ic, &text, out);
        let text = self.full_width.commit_filter(&self.status_area, ic, &text);
        let converts = self.chttrans.converts(&self.status_area, ic, im);
        self.converter_if(converts);
        let mut conversion =
            Conversion { converter: self.converter.as_ref().and_then(Option::as_ref), withheld: &mut *self.withheld };
        self.chttrans.commit_filter(&self.status_area, ic, im, &text, &mut conversion)
    }

    /// The output filter (chttrans).
    pub fn output_filter(&mut self, ic: i32, im: CurrentIm, text: &FormattedText) -> FormattedText {
        let converts = self.chttrans.converts(&self.status_area, ic, im);
        self.converter_if(converts);
        let mut conversion =
            Conversion { converter: self.converter.as_ref().and_then(Option::as_ref), withheld: &mut *self.withheld };
        self.chttrans.output_filter(&self.status_area, ic, im, text, &mut conversion)
    }

    /// `filteringAhead`'s start: the page's forms asked at once; true when [ahead_end](Self::ahead_end) is owed.
    pub fn ahead_begin(&mut self, ic: i32, im: CurrentIm, texts: &[Text]) -> bool {
        let converts = self.chttrans.converts(&self.status_area, ic, im);
        self.converter_if(converts);
        let converter = self.converter.as_ref().and_then(Option::as_ref);
        let withheld = &mut self.withheld;
        let mut one_by_one = |t: &[Text]| t.iter().map(|x| withheld(x)).collect::<Vec<_>>();
        let withheld_of: &mut dyn FnMut(&[Text]) -> Vec<bool> = match self.withheld_of.as_mut() {
            Some(f) => f,
            None => &mut one_by_one,
        };
        self.chttrans.ahead_begin(&self.status_area, ic, im, converter, texts, withheld_of)
    }

    pub fn ahead_end(&mut self) {
        self.chttrans.ahead_end();
    }

    /// The activation listener: a Chinese input method puts the three toggles up, any other none.
    pub fn activated(&mut self, ic: i32, chinese: bool, out: &mut Vec<ModuleEvent<i32>>) {
        let names: &[&str] = if chinese { &CHINESE_ACTIONS } else { &[] };
        self.status_area.set_input_method_actions(ic, names, out);
    }

    pub fn entries(&self, ic: i32, im: CurrentIm) -> Vec<StatusEntry> {
        self.status_area.entries(ic, |id, _| {
            if id == self.punctuation.action_id() {
                self.punctuation.look()
            } else if id == self.full_width.action_id() {
                self.full_width.look()
            } else {
                self.chttrans.look(im)
            }
        })
    }

    /// `StatusArea.activate`: the action named by `id`.
    pub fn activate(&mut self, ic: i32, im: CurrentIm, id: i32, out: &mut Vec<ModuleEvent<i32>>) {
        match self.status_area.activate(id) {
            Some("punctuation") => self.punctuation.activate(ic, out),
            Some("fullwidth") => self.full_width.activate(ic, out),
            Some(Chttrans::ACTION) => self.chttrans.toggle(&self.status_area, ic, im, out),
            _ => {}
        }
    }

    /// `EnginePunctuation.keys(ic)`.
    pub fn punctuation_keys(&self, ic: i32) -> Vec<(Text, Text)> {
        self.punctuation.keys(&self.status_area, ic)
    }

    /// `HostModules.fullWidth`: on for the context, its input method having the toggle.
    pub fn full_width_on(&self, ic: i32) -> bool {
        self.full_width.enabled() && self.full_width.in_white_list(&self.status_area, ic)
    }

    /// A context made anew for `ic`: the old one's state goes, as Kotlin's went with its `InputContext`.
    pub fn forget(&mut self, ic: i32) {
        self.status_area.forget(ic);
        self.punctuation.forget(ic);
    }

    /// The file's text to save; None for a file no module keeps.
    pub fn conf(&self, path: &str, old: Option<&str>) -> Option<String> {
        match path {
            module_configs::PUNCTUATION => Some(module_configs::punctuation_text(old, self.punctuation.config())),
            module_configs::CHTTRANS => Some(module_configs::chttrans_text(old, self.chttrans.enabled_im())),
            _ => None,
        }
    }
}
