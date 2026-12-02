// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

/// A table input method's behaviour beyond its data (`table/TableOptions.kt`), fcitx's table `.conf` options as
/// libime reads them: the settings ranking and slips read. A length limit of -1 holds at any length, 0 turns its
/// rule off. Keys are UTF-16 units. What only the session or the keyboard reads (page size, roots, key labels,
/// the 拼 key, word offers, 空格上屏联想词) is not here.
#[derive(Clone, Debug, PartialEq)]
pub struct TableOptions {
    pub auto_select: bool,
    pub auto_select_length: i32,
    pub no_match_auto_select_length: i32,
    pub no_sort_input_length: i32,
    pub sort_by_code_length: bool,
    pub order_by_use: bool,
    pub matching_key: Option<u16>,
    pub pinyin_key: Option<u16>,
    pub hint: bool,
    pub end_keys: Vec<u16>,
    pub selection_keys: Vec<u16>,
}

impl Default for TableOptions {
    fn default() -> Self {
        TableOptions {
            auto_select: true,
            auto_select_length: -1,
            no_match_auto_select_length: -1,
            no_sort_input_length: 0,
            sort_by_code_length: true,
            order_by_use: false,
            matching_key: None,
            pinyin_key: None,
            hint: true,
            end_keys: Vec::new(),
            selection_keys: Vec::new(),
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
            order_by_use: true,
            matching_key: key(b'z'),
            pinyin_key: key(b'z'),
            ..Self::default()
        }
    }

    /// `TableOptions.WUBI_PINYIN`: 五笔 with its pinyin entries matched as codes.
    pub fn wubi_pinyin() -> Self {
        TableOptions { pinyin_key: None, ..Self::wubi() }
    }

    /// `TableOptions.CANGJIE`.
    pub fn cangjie() -> Self {
        TableOptions { no_match_auto_select_length: 0, matching_key: key(b'*'), hint: false, ..Self::default() }
    }

    /// `TableOptions.ZIRANMA`.
    pub fn ziranma() -> Self {
        TableOptions { order_by_use: true, ..Self::default() }
    }

    /// `TableOptions.ERBI`.
    pub fn erbi() -> Self {
        TableOptions {
            no_match_auto_select_length: 0,
            hint: false,
            order_by_use: true,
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

    /// `reaches`: whether [length] typed keys reach [limit].
    pub fn reaches(limit: i32, length: usize) -> bool {
        limit != 0 && (limit < 0 || length as i64 >= limit as i64)
    }
}
