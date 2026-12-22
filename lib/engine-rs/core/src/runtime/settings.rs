// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's input-method settings (`EngineSettings.kt`) and 双拼's stored scheme read anew (`SchemeMigration`).

use crate::pinyin::{Fuzzy, NineKeyLetters, ShuangpinScheme};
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
}

/// `EngineSettings`: keys are libime pinyin's, so old settings carried over.
#[derive(Clone, Debug)]
pub struct EngineSettings {
    pub shuangpin: String,
    /// 双拼's code shows the keys pressed, not the pinyin they read.
    pub shuangpin_keys_shown: bool,
    /// 双拼: two keys typed as no syllable read a slip tapped mid-key too; only while [abbreviations] is off.
    pub shuangpin_unpaired_slips: bool,
    pub fuzzy: Vec<Fuzzy>,
    /// Neighbour slips and common misspellings read as meant.
    pub typos: bool,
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
    /// A layout's own letter groups replacing the 14/18 keys, typed by `PINYIN_KEYS_OWN`.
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
    /// Typed with till the platform read the user's: no word of what 0.7.3's 调频 was. In no equality, changing nothing
    /// typed.
    pub stand_in: bool,
}

impl Default for EngineSettings {
    fn default() -> Self {
        EngineSettings {
            shuangpin: ZIRANMA.to_string(),
            shuangpin_keys_shown: false,
            shuangpin_unpaired_slips: false,
            fuzzy: Vec::new(),
            typos: true,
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
        self.shuangpin == o.shuangpin
            && self.shuangpin_keys_shown == o.shuangpin_keys_shown
            && self.shuangpin_unpaired_slips == o.shuangpin_unpaired_slips
            && set(&self.fuzzy) == set(&o.fuzzy)
            && self.typos == o.typos
            && self.prediction == o.prediction
            && self.space_picks_prediction == o.space_picks_prediction
            && self.emoji == o.emoji
            && self.symbols == o.symbols
            && self.chaizi == o.chaizi
            && self.built_in_phrases == o.built_in_phrases
            && self.page_size == o.page_size
            && self.model_level == o.model_level
            && self.latin_words == o.latin_words
            && self.abbreviations == o.abbreviations
            && self.tables == o.tables
            && self.nine_keys == o.nine_keys
            && self.own_keys == o.own_keys
            && self.english_suggest == o.english_suggest
            && self.english_auto_space == o.english_auto_space
            && self.english_sentence_caps == o.english_sentence_caps
            && self.english_desk == o.english_desk
            && self.english_desk_autocorrect == o.english_desk_autocorrect
            && self.candidate_reading == o.candidate_reading
            && self.stroke_singles == o.stroke_singles
            && self.stroke_mode == o.stroke_mode
            && self.tone_mode == o.tone_mode
            && self.wubi98 == o.wubi98
            && self.aux_code == o.aux_code
            && self.aux_mode == o.aux_mode
    }
}

impl EngineSettings {
    /// `scheme`: by libime's name, 自然码 for any other.
    pub fn scheme(&self) -> &'static ShuangpinScheme {
        let name = SCHEMES.iter().find(|(n, _)| *n == self.shuangpin).map_or("ZIRANMA", |(_, s)| *s);
        ShuangpinScheme::named(name).expect("a built-in scheme")
    }

    /// The scheme's own name (`scheme.name`), as the segmenters' tags and the record's kinds know it.
    pub fn scheme_name(&self) -> &'static str {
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

    /// `tableMethodOf`: listed table [im]'s [table_of] and its method; None for an input method that is no table.
    pub fn table_method_of(&self, im: &str) -> Option<(&'static str, &'static super::shelf::TableMethod)> {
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

/// `SchemeMigration.RETIRED`: offered by 0.4, dropped in 0.5, by libime's names.
pub const RETIRED: [&str; 5] = ["Ziguang", "ABC", "Zhongwenzhixing", "PinyinJiajia", "GB Standard"];

/// `SchemeMigration.Outcome`: [retired], the dropped scheme it replaces, for the user to be told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub name: String,
    pub retired: Option<String>,
}

/// `SchemeMigration.settle`: [stored] None for none in the config; None for nothing to change.
pub fn settle_scheme(stored: Option<&str>, upgrade: bool) -> Option<Outcome> {
    match stored {
        Some(s) if RETIRED.contains(&s) => Some(Outcome { name: XIAOHE.to_string(), retired: Some(s.to_string()) }),
        _ if upgrade && !SCHEMES.iter().any(|(n, _)| Some(*n) == stored) => {
            Some(Outcome { name: ZIRANMA.to_string(), retired: None })
        }
        _ => None,
    }
}
