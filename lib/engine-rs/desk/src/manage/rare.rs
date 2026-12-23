//! 生僻字屏蔽: the groups and their characters, a search, and each step written at once and taken back.

use super::{Done, Fail, Here, Manager, fail, text};
use crate::home::RARE_CHARS;
use serde_json::{Value as Json, json};
use youmo_typist::rare_chars::{Level, RarePage, Row, Search};

// of a search: as many as one looks through
const MOST: usize = 300;

fn name(level: Level) -> &'static str {
    match level {
        Level::L3 => "l3",
        Level::Trad => "trad",
        Level::Ext => "ext",
        _ => "out",
    }
}

fn level(ask: &Json) -> Result<Level, Fail> {
    let asked = text(ask, "level")?;
    Level::GRID.into_iter().find(|l| name(*l) == asked).ok_or_else(|| fail("asked"))
}

fn cell(page: &RarePage, i: usize) -> Option<Json> {
    let (char, readings) = page.cell(i)?;
    Some(json!({"i": i, "char": char, "readings": readings, "held": page.held(i)}))
}

fn page(at: &Here) -> Result<Option<RarePage>, Fail> {
    let typist = at.desk.as_ref().ok_or_else(|| fail("no_engine"))?.typist();
    Ok(typist.rare_page(&at.home.text(RARE_CHARS)?)?)
}

fn there(at: &Here) -> Result<RarePage, Fail> {
    page(at)?.ok_or_else(|| fail("rare.unavailable"))
}

impl Manager {
    pub(super) fn rare(&self, at: &Here) -> Done {
        let Some(page) = page(at)? else { return Ok(json!({"unavailable": true})) };
        let group = |g: &youmo_typist::rare_chars::Group| {
            json!({
                "level": name(g.level), "total": g.total, "held": g.held, "unread": g.unread,
                "samples": page.samples(g.level)
            })
        };
        Ok(json!({
            "on": page.on(), "newer": page.newer(), "held": page.held_count(), "undo": self.steps_back(at)?.is_some(),
            "groups": page.groups().iter().map(group).collect::<Vec<_>>()
        }))
    }

    /// The group's characters read from `letter`, or from the first there is.
    pub(super) fn rare_group(&self, at: &Here, ask: &Json) -> Done {
        let (page, level) = (there(at)?, level(ask)?);
        let mut letters: Vec<(String, Vec<Json>)> = Vec::new();
        for row in page.rows(level) {
            match row {
                Row::Letter(l) => letters.push((char::from(l).to_string(), Vec::new())),
                Row::Cell(i) => {
                    if let Some((_, cells)) = letters.last_mut() {
                        cells.extend(cell(&page, i));
                    }
                }
                Row::Head(..) => {}
            }
        }
        let names: Vec<String> = letters.iter().map(|(l, _)| l.clone()).collect();
        let at = letters.iter().position(|(l, _)| ask["letter"] == json!(l)).unwrap_or(0);
        let (letter, cells) = if letters.is_empty() { (String::new(), Vec::new()) } else { letters.swap_remove(at) };
        Ok(json!({"letters": names, "letter": letter, "cells": cells}))
    }

    pub(super) fn rare_search(&self, at: &Here, ask: &Json) -> Done {
        let page = there(at)?;
        Ok(match page.search(text(ask, "find")?)? {
            Search::Common(c) => json!({"is": "common", "char": c}),
            Search::NotOurs(c) => json!({"is": "not_ours", "char": c}),
            Search::NoCell(c, level) => json!({"is": "no_cell", "char": c, "level": name(level)}),
            Search::Rows(rows) => {
                let (mut groups, mut left): (Vec<(Json, Vec<Json>)>, usize) = (Vec::new(), MOST);
                for row in rows {
                    match row {
                        Row::Head(level, total) => {
                            groups.push((json!({"level": name(level), "total": total}), Vec::new()));
                        }
                        Row::Cell(i) if left > 0 => {
                            if let Some((_, cells)) = groups.last_mut() {
                                cells.extend(cell(&page, i));
                                left -= 1;
                            }
                        }
                        _ => {}
                    }
                }
                let group = |(mut head, cells): (Json, Vec<Json>)| {
                    head["cells"] = json!(cells);
                    head
                };
                json!({"is": "rows", "groups": groups.into_iter().map(group).collect::<Vec<_>>()})
            }
        })
    }

    /// One of `on`, `cells` with `held`, `level` (a group's box), `reset` and `undo`.
    pub(super) fn rare_set(&mut self, at: &mut Here, ask: &Json) -> Done {
        let before = at.home.text(RARE_CHARS)?;
        let (after, back) = if ask["undo"] == true {
            (self.steps_back(at)?.ok_or_else(|| fail("gone"))?, false)
        } else {
            let mut page = there(at)?;
            if page.newer() {
                return Err(fail("rare.newer"));
            }
            // the switch is no step: ↶ would turn it back with the step before
            let step = !ask["on"].is_boolean();
            if let Some(on) = ask["on"].as_bool() {
                page.set_on(on)?;
            } else if ask["reset"] == true {
                page.reset()?;
            } else if ask["level"].is_string() {
                page.check_group(level(ask)?)?;
            } else {
                let cells: Option<Vec<usize>> = ask["cells"].as_array().and_then(|all| {
                    let of = |c: &Json| {
                        let i = usize::try_from(c["i"].as_u64()?).ok()?;
                        // another pack's cells are in other places
                        page.cell(i).filter(|(char, _)| c["char"] == json!(char)).map(|_| i)
                    };
                    all.iter().map(of).collect()
                });
                page.set(&cells.ok_or_else(|| fail("gone"))?, ask["held"] == true)?;
            }
            (page.updated(&before)?, step)
        };
        at.home.put_text(RARE_CHARS, &after)?;
        self.rare_step = back.then_some((before, after));
        at.added()?;
        self.rare(at)
    }

    // the file as it was before the last step; none where it is no longer what that step wrote
    fn steps_back(&self, at: &Here) -> Result<Option<String>, Fail> {
        let now = at.home.text(RARE_CHARS)?;
        Ok(self.rare_step.as_ref().filter(|(_, after)| *after == now).map(|(before, _)| before.clone()))
    }
}
