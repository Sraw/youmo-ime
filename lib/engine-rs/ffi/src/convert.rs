//! The records crossing the door, one for each core type the app reaches, and their conversions. Floats cross as
//! their bits; texts as [Utf16].

use crate::text::{Utf16, texts, units};
use std::collections::{HashMap, HashSet};
use youmo_engine::handwriting::InkReading;
use youmo_engine::learn::backup::backups::BackupInfo;
use youmo_engine::learn::backup::learn_backup::BackupHead;
use youmo_engine::learn::control::learning_control::Span;
use youmo_engine::learn::control::learning_op::{
    BlockScope, CandidateAct, Listed, ListedItem, Menu, MenuItem, OnCandidate, Overview, Why, WordKind,
};
use youmo_engine::learn::control::{BackupOp, BackupResult, LearningOp, LearningResult};
use youmo_engine::learn::record::Code;
use youmo_engine::pinyin::{Corrections, Fuzzy, Near, NineKeyLetters, Touch, ZhuyinKeys, syllables};
use youmo_engine::reading::{CandidateCard, CardReading, CharCard, CharRow, Part, ReadingStyle, WordCard, WordRow};
use youmo_engine::runtime::im;
use youmo_engine::runtime::settings::{EngineSettings, ModelLevel, TableSettings};
use youmo_engine::runtime::shelf::table_method;
use youmo_engine::runtime::table_doors::TableKeyboard;
use youmo_engine::runtime::word_import::{ImportBatch, ImportWord, Imported};
use youmo_engine::runtime::{UserWord, UserWordKind};
use youmo_engine::session::{Action, Choice, Context, GlidePath, GlideReading, Snapshot};
use youmo_engine::stroke::StrokeMode;
use youmo_engine::stroke::aux_code::AuxScheme;
use youmo_engine::table::KeyLabels;
use youmo_engine::user::RareGrid;
use youmo_engine::voice::edits::{Ask, Reply};
use youmo_engine::voice::homophones::{VoiceHomophones, Word};

/// The time a door brings: the wall clock's ms, `uptimeMillis`, and the zone's offset at now.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct Time {
    pub now: i64,
    pub uptime: i64,
    pub offset: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct Range {
    pub first: i32,
    pub last: i32,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsSnapshot {
    pub commit: Utf16,
    pub preedit: Utf16,
    pub candidates: Vec<Utf16>,
    pub page: i32,
    pub has_previous_page: bool,
    pub has_next_page: bool,
    pub handled: bool,
    pub predicting: bool,
    pub hints: Vec<Utf16>,
    pub total: i32,
    pub first: i32,
    pub actionable: bool,
    pub labels: Utf16,
    pub syllables: Vec<Utf16>,
    pub syllables_id: i32,
    pub syllables_said: Vec<Utf16>,
    pub delete_before: i32,
    pub cursor: i32,
    pub looking_up: bool,
    pub readings: Vec<Vec<Utf16>>,
    pub picked: bool,
    pub space_picks: i32,
    pub space_marks: bool,
    pub space_picks_in: i64,
    pub preedit_marks: Vec<Range>,
}

impl From<Snapshot> for RsSnapshot {
    fn from(s: Snapshot) -> Self {
        RsSnapshot {
            commit: s.commit.into(),
            preedit: s.preedit.into(),
            candidates: texts(s.candidates),
            page: s.page,
            has_previous_page: s.has_previous_page,
            has_next_page: s.has_next_page,
            handled: s.handled,
            predicting: s.predicting,
            hints: texts(s.hints),
            total: s.total,
            first: s.first,
            actionable: s.actionable,
            labels: s.labels.into(),
            syllables: texts(s.syllables),
            syllables_id: s.syllables_id,
            syllables_said: texts(s.syllables_said),
            delete_before: s.delete_before,
            cursor: s.cursor,
            looking_up: s.looking_up,
            readings: s.readings.into_iter().map(texts).collect(),
            picked: s.picked,
            space_picks: s.space_picks,
            space_marks: s.space_marks,
            space_picks_in: s.space_picks_in,
            preedit_marks: s.preedit_marks.into_iter().map(|(first, last)| Range { first, last }).collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsChoice {
    pub text: Utf16,
    pub hint: Utf16,
    pub readings: Vec<Utf16>,
}

impl From<Choice> for RsChoice {
    fn from(c: Choice) -> Self {
        RsChoice { text: c.text.into(), hint: c.hint.into(), readings: texts(c.readings) }
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsNear {
    pub char: u16,
    pub nx: f32,
    pub ny: f32,
    pub nw: f32,
    pub nh: f32,
    pub stacked: bool,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsTouch {
    pub dx: f32,
    pub dy: f32,
    pub width_dp: f32,
    pub height_dp: f32,
    pub stacked: bool,
    pub near: Vec<RsNear>,
}

impl From<RsTouch> for Touch {
    fn from(t: RsTouch) -> Self {
        Touch {
            dx: t.dx,
            dy: t.dy,
            width_dp: t.width_dp,
            height_dp: t.height_dp,
            stacked: t.stacked,
            near: t
                .near
                .into_iter()
                .map(|n| Near { char: n.char, nx: n.nx, ny: n.ny, nw: n.nw, nh: n.nh, stacked: n.stacked })
                .collect(),
        }
    }
}

impl From<Touch> for RsTouch {
    fn from(t: Touch) -> Self {
        RsTouch {
            dx: t.dx,
            dy: t.dy,
            width_dp: t.width_dp,
            height_dp: t.height_dp,
            stacked: t.stacked,
            near: t
                .near
                .into_iter()
                .map(|n| RsNear { char: n.char, nx: n.nx, ny: n.ny, nw: n.nw, nh: n.nh, stacked: n.stacked })
                .collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsInkReading {
    pub texts: Vec<Utf16>,
    pub scores: Vec<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsGlideKey {
    pub char: u16,
    pub x: f32,
    pub y: f32,
}

/// `glide.Glide`: the path's points as x, y pairs, over the layout's keys and their centres.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsGlidePath {
    pub path: Vec<f32>,
    pub keys: Vec<RsGlideKey>,
    pub shift: bool,
    pub caps_lock: bool,
}

impl From<RsGlidePath> for GlidePath {
    fn from(g: RsGlidePath) -> Self {
        GlidePath {
            path: g.path,
            keys: g.keys.into_iter().map(|k| (k.char, (k.x, k.y))).collect(),
            shift: g.shift,
            caps_lock: g.caps_lock,
        }
    }
}

impl From<GlidePath> for RsGlidePath {
    fn from(g: GlidePath) -> Self {
        RsGlidePath {
            path: g.path,
            keys: g.keys.into_iter().map(|(char, (x, y))| RsGlideKey { char, x, y }).collect(),
            shift: g.shift,
            caps_lock: g.caps_lock,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsGlideReading {
    pub keys: Utf16,
    pub word: Utf16,
    pub score: f32,
    pub pinyin: Utf16,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsContext {
    pub before: Utf16,
    pub cleared: bool,
    pub host: bool,
    pub started: bool,
    pub after: Option<Utf16>,
    pub selected: bool,
    pub offers: bool,
    pub said: bool,
}

/// `Action`, each subclass a variant.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsAction {
    Key { char: u16, glided: bool, at: f32, touch: Option<RsTouch>, caps_lock: bool },
    Backspace,
    Select { index: i32 },
    Pick { index: i32 },
    Forget { index: i32 },
    Pin { index: i32 },
    Unpin { index: i32 },
    Demote { index: i32, on: bool },
    Shown { text: Utf16 },
    Block { index: i32 },
    NextPage,
    PreviousPage,
    Syllable { index: i32, of: i32 },
    Letter { letter: u16, again: bool, glided: bool },
    NineKey { digit: u16, upper: bool, touch: Option<RsTouch> },
    CommitRaw,
    Ink { piece: i32, reading: Option<RsInkReading> },
    Glide { glide: Option<RsGlidePath>, readings: Option<Vec<RsGlideReading>> },
    Stroke { stroke: u16 },
    Cursor { at: i32 },
    Tap { at: i32 },
    Step { by: i32 },
    LookUp,
    Reset,
    DropPredictions,
    Context { context: RsContext },
}

impl From<RsAction> for Action {
    fn from(a: RsAction) -> Self {
        match a {
            RsAction::Key { char, glided, at, touch, caps_lock } => {
                Action::Key { char, glided, at, touch: touch.map(Into::into), caps_lock }
            }
            RsAction::Backspace => Action::Backspace,
            RsAction::Select { index } => Action::Select(index),
            RsAction::Pick { index } => Action::Pick(index),
            RsAction::Forget { index } => Action::Forget(index),
            RsAction::Pin { index } => Action::Pin(index),
            RsAction::Unpin { index } => Action::Unpin(index),
            RsAction::Demote { index, on } => Action::Demote { index, on },
            RsAction::Shown { text } => Action::Shown(text.0),
            RsAction::Block { index } => Action::Block(index),
            RsAction::NextPage => Action::NextPage,
            RsAction::PreviousPage => Action::PreviousPage,
            RsAction::Syllable { index, of } => Action::Syllable { index, of },
            RsAction::Letter { letter, again, glided } => Action::Letter { letter, again, glided },
            RsAction::NineKey { digit, upper, touch } => Action::NineKey { digit, upper, touch: touch.map(Into::into) },
            RsAction::CommitRaw => Action::CommitRaw,
            // `new` refuses texts and scores of different counts, which the session would read past; converted
            // within the door, so that answers a Panic, counted, as Kotlin's `require` throws
            RsAction::Ink { piece, reading } => {
                Action::Ink { piece, reading: reading.map(|r| InkReading::new(units(r.texts), r.scores)) }
            }
            RsAction::Glide { glide, readings } => Action::Glide {
                glide: glide.map(Into::into),
                readings: readings.map(|v| {
                    v.into_iter()
                        .map(|r| GlideReading { keys: r.keys.0, word: r.word.0, score: r.score, pinyin: r.pinyin.0 })
                        .collect()
                }),
            },
            RsAction::Stroke { stroke } => Action::Stroke(stroke),
            RsAction::Cursor { at } => Action::Cursor(at),
            RsAction::Tap { at } => Action::Tap(at),
            RsAction::Step { by } => Action::Step(by),
            RsAction::LookUp => Action::LookUp,
            RsAction::Reset => Action::Reset,
            RsAction::DropPredictions => Action::DropPredictions,
            RsAction::Context { context: c } => Action::Context(Context {
                before: c.before.0,
                cleared: c.cleared,
                read_to: 0,
                host: c.host,
                started: c.started,
                after: c.after.map(|a| a.0),
                selected: c.selected,
                offers: c.offers,
                said: c.said,
                wrote: Vec::new(),
            }),
        }
    }
}

impl From<Action> for RsAction {
    fn from(a: Action) -> Self {
        match a {
            Action::Key { char, glided, at, touch, caps_lock } => {
                RsAction::Key { char, glided, at, touch: touch.map(Into::into), caps_lock }
            }
            Action::Backspace => RsAction::Backspace,
            Action::Select(index) => RsAction::Select { index },
            Action::Pick(index) => RsAction::Pick { index },
            Action::Forget(index) => RsAction::Forget { index },
            Action::Pin(index) => RsAction::Pin { index },
            Action::Unpin(index) => RsAction::Unpin { index },
            Action::Demote { index, on } => RsAction::Demote { index, on },
            Action::Shown(text) => RsAction::Shown { text: text.into() },
            Action::Block(index) => RsAction::Block { index },
            Action::NextPage => RsAction::NextPage,
            Action::PreviousPage => RsAction::PreviousPage,
            Action::Syllable { index, of } => RsAction::Syllable { index, of },
            Action::Letter { letter, again, glided } => RsAction::Letter { letter, again, glided },
            Action::NineKey { digit, upper, touch } => RsAction::NineKey { digit, upper, touch: touch.map(Into::into) },
            Action::CommitRaw => RsAction::CommitRaw,
            Action::Ink { piece, reading } => RsAction::Ink {
                piece,
                reading: reading.map(|r| RsInkReading { texts: texts(r.texts), scores: r.scores }),
            },
            Action::Glide { glide, readings } => RsAction::Glide {
                glide: glide.map(Into::into),
                readings: readings.map(|v| {
                    v.into_iter()
                        .map(|r| RsGlideReading {
                            keys: r.keys.into(),
                            word: r.word.into(),
                            score: r.score,
                            pinyin: r.pinyin.into(),
                        })
                        .collect()
                }),
            },
            Action::Stroke(stroke) => RsAction::Stroke { stroke },
            Action::Cursor(at) => RsAction::Cursor { at },
            Action::Tap(at) => RsAction::Tap { at },
            Action::Step(by) => RsAction::Step { by },
            Action::LookUp => RsAction::LookUp,
            Action::Reset => RsAction::Reset,
            Action::DropPredictions => RsAction::DropPredictions,
            Action::Context(c) => RsAction::Context {
                context: RsContext {
                    before: c.before.into(),
                    cleared: c.cleared,
                    host: c.host,
                    started: c.started,
                    after: c.after.map(Into::into),
                    selected: c.selected,
                    offers: c.offers,
                    said: c.said,
                },
            },
        }
    }
}

// ---- settings

/// `NineKeyLetters`: one of the built-in keyboards by name (nine, g14, g18, ninesp, zhuyin, dachen), the nine keys
/// regrouped (`of`), or a layout's own (`custom`).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsNineKeys {
    Named { name: String },
    Nine { groups: Vec<String> },
    Custom { groups: Vec<String> },
}

pub(crate) fn nine_keys(k: &RsNineKeys) -> NineKeyLetters {
    fn strs(g: &[String]) -> Vec<&str> {
        g.iter().map(String::as_str).collect()
    }
    match k {
        RsNineKeys::Named { name } => match name.as_str() {
            "g14" => NineKeyLetters::g14().clone(),
            "g18" => NineKeyLetters::g18().clone(),
            "ninesp" => NineKeyLetters::nine_sp().clone(),
            "zhuyin" => ZhuyinKeys::nine().clone(),
            "dachen" => ZhuyinKeys::dachen().clone(),
            _ => NineKeyLetters::standard().clone(),
        },
        RsNineKeys::Nine { groups } => NineKeyLetters::of(&strs(groups)),
        RsNineKeys::Custom { groups } => NineKeyLetters::custom(&strs(groups)),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsTableSettings {
    pub auto_select: Option<bool>,
    pub hint: Option<bool>,
    pub order_by_use: Option<bool>,
    pub key_labels: Option<String>,
    #[cfg_attr(feature = "binding", uniffi(default = None))]
    pub top_on_next: Option<bool>,
    #[cfg_attr(feature = "binding", uniffi(default = None))]
    pub sentence: Option<bool>,
}

/// `EngineSettings`, enums by their Kotlin entries' names (`Z_ZH`, `HIGH`, `PINYIN`); a table's by its group (`Wubi`),
/// its key labels by `KeyLabels.key` (`Roots`).
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsSettings {
    pub shuangpin: String,
    pub shuangpin_keys_shown: bool,
    pub shuangpin_unpaired_slips: bool,
    pub fuzzy: Vec<String>,
    pub fuzzy_even: bool,
    pub typos: bool,
    pub key_twice: bool,
    pub key_missed: bool,
    pub keys_swapped: bool,
    pub prediction: bool,
    pub space_picks_prediction: bool,
    pub emoji: bool,
    pub chaizi: bool,
    pub built_in_phrases: bool,
    pub page_size: i32,
    pub model_level: String,
    pub latin_words: bool,
    pub abbreviations: bool,
    pub tables: HashMap<String, RsTableSettings>,
    pub nine_keys: RsNineKeys,
    pub own_keys: Option<Vec<String>>,
    pub english_suggest: bool,
    /// 自动加空格.
    #[cfg_attr(feature = "binding", uniffi(default = true))]
    pub english_auto_space: bool,
    /// 句首自动大写.
    #[cfg_attr(feature = "binding", uniffi(default = true))]
    pub english_sentence_caps: bool,
    pub candidate_reading: String,
    pub stroke_singles: i32,
    /// `Head`, `PerChar` or `Any`, as `aux_mode` and `tone_mode`; one unknown is `Head`, `tone_mode`'s `PerChar`.
    pub stroke_mode: String,
    pub wubi98: bool,
    /// 符号候选.
    #[cfg_attr(feature = "binding", uniffi(default = false))]
    pub symbols: bool,
    /// 辅助码: `Off`, `Ziranma` or `Imported`.
    pub aux_code: String,
    pub aux_mode: String,
    pub aux_button: bool,
    pub aux_direct: bool,
    pub tone_mode: String,
}

impl From<&RsSettings> for EngineSettings {
    fn from(s: &RsSettings) -> Self {
        EngineSettings {
            shuangpin: s.shuangpin.clone(),
            // read by the engines from the user directory
            own_scheme: None,
            shuangpin_keys_shown: s.shuangpin_keys_shown,
            shuangpin_unpaired_slips: s.shuangpin_unpaired_slips,
            fuzzy: s.fuzzy.iter().filter_map(|f| Fuzzy::of_name(f)).collect(),
            fuzzy_even: s.fuzzy_even,
            typos: s.typos,
            corrections: Corrections { twice: s.key_twice, missed: s.key_missed, swapped: s.keys_swapped },
            prediction: s.prediction,
            space_picks_prediction: s.space_picks_prediction,
            emoji: s.emoji,
            chaizi: s.chaizi,
            built_in_phrases: s.built_in_phrases,
            page_size: s.page_size,
            model_level: model_level(&s.model_level),
            latin_words: s.latin_words,
            abbreviations: s.abbreviations,
            tables: s
                .tables
                .iter()
                .map(|(k, t)| {
                    (
                        k.clone(),
                        TableSettings {
                            auto_select: t.auto_select,
                            hint: t.hint,
                            order_by_use: t.order_by_use,
                            key_labels: t.key_labels.clone(),
                            top_on_next: t.top_on_next,
                            sentence: t.sentence,
                        },
                    )
                })
                .collect(),
            nine_keys: nine_keys(&s.nine_keys),
            own_keys: s.own_keys.clone(),
            english_suggest: s.english_suggest,
            english_auto_space: s.english_auto_space,
            english_sentence_caps: s.english_sentence_caps,
            // a computer's English is set on the host itself, never by a platform's copy
            english_desk: false,
            english_desk_autocorrect: false,
            candidate_reading: match s.candidate_reading.as_str() {
                "PINYIN" => ReadingStyle::Pinyin,
                "ZHUYIN" => ReadingStyle::Zhuyin,
                _ => ReadingStyle::Off,
            },
            stroke_singles: s.stroke_singles,
            stroke_mode: StrokeMode::of(&s.stroke_mode, StrokeMode::Head),
            wubi98: s.wubi98,
            symbols: s.symbols,
            aux_code: AuxScheme::of(&s.aux_code),
            aux_mode: StrokeMode::of(&s.aux_mode, StrokeMode::Head),
            aux_button: s.aux_button,
            aux_direct: s.aux_direct,
            tone_mode: StrokeMode::of(&s.tone_mode, StrokeMode::PerChar),
            stand_in: false,
        }
    }
}

/// [s] as the platform reads it back; its nine keys the ones the platform told ([nine_keys]'s are not named back).
pub(crate) fn rs_settings(s: &EngineSettings, nine_keys: RsNineKeys) -> RsSettings {
    RsSettings {
        shuangpin: s.shuangpin.clone(),
        shuangpin_keys_shown: s.shuangpin_keys_shown,
        shuangpin_unpaired_slips: s.shuangpin_unpaired_slips,
        fuzzy: s.fuzzy.iter().map(|f| f.name().to_string()).collect(),
        fuzzy_even: s.fuzzy_even,
        typos: s.typos,
        key_twice: s.corrections.twice,
        key_missed: s.corrections.missed,
        keys_swapped: s.corrections.swapped,
        prediction: s.prediction,
        space_picks_prediction: s.space_picks_prediction,
        emoji: s.emoji,
        chaizi: s.chaizi,
        built_in_phrases: s.built_in_phrases,
        page_size: s.page_size,
        model_level: s.model_level.key().to_uppercase(),
        latin_words: s.latin_words,
        abbreviations: s.abbreviations,
        tables: s
            .tables
            .iter()
            .map(|(k, t)| {
                let t = RsTableSettings {
                    auto_select: t.auto_select,
                    hint: t.hint,
                    order_by_use: t.order_by_use,
                    key_labels: t.key_labels.clone(),
                    top_on_next: t.top_on_next,
                    sentence: t.sentence,
                };
                (k.clone(), t)
            })
            .collect(),
        nine_keys,
        own_keys: s.own_keys.clone(),
        english_suggest: s.english_suggest,
        english_auto_space: s.english_auto_space,
        english_sentence_caps: s.english_sentence_caps,
        candidate_reading: match s.candidate_reading {
            ReadingStyle::Pinyin => "PINYIN",
            ReadingStyle::Zhuyin => "ZHUYIN",
            ReadingStyle::Off => "OFF",
        }
        .into(),
        stroke_singles: s.stroke_singles,
        stroke_mode: s.stroke_mode.key().into(),
        wubi98: s.wubi98,
        symbols: s.symbols,
        aux_code: s.aux_code.key().into(),
        aux_mode: s.aux_mode.key().into(),
        aux_button: s.aux_button,
        aux_direct: s.aux_direct,
        tone_mode: s.tone_mode.key().into(),
    }
}

// ---- learning

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsCandidateAct {
    Menu,
    Delete,
    Block,
    Pin,
    Unpin,
    Demote,
    Undemote,
    NoPredict,
    Report,
}

impl From<RsCandidateAct> for CandidateAct {
    fn from(a: RsCandidateAct) -> Self {
        match a {
            RsCandidateAct::Menu => CandidateAct::Menu,
            RsCandidateAct::Delete => CandidateAct::Delete,
            RsCandidateAct::Block => CandidateAct::Block,
            RsCandidateAct::Pin => CandidateAct::Pin,
            RsCandidateAct::Unpin => CandidateAct::Unpin,
            RsCandidateAct::Demote => CandidateAct::Demote,
            RsCandidateAct::Undemote => CandidateAct::Undemote,
            RsCandidateAct::NoPredict => CandidateAct::NoPredict,
            RsCandidateAct::Report => CandidateAct::Report,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsOnCandidate {
    pub act: RsCandidateAct,
    pub index: i32,
    pub text: Utf16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsSpan {
    TenMinutes,
    Hour,
    Today,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsListed {
    Pins,
    NoPredict,
    TableBlocks,
    Demoted,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsCode {
    pub kind: Utf16,
    pub keys: Utf16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsListedItem {
    pub code: Option<RsCode>,
    pub prev: Utf16,
    pub text: Utf16,
    pub reading: Utf16,
    pub blocked: bool,
    pub demoted: bool,
}

impl From<ListedItem> for RsListedItem {
    fn from(i: ListedItem) -> Self {
        RsListedItem {
            code: i.code.map(|c| RsCode { kind: c.kind.into(), keys: c.keys.into() }),
            prev: i.prev.into(),
            text: i.text.into(),
            reading: i.reading.into(),
            blocked: i.blocked,
            demoted: i.demoted,
        }
    }
}

impl From<RsListedItem> for ListedItem {
    fn from(i: RsListedItem) -> Self {
        ListedItem {
            code: i.code.map(|c| Code::new(c.kind.0, c.keys.0)),
            prev: i.prev.0,
            text: i.text.0,
            reading: i.reading.0,
            blocked: i.blocked,
            demoted: i.demoted,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsUserWordKind {
    Added,
    Learned,
    Blocked,
}

impl From<RsUserWordKind> for UserWordKind {
    fn from(k: RsUserWordKind) -> Self {
        match k {
            RsUserWordKind::Added => UserWordKind::Added,
            RsUserWordKind::Learned => UserWordKind::Learned,
            RsUserWordKind::Blocked => UserWordKind::Blocked,
        }
    }
}

impl From<UserWordKind> for RsUserWordKind {
    fn from(k: UserWordKind) -> Self {
        match k {
            UserWordKind::Added => RsUserWordKind::Added,
            UserWordKind::Learned => RsUserWordKind::Learned,
            UserWordKind::Blocked => RsUserWordKind::Blocked,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsUserWord {
    pub text: Utf16,
    pub pinyin: Utf16,
    pub kind: RsUserWordKind,
    pub count: f32,
    pub never_corrected: bool,
    pub last_used: i32,
    pub idle: i32,
    pub order: i64,
    pub voice_always: bool,
    pub table: Utf16,
}

impl From<UserWord> for RsUserWord {
    fn from(w: UserWord) -> Self {
        RsUserWord {
            text: w.text.into(),
            pinyin: w.pinyin.into(),
            kind: w.kind.into(),
            count: w.count,
            never_corrected: w.never_corrected,
            last_used: w.last_used,
            idle: w.idle,
            order: w.order,
            voice_always: w.voice_always,
            table: w.table.into(),
        }
    }
}

impl From<RsUserWord> for UserWord {
    fn from(w: RsUserWord) -> Self {
        UserWord {
            text: w.text.0,
            pinyin: w.pinyin.0,
            kind: w.kind.into(),
            count: w.count,
            never_corrected: w.never_corrected,
            last_used: w.last_used,
            idle: w.idle,
            order: w.order,
            voice_always: w.voice_always,
            table: w.table.0,
        }
    }
}

pub fn user_words(v: Vec<RsUserWord>) -> Vec<UserWord> {
    v.into_iter().map(Into::into).collect()
}

/// `BackupOp`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsBackupOp {
    Kept,
    Delete { name: String },
    Peek { bytes: Vec<u8> },
    Restore { bytes: Vec<u8> },
    RestoreKept { name: String },
    Revert,
    Copy,
    SetAuto { on: bool },
}

impl From<RsBackupOp> for BackupOp {
    fn from(o: RsBackupOp) -> Self {
        match o {
            RsBackupOp::Kept => BackupOp::Kept,
            RsBackupOp::Delete { name } => BackupOp::Delete(name),
            RsBackupOp::Peek { bytes } => BackupOp::Peek(bytes),
            RsBackupOp::Restore { bytes } => BackupOp::Restore(bytes),
            RsBackupOp::RestoreKept { name } => BackupOp::RestoreKept(name),
            RsBackupOp::Revert => BackupOp::Revert,
            RsBackupOp::Copy => BackupOp::Copy,
            RsBackupOp::SetAuto { on } => BackupOp::SetAuto(on),
        }
    }
}

/// `LearningOp`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsLearningOp {
    OnCandidate { on: RsOnCandidate },
    OnPage { on: RsOnCandidate },
    Undo { token: i64 },
    UndoGone { token: i64 },
    UseHabits { on: bool },
    ClearRecent { span: RsSpan },
    ClearLearned { all: bool },
    Overview,
    Saving,
    ListItems { list: RsListed },
    RemoveWords { words: Vec<RsUserWord> },
    ForgetEnglish { texts: Vec<Utf16> },
    EditWord { word: RsUserWord, text: Utf16, pinyin: Utf16 },
    RestoreCorrection { texts: Vec<Utf16> },
    VoiceAlways { text: Utf16, on: bool },
    RemoveItems { items: Vec<RsListedItem> },
    Backup { op: RsBackupOp },
}

fn on_candidate(o: RsOnCandidate) -> OnCandidate {
    OnCandidate::new(o.act.into(), o.index, o.text.0)
}

impl From<RsLearningOp> for LearningOp {
    fn from(o: RsLearningOp) -> Self {
        match o {
            RsLearningOp::OnCandidate { on } => LearningOp::OnCandidate(on_candidate(on)),
            RsLearningOp::OnPage { on } => LearningOp::OnPage(on_candidate(on)),
            RsLearningOp::Undo { token } => LearningOp::Undo(token),
            RsLearningOp::UndoGone { token } => LearningOp::UndoGone(token),
            RsLearningOp::UseHabits { on } => LearningOp::UseHabits(on),
            RsLearningOp::ClearRecent { span } => LearningOp::ClearRecent(match span {
                RsSpan::TenMinutes => Span::TenMinutes,
                RsSpan::Hour => Span::Hour,
                RsSpan::Today => Span::Today,
            }),
            RsLearningOp::ClearLearned { all } => LearningOp::ClearLearned(all),
            RsLearningOp::Overview => LearningOp::Overview,
            RsLearningOp::Saving => LearningOp::Saving,
            RsLearningOp::ListItems { list } => LearningOp::ListItems(match list {
                RsListed::Pins => Listed::Pins,
                RsListed::NoPredict => Listed::NoPredict,
                RsListed::TableBlocks => Listed::TableBlocks,
                RsListed::Demoted => Listed::Demoted,
            }),
            RsLearningOp::RemoveWords { words } => LearningOp::RemoveWords(user_words(words)),
            RsLearningOp::ForgetEnglish { texts } => LearningOp::ForgetEnglish(units(texts)),
            RsLearningOp::EditWord { word, text, pinyin } => {
                LearningOp::EditWord { word: word.into(), text: text.0, pinyin: pinyin.0 }
            }
            RsLearningOp::RestoreCorrection { texts } => LearningOp::RestoreCorrection(units(texts)),
            RsLearningOp::VoiceAlways { text, on } => LearningOp::VoiceAlways { text: text.0, on },
            RsLearningOp::RemoveItems { items } => LearningOp::RemoveItems(items.into_iter().map(Into::into).collect()),
            RsLearningOp::Backup { op } => LearningOp::Backup(op.into()),
        }
    }
}

/// `WordKind`, `MenuItem`, `BlockScope` and `Tier` by their Kotlin enum names.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsWhy {
    pub tier: Option<String>,
    pub uses: i32,
    pub code: Option<RsCode>,
    pub whole: Utf16,
    pub remembered: bool,
    pub long: bool,
    pub demoted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsMenu {
    pub text: Utf16,
    pub kind: String,
    pub items: Vec<String>,
    pub why: Option<RsWhy>,
    pub scope: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsOverview {
    pub mine: i32,
    pub added: i32,
    pub pinned: i32,
    pub blocked: i32,
    pub no_predict: i32,
    pub habits: bool,
    pub saving: bool,
    pub demoted: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsBackupHead {
    pub time: i64,
    pub day: i32,
    pub install_id: i64,
    pub kind: i32,
    pub version: Utf16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsBackupInfo {
    pub name: String,
    pub head: RsBackupHead,
    pub own: bool,
    pub size: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsBackupResult {
    pub ok: bool,
    pub backups: Vec<RsBackupInfo>,
    pub can_revert: bool,
    pub head: Option<RsBackupHead>,
    pub own: bool,
    pub bytes: Option<Vec<u8>>,
    pub error: Option<String>,
    pub pending: bool,
    pub revert_time: Option<i64>,
}

fn head(h: BackupHead) -> RsBackupHead {
    RsBackupHead { time: h.time, day: h.day, install_id: h.install_id, kind: h.kind, version: h.version.into() }
}

fn info(i: BackupInfo) -> RsBackupInfo {
    RsBackupInfo { name: i.name, head: head(i.head), own: i.own, size: i.size }
}

impl From<BackupResult> for RsBackupResult {
    fn from(r: BackupResult) -> Self {
        RsBackupResult {
            ok: r.ok,
            backups: r.backups.into_iter().map(info).collect(),
            can_revert: r.can_revert,
            head: r.head.map(head),
            own: r.own,
            bytes: r.bytes,
            error: r.error,
            pending: r.pending,
            revert_time: r.revert_time,
        }
    }
}

/// `LearningResult`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsLearningResult {
    Unavailable,
    Done { undo: i64 },
    Menu { menu: RsMenu },
    Text { text: Utf16 },
    Failed,
    Cleared { count: i32 },
    Overview { overview: RsOverview },
    Saving { saving: bool, rewrites: bool, whole: bool, refused: i32 },
    Listed { items: Vec<RsListedItem> },
    Backup { result: RsBackupResult },
}

fn word_kind(k: WordKind) -> &'static str {
    match k {
        WordKind::Dictionary => "DICTIONARY",
        WordKind::Mine => "MINE",
        WordKind::Added => "ADDED",
        WordKind::Imported => "IMPORTED",
    }
}

fn menu_item(m: MenuItem) -> &'static str {
    match m {
        MenuItem::Delete => "DELETE",
        MenuItem::Block => "BLOCK",
        MenuItem::Pin => "PIN",
        MenuItem::Unpin => "UNPIN",
        MenuItem::Demote => "DEMOTE",
        MenuItem::Undemote => "UNDEMOTE",
        MenuItem::DeletePhrase => "DELETE_PHRASE",
        MenuItem::DeleteCommonWord => "DELETE_COMMON_WORD",
        MenuItem::NoPredict => "NO_PREDICT",
        MenuItem::Why => "WHY",
    }
}

fn why(w: Why) -> RsWhy {
    RsWhy {
        tier: w.tier.map(|t| t.name().to_string()),
        uses: w.uses,
        code: w.code.map(|c| RsCode { kind: c.kind.into(), keys: c.keys.into() }),
        whole: w.whole.into(),
        remembered: w.remembered,
        long: w.long,
        demoted: w.demoted,
    }
}

fn menu(m: Menu) -> RsMenu {
    RsMenu {
        text: m.text.into(),
        kind: word_kind(m.kind).to_string(),
        items: m.items.into_iter().map(|i| menu_item(i).to_string()).collect(),
        why: m.why.map(why),
        scope: match m.scope {
            BlockScope::Everywhere => "EVERYWHERE",
            BlockScope::UnderCode => "UNDER_CODE",
        }
        .to_string(),
    }
}

fn overview(o: Overview) -> RsOverview {
    RsOverview {
        mine: o.mine,
        added: o.added,
        pinned: o.pinned,
        blocked: o.blocked,
        no_predict: o.no_predict,
        habits: o.habits,
        saving: o.saving,
        demoted: o.demoted,
    }
}

impl From<LearningResult> for RsLearningResult {
    fn from(r: LearningResult) -> Self {
        match r {
            LearningResult::Unavailable => RsLearningResult::Unavailable,
            LearningResult::Done(undo) => RsLearningResult::Done { undo },
            LearningResult::Menu(m) => RsLearningResult::Menu { menu: menu(m) },
            LearningResult::Text(t) => RsLearningResult::Text { text: t.into() },
            LearningResult::Failed => RsLearningResult::Failed,
            LearningResult::Cleared(count) => RsLearningResult::Cleared { count },
            LearningResult::Overview(o) => RsLearningResult::Overview { overview: overview(o) },
            LearningResult::Saving { saving, rewrites, whole, refused } => {
                RsLearningResult::Saving { saving, rewrites, whole, refused }
            }
            LearningResult::Listed(items) => {
                RsLearningResult::Listed { items: items.into_iter().map(Into::into).collect() }
            }
            LearningResult::Backup(b) => RsLearningResult::Backup { result: b.into() },
        }
    }
}

// ---- cards

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsCardReading {
    pub syllable: i32,
    pub tone: Option<i32>,
}

impl From<RsCardReading> for CardReading {
    fn from(r: RsCardReading) -> Self {
        CardReading { syllable: r.syllable, tone: r.tone }
    }
}

impl From<CardReading> for RsCardReading {
    fn from(r: CardReading) -> Self {
        RsCardReading { syllable: r.syllable, tone: r.tone }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsCharRow {
    pub pinyin: String,
    pub zhuyin: String,
    pub examples: Vec<String>,
    pub in_word: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsPart {
    pub text: String,
    pub pinyin: Option<String>,
}

/// `CharCard`; the stroke order as `StrokeShape` names (`HZG`).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsCharCard {
    pub text: String,
    pub readings: Vec<RsCharRow>,
    pub radical: Option<String>,
    pub strokes: Option<i32>,
    pub parts: Option<Vec<RsPart>>,
    pub stroke_order: Option<Vec<String>>,
}

impl From<CharCard> for RsCharCard {
    fn from(c: CharCard) -> Self {
        RsCharCard {
            text: c.text,
            readings: c
                .readings
                .into_iter()
                .map(|r: CharRow| RsCharRow {
                    pinyin: r.pinyin,
                    zhuyin: r.zhuyin,
                    examples: r.examples,
                    in_word: r.in_word,
                })
                .collect(),
            radical: c.radical,
            strokes: c.strokes,
            parts: c.parts.map(|v| v.into_iter().map(|p: Part| RsPart { text: p.text, pinyin: p.pinyin }).collect()),
            stroke_order: c.stroke_order.map(|v| v.into_iter().map(|s| s.code().to_string()).collect()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsWordRow {
    pub text: String,
    pub pinyin: String,
    pub zhuyin: String,
    pub radical: Option<String>,
    pub strokes: Option<i32>,
    pub reading: Option<RsCardReading>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsWordCard {
    pub text: String,
    pub pinyin: Vec<String>,
    pub zhuyin: Vec<String>,
    pub rows: Vec<RsWordRow>,
}

fn word_card(w: WordCard) -> RsWordCard {
    RsWordCard {
        text: w.text,
        pinyin: w.pinyin,
        zhuyin: w.zhuyin,
        rows: w
            .rows
            .into_iter()
            .map(|r: WordRow| RsWordRow {
                text: r.text,
                pinyin: r.pinyin,
                zhuyin: r.zhuyin,
                radical: r.radical,
                strokes: r.strokes,
                reading: r.reading.map(Into::into),
            })
            .collect(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsCandidateCard {
    Looked { card: RsCharCard },
    Char { line: String, card: RsCharCard },
    Word { line: String, card: RsWordCard },
    Line { text: String, line: String },
}

impl From<CandidateCard> for RsCandidateCard {
    fn from(c: CandidateCard) -> Self {
        match c {
            CandidateCard::Looked(card) => RsCandidateCard::Looked { card: card.into() },
            CandidateCard::Char { line, card } => RsCandidateCard::Char { line, card: card.into() },
            CandidateCard::Word { line, card } => RsCandidateCard::Word { line, card: word_card(card) },
            CandidateCard::Line { text, line } => RsCandidateCard::Line { text, line },
        }
    }
}

// ---- tables

/// `TableKeyboard`: the key labels by name (NONE, NAMES, ROOTS); its roots are the app's own table of [im].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsTableKeyboard {
    pub im: String,
    pub keys: Vec<u16>,
    pub looking_up: bool,
    pub labels: String,
    pub has_roots: bool,
    pub look_up_key: bool,
}

/// A letter key's root by name, and all it has.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsKeyRoots {
    pub key: u16,
    pub name: Option<String>,
    pub all: Vec<String>,
}

/// The roots of the table [name] types with, 98's where [wubi98]; none for a table without any.
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn table_roots(name: String, wubi98: bool) -> Vec<RsKeyRoots> {
    let table = im::table_of(&name, wubi98);
    let Some(roots) = table_method(table).and_then(|m| (m.options)().roots) else { return Vec::new() };
    let mut keys: Vec<RsKeyRoots> = Vec::new();
    for (key, all) in &roots.all {
        let name = roots.names.get(key).map(|n| String::from_utf16_lossy(n));
        keys.push(RsKeyRoots { key: *key, name, all: all.iter().map(|r| String::from_utf16_lossy(r)).collect() });
    }
    keys
}

impl From<TableKeyboard> for RsTableKeyboard {
    fn from(k: TableKeyboard) -> Self {
        RsTableKeyboard {
            im: k.im,
            keys: k.keys.into_iter().collect(),
            looking_up: k.looking_up,
            labels: match k.labels {
                KeyLabels::None => "NONE",
                KeyLabels::Names => "NAMES",
                KeyLabels::Roots => "ROOTS",
            }
            .to_string(),
            has_roots: k.roots.is_some(),
            look_up_key: k.look_up_key,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsSameCode {
    pub im: String,
    pub code: Utf16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsSameCodes {
    pub text: Utf16,
    pub codes: Vec<RsSameCode>,
}

// ---- the user's words, imports

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsImported {
    pub added: u64,
    pub blocked: u64,
    pub unread: u64,
    pub learned: u64,
    pub imported: u64,
}

impl From<Imported> for RsImported {
    fn from(i: Imported) -> Self {
        RsImported {
            added: i.added as u64,
            blocked: i.blocked as u64,
            unread: i.unread as u64,
            learned: i.learned as u64,
            imported: i.imported as u64,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsImportWord {
    pub text: Utf16,
    pub pinyin: Utf16,
    pub batch: i32,
}

impl From<ImportWord> for RsImportWord {
    fn from(w: ImportWord) -> Self {
        RsImportWord { text: w.text.into(), pinyin: w.pinyin.into(), batch: w.batch }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsImportBatch {
    pub id: i32,
    pub file: Utf16,
    pub local_day: i32,
    pub count: i32,
    pub left: i32,
}

impl From<ImportBatch> for RsImportBatch {
    fn from(b: ImportBatch) -> Self {
        RsImportBatch { id: b.id, file: b.file.into(), local_day: b.local_day, count: b.count, left: b.left }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsWordCount {
    pub kind: RsUserWordKind,
    pub count: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsCharSyllables {
    pub char: u32,
    pub syllables: Vec<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsTextOf {
    pub text: Utf16,
    pub value: Option<Utf16>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsBoundaries {
    pub text: Utf16,
    pub ends: Vec<u32>,
}

/// A reading of the grid's characters: `hang`, 2, `háng`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsGridReading {
    pub spelling: String,
    pub tone: i32,
    pub pinyin: String,
}

/// Kotlin's `RareGrid`, by its arrays: a cell's readings are places in [readings](Self::readings), each once there.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsRareGrid {
    pub chars: Vec<i32>,
    pub levels: Vec<u8>,
    pub reading_start: Vec<u32>,
    pub reading: Vec<u32>,
    pub readings: Vec<RsGridReading>,
    pub unread: Vec<i32>,
}

impl From<RareGrid> for RsRareGrid {
    fn from(g: RareGrid) -> Self {
        let mut out = RsRareGrid {
            chars: g.chars.clone(),
            levels: Vec::new(),
            reading_start: vec![0],
            reading: Vec::new(),
            readings: Vec::new(),
            unread: g.unread.to_vec(),
        };
        let mut places = HashMap::new();
        for i in 0..g.size() {
            out.levels.push(g.level(i).ordinal() as u8);
            for r in g.readings(i) {
                let place = *places.entry((r.syllable, r.tone)).or_insert_with(|| {
                    let spelling = syllables().spelling(r.syllable).to_string();
                    out.readings.push(RsGridReading { spelling, tone: r.tone, pinyin: r.pinyin() });
                    out.readings.len() as u32 - 1
                });
                out.reading.push(place);
            }
            out.reading_start.push(out.reading.len() as u32);
        }
        out
    }
}

// ---- voice

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsVoiceWord {
    pub text: Utf16,
    pub readings: Vec<Vec<i32>>,
    pub bonus: f32,
}

/// `VoiceHomophones` as a value: [words] in order, the first [added] the user's added ones, [own] every word of the
/// user's. The characters' readings cross apart, once an engine (`voice_chars`).
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsHomophones {
    pub words: Vec<RsVoiceWord>,
    pub own: Vec<Utf16>,
    pub added: u32,
}

impl From<&VoiceHomophones> for RsHomophones {
    fn from(h: &VoiceHomophones) -> Self {
        let mut own: Vec<Utf16> = h.own().iter().map(|t| Utf16(t.clone())).collect();
        own.sort_by(|a, b| a.0.cmp(&b.0));
        RsHomophones {
            words: h
                .words()
                .iter()
                .map(|w| RsVoiceWord { text: w.text.clone().into(), readings: w.readings.clone(), bonus: w.bonus })
                .collect(),
            own,
            added: h.added() as u32,
        }
    }
}

pub fn homophones(
    h: RsHomophones,
    chars: Option<std::sync::Arc<youmo_engine::voice::homophones::CharTable>>,
) -> VoiceHomophones {
    let own: HashSet<Vec<u16>> = h.own.into_iter().map(|t| t.0).collect();
    let words = h.words.into_iter().map(|w| Word { text: w.text.0, readings: w.readings, bonus: w.bonus }).collect();
    VoiceHomophones::new(words, own, chars, h.added as usize)
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsAsk {
    pub word: Utf16,
    pub pinyin: Utf16,
    pub heard: Utf16,
    pub replaces: Option<Utf16>,
    pub hint: bool,
    pub cells: Vec<i32>,
    pub always: bool,
    pub added: bool,
}

impl From<Ask> for RsAsk {
    fn from(a: Ask) -> Self {
        let mut cells: Vec<i32> = a.cells.into_iter().collect();
        cells.sort();
        RsAsk {
            word: a.word.into(),
            pinyin: a.pinyin.into(),
            heard: a.heard.into(),
            replaces: a.replaces.map(Into::into),
            hint: a.hint,
            cells,
            always: a.always,
            added: a.added,
        }
    }
}

impl From<RsAsk> for Ask {
    fn from(a: RsAsk) -> Self {
        Ask {
            word: a.word.0,
            pinyin: a.pinyin.0,
            heard: a.heard.0,
            replaces: a.replaces.map(|r| r.0),
            hint: a.hint,
            cells: a.cells.into_iter().collect(),
            always: a.always,
            added: a.added,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsReply {
    pub open: bool,
    pub ask: Option<RsAsk>,
}

impl From<Reply> for RsReply {
    fn from(r: Reply) -> Self {
        RsReply { open: r.open, ask: r.ask.map(Into::into) }
    }
}

/// `ModelLevel` by its Kotlin name.
pub(crate) fn model_level(name: &str) -> ModelLevel {
    match name {
        "LOW" => ModelLevel::Low,
        "MEDIUM" => ModelLevel::Medium,
        _ => ModelLevel::High,
    }
}
