// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::bits::BitSet;
use super::char_gate::CharGate;
use super::dictionary_compiler::kotlin_int;
use super::source_text::{is_blank, trim};
use crate::data::{CharLevels, Level};
use std::collections::BTreeSet;
use std::sync::Arc;

const HEADER_PREFIX: &str = "# youmo-rare-chars ";
const PLANE: i32 = 0x10000;

/// The user's 生僻字屏蔽 choice (`RareChoice`): [on], the [groups] held whole, and per-character [allow]/[block]
/// exceptions, in a file of its own (a tab after each key):
///
/// ```text
/// # youmo-rare-chars 1
/// on 1
/// groups EXT
/// allow 𠀀𤝰
/// block 犇
/// ```
///
/// No `on 1` line is off; no `groups` line is [`Level::Ext`] alone. Unknown groups and lines are kept and written
/// back; a [newer] file is off and never written over. L1, L2 and ungrouped characters are never held back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RareChoice {
    pub on: bool,
    pub groups: BTreeSet<Level>,
    pub allow: BTreeSet<i32>,
    pub block: BTreeSet<i32>,
    pub other_groups: Vec<String>,
    pub other_lines: Vec<String>,
    pub newer: bool,
}

/// `RareChoice.Change`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    On(bool),
    Group(Level, bool),
    One(i32, bool),
    /// 恢复默认: [`Level::Ext`] alone, no exceptions, no unknown groups or lines; the switch as it is.
    Reset,
}

/// Kotlin's `String.lines()`: split at `\r\n`, `\n` or `\r`.
pub(crate) fn kotlin_lines(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let b = text.as_bytes();
    let (mut start, mut i) = (0, 0);
    while i < b.len() {
        if b[i] == b'\n' || b[i] == b'\r' {
            out.push(&text[start..i]);
            i += if b[i] == b'\r' && b.get(i + 1) == Some(&b'\n') { 2 } else { 1 };
            start = i;
        } else {
            i += 1;
        }
    }
    out.push(&text[start..]);
    out
}

impl RareChoice {
    /// `VERSION`: bumped only when a line already there changes meaning.
    pub const VERSION: i32 = 1;

    /// `DEFAULT`: what is held back once turned on the first time, and after 恢复默认: 扩展 B on alone.
    pub fn default_groups() -> BTreeSet<Level> {
        BTreeSet::from([Level::Ext])
    }

    fn of(on: bool, groups: BTreeSet<Level>, allow: BTreeSet<i32>, block: BTreeSet<i32>) -> Self {
        RareChoice { on, groups, allow, block, other_groups: Vec::new(), other_lines: Vec::new(), newer: false }
    }

    /// `NONE`.
    pub fn none() -> Self {
        Self::of(false, Self::default_groups(), BTreeSet::new(), BTreeSet::new())
    }

    pub fn holds_group(&self, level: Level) -> bool {
        Level::GRID.contains(&level) && self.groups.contains(&level)
    }

    /// `holds`: never L1, L2 or ungrouped; else [block] holds, [allow] lets through (both: held), else its group.
    pub fn holds(&self, code_point: i32, level: Option<Level>) -> bool {
        holds(&self.groups, &self.allow, &self.block, code_point, level)
    }

    /// `gate`: none while off, for a newer file, or without [levels].
    pub fn gate(&self, levels: Option<&CharLevels>) -> CharGate {
        let Some(levels) = levels.filter(|_| self.on && !self.newer) else { return CharGate::none() };
        let mut plane0 = BitSet::new();
        if self.groups.contains(&Level::Out) {
            for (a, b) in CharLevels::OUT_RANGES {
                plane0.set_range(a as i32, b as i32 + 1);
            }
        }
        // a listed character is its group's, whatever its range says
        let mut beyond = Vec::new();
        for i in 0..levels.size() {
            let cp = levels.code_point_at(i);
            if cp < PLANE {
                plane0.set_to(cp, self.holds_group(levels.level_at(i)));
            } else {
                beyond.push((cp, levels.level_at(i)));
            }
        }
        for &cp in &self.allow {
            if cp < PLANE && Level::in_grid(levels.of(cp)) {
                plane0.clear_bit(cp);
            }
        }
        for &cp in &self.block {
            if cp < PLANE && Level::in_grid(levels.of(cp)) {
                plane0.set(cp);
            }
        }
        // past the BMP the gate asks levels.of, copied here: the gate outlives the mapped file
        let (groups, allow, block) = (self.groups.clone(), self.allow.clone(), self.block.clone());
        let of = move |cp: i32| match beyond.binary_search_by_key(&cp, |&(c, _)| c) {
            Ok(i) => Some(beyond[i].1),
            Err(_) => CharLevels::range_of(cp),
        };
        CharGate::of_plane(plane0, Arc::new(move |cp: u32| holds(&groups, &allow, &block, cp as i32, of(cp as i32))))
    }

    /// `with`: [changes] applied in turn; exceptions that now agree with their group are dropped. Err for a newer
    /// file, which this build does not write.
    pub fn with(&self, changes: &[Change], levels: &CharLevels) -> Result<RareChoice, String> {
        if self.newer {
            return Err("rare characters: a later version's file, not written over".into());
        }
        let mut on = self.on;
        let mut groups = self.groups.clone();
        let mut allow = self.allow.clone();
        let mut block = self.block.clone();
        let mut other_groups = self.other_groups.clone();
        let mut other_lines = self.other_lines.clone();
        for change in changes {
            let grid = match change {
                Change::Group(level, _) => Level::GRID.contains(level),
                Change::One(cp, _) => Level::in_grid(levels.of(*cp)),
                _ => true,
            };
            if !grid {
                continue;
            }
            match *change {
                Change::On(o) => on = o,
                Change::Group(level, held) => {
                    if held {
                        groups.insert(level);
                    } else {
                        groups.remove(&level);
                    }
                    allow.retain(|&cp| levels.of(cp) != Some(level));
                    block.retain(|&cp| levels.of(cp) != Some(level));
                }
                Change::One(cp, held) => {
                    allow.remove(&cp);
                    block.remove(&cp);
                    if held {
                        block.insert(cp)
                    } else {
                        allow.insert(cp)
                    };
                }
                Change::Reset => {
                    groups = Self::default_groups();
                    allow.clear();
                    block.clear();
                    other_groups.clear();
                    other_lines.clear();
                }
            }
        }
        allow.retain(|&cp| levels.of(cp).is_some_and(|l| Level::GRID.contains(&l) && groups.contains(&l)));
        block.retain(|&cp| levels.of(cp).is_some_and(|l| Level::GRID.contains(&l) && !groups.contains(&l)));
        Ok(RareChoice { on, groups, allow, block, other_groups, other_lines, newer: false })
    }

    /// `format`.
    pub fn format(&self) -> String {
        let mut out = format!("{HEADER_PREFIX}{}\n", Self::VERSION);
        out += &format!("on\t{}\n", if self.on { "1" } else { "0" });
        let names: Vec<&str> = Level::GRID
            .iter()
            .filter(|l| self.groups.contains(l))
            .map(|l| l.name())
            .chain(self.other_groups.iter().map(String::as_str))
            .collect();
        out += &format!("groups\t{}\n", names.join(" "));
        out += &format!("allow\t{}\n", text(&self.allow));
        out += &format!("block\t{}\n", text(&self.block));
        for line in &self.other_lines {
            out += line;
            out.push('\n');
        }
        out
    }

    /// `parse`.
    pub fn parse(text: &str) -> RareChoice {
        if is_blank(text) {
            return Self::none();
        }
        let lines = kotlin_lines(text);
        let header = trim(lines[0]);
        let headed = header.starts_with(HEADER_PREFIX);
        if headed {
            let version = kotlin_int(trim(&header[HEADER_PREFIX.len()..]));
            if version.is_none_or(|v| v > Self::VERSION) {
                return RareChoice { newer: true, ..Self::none() };
            }
        }
        let mut choice = Self::none();
        let mut groups = None;
        for &line in &lines[if headed { 1 } else { 0 }..] {
            if is_blank(line) {
                continue;
            }
            let (key, value) = match line.split_once('\t') {
                Some((k, v)) => (k, trim(v)),
                None => (line, ""),
            };
            match key {
                "on" => choice.on = value == "1",
                "groups" => {
                    let mut named = BTreeSet::new();
                    for name in value.split(' ').filter(|n| !n.is_empty()) {
                        match Level::named(name).filter(|l| Level::GRID.contains(l)) {
                            Some(level) => {
                                named.insert(level);
                            }
                            None => choice.other_groups.push(name.to_string()),
                        }
                    }
                    groups = Some(named);
                }
                "allow" => choice.allow.extend(value.chars().map(|c| c as i32)),
                "block" => choice.block.extend(value.chars().map(|c| c as i32)),
                _ => choice.other_lines.push(line.to_string()),
            }
        }
        choice.groups = groups.unwrap_or_else(Self::default_groups);
        choice
    }
}

impl std::fmt::Display for RareChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.newer { f.write_str("RareChoice(newer)") } else { f.write_str(&self.format()) }
    }
}

fn holds(
    groups: &BTreeSet<Level>,
    allow: &BTreeSet<i32>,
    block: &BTreeSet<i32>,
    code_point: i32,
    level: Option<Level>,
) -> bool {
    match level {
        Some(level) if Level::GRID.contains(&level) => {
            block.contains(&code_point) || !allow.contains(&code_point) && groups.contains(&level)
        }
        _ => false,
    }
}

fn text(cps: &BTreeSet<i32>) -> String {
    cps.iter().filter_map(|&cp| char::from_u32(cp as u32)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_held_or_let_through_clears_its_own_characters_exceptions_alone() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/user/rare-levels.data");
        let bytes = std::fs::read(path).expect("rare-levels.data");
        let levels = CharLevels::open(&bytes, true).expect("the levels open");
        let one = |level| BTreeSet::from([(0x3400..0x30000).find(|&cp| levels.of(cp) == Some(level)).expect("one")]);
        let (allowed, blocked) = (one(Level::Ext), one(Level::L3));
        let base = RareChoice::of(true, RareChoice::default_groups(), allowed.clone(), blocked.clone());
        let after = |change| {
            let c = base.with(&[change], &levels).expect("applies");
            (c.groups, c.allow, c.block)
        };
        assert_eq!(after(Change::Group(Level::Ext, true)), (BTreeSet::from([Level::Ext]), BTreeSet::new(), blocked));
        assert_eq!(after(Change::Group(Level::L3, false)), (BTreeSet::from([Level::Ext]), allowed, BTreeSet::new()));
    }
}
