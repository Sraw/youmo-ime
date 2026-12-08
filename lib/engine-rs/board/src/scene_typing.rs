// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A theme's scenes (ime-core's `SceneTyping`): `@im=` the kind (`pinyin`, `shuangpin`, `table`, `english`) and a table's name;
//! `@field=` password, `url`, `email` or number; the words a layout's `when=ime=` uses.

use youmo_engine::runtime::im;

use crate::field::EditorTraits;

pub fn scenes(unique_name: Option<&str>, field: Option<&str>) -> Vec<String> {
    let ims = words(unique_name).into_iter().map(|w| format!("im={w}"));
    ims.chain(field.map(|f| format!("field={f}"))).collect()
}

/// Its own keyboard after `#` aside; none for one this does not know.
pub fn words(unique_name: Option<&str>) -> Vec<&str> {
    let name = unique_name.map_or("", |n| n.split('#').next().unwrap_or(n));
    match name {
        im::PINYIN | im::T9 => vec!["pinyin"],
        im::SHUANGPIN => vec!["shuangpin"],
        im::ENGLISH => vec!["english"],
        im::STROKE => vec!["stroke"],
        _ if im::TABLES.contains(&name) => vec!["table", name.trim_start_matches("engine-")],
        _ => vec![],
    }
}

/// A password first (the platform's reading of variations), then URL, email, number; None for text.
pub fn field(traits: &EditorTraits, password: bool) -> Option<&'static str> {
    let kinds =
        [(password, "password"), (traits.is_uri, "url"), (traits.is_email, "email"), (traits.is_number, "number")];
    kinds.into_iter().find(|k| k.0).map(|k| k.1)
}
