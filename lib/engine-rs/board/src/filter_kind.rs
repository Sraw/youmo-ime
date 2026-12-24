// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 筛选方式: strokes or tones, one choice the keys, 展开候选's bar and page, the two-finger swipe and the quick command
//! all read and change (stored as `expanded_filter_kind`). 笔画 has tones alone, its strokes being what it types.

use youmo_engine::runtime::im;
use youmo_engine::stroke::FilterAct;

use crate::{stroke_shape, tone_shape};

/// The setting's key, local to the install.
pub const KEY: &str = "expanded_filter_kind";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilterKind {
    /// What a stroke drawn on the keys has always filtered by: the default, so 笔画筛选 draws strokes as it did.
    #[default]
    Strokes,
    Tones,
}

impl FilterKind {
    /// As stored: `Tone`, anything else strokes.
    pub fn of(stored: &str) -> Self {
        if stored == "Tone" { Self::Tones } else { Self::Strokes }
    }

    pub fn stored(self) -> &'static str {
        match self {
            Self::Strokes => "Stroke",
            Self::Tones => "Tone",
        }
    }

    pub fn flipped(self) -> Self {
        match self {
            Self::Strokes => Self::Tones,
            Self::Tones => Self::Strokes,
        }
    }

    /// What [im]'s candidates are filtered by under this choice: 笔画's by tones whatever it is.
    pub fn in_im(self, im: &str) -> Self {
        if im == im::STROKE { Self::Tones } else { self }
    }

    /// A line drawn (in key widths, y down) read as this kind's filter; None where it is neither.
    pub fn read(self, path: &[f32]) -> Option<FilterAct> {
        match self {
            Self::Strokes => stroke_shape::classify(path).map(|c| FilterAct::Stroke(c as u16)),
            Self::Tones => tone_shape::classify(path).map(FilterAct::Tone),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_as_the_bar_stores_it_strokes_by_default() {
        assert_eq!(
            [FilterKind::of("Tone"), FilterKind::of("Stroke"), FilterKind::of("")],
            [FilterKind::Tones, FilterKind::Strokes, FilterKind::Strokes]
        );
        assert_eq!(FilterKind::default().stored(), "Stroke");
        assert_eq!(FilterKind::Tones.flipped().stored(), "Stroke");
    }

    #[test]
    fn strokes_are_filtered_by_tones_alone_the_rest_as_chosen() {
        use FilterKind::{Strokes, Tones};
        let ims = [im::PINYIN, im::SHUANGPIN, im::T9, im::WUBI, im::CANGJIE, im::STROKE];
        assert_eq!(ims.map(|i| Tones.in_im(i)), [Tones; 6]);
        assert_eq!(ims.map(|i| Strokes.in_im(i)), [Strokes, Strokes, Strokes, Strokes, Strokes, Tones]);
    }

    #[test]
    fn one_line_read_by_each_kind() {
        // down to the right: 捺 as a stroke, ˋ as a tone; straight down: 竖, no tone
        let slant = [0.0, 0.0, 0.5, 0.5, 1.0, 1.0];
        let down = [0.0, 0.0, 0.0, 0.5, 0.02, 1.0];
        assert_eq!(FilterKind::Strokes.read(&slant), Some(FilterAct::Stroke(b'n' as u16)));
        assert_eq!(FilterKind::Tones.read(&slant), Some(FilterAct::Tone(4)));
        assert_eq!(FilterKind::Strokes.read(&down), Some(FilterAct::Stroke(b's' as u16)));
        assert_eq!(FilterKind::Tones.read(&down), None);
    }
}
