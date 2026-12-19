// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Where Android's views put the candidates (parity/bar/candidate-frames.txt, the app's CandidateFramesParityTest), from
//! the widths it measured.

use std::collections::HashMap;

use youmo_board::bar_layout::{Bar, List, Row, Span, WordWidths};
use youmo_board::expanded_layout::{Grid, list_width};
use youmo_engine::reading::ReadingStyle;

/// A platform's own way to a bar's row.
pub type RowOf = fn(&Bar, &List, &Measured) -> Row;

struct Word {
    text: Vec<u16>,
    line: f32,
    aside: f32,
    whole: f32,
    /// By where it is cut: the start alone, the line then.
    cuts: HashMap<usize, (f32, f32)>,
}

impl Word {
    fn of(f: &[&str]) -> Word {
        let cut = |c: &str| {
            let p: Vec<&str> = c.split(':').collect();
            (num(p[0]), (num(p[1]), num(p[2])))
        };
        Word {
            text: f[1].encode_utf16().collect(),
            line: num(f[2]),
            aside: num(f[3]),
            whole: num(f[4]),
            cuts: f[5].split_whitespace().map(cut).collect(),
        }
    }
}

pub struct Measured {
    words: Vec<Word>,
    ellipsis: f32,
}

impl WordWidths for Measured {
    fn line(&self, word: usize, cut: Option<usize>) -> f32 {
        cut.map_or(self.words[word].line, |c| self.words[word].cuts[&c].1)
    }

    fn start(&self, word: usize, end: usize) -> f32 {
        let w = &self.words[word];
        if end == w.text.len() { w.whole } else { w.cuts[&end].0 }
    }

    fn aside(&self, word: usize) -> f32 {
        self.words[word].aside
    }

    fn ellipsis(&self) -> f32 {
        self.ellipsis
    }
}

fn num<T: std::str::FromStr>(s: &str) -> T {
    s.parse().unwrap_or_else(|_| panic!("no number: {s}"))
}

fn opt<T>(s: &str, of: impl Fn(&str) -> T) -> Option<T> {
    (s != "-").then(|| of(s))
}

fn said(s: Option<Span>) -> String {
    s.map_or("-".into(), |(l, r)| format!("{l},{r}"))
}

fn bar(f: &[&str]) -> Bar {
    Bar {
        width: num(f[1]),
        density: num(f[2]),
        text_sp: num(f[3]),
        reading: match f[4] {
            "OFF" => ReadingStyle::Off,
            "PINYIN" => ReadingStyle::Pinyin,
            "ZHUYIN" => ReadingStyle::Zhuyin,
            other => panic!("{other}"),
        },
        height_percent: num(f[5]),
        padding: opt(f[6], |p| p.split_once(',').map(|(l, r)| (num(l), num(r))).unwrap()),
        gap_dp: num(f[7]),
        predicting: f[8] == "1",
        handwriting: f[9] == "1",
        pet: (num(f[10]), num(f[11])),
        // after the ellipsis's width, where capped
        most: f.get(13).map_or(0, |m| num(m)),
    }
}

fn row(bar: &Bar, list: &[String], measured: &Measured, lay: RowOf) -> String {
    let words: Vec<&[u16]> = measured.words.iter().map(|w| w.text.as_slice()).collect();
    let list = List {
        words: &words,
        total: num(&list[1]),
        lead: usize::try_from(num::<i32>(&list[2])).ok(),
        slots_of: opt(&list[3], num),
    };
    let row = lay(bar, &list, measured);
    assert_eq!(row.more, row.cells.len() < list.total);
    let cell = |c: &youmo_board::bar_layout::Cell| {
        format!("{},{},{}", said(Some(c.cell)), said(Some(c.text)), c.cut.map_or("-".into(), |c| c.to_string()))
    };
    row.cells.iter().map(cell).collect::<Vec<_>>().join(" ")
}

// the cells Android showed, those whole in view first
fn shown(grid: &Grid, scrolled: i32, height: i32) -> String {
    let (first, last) = grid.whole(scrolled, height).unwrap();
    assert_eq!(grid.pages(scrolled, height), (first > 0, last + 1 < grid.cells.len()));
    let cells = grid.cells.iter().enumerate().filter_map(|(i, c)| {
        let top = c.row as i32 * grid.row_height - scrolled;
        (top + grid.row_height > 0 && top < height)
            .then(|| format!(" {i},{},{top},{},{}", c.span.0, c.span.1, top + grid.row_height))
    });
    format!("{first},{last}{}", cells.collect::<String>())
}

/// The script's lines echoed, each question (`=row`) with its answer.
pub fn frames(lines: &[&str], lay: RowOf) -> Vec<String> {
    let (mut now, mut list, mut grid_of) = (None, Vec::new(), Vec::new());
    let mut measured = Measured { words: Vec::new(), ellipsis: 0.0 };
    let mut answer = |line: &str| {
        let f: Vec<&str> = line.split('\t').collect();
        let made = match f[0] {
            "bar" => {
                now = Some(bar(&f));
                measured = Measured { words: Vec::new(), ellipsis: num(f[12]) };
                return line.to_string();
            }
            "list" => {
                list = line.split('\t').map(String::from).collect::<Vec<_>>();
                return line.to_string();
            }
            "word" => {
                measured.words.push(Word::of(&f));
                return line.to_string();
            }
            "grid" => {
                grid_of = line.split('\t').map(String::from).collect::<Vec<_>>();
                return line.to_string();
            }
            "=room" => {
                let r = now.unwrap().room();
                vec![
                    r.height.to_string(),
                    said(Some(r.words)),
                    said(r.close),
                    said(r.handwriting),
                    said(Some(r.expand)),
                ]
            }
            "=row" => vec![row(&now.unwrap(), &list, &measured, lay)],
            "=grid" => {
                let width = list_width(num(&grid_of[1]));
                let ems: Vec<f32> = grid_of[4].split(' ').map(num).collect();
                let grid = Grid::of(&now.unwrap(), width, num(&grid_of[3]), &ems);
                let height = num(&grid_of[2]);
                vec![width.to_string(), shown(&grid, 0, height), shown(&grid, (grid.height() - height).max(0), height)]
            }
            other => panic!("{other}"),
        };
        format!("{}\t{}", f[0], made.join("\t"))
    };
    lines.iter().map(|l| answer(l)).collect()
}
