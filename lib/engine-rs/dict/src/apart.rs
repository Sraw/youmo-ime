// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The n-grams left out of the model as it is compiled: what porn, gambling and drug pages write one after another.

use crate::text::{Result, each_line, ensure};
use std::collections::{HashMap, HashSet};
use youmo_engine::user::source_text::{is_blank, trim};

/// `lexicon/apart.tsv` over the coarse words (`coarse.txt`): an n-gram of two or more is left out when a coarse word is
/// in it or its words put together make one, or when two next to each other are of either side of a line. Left out, its words back
/// off to what each is alone. Whatever holds an n-gram left out is left out too, so no trigram loses its context.
#[derive(Default)]
pub struct Apart {
    coarse: HashSet<String>,
    // what a coarse word of several words may start with
    starts: HashSet<String>,
    // each word's lines: those it is on the left of, those it is on the right of
    sides: HashMap<String, (u64, u64)>,
}

impl Apart {
    /// [text] is `apart.tsv`'s: `a b + c d`; `alone a b`, words that join nothing as the coarse ones; or `joined a b`,
    /// coarse words news and medicine write, joined as any.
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
                }
                return Ok(());
            }
            let sides = line.split_once(" + ");
            ensure!(sides.is_some() && line_of < 64, "expected \"a b + c d\", alone or joined words, 64 lines at most");
            let (left, right) = sides.unwrap_or_default();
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

    /// Whether the n-gram of [words] is left out.
    pub fn leaves_out(&self, words: &[&str]) -> bool {
        words.len() > 1 && (self.is_coarse(words) || self.is_apart(words))
    }

    fn is_coarse(&self, words: &[&str]) -> bool {
        words.iter().any(|w| self.coarse.contains(*w))
            || (0..words.len() - 1).any(|from| {
                self.starts.contains(words[from])
                    && (from + 2..=words.len()).any(|to| self.coarse.contains(&words[from..to].concat()))
            })
    }

    fn is_apart(&self, words: &[&str]) -> bool {
        let sides = |word: &str| self.sides.get(word).copied().unwrap_or_default();
        words.windows(2).any(|pair| {
            let (a, b) = (sides(pair[0]), sides(pair[1]));
            a.0 & b.1 != 0 || a.1 & b.0 != 0
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Apart;

    fn apart(text: &str) -> Apart {
        let coarse = ["艹", "操你", "操你妈", "骚货", "强奸"].map(String::from);
        Apart::of(text, "apart.tsv", &coarse).unwrap()
    }

    #[test]
    fn a_coarse_word_joins_nothing_whole_or_put_together() {
        let a = apart("joined 强奸\nalone 色图\n");
        for gone in [
            &["艹", "的"][..],
            &["这", "骚货"],
            &["我", "操", "你"],
            &["操", "你", "妈"],
            &["操", "你"],
            &["欧美", "色图"],
        ] {
            assert!(a.leaves_out(gone), "{gone:?}");
        }
        for stays in [&["艹"][..], &["操", "作"], &["体", "操", "的"], &["你", "操", "心"], &["涉嫌", "强奸"]]
        {
            assert!(!a.leaves_out(stays), "{stays:?}");
        }
    }

    #[test]
    fn the_two_sides_of_a_line_are_apart_either_way_round_and_only_next_to_each_other() {
        let a = apart("# a comment\n成人 性爱 + 电影 影院\n欧美 日韩 + 日韩 欧美\n");
        for gone in [&["成人", "电影"][..], &["影院", "成人"], &["看", "成人", "电影"], &["欧美", "日韩"]]
        {
            assert!(a.leaves_out(gone), "{gone:?}");
        }
        for stays in [&["成人", "教育"][..], &["成人", "性爱"], &["成人", "的", "电影"], &["欧美", "风格"]]
        {
            assert!(!a.leaves_out(stays), "{stays:?}");
        }
    }

    #[test]
    fn a_line_that_is_none_is_refused() {
        let wrong = |text: &str| Apart::of(text, "apart.tsv", &["艹".to_string()]).err().unwrap().0;
        assert!(wrong("成人 电影").starts_with("apart.tsv:1: expected"));
        assert_eq!(wrong("joined 做爱"), "apart.tsv:1: 做爱 is not in coarse.txt, or joined twice");
        assert_eq!(wrong("alone 艹"), "apart.tsv:1: 艹 is in coarse.txt, or alone twice");
    }
}
