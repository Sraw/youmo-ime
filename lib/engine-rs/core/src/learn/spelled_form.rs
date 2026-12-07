// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::record::kinds;
use crate::pinyin::NineKeyLetters;
use crate::text::Text;

/// How a code spells a word of its keyboard (`SpelledForm`), told by key count alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpelledForm {
    Full,
    Initials,
    Part,
}

impl SpelledForm {
    /// How [keys] under [kind] spell [reading]; None for one syllable, a kind without readings, fewer keys.
    pub fn of(kind: &[u16], keys: &[u16], reading: &[u16]) -> Option<SpelledForm> {
        if kinds::by_text(kind) || kinds::is_zhuyin(kind) || reading.is_empty() {
            return None;
        }
        let syllables = reading.split(|&c| c == b' ' as u16);
        let (n, letters) = syllables.fold((0, 0), |(n, l), s| (n + 1, l + s.len()));
        let typed = keys.iter().filter(|&&c| c != b'\'' as u16).count();
        Self::of_counts(kinds::is_shuangpin(kind), typed, n, letters)
    }

    pub fn of_counts(shuangpin: bool, n: usize, syllables: usize, letters: usize) -> Option<SpelledForm> {
        if syllables < 2 || n < syllables {
            return None;
        }
        let full = if shuangpin { 2 * syllables } else { letters };
        Some(if n == full {
            SpelledForm::Full
        } else if n == syllables {
            SpelledForm::Initials
        } else {
            SpelledForm::Part
        })
    }

    /// The first key a code of [reading] is filed under: on nine-key and grouped keyboards the reading's first
    /// letter (so 连按 and digits find each other); else the code's first key.
    pub fn filed_under(keyboard: &[u16], keys: &[u16], reading: &[u16]) -> Option<u16> {
        if kinds::is_nine_keys(keyboard) || kinds::is_grouped(keyboard) {
            reading.first().copied()
        } else {
            keys.iter().copied().find(|&c| c != b'\'' as u16)
        }
    }

    /// Whether [keys] on [keyboard] can start each syllable of [reading] in turn (fengh, feng'h, 33644 for feng
    /// hua): a cheap check before walking a word into a level. 双拼 is not checked.
    pub fn spells(keyboard: &[u16], keys: &[u16], reading: &[u16]) -> bool {
        if kinds::is_shuangpin(keyboard) {
            return true;
        }
        let typed: Text = keys.iter().copied().filter(|&c| c != b'\'' as u16).collect();
        let letters: Vec<Text> = typed.iter().map(|&c| Self::nine_key_letters(keyboard, c)).collect();
        let syllables: Vec<&[u16]> = reading.split(|&c| c == b' ' as u16).collect();
        Self::spells_typed(&typed, &letters, &syllables)
    }

    /// [spells](Self::spells) off 双拼, parts precomputed: [typed] keys without separator, [letters] each one's
    /// nine-key letters (empty off them), [syllables] the reading's.
    pub fn spells_typed(typed: &[u16], letters: &[Text], syllables: &[&[u16]]) -> bool {
        struct Walk<'a> {
            typed: &'a [u16],
            letters: &'a [Text],
            syllables: &'a [&'a [u16]],
            // (i, j) already found not to spell: a digit's 3-4 letters would otherwise retry them exponentially
            failed: Vec<bool>,
        }
        impl Walk<'_> {
            fn from(&mut self, i: usize, j: usize) -> bool {
                if j == self.syllables.len() {
                    return i == self.typed.len();
                }
                let at = i * self.syllables.len() + j;
                if self.failed[at] {
                    return false;
                }
                let syl = self.syllables[j];
                let mut k = 0;
                while k < syl.len()
                    && i + k < self.typed.len()
                    && (self.typed[i + k] == syl[k] || self.letters[i + k].contains(&syl[k]))
                {
                    k += 1;
                    if self.from(i + k, j + 1) {
                        return true;
                    }
                }
                self.failed[at] = true;
                false
            }
        }
        let failed = vec![false; (typed.len() + 1) * syllables.len()];
        Walk { typed, letters, syllables, failed }.from(0, 0)
    }

    /// The letters [code] types on [keyboard]'s nine keys or grouped keys; not grouped 双拼, whose rows are filed by
    /// the code itself.
    pub fn nine_key_letters(keyboard: &[u16], code: u16) -> Text {
        if kinds::is_grouped(keyboard) {
            kinds::keys_tag(keyboard)
                .and_then(|tag| NineKeyLetters::filed_as(&tag))
                .map(|k| k.letters(code).to_vec())
                .unwrap_or_default()
        } else if !kinds::is_nine_keys(keyboard) || !(b'2' as u16..=b'9' as u16).contains(&code) {
            Vec::new()
        } else {
            let layout = &keyboard[kinds::nine_keys(&[]).len()..];
            layout
                .split(|&c| c == b',' as u16)
                .nth((code - b'2' as u16) as usize)
                .map(<[u16]>::to_vec)
                .unwrap_or_default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SpelledForm;

    #[test]
    fn a_long_nine_key_reading_is_walked_once_per_place() {
        let u = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
        let abc = u("abc");
        let ba = u("ba");
        // 120 syllables: a walk that branched at each (a letter or two) would not end, one that keeps each place does
        let (zz, many) = (u("zz"), 240);
        let typed = vec![b'2' as u16; many + 2];
        let letters = vec![abc; many + 2];
        let mut syllables: Vec<&[u16]> = vec![&ba; many / 2];
        assert!(!SpelledForm::spells_typed(&typed, &letters, &syllables));
        syllables.push(&zz);
        assert!(!SpelledForm::spells_typed(&typed, &letters, &syllables));
        syllables.pop();
        assert!(SpelledForm::spells_typed(&typed[..many], &letters, &syllables));
        assert!(SpelledForm::spells_typed(&typed[..many / 2], &letters, &syllables));
    }
}
