// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::data::{CharLevels, Level};
use crate::pinyin::syllables;
use crate::reading::{CharReadings, Reading};
use std::collections::HashSet;

/// The characters 生僻字屏蔽's grid shows, with readings, copied out of the pinyin data into plain arrays
/// (`RareGrid`). [unread]: per group of [`Level::GRID`], characters with no known reading (no cell).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RareGrid {
    pub chars: Vec<i32>,
    levels: Vec<u8>,
    reading_start: Vec<usize>,
    syllables: Vec<i32>,
    tones: Vec<i8>,
    pub unread: [i32; 4],
}

impl RareGrid {
    /// `RareGrid.EMPTY`.
    pub fn empty() -> Self {
        RareGrid {
            chars: Vec::new(),
            levels: Vec::new(),
            reading_start: vec![0],
            syllables: Vec::new(),
            tones: Vec::new(),
            unread: [0; 4],
        }
    }

    /// [chars] of [levels], each read as those of [readings] from its place in [reading_start] to the next's.
    pub fn of(
        chars: Vec<i32>,
        levels: &[Level],
        reading_start: Vec<usize>,
        readings: &[Reading],
        unread: [i32; 4],
    ) -> Self {
        RareGrid {
            chars,
            levels: levels.iter().map(|l| l.ordinal() as u8).collect(),
            reading_start,
            syllables: readings.iter().map(|r| r.syllable).collect(),
            tones: readings.iter().map(|r| r.tone as i8).collect(),
            unread,
        }
    }

    pub fn size(&self) -> usize {
        self.chars.len()
    }

    pub fn level(&self, i: usize) -> Level {
        Level::ALL[self.levels[i] as usize]
    }

    pub fn readings(&self, i: usize) -> Vec<Reading> {
        (self.reading_start[i]..self.reading_start[i + 1])
            .map(|r| Reading { syllable: self.syllables[r], tone: self.tones[r] as i32 })
            .collect()
    }

    pub fn spelling(&self, i: usize) -> &'static str {
        syllables().spelling(self.syllables[self.reading_start[i]])
    }

    pub fn count(&self, level: Level) -> usize {
        self.levels.iter().filter(|&&l| l as usize == level.ordinal()).count()
    }

    /// `sorted`: each group's indexes by first reading's spelling, tone, then code point.
    pub fn sorted(&self) -> Vec<(Level, Vec<usize>)> {
        let spellings: Vec<&str> = (0..self.size()).map(|i| self.spelling(i)).collect();
        let mut order: Vec<usize> = (0..self.size()).collect();
        order.sort_by(|&a, &b| {
            spellings[a]
                .cmp(spellings[b])
                .then(self.tones[self.reading_start[a]].cmp(&self.tones[self.reading_start[b]]))
                .then(self.chars[a].cmp(&self.chars[b]))
        });
        Level::GRID
            .iter()
            .map(|&level| {
                (level, order.iter().copied().filter(|&i| self.levels[i] as usize == level.ordinal()).collect())
            })
            .collect()
    }

    /// `find`: the cells read [spelling] in any reading (toneless, `ü` as `v`).
    pub fn find(&self, spelling: &str, sorted: &[(Level, Vec<usize>)]) -> Vec<usize> {
        let wanted = spelling.to_lowercase().replace('ü', "v");
        let mut out = Vec::new();
        for level in Level::GRID {
            let Some((_, cells)) = sorted.iter().find(|(l, _)| *l == level) else { continue };
            out.extend(cells.iter().copied().filter(|&i| {
                (self.reading_start[i]..self.reading_start[i + 1])
                    .any(|r| syllables().spelling(self.syllables[r]) == wanted)
            }));
        }
        out
    }

    /// `indexOf`: -1 if not a cell.
    pub fn index_of(&self, code_point: i32) -> i32 {
        self.chars.iter().position(|&c| c == code_point).map_or(-1, |i| i as i32)
    }

    /// `RareGrid.copy`: the grid of [levels] over [readings]; of [`Level::Ext`] only what something [typed]. [others]
    /// counts per group what no reading knows.
    pub fn copy(
        levels: &CharLevels,
        readings: &CharReadings,
        others: impl IntoIterator<Item = i32>,
        typed: impl Fn(i32) -> bool,
    ) -> RareGrid {
        let mut grid = RareGrid::empty();
        for k in 0..readings.characters() {
            let cp = readings.code_point_at(k);
            let level = levels.of(cp).filter(|l| Level::GRID.contains(l));
            let rs = readings.of(cp, false);
            let Some(level) = level else { continue };
            if rs.is_empty() || level == Level::Ext && !typed(cp) {
                continue;
            }
            grid.chars.push(cp);
            grid.levels.push(level.ordinal() as u8);
            for r in rs {
                grid.syllables.push(r.syllable);
                grid.tones.push(r.tone as i8);
            }
            grid.reading_start.push(grid.syllables.len());
        }
        let known: HashSet<i32> = grid.chars.iter().copied().collect();
        let mut counted = HashSet::new();
        for cp in others {
            if known.contains(&cp) || !counted.insert(cp) {
                continue;
            }
            if let Some(g) = levels.of(cp).and_then(|l| Level::GRID.iter().position(|&x| x == l)) {
                grid.unread[g] += 1;
            }
        }
        grid
    }
}
