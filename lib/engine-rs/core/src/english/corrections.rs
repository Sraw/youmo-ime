// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Text here is UTF-16, as the Kotlin strings it ports are cut and compared.

/// `Corrections.Made`: [word] committed for [typed] after [lead], by commits [seqs] (EnglishUser.commit).
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    pub typed: Vec<u16>,
    pub word: Vec<u16>,
    pub lead: Vec<u16>,
    pub field_start: bool,
    pub seqs: Vec<i64>,
}

/// `Corrections.Found`.
#[derive(Clone, Copy, Debug)]
pub struct Found<'c> {
    pub made: &'c Made,
    pub spaced: bool,
}

impl Found<'_> {
    pub fn length(&self) -> usize {
        self.made.word.len() + usize::from(self.spaced)
    }
}

/// A field's last few corrections, so a tap right after one offers the typed word back (`Corrections`); known
/// by the text before it, so the same word elsewhere is not taken for it.
#[derive(Clone, Debug, Default)]
pub struct Corrections {
    made: Vec<Made>,
}

impl Corrections {
    /// `Corrections.SIZE`.
    pub const SIZE: usize = 8;
    /// `Corrections.LEAD`.
    pub const LEAD: usize = 16;

    pub fn add(&mut self, m: Made) {
        self.made.push(m);
        if self.made.len() > Self::SIZE {
            self.made.remove(0);
        }
    }

    pub fn remove(&mut self, m: &Made) {
        if let Some(i) = self.made.iter().position(|x| x == m) {
            self.made.remove(i);
        }
    }

    pub fn clear(&mut self) {
        self.made.clear();
    }

    /// `made`: a correction a backspace may take back; kept for a later tap only if [learning] and its lead is known.
    pub fn made(
        &mut self,
        typed: &[u16],
        word: &[u16],
        lead: (Vec<u16>, bool),
        seqs: Vec<i64>,
        learning: bool,
    ) -> Option<Made> {
        if word == typed {
            return None;
        }
        let m = Made { typed: typed.to_vec(), word: word.to_vec(), lead: lead.0, field_start: lead.1, seqs };
        if learning && (!m.lead.is_empty() || m.field_start) {
            self.add(m.clone());
        }
        Some(m)
    }

    /// `at`: the correction that ends [before], with its space or not.
    pub fn at(&self, before: &[u16]) -> Option<Found<'_>> {
        let spaced = before.last() == Some(&(b' ' as u16));
        let end = if spaced { &before[..before.len() - 1] } else { before };
        let m = self.made.iter().rev().find(|m| fits(m, end))?;
        Some(Found { made: m, spaced })
    }

    /// `Corrections.lead`: the end of the text before the cursor as the session knows it, and whether that is all.
    pub fn lead(recent: &[u16], cleared_at: i32, start_known: bool) -> (Vec<u16>, bool) {
        let own = if cleared_at >= 0 { &recent[cleared_at as usize..] } else { recent };
        let whole = (start_known || cleared_at >= 0) && own.len() <= Self::LEAD;
        (own[own.len().saturating_sub(Self::LEAD)..].to_vec(), whole)
    }
}

fn fits(m: &Made, end: &[u16]) -> bool {
    let tail: Vec<u16> = m.lead.iter().chain(&m.word).copied().collect();
    if m.field_start { end == tail.as_slice() } else { end.ends_with(&tail) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn made(word: &str, lead: &str) -> Made {
        Made { typed: u("x"), word: u(word), lead: u(lead), field_start: false, seqs: Vec::new() }
    }

    #[test]
    fn found_right_before_the_cursor_with_its_space_or_not() {
        let mut c = Corrections::default();
        let the = made("the", "I fed ");
        c.add(the.clone());
        assert_eq!(c.at(&u("I fed the ")).unwrap().made, &the);
        assert_eq!(c.at(&u("I fed the ")).unwrap().length(), 4);
        assert_eq!(c.at(&u("Yes, I fed the")).unwrap().length(), 3);
        assert!(c.at(&u("I saw the ")).is_none());
        assert!(c.at(&u("I fed the cat ")).is_none());
        c.remove(&the);
        assert!(c.at(&u("I fed the ")).is_none());
    }

    #[test]
    fn a_correction_with_nothing_known_before_it_is_kept_only_at_the_fields_start() {
        let mut c = Corrections::default();
        assert_eq!(c.made(&u("teh"), &u("the"), (u(""), false), Vec::new(), true).unwrap().word, u("the"));
        assert!(c.at(&u("so the ")).is_none());
        assert!(c.at(&u("the ")).is_none());
        c.made(&u("teh"), &u("the"), (u(""), true), Vec::new(), true);
        assert!(c.at(&u("the")).is_some());
        assert!(c.at(&u("so the ")).is_none());
        c.clear();
        assert!(c.made(&u("teh"), &u("the"), (u("I fed "), false), Vec::new(), false).is_some());
        assert!(c.at(&u("I fed the ")).is_none());
        assert!(c.made(&u("the"), &u("the"), (u("I fed "), false), Vec::new(), true).is_none());
    }

    #[test]
    fn only_the_last_few_are_kept() {
        let mut c = Corrections::default();
        for i in 0..=Corrections::SIZE {
            c.add(made(&format!("w{i}"), "a "));
        }
        assert!(c.at(&u("a w0 ")).is_none());
        assert_eq!(
            c.at(&u(&format!("a w{} ", Corrections::SIZE))).unwrap().made.word,
            u(&format!("w{}", Corrections::SIZE))
        );
    }

    #[test]
    fn the_lead_is_the_fields_own_text_cut_at_lead() {
        let long = "a".repeat(Corrections::LEAD + 4);
        let tail = u(&long[4..]);
        assert_eq!(Corrections::lead(&u("I fed "), -1, false), (u("I fed "), false));
        assert_eq!(Corrections::lead(&u("I fed "), -1, true), (u("I fed "), true));
        assert_eq!(Corrections::lead(&u("sent. I fed "), 6, false), (u("I fed "), true));
        assert_eq!(Corrections::lead(&u("sent. "), 6, false), (u(""), true));
        assert_eq!(Corrections::lead(&u(&long), -1, true), (tail.clone(), false));
        assert_eq!(Corrections::lead(&u(&format!("x {long}")), 2, false), (tail, false));
    }
}
