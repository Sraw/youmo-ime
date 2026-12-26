// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `EngineOptions`: `conf/androidengine.conf`, the `AndroidEngineConfig` option table with fcitx's `Configuration`
//! semantics, its pages, partial saves and [EngineOptions::to_settings].

use crate::ini::{self, ConfigTree};
use std::collections::{BTreeMap, HashMap};
use youmo_engine::pinyin::scheme_file::is_id;
use youmo_engine::pinyin::{Corrections, Fuzzy};
use youmo_engine::reading::ReadingStyle;
use youmo_engine::runtime::im;
use youmo_engine::runtime::settings::{self, EngineSettings, ModelLevel, SCHEMES, STROKE_GROUP, TableSettings, XIAOHE};
use youmo_engine::runtime::shelf;
use youmo_engine::stroke::StrokeMode;
use youmo_engine::stroke::aux_code::AuxScheme;
use youmo_engine::table::KeyLabels;

/// `EngineOptions.PATH`.
pub const PATH: &str = "conf/androidengine.conf";
/// `EngineOptions.TRUE`, `FALSE`: a flag's two values in a page's map (`HostApi.imOptions`).
pub const TRUE: &str = "True";
pub const FALSE: &str = "False";
const NO_ORDER: &str = "No";

// EngineSettings' and TableSettings' keys
pub const SHUANGPIN_PROFILE: &str = "ShuangpinProfile";
pub const SHUANGPIN_KEYS_SHOWN: &str = "ShuangpinKeysShown";
pub const SHUANGPIN_UNPAIRED_SLIPS: &str = "ShuangpinUnpairedSlips";
pub const PAGE_SIZE: &str = "PageSize";
pub const PREDICTION: &str = "Prediction";
pub const SPACE_PICKS_PREDICTION: &str = "SpacePicksPrediction";
pub const EMOJI: &str = "Emoji";
/// 符号候选.
pub const SYMBOLS: &str = "Symbols";
pub const CHAIZI: &str = "Chaizi";
pub const BUILT_IN_PHRASES: &str = "BuiltInPhrases";
pub const FUZZY: &str = "Fuzzy";
pub const FUZZY_EVEN: &str = "FuzzyEven";
pub const MODEL_LEVEL: &str = "ModelLevel";
pub const LATIN_WORDS: &str = "LatinWords";
pub const ABBREVIATIONS: &str = "Abbreviations";
pub const CANDIDATE_READING: &str = "CandidateReading";
pub const STROKE_SINGLES: &str = "StrokeSingles";
/// 笔画筛选方式; Kotlin's host has it too, its engine reads none.
pub const STROKE_MODE: &str = "StrokeMode";
/// 辅助码's table; Kotlin's host has it too, its engine reads none.
pub const AUX_CODE: &str = "AuxCode";
pub const AUX_MODE: &str = "AuxCodeMode";
/// 候选栏显示「形」.
pub const AUX_BUTTON: &str = "AuxCodeButton";
/// 双拼直接接着打.
pub const AUX_DIRECT: &str = "AuxCodeDirect";
pub const TONE_MODE: &str = "ToneMode";
pub const WUBI_VERSION: &str = "WubiVersion";
pub const WUBI_86: &str = "86";
pub const WUBI_98: &str = "98";
pub const ENGLISH_SUGGEST: &str = "EnglishSuggest";
pub const ENGLISH_AUTO_SPACE: &str = "EnglishAutoSpace";
/// `EngineSettings.TYPOS`: libime's `NG_GN` fuzzy key, read as typos on.
pub const TYPOS: &str = "NG_GN";
pub const KEY_TWICE: &str = "KEY_TWICE";
pub const KEY_MISSED: &str = "KEY_MISSED";
pub const KEYS_SWAPPED: &str = "KEYS_SWAPPED";
pub const AUTO_SELECT: &str = "AutoSelect";
/// `TableSettings.TOP_ON_NEXT`: 顶字, once part of [AUTO_SELECT].
pub const TOP_ON_NEXT: &str = "TopOnNext";
pub const HINT: &str = "Hint";
pub const ORDER_POLICY: &str = "OrderPolicy";
pub const KEY_LABELS: &str = "KeyLabels";
/// `TableSettings.ORDER_BY_USE`: 调频 on (Fast orders by use too).
pub const ORDER_BY_USE: &str = "Freq";

/// `EngineSettings.PAGE_SIZES`.
const PAGE_SIZES: (i32, i32) = (3, 10);
/// `StrokeFilter.SINGLES_RANGE`.
const SINGLES_RANGE: (i32, i32) = (0, 5);

// EngineFuzzyConfig's order after 纠错's
const FUZZY_KEYS: [&str; 13] =
    ["V_U", "AN_ANG", "EN_ENG", "IAN_IANG", "IN_ING", "U_OU", "UAN_UANG", "C_CH", "F_H", "L_N", "L_R", "S_SH", "Z_ZH"];

/// `ModelChoice`: 性能档位 as the config and the settings page have it; [Auto](Self::Auto), the device's, never
/// reaches the engine ([EngineOptions::to_settings]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelChoice {
    Auto,
    Low,
    Medium,
    High,
}

impl ModelChoice {
    pub const ALL: [ModelChoice; 4] = [ModelChoice::Auto, ModelChoice::Low, ModelChoice::Medium, ModelChoice::High];

    pub fn key(self) -> &'static str {
        match self {
            ModelChoice::Auto => "Auto",
            ModelChoice::Low => "Low",
            ModelChoice::Medium => "Medium",
            ModelChoice::High => "High",
        }
    }

    pub fn level(self) -> Option<ModelLevel> {
        match self {
            ModelChoice::Auto => None,
            ModelChoice::Low => Some(ModelLevel::Low),
            ModelChoice::Medium => Some(ModelLevel::Medium),
            ModelChoice::High => Some(ModelLevel::High),
        }
    }

    /// `of`: anything unknown is [Auto](Self::Auto).
    pub fn of(key: &str) -> ModelChoice {
        ModelChoice::ALL.into_iter().find(|c| c.key() == key).unwrap_or(ModelChoice::Auto)
    }
}

/// `EngineOptions.Kind`.
#[derive(Clone, Debug)]
enum Kind {
    /// `True` or `False` exactly.
    Flag,
    /// `std::from_chars` (a leading `-`, digits, the rest ignored), then the range.
    Number(i32, i32),
    Names(Vec<&'static str>),
    /// 双拼's: the app's own, or a user's id.
    Scheme,
}

impl Kind {
    fn read(&self, value: &str) -> Option<String> {
        match self {
            Kind::Flag => (value == TRUE || value == FALSE).then(|| value.to_string()),
            Kind::Number(lo, hi) => {
                let b = value.as_bytes();
                let mut end = usize::from(b.first() == Some(&b'-'));
                while end < b.len() && b[end].is_ascii_digit() {
                    end += 1;
                }
                let n: i32 = value[..end].parse().ok()?;
                (*lo..=*hi).contains(&n).then(|| n.to_string())
            }
            Kind::Names(names) => names.contains(&value).then(|| value.to_string()),
            Kind::Scheme => (SCHEMES.iter().any(|(n, _)| *n == value) || is_id(value)).then(|| value.to_string()),
        }
    }
}

/// `EngineOptions.Option`.
#[derive(Clone, Debug)]
struct Opt {
    key: &'static str,
    kind: Kind,
    default: String,
}

fn opt(key: &'static str, kind: Kind, default: &str) -> Opt {
    Opt { key, kind, default: default.to_string() }
}

/// `EngineOptions.Group`: a sub-configuration option. Its options' defaults are a fresh sub-config's (what a bad
/// item falls back to); [defaults](Self::defaults) are the option's own (`engineTable(hint)`), used when the file
/// has no `[group]`.
#[derive(Clone, Debug)]
struct Group {
    key: &'static str,
    options: Vec<Opt>,
    defaults: Vec<(&'static str, String)>,
}

impl Group {
    fn default<'a>(&'a self, option: &'a Opt) -> &'a str {
        self.defaults.iter().find(|(k, _)| *k == option.key).map_or(option.default.as_str(), |(_, v)| v.as_str())
    }

    fn path(&self, option: &Opt) -> String {
        format!("{}/{}", self.key, option.key)
    }
}

#[derive(Clone, Debug)]
enum Entry {
    Opt(Opt),
    Group(Group),
}

impl Entry {
    fn key(&self) -> &'static str {
        match self {
            Entry::Opt(o) => o.key,
            Entry::Group(g) => g.key,
        }
    }
}

fn flag(on: bool) -> &'static str {
    if on { TRUE } else { FALSE }
}

fn key_labels_key(k: KeyLabels) -> &'static str {
    match k {
        KeyLabels::None => "None",
        KeyLabels::Names => "Names",
        KeyLabels::Roots => "Roots",
    }
}

/// `EngineOptions`: a bad value falls back to its default, not the nearest; an unknown key is dropped at the next
/// save, as fcitx's `save()` writes only its options.
#[derive(Clone, Debug)]
pub struct EngineOptions {
    /// In order; the two `ExternalOption`s are never saved.
    entries: Vec<Entry>,
    /// Each table's group by its input method, as androidengine.cpp lists them; 笔画's too: indexes into entries.
    tables: Vec<(&'static str, usize)>,
    values: HashMap<String, String>,
    scheme_migrated: Option<&'static str>,
    /// Not the user's, which are not read (yet): [EngineSettings::stand_in].
    pub stand_in: bool,
}

impl Default for EngineOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl EngineOptions {
    pub fn new() -> Self {
        let names = |n: &[&'static str]| Kind::Names(n.to_vec());
        let page_size = PAGE_SIZE_DEFAULT.to_string();
        // 0.7.3's 调频, on no page now: kept for the engine to move its old firsts by, and to tell whom it was off
        let order_policy = opt(ORDER_POLICY, names(&[NO_ORDER, "Freq", "Fast"]), NO_ORDER);
        // libime table's keys; the engine orders by use alike for Freq and Fast
        let table_options = vec![
            opt(AUTO_SELECT, Kind::Flag, TRUE),
            opt(TOP_ON_NEXT, Kind::Flag, TRUE),
            opt(HINT, Kind::Flag, TRUE),
            order_policy.clone(),
        ];
        let mut fuzzy = vec![opt(TYPOS, Kind::Flag, TRUE)];
        fuzzy
            .extend([KEY_TWICE, KEY_MISSED, KEYS_SWAPPED].iter().chain(&FUZZY_KEYS).map(|k| opt(k, Kind::Flag, FALSE)));
        let mut entries = vec![
            Entry::Opt(opt(SHUANGPIN_PROFILE, Kind::Scheme, XIAOHE)),
            Entry::Opt(opt(PAGE_SIZE, Kind::Number(PAGE_SIZES.0, PAGE_SIZES.1), &page_size)),
            Entry::Opt(opt(PREDICTION, Kind::Flag, TRUE)),
            Entry::Opt(opt(SPACE_PICKS_PREDICTION, Kind::Flag, FALSE)),
            Entry::Opt(opt(EMOJI, Kind::Flag, TRUE)),
            Entry::Opt(opt(CHAIZI, Kind::Flag, TRUE)),
            Entry::Opt(opt(BUILT_IN_PHRASES, Kind::Flag, TRUE)),
            Entry::Opt(opt(MODEL_LEVEL, names(&ModelChoice::ALL.map(ModelChoice::key)), ModelChoice::Auto.key())),
            Entry::Opt(opt(LATIN_WORDS, Kind::Flag, TRUE)),
            Entry::Group(Group { key: FUZZY, options: fuzzy, defaults: Vec::new() }),
            Entry::Opt(opt(ENGLISH_SUGGEST, Kind::Flag, TRUE)),
            Entry::Opt(opt(ENGLISH_AUTO_SPACE, Kind::Flag, TRUE)),
            Entry::Opt(opt(
                CANDIDATE_READING,
                names(&[ReadingStyle::Off, ReadingStyle::Pinyin, ReadingStyle::Zhuyin].map(ReadingStyle::key)),
                ReadingStyle::Off.key(),
            )),
            Entry::Opt(opt(
                STROKE_SINGLES,
                Kind::Number(SINGLES_RANGE.0, SINGLES_RANGE.1),
                &settings::STROKE_SINGLES.to_string(),
            )),
            Entry::Opt(opt(SHUANGPIN_KEYS_SHOWN, Kind::Flag, FALSE)),
            Entry::Opt(opt(ABBREVIATIONS, Kind::Flag, TRUE)),
            Entry::Opt(opt(WUBI_VERSION, names(&[WUBI_86, WUBI_98]), WUBI_86)),
            Entry::Opt(opt(SHUANGPIN_UNPAIRED_SLIPS, Kind::Flag, FALSE)),
            Entry::Opt(opt(STROKE_MODE, names(&StrokeMode::ALL.map(StrokeMode::key)), StrokeMode::Head.key())),
            Entry::Opt(opt(SYMBOLS, Kind::Flag, FALSE)),
            Entry::Opt(opt(AUX_CODE, names(&AuxScheme::ALL.map(AuxScheme::key)), AuxScheme::Off.key())),
            Entry::Opt(opt(AUX_MODE, names(&StrokeMode::ALL.map(StrokeMode::key)), StrokeMode::Head.key())),
            Entry::Opt(opt(AUX_BUTTON, Kind::Flag, TRUE)),
            Entry::Opt(opt(AUX_DIRECT, Kind::Flag, FALSE)),
            Entry::Opt(opt(TONE_MODE, names(&StrokeMode::ALL.map(StrokeMode::key)), StrokeMode::PerChar.key())),
            Entry::Opt(opt(FUZZY_EVEN, Kind::Flag, FALSE)),
        ];
        let mut tables = Vec::new();
        for method in shelf::TABLES.iter().filter(|m| im::is_table(m.im)) {
            let o = (method.options)();
            let mut options = table_options.clone();
            // the app's own (仓颉, 五笔): what keys show of roots; the preset's by default even in a fresh group
            if o.roots.is_some() {
                let all = [KeyLabels::None, KeyLabels::Names, KeyLabels::Roots].map(key_labels_key);
                options.push(opt(KEY_LABELS, names(&all), key_labels_key(o.key_labels)));
            }
            tables.push((method.im, entries.len()));
            let defaults = vec![(HINT, flag(o.hint).to_string())];
            entries.push(Entry::Group(Group { key: method.group, options, defaults }));
        }
        // 笔画's, 调频 on at first
        tables.push((im::STROKE, entries.len()));
        entries.push(Entry::Group(Group {
            key: STROKE_GROUP,
            options: vec![order_policy],
            defaults: vec![(ORDER_POLICY, ORDER_BY_USE.to_string())],
        }));
        let mut options =
            EngineOptions { entries, tables, values: HashMap::new(), scheme_migrated: None, stand_in: false };
        options.reset();
        options
    }

    fn reset(&mut self) {
        self.values.clear();
        for entry in &self.entries {
            match entry {
                Entry::Opt(o) => {
                    self.values.insert(o.key.to_string(), o.default.clone());
                }
                Entry::Group(g) => {
                    for o in &g.options {
                        self.values.insert(g.path(o), g.default(o).to_string());
                    }
                }
            }
        }
    }

    fn value(&self, path: &str) -> &str {
        self.values.get(path).map(String::as_str).expect("an option's path")
    }

    /// `get`: at a path (`PageSize`, `Fuzzy/L_N`, `Wubi/Hint`); None where the table has none.
    pub fn get(&self, path: &str) -> Option<&str> {
        self.values.get(path).map(String::as_str)
    }

    /// `pageSizeValue`.
    pub fn page_size_value(&self) -> i32 {
        self.value(PAGE_SIZE).parse().expect("a number read")
    }

    pub fn chaizi(&self) -> bool {
        self.value(CHAIZI) == TRUE
    }

    /// `suggestsEnglish`, `AndroidEngine::suggestsEnglish`.
    pub fn suggests_english(&self) -> bool {
        self.value(ENGLISH_SUGGEST) == TRUE
    }

    /// `schemeMigrated`: Some, the config is to be written.
    pub fn scheme_migrated(&self) -> Option<&'static str> {
        self.scheme_migrated
    }

    /// `load`, as the addon does at start (not partial): what it does not say is the default. [upgrade]: from
    /// before 0.5, not yet settled.
    pub fn load(&mut self, text: &str, upgrade: bool) {
        self.reset();
        let tree = ini::read(text);
        self.load_tree(&tree, false);
        self.scheme_migrated = settings::settle_scheme(tree.find(SHUANGPIN_PROFILE).map(|n| n.value.as_str()), upgrade);
        if let Some(m) = self.scheme_migrated {
            self.values.insert(SHUANGPIN_PROFILE.to_string(), m.to_string());
        }
    }

    // Configuration::load over entries
    fn load_tree(&mut self, tree: &ConfigTree, partial: bool) {
        for entry in &self.entries {
            match entry {
                Entry::Opt(o) => {
                    if let Some(node) = tree.find(o.key) {
                        self.values.insert(o.key.to_string(), o.kind.read(&node.value).unwrap_or(o.default.clone()));
                    }
                }
                Entry::Group(g) => {
                    if let Some(node) = tree.find(g.key) {
                        // not partial, Option::unmarshall starts from a fresh sub-configuration
                        if !partial {
                            for o in &g.options {
                                self.values.insert(g.path(o), o.default.clone());
                            }
                        }
                        Self::load_group(&mut self.values, g, node);
                        if !partial {
                            Self::topped_as_before(&mut self.values, g, node);
                        }
                    }
                }
            }
        }
    }

    // an item missing keeps what is there, a bad one resets to the fresh default
    fn load_group(values: &mut HashMap<String, String>, group: &Group, node: &ConfigTree) {
        for o in &group.options {
            if let Some(item) = node.find(o.key) {
                values.insert(group.path(o), o.kind.read(&item.value).unwrap_or(o.default.clone()));
            }
        }
    }

    // AutoSelect once held 顶字 too: a config from before TopOnNext keeps what it did
    fn topped_as_before(values: &mut HashMap<String, String>, group: &Group, node: &ConfigTree) {
        let Some(top) = group.options.iter().find(|o| o.key == TOP_ON_NEXT) else { return };
        if node.find(AUTO_SELECT).is_none() || node.find(TOP_ON_NEXT).is_some() {
            return;
        }
        let auto = values[&format!("{}/{AUTO_SELECT}", group.key)].clone();
        values.insert(group.path(top), auto);
    }

    fn put_option(&self, tree: &mut ConfigTree, o: &Opt) {
        let node = tree.at(o.key);
        node.value = self.value(o.key).to_string();
        node.implicit = node.value == o.default;
    }

    fn put_group(&self, node: &mut ConfigTree, g: &Group) {
        for o in &g.options {
            let item = node.at(o.key);
            item.value = self.value(&g.path(o)).to_string();
            item.implicit = item.value == o.default && !self.top_kept_apart(g, o);
        }
    }

    // written beside an AutoSelect off, so the next load does not take it for a config from before TopOnNext
    fn top_kept_apart(&self, g: &Group, o: &Opt) -> bool {
        o.key == TOP_ON_NEXT && self.get(&format!("{}/{AUTO_SELECT}", g.key)) != Some(TRUE)
    }

    /// `save`, `Configuration::save`: each item implicit at its default.
    pub fn save(&self) -> ConfigTree {
        let mut tree = ConfigTree::new();
        for entry in &self.entries {
            match entry {
                Entry::Opt(o) => self.put_option(&mut tree, o),
                Entry::Group(g) => {
                    let node = tree.at(g.key);
                    self.put_group(node, g);
                    node.implicit = g.options.iter().all(|o| self.value(&g.path(o)) == g.default(o));
                }
            }
        }
        tree
    }

    /// `text`, as `safeSaveAsIni` writes it but for the description comments.
    pub fn text(&self) -> String {
        ini::write(&self.save())
    }

    /// `toSettings`: every value, defaults too, [ModelChoice::Auto] as [auto]; the nine keys' letters are the
    /// app's to merge in.
    pub fn to_settings(&self, auto: ModelLevel) -> EngineSettings {
        let on = |path: &str| self.value(path) == TRUE;
        let mut tables = BTreeMap::new();
        for &(_, i) in &self.tables {
            let Entry::Group(g) = &self.entries[i] else { unreachable!("a table's entry is a group") };
            let at = |key: &str| self.get(&format!("{}/{key}", g.key));
            tables.insert(
                g.key.to_string(),
                TableSettings {
                    auto_select: at(AUTO_SELECT).map(|v| v == TRUE),
                    top_on_next: at(TOP_ON_NEXT).map(|v| v == TRUE),
                    hint: at(HINT).map(|v| v == TRUE),
                    order_by_use: Some(at(ORDER_POLICY).expect("every table's") != NO_ORDER),
                    key_labels: at(KEY_LABELS).map(str::to_string),
                },
            );
        }
        EngineSettings {
            shuangpin: self.value(SHUANGPIN_PROFILE).to_string(),
            shuangpin_keys_shown: on(SHUANGPIN_KEYS_SHOWN),
            shuangpin_unpaired_slips: on(SHUANGPIN_UNPAIRED_SLIPS),
            fuzzy: Fuzzy::ALL
                .into_iter()
                .filter(|f| self.get(&format!("{FUZZY}/{}", f.name())) == Some(TRUE))
                .collect(),
            fuzzy_even: on(FUZZY_EVEN),
            typos: on(&format!("{FUZZY}/{TYPOS}")),
            corrections: Corrections {
                twice: on(&format!("{FUZZY}/{KEY_TWICE}")),
                missed: on(&format!("{FUZZY}/{KEY_MISSED}")),
                swapped: on(&format!("{FUZZY}/{KEYS_SWAPPED}")),
            },
            prediction: on(PREDICTION),
            space_picks_prediction: on(SPACE_PICKS_PREDICTION),
            emoji: on(EMOJI),
            symbols: on(SYMBOLS),
            chaizi: on(CHAIZI),
            built_in_phrases: on(BUILT_IN_PHRASES),
            page_size: self.page_size_value(),
            model_level: ModelChoice::of(self.value(MODEL_LEVEL)).level().unwrap_or(auto),
            latin_words: on(LATIN_WORDS),
            abbreviations: on(ABBREVIATIONS),
            tables,
            english_suggest: self.suggests_english(),
            english_auto_space: on(ENGLISH_AUTO_SPACE),
            candidate_reading: ReadingStyle::of(Some(self.value(CANDIDATE_READING))),
            stroke_singles: self.value(STROKE_SINGLES).parse().expect("a number read"),
            stroke_mode: StrokeMode::of(self.value(STROKE_MODE), StrokeMode::Head),
            aux_code: AuxScheme::of(self.value(AUX_CODE)),
            aux_mode: StrokeMode::of(self.value(AUX_MODE), StrokeMode::Head),
            aux_button: on(AUX_BUTTON),
            aux_direct: on(AUX_DIRECT),
            tone_mode: StrokeMode::of(self.value(TONE_MODE), StrokeMode::PerChar),
            wubi98: self.value(WUBI_VERSION) == WUBI_98,
            stand_in: self.stand_in,
            ..EngineSettings::default()
        }
    }

    fn table(&self, im: &str) -> Option<&Group> {
        self.tables.iter().find(|(t, _)| *t == im).map(|&(_, i)| match &self.entries[i] {
            Entry::Group(g) => g,
            Entry::Opt(_) => unreachable!("a table's entry is a group"),
        })
    }

    fn entry(&self, key: &str) -> &Entry {
        self.entries.iter().find(|e| e.key() == key).expect("a page's entry")
    }

    /// `page`, `getConfigForInputMethod`: a table's own at the top beside the shared ones; None without a page.
    pub fn page(&self, im: &str) -> Option<ConfigTree> {
        let shown = self.page_of(im)?;
        let mut tree = ConfigTree::new();
        for key in shown {
            match self.entry(key) {
                Entry::Opt(o) => self.put_option(&mut tree, o),
                Entry::Group(g) => {
                    let node = tree.at(g.key);
                    self.put_group(node, g);
                    node.implicit = g.options.iter().all(|o| node.find(o.key).is_some_and(|n| n.implicit));
                }
            }
        }
        // implicit against a fresh table config's defaults
        if let Some(table) = self.table(im) {
            for o in &table.options {
                let node = tree.at(o.key);
                node.value = self.value(&table.path(o)).to_string();
                node.implicit = node.value == o.default;
            }
        }
        Some(tree)
    }

    /// `setPage`, `setConfigForInputMethod`, partial: a table's keys into its group, a bad value resets; false
    /// without a page.
    pub fn set_page(&mut self, im: &str, page: &ConfigTree) -> bool {
        if self.page_of(im).is_none() {
            return false;
        }
        if let Some(table) = self.table(im).cloned() {
            Self::load_group(&mut self.values, &table, page);
        }
        self.load_tree(page, true);
        true
    }

    // EnginePinyinPage and the others
    fn page_of(&self, im: &str) -> Option<Vec<&'static str>> {
        Some(match im {
            im::PINYIN => vec![
                PAGE_SIZE,
                PREDICTION,
                SPACE_PICKS_PREDICTION,
                EMOJI,
                SYMBOLS,
                CHAIZI,
                BUILT_IN_PHRASES,
                MODEL_LEVEL,
                LATIN_WORDS,
                ABBREVIATIONS,
                CANDIDATE_READING,
                STROKE_SINGLES,
                STROKE_MODE,
                AUX_CODE,
                AUX_MODE,
                AUX_BUTTON,
                AUX_DIRECT,
                TONE_MODE,
                FUZZY_EVEN,
                FUZZY,
            ],
            // 简拼 read, not shown: it greys out unpaired slips
            im::SHUANGPIN => vec![
                SHUANGPIN_PROFILE,
                PAGE_SIZE,
                PREDICTION,
                SPACE_PICKS_PREDICTION,
                EMOJI,
                SYMBOLS,
                MODEL_LEVEL,
                SHUANGPIN_KEYS_SHOWN,
                ABBREVIATIONS,
                SHUANGPIN_UNPAIRED_SLIPS,
                FUZZY,
            ],
            im::ENGLISH => vec![ENGLISH_SUGGEST, ENGLISH_AUTO_SPACE],
            // one version for both: 五笔拼音 98 is 五笔 98's table with pinyin
            im::WUBI | im::WUBI_PINYIN => {
                vec![PAGE_SIZE, PREDICTION, SPACE_PICKS_PREDICTION, EMOJI, SYMBOLS, MODEL_LEVEL, WUBI_VERSION]
            }
            _ if self.table(im).is_some() => {
                vec![PAGE_SIZE, PREDICTION, SPACE_PICKS_PREDICTION, EMOJI, SYMBOLS, MODEL_LEVEL]
            }
            _ => return None,
        })
    }
}

/// `EngineSettings.DEFAULT_PAGE_SIZE`.
const PAGE_SIZE_DEFAULT: i32 = settings::DEFAULT_PAGE_SIZE;

#[cfg(test)]
mod tests {
    use super::*;

    fn loaded(text: &str) -> EngineOptions {
        let mut o = EngineOptions::new();
        o.load(text, false);
        o
    }

    fn settings_of(text: &str) -> EngineSettings {
        loaded(text).to_settings(ModelLevel::High)
    }

    #[test]
    fn the_settings_are_what_the_engine_reads() {
        let s = loaded("PageSize=5\nModelLevel=Low\nSpacePicksPrediction=True\n[Fuzzy]\nL_N=True\nNG_GN=False\n[Wubi]\nOrderPolicy=Freq\nHint=False\nOfferWords=False\n").to_settings(ModelLevel::High);
        assert_eq!(
            (s.page_size, s.model_level, s.fuzzy.clone(), s.typos),
            (5, ModelLevel::Low, vec![Fuzzy::LN], false)
        );
        assert!(s.space_picks_prediction && !settings_of("").space_picks_prediction);
        let t = |auto_select: Option<bool>, hint, by_use, labels: Option<&str>| TableSettings {
            auto_select,
            top_on_next: auto_select,
            hint,
            order_by_use: Some(by_use),
            key_labels: labels.map(str::to_string),
        };
        assert_eq!(s.tables["Wubi"], t(Some(true), Some(false), true, Some("None")));
        let groups: Vec<&str> = s.tables.keys().map(String::as_str).collect();
        assert_eq!(groups, ["Cangjie", "Erbi", "Stroke", "Wubi", "WubiPinyin", "Ziranma"]);
        assert_eq!(s.tables[STROKE_GROUP], t(None, None, true, None));
        assert_eq!(s.tables["Cangjie"], t(Some(true), Some(false), false, Some("Names")));
        assert_eq!(s.tables["Erbi"].key_labels, None);
        assert_eq!(settings_of("[Wubi]\nOrderPolicy=Fast\n").tables["Wubi"].order_by_use, Some(true));
        assert_eq!(settings_of("[Wubi]\nOrderPolicy=Sometimes\n").tables["Wubi"].order_by_use, Some(false));
    }

    #[test]
    fn a_config_from_before_top_on_next_keeps_it_as_auto_select_had_it() {
        let pair = |s: &EngineSettings, g: &str| (s.tables[g].auto_select, s.tables[g].top_on_next);
        let old = settings_of("[Wubi]\nAutoSelect=False\n[Erbi]\nAutoSelect=True\n");
        assert_eq!((pair(&old, "Wubi"), pair(&old, "Erbi")), ((Some(false), Some(false)), (Some(true), Some(true))));
        let both = settings_of("[Wubi]\nAutoSelect=False\nTopOnNext=True\n");
        assert_eq!(pair(&both, "Wubi"), (Some(false), Some(true)));
        let mut o = EngineOptions::new();
        assert!(o.set_page(im::WUBI, &ini::read("AutoSelect=False\n")));
        assert_eq!(pair(&o.to_settings(ModelLevel::High), "Wubi"), (Some(false), Some(true)));
        let again = loaded(&o.text());
        assert_eq!((again.get("Wubi/AutoSelect"), again.get("Wubi/TopOnNext")), (Some("False"), Some("True")));
    }

    #[test]
    fn settings_missing_or_unreadable_are_the_defaults() {
        let defaults = settings_of("");
        let expected =
            EngineSettings { tables: defaults.tables.clone(), shuangpin: XIAOHE.into(), ..Default::default() };
        assert_eq!(defaults, expected);
        assert_eq!(settings_of("ShuangpinProfile=Custom\nPageSize=99\nPrediction=1\n=x\n[Fuzzy]\nL_N=yes\n"), defaults);
        assert_eq!(settings_of("ShuangpinProfile=MS\n").scheme_name(), "MICROSOFT");
        for level in [ModelLevel::Low, ModelLevel::Medium, ModelLevel::High] {
            let s = settings_of(&format!("ModelLevel={}\n", level.key()));
            assert_eq!(s, EngineSettings { model_level: level, ..defaults.clone() });
        }
        assert_eq!(loaded("ModelLevel=Max\n").get(MODEL_LEVEL), Some("Auto"));
        assert!(!settings_of("EnglishSuggest=False\n").english_suggest);
        assert!(settings_of("EnglishSuggest=maybe\n").english_suggest);
        assert!(!settings_of("Chaizi=False\n").chaizi && !settings_of("Emoji=False\n").emoji);
        assert!(settings_of("Symbols=True\n").symbols && !settings_of("").symbols);
        assert!(settings_of("FuzzyEven=True\n").fuzzy_even && !settings_of("").fuzzy_even);
    }

    #[test]
    fn each_correction_is_its_own_switch() {
        let read = |text: &str| {
            let s = settings_of(text);
            (s.typos, s.corrections)
        };
        let off = Corrections::default();
        assert_eq!(read(""), (true, off));
        assert_eq!(read("[Fuzzy]\nNG_GN=False\n"), (false, off));
        assert_eq!(read("[Fuzzy]\nKEY_TWICE=True\n"), (true, Corrections { twice: true, ..off }));
        assert_eq!(read("[Fuzzy]\nKEY_MISSED=True\n"), (true, Corrections { missed: true, ..off }));
        assert_eq!(read("[Fuzzy]\nNG_GN=False\nKEYS_SWAPPED=True\n"), (false, Corrections { swapped: true, ..off }));
    }

    #[test]
    fn the_level_is_the_devices_unless_one_was_chosen() {
        for (text, level) in [
            ("", ModelLevel::Medium),
            ("# ModelLevel=High\n", ModelLevel::Medium),
            ("ModelLevel=Low\n", ModelLevel::Low),
            ("ModelLevel=High\n", ModelLevel::High),
            ("ModelLevel=Foo\n", ModelLevel::Medium),
            ("ModelLevel=Auto\n", ModelLevel::Medium),
        ] {
            assert_eq!(loaded(text).to_settings(ModelLevel::Medium).model_level, level, "{text}");
        }
        let auto = loaded("ModelLevel=Auto\n").text();
        assert!(auto.lines().any(|l| l == "# ModelLevel=Auto") && !auto.lines().any(|l| l.starts_with("ModelLevel=")));
        assert_eq!(ModelChoice::of("high"), ModelChoice::Auto);
    }

    // @Uat("PR-148")
    #[test]
    fn the_two_ways_into_the_aux_code_are_switched_apart() {
        let ways = |text: &str| {
            let s = settings_of(text);
            (s.aux_button, s.aux_direct)
        };
        assert_eq!(ways("AuxCode=Ziranma\n"), (true, false), "a file of before 0.8.1");
        assert_eq!(ways("AuxCodeDirect=True\n"), (true, true));
        assert_eq!(ways("AuxCodeButton=False\nAuxCodeDirect=True\n"), (false, true));
        assert_eq!(ways("AuxCodeButton=False\nAuxCodeDirect=Maybe\n"), (false, false));
    }

    #[test]
    fn bad_values_fall_back_to_the_default_not_the_nearest() {
        assert_eq!(loaded("PageSize=11\n").get(PAGE_SIZE), Some("7"));
        assert_eq!(loaded("PageSize=05x\n").get(PAGE_SIZE), Some("5"));
        for v in ["9", "x", "-1", "", "+3"] {
            assert_eq!(settings_of(&format!("StrokeSingles={v}\n")).stroke_singles, 2, "{v}");
        }
        assert_eq!(settings_of("StrokeSingles=0\n").stroke_singles, 0);
        assert_eq!(settings_of("StrokeMode=PerChar\n").stroke_mode, StrokeMode::PerChar);
        assert_eq!(settings_of("StrokeMode=Any\n").stroke_mode, StrokeMode::Any);
        // one a later version writes falls back to that filter's own default
        assert_eq!(settings_of("StrokeMode=Tail\n").stroke_mode, StrokeMode::Head);
        assert_eq!(settings_of("ToneMode=Tail\n").tone_mode, StrokeMode::PerChar);
        assert_eq!(settings_of("AuxCodeMode=Tail\n").aux_mode, StrokeMode::Head);
        assert_eq!(settings_of("ToneMode=Any\n").tone_mode, StrokeMode::Any);
        assert_eq!(loaded("CandidateReading=Ruby\n").get(CANDIDATE_READING), Some("Off"));
        assert_eq!(settings_of("CandidateReading=Zhuyin\n").candidate_reading, ReadingStyle::Zhuyin);
    }

    #[test]
    fn a_tables_group_missing_takes_the_tables_defaults_one_there_a_fresh_groups() {
        assert_eq!(loaded("").get("Cangjie/Hint"), Some("False"));
        assert_eq!(loaded("[Cangjie]\nAutoSelect=False\n").get("Cangjie/Hint"), Some("True"));
        for text in ["", "[Cangjie]\nAutoSelect=False\n", "[Wubi]\nHint=False\n"] {
            let s = settings_of(text);
            assert_eq!(s.tables["Cangjie"].key_labels.as_deref(), Some("Names"), "{text}");
            assert_eq!(s.tables["Wubi"].key_labels.as_deref(), Some("None"), "{text}");
        }
    }

    #[test]
    fn a_page_saves_only_what_it_has_a_tables_own_keys_into_its_group() {
        let mut o = EngineOptions::new();
        assert!(o.set_page(im::WUBI, &ini::read("Hint=False\nPageSize=4\nKeyLabels=Names\n")));
        assert_eq!((o.get("Wubi/Hint"), o.get(PAGE_SIZE), o.get(PREDICTION)), (Some("False"), Some("4"), Some("True")));
        assert_eq!(
            (o.get("Wubi/KeyLabels"), o.get("WubiPinyin/KeyLabels"), o.get("Erbi/KeyLabels")),
            (Some("Names"), Some("None"), None)
        );
        assert!(!o.set_page("not-an-im", &ConfigTree::new()));
        assert!(o.page("not-an-im").is_none());
        assert!(o.set_page(im::WUBI_PINYIN, &ini::read("WubiVersion=98\n")));
        assert_eq!(o.page(im::WUBI).unwrap().find(WUBI_VERSION).unwrap().value, "98");
        assert!(o.page(im::CANGJIE).unwrap().find(WUBI_VERSION).is_none());
        assert!(o.to_settings(ModelLevel::High).wubi98);
        assert!(o.set_page(im::SHUANGPIN, &ConfigTree::of([(SHUANGPIN_KEYS_SHOWN, TRUE)])));
        assert!(o.to_settings(ModelLevel::High).shuangpin_keys_shown);
        assert!(!o.page(im::SHUANGPIN).unwrap().leaves().iter().any(|(k, _)| k == CHAIZI));
    }

    #[test]
    fn unknown_keys_are_gone_at_the_next_save_a_users_scheme_stays() {
        let text = loaded("Unknown=1\nShuangpinChaizi=False\n[Wubi]\nAutoPhraseLength=4\n").text();
        assert!(!text.contains("Unknown") && !text.contains("AutoPhraseLength") && !text.contains("ShuangpinChaizi"));
        for own in ["ABC", "GB Standard", "own-3f9a1c07"] {
            for upgrade in [false, true] {
                let mut o = EngineOptions::new();
                o.load(&format!("ShuangpinProfile={own}\n"), upgrade);
                assert_eq!((o.scheme_migrated(), o.get(SHUANGPIN_PROFILE)), (None, Some(own)));
                assert_eq!(loaded(&o.text()).get(SHUANGPIN_PROFILE), Some(own));
                assert!(o.set_page(im::SHUANGPIN, &ConfigTree::of([(SHUANGPIN_PROFILE, "own-../x")])));
                assert_eq!(o.get(SHUANGPIN_PROFILE), Some(XIAOHE));
            }
        }
        let mut up = EngineOptions::new();
        up.load("", true);
        assert_eq!((up.get(SHUANGPIN_PROFILE), up.scheme_migrated()), (Some("Ziranma"), Some("Ziranma")));
        assert!(loaded("").scheme_migrated().is_none());
    }
}
