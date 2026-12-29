// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's input-method settings (`EngineSettings.kt`).

use crate::pinyin::own_schemes::OwnSchemes;
use crate::pinyin::scheme_file::is_id;
use crate::pinyin::{Corrections, Fuzzy, NineKeyLetters, ShuangpinScheme};
use crate::platform::UserFiles;
use crate::reading::ReadingStyle;
use crate::stroke::StrokeMode;
use crate::stroke::aux_code::AuxScheme;
use std::collections::BTreeMap;

/// `EngineSettings.DEFAULT_PAGE_SIZE`.
pub const DEFAULT_PAGE_SIZE: i32 = 7;
/// `EngineSettings.ZIRANMA`: libime's and 0.4's default.
pub const ZIRANMA: &str = "Ziranma";
/// `EngineSettings.XIAOHE`: the app's default, and what a dropped scheme is read as.
pub const XIAOHE: &str = "Xiaohe";
pub const MS: &str = "MS";
pub const SHOUDAO: &str = "Shoudao";
pub const LUAN17: &str = "Luan17";
/// `EngineSettings.STROKE_GROUP`: 笔画's table settings.
pub const STROKE_GROUP: &str = "Stroke";
/// `StrokeFilter.SINGLES`.
pub const STROKE_SINGLES: i32 = crate::stroke::FILTER_SINGLES as i32;

/// `EngineSettings.SCHEMES`: libime's config names to the schemes' own, in that order.
pub const SCHEMES: [(&str, &str); 5] =
    [(ZIRANMA, "ZIRANMA"), (MS, "MICROSOFT"), (XIAOHE, "XIAOHE"), (SHOUDAO, "SHOUDAO"), (LUAN17, "LUAN17")];

/// 性能档位 (`ModelLevel`): how much of the sentence models pinyin runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ModelLevel {
    Low,
    Medium,
    High,
}

impl ModelLevel {
    /// `key`: the config's name.
    pub fn key(self) -> &'static str {
        match self {
            ModelLevel::Low => "Low",
            ModelLevel::Medium => "Medium",
            ModelLevel::High => "High",
        }
    }
}

/// A table's settings under libime table's keys; None keeps the table's own (`TableSettings`). The key labels are
/// the table's agent's to read: kept here as their config value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TableSettings {
    pub auto_select: Option<bool>,
    pub hint: Option<bool>,
    /// 0.7.3's 调频, no setting now: read for [old_order](super::learner::old_order) alone.
    pub order_by_use: Option<bool>,
    pub key_labels: Option<String>,
    /// 顶字 (`TableOptions::top_on_next`).
    pub top_on_next: Option<bool>,
    /// 整句连打 (`TableOptions::in_sentences`), 五笔's and 五笔拼音's, each its own: off unless told.
    pub sentence: Option<bool>,
}

/// `EngineSettings`: keys are libime pinyin's, so old settings carried over.
#[derive(Clone, Debug)]
pub struct EngineSettings {
    pub shuangpin: String,
    /// [shuangpin](Self::shuangpin)'s where it is a user's id, by [read_scheme](Self::read_scheme).
    pub own_scheme: Option<&'static ShuangpinScheme>,
    /// 双拼's code shows the keys pressed, not the pinyin they read.
    pub shuangpin_keys_shown: bool,
    /// 双拼: two keys typed as no syllable read a slip tapped mid-key too; only while [abbreviations] is off.
    pub shuangpin_unpaired_slips: bool,
    pub fuzzy: Vec<Fuzzy>,
    /// 模糊音和精确的一起排: what a [fuzzy](Self::fuzzy) pair reads ranks with the exact ([FUZZY_EVEN](crate::lattice::FUZZY_EVEN)).
    pub fuzzy_even: bool,
    /// Neighbour slips and common misspellings read as meant.
    pub typos: bool,
    /// A key pressed twice, one left out, two neighbouring ones swapped read as meant, on every pinyin and zhuyin
    /// keyboard.
    pub corrections: Corrections,
    pub prediction: bool,
    /// 空格上屏联想词.
    pub space_picks_prediction: bool,
    pub emoji: bool,
    /// 符号候选.
    pub symbols: bool,
    pub chaizi: bool,
    pub built_in_phrases: bool,
    pub page_size: i32,
    pub model_level: ModelLevel,
    pub latin_words: bool,
    /// 简拼: `zg` for 中国; off, a key reads as an initial alone only at the end, as a syllable still being typed.
    pub abbreviations: bool,
    /// By config group (`Wubi`).
    pub tables: BTreeMap<String, TableSettings>,
    /// Set by the keyboard, not the addon's config.
    pub nine_keys: NineKeyLetters,
    /// A layout's own letter groups replacing the 14/18 keys, typed by `PINYIN_KEYS_OWN` and `SHUANGPIN_KEYS_OWN`.
    pub own_keys: Option<Vec<String>>,
    pub english_suggest: bool,
    /// 自动加空格: a word picked from the bar, or a corrected one before punctuation, takes a space after it.
    pub english_auto_space: bool,
    /// 句首自动大写, the keyboard's: Shift is its own, the words offered at a sentence's start go by this.
    pub english_sentence_caps: bool,
    /// A computer's English: what was typed goes in as it is, by any key that ends it, with nothing added or offered
    /// after it; the bar's words are picked by digit, Tab or a click.
    pub english_desk: bool,
    /// On a computer, a word not in the dictionary corrected as on a phone (自动纠错); a phone's always is.
    pub english_desk_autocorrect: bool,
    /// 候选词注音.
    pub candidate_reading: ReadingStyle,
    /// 首页单字.
    pub stroke_singles: i32,
    /// The way of 笔画筛选's strokes. Kotlin's has none: it filters by the first character alone.
    pub stroke_mode: StrokeMode,
    /// The tones'.
    pub tone_mode: StrokeMode,
    /// 五笔 and 五笔拼音 type with 98's tables.
    pub wubi98: bool,
    /// 辅助码's table. Kotlin's has none.
    pub aux_code: AuxScheme,
    /// The way of its letters.
    pub aux_mode: StrokeMode,
    /// 候选栏显示「形」, and `` ` `` with it.
    pub aux_button: bool,
    /// 辅助码直接接着打.
    pub aux_direct: bool,
    /// Typed with till the platform read the user's: no word of what 0.7.3's 调频 was. In no equality, changing nothing
    /// typed.
    pub stand_in: bool,
}

impl Default for EngineSettings {
    fn default() -> Self {
        EngineSettings {
            shuangpin: ZIRANMA.to_string(),
            own_scheme: None,
            shuangpin_keys_shown: false,
            shuangpin_unpaired_slips: false,
            fuzzy: Vec::new(),
            fuzzy_even: false,
            typos: true,
            corrections: Corrections::default(),
            prediction: true,
            space_picks_prediction: false,
            emoji: true,
            symbols: false,
            chaizi: true,
            built_in_phrases: true,
            page_size: DEFAULT_PAGE_SIZE,
            model_level: ModelLevel::High,
            latin_words: true,
            abbreviations: true,
            tables: BTreeMap::new(),
            nine_keys: NineKeyLetters::standard().clone(),
            own_keys: None,
            english_suggest: true,
            english_auto_space: true,
            english_sentence_caps: true,
            english_desk: false,
            english_desk_autocorrect: false,
            candidate_reading: ReadingStyle::Off,
            stroke_singles: STROKE_SINGLES,
            stroke_mode: StrokeMode::Head,
            tone_mode: StrokeMode::PerChar,
            wubi98: false,
            aux_code: AuxScheme::Off,
            aux_mode: StrokeMode::Head,
            aux_button: true,
            aux_direct: false,
            stand_in: false,
        }
    }
}

// a data class's equality: the fuzzy pairs as a set
impl PartialEq for EngineSettings {
    fn eq(&self, o: &Self) -> bool {
        let set = |f: &[Fuzzy]| {
            let mut v = f.to_vec();
            v.sort();
            v.dedup();
            v
        };
        // every field named, so a new one does not compile until it is compared or left out here
        let EngineSettings {
            shuangpin,
            own_scheme,
            shuangpin_keys_shown,
            shuangpin_unpaired_slips,
            fuzzy,
            fuzzy_even,
            typos,
            corrections,
            prediction,
            space_picks_prediction,
            emoji,
            symbols,
            chaizi,
            built_in_phrases,
            page_size,
            model_level,
            latin_words,
            abbreviations,
            tables,
            nine_keys,
            own_keys,
            english_suggest,
            english_auto_space,
            english_sentence_caps,
            english_desk,
            english_desk_autocorrect,
            candidate_reading,
            stroke_singles,
            stroke_mode,
            tone_mode,
            wubi98,
            aux_code,
            aux_mode,
            aux_button,
            aux_direct,
            stand_in: _,
        } = self;
        let own = |s: Option<_>| s.map(std::ptr::from_ref);
        *shuangpin == o.shuangpin
            && own(*own_scheme) == own(o.own_scheme)
            && set(fuzzy) == set(&o.fuzzy)
            && *shuangpin_keys_shown == o.shuangpin_keys_shown
            && *shuangpin_unpaired_slips == o.shuangpin_unpaired_slips
            && *fuzzy_even == o.fuzzy_even
            && *typos == o.typos
            && *corrections == o.corrections
            && *prediction == o.prediction
            && *space_picks_prediction == o.space_picks_prediction
            && *emoji == o.emoji
            && *symbols == o.symbols
            && *chaizi == o.chaizi
            && *built_in_phrases == o.built_in_phrases
            && *page_size == o.page_size
            && *model_level == o.model_level
            && *latin_words == o.latin_words
            && *abbreviations == o.abbreviations
            && *tables == o.tables
            && *nine_keys == o.nine_keys
            && *own_keys == o.own_keys
            && *english_suggest == o.english_suggest
            && *english_auto_space == o.english_auto_space
            && *english_sentence_caps == o.english_sentence_caps
            && *english_desk == o.english_desk
            && *english_desk_autocorrect == o.english_desk_autocorrect
            && *candidate_reading == o.candidate_reading
            && *stroke_singles == o.stroke_singles
            && *stroke_mode == o.stroke_mode
            && *tone_mode == o.tone_mode
            && *wubi98 == o.wubi98
            && *aux_code == o.aux_code
            && *aux_mode == o.aux_mode
            && *aux_button == o.aux_button
            && *aux_direct == o.aux_direct
    }
}

impl EngineSettings {
    /// The user's scheme read from their directory where one is chosen; 小鹤 in its place, which is what is then typed
    /// and learned, where it does not read.
    pub fn read_scheme(&mut self, files: Option<&dyn UserFiles>) {
        self.own_scheme = None;
        if SCHEMES.iter().any(|(n, _)| *n == self.shuangpin) || !is_id(&self.shuangpin) {
            return;
        }
        self.own_scheme = files.and_then(|f| OwnSchemes::new(f).load(&self.shuangpin));
        if self.own_scheme.is_none() {
            self.shuangpin = XIAOHE.to_string();
        }
    }

    /// `scheme`: by libime's name or a user's id, 自然码 for any other.
    pub fn scheme(&self) -> &'static ShuangpinScheme {
        if let Some(own) = self.own_scheme {
            return own;
        }
        let name = SCHEMES.iter().find(|(n, _)| *n == self.shuangpin).map_or("ZIRANMA", |(_, s)| *s);
        ShuangpinScheme::named(name).expect("a built-in scheme")
    }

    /// The scheme's own name (`scheme.name`), as [ShuangpinScheme::named] knows it; a user's id.
    pub fn scheme_name(&self) -> &str {
        if self.own_scheme.is_some() {
            return &self.shuangpin;
        }
        SCHEMES.iter().find(|(n, _)| *n == self.shuangpin).map_or("ZIRANMA", |(_, s)| *s)
    }

    /// `ownKeyboard`: None for none, groups that make none, or the built-in 14/18 keys' groups.
    pub fn own_keyboard(&self) -> Option<NineKeyLetters> {
        let groups = self.own_keys.as_ref()?;
        let g: Vec<&str> = groups.iter().map(String::as_str).collect();
        own_of(&g)
    }

    /// `tableOf`: the table [im] types with now; what it learns is filed under this.
    pub fn table_of<'a>(&self, im: &'a str) -> &'a str {
        super::im::table_of(im, self.wubi98)
    }

    /// `tableMethodOf`: listed table [im]'s [table_of] and its method, whichever keyboard's session it names; None for an
    /// input method that is no table.
    pub fn table_method_of(&self, im: &str) -> Option<(&'static str, &'static super::shelf::TableMethod)> {
        let im = super::im::table_board(im).map_or(im, |(table, _)| table);
        if !super::im::is_table(im) {
            return None;
        }
        let m = super::shelf::table_method(self.table_of(im))?;
        Some((m.im, m))
    }

    /// As [Self::eq] but for [candidate_reading](Self::candidate_reading).
    pub fn same_but_reading(&self, o: &Self) -> bool {
        let mut c = o.clone();
        c.candidate_reading = self.candidate_reading;
        *self == c
    }

    /// As [Self::eq] but for [own_keys](Self::own_keys).
    pub fn same_but_own_keys(&self, o: &Self) -> bool {
        let mut c = o.clone();
        c.own_keys = self.own_keys.clone();
        *self == c
    }
}

/// `NineKeyLetters.ownOf`: the custom keyboard [groups] make; None if invalid or the 14/18 keys'.
pub fn own_of(groups: &[&str]) -> Option<NineKeyLetters> {
    if !NineKeyLetters::fits(groups) {
        return None;
    }
    let k = NineKeyLetters::custom(groups);
    (k != *NineKeyLetters::g14() && k != *NineKeyLetters::g18()).then_some(k)
}
