// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Whether 笔画筛选's strokes are drawn on the keys now (ime-core's `StrokeDraws`).

use youmo_engine::runtime::im;

use crate::handwriting::Writes;

/// 笔画筛选 chosen, a field where words are typed (no password or address), pinyin composing (no temp mode), an input
/// method and keyboard that filter.
#[derive(Clone, Debug, Default)]
pub struct Draws<'a> {
    pub chosen: bool,
    pub address: bool,
    pub composing: bool,
    pub filters: bool,
    pub writes: Writes<'a>,
}

impl Draws<'_> {
    pub fn keys(&self) -> bool {
        let Writes { im, password, temp_mode, .. } = self.writes;
        self.chosen
            && !password
            && !self.address
            && self.composing
            && !temp_mode
            && im::filters_by_strokes(im)
            && self.filters
    }
}
