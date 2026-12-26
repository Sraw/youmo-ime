// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::chars::{is_letter, is_upper, lower, lowercase, upper, uppercase};
use super::data::EnglishData;
use super::decoder::{
    EnglishDecoder, EnglishScorer, NINE_KEY_COSTS, TypingCosts, is_nine_digit, nine_key_cost, nine_key_tap,
};
use crate::pinyin::{NineKeyLetters, SlipCost};
use crate::util::java_compare;

const APOSTROPHE: u16 = b'\'' as u16;

/// `NineKeyWords.Found`: a word the nine keys may spell, UTF-16.
#[derive(Clone, Debug, PartialEq)]
pub struct NineFound {
    pub text: Vec<u16>,
    pub score: f32,
    pub completes: bool,
}

/// Words the nine keys may spell for English (`NineKeyWords`), exact length first, in the typed case.
pub struct NineKeyWords<'d, 'a, S> {
    letters: NineKeyLetters,
    // a tap near another key reads it too, as pinyin's nine keys
    pub decoder: EnglishDecoder<'d, 'a, S>,
}

impl<'d, 'a, S: EnglishScorer> NineKeyWords<'d, 'a, S> {
    /// `NineKeyWords.SLIP`: the nine keys' slip cost.
    pub const SLIP: SlipCost = SlipCost { sigma_dp: 10.0, floor: -3.0, legal: -2.0, fixed: -2.0 };

    pub fn new(data: &'d EnglishData<'a>, letters: &NineKeyLetters, slip: SlipCost, score: S) -> Self {
        let costs = TypingCosts { limit: -slip.floor, ..NINE_KEY_COSTS };
        let decoder = EnglishDecoder::new(
            data,
            costs,
            Some(Box::new(nine_key_cost(letters.clone()))),
            Some(Box::new(nine_key_tap(letters.clone(), slip))),
            slip.legal,
            score,
        );
        NineKeyWords { letters: letters.clone(), decoder }
    }

    /// `keys`: the input without apostrophes, in lower case.
    pub fn keys(input: &[u16]) -> Vec<u16> {
        lowercase(&input.iter().copied().filter(|&c| c != APOSTROPHE).collect::<Vec<_>>())
    }

    /// `own`: whether the keys spell a word of [key] or its start.
    pub fn spells(&self, key: &[u16], keys: &[u16]) -> bool {
        key.len() >= keys.len()
            && key.iter().zip(keys).all(|(&meant, &typed)| {
                if is_nine_digit(typed) { self.letters.letters(typed).contains(&meant) } else { meant == typed }
            })
    }

    /// `ordered`: those with each typed apostrophe where it was typed, exact length first, likeliest first.
    pub fn ordered(found: Vec<NineFound>, input: &[u16]) -> Vec<Vec<u16>> {
        let mut kept: Vec<NineFound> = found
            .into_iter()
            .filter(|f| (0..input.len()).all(|i| input[i] != APOSTROPHE || f.text.get(i) == Some(&APOSTROPHE)))
            .collect();
        kept.sort_by(|a, b| a.completes.cmp(&b.completes).then_with(|| java_compare(b.score, a.score)));
        kept.into_iter().map(|f| f.text).collect()
    }

    /// `firstLetters`: each digit as its key's first letter, in [input]'s case.
    pub fn first_letters(&self, input: &[u16], upper: &[bool]) -> Vec<u16> {
        let word: Vec<u16> = input
            .iter()
            .map(|&c| {
                if (b'2' as u16..=b'9' as u16).contains(&c) {
                    self.letters.letters(c).first().map_or(c, |&l| lower(l))
                } else {
                    c
                }
            })
            .collect();
        Self::in_case(&word, input, upper)
    }

    /// `inCase`: [word] in [input]'s case: all Shift, all capitals; else a capital where a key had Shift; never
    /// one taken away (London), nor the first alone given to a word with one inside (iPhone). [shifted]: each key's
    /// Shift, clear past its end.
    pub fn in_case(word: &[u16], input: &[u16], shifted: &[bool]) -> Vec<u16> {
        let capitals: Vec<bool> = (0..input.len())
            .filter(|&i| input[i] != APOSTROPHE)
            .map(|i| shifted.get(i).copied().unwrap_or(false) || is_upper(input[i]))
            .collect();
        if capitals.len() > 1 && capitals.iter().all(|&c| c) {
            return uppercase(word);
        }
        let first_alone = capitals.first() == Some(&true) && !capitals[1..].contains(&true);
        if first_alone && word.iter().skip(1).any(|&c| is_upper(c)) {
            return word.to_vec();
        }
        let mut k = 0;
        let mut out = Vec::with_capacity(word.len());
        for &c in word {
            if !is_letter(c) {
                out.push(c);
                continue;
            }
            out.push(if capitals.get(k).copied().unwrap_or(false) { upper(c) } else { c });
            k += 1;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Words<'d, 'a> = NineKeyWords<'d, 'a, &'d crate::data::NgramModel<'a>>;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn the_typed_case_and_apostrophes_hold() {
        assert_eq!(Words::keys(&u("43'5")), u("435"));
        assert_eq!(Words::in_case(&u("hello"), &u("43556"), &[true, true, true, true, true]), u("HELLO"));
        assert_eq!(Words::in_case(&u("London"), &u("56"), &[]), u("London"));
        assert_eq!(Words::in_case(&u("don't"), &u("36'68"), &[true]), u("Don't"));
        let found = vec![
            NineFound { text: u("good"), score: -3.0, completes: false },
            NineFound { text: u("home"), score: -2.0, completes: false },
            NineFound { text: u("goods"), score: -1.0, completes: true },
            NineFound { text: u("gone"), score: -2.0, completes: false },
        ];
        assert_eq!(Words::ordered(found.clone(), &u("4663")), vec![u("home"), u("gone"), u("good"), u("goods")]);
        assert!(Words::ordered(found, &u("46'63")).is_empty());
    }
}
