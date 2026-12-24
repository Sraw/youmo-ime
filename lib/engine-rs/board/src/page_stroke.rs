// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Whether 笔画筛选's strokes are drawn on the keys now (ime-core's `StrokeDraws`).

use youmo_engine::runtime::im;

use crate::handwriting::Writes;

/// 笔画筛选 chosen, no password's field (an address's draws: a file name may be one), something composing (no temp mode), an
/// input method and keyboard that filter.
#[derive(Clone, Debug, Default)]
pub struct Draws<'a> {
    pub chosen: bool,
    pub composing: bool,
    pub filters: bool,
    pub writes: Writes<'a>,
}

impl Draws<'_> {
    pub fn keys(&self) -> bool {
        let Writes { im, password, temp_mode, .. } = self.writes;
        self.chosen && !password && self.composing && !temp_mode && im::filters_by_strokes(im) && self.filters
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draws(password: bool) -> bool {
        let writes = Writes { im: im::PINYIN, password, ..Writes::default() };
        Draws { chosen: true, composing: true, filters: true, writes }.keys()
    }

    #[test]
    fn strokes_are_drawn_in_any_field_but_a_passwords() {
        // an address's field is no exception: Chrome's rename box and the like are typed in Chinese
        assert!(draws(false));
        assert!(!draws(true));
    }

    #[test]
    fn strokes_are_drawn_in_every_chinese_input_method_but_the_one_that_types_them() {
        let draws = |im| {
            Draws { chosen: true, composing: true, filters: true, writes: Writes { im, ..Writes::default() } }.keys()
        };
        let ims = [im::PINYIN, im::SHUANGPIN, im::T9, im::WUBI, im::WUBI_PINYIN, im::CANGJIE, im::ZIRANMA, im::ERBI];
        assert_eq!(ims.map(draws), [true; 8]);
        assert_eq!([im::STROKE, im::ENGLISH, ""].map(draws), [false; 3]);
    }
}
