// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The words a run of characters typed one at a time is learned as, with no tap: the word model's likeliest split
//! says where words end, so only its own words and stretches it leaves as single characters can be learned; a stretch
//! waits unseen till it is seen again among other characters.

use super::table_run::{no_end, no_start, word_like};
use crate::learn::state::MAX_SPLIT;
use crate::text::Text;
use crate::util::LinkedMap;
use std::collections::BTreeSet;
use std::ops::Range;

/// Stretches waiting at most: the least lately seen goes first.
pub const STAGED: usize = 256;
pub const SHORTEST: usize = 2;
pub const LONGEST: usize = 4;
/// The most words 笔画 recalls of one run.
pub const RECALLED: usize = 2;
/// Sightings of a stretch, and different characters on each side across them, before it is learned.
pub const SEEN: u32 = 2;
pub const SIDES: usize = 2;
/// Characters a stretch may not start or end with: grammar more often than part of a name or term.
pub const FUNCTION: &str = "的了是在和与就也都把被着过吗呢吧啊";
/// How far (log10 pointwise mutual information) the weakest join inside a stretch must beat the stronger join to the
/// characters beside it, each time it is seen (set on docsa alone, dev/eval-080-learning/after.md).
pub const GAP: f32 = 0.3;

/// What a run gives to learn.
#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    /// One of the word model's words.
    Word(Text),
    /// A stretch of the model's single characters, learned once seen enough.
    Stretch(Text),
}

#[derive(Default)]
struct Sightings {
    seen: u32,
    before: BTreeSet<Text>,
    after: BTreeSet<Text>,
}

/// Stretches seen, not yet learned, each with at most [SIDES] characters a side: more would only be written out.
#[derive(Default)]
pub struct Staged {
    stretches: LinkedMap<Text, Sightings>,
}

impl Staged {
    /// [text] seen between [before] and [after] (empty at the run's ends, one kind each); whether it is to be learned
    /// now, when it leaves the stage.
    pub fn seen(&mut self, text: &[u16], before: &[u16], after: &[u16]) -> bool {
        let mut s = self.stretches.remove(&text.to_vec()).unwrap_or_default();
        s.seen += 1;
        for (side, c) in [(&mut s.before, before), (&mut s.after, after)] {
            if side.len() < SIDES {
                side.insert(c.to_vec());
            }
        }
        if s.seen >= SEEN && s.before.len() >= SIDES && s.after.len() >= SIDES {
            return true;
        }
        if self.stretches.len() >= STAGED {
            let oldest = self.stretches.keys().next().cloned();
            if let Some(o) = oldest {
                self.stretches.remove(&o);
            }
        }
        self.stretches.insert(text.to_vec(), s);
        false
    }

    pub fn len(&self) -> usize {
        self.stretches.len()
    }

    /// Sightings that [seen] in turn leaves the stage as it is, the least lately seen stretch first: as many as the
    /// sides need, and enough to count as [SEEN] once it was.
    pub fn sightings(&self) -> Vec<(Text, Text, Text)> {
        let mut out = Vec::new();
        for (text, s) in self.stretches.iter() {
            let (before, after): (Vec<_>, Vec<_>) = (s.before.iter().collect(), s.after.iter().collect());
            let n = before.len().max(after.len()).max(s.seen.min(SEEN) as usize);
            for i in 0..n {
                let side = |v: &[&Text]| v.get(i.min(v.len().saturating_sub(1))).map_or(Text::new(), |t| (*t).clone());
                out.push((text.clone(), side(&before), side(&after)));
            }
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        self.stretches.is_empty()
    }
}

/// Whether [text] starts or ends with one of [FUNCTION].
pub fn function_edged(text: &[u16]) -> bool {
    let chars: Vec<char> = char::decode_utf16(text.iter().copied()).filter_map(Result::ok).collect();
    [chars.first(), chars.last()].into_iter().flatten().any(|c| FUNCTION.contains(*c))
}

/// Whether [text]'s characters hold together under [log_prob] (log10, of a text by itself) more than they hold to
/// [before] and [after] (one character each, or empty at a run's end): the weakest join inside beats the stronger join
/// outside by [GAP]. A join's score is its pointwise mutual information; a run's end holds to nothing.
pub fn cohesive(text: &[u16], before: &[u16], after: &[u16], log_prob: impl Fn(&[u16]) -> f32) -> bool {
    let chars: Vec<Text> = char::decode_utf16(text.iter().copied())
        .map(|c| {
            let mut b = [0u16; 2];
            c.unwrap_or(char::REPLACEMENT_CHARACTER).encode_utf16(&mut b).to_vec()
        })
        .collect();
    let (Some(first), Some(last)) = (chars.first(), chars.last()) else { return false };
    let join = |a: &[u16], b: &[u16]| log_prob(&[a, b].concat()) - log_prob(a) - log_prob(b);
    let inner = chars.windows(2).map(|w| join(&w[0], &w[1])).fold(f32::INFINITY, f32::min);
    let sides = [(before, first.as_slice()), (last.as_slice(), after)];
    let outer = sides.iter().filter(|(a, b)| !a.is_empty() && !b.is_empty()).map(|(a, b)| join(a, b));
    let outer = outer.fold(f32::NEG_INFINITY, f32::max);
    inner - outer >= GAP
}

/// [chars] (one code point each) as the model splits their text at [ends] (offsets in the text, 0 and its length
/// included): its words of [SHORTEST] to [LONGEST] characters, and each stretch of that many single characters with
/// the characters beside it, then its place in [chars].
pub fn found(chars: &[Text], ends: &[usize]) -> Vec<(Found, Text, Text, Range<usize>)> {
    let words = ranges(chars, ends);
    let side = |i: Option<usize>| i.and_then(|i| chars.get(i)).cloned().unwrap_or_default();
    let mut out = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let (a, b) = words[i];
        if b - a > 1 {
            let part = &chars[a..b];
            if (SHORTEST..=LONGEST).contains(&(b - a)) && word_like(part) {
                out.push((Found::Word(part.concat()), side(a.checked_sub(1)), side(Some(b)), a..b));
            }
            i += 1;
            continue;
        }
        let mut j = i;
        while j < words.len() && words[j].1 - words[j].0 == 1 {
            j += 1;
        }
        let (a, b) = (words[i].0, words[j - 1].1);
        let part = &chars[a..b];
        if (SHORTEST..=LONGEST).contains(&(b - a)) && word_like(part) {
            out.push((Found::Stretch(part.concat()), side(a.checked_sub(1)), side(Some(b)), a..b));
        }
        i = j;
    }
    out
}

/// What 笔画's 分词 recalls of a run, split as for [found]: each stretch of single characters, its grammar's characters
/// at either end off it (甜王 of 甜王来了), and each of the model's words with a character past the BMP, which the
/// strokes' dictionary has not, each with its place in [chars]. The last [RECALLED], a run being mostly words the
/// dictionary has.
pub fn recalled(chars: &[Text], ends: &[usize]) -> Vec<(Text, Range<usize>)> {
    let mut out = Vec::new();
    for stretch in ranges(chars, ends).chunk_by(|x, y| x.1 - x.0 == 1 && y.1 - y.0 == 1) {
        let (mut a, mut b) = (stretch[0].0, stretch[stretch.len() - 1].1);
        if stretch[0].1 - a > 1 {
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
            out.push((chars[a..b].concat(), a..b));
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

    #[test]
    fn a_run_gives_the_models_words_and_its_stretches_of_single_characters() {
        let run = chars("我们去张小明家吃饭");
        let ends = [0, 2, 3, 4, 5, 6, 7, 9];
        let got = found(&run, &ends);
        let texts: Vec<_> = got.iter().map(|f| f.0.clone()).collect();
        // 去张小明家 is five long; 我们 starts with 我
        assert_eq!(texts, vec![Found::Word(u16s("吃饭"))]);
        let run3 = chars("回张小明吃饭");
        let got = found(&run3, &[0, 1, 2, 3, 4, 6]);
        assert_eq!(got[0], (Found::Stretch(u16s("回张小明")), Text::new(), u16s("吃"), 0..4));
    }

    #[test]
    fn strokes_recall_the_stretches_less_their_grammar_and_the_words_past_the_bmp() {
        let recalls = |run: &str, ends: &[usize]| -> Vec<String> {
            recalled(&chars(run), ends).iter().map(|t| String::from_utf16_lossy(&t.0)).collect()
        };
        assert_eq!(recalls("甜王来了", &[0, 1, 2, 4]), ["甜王"]);
        assert_eq!(recalls("我找甜王来了", &[0, 1, 2, 3, 4, 5, 6]), ["找甜王"]);
        assert_eq!(recalls("中国甜王记食坊", &[0, 2, 3, 4, 5, 6, 7]), ["甜王记食坊"]);
        assert_eq!(recalls("甜王中国李四吃饭张五", &[0, 1, 2, 4, 5, 6, 8, 9, 10]), ["李四", "张五"]);
        assert_eq!(recalls("中国𬌗王", &[0, 2, 5]), ["𬌗王"]);
        // the model's halves of one it lacks
        assert_eq!(recalls("中国𬌗王", &[0, 2, 3, 4, 5]), ["𬌗王"]);
        assert!(recalls("我的了", &[0, 1, 2, 3]).is_empty() && recalls("三四", &[0, 1, 2]).is_empty());
    }

    #[test]
    fn a_half_word_never_comes_out_of_the_split() {
        // 结束 | 也: 束也 crosses a word's end
        let got = found(&chars("结束也"), &[0, 2, 3]);
        assert_eq!(got, vec![(Found::Word(u16s("结束")), Text::new(), u16s("也"), 0..2)]);
    }

    #[test]
    fn a_stretch_is_learned_seen_twice_with_two_characters_on_each_side() {
        let mut s = Staged::default();
        let t = u16s("张小明");
        assert!(!s.seen(&t, &u16s("找"), &u16s("说")));
        assert!(!s.seen(&t, &u16s("找"), &u16s("来")));
        assert!(s.seen(&t, &Text::new(), &u16s("来")));
        assert!(s.is_empty());
    }

    #[test]
    fn a_stretch_among_many_characters_on_one_side_is_two_sightings_and_still_waits_for_the_other_side() {
        let mut s = Staged::default();
        let t = u16s("张小明");
        for before in chars("找叫去问和给让喊请带") {
            assert!(!s.seen(&t, &before, &u16s("说")));
        }
        let sightings = s.sightings();
        assert_eq!(sightings.len(), SIDES);
        let mut again = Staged::default();
        for (text, before, after) in &sightings {
            assert!(!again.seen(text, before, after));
        }
        assert_eq!(again.sightings(), sightings);
        assert!(again.seen(&t, &u16s("找"), &u16s("来")) && s.seen(&t, &u16s("找"), &u16s("来")));
    }

    #[test]
    fn a_stretch_starting_or_ending_with_a_function_character_is_not_staged() {
        assert!(function_edged(&u16s("了张")));
        assert!(function_edged(&u16s("小明的")));
        assert!(!function_edged(&u16s("张小明")));
    }

    // each character 1 in 100; 张小 and 小明 1 in 1,000 (log10 PMI 1), anything else as likely as its parts apart
    fn made_up(t: &[u16]) -> f32 {
        let n = String::from_utf16_lossy(t).chars().count() as f32;
        let joined = ["张小", "小明", "张小明"].iter().filter(|w| String::from_utf16_lossy(t).contains(**w)).count();
        -2.0 * n + joined.min(2) as f32 * 1.0
    }

    #[test]
    fn a_stretch_is_staged_when_its_characters_hold_together_more_than_to_their_neighbours() {
        assert!(cohesive(&u16s("张小明"), &u16s("找"), &u16s("说"), made_up));
        assert!(cohesive(&u16s("张小明"), &[], &[], made_up));
        // 找张 holds as well as the joins inside
        let held = |t: &[u16]| made_up(t) + if String::from_utf16_lossy(t).contains("找张") { 1.0 } else { 0.0 };
        assert!(!cohesive(&u16s("张小明"), &u16s("找"), &u16s("说"), held));
        // 明 holds to the 小 before it, not to 说
        assert!(!cohesive(&u16s("明说"), &u16s("小"), &[], made_up));
    }

    #[test]
    fn the_stage_keeps_the_latest_seen() {
        let mut s = Staged::default();
        for i in 0..=STAGED as u32 {
            s.seen(&u16s(&format!("{}{}", char::from_u32(0x4e00 + i).unwrap(), "子")), &[], &[]);
        }
        assert_eq!(s.len(), STAGED);
        assert!(!s.stretches.contains_key(&u16s("一子")));
    }
}
