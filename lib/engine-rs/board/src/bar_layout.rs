// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The candidate bar: its height, the room of its words and buttons, how many words show, how wide each and where a long
//! one is cut (ime-core's `CandidateBarHeight` and `CandidateSpacing`, the app's `CandidateRowLayoutManager`,
//! `CandidateUi` and `CandidateItemUi`). In px from the bar's left; right to left, the platform mirrors it.

use youmo_engine::reading::ReadingStyle;

use crate::floating::coerce_in;
use crate::pieces::cluster_bounds;
use crate::text::code_points;

pub const DEFAULT_TEXT_SP: i32 = 20;
const DEFAULT_DP: i32 = 40;
/// Of the candidates' size.
pub const READING_SCALE: f32 = 0.5;
/// Of their text size: half their size, and its line's spacing.
pub const READING_LINE: f32 = 0.6;
/// Smaller, pinyin's tone marks are hard to tell apart.
pub const HINT_FLOOR_SP: f32 = 7.0;
pub const TOUCH_FLOOR_DP: i32 = 32;
pub const MIN_BUTTON_DP: i32 = 40;
const PADDING_PER_SP: f32 = 0.45;
// big text needs no wider gap than the old fixed one
const MAX_PADDING_DP: i32 = 10;
/// Of the bar: room left beside a long word for the first and the next few.
const BAR_SHARE: f32 = 0.5;
/// A word of no more characters is never cut, nor one to fewer.
pub const BAR_LEAST: usize = 5;
// English's words in as many, as Gboard has them
const ENGLISH_SLOTS: i32 = 3;

/// A hint's reading (候选词注音 off) as large as fits above the characters, [READING_SCALE] at most, `floor` at least; the
/// bar keeps its height.
pub fn hint_size(text_size: f32, room: f32, line: f32, floor: f32) -> f32 {
    let most = text_size * READING_SCALE;
    coerce_in(room / line, floor.min(most), most)
}

/// A handwritten character's readings: [READING_SCALE] where they fit, else smaller down to `floor` (the candidate
/// widened); 0: never smaller.
pub fn readings_size(text_size: f32, char_width: f32, width: f32, floor: f32) -> f32 {
    let most = text_size * READING_SCALE;
    if width <= char_width || floor <= 0.0 {
        return most;
    }
    coerce_in(most * char_width / width, floor.min(most), most)
}

/// `percent`: the theme's `bar height=`, 80–140; a readings line is added after.
pub fn height_dp(text_sp: i32, reading: ReadingStyle, percent: f64) -> i32 {
    let bar = round(f64::from(DEFAULT_DP + 2 * (text_sp - DEFAULT_TEXT_SP)) * percent / 100.0);
    if reading == ReadingStyle::Pinyin { bar + round((text_sp as f32 * READING_LINE).into()) } else { bar }
}

/// From the setting's sp: a larger system font scales the text, not this gap.
pub fn padding_dp(text_sp: i32) -> i32 {
    round((PADDING_PER_SP * text_sp as f32).into()).min(MAX_PADDING_DP)
}

// as Kotlin rounds: a half up
fn round(v: f64) -> i32 {
    (v + 0.5).floor() as i32
}

/// What the bar is laid out by. `padding` (left and right), `gap_dp` and `height_percent` are the theme's (`BarLook`).
#[derive(Clone, Copy, Debug)]
pub struct Bar {
    pub width: i32,
    pub density: f32,
    pub text_sp: i32,
    pub reading: ReadingStyle,
    pub height_percent: f64,
    pub padding: Option<(f64, f64)>,
    pub gap_dp: f64,
    /// 联想's words alone, with their ×.
    pub predicting: bool,
    /// Its button, to turn it off as a character is written.
    pub handwriting: bool,
    /// How far from the bar's start and its end a pet in it reaches, 0 for none.
    pub pet: (i32, i32),
    /// 候选栏最多显示几个词, 0 for 自动.
    pub most: usize,
}

/// Left and right.
pub type Span = (i32, i32);

/// What is always there sits outermost, as a button moving under the thumb is tapped wrongly: the words narrow instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    pub height: i32,
    pub words: Span,
    pub close: Option<Span>,
    pub handwriting: Option<Span>,
    /// ⌄'s, kept while it is hidden.
    pub expand: Span,
}

impl Bar {
    fn dp(&self, dp: i32) -> i32 {
        (dp as f32 * self.density) as i32
    }

    fn px(&self, dp: f64) -> i32 {
        (dp * f64::from(self.density)) as i32
    }

    /// The line after a word, its room kept where the theme draws none.
    pub(crate) fn divider(&self) -> i32 {
        self.dp(1).max(1)
    }

    pub fn height(&self) -> i32 {
        self.dp(height_dp(self.text_sp, self.reading, self.height_percent))
    }

    pub fn room(&self) -> Room {
        // never narrower than a touch target
        let button = self.dp(height_dp(self.text_sp, self.reading, self.height_percent).max(MIN_BUTTON_DP));
        let expand = (self.width - button, self.width);
        // ⌄ stands in the pet's reach
        let mut left = expand.0 - if self.pet.1 > 0 { (self.pet.1 - button).max(0) } else { 0 };
        let mut beside = |shown: bool| {
            shown.then(|| {
                let right = left;
                left -= button;
                (left, right)
            })
        };
        let handwriting = beside(self.handwriting);
        let close = beside(self.predicting);
        Room { height: self.height(), words: (self.pet.0, left), close, handwriting, expand }
    }

    /// The words from the room's left. The first always shows, however wide.
    pub fn row(&self, list: &List, widths: &impl WordWidths) -> Row {
        let room = self.room().words;
        let width = room.1 - room.0;
        let trailing = self.divider() + self.px(self.gap_dp);
        let app = || f64::from(padding_dp(self.text_sp));
        let (left, right) = self.padding.unwrap_or_else(|| (app(), app()));
        let (left, right) = (self.px(left), self.px(right));
        let fit = Fit {
            width,
            trailing,
            least: list.slots_of.map_or(0, |w| english_slot(w, trailing)),
            english: list.slots_of.is_some(),
            listed: list.words.len(),
            total: Some(list.total),
            fills: true,
            most: self.most,
        };
        let mut words = Vec::new();
        let sizes = fit.sizes(|i| {
            let cut = if i == 0 || list.lead == Some(i) { None } else { cut_at(i, list.words[i], width, widths) };
            let text = widths.line(i, cut).ceil() as i32;
            words.push((text, cut));
            (text + left + right).max(self.dp(TOUCH_FLOOR_DP))
        });
        let shown = sizes.len();
        let mut at = 0;
        let cells = sizes.iter().zip(words).map(|(&size, (text, cut))| {
            let cell = (at, at + size);
            at += size + trailing;
            // in the middle of what the padding leaves, scaled down where wider
            let inner = size - left - right;
            let text_width = text.min(inner);
            let text_left = left + (inner - text_width) / 2;
            Cell { cell, text: (text_left, text_left + text_width), cut }
        });
        Row { cells: cells.collect(), more: shown < list.total }
    }
}

/// The least of each of English's words where the words' room is `width`, below 0 before it is laid out.
pub fn english_slot(width: i32, trailing: i32) -> i32 {
    width / ENGLISH_SLOTS - trailing
}

/// How the words share their room.
#[derive(Clone, Copy, Debug)]
pub struct Fit {
    pub width: i32,
    /// After each word: its line and the theme's gap.
    pub trailing: i32,
    /// English's [english_slot], else 0.
    pub least: i32,
    pub english: bool,
    /// Those that came, of `total`: None where not told, more waiting then.
    pub listed: usize,
    pub total: Option<usize>,
    /// Not for a row only as wide as its words.
    pub fills: bool,
    /// [Bar::most].
    pub most: usize,
}

/// `candidate_bar_count`'s choices after 自动 (`Auto`), from three on.
const MOST_CHOICES: [&str; 6] = ["Three", "Four", "Five", "Six", "Seven", "Eight"];

/// 候选栏最多显示几个词 as stored: 0 for 自动 or one not offered.
pub fn most_of(stored: &str) -> usize {
    MOST_CHOICES.iter().position(|c| *c == stored).map_or(0, |i| i + 3)
}

/// Each word at least a `most`th of the words' room: no more than `most` fit, and a few short ones are wider to tap.
pub fn most_slot(width: i32, trailing: i32, most: usize) -> i32 {
    if most == 0 { 0 } else { width / most as i32 - trailing }
}

impl Fit {
    /// The widths of those shown, the first always; `wanted` asked of each in turn up to the first that does not fit.
    pub fn sizes(&self, mut wanted: impl FnMut(usize) -> i32) -> Vec<i32> {
        // a row only as wide as its words has no room to share; 自动 keeps English's slot as told, below 0 before layout
        let capped = self.fills && self.most > 0;
        let least = if capped { self.least.max(most_slot(self.width, self.trailing, self.most)) } else { self.least };
        let mut sizes: Vec<i32> = Vec::new();
        let mut used = 0;
        for i in 0..self.listed {
            if i > 0 && used > self.width {
                break;
            }
            let size = wanted(i).max(least);
            if i > 0 && self.width < used + size + self.trailing {
                break;
            }
            used += size + self.trailing;
            sizes.push(size);
        }
        // Chinese stretched over the small leftover beside ⌄ only when more wait behind it: all fitting, packed
        let grows = if self.english {
            self.listed >= ENGLISH_SLOTS as usize
        } else {
            self.total.is_none_or(|t| sizes.len() < t)
        };
        if !sizes.is_empty() && used < self.width && grows && self.fills {
            share(&mut sizes, self.width, used, None);
        } else if used > self.width {
            share(&mut sizes, self.width, used, Some(least));
        }
        sizes
    }
}

/// A list come to the bar.
pub struct List<'a> {
    /// The first few, more than any bar shows.
    pub words: &'a [&'a [u16]],
    /// With those not in [words](Self::words).
    pub total: usize,
    /// Drawn as the first: what space commits.
    pub lead: Option<usize>,
    /// English's, in slots: the words' room as the list came (Android's still that of the list before).
    pub slots_of: Option<i32>,
}

/// A word's widths as the platform draws them, its readings counted, px.
pub trait WordWidths {
    /// Its label, the word (its first `cut` code units and "…") and its comment, on one line.
    fn line(&self, word: usize, cut: Option<usize>) -> f32;
    /// The word alone, up to `end`.
    fn start(&self, word: usize, end: usize) -> f32;
    /// Its label and comment alone.
    fn aside(&self, word: usize) -> f32;
    fn ellipsis(&self) -> f32;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// Those shown, in order.
    pub cells: Vec<Cell>,
    /// Behind ⌄, from the first not shown.
    pub more: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    /// What a tap picks it by.
    pub cell: Span,
    /// The words' place in the cell, narrower than they are where they do not fit: scaled down to it.
    pub text: Span,
    /// Shown up to there, and "…": read out whole.
    pub cut: Option<usize>,
}

/// The most a word but the first takes of the `bar`, its label and comment `aside`: a wider one is cut.
pub fn room_of(bar: i32, aside: f32) -> f32 {
    bar as f32 * BAR_SHARE - aside
}

/// Wider than its share of the bar, label and comment counted, it would push the rest off the bar unseen. At a
/// character's end (an emoji of several code points whole), never to fewer than [BAR_LEAST].
pub fn cut_at(i: usize, word: &[u16], bar: i32, widths: &impl WordWidths) -> Option<usize> {
    if bar <= 0 || code_points(word).count() <= BAR_LEAST {
        return None;
    }
    let room = room_of(bar, widths.aside(i));
    if widths.start(i, word.len()) <= room {
        return None;
    }
    let left = room - widths.ellipsis();
    let bounds = cluster_bounds(word);
    // each character's end but the last's
    let ends = &bounds[1..bounds.len() - 1];
    if ends.is_empty() {
        return None;
    }
    // a prefix only widens as it grows: the longest that fits found by halves
    let mut kept = BAR_LEAST.min(ends.len()) - 1;
    let mut over = ends.len();
    while over - kept > 1 {
        let mid = usize::midpoint(kept, over);
        if widths.start(i, ends[mid]) <= left {
            kept = mid;
        } else {
            over = mid;
        }
    }
    // "…" for the last character alone would take its room and hide it
    (kept < ends.len() - 1).then(|| ends[kept])
}

/// The room left over, or (`least` set) the room lacking, shared alike, none below `least`: as flexbox does it with every
/// flexGrow and flexShrink 1, a fraction carried to the next word.
fn share(sizes: &mut [i32], main: i32, used: i32, least: Option<i32>) {
    let mut frozen = vec![false; sizes.len()];
    let mut line = used;
    let mut free = sizes.len();
    while free > 0 && (least.is_none() || main <= line) {
        let before = line;
        let unit = (main - line) as f32 / free as f32;
        let mut again = false;
        let mut carried = 0.0f32;
        let last = sizes.len() - 1;
        for (i, size) in sizes.iter_mut().enumerate() {
            if frozen[i] {
                continue;
            }
            line -= *size;
            let mut raw = *size as f32 + unit;
            if i == last {
                raw += carried;
                carried = 0.0;
            }
            let mut w = round(raw.into());
            match least {
                Some(least) if w < least => {
                    again = true;
                    w = least;
                    frozen[i] = true;
                    free -= 1;
                }
                _ => {
                    carried += raw - w as f32;
                    let carry = i32::from(carried > 1.0) - i32::from(carried < -1.0);
                    w += carry;
                    carried -= carry as f32;
                }
            }
            *size = w;
            line += w;
        }
        if !again || before == line {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fit(most: usize, total: usize) -> Fit {
        Fit { width: 1000, trailing: 1, least: 0, english: false, listed: total, total: Some(total), fills: true, most }
    }

    // Swift's own copies, beside its ReadingLine
    #[test]
    fn swift_has_the_same_reading_sizes() {
        let face = include_str!("../../../../ios/Keyboard/CandidateFace.swift");
        let sizes = [("readingScale", READING_SCALE), ("readingLine", READING_LINE), ("hintFloor", HINT_FLOOR_SP)];
        for (name, v) in sizes {
            assert!(face.contains(&format!("{name}: CGFloat = {v}")), "{name}");
        }
    }

    #[test]
    fn a_cap_shows_at_most_so_many_each_a_share_of_the_bar_wide() {
        let short = |_| 60;
        assert_eq!(fit(4, 10).sizes(short), [249; 4], "a quarter each, the trailing line counted");
        assert_eq!(fit(8, 10).sizes(short), [124; 8]);
        assert_eq!(fit(0, 30).sizes(short).len(), 16, "自动: as many as fit at their own width");
        assert_eq!(fit(4, 2).sizes(short), [249; 2], "all there: packed, still as wide");
        let long = |i| if i == 0 { 400 } else { 60 };
        assert_eq!(fit(4, 10).sizes(long), [433, 282, 282], "a long word keeps its width, fewer show");
        let english = Fit { least: english_slot(1000, 1), english: true, ..fit(4, 10) };
        assert_eq!(english.sizes(short), Fit { most: 0, ..english }.sizes(short), "English's three slots are wider");
        assert_eq!(Fit { fills: false, ..fit(4, 10) }.sizes(short).len(), 10, "a row only as wide as its words");
        assert_eq!(["Auto", "Three", "Eight", "Nine", ""].map(most_of), [0, 3, 8, 0, 0]);
    }
}
