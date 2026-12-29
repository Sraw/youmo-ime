//! 生僻字屏蔽's page, as Android's `RareCharsViewModel` and `RareCharsFragment` have it over `RareEdits`: the groups and
//! their cells, a search, the steps and the last one taken back, and the changes laid over the file.

use crate::typist::Typist;
use youmo_engine::data::CharLevels;
pub use youmo_engine::data::Level;
use youmo_engine::user::rare_choice::Change;
use youmo_engine::user::rare_edits::{Found, Undo};
use youmo_engine::user::{RareChoice, RareEdits, RareGrid};
use youmo_pack::source::read_exact_at;

const LEVELS: &str = "engine/charlevels.data";
/// `RareLayout.ORDER`: held by default first (扩展区), so the page turned on shows held characters at its top.
const ORDER: [Level; 4] = [Level::Ext, Level::L3, Level::Trad, Level::Out];
/// `RareSamples.COUNT`.
const SAMPLES: usize = 6;

/// A row of the cells' list: a cell, a letter over those read from it, or (a search's) a group's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Cell(usize),
    Letter(u8),
    Head(Level, usize),
}

/// A group as its card and its list's head show it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub level: Level,
    pub total: usize,
    pub held: usize,
    /// Characters with no reading, so no cell.
    pub unread: usize,
    /// Cells the phone cannot draw.
    pub undrawn: usize,
}

/// What a search shows: rows, or what the character pasted is (`RareEdits.Found`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Search {
    Rows(Vec<Row>),
    Common(String),
    NotOurs(String),
    NoCell(String, Level),
}

pub struct RarePage {
    grid: RareGrid,
    // `charlevels.data` whole, checked as it was read
    levels: Vec<u8>,
    sorted: Vec<(Level, Vec<usize>)>,
    // by [chars](RarePage::chars)' places
    undrawn: Vec<bool>,
    // the picked samples that are no cell
    others: Vec<&'static str>,
    edits: RareEdits,
    // the last step, till one that is none (the switch) or a save
    last: Option<Undo>,
}

fn text(cp: i32) -> String {
    char::from_u32(cp as u32).map(String::from).unwrap_or_default()
}

// `RareSamples.PICKED`
fn picked(level: Level) -> [&'static str; SAMPLES] {
    match level {
        Level::Ext => ["𠮷", "𡃁", "𨋢", "𠹷", "𦧲", "𩵋"],
        Level::L3 => ["犇", "堃", "喆", "淼", "垚", "芃"],
        Level::Trad => ["愛", "國", "龍", "體", "學", "邊"],
        _ => ["龘", "囧", "槑", "嫑", "夲", "烎"],
    }
}

impl Typist {
    /// The page over the rare characters file's [file]; none where the levels do not read: the feature is off.
    pub fn rare_page(&self, file: &str) -> Result<Option<RarePage>, String> {
        let Some(grid) = self.engine.rare_cells().map_err(|e| e.to_string())? else { return Ok(None) };
        let (f, r) = self.listener.source.open_region(LEVELS).map_err(|e| e.to_string())?;
        let mut levels = vec![0; r.length as usize];
        read_exact_at(&f, &mut levels, r.offset).map_err(|e| e.to_string())?;
        RarePage::new(grid, levels, file).map(Some)
    }
}

impl RarePage {
    fn new(grid: RareGrid, levels: Vec<u8>, file: &str) -> Result<RarePage, String> {
        CharLevels::open(&levels, true).map_err(|e| e.to_string())?;
        let others: Vec<&str> = ORDER
            .into_iter()
            .flat_map(picked)
            .filter(|p| p.chars().next().is_some_and(|c| grid.index_of(c as i32) < 0))
            .collect();
        Ok(RarePage {
            sorted: grid.sorted(),
            undrawn: vec![false; grid.size() + others.len()],
            others,
            grid,
            levels,
            edits: RareEdits::new(RareChoice::parse(file)),
            last: None,
        })
    }

    fn levels(&self) -> Result<CharLevels<'_>, String> {
        CharLevels::reopen(&self.levels).map_err(|e| e.to_string())
    }

    fn cells(&self, level: Level) -> &[usize] {
        self.sorted.iter().find(|(l, _)| *l == level).map_or(&[], |(_, cells)| cells)
    }

    pub fn on(&self) -> bool {
        self.edits.choice().on
    }

    /// A later version's file: shown as off, nothing may change.
    pub fn newer(&self) -> bool {
        self.edits.choice().newer
    }

    /// 「已屏蔽 N 个字」.
    pub fn held_count(&self) -> usize {
        self.edits.held_count(&self.grid)
    }

    pub fn can_undo(&self) -> bool {
        self.last.is_some()
    }

    /// Changes not saved yet.
    pub fn changes(&self) -> usize {
        self.edits.changes().len()
    }

    /// In the page's order.
    pub fn groups(&self) -> Vec<Group> {
        let held = self.edits.held_in(&self.grid);
        let group = |level: Level| {
            let cells = self.cells(level);
            Group {
                level,
                total: cells.len(),
                held: held[level.ordinal()],
                unread: Level::GRID.iter().position(|&l| l == level).map_or(0, |g| self.grid.unread[g] as usize),
                undrawn: cells.iter().filter(|&&i| self.undrawn[i]).count(),
            }
        };
        ORDER.map(group).into()
    }

    /// How many cells there are.
    pub fn size(&self) -> usize {
        self.grid.size()
    }

    /// Every cell's character, then the samples that are no cell, for the platform to say which its fonts lack
    /// ([set_undrawn](Self::set_undrawn)).
    pub fn chars(&self) -> Vec<String> {
        self.grid.chars.iter().map(|&cp| text(cp)).chain(self.others.iter().map(|c| c.to_string())).collect()
    }

    /// Those of [chars](Self::chars) the phone cannot draw: left out of their group's rows and samples, and counted.
    pub fn set_undrawn(&mut self, cells: &[usize]) {
        self.undrawn.fill(false);
        for &i in cells {
            if let Some(u) = self.undrawn.get_mut(i) {
                *u = true;
            }
        }
    }

    /// `RareSamples.of`: the picked ones drawn; too few, the rest spread evenly over the group's.
    pub fn samples(&self, level: Level) -> Vec<String> {
        let drawn: Vec<String> =
            self.cells(level).iter().filter(|&&i| !self.undrawn[i]).map(|&i| text(self.grid.chars[i])).collect();
        let other = |p: &String| self.others.iter().position(|o| o == p);
        let draws = |p: &String| other(p).map_or_else(|| drawn.contains(p), |k| !self.undrawn[self.grid.size() + k]);
        let mut out: Vec<String> = picked(level).map(String::from).into_iter().filter(draws).collect();
        let pool: Vec<&String> = drawn.iter().filter(|c| !out.contains(c)).collect();
        let take = (SAMPLES - out.len()).min(pool.len());
        let more: Vec<String> = (0..take).map(|k| pool[k * pool.len() / take].clone()).collect();
        out.extend(more);
        out
    }

    fn lettered(&self, cells: &[usize], rows: &mut Vec<Row>) {
        let mut last = None;
        for &i in cells {
            let letter = self.grid.spelling(i).as_bytes()[0];
            if last.replace(letter) != Some(letter) {
                rows.push(Row::Letter(letter));
            }
            rows.push(Row::Cell(i));
        }
    }

    /// A group's list: the cells the phone draws under their first letters.
    pub fn rows(&self, level: Level) -> Vec<Row> {
        let drawn: Vec<usize> = self.cells(level).iter().copied().filter(|&i| !self.undrawn[i]).collect();
        let mut rows = Vec::new();
        self.lettered(&drawn, &mut rows);
        rows
    }

    /// No rows: nothing asked, or nothing read so.
    pub fn search(&self, query: &str) -> Result<Search, String> {
        Ok(match RareEdits::search(query, &self.grid, &self.levels()?, &self.sorted) {
            Found::Common(cp) => Search::Common(text(cp)),
            Found::NotOurs(cp) => Search::NotOurs(text(cp)),
            Found::NoCell(cp, level) => Search::NoCell(text(cp), level),
            Found::Cells(cells) => {
                let mut rows = Vec::new();
                for level in ORDER {
                    let of: Vec<usize> = cells.iter().copied().filter(|&i| self.grid.level(i) == level).collect();
                    if !of.is_empty() {
                        rows.push(Row::Head(level, of.len()));
                        self.lettered(&of, &mut rows);
                    }
                }
                Search::Rows(rows)
            }
        })
    }

    /// The cell's character and its readings.
    pub fn cell(&self, i: usize) -> Option<(String, Vec<String>)> {
        let readings = || self.grid.readings(i).iter().map(|r| r.pinyin()).collect();
        (i < self.grid.size()).then(|| (text(self.grid.chars[i]), readings()))
    }

    pub fn held(&self, i: usize) -> bool {
        i < self.grid.size() && self.edits.held(&self.grid, i)
    }

    /// `RareChars.heldIn`: the characters of [text] held, each once.
    pub fn held_in(&self, text: &str) -> Result<Vec<String>, String> {
        let levels = CharLevels::reopen(&self.levels).map_err(|e| e.to_string())?;
        let choice = self.edits.choice();
        let mut out: Vec<String> = Vec::new();
        for c in text.chars().filter(|&c| choice.on && !choice.newer && choice.holds(c as i32, levels.of(c as i32))) {
            if !out.contains(&c.to_string()) {
                out.push(c.to_string());
            }
        }
        Ok(out)
    }

    fn step(&mut self, changes: Vec<Change>) -> Result<(), String> {
        let levels = CharLevels::reopen(&self.levels).map_err(|e| e.to_string())?;
        self.last = Some(self.edits.apply(changes, &levels)?);
        Ok(())
    }

    /// Not a step of its own: ↶ would turn it back with the step before.
    pub fn set_on(&mut self, on: bool) -> Result<(), String> {
        self.step(vec![Change::On(on)])?;
        self.last = None;
        Ok(())
    }

    /// One step for them all.
    pub fn set(&mut self, cells: &[usize], held: bool) -> Result<(), String> {
        let chars = cells.iter().filter_map(|&i| self.grid.chars.get(i));
        self.step(chars.map(|&cp| Change::One(cp, held)).collect())
    }

    /// 放行 on a word page (`RareCharsManager.allow`): [chars] let through.
    pub fn allow(&mut self, chars: &[String]) -> Result<(), String> {
        self.step(chars.iter().filter_map(|c| c.chars().next()).map(|c| Change::One(c as i32, false)).collect())
    }

    /// A group's box pressed: held whole, or let through where it was.
    pub fn check_group(&mut self, level: Level) -> Result<(), String> {
        let held = self.edits.held_in(&self.grid)[level.ordinal()];
        // `RareEdits.box`: an empty group is none held, not all
        let all = held > 0 && held == self.cells(level).len();
        self.step(vec![Change::Group(level, !all)])
    }

    /// 恢复默认.
    pub fn reset(&mut self) -> Result<(), String> {
        self.step(vec![Change::Reset])
    }

    /// The last step taken back; false where there is none.
    pub fn undo(&mut self) -> bool {
        self.last.take().is_some_and(|u| self.edits.undo(u))
    }

    /// `RareCharsManager.update`: the changes not saved laid over [file], the file as it is now. An error for a later
    /// version's, not to be written over. No undo past it, as of a step on its way to the file.
    pub fn updated(&mut self, file: &str) -> Result<String, String> {
        self.last = None;
        Ok(RareChoice::parse(file).with(self.edits.changes(), &self.levels()?)?.format())
    }

    /// The first [sent] changes are in [file], as it was written; no undo past it.
    pub fn saved(&mut self, file: &str, sent: usize) -> Result<(), String> {
        self.last = None;
        let levels = CharLevels::reopen(&self.levels).map_err(|e| e.to_string())?;
        self.edits.saved(&RareChoice::parse(file), sent, &levels)
    }
}
