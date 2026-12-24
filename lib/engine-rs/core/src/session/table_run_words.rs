// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The words a run of characters typed one at a time is learned as, with no tap and the first time: what the word
//! model's likeliest split has as words, what it leaves as single characters, and a short run typed alone whole.

use super::table_run::{no_end, no_start, word_like};
use crate::learn::state::MAX_SPLIT;
use crate::text::Text;
use std::ops::Range;

pub const SHORTEST: usize = 2;
pub const LONGEST: usize = 4;
/// The most words 笔画 recalls of one run.
pub const RECALLED: usize = 2;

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

/// What 笔画's 分词 recalls of a run, split as for [found]: each stretch of single characters, its grammar's characters
/// at either end off it (甜王 of 甜王来了), and each of the model's words with a character past the BMP, which the
/// strokes' dictionary has not. The last [RECALLED], a run being mostly words the dictionary has.
pub fn recalled(chars: &[Text], ends: &[usize]) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    for (Range { start: mut a, end: mut b }, singles) in pieces(chars, ends) {
        if singles == 1 && b - a > 1 {
            if chars[a..b].iter().all(|c| c.len() == 1) {
                continue;
            }
        } else {
            while a < b && no_start(&chars[a]) {
                a += 1;
            }
            while a < b && no_end(&chars[b - 1]) {
                b -= 1;
            }
        }
        if (SHORTEST..=MAX_SPLIT).contains(&(b - a)) && word_like(&chars[a..b]) {
            out.push(a..b);
        }
    }
    out.split_off(out.len().saturating_sub(RECALLED))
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

    #[test]
    fn strokes_recall_the_stretches_less_their_grammar_and_the_words_past_the_bmp() {
        let recalls = |run: &str, ends: &[usize]| -> Vec<String> { texts(run, recalled(&chars(run), ends)) };
        assert_eq!(recalls("甜王来了", &[0, 1, 2, 4]), ["甜王"]);
        assert_eq!(recalls("我找甜王来了", &[0, 1, 2, 3, 4, 5, 6]), ["找甜王"]);
        assert_eq!(recalls("中国甜王记食坊", &[0, 2, 3, 4, 5, 6, 7]), ["甜王记食坊"]);
        assert_eq!(recalls("甜王中国李四吃饭张五", &[0, 1, 2, 4, 5, 6, 8, 9, 10]), ["李四", "张五"]);
        assert_eq!(recalls("中国𬌗王", &[0, 2, 5]), ["𬌗王"]);
        // the model's halves of one it lacks
        assert_eq!(recalls("中国𬌗王", &[0, 2, 3, 4, 5]), ["𬌗王"]);
        assert!(recalls("我的了", &[0, 1, 2, 3]).is_empty() && recalls("三四", &[0, 1, 2]).is_empty());
    }
}
