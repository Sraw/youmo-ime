// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::grouped::Grouping;
use super::roots::{KeyLabels, TableRoots};
use crate::text::Text;
use std::sync::Arc;

/// Codes this long or shorter (一、二码, by keys typed) keep the table's order but for habits: no word model places them.
pub const SHORT: usize = 2;

/// A table input method's behaviour beyond its data, fcitx's table `.conf` options as
/// libime reads them. A length limit of -1 holds at any length, 0 turns its rule off. Keys are UTF-16 units.
#[derive(Clone, Debug, PartialEq)]
pub struct TableOptions {
    pub auto_select: bool,
    /// 顶字: a key that cannot go on commits the first candidate (a full code, one leading nowhere where
    /// [no_match_auto_select_length](Self::no_match_auto_select_length) says, a lone full code that waits).
    pub top_on_next: bool,
    pub auto_select_length: i32,
    pub no_match_auto_select_length: i32,
    /// 0.7.3's: codes this long or shorter were never sorted, so the firsts it kept there are dropped as its record is
    /// converted. Ranking goes by [SHORT].
    pub no_sort_input_length: i32,
    pub sort_by_code_length: bool,
    pub matching_key: Option<u16>,
    pub pinyin_key: Option<u16>,
    pub hint: bool,
    pub end_keys: Vec<u16>,
    pub selection_keys: Vec<u16>,
    pub page_size: usize,
    pub roots: Option<&'static TableRoots>,
    pub key_labels: KeyLabels,
    /// Whether 拼 (`Action::LookUp`) turns pinyin lookup on: the keyboard has the key.
    pub look_up_key: bool,
    /// 空格上屏联想词.
    pub space_picks_prediction: bool,
    /// The keys of several letters it is typed on; None: a key a letter. No code commits itself on them.
    pub grouping: Option<Arc<Grouping>>,
    /// 整句连打: codes typed on end are read as a sentence; no code commits itself or is topped then, see
    /// [in_sentences](Self::in_sentences).
    pub sentence: bool,
}

impl Default for TableOptions {
    fn default() -> Self {
        TableOptions {
            auto_select: true,
            top_on_next: true,
            auto_select_length: -1,
            no_match_auto_select_length: -1,
            no_sort_input_length: 0,
            sort_by_code_length: true,
            matching_key: None,
            pinyin_key: None,
            hint: true,
            end_keys: Vec::new(),
            selection_keys: Vec::new(),
            page_size: 5,
            roots: None,
            key_labels: KeyLabels::None,
            look_up_key: true,
            space_picks_prediction: false,
            grouping: None,
            sentence: false,
        }
    }
}

const fn key(c: u8) -> Option<u16> {
    Some(c as u16)
}

impl TableOptions {
    /// `TableOptions.WUBI`.
    pub fn wubi() -> Self {
        TableOptions {
            no_sort_input_length: 2,
            matching_key: key(b'z'),
            pinyin_key: key(b'z'),
            roots: Some(TableRoots::wubi86()),
            // z looks one word up; the key's place is ⇧
            look_up_key: false,
            ..Self::default()
        }
    }

    /// `TableOptions.WUBI_PINYIN`: 五笔 with its pinyin entries matched as codes.
    pub fn wubi_pinyin() -> Self {
        TableOptions { pinyin_key: None, ..Self::wubi() }
    }

    /// `TableOptions.WUBI98`: 86's options, 98's roots.
    pub fn wubi98() -> Self {
        TableOptions { roots: Some(TableRoots::wubi98()), ..Self::wubi() }
    }

    /// `TableOptions.WUBI_PINYIN98`.
    pub fn wubi_pinyin98() -> Self {
        TableOptions { roots: Some(TableRoots::wubi98()), ..Self::wubi_pinyin() }
    }

    /// `TableOptions.CANGJIE`.
    pub fn cangjie() -> Self {
        TableOptions {
            no_match_auto_select_length: 0,
            matching_key: key(b'*'),
            hint: false,
            roots: Some(TableRoots::cangjie()),
            key_labels: KeyLabels::Names,
            ..Self::default()
        }
    }

    /// `TableOptions.ZIRANMA`.
    pub fn ziranma() -> Self {
        Self::default()
    }

    /// `TableOptions.ERBI`.
    pub fn erbi() -> Self {
        TableOptions {
            no_match_auto_select_length: 0,
            hint: false,
            matching_key: key(b'*'),
            pinyin_key: key(b'['),
            ..Self::default()
        }
    }

    /// A preset by its Kotlin name (`WUBI`, `WUBI_PINYIN`, `CANGJIE`, `ZIRANMA`, `ERBI`, `DEFAULT`).
    pub fn preset(name: &str) -> Option<Self> {
        Some(match name {
            "WUBI" => Self::wubi(),
            "WUBI_PINYIN" => Self::wubi_pinyin(),
            "CANGJIE" => Self::cangjie(),
            "ZIRANMA" => Self::ziranma(),
            "ERBI" => Self::erbi(),
            "DEFAULT" => Self::default(),
            _ => return None,
        })
    }

    /// Typed in whole sentences: a full code waits, and the key after it is the next one's.
    pub fn in_sentences(self) -> Self {
        TableOptions { sentence: true, auto_select: false, top_on_next: false, ..self }
    }

    /// `shown`: [code] as the preedit shows it: in roots where the keys are labelled and the roots go there.
    pub fn shown(&self, code: &[u16]) -> Text {
        match self.roots {
            Some(r) if self.key_labels != KeyLabels::None => r.spell(code),
            _ => code.to_vec(),
        }
    }

    /// `reaches`: whether [length] typed keys reach [limit].
    pub fn reaches(limit: i32, length: usize) -> bool {
        limit != 0 && (limit < 0 || length as i64 >= limit as i64)
    }
}
