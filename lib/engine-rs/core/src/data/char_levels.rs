// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{BitPacked, DataFile, Result, ensure};

/// A Han character's 生僻字屏蔽 group (`CharLevels.Level`). [L1] and [L2] are never held back. [Out]: unlisted
/// basic block, 扩展 A and compatibility; [Ext]: unlisted planes 2 and 3.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Level {
    L1,
    L2,
    L3,
    Trad,
    Out,
    Ext,
}

impl Level {
    /// `Level.entries`, by ordinal.
    pub const ALL: [Level; 6] = [Level::L1, Level::L2, Level::L3, Level::Trad, Level::Out, Level::Ext];

    /// `Level.GRID`: the groups the grid shows and a choice may hold.
    pub const GRID: [Level; 4] = [Level::L3, Level::Trad, Level::Out, Level::Ext];

    pub fn ordinal(self) -> usize {
        self as usize
    }

    /// The enum constant's name, as files write it.
    pub fn name(self) -> &'static str {
        ["L1", "L2", "L3", "TRAD", "OUT", "EXT"][self as usize]
    }

    /// `Level.named`.
    pub fn named(name: &str) -> Option<Level> {
        Level::ALL.into_iter().find(|l| l.name() == name)
    }

    pub fn in_grid(level: Option<Level>) -> bool {
        level.is_some_and(|l| Level::GRID.contains(&l))
    }
}

/// `engine/charlevels.data`: listed characters' groups, the rest by fixed ranges (`CharLevels`). Not Unicode's
/// scripts: Android 10's Unicode is older.
#[derive(Clone, Copy)]
pub struct CharLevels<'a> {
    chars: BitPacked<'a>,
    levels: BitPacked<'a>,
}

impl<'a> CharLevels<'a> {
    /// The kind of this `DataFile`, in its header.
    pub const KIND: u32 = 6;
    /// `CharLevels.VERSION`: bumped on any layout change.
    pub const VERSION: u32 = 1;

    // its sections: the characters, and each one's level
    pub const CHARS: i32 = 1;
    pub const LEVELS: i32 = 2;

    /// `OUT_RANGES`, inclusive.
    pub const OUT_RANGES: [(u32, u32); 3] = [(0x3400, 0x4DBF), (0x4E00, 0x9FFF), (0xF900, 0xFAFF)];
    /// `EXT_RANGE`, inclusive.
    pub const EXT_RANGE: (u32, u32) = (0x20000, 0x3FFFF);

    /// `CharLevels.load`, its constructor's checks included.
    pub fn open(buf: &'a [u8], verify: bool) -> Result<Self> {
        let file = DataFile::open(buf, Self::KIND, Self::VERSION, verify)?;
        let chars = file.bit_packed(Self::CHARS)?;
        let levels = file.bit_packed(Self::LEVELS)?;
        ensure!(levels.size == chars.size, "character levels disagree with their characters");
        levels.check_below("character levels", Level::Out as i32)?;
        Ok(CharLevels { chars, levels })
    }

    /// [open] again over bytes it already took, without walking every level: a voice ask opens it per word.
    pub fn reopen(buf: &'a [u8]) -> Result<Self> {
        let file = DataFile::open(buf, Self::KIND, Self::VERSION, false)?;
        let (chars, levels) = (file.bit_packed(Self::CHARS)?, file.bit_packed(Self::LEVELS)?);
        ensure!(levels.size == chars.size, "character levels disagree with their characters");
        Ok(CharLevels { chars, levels })
    }

    fn listed(&self, code_point: i32) -> Option<usize> {
        let i = self.chars.lower_bound(0, self.chars.size, code_point);
        (i < self.chars.size && self.chars.get(i) == code_point).then_some(i)
    }

    /// `of`: listed first, then by range; None for non-Han (〇, radicals, strokes, variation selectors, private use).
    pub fn of(&self, code_point: i32) -> Option<Level> {
        match self.listed(code_point) {
            Some(i) => Some(Level::ALL[self.levels.get(i) as usize]),
            None => Self::range_of(code_point),
        }
    }

    pub fn size(&self) -> usize {
        self.chars.size
    }

    pub fn code_point_at(&self, index: usize) -> i32 {
        self.chars.get(index)
    }

    pub fn level_at(&self, index: usize) -> Level {
        Level::ALL[self.levels.get(index) as usize]
    }

    /// `rangeOf`.
    pub fn range_of(code_point: i32) -> Option<Level> {
        let c = code_point as u32;
        if code_point >= 0 && Self::OUT_RANGES.iter().any(|&(a, b)| (a..=b).contains(&c)) {
            Some(Level::Out)
        } else if code_point >= 0 && (Self::EXT_RANGE.0..=Self::EXT_RANGE.1).contains(&c) {
            Some(Level::Ext)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopened_answers_as_opened() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/user/rare-levels.data");
        let buf = std::fs::read(path).expect("rare-levels.data");
        let (opened, reopened) = (CharLevels::open(&buf, true).unwrap(), CharLevels::reopen(&buf).unwrap());
        assert!(opened.size() > 0);
        for cp in (0..0x40000).step_by(7).chain((0..opened.size()).map(|i| opened.chars.get(i))) {
            assert_eq!(opened.of(cp), reopened.of(cp), "{cp:#x}");
        }
    }
}
