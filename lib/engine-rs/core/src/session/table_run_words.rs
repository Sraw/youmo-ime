// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The words a run of characters typed one at a time is learned as, with no tap and the first time: what the word
//! model's likeliest split has as words, what it leaves as single characters, and a short run typed alone whole.

use super::table_run::word_like;
use crate::text::Text;
use std::ops::Range;

pub const SHORTEST: usize = 2;
pub const LONGEST: usize = 4;

/// The places in [chars] (one code point each) of what a run of them is learned as, the model splitting their text at
/// [ends] (offsets in the text, 0 and its length included): its words, and what it leaves between them as single
/// characters.
pub fn found(chars: &[Text], ends: &[usize]) -> Vec<Range<usize>> {
    pieces(chars, ends).into_iter().map(|p| p.0).filter(|at| fits(at) && word_like(&chars[at.clone()])).collect()
}

/// The whole of a run typed alone, where the model takes it for more than [found] gives in one.
pub fn whole(chars: &[Text], ends: &[usize]) -> Option<Range<usize>> {
    let all = 0..chars.len();
    (pieces(chars, ends).len() > 1 && fits(&all) && word_like(chars)).then_some(all)
}

fn fits(at: &Range<usize>) -> bool {
    (SHORTEST..=LONGEST).contains(&at.len())
}

// the model's words, those of one character next to each other as one piece, with how many it is of
fn pieces(chars: &[Text], ends: &[usize]) -> Vec<(Range<usize>, usize)> {
    ranges(chars, ends)
        .chunk_by(|x, y| x.1 - x.0 == 1 && y.1 - y.0 == 1)
        .map(|p| (p[0].0..p[p.len() - 1].1, p.len()))
        .collect()
}

// the model's words as character ranges; a character past the BMP the model lacks comes in two halves, one here
fn ranges(chars: &[Text], ends: &[usize]) -> Vec<(usize, usize)> {
    let mut at = Vec::with_capacity(chars.len() + 1);
    let mut offset = 0;
    for c in chars {
        at.push(offset);
        offset += c.len();
    }
    at.push(offset);
    let index = |o: usize| at.iter().position(|&a| a == o);
    let ends: Vec<usize> = ends.iter().filter_map(|&o| index(o)).collect();
    ends.windows(2).map(|w| (w[0], w[1])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::u16s;

    fn chars(s: &str) -> Vec<Text> {
        s.chars().map(|c| u16s(&c.to_string())).collect()
    }

    fn texts(run: &str, at: impl IntoIterator<Item = Range<usize>>) -> Vec<String> {
        let run: Vec<char> = run.chars().collect();
        at.into_iter().map(|at| run[at].iter().collect()).collect()
    }

    #[test]
    fn a_run_gives_the_models_words_and_its_stretches_of_single_characters() {
        let gives = |run: &str, ends: &[usize]| texts(run, found(&chars(run), ends));
        // 去张小明家 is five long; 我们 starts with 我
        assert_eq!(gives("我们去张小明家吃饭", &[0, 2, 3, 4, 5, 6, 7, 9]), ["吃饭"]);
        assert_eq!(gives("回张小明吃饭", &[0, 1, 2, 3, 4, 6]), ["回张小明", "吃饭"]);
        assert_eq!(gives("今天徐静", &[0, 2, 3, 4]), ["今天", "徐静"]);
        // 结束 | 也: 束也 crosses a word's end
        assert_eq!(gives("结束也", &[0, 2, 3]), ["结束"]);
        assert_eq!(gives("今天徐的", &[0, 2, 3, 4]), ["今天"]);
    }

    #[test]
    fn a_run_alone_is_whole_however_the_model_splits_it() {
        let gives = |run: &str, ends: &[usize]| texts(run, whole(&chars(run), ends));
        assert_eq!(gives("赣江公", &[0, 2, 3]), ["赣江公"]);
        assert_eq!(gives("中国人民", &[0, 2, 4]), ["中国人民"]);
        // one word, or single characters all, is what the run ended gives
        assert!(gives("赣江", &[0, 2]).is_empty() && gives("徐静", &[0, 1, 2]).is_empty());
        for (run, ends) in [("赣江的", &[0, 2, 3][..]), ("我赣江", &[0, 1, 3]), ("赣江公园里", &[0, 2, 4, 5])]
        {
            assert!(gives(run, ends).is_empty(), "{run}");
        }
    }
}
