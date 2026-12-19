// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The words a run of characters typed one at a time is learned as, with no tap: the word model's likeliest split
//! says where words end, so only its own words and stretches it leaves as single characters can be learned; a stretch
//! waits unseen till it is seen again among other characters.

use super::table_word_offers::word_like;
use crate::text::Text;
use crate::util::LinkedMap;
use std::collections::BTreeSet;

/// Stretches waiting at most: the least lately seen goes first.
pub const STAGED: usize = 256;
pub const SHORTEST: usize = 2;
pub const LONGEST: usize = 4;
/// Sightings of a stretch, and different characters on each side across them, before it is learned.
pub const SEEN: u32 = 2;
pub const SIDES: usize = 2;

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

/// Stretches seen, not yet learned.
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
        s.before.insert(before.to_vec());
        s.after.insert(after.to_vec());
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

    pub fn is_empty(&self) -> bool {
        self.stretches.is_empty()
    }
}

/// [chars] (one code point each) as the model splits their text at [ends] (offsets in the text, 0 and its length
/// included): its words of [SHORTEST] to [LONGEST] characters, and each stretch of that many single characters with
/// the characters beside it.
pub fn found(chars: &[Text], ends: &[usize]) -> Vec<(Found, Text, Text)> {
    // the model's words as character ranges
    let mut at = Vec::with_capacity(chars.len() + 1);
    let mut offset = 0;
    for c in chars {
        at.push(offset);
        offset += c.len();
    }
    at.push(offset);
    let index = |o: usize| at.iter().position(|&a| a == o);
    let mut words: Vec<(usize, usize)> = Vec::new();
    for w in ends.windows(2) {
        let (Some(a), Some(b)) = (index(w[0]), index(w[1])) else { return Vec::new() };
        words.push((a, b));
    }
    let side = |i: Option<usize>| i.and_then(|i| chars.get(i)).cloned().unwrap_or_default();
    let mut out = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let (a, b) = words[i];
        if b - a > 1 {
            let part = &chars[a..b];
            if (SHORTEST..=LONGEST).contains(&(b - a)) && word_like(part) {
                out.push((Found::Word(part.concat()), side(a.checked_sub(1)), side(Some(b))));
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
            out.push((Found::Stretch(part.concat()), side(a.checked_sub(1)), side(Some(b))));
        }
        i = j;
    }
    out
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
        let texts: Vec<_> = got.iter().map(|(f, _, _)| f.clone()).collect();
        // 去张小明家 is five long; 我们 starts with 我
        assert_eq!(texts, vec![Found::Word(u16s("吃饭"))]);
        let run3 = chars("回张小明吃饭");
        let got = found(&run3, &[0, 1, 2, 3, 4, 6]);
        assert_eq!(got[0], (Found::Stretch(u16s("回张小明")), Text::new(), u16s("吃")));
    }

    #[test]
    fn a_half_word_never_comes_out_of_the_split() {
        // 结束 | 也: 束也 crosses a word's end
        let got = found(&chars("结束也"), &[0, 2, 3]);
        assert_eq!(got, vec![(Found::Word(u16s("结束")), Text::new(), u16s("也"))]);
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
    fn the_stage_keeps_the_latest_seen() {
        let mut s = Staged::default();
        for i in 0..=STAGED as u32 {
            s.seen(&u16s(&format!("{}{}", char::from_u32(0x4e00 + i).unwrap(), "子")), &[], &[]);
        }
        assert_eq!(s.len(), STAGED);
        assert!(!s.stretches.contains_key(&u16s("一子")));
    }
}
