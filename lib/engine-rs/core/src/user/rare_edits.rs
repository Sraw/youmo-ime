// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::rare_choice::Change;
use super::source_text::trim;
use super::{RareChoice, RareGrid};
use crate::data::{CharLevels, Level};

/// 生僻字屏蔽's page as edited (`RareEdits`): [changes](Self::changes) over the choice read, saved over the file as it
/// is then; each but the switch undoable. The grid and levels are the caller's, the same at each call.
#[derive(Clone, Debug)]
pub struct RareEdits {
    choice: RareChoice,
    made: Vec<Change>,
    // a step taken before a save is no more to take back
    saves: usize,
}

/// The choice before a step and how many changes there were.
#[derive(Clone, Debug)]
pub struct Undo {
    before: RareChoice,
    count: usize,
    saves: usize,
}

/// `RareEdits.Found`: what a search came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// None: nothing read so.
    Cells(Vec<usize>),
    /// 一级 or 二级: 「常用字，不能屏蔽」.
    Common(i32),
    /// 「不是这里管的字」.
    NotOurs(i32),
    /// Its group's, but no reading known: no cell, held with its group.
    NoCell(i32, Level),
}

impl RareEdits {
    pub fn new(read: RareChoice) -> Self {
        RareEdits { choice: read, made: Vec::new(), saves: 0 }
    }

    pub fn choice(&self) -> &RareChoice {
        &self.choice
    }

    /// None: nothing to save.
    pub fn changes(&self) -> &[Change] {
        &self.made
    }

    /// [changes] as one step. Err for a later version's file: nothing may change.
    pub fn apply(&mut self, changes: Vec<Change>, levels: &CharLevels) -> Result<Undo, String> {
        let next = self.choice.with(&changes, levels)?;
        let undo =
            Undo { before: std::mem::replace(&mut self.choice, next), count: self.made.len(), saves: self.saves };
        self.made.extend(changes);
        Ok(undo)
    }

    pub fn held(&self, grid: &RareGrid, i: usize) -> bool {
        self.choice.holds(grid.chars[i], Some(grid.level(i)))
    }

    /// False, nothing done, for one made before the last save.
    pub fn undo(&mut self, undo: Undo) -> bool {
        if undo.saves != self.saves {
            return false;
        }
        self.choice = undo.before;
        self.made.truncate(undo.count);
        true
    }

    /// The first [sent] changes are in [file] now; those made since are laid over it, still to save.
    pub fn saved(&mut self, file: &RareChoice, sent: usize, levels: &CharLevels) -> Result<(), String> {
        // nothing changed on Err: the steps made stay as they were, still undoable
        let sent = sent.min(self.made.len());
        let choice = file.with(&self.made[sent..], levels)?;
        self.made.drain(..sent);
        self.saves += 1;
        self.choice = choice;
        Ok(())
    }

    /// Held cells by [`Level::ordinal`]: one pass over the grid, so asked once a step.
    pub fn held_in(&self, grid: &RareGrid) -> [usize; 6] {
        let mut n = [0; 6];
        for i in (0..grid.size()).filter(|&i| self.held(grid, i)) {
            n[grid.level(i).ordinal()] += 1;
        }
        n
    }

    /// 「已屏蔽 N 个字」: off counts none.
    pub fn held_count(&self, grid: &RareGrid) -> usize {
        if !self.choice.on || self.choice.newer { 0 } else { self.held_in(grid).iter().sum() }
    }

    /// A spelling's cells, or the character pasted.
    pub fn search(query: &str, grid: &RareGrid, levels: &CharLevels, sorted: &[(Level, Vec<usize>)]) -> Found {
        let q = trim(query);
        let mut chars = q.chars();
        let Some(first) = chars.next() else { return Found::Cells(Vec::new()) };
        // one character not a Latin letter: pasted, found as itself; else a spelling
        if chars.next().is_none() && !first.is_ascii() {
            let cp = first as i32;
            return match levels.of(cp) {
                None => Found::NotOurs(cp),
                Some(Level::L1 | Level::L2) => Found::Common(cp),
                Some(level) => match usize::try_from(grid.index_of(cp)) {
                    Ok(i) => Found::Cells(vec![i]),
                    Err(_) => Found::NoCell(cp, level),
                },
            };
        }
        Found::Cells(grid.find(q, sorted))
    }
}
