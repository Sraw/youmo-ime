// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A word pack (`WordPack`) of the candidates ime-dict-tool's `words` found in pages.

use crate::text::{Fail, Ordered, Result, each_line, ensure, fixed, units};
use std::collections::{HashMap, HashSet};
use youmo_engine::PinyinData;
use youmo_engine::data::{PinyinDictionary, WordIndex};
use youmo_engine::text::u16s;
use youmo_engine::user::Entry;
use youmo_engine::user::source_text::{is_blank, java_double};
use youmo_engine::user::word_pack;

pub const HEADER: &str = "# text\tcount\tyear\tpmi\tleft_entropy\tright_entropy\tsurprise\tknown";

/// A line of `words`'s output.
pub struct Candidate {
    pub text: String,
    pub count: i32,
    pub year: i32,
    pub pmi: f64,
    pub entropies: [f64; 2],
    pub surprise: f64,
    pub known: bool,
}

impl Candidate {
    fn parse(line: &str) -> Option<Candidate> {
        let f: Vec<&str> = line.split('\t').collect();
        let [text, count, year, pmi, left, right, surprise, known] = f[..] else { return None };
        Some(Candidate {
            text: text.into(),
            count: count.parse().ok()?,
            year: year.parse().ok()?,
            pmi: java_double(pmi)?,
            entropies: [java_double(left)?, java_double(right)?],
            surprise: java_double(surprise)?,
            known: ["0", "1"].iter().position(|k| *k == known)? == 1,
        })
    }

    fn line(&self) -> String {
        let [left, right] = self.entropies;
        let measured = [self.pmi, left, right, self.surprise].map(|v| fixed(v, 3)).join("\t");
        format!("{}\t{}\t{}\t{measured}\t{}\n", self.text, self.count, self.year, u8::from(self.known))
    }
}

/// [text]'s candidates, its header checked; every other line, as it is, to [other].
fn candidates(text: &str, source: &str, mut other: impl FnMut(&str)) -> Result<Vec<Candidate>> {
    let mut out = Vec::new();
    each_line(text, source, |line, n| {
        ensure!(n > 1 || line == HEADER, "not the output of words: expected \"{HEADER}\"");
        if line.starts_with('#') || is_blank(line) {
            other(line);
        } else {
            out.push(Candidate::parse(line).ok_or_else(|| format!("expected \"{}\", got \"{line}\"", &HEADER[2..]))?);
        }
        Ok(())
    })?;
    Ok(out)
}

/// The words of [data]'s base layer, a line each: what `words` has no need to find. The other layers are a pack's, the
/// kind a pack is for.
pub fn base_words(data: &PinyinData) -> String {
    (0..data.vocabulary.size())
        .filter(|&id| data.layers.layer(id as i32) == 0)
        .map(|id| data.vocabulary.word(id) + "\n")
        .collect()
}

/// [text], `words`'s output, with how much more often each run occurs than the model predicts (log10): a phrase of old
/// words is as frequent as predicted, a new word is not.
pub fn surprised(text: &str, source: &str, data: &PinyinData) -> Result<String> {
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let mut head = String::new();
    let mut chars = None;
    let all = candidates(text, source, |line| {
        chars = line.strip_prefix("# chars\t").and_then(|n| n.parse::<i64>().ok()).or(chars);
        head.push_str(line);
        head.push('\n');
    })?;
    let chars = chars.ok_or("no \"# chars\" line")? as f64;
    let rows = all.into_iter().map(|c| {
        let surprise = (c.count as f64 / chars).log10() - predicted(data, &index, &u16s(&c.text));
        Candidate { surprise, ..c }.line()
    });
    Ok(head + &rows.collect::<String>())
}

/// log10 P of [text]'s likeliest split into the model's words, from no context; every split, as the runs are short.
fn predicted(data: &PinyinData, index: &WordIndex, text: &[u16]) -> f64 {
    let split = |mask: usize| {
        let (mut score, mut prev2, mut prev, mut begin) = (0.0, -1, -1, 0);
        for end in 1..=text.len() {
            if end < text.len() && mask & (1 << (end - 1)) == 0 {
                continue;
            }
            let id = index.find(&text[begin..end]);
            if id < 0 && end - begin > 1 {
                return f64::NEG_INFINITY;
            }
            score += data.model.score_after_context(data.model.context(prev2, prev), id) as f64;
            (prev2, prev, begin) = (prev, id, end);
        }
        score
    };
    (0..1usize << (text.len() - 1)).map(split).fold(f64::NEG_INFINITY, f64::max)
}

/// Counts on the model's unigram scale, log10 P = a + b · log10(count + 1), fitted by least squares.
struct CountFit {
    a: f64,
    b: f64,
}

impl CountFit {
    /// Over (count, log10 P) pairs; needs two with different counts, their logs apart too.
    fn of(pairs: &[(i32, f32)]) -> Result<CountFit> {
        ensure!(pairs.iter().any(|p| p.0 != pairs[0].0), "{} pairs, not enough different counts to fit", pairs.len());
        let n = pairs.len() as f64;
        let (mut sx, mut sy, mut sxx, mut sxy) = (0.0, 0.0, 0.0, 0.0);
        for &(count, prob) in pairs {
            let (x, y) = ((count as f64 + 1.0).log10(), prob as f64);
            sx += x;
            sy += y;
            sxx += x * x;
            sxy += x * y;
        }
        let d = n * sxx - sx * sx;
        let b = (n * sxy - sx * sy) / d;
        ensure!(d > 0.0 && b.is_finite(), "{} pairs, counts too close together to fit", pairs.len());
        Ok(CountFit { a: (sy - b * sx) / n, b })
    }

    fn line(&self, text: &str, reading: &str, count: i32) -> String {
        let prob = (self.a + self.b * (count as f64 + 1.0).log10()) as f32;
        format!("{text}\t{reading}\t{}\n", fixed(prob.min(0.0) as f64, 3))
    }
}

/// Whether a run is a phrase of words, or a piece of one (阳市 of 洛阳市), rather than a word: by its function
/// characters, and by how much of it is inside one longer candidate or run into by a word the dictionary has.
struct Phrases<K: Fn(&[u16]) -> bool> {
    known: K,
    longest: HashMap<Vec<u16>, i32>,
    // how often a word the dictionary has runs into this run from the character before, and out of it
    crossed_in: HashMap<Vec<u16>, i32>,
    crossed_out: HashMap<Vec<u16>, i32>,
}

const STOP: &str = "的了是在就都也不和与着过得地吗呢吧啊呀哦嘛我你他她它们这那个把被将让给对从向为以之其此些很太更最又再还才并或而但却如若因所比跟没有要会能可";
const VERB_END: &str = "了过";
// function characters at the start of a phrase that end words too: 碳中和, 保有
const LAST_IS_FINE: &str = "和有";
const INSIDE: char = '的';
const FRAGMENT_SHARE: f64 = 0.5;

impl<K: Fn(&[u16]) -> bool> Phrases<K> {
    fn saw(&mut self, text: &[u16], count: i32) {
        let n = text.len();
        if n < 3 {
            return;
        }
        let (head, tail) = (&text[..n - 1], &text[1..]);
        for part in [head, tail] {
            let most = self.longest.entry(part.to_vec()).or_default();
            *most = count.max(*most);
        }
        if (2..=n).any(|end| (self.known)(&text[..end])) {
            *self.crossed_in.entry(tail.to_vec()).or_default() += count;
        }
        if (0..=n - 2).any(|start| (self.known)(&text[start..])) {
            *self.crossed_out.entry(head.to_vec()).or_default() += count;
        }
    }

    fn is_phrase(&self, text: &str, count: i32) -> bool {
        let (Some(first), Some(last)) = (text.chars().next(), text.chars().last()) else { return true };
        let two = text.chars().count() == 2;
        let ends_as_one = STOP.contains(last) && !LAST_IS_FINE.contains(last) && !(two && VERB_END.contains(last));
        if text.contains(INSIDE) || STOP.contains(first) || ends_as_one {
            return true;
        }
        let text = units(text);
        let of = |map: &HashMap<Vec<u16>, i32>| map.get(&text).copied().unwrap_or(0);
        of(&self.longest).max(of(&self.crossed_in)).max(of(&self.crossed_out)) as f64 > count as f64 * FRAGMENT_SHARE
    }
}

/// The reading of a run of characters: cut into its fewest words, each read likeliest.
struct Readings<'d> {
    data: &'d PinyinData<'d>,
    index: &'d WordIndex<'d, 'd>,
    best: HashMap<Vec<u16>, Reading>,
    alone: HashMap<u16, (i32, f32)>,
    longest: usize,
}

struct Reading {
    syllables: Vec<i32>,
    weight: f32,
    agreement: usize,
}

// the dictionary's words are seldom longer; a longer one is read in parts
const MAX_WORD: usize = 8;
// a word the model has not: rarer than any it has
const UNMODELLED: f32 = -99.0;

impl<'d> Readings<'d> {
    fn new(data: &'d PinyinData<'d>, index: &'d WordIndex<'d, 'd>) -> Self {
        let mut r = Readings { data, index, best: HashMap::new(), alone: HashMap::new(), longest: 1 };
        let d = &data.dictionary;
        let first = d.first_child(PinyinDictionary::ROOT);
        for node in first..first + d.child_count(PinyinDictionary::ROOT) {
            for w in 0..d.word_count(node) {
                let (word, weight) = (data.vocabulary.utf16(d.word(node, w) as usize), d.weight(node, w));
                if word.len() == 1 && r.alone.get(&word[0]).is_none_or(|a| a.1 < weight) {
                    r.alone.insert(word[0], (d.syllable(node), weight));
                }
            }
        }
        r.visit(PinyinDictionary::ROOT, &mut Vec::new());
        r
    }

    fn visit(&mut self, node: i32, path: &mut Vec<i32>) {
        let d = &self.data.dictionary;
        for w in 0..d.word_count(node) {
            let word = self.data.vocabulary.utf16(d.word(node, w) as usize);
            // a reading a character, as every word of the dictionary has
            if word.len() == path.len() {
                self.offer(word, path, d.weight(node, w));
            }
        }
        if path.len() < MAX_WORD {
            for child in d.first_child(node)..d.first_child(node) + d.child_count(node) {
                path.push(d.syllable(child));
                self.visit(child, path);
                path.pop();
            }
        }
    }

    fn offer(&mut self, word: Vec<u16>, syllables: &[i32], weight: f32) {
        let agreement =
            word.iter().zip(syllables).filter(|(c, s)| self.alone.get(c).is_some_and(|a| a.0 == **s)).count();
        if self.best.get(&word).is_none_or(|held| (weight, agreement) > (held.weight, held.agreement)) {
            self.longest = self.longest.max(word.len());
            self.best.insert(word, Reading { syllables: syllables.to_vec(), weight, agreement });
        }
    }

    /// `pin'yin` for [text], None if a character of it has no reading.
    fn of(&self, text: &str) -> Option<String> {
        struct Cut {
            words: i32,
            weight: f32,
            common: f32,
            from: usize,
        }
        let units = units(text);
        // the best cut of the first characters into words: fewer of them, then more weight, then commoner ones
        let mut cuts: Vec<Option<Cut>> = vec![Some(Cut { words: 0, weight: 0.0, common: 0.0, from: 0 })];
        for end in 1..=units.len() {
            let mut held: Option<Cut> = None;
            for from in end.saturating_sub(self.longest)..end {
                let part = &units[from..end];
                let (Some(reading), Some(before)) = (self.best.get(part), &cuts[from]) else { continue };
                let id = self.index.find(part);
                let common = if id >= 0 { self.data.model.score1(id) } else { UNMODELLED };
                let cut = Cut {
                    words: before.words + 1,
                    weight: before.weight + reading.weight,
                    common: before.common + common,
                    from,
                };
                if held.as_ref().is_none_or(|h| (-cut.words, cut.weight, cut.common) > (-h.words, h.weight, h.common)) {
                    held = Some(cut);
                }
            }
            cuts.push(held);
        }
        let mut pieces = Vec::new();
        let mut end = units.len();
        while end > 0 {
            let from = cuts[end].as_ref()?.from;
            pieces.push(&self.best[&units[from..end]].syllables);
            end = from;
        }
        let syllables = pieces.into_iter().rev().flatten().copied().collect();
        Some(String::from_utf16_lossy(&Entry::new(units, syllables).apostrophed()))
    }
}

/// The least a candidate needs to go in.
pub struct Least {
    pub count: i32,
    pub pmi: f64,
    /// Either side's.
    pub entropy: f64,
    pub surprise: f64,
}

impl Least {
    /// An unmeasured entropy (NaN) fails a candidate only when the pmi asked for is lower.
    fn passes(&self, c: &Candidate) -> bool {
        if c.known || c.count < self.count || c.surprise < self.surprise {
            return false;
        }
        let [left, right] = c.entropies;
        let mixed = c.pmi >= self.pmi;
        if left.is_nan() || right.is_nan() {
            return mixed;
        }
        left.min(right) >= self.entropy && (mixed || c.text.encode_utf16().count() == 2)
    }
}

/// What may go in, beside the thresholds.
pub enum Take {
    Passing,
    /// Of those that pass, these alone: pmi and entropy only guess which runs are words.
    Only(HashSet<String>),
    /// A curator's words, each as he reads it, and no other: no threshold or guess of ours second-guesses that.
    Curated(Ordered<String, Vec<String>>),
}

// log10: a character under this in the model is as good as absent (a traditional one, a typo)
const RARE_CHAR: f32 = -6.5;

/// The candidates [take]n, as a word pack of [layer] scored on the model's unigram scale by count; what to say of it.
pub fn pack(
    (text, source): (&str, &str),
    data: &PinyinData,
    layer: &str,
    least: &Least,
    take: Take,
) -> Result<(String, String)> {
    let all = candidates(text, source, |_| {})?;
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let dictionary = WordIndex::new(&data.vocabulary, data.vocabulary.size());
    let mut phrases = Phrases {
        known: |word: &[u16]| dictionary.find(word) >= 0,
        longest: HashMap::new(),
        crossed_in: HashMap::new(),
        crossed_out: HashMap::new(),
    };
    let mut known = Vec::new();
    for c in &all {
        let text = u16s(&c.text);
        let id = index.find(&text);
        // the base layer's alone: a curated word the model has took its score from an earlier fit
        if id >= 0 && data.layers.layer(id) == 0 {
            known.push((c.count, data.model.score1(id)));
        }
        phrases.saw(&text, c.count);
    }
    // the slope fitted too, not held at 1: the pages are not the model's kind of text
    let fit = CountFit::of(&known)?;
    let mut said = format!(
        "fit: log10 P = {} + {} log10(count + 1), over {} words the model has\n",
        fixed(fit.a, 3),
        fixed(fit.b, 3),
        known.len()
    );
    let mut out = format!("{}\n# layer: {layer}\n", word_pack::HEADER);
    let mut words = 0;
    let only = match take {
        Take::Curated(list) => {
            let mut unseen: HashSet<&String> = list.entries.iter().map(|e| &e.0).collect();
            // a line a reading: one left out could not be typed
            let mut put = |word: &String, count| -> Result<()> {
                let readings = list.get(word).filter(|r| !r.is_empty());
                for reading in readings.ok_or_else(|| Fail(format!("no reading of {word}")))? {
                    out.push_str(&fit.line(word, reading, count));
                }
                Ok(())
            };
            for c in &all {
                if unseen.remove(&c.text) {
                    put(&c.text, c.count)?;
                }
            }
            // words from elsewhere (a reported missing word): scored as the least a candidate is counted
            for (word, _) in list.entries.iter().filter(|e| unseen.contains(&e.0)) {
                put(word, least.count)?;
            }
            said.push_str(&format!(
                "pack: {} of the list's words not among the candidates, scored as seen {} times\npack: {} words\n",
                unseen.len(),
                least.count,
                list.entries.len()
            ));
            return Ok((out, said));
        }
        Take::Only(list) => Some(list),
        Take::Passing => None,
    };
    let readings = Readings::new(data, &index);
    let (mut rare, mut unread) = (0, 0);
    for c in &all {
        let listed = only.as_ref().is_none_or(|o| o.contains(&c.text));
        if !listed || !least.passes(c) || phrases.is_phrase(&c.text, c.count) {
            continue;
        }
        let known = |c: &u16| index.find(&[*c]) >= 0 && data.model.score1(index.find(&[*c])) >= RARE_CHAR;
        if !u16s(&c.text).iter().all(known) {
            rare += 1;
        } else if let Some(reading) = readings.of(&c.text) {
            out.push_str(&fit.line(&c.text, &reading, c.count));
            words += 1;
        } else {
            unread += 1;
        }
    }
    said.push_str(&format!(
        "pack: {words} words, {rare} left out for a character the model hardly has, {unread} for want of a reading\n"
    ));
    Ok((out, said))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pinyin::PinyinBuilder;
    use crate::pinyin::tests::ids;
    use crate::text::agree;

    fn data() -> Vec<u8> {
        let mut b = PinyinBuilder::new(&["base".into(), "new".into()]).unwrap();
        for (word, prob) in [
            ("<unk>", -7.0),
            ("银", -4.0),
            ("行", -2.0),
            ("银行", -3.0),
            ("卡", -3.0),
            ("囧", -7.0),
            ("洛阳", -4.0),
            ("市", -2.0),
        ] {
            b.model.unigram(word, prob, 0.0).unwrap();
        }
        for (word, reading, weight) in [
            ("银", "yin", 0.0),
            ("行", "xing", -0.1),
            ("行", "hang", -0.2),
            ("银行", "yin hang", 0.0),
            ("卡", "ka", 0.0),
            ("囧", "jiong", 0.0),
            ("洛阳", "luo yang", 0.0),
            ("市", "shi", 0.0),
        ] {
            b.entry(word, ids(reading), weight, 0).unwrap();
        }
        b.entry("新词", ids("xin ci"), 0.0, 1).unwrap();
        b.build(&[]).unwrap()
    }

    fn rows(rows: &[&str]) -> String {
        format!("{HEADER}\n# chars\t1000000\n{}\n", rows.join("\n"))
    }

    const ANY: Least = Least { count: 50, pmi: 1.0, entropy: 1.5, surprise: f64::NEG_INFINITY };

    fn packed(text: &str, take: Take) -> Result<(String, String)> {
        pack((text, "c"), &PinyinData::open(&data(), true).unwrap(), "new", &ANY, take)
    }

    const CANDIDATES: [&str; 7] = [
        "银行\t999\t2025\t5.0\t2.0\t2.0\t0.0\t1",
        "洛阳\t99\t2025\t5.0\t2.0\t2.0\t0.0\t1",
        "银行卡\t500\t2025\t5.0\t2.0\tNaN\t2.0\t0",
        "阳市\t60\t2025\t5.0\t2.0\t2.0\t2.0\t0",
        "洛阳市\t55\t2025\t5.0\t1.0\t2.0\t2.0\t0",
        "卡囧\t400\t2025\t5.0\t2.0\t2.0\t2.0\t0",
        "卡的\t400\t2025\t5.0\t2.0\t2.0\t2.0\t0",
    ];

    #[test]
    fn what_passes_goes_in_scored_by_its_count() {
        let (out, said) = packed(&rows(&CANDIDATES), Take::Passing).unwrap();
        // log10 P = -5 + ... through (100, -4) and (1000, -3)
        assert_eq!(out, "# youmo words 1\n# layer: new\n银行卡\tyin'hang'ka\t-3.300\n");
        assert!(said.contains("pack: 1 words, 1 left out for a character the model hardly has, 0 for want"), "{said}");
        let none = packed(&rows(&CANDIDATES), Take::Only(HashSet::new())).unwrap();
        assert!(none.1.contains("pack: 0 words"));
    }

    #[test]
    fn a_phrase_or_a_piece_of_one_is_no_word() {
        let phrase = |longer: &[(&str, i32)], text: &str, count: i32| {
            let held: HashSet<Vec<u16>> = ["洛阳", "贵阳", "阳川"].map(u16s).into();
            let mut p = Phrases {
                known: |w: &[u16]| held.contains(w),
                longest: HashMap::new(),
                crossed_in: HashMap::new(),
                crossed_out: HashMap::new(),
            };
            longer.iter().for_each(|(text, count)| p.saw(&u16s(text), *count));
            p.is_phrase(text, count)
        };
        // a function character inside, first or last; a verb's 了 is typed with it, and 和 and 有 end words too
        let rows = [
            ("好的事", true, "的 inside"),
            ("了好", true, "了 first"),
            ("好吗", true, "吗 last"),
            ("好好了", true, "了 after more than one character"),
            ("好了", false, "了 after a verb of one"),
            ("碳中和", false, "和 ends words"),
            ("保有", false, "有 ends words"),
            ("和好", true, "but 和 first starts none"),
        ];
        agree(rows.map(|(text, is, why)| (format!("{text}, {why}"), phrase(&[], text, 99), is)));
        // most of its count inside one longer candidate, or run into by the dictionary's words together: half is not most
        let inside = [("耗子好", 9), ("服务员", 8)];
        let crossed = [("洛阳市", 6), ("贵阳市", 6), ("去阳川", 6), ("来去阳川", 6), ("去阳川口", 6)];
        let before = [("去洛阳", 6), ("去贵阳", 5), ("去洛川", 6)];
        let rows = [
            (&inside[..], "子好", 17, true, "9 inside one longer run, its end"),
            (&inside, "子好", 18, false, "9 are half"),
            (&inside, "务员", 15, true, "8 inside one, its end too"),
            (&crossed, "阳市", 23, true, "12 run into by 洛阳 and 贵阳"),
            (&crossed, "阳市", 24, false, "12 are half"),
            (&before, "去洛", 11, true, "6 running into 洛阳 alone, as 洛川 is no word"),
            (&before, "去洛", 12, false, "6 are half"),
        ];
        agree(rows.map(|(longer, text, count, is, why)| {
            (format!("{text} of {count}, {why}"), phrase(longer, text, count), is)
        }));
    }

    #[test]
    fn a_run_is_read_as_its_fewest_words_then_the_likelier_readings_then_the_commoner_words() {
        let read = |scores: &[(&str, f32)], entries: &[(&str, &str, f32)], text: &str| {
            let mut b = PinyinBuilder::new(&["base".into()]).unwrap();
            for (word, prob) in [("<unk>", -9.0)].iter().chain(scores) {
                b.model.unigram(word, *prob, 0.0).unwrap();
            }
            for (word, reading, weight) in entries {
                b.entry(word, ids(reading), *weight, 0).unwrap();
            }
            let bytes = b.build(&[]).unwrap();
            let data = PinyinData::open(&bytes, true).unwrap();
            let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
            Readings::new(&data, &index).of(text)
        };
        // 长 alone is likelier chang, in 长大 zhang; 阿谁's two readings weigh the same, and 谁 alone is shui
        let words = [
            ("长", "chang", 0.0),
            ("长", "zhang", -1.0),
            ("大", "da", 0.0),
            ("长大", "zhang da", 0.0),
            ("阿", "a", 0.0),
            ("谁", "shui", 0.0),
            ("阿谁", "a shei", 0.0),
            ("阿谁", "a shui", 0.0),
        ];
        let rows = [
            ("长大谁", Some("zhang'da'shui"), "长大 as the word reads"),
            ("阿谁", Some("a'shui"), "of readings weighing the same, its characters' own"),
            ("长谁", Some("chang'shui"), "no word: each character's likeliest"),
            ("长嗯", None, "嗯 has no reading"),
        ];
        agree(rows.map(|(text, reading, why)| {
            (format!("{text}, {why}"), read(&[], &words, text), reading.map(String::from))
        }));
        // 成长 短 or 成 长短, two words either way: of readings as likely, the commoner word's; a rarer reading goes last
        let cuts = |long_short: f32| {
            [
                ("成", "cheng", 0.0),
                ("长", "chang", 0.0),
                ("长", "zhang", -1.0),
                ("短", "duan", 0.0),
                ("成长", "cheng zhang", 0.0),
                ("长短", "chang duan", long_short),
            ]
        };
        let scores = |grow: f32, length: f32| [("成", -3.0), ("短", -3.0), ("成长", grow), ("长短", length)];
        let rows = [
            ("成长 the commoner", -2.0, -4.0, 0.0, "cheng'zhang'duan"),
            ("长短 the commoner", -4.0, -2.0, 0.0, "cheng'chang'duan"),
            ("长短 the commoner, its reading rare", -4.0, -2.0, -1.0, "cheng'zhang'duan"),
        ];
        agree(rows.map(|(why, grow, length, weight, reading)| {
            (why, read(&scores(grow, length), &cuts(weight), "成长短"), Some(reading.to_string()))
        }));
    }

    #[test]
    fn a_curated_list_goes_in_whole() {
        let list = crate::lists::curated("卡行\tka'hang\n囧囧\tjiong'jiong\n洛阳市\tluo'yang'shi\n", "l").unwrap();
        let (out, said) = packed(&rows(&CANDIDATES), Take::Curated(list)).unwrap();
        let words: Vec<&str> = out.lines().skip(2).map(|l| l.split('\t').next().unwrap()).collect();
        assert_eq!(words, ["洛阳市", "卡行", "囧囧"]);
        assert!(said.contains("2 of the list's words not among the candidates, scored as seen 50 times"));
    }

    #[test]
    fn a_curated_word_goes_in_under_each_of_its_readings() {
        let list = "囧囧\tjiong'jiong\n洛阳市\tluo'yang'shi\n洛阳市\tluo'yang'si\n囧囧\tjiong'jiong\n囧囧\tgua'gua\n";
        let (out, _) = packed(&rows(&CANDIDATES), Take::Curated(crate::lists::curated(list, "l").unwrap())).unwrap();
        let words: Vec<_> = out.lines().skip(2).map(|l| l.rsplit_once('\t').unwrap().0).collect();
        assert_eq!(words, ["洛阳市\tluo'yang'shi", "洛阳市\tluo'yang'si", "囧囧\tjiong'jiong", "囧囧\tgua'gua"]);
    }

    #[test]
    fn what_is_no_candidate_is_refused() {
        assert!(packed("x\n", Take::Passing).unwrap_err().0.starts_with("c:1: not the output of words"));
        assert!(packed(&rows(&["银行\t9"]), Take::Passing).unwrap_err().0.starts_with("c:3: expected \"text\tcount"));
        assert!(packed(&rows(&CANDIDATES[..1]), Take::Passing).unwrap_err().0.contains("not enough different counts"));
    }

    #[test]
    fn a_new_word_is_more_than_its_words_predict() {
        let bytes = data();
        let data = PinyinData::open(&bytes, true).unwrap();
        assert!(!base_words(&data).contains("新词") && base_words(&data).contains("洛阳\n"));
        let out = surprised(&rows(&["银行卡\t100\t2025\t5.0\t2.0\tNaN\t0.0\t0"]), "c", &data).unwrap();
        // seen at -4, predicted at -6
        assert_eq!(out, rows(&["银行卡\t100\t2025\t5.000\t2.000\tNaN\t2.000\t0"]));
    }
}
