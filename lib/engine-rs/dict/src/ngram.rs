// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A backoff model's n-grams as the engine's `NgramModel` reads them, from an ARPA file.

use crate::container::{Writer, elias_fano, packed};
use crate::text::{Result, each_line, ensure};
use std::collections::{HashMap, HashSet};
use youmo_engine::data::ngram_sections as section;
use youmo_engine::user::source_text::{fields, is_separator, java_float};

/// Log-probabilities to one byte through a codebook of 256 contiguous bins, each decoding to its mean: equal-count
/// bins (as KenLM), then Lloyd rounds. Equal values share a code; code 0 is an exact 0 on request, as most backoffs are.
pub struct Quantizer {
    centers: [f32; LEVELS],
    bounds: Vec<f32>,
    exact_zero: bool,
}

const LEVELS: usize = 256;
const LLOYD_ROUNDS: usize = 100;

struct Histogram {
    values: Vec<f32>,
    counts: Vec<i64>,
}

impl Histogram {
    fn mean(&self, from: usize, to: usize) -> f64 {
        let (mut sum, mut n) = (0.0, 0);
        for i in from..to {
            sum += self.values[i] as f64 * self.counts[i] as f64;
            n += self.counts[i];
        }
        sum / n as f64
    }
}

impl Quantizer {
    pub fn new(values: &[f32], exact_zero: bool) -> Quantizer {
        let mut sorted: Vec<f32> = values.iter().copied().filter(|&v| !exact_zero || v != 0.0).collect();
        sorted.sort_unstable_by(f32::total_cmp);
        let mut h = Histogram { values: Vec::new(), counts: Vec::new() };
        for &v in &sorted {
            if h.values.last() == Some(&v) {
                *h.counts.last_mut().unwrap() += 1;
            } else {
                h.values.push(v);
                h.counts.push(1);
            }
        }
        let offset = usize::from(exact_zero);
        let bins = LEVELS - offset;
        let mut start = Self::equal_bins(&h, sorted.len() as i64, bins);
        if h.values.len() > bins {
            for _ in 0..LLOYD_ROUNDS {
                Self::refine(&h, &mut start, bins);
            }
        }
        let mut centers = [0f32; LEVELS];
        let mut bounds = vec![0f32; bins];
        for b in 0..bins {
            if start[b] < start[b + 1] {
                centers[b + offset] = h.mean(start[b], start[b + 1]) as f32;
                bounds[b] = h.values[start[b + 1] - 1];
            } else {
                // an empty bin is as the one before it, so it is never chosen and the bounds stay sorted
                centers[b + offset] = if b > 0 { centers[b + offset - 1] } else { 0.0 };
                bounds[b] = if b > 0 { bounds[b - 1] } else { f32::NEG_INFINITY };
            }
        }
        Quantizer { centers, bounds, exact_zero }
    }

    fn equal_bins(h: &Histogram, total: i64, bins: usize) -> Vec<usize> {
        let mut starts = vec![0];
        let (mut i, mut cumulative) = (0, 0);
        for b in 1..bins {
            let start = i;
            let target = total * b as i64 / bins as i64;
            // stops before a run that overshoots by more than leaving it out falls short: a common value has its own bin
            while i + bins < h.values.len() + b
                && (i == start || cumulative + h.counts[i] - target <= target - cumulative)
            {
                cumulative += h.counts[i];
                i += 1;
            }
            starts.push(i);
        }
        starts.push(h.values.len());
        starts
    }

    fn refine(h: &Histogram, start: &mut [usize], bins: usize) {
        let mut means = vec![0f64; bins];
        for b in 0..bins {
            means[b] =
                if start[b] < start[b + 1] { h.mean(start[b], start[b + 1]) } else { means[b.saturating_sub(1)] };
        }
        for b in 1..bins {
            let midpoint = (means[b - 1] + means[b]) / 2.0;
            let mut i = start[b - 1];
            while i < h.values.len() && h.values[i] as f64 <= midpoint {
                i += 1;
            }
            start[b] = i;
        }
    }

    pub fn encode(&self, value: f32) -> u8 {
        if self.exact_zero && value == 0.0 {
            return 0;
        }
        let bin = self.bounds.partition_point(|&b| b < value).min(self.bounds.len() - 1);
        (bin + usize::from(self.exact_zero)) as u8
    }

    pub fn codebook(&self) -> Vec<u8> {
        self.centers.iter().flat_map(|c| c.to_le_bytes()).collect()
    }
}

/// The words, each a unigram once or added after them ([add](Self::add)), and their n-grams by id.
#[derive(Default)]
pub struct Ngrams {
    ids: HashMap<String, i32>,
    pub words: Vec<String>,
    uni: Vec<(f32, f32)>,
    bi: Vec<(i32, i32, f32, f32)>,
    tri: Vec<(i32, i32, i32, f32)>,
    /// How many n-grams of each order were left out ([leave_out](Self::leave_out)).
    pub left_out: [usize; MAX_ORDER],
    // what the left out words had between them, and the contexts that lost an n-gram
    lost: f64,
    lost_after: HashSet<i32>,
    lost_after_two: HashSet<(i32, i32)>,
}

impl Ngrams {
    pub fn unigram(&mut self, word: &str, prob: f32, backoff: f32) -> Result<()> {
        finite(prob, backoff, &[word])?;
        ensure!(self.id(word).is_none(), "unigram \"{word}\" added twice");
        self.add(word);
        self.uni.push((prob, backoff));
        Ok(())
    }

    /// [words]: one to three.
    pub fn ngram(&mut self, words: &[&str], prob: f32, backoff: f32) -> Result<()> {
        if let [word] = words {
            return self.unigram(word, prob, backoff);
        }
        finite(prob, backoff, words)?;
        match words {
            [prev, word] => self.bi.push((self.known(prev)?, self.known(word)?, prob, backoff)),
            [prev2, prev, word] => self.tri.push((self.known(prev2)?, self.known(prev)?, self.known(word)?, prob)),
            _ => ensure!(false, "{} words", words.len()),
        }
        Ok(())
    }

    /// [words], one to three, are not to be in the model: what the model has goes on without them once its
    /// [backoffs](Self::weigh_backoffs) are weighed anew.
    pub fn leave_out(&mut self, words: &[&str], prob: f32) {
        self.left_out[words.len() - 1] += 1;
        match words {
            [_] => self.lost += 10f64.powf(prob as f64),
            [prev, _] => self.lost_after.extend(self.id(prev)),
            [prev2, prev, _] => self.lost_after_two.extend(self.id(prev2).zip(self.id(prev))),
            _ => {}
        }
    }

    /// The backoff weight of each context that lost an n-gram, so what may follow it adds up to one again (`Mixer`'s
    /// formula); the others' as they were, though a word left out may have had 0.4% of what they back off to.
    pub fn weigh_backoffs(&mut self) {
        if self.lost_after.is_empty() && self.lost_after_two.is_empty() {
            return;
        }
        let p = |log10: f32| 10f64.powf(log10 as f64);
        let mut sums: HashMap<i32, (f64, f64)> = self.lost_after.iter().map(|&v| (v, (0.0, self.lost))).collect();
        for &(v, w, prob, _) in &self.bi {
            if let Some(s) = sums.get_mut(&v) {
                *s = (s.0 + p(prob), s.1 + p(self.uni[w as usize].0));
            }
        }
        for (v, s) in sums {
            self.uni[v as usize].1 = backoff(s);
        }
        self.bi.sort_unstable_by_key(|b| (b.0, b.1));
        let mut sums: HashMap<(i32, i32), (f64, f64)> =
            self.lost_after_two.iter().map(|&context| (context, (0.0, 0.0))).collect();
        for &(u, v, w, prob) in &self.tri {
            if let Some(s) = sums.get_mut(&(u, v)) {
                let lower = match self.bi.binary_search_by_key(&(v, w), |b| (b.0, b.1)) {
                    Ok(at) => p(self.bi[at].2),
                    Err(_) => p(self.uni[v as usize].1) * p(self.uni[w as usize].0),
                };
                *s = (s.0 + p(prob), s.1 + lower);
            }
        }
        for b in &mut self.bi {
            if let Some(&s) = sums.get(&(b.0, b.1)) {
                b.3 = backoff(s);
            }
        }
    }

    /// Each n-gram: its words' ids, its probability and its backoff.
    pub fn each(&self, mut see: impl FnMut(&[i32], f32, f32)) {
        for (w, &(p, b)) in self.uni.iter().enumerate() {
            see(&[w as i32], p, b);
        }
        self.bi.iter().for_each(|&(v, w, p, b)| see(&[v, w], p, b));
        self.tri.iter().for_each(|&(u, v, w, p)| see(&[u, v, w], p, 0.0));
    }

    pub fn id(&self, word: &str) -> Option<i32> {
        self.ids.get(word).copied()
    }

    pub fn known(&self, word: &str) -> Result<i32> {
        self.id(word).ok_or_else(|| format!("\"{word}\" is not a unigram").into())
    }

    pub fn add(&mut self, word: &str) -> i32 {
        self.id(word).unwrap_or_else(|| {
            self.ids.insert(word.to_string(), self.words.len() as i32);
            self.words.push(word.to_string());
            self.words.len() as i32 - 1
        })
    }

    pub fn prob(&self, word: i32) -> f32 {
        self.uni[word as usize].0
    }

    /// The probability of [word] after [prev], where the model has the two; once [weigh_backoffs](Self::weigh_backoffs)
    /// has them in order.
    pub fn prob_after(&self, prev: i32, word: i32) -> Option<f32> {
        self.bi.binary_search_by_key(&(prev, word), |b| (b.0, b.1)).ok().map(|at| self.bi[at].2)
    }

    /// How many words have a unigram.
    pub fn size(&self) -> usize {
        self.uni.len()
    }

    /// The model's sections.
    pub fn write(&self, out: &mut Writer) -> Result<()> {
        let size = self.size();
        let bi = order(self.bi.len(), size, |i| (self.bi[i].0, self.bi[i].1));
        let keys: Vec<(i32, i32)> = bi.iter().map(|&i| (self.bi[i].0, self.bi[i].1)).collect();
        if let Some(k) = (1..keys.len()).find(|&k| keys[k - 1] == keys[k]) {
            ensure!(false, "duplicate bigram at {}", bi[k]);
        }
        // each trigram's context: its leading bigram's place in their order
        let context = self
            .tri
            .iter()
            .map(|&(a, b, c, _)| {
                let name = |i: i32| &self.words[i as usize];
                keys.binary_search(&(a, b))
                    .map(|at| at as i32)
                    .map_err(|_| format!("trigram {} {} {} has no leading bigram", name(a), name(b), name(c)).into())
            })
            .collect::<Result<Vec<i32>>>()?;
        let tri = order(self.tri.len(), bi.len(), |i| (context[i], self.tri[i].2));
        if let Some(k) = (1..tri.len())
            .find(|&k| (context[tri[k - 1]], self.tri[tri[k - 1]].2) == (context[tri[k]], self.tri[tri[k]].2))
        {
            ensure!(false, "duplicate trigram at {}", tri[k]);
        }
        let floats = |v: fn(&(f32, f32)) -> f32| self.uni.iter().flat_map(|u| v(u).to_le_bytes()).collect();
        out.add(section::UNI_PROB, floats(|u| u.0));
        out.add(section::UNI_BACKOFF, floats(|u| u.1));
        out.add(section::UNI_BIGRAM_START, packed(&starts(size, keys.iter().map(|k| k.0))));
        out.add(section::BI_WORD, packed(&keys.iter().map(|k| k.1).collect::<Vec<_>>()));
        let coded = |values: Vec<f32>, order: &[usize], exact_zero: bool| {
            let q = Quantizer::new(&values, exact_zero);
            (order.iter().map(|&i| q.encode(values[i])).collect::<Vec<u8>>(), q.codebook())
        };
        let (codes, book) = coded(self.bi.iter().map(|b| b.2).collect(), &bi, false);
        out.add(section::BI_PROB, codes);
        out.add(section::BI_PROB_CODEBOOK, book);
        let (codes, book) = coded(self.bi.iter().map(|b| b.3).collect(), &bi, true);
        out.add(section::BI_BACKOFF, codes);
        out.add(section::BI_BACKOFF_CODEBOOK, book);
        out.add(section::BI_TRIGRAM_START, elias_fano(&starts(bi.len(), tri.iter().map(|&t| context[t]))));
        out.add(section::TRI_WORD, packed(&tri.iter().map(|&t| self.tri[t].2).collect::<Vec<_>>()));
        let (codes, book) = coded(self.tri.iter().map(|t| t.3).collect(), &tri, false);
        out.add(section::TRI_PROB, codes);
        out.add(section::TRI_PROB_CODEBOOK, book);
        Ok(())
    }
}

// log10 of what is left after the n-grams of a context, [explicit] together, over what they have where it backs off to
fn backoff((explicit, lower): (f64, f64)) -> f32 {
    // nothing follows, or every word does
    if explicit == 0.0 || 1.0 - lower <= 1e-6 {
        return 0.0;
    }
    // never quite nothing: rounding can take a full context past one
    ((1.0 - explicit).max(1e-9) / (1.0 - lower)).log10() as f32
}

// a NaN would poison the quantizer: it equals nothing, so it breaks every bin it lands in
fn finite(prob: f32, backoff: f32, words: &[&str]) -> Result<()> {
    ensure!(prob.is_finite() && backoff.is_finite(), "\"{}\": {prob} {backoff}", words.join(" "));
    Ok(())
}

fn starts(owners: usize, owner: impl Iterator<Item = i32>) -> Vec<i32> {
    let mut starts = vec![0; owners + 1];
    owner.for_each(|o| starts[o as usize + 1] += 1);
    for o in 0..owners {
        starts[o + 1] += starts[o];
    }
    starts
}

// 0 until [count] by [key]: counted by its first, as tens of millions are slow to sort whole
fn order(count: usize, majors: usize, key: impl Fn(usize) -> (i32, i32)) -> Vec<usize> {
    let runs = starts(majors, (0..count).map(|i| key(i).0));
    let mut next = runs.clone();
    let mut keys = vec![0u64; count];
    for i in 0..count {
        let (major, minor) = key(i);
        let at = &mut next[major as usize];
        keys[*at as usize] = (minor as u64) << 32 | i as u64;
        *at += 1;
    }
    for m in 0..majors {
        keys[runs[m] as usize..runs[m + 1] as usize].sort_unstable();
    }
    keys.into_iter().map(|k| k as u32 as usize).collect()
}

pub const MAX_ORDER: usize = 3;

/// An ARPA backoff model up to trigrams, its counts checked against `\data\`; a missing backoff is 0. How many n-grams
/// each order had.
pub fn read_arpa(
    text: &str,
    source: &str,
    mut sink: impl FnMut(&[&str], f32, f32) -> Result<()>,
) -> Result<Vec<usize>> {
    let mut declared: Vec<usize> = Vec::new();
    let mut seen = [0usize; MAX_ORDER + 1];
    // None before \data\ (a preamble some toolkits write), 0 inside it, n inside \n-grams:
    let mut order: Option<usize> = None;
    let mut ended = false;
    each_line(text, source, |raw, _| {
        let line = raw.trim_matches(is_separator);
        if line.is_empty() || ended {
            return Ok(());
        }
        if line == "\\data\\" {
            order = Some(0);
        } else if line == "\\end\\" {
            ended = true;
        } else if let Some(n) = line.strip_prefix('\\').and_then(|l| l.strip_suffix("-grams:")) {
            let n: usize = n.parse().map_err(|_| format!("bad section {line}"))?;
            ensure!((1..=declared.len()).contains(&n), "section {line} is not in the \\data\\ header");
            order = Some(n);
        } else if order == Some(0) {
            declared.push(count(line, declared.len() + 1)?);
        } else if let Some(n) = order {
            let f = fields(line);
            let has_backoff = f.len() == n + 2;
            ensure!(f.len() == n + 1 || (has_backoff && n < declared.len()), "expected a {n}-gram, got \"{line}\"");
            let prob = java_float(f[0]).ok_or_else(|| format!("bad probability \"{}\"", f[0]))?;
            let backoff = if has_backoff {
                java_float(f[n + 1]).ok_or_else(|| format!("bad backoff \"{}\"", f[n + 1]))?
            } else {
                0.0
            };
            sink(&f[1..=n], prob, backoff)?;
            seen[n] += 1;
        }
        Ok(())
    })?;
    ensure!(ended, "{source}:0: no \\end\\: the file is truncated");
    if let Some(i) = (0..declared.len()).find(|&i| seen[i + 1] != declared[i]) {
        ensure!(false, "{source}:0: the header declares {} {}-grams, the file has {}", declared[i], i + 1, seen[i + 1]);
    }
    Ok(declared)
}

// `ngram 2=1234`
fn count(line: &str, order: usize) -> Result<usize> {
    let parsed = line
        .strip_prefix("ngram ")
        .and_then(|l| l.split_once('='))
        .and_then(|(n, count)| Some((n.trim_end().parse::<usize>().ok()?, count.trim_start().parse::<usize>().ok()?)));
    let (n, count) = parsed.ok_or_else(|| format!("bad header line \"{line}\""))?;
    ensure!(n == order, "header lists order {n} where {order} was expected");
    ensure!(order <= MAX_ORDER, "a {order}-gram model; only up to {MAX_ORDER}-grams are supported");
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quantizer_keeps_few_values_exact_and_the_rest_near() {
        let few = [-1.5f32, -1.5, -2.25, 0.0, -3.0];
        let q = Quantizer::new(&few, true);
        let table = youmo_engine::data::decode_table(&q.codebook()).unwrap();
        for v in few {
            assert_eq!(table[q.encode(v) as usize], v);
        }
        assert_eq!(q.encode(0.0), 0);
        let many: Vec<f32> = (0..10_000).map(|i| -(i as f32 * 0.618).rem_euclid(7.0)).collect();
        let q = Quantizer::new(&many, false);
        let table = youmo_engine::data::decode_table(&q.codebook()).unwrap();
        for v in many {
            assert!((table[q.encode(v) as usize] - v).abs() < 0.04, "{v}");
        }
    }

    const ARPA: &str = "made by hand\n\\data\\\nngram 1=3\nngram 2 = 2\nngram 3=1\n\n\\1-grams:\n-1 <unk>\n-0.5\ta\t-0.1\n-0.6 b\n\n\\2-grams:\n-0.2 a b -0.3\n-0.4 b a\n\n\\3-grams:\n-0.7 a b a\n\n\\end\\\n";

    fn read(text: &str) -> Result<Vec<String>> {
        let mut out = Vec::new();
        read_arpa(text, "lm", |w, p, b| {
            out.push(format!("{} {p} {b}", w.join(" ")));
            Ok(())
        })?;
        Ok(out)
    }

    #[test]
    fn an_arpa_file_is_read_and_its_counts_checked() {
        assert_eq!(
            read(ARPA).unwrap(),
            ["<unk> -1 0", "a -0.5 -0.1", "b -0.6 0", "a b -0.2 -0.3", "b a -0.4 0", "a b a -0.7 0"]
        );
        let wrong = |from: &str, to: &str| read(&ARPA.replace(from, to)).unwrap_err().0;
        assert_eq!(wrong("\\end\\\n", ""), "lm:0: no \\end\\: the file is truncated");
        assert_eq!(wrong("ngram 1=3", "ngram 1=4"), "lm:0: the header declares 4 1-grams, the file has 3");
        assert_eq!(wrong("-0.7 a b a", "-0.7 a b a 0"), "lm:17: expected a 3-gram, got \"-0.7 a b a 0\"");
        assert_eq!(wrong("-0.2 a", "x a"), "lm:13: bad probability \"x\"");
        assert_eq!(wrong("ngram 2 = 2", "ngram 3=2"), "lm:4: header lists order 3 where 2 was expected");
    }

    // each context's words add up to one, with b gone and nothing after a: as before for c, which lost nothing
    #[test]
    fn what_follows_a_context_adds_up_to_one_without_what_is_left_out() {
        let full = [
            ("a", 0.4, 0.5),
            ("b", 0.3, 1.0),
            ("c", 0.3, 1.0),
            ("a b", 0.7, 1.0),
            ("c a", 0.4, 0.75),
            ("c b", 0.2, 1.0),
            ("c a c", 0.6, 1.0),
            ("c a b", 0.1, 1.0),
        ];
        let mut n = Ngrams::default();
        for (words, p, backoff) in full {
            let words: Vec<&str> = words.split(' ').collect();
            let (p, backoff) = (f32::log10(p), f32::log10(backoff));
            if words.contains(&"b") { n.leave_out(&words, p) } else { n.ngram(&words, p, backoff).unwrap() }
        }
        assert_eq!(n.left_out, [1, 2, 1]);
        n.weigh_backoffs();
        let weight = |log10: f32| (10f32.powf(log10) * 1000.0).round() / 1000.0;
        assert_eq!(weight(n.uni[0].1), 1.0, "a has nothing after it any more");
        // (1 - 0.4) over (1 - 0.3 of b - 0.4 of a), so a and c after c are 0.4 + 2.0 * 0.3
        assert_eq!(weight(n.uni[1].1), 2.0);
        // (1 - 0.6) over (1 - 0.3), what c has after a alone
        assert_eq!(weight(n.bi[0].3), 0.571);
    }

    #[test]
    fn n_grams_of_unknown_words_twice_or_without_a_context_are_refused() {
        let mut n = Ngrams::default();
        n.ngram(&["a"], -1.0, 0.0).unwrap();
        assert_eq!(n.ngram(&["a"], -1.0, 0.0).unwrap_err().0, "unigram \"a\" added twice");
        assert_eq!(n.ngram(&["a", "b"], -1.0, 0.0).unwrap_err().0, "\"b\" is not a unigram");
        assert!(n.ngram(&["c"], f32::NAN, 0.0).is_err());
        n.ngram(&["a", "a", "a"], -1.0, 0.0).unwrap();
        assert_eq!(n.write(&mut Writer::new(1, 1)).unwrap_err().0, "trigram a a a has no leading bigram");
        n.ngram(&["a", "a"], -1.0, 0.0).unwrap();
        n.ngram(&["a", "a"], -1.0, 0.0).unwrap();
        assert_eq!(n.write(&mut Writer::new(1, 1)).unwrap_err().0, "duplicate bigram at 1");
    }
}
