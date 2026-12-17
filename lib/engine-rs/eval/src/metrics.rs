// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! How right a run is: scores a group, and which samples changed against a baseline.

use crate::sets::{RunResult, Sample, grouped, half, of_half};
use std::collections::{HashMap, HashSet};
use youmo_engine::user::source_text::java_double_string;

pub const ALL: &str = "all";

/// Scores for one group of samples (a tag, or everything). Rates are 0..1.
#[derive(Clone, Debug, PartialEq)]
pub struct Score {
    pub group: String,
    pub samples: usize,
    /// Samples the run has no result for: misses everywhere.
    pub missing: usize,
    pub top1: f64,
    /// 1 - (character edit distance of the first candidate / expected length), pooled.
    pub chars: f64,
    pub top3: f64,
    pub top5: f64,
    /// The keystrokes' p50, p95 and p99.
    pub micros: [Option<i64>; 3],
}

type Matched<'r> = (Sample, Option<&'r RunResult>);

/// One score per tag of the samples of [of], then all's; results matched to samples by input, in order.
pub fn score(samples: &[Sample], results: &[RunResult], of: Option<&str>) -> Vec<Score> {
    let matched = matched(samples, results, of);
    let mut groups = grouped(matched.clone(), |m| m.0.tag.clone());
    groups.push((ALL.into(), matched));
    groups.into_iter().map(|(group, members)| score_group(group, &members)).collect()
}

/// The samples of [of] with their results: a run over all is matched over all before the half is taken.
fn matched<'r>(samples: &[Sample], results: &'r [RunResult], of: Option<&str>) -> Vec<Matched<'r>> {
    let selected = of_half(samples.to_vec(), of);
    let Some(name) = of.filter(|_| over_all(samples, &selected, results)) else { return matching(selected, results) };
    matching(samples.to_vec(), results).into_iter().filter(|m| half(&m.0) == name).collect()
}

/// Whether [results] are of a run over all [samples]: for some input, more results than [selected] has samples typing it.
fn over_all(samples: &[Sample], selected: &[Sample], results: &[RunResult]) -> bool {
    let inputs: HashSet<&str> = samples.iter().map(|s| s.input.as_str()).collect();
    fn counts<'a>(of: impl Iterator<Item = &'a String>) -> HashMap<&'a str, usize> {
        let mut n = HashMap::new();
        of.for_each(|i| *n.entry(i.as_str()).or_insert(0) += 1);
        n
    }
    let held = counts(selected.iter().map(|s| &s.input));
    counts(results.iter().map(|r| &r.input)).iter().any(|(i, n)| inputs.contains(i) && n > held.get(i).unwrap_or(&0))
}

fn matching(samples: Vec<Sample>, results: &[RunResult]) -> Vec<Matched<'_>> {
    let mut by_input: HashMap<&str, std::collections::VecDeque<&RunResult>> = HashMap::new();
    results.iter().for_each(|r| by_input.entry(&r.input).or_default().push_back(r));
    let next = |s: Sample| {
        let r = by_input.get_mut(s.input.as_str()).and_then(|q| q.pop_front());
        (s, r)
    };
    samples.into_iter().map(next).collect()
}

fn score_group(group: String, samples: &[Matched]) -> Score {
    let (mut missing, mut top1, mut top3, mut top5, mut errors, mut chars) = (0, 0, 0, 0, 0, 0);
    let mut micros = Vec::new();
    for (sample, result) in samples {
        let none = RunResult::default();
        missing += result.is_none() as usize;
        let result = result.unwrap_or(&none);
        let rank = result.candidates.iter().position(|c| *c == sample.expected).unwrap_or(usize::MAX);
        top1 += (rank == 0) as usize;
        top3 += (rank < 3) as usize;
        top5 += (rank < 5) as usize;
        let expected: Vec<char> = sample.expected.chars().collect();
        let first: Vec<char> = result.candidates.first().map(|c| c.chars().collect()).unwrap_or_default();
        chars += expected.len();
        errors += edit_distance(&first, &expected).min(expected.len());
        micros.extend_from_slice(&result.micros);
    }
    micros.sort_unstable();
    let rate = |n: usize| n as f64 / samples.len() as f64;
    Score {
        group,
        samples: samples.len(),
        missing,
        top1: rate(top1),
        chars: 1.0 - errors as f64 / chars as f64,
        top3: rate(top3),
        top5: rate(top5),
        micros: [50, 95, 99].map(|p| percentile(&micros, p)),
    }
}

/// Nearest-rank percentile of an ascending list; None when there is nothing to rank.
pub fn percentile(sorted: &[i64], p: usize) -> Option<i64> {
    let rank = (p as f64 / 100.0 * sorted.len() as f64).ceil() as usize;
    sorted.get(rank.max(1) - 1).copied()
}

/// [n] of [of] in percent to [places], `-` of none.
pub fn percent(n: usize, of: usize, places: usize) -> String {
    if of == 0 { "-".into() } else { format!("{:.places$}%", 100.0 * n as f64 / of as f64) }
}

pub fn edit_distance(a: &[char], b: &[char]) -> usize {
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut current = vec![i + 1];
        for (j, y) in b.iter().enumerate() {
            current.push((previous[j] + (x != y) as usize).min(previous[j + 1] + 1).min(current[j] + 1));
        }
        previous = current;
    }
    previous[b.len()]
}

/// Of a group's [samples], how many a run has first that its baseline had not ([won]), and the reverse.
#[derive(Clone, Debug, PartialEq)]
pub struct Flips {
    pub group: String,
    pub samples: usize,
    pub won: usize,
    pub lost: usize,
}

impl Flips {
    /// Two-sided exact sign test over the samples that changed: how likely a split this uneven is by chance.
    pub fn p(&self) -> f64 {
        let n = (self.won + self.lost) as f64;
        if n == 0.0 {
            return 1.0;
        }
        // log of n choose k, summed over the tail, halves each
        let (mut choose, mut tail) = (0.0, 0.0);
        for k in 0..=self.won.min(self.lost) {
            if k > 0 {
                choose += (n - k as f64 + 1.0).ln() - (k as f64).ln();
            }
            tail += (choose - n * 2f64.ln()).exp();
        }
        (2.0 * tail).min(1.0)
    }
}

/// Two runs compared sample by sample (McNemar's test), per group: on a few hundred samples a point is often chance.
pub fn flips(samples: &[Sample], results: &[RunResult], baseline: &[RunResult], of: Option<&str>) -> Vec<Flips> {
    let first = |r: &RunResult, s: &Sample| r.candidates.first() == Some(&s.expected);
    // a sample one run lacks is no flip either way, or it could hide a real loss
    let changed: Vec<(String, bool, bool)> = matched(samples, results, of)
        .into_iter()
        .zip(matched(samples, baseline, of))
        .filter_map(|((s, now), (_, before))| Some((s.tag.clone(), first(now?, &s), first(before?, &s))))
        .collect();
    let mut groups = grouped(changed.clone(), |c| c.0.clone());
    groups.push((ALL.into(), changed));
    let flips = |(group, m): (String, Vec<(String, bool, bool)>)| Flips {
        group,
        samples: m.len(),
        won: m.iter().filter(|c| c.1 && !c.2).count(),
        lost: m.iter().filter(|c| !c.1 && c.2).count(),
    };
    groups.into_iter().map(flips).collect()
}

/// [scores] as a fixed-width table, optionally against a baseline run of the same set.
pub fn table(scores: &[Score], baseline: Option<&[Score]>) -> String {
    let rows = scores.iter().map(|s| {
        let b = baseline.and_then(|b| b.iter().find(|b| b.group == s.group));
        // `62.5%`, or `62.5% (+3.1)` in percentage points
        let rate = |of: fn(&Score) -> f64| {
            let delta = b.map(|b| format!(" ({:+.1})", (of(s) - of(b)) * 100.0)).unwrap_or_default();
            format!("{:.1}%{delta}", of(s) * 100.0)
        };
        let mut row = vec![s.group.clone(), s.samples.to_string(), s.missing.to_string()];
        row.extend([rate(|s| s.top1), rate(|s| s.chars), rate(|s| s.top3), rate(|s| s.top5)]);
        row.extend(s.micros.map(|m| m.map_or("-".into(), |m| format!("{:.1}", m as f64 / 1000.0))));
        row
    });
    render(&["group", "n", "miss", "top1", "char", "top3", "top5", "p50 ms", "p95 ms", "p99 ms"], rows.collect())
}

/// The samples a run has first that its baseline had not and the reverse, with `p` unrounded, as a gate compares it.
pub fn flips_table(flips: &[Flips]) -> String {
    let row = |f: &Flips| {
        vec![f.group.clone(), f.samples.to_string(), f.won.to_string(), f.lost.to_string(), java_double_string(f.p())]
    };
    render(&["group", "n", "won", "lost", "p"], flips.iter().map(row).collect())
}

fn render(header: &[&str], rows: Vec<Vec<String>>) -> String {
    let mut all = vec![header.iter().map(|h| h.to_string()).collect::<Vec<_>>()];
    all.extend(rows);
    let width = |col: usize| all.iter().map(|r| r[col].chars().count()).max().unwrap_or(0);
    let widths: Vec<usize> = (0..header.len()).map(width).collect();
    let line = |row: &Vec<String>| {
        let cells = row.iter().zip(&widths).enumerate();
        let cells: Vec<String> =
            cells.map(|(col, (c, w))| if col == 0 { format!("{c:<w$}") } else { format!("{c:>w$}") }).collect();
        cells.join("  ").trim_end().to_string()
    };
    all.iter().map(line).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(input: &str, expected: &str, tag: &str) -> Sample {
        Sample { input: input.into(), expected: expected.into(), tag: tag.into(), ..Sample::default() }
    }

    fn result(input: &str, candidates: &str, micros: &[i64]) -> RunResult {
        let candidates = candidates.split_whitespace().map(Into::into).collect();
        RunResult { input: input.into(), candidates, micros: micros.to_vec() }
    }

    #[test]
    fn scores_are_a_tags_and_alls_a_missing_result_a_miss() {
        let set =
            [sample("a", "你好", "x"), sample("a", "拟好", "x"), sample("b", "银行", "y"), sample("c", "好", "y")];
        // the second `a` is the second sample typing it
        let run = [
            result("a", "你好 拟好", &[1000, 3000]),
            result("a", "你好 尼好 拟 拟好", &[]),
            result("b", "银杏 银行", &[2000]),
        ];
        let scores = score(&set, &run, None);
        let said: Vec<_> =
            scores.iter().map(|s| (s.group.as_str(), s.samples, s.missing, s.top1, s.top3, s.top5)).collect();
        assert_eq!(said, [("x", 2, 0, 0.5, 0.5, 1.0), ("y", 2, 1, 0.0, 0.5, 0.5), ("all", 4, 1, 0.25, 0.5, 0.75)]);
        // 拟 for 你, 杏 for 行, and 好 not there
        assert_eq!(scores[2].chars, 1.0 - 3.0 / 7.0);
        assert_eq!(scores[2].micros, [Some(2000), Some(3000), Some(3000)]);
        assert_eq!(
            table(&scores[2..], Some(&scores[..1])).lines().last().unwrap(),
            "all    4     1  25.0%  57.1%  50.0%  75.0%     2.0     3.0     3.0"
        );
        let same = table(&scores[2..], Some(&scores));
        assert!(same.contains("25.0% (+0.0)"), "{same}");
    }

    #[test]
    fn a_half_of_a_run_over_all_is_matched_over_all() {
        let set: Vec<Sample> = "一 二 三 四 五 六 七 八".split(' ').map(|e| sample("same", e, "t")).collect();
        let run: Vec<RunResult> = set.iter().map(|s| result("same", &s.expected, &[])).collect();
        let held = of_half(set.clone(), Some("held-out"));
        assert!(!held.is_empty() && held.len() < set.len());
        let top1 = |run: &[RunResult]| score(&set, run, Some("held-out")).pop().map(|s| (s.samples, s.top1)).unwrap();
        assert_eq!(top1(&run), (held.len(), 1.0));
        let of_held: Vec<RunResult> = held.iter().map(|s| result("same", &s.expected, &[])).collect();
        assert_eq!(top1(&of_held), (held.len(), 1.0));
    }

    #[test]
    fn flips_are_counted_where_both_runs_have_the_sample() {
        let set = [sample("a", "啊", "t"), sample("b", "吧", "t"), sample("c", "从", "t")];
        let now = [result("a", "啊", &[]), result("b", "不", &[]), result("c", "从", &[])];
        let before = [result("a", "阿", &[]), result("b", "吧", &[])];
        let f = flips(&set, &now, &before, None);
        assert_eq!((f[0].samples, f[0].won, f[0].lost, f[0].p()), (2, 1, 1, 1.0));
        // ten to none: 2 · 2⁻¹⁰
        let ten = Flips { group: "t".into(), samples: 10, won: 10, lost: 0 };
        assert!((ten.p() - 0.001953125).abs() < 1e-12);
        assert_eq!(Flips { won: 0, ..ten }.p(), 1.0);
    }

    #[test]
    fn percentiles_are_nearest_rank() {
        assert_eq!([0, 50, 99].map(|p| percentile(&[1, 2, 3, 4], p)), [Some(1), Some(2), Some(4)]);
        assert_eq!(percentile(&[], 50), None);
    }
}
