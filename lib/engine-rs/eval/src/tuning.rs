// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `tune`: the penalties of 模糊音, typos and slipped keys chosen on the tune half, reported on the held-out one.

use crate::args::Options;
use crate::engine::{self, Data, dealt};
use crate::pinyin::{Setup, with_run};
use crate::sets::{self, HALVES, Sample, of_half};
use crate::{Result, read};
use youmo_engine::lattice::Penalties;
use youmo_engine::pinyin::{Fuzzy, PinyinSegmenter};
use youmo_engine::session::Keys;

const GRID: [f32; 7] = [-0.5, -1.0, -1.5, -2.0, -2.5, -3.0, -4.0];
const KEY_GRID: [f32; 8] = [0.0, -0.5, -1.0, -1.5, -2.0, -3.0, -4.0, -6.0];
const COLUMNS: [&str; 4] = ["clean", "clean+fuzzy", "fuzzy", "typo"];
const KEY_COLUMNS: [&str; 2] = ["clean", "key"];
/// Half a point of mean top1, about a sample and a half of each run on a half: what a point must beat the default by.
const MARGIN: f64 = 0.005;

#[derive(Clone, Copy)]
enum Typed {
    Plain,
    Fuzzy,
    Slips,
}

/// Samples and how they are typed.
type Runs<'s> = Vec<(Vec<&'s Sample>, Typed)>;

struct Point {
    penalties: Penalties,
    /// Top1 of each run; None of one with no samples, which does not count.
    rates: Vec<Option<f64>>,
}

impl Point {
    fn mean(&self) -> Option<f64> {
        let some: Vec<f64> = self.rates.iter().flatten().copied().collect();
        (!some.is_empty()).then(|| some.iter().sum::<f64>() / some.len() as f64)
    }

    fn rate(&self, run: usize) -> f64 {
        self.rates[run].unwrap_or(0.0)
    }

    fn row(&self, label: &str) -> String {
        let all = self.rates.iter().copied().chain([self.mean()]);
        let cells = all.map(|r| r.map_or(format!("{:>17}", "-"), |r| format!("{:>16.1}%", r * 100.0)));
        format!("{label:<30}{}", cells.collect::<String>())
    }
}

fn header(label: &str, runs: &Runs, columns: &[&str]) -> String {
    let cells = columns.iter().zip(runs).map(|(c, r)| format!("{c}/{}", r.0.len())).chain(["mean".into()]);
    format!("{label:<30}{}", cells.map(|c| format!("{c:>17}")).collect::<String>())
}

fn keys(typed: Typed) -> Keys<'static> {
    Keys::Plain(Box::new(match typed {
        Typed::Plain => PinyinSegmenter::new(),
        Typed::Fuzzy => PinyinSegmenter::with(&Fuzzy::ALL, true, false),
        Typed::Slips => PinyinSegmenter::with(&[], true, true),
    }))
}

fn point(data: Data, runs: &Runs, penalties: Penalties) -> Result<Point> {
    let rate = |(samples, typed): &(Vec<&Sample>, Typed)| {
        let setup = Setup { penalties, ..Setup::default() };
        let hits = with_run(data, &keys(*typed), None, &setup, |run| {
            samples.iter().filter(|s| run.candidates(&s.input).first() == Some(&s.expected)).count()
        })?;
        Ok((!samples.is_empty()).then(|| hits as f64 / samples.len() as f64))
    };
    Ok(Point { penalties, rates: runs.iter().map(rate).collect::<Result<_>>()? })
}

/// Of [points], the one reading most slips right while keeping clean input within [MARGIN] of [off].
fn choose_keys(points: Vec<Point>, off: &Point) -> Option<Point> {
    let order = |a: &Point, b: &Point| {
        let by = b.rate(1).total_cmp(&a.rate(1)).then(b.rate(0).total_cmp(&a.rate(0)));
        by.then(a.penalties.neighbour.total_cmp(&b.penalties.neighbour))
    };
    points.into_iter().filter(|p| p.rate(0) >= off.rate(0) - MARGIN).min_by(order)
}

/// `tune <pinyin.data> <set.tsv> <slip-set.tsv>`.
pub fn command(operands: &[String], o: &Options) -> Result<i32> {
    let path = &operands[0];
    let (clean, slips) = (sets::parse(&read(&operands[1])?)?, sets::parse(&read(&operands[2])?)?);
    let threads = o.threads()?;
    let of = |samples: &[Sample], half| of_half(samples.to_vec(), Some(half));
    let [tune, held_out] = HALVES.map(|h| (of(&clean, h), of(&slips, h)));
    fn tagged<'s>(slips: &'s [Sample], kind: &str) -> Vec<&'s Sample> {
        slips.iter().filter(|s| s.tag.starts_with(kind)).collect()
    }
    fn both(half: &(Vec<Sample>, Vec<Sample>)) -> Runs<'_> {
        let clean: Vec<&Sample> = half.0.iter().collect();
        let (fuzzy, typos) = (tagged(&half.1, "fuzzy"), tagged(&half.1, "typo"));
        vec![(clean.clone(), Typed::Plain), (clean, Typed::Fuzzy), (fuzzy, Typed::Fuzzy), (typos, Typed::Plain)]
    }
    fn keyed(half: &(Vec<Sample>, Vec<Sample>), typed: Typed) -> Runs<'_> {
        let slipped = half.1.iter().filter(|s| s.tag == "key").collect();
        vec![(half.0.iter().collect(), typed), (slipped, typed)]
    }
    let search = |runs: &Runs, grid: Vec<Penalties>| {
        dealt(&grid, threads, |hand| {
            let data = engine::data(path)?;
            hand.into_iter().map(|p| point(data, runs, *p)).collect()
        })
    };

    let data = engine::data(path)?;
    let base = Penalties::default();
    let label = |p: &Penalties| format!("{:?} {:?}", p.fuzzy, p.typo);
    let runs = both(&tune);
    let default = point(data, &runs, base)?;
    let grid = GRID.iter().flat_map(|&fuzzy| GRID.map(|typo| Penalties { fuzzy, typo, ..base })).collect();
    // best first, ties in the grid's order
    let mut points: Vec<Point> = search(&runs, grid)?;
    points.sort_by(|a, b| b.mean().unwrap_or(-1.0).total_cmp(&a.mean().unwrap_or(-1.0)));
    println!("{}", header("fuzzy typo (tune)", &runs, &COLUMNS));
    points.iter().for_each(|p| println!("{}", p.row(&label(&p.penalties))));
    let best = points.first().filter(|p| p.mean().unwrap_or(0.0) - default.mean().unwrap_or(0.0) > MARGIN);
    let chosen = best.map_or(base, |p| p.penalties);
    let runs = both(&held_out);
    println!("{}", header("held-out", &runs, &COLUMNS));
    println!("{}", point(data, &runs, base)?.row("default"));
    println!("{}", point(data, &runs, chosen)?.row(&format!("chosen {}", label(&chosen))));

    // the neighbour penalty is on top of a slip's own place cost; each row says both
    let fixed = youmo_engine::pinyin::SLIP.fixed;
    let slip = |p: &Penalties| format!("{:?} ({:?} a slip)", p.neighbour, fixed + p.neighbour);
    let off = point(data, &keyed(&tune, Typed::Plain), base)?;
    println!("{}", header("neighbour (tune)", &keyed(&tune, Typed::Plain), &KEY_COLUMNS));
    println!("{}", off.row("off"));
    let grid = KEY_GRID.map(|neighbour| Penalties { neighbour, ..base }).to_vec();
    let points = search(&keyed(&tune, Typed::Slips), grid)?;
    points.iter().for_each(|p| println!("{}", p.row(&slip(&p.penalties))));
    let runs = keyed(&held_out, Typed::Slips);
    println!("{}", header("held-out", &runs, &KEY_COLUMNS));
    println!("{}", point(data, &keyed(&held_out, Typed::Plain), base)?.row("off"));
    println!("{}", point(data, &runs, base)?.row(&format!("default {}", slip(&base))));
    match choose_keys(points, &off) {
        None => println!("chosen: none keeps clean input"),
        Some(p) => println!("{}", point(data, &runs, p.penalties)?.row(&format!("chosen {}", slip(&p.penalties)))),
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slip_penalty_chosen_keeps_clean_input() {
        let point = |neighbour, clean, key| Point {
            penalties: Penalties { neighbour, ..Penalties::default() },
            rates: vec![Some(clean), Some(key)],
        };
        let off = point(0.0, 0.9, 0.1);
        let chosen = |points| choose_keys(points, &off).map(|p| p.penalties.neighbour);
        assert_eq!(chosen(vec![point(0.0, 0.8, 0.9), point(-1.0, 0.896, 0.7), point(-2.0, 0.9, 0.7)]), Some(-2.0));
        assert_eq!(chosen(vec![point(-1.0, 0.9, 0.7), point(-2.0, 0.9, 0.7)]), Some(-2.0));
        assert_eq!(chosen(vec![point(0.0, 0.8, 0.9)]), None);
    }
}
