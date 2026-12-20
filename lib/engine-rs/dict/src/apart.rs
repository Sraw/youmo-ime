// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The n-grams left out of the model as it is compiled: what porn, gambling and drug pages write one after another.

use crate::text::{Result, each_line, ensure};
use std::collections::{HashMap, HashSet};
use youmo_engine::user::source_text::{is_blank, trim};

/// `lexicon/apart.tsv` over the coarse words (`coarse.txt`): an n-gram of two or more is left out when a coarse word is
/// in it or its words put together make one, or when two next to each other are of either side of a line, or the last two
/// of three are of an `after` line; not for what `lexicon/together.tsv` keeps ([keep](Self::keep)). Left out, its words back
/// off to what each is alone. Whatever holds an n-gram left out is left out too, so no trigram loses its context.
#[derive(Default)]
pub struct Apart {
    coarse: HashSet<String>,
    // those of them only `alone` says
    alone: HashSet<String>,
    // what a coarse word of several words may start with
    starts: HashSet<String>,
    // each word's lines: those it is on the left of, those it is on the right of
    sides: HashMap<String, (u128, u128)>,
    // by each word on the right of an `after` line, those on its left; whether the two cut anything
    after: HashMap<String, HashMap<String, bool>>,
    // what together.tsv keeps, its words a tab apart; whether a rule would have cut it
    kept: HashMap<String, bool>,
}

impl Apart {
    /// [text] is `apart.tsv`'s: `a b + c d`; `after a b + c d`, for the last two of three words only; `alone a b`, words
    /// that join nothing as the coarse ones; or `joined a b`, coarse words news and medicine write, joined as any.
    pub fn of(text: &str, source: &str, coarse: &[String]) -> Result<Apart> {
        let mut out = Apart { coarse: coarse.iter().cloned().collect(), ..Apart::default() };
        let mut line_of = 0;
        each_line(text, source, |line, _| {
            let line = trim(line);
            if is_blank(line) || line.starts_with('#') {
                return Ok(());
            }
            if let Some(joined) = line.strip_prefix("joined ") {
                for word in joined.split_whitespace() {
                    ensure!(out.coarse.remove(word), "{word} is not in coarse.txt, or joined twice");
                }
                return Ok(());
            }
            if let Some(alone) = line.strip_prefix("alone ") {
                for word in alone.split_whitespace() {
                    ensure!(out.coarse.insert(word.into()), "{word} is in coarse.txt, or alone twice");
                    out.alone.insert(word.into());
                }
                return Ok(());
            }
            let (after, line) = line.strip_prefix("after ").map_or((false, line), |line| (true, line));
            let sides = line.split_once(" + ");
            ensure!(
                sides.is_some() && line_of < 128,
                "expected \"a b + c d\", alone or joined words, 128 lines at most"
            );
            let (left, right) = sides.unwrap_or_default();
            if after {
                for word in right.split_whitespace() {
                    out.after
                        .entry(word.into())
                        .or_default()
                        .extend(left.split_whitespace().map(|w| (w.into(), false)));
                }
                return Ok(());
            }
            for word in left.split_whitespace() {
                out.sides.entry(word.into()).or_default().0 |= 1 << line_of;
            }
            for word in right.split_whitespace() {
                out.sides.entry(word.into()).or_default().1 |= 1 << line_of;
            }
            line_of += 1;
            Ok(())
        })?;
        for word in &out.coarse {
            out.starts.extend(word.char_indices().skip(1).map(|(at, _)| word[..at].to_string()));
        }
        Ok(out)
    }

    /// [text] is `together.tsv`'s: `a<TAB>b`, or `a<TAB>b<TAB>c`, a line, kept whatever the rules say.
    pub fn keep(&mut self, text: &str, source: &str) -> Result<()> {
        each_line(text, source, |line, _| {
            if is_blank(line) || line.starts_with('#') {
                return Ok(());
            }
            let words: Vec<&str> = line.split('\t').map(trim).collect();
            ensure!(
                matches!(words.len(), 2 | 3) && words.iter().all(|w| !w.is_empty()),
                "expected word<TAB>next word, or three"
            );
            ensure!(self.kept.insert(words.join("\t"), false).is_none(), "{} twice", words.join(" "));
            Ok(())
        })
    }

    /// Why the n-gram of [words] is left out, if it is.
    pub fn cut(&mut self, words: &[&str]) -> Option<Cut> {
        for pair in words.windows(2) {
            if let Some(why) = self.rule(pair[0], pair[1])
                && !self.keeps(pair)
            {
                return Some(why);
            }
        }
        let &[_, b, c] = words else { return None };
        if self.coarse.contains(&words.concat()) {
            return (!self.keeps(words)).then_some(Cut::Spelt);
        }
        if !self.after.get(c).is_some_and(|before| before.contains_key(b)) || self.keeps(words) {
            return None;
        }
        *self.after.get_mut(c)?.get_mut(b)? = true;
        Some(Cut::After)
    }

    /// What can go from the two files, once the model is read: the words of `apart.tsv` the model ([known]) has not, those
    /// of its `after` lines that cut nothing, and the lines of `together.tsv` that kept nothing.
    pub fn idle(&self, known: impl Fn(&str) -> bool) -> Vec<String> {
        let cutting: HashSet<&String> = (self.after.iter())
            .flat_map(|(c, before)| before.iter().filter(|(_, used)| **used).flat_map(move |(b, _)| [b, c]))
            .collect();
        let after = self.after.iter().flat_map(|(c, before)| before.keys().chain([c]));
        let words =
            (self.sides.keys().chain(&self.alone).filter(|w| !known(w))).chain(after.filter(|w| !cutting.contains(w)));
        let kept = self.kept.iter().filter(|(_, used)| !**used).map(|(words, _)| words.replace('\t', " + "));
        let mut idle: Vec<String> = words.cloned().chain(kept).collect();
        idle.sort_unstable();
        idle.dedup();
        idle
    }

    fn keeps(&mut self, words: &[&str]) -> bool {
        self.kept.get_mut(&words.join("\t")).map(|used| *used = true).is_some()
    }

    fn cut_pair(&self, a: &str, b: &str) -> Option<Cut> {
        self.rule(a, b).filter(|_| !self.kept.contains_key(&format!("{a}\t{b}")))
    }

    fn rule(&self, a: &str, b: &str) -> Option<Cut> {
        if self.coarse.contains(a) || self.coarse.contains(b) {
            return Some(if self.alone.contains(a) || self.alone.contains(b) { Cut::Alone } else { Cut::Coarse });
        }
        if self.starts.contains(a) && self.coarse.contains(&[a, b].concat()) {
            return Some(Cut::Spelt);
        }
        let (a, b) = (self.sides.get(a)?, self.sides.get(b)?);
        let lines = a.0 & b.1 | a.1 & b.0;
        (lines != 0).then_some(Cut::Line)
    }
}

/// Why an n-gram is left out: by a line, by an `after` one, for a word alone by `alone` or by `coarse.txt`, or as its words make one of those.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    Line,
    After,
    Alone,
    Coarse,
    Spelt,
}

impl Cut {
    fn name(self) -> &'static str {
        match self {
            Cut::Line => "line",
            Cut::After => "after",
            Cut::Alone => "alone",
            Cut::Coarse => "coarse",
            Cut::Spelt => "spelt",
        }
    }
}

/// What was cut, to be read: the pairs, each with the likeliest n-grams of three it took along.
#[derive(Default)]
pub struct CutList {
    pairs: Vec<([String; 2], Cut, f32)>,
    triples: Vec<([String; 3], Cut, f32)>,
}

impl CutList {
    pub fn add(&mut self, words: &[&str], why: Cut, prob: f32) {
        match words.iter().map(|w| w.to_string()).collect::<Vec<_>>().try_into() {
            Ok(pair) => self.pairs.push((pair, why, prob)),
            Err(words) => self.triples.extend(<[String; 3]>::try_from(words).ok().map(|t| (t, why, prob))),
        }
    }

    /// A line a pair, the commonest first: `a b times-in-1e9-words why example example`; then those of three words no pair
    /// of which is cut, all three in the first field. [prob] is the model's of a word, or of a word after another.
    pub fn text(&self, apart: &Apart, prob: impl Fn(&str, Option<&str>) -> Option<f32>) -> String {
        let pairs: HashMap<(&str, &str), f32> =
            self.pairs.iter().map(|([a, b], _, p)| ((a.as_str(), b.as_str()), *p)).collect();
        let joint = |a: &str, b: &str| {
            let after = pairs.get(&(a, b)).copied().or_else(|| prob(b, Some(a)));
            prob(a, None).zip(after).map_or(f32::NEG_INFINITY, |(a, b)| a + b)
        };
        let mut examples: HashMap<(&str, &str), Vec<(f32, String)>> = HashMap::new();
        let mut lines: Vec<(f32, String, Cut, Vec<String>)> = Vec::new();
        for ([a, b, c], why, p) in &self.triples {
            let at = joint(a, b) + p;
            let mut alone = true;
            for (x, y) in [(a, b), (b, c)] {
                if apart.cut_pair(x, y).is_some() {
                    alone = false;
                    examples.entry((x, y)).or_default().push((at, format!("{a} {b} {c}")));
                }
            }
            if alone {
                lines.push((at, format!("{a} {b} {c}\t"), *why, Vec::new()));
            }
        }
        for ([a, b], why, _) in &self.pairs {
            let mut of = examples.remove(&(a.as_str(), b.as_str())).unwrap_or_default();
            of.sort_by(|x, y| y.0.total_cmp(&x.0).then_with(|| x.1.cmp(&y.1)));
            lines.push((joint(a, b), format!("{a}\t{b}"), *why, of.into_iter().take(2).map(|e| e.1).collect()));
        }
        lines.sort_by(|x, y| y.0.total_cmp(&x.0).then_with(|| x.1.cmp(&y.1)));
        let times = |p: f32| 10f64.powf(p as f64 + 9.0);
        let line = |(p, words, why, of): &(f32, String, Cut, Vec<String>)| {
            format!("{words}\t{:.1}\t{}\t{}\n", times(*p), why.name(), of.join("\t"))
        };
        lines.iter().map(line).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{Apart, Cut, CutList};

    fn apart(text: &str) -> Apart {
        let coarse = ["艹", "操你", "操你妈", "骚货", "强奸"].map(String::from);
        Apart::of(text, "apart.tsv", &coarse).unwrap()
    }

    #[test]
    fn a_coarse_word_joins_nothing_whole_or_put_together() {
        let mut a = apart("joined 强奸\nalone 色图\n");
        for gone in [
            &["艹", "的"][..],
            &["这", "骚货"],
            &["我", "操", "你"],
            &["操", "你", "妈"],
            &["操", "你"],
            &["欧美", "色图"],
        ] {
            assert!(a.cut(gone).is_some(), "{gone:?}");
        }
        for stays in [&["艹"][..], &["操", "作"], &["体", "操", "的"], &["你", "操", "心"], &["涉嫌", "强奸"]]
        {
            assert!(a.cut(stays).is_none(), "{stays:?}");
        }
    }

    #[test]
    fn the_two_sides_of_a_line_are_apart_either_way_round_and_only_next_to_each_other() {
        let mut a = apart("# a comment\n成人 性爱 + 电影 影院\n欧美 日韩 + 日韩 欧美\n");
        for gone in [&["成人", "电影"][..], &["影院", "成人"], &["看", "成人", "电影"], &["欧美", "日韩"]]
        {
            assert!(a.cut(gone).is_some(), "{gone:?}");
        }
        for stays in [&["成人", "教育"][..], &["成人", "性爱"], &["成人", "的", "电影"], &["欧美", "风格"]]
        {
            assert!(a.cut(stays).is_none(), "{stays:?}");
        }
    }

    #[test]
    fn a_line_that_is_none_is_refused() {
        let wrong = |text: &str| Apart::of(text, "apart.tsv", &["艹".to_string()]).err().unwrap().0;
        assert!(wrong("成人 电影").starts_with("apart.tsv:1: expected"));
        assert_eq!(wrong("joined 做爱"), "apart.tsv:1: 做爱 is not in coarse.txt, or joined twice");
        assert_eq!(wrong("alone 艹"), "apart.tsv:1: 艹 is in coarse.txt, or alone twice");
    }

    #[test]
    fn a_pair_kept_together_stays_whatever_the_rules_say_and_its_three_with_it() {
        let mut a = apart("成人 + 电影 在线\nalone 色图\n");
        a.keep("# read\n成人\t电影\n欧美\t色图\n", "together.tsv").unwrap();
        for stays in [&["成人", "电影"][..], &["看", "成人", "电影"], &["成人", "电影", "分级"], &["欧美", "色图"]]
        {
            assert_eq!(a.cut(stays), None, "{stays:?}");
        }
        // the other way round, and beside another pair cut, not
        assert_eq!(a.cut(&["电影", "成人"]), Some(Cut::Line));
        assert_eq!(a.cut(&["在线", "成人", "电影"]), Some(Cut::Line));
        assert_eq!(a.cut(&["欧美", "色图", "的"]), Some(Cut::Alone));
        for wrong in ["成人 电影", "成人\t", "成人\t电影\t片\t的", "成人\t电影\n"] {
            assert!(a.keep(wrong, "together.tsv").unwrap_err().0.starts_with("together.tsv:1: "), "{wrong}");
        }
    }

    #[test]
    fn what_is_cut_is_listed_the_commonest_first_with_its_likeliest_three() {
        let mut a = Apart::of("成人 + 电影\n", "apart.tsv", &["操你妈".to_string()]).unwrap();
        let mut cut = CutList::default();
        for (words, p) in [
            (&["电影", "成人"][..], -3.0),
            (&["成人", "电影"], -1.0),
            (&["成人", "电影", "网"], -2.0),
            (&["看", "成人", "电影"], -0.5),
            (&["成人", "电影", "的"], -1.0),
            (&["操", "你", "妈"], -1.0),
        ] {
            cut.add(words, a.cut(words).unwrap(), p);
        }
        // each word one in a thousand, and any word after another one in a hundred
        let text = cut.text(&a, |_, after| Some(if after.is_some() { -2.0 } else { -3.0 }));
        assert_eq!(
            text,
            "成人\t电影\t100000.0\tline\t成人 电影 的\t看 成人 电影\n\
             操 你 妈\t\t1000.0\tspelt\t\n\
             电影\t成人\t1000.0\tline\t\n"
        );
    }

    #[test]
    fn an_after_line_parts_the_last_two_of_three_whatever_is_before_but_not_the_two_alone() {
        let mut a = apart("after 的 了 + 阴道 逼\n");
        a.keep("女性\t的\t阴道\n", "together.tsv").unwrap();
        for gone in [["姑姑", "的", "阴道"], ["嫂子", "的", "逼"], ["装", "了", "逼"]] {
            assert_eq!(a.cut(&gone), Some(Cut::After), "{gone:?}");
        }
        for stays in [&["的", "阴道"][..], &["的", "阴道", "炎"], &["姑姑", "的", "家"], &["女性", "的", "阴道"]]
        {
            assert_eq!(a.cut(stays), None, "{stays:?}");
        }
    }

    #[test]
    fn lines_that_do_nothing_are_told() {
        let mut a = apart("成人 图区 + 电影\nafter 的 给 + 阴道 胴体\nalone 色图\n");
        a.keep("成人\t电影\n成人\t教育\n女性\t的\t阴道\n成人 电影\t网\n", "together.tsv").unwrap();
        for words in [&["成人", "电影"][..], &["成人", "教育"], &["姑姑", "的", "阴道"]] {
            a.cut(words);
        }
        assert_eq!(
            a.idle(|w| w != "图区"),
            ["图区", "女性 + 的 + 阴道", "成人 + 教育", "成人 电影 + 网", "给", "胴体"]
        );
    }
}
