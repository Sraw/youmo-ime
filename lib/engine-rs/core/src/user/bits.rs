// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

/// `java.util.BitSet`: unset past its end.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BitSet {
    words: Vec<u64>,
}

impl BitSet {
    pub fn new() -> Self {
        BitSet::default()
    }

    pub fn get(&self, i: i32) -> bool {
        if i < 0 {
            return false;
        }
        let i = i as usize;
        self.words.get(i >> 6).is_some_and(|w| w & (1 << (i & 63)) != 0)
    }

    pub fn set(&mut self, i: i32) {
        // as usize, a negative index would ask for ~2^61 bytes and abort past any catch_unwind
        if i < 0 {
            return;
        }
        let i = i as usize;
        if self.words.len() <= i >> 6 {
            self.words.resize((i >> 6) + 1, 0);
        }
        self.words[i >> 6] |= 1 << (i & 63);
    }

    pub fn clear_bit(&mut self, i: i32) {
        if i < 0 {
            return;
        }
        let i = i as usize;
        if let Some(w) = self.words.get_mut(i >> 6) {
            *w &= !(1 << (i & 63));
        }
    }

    pub fn set_to(&mut self, i: i32, on: bool) {
        if on { self.set(i) } else { self.clear_bit(i) }
    }

    /// [from, to).
    pub fn set_range(&mut self, from: i32, to: i32) {
        for i in from..to {
            self.set(i);
        }
    }

    pub fn clear(&mut self) {
        self.words.clear();
    }

    pub fn or(&mut self, other: &BitSet) {
        if self.words.len() < other.words.len() {
            self.words.resize(other.words.len(), 0);
        }
        self.words.iter_mut().zip(&other.words).for_each(|(w, o)| *w |= o);
    }

    pub fn is_empty(&self) -> bool {
        self.words.iter().all(|&w| w == 0)
    }

    pub fn cardinality(&self) -> usize {
        self.words.iter().map(|w| w.count_ones() as usize).sum()
    }

    /// The first set bit from [from] on, or -1.
    pub fn next_set_bit(&self, from: i32) -> i32 {
        let from = from.max(0) as usize;
        let mut w = from >> 6;
        if w >= self.words.len() {
            return -1;
        }
        let mut bits = self.words[w] & (u64::MAX << (from & 63));
        loop {
            if bits != 0 {
                return (w * 64 + bits.trailing_zeros() as usize) as i32;
            }
            w += 1;
            if w >= self.words.len() {
                return -1;
            }
            bits = self.words[w];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::BitSet;

    #[test]
    fn sets_and_finds_as_java() {
        let mut b = BitSet::new();
        assert!(b.is_empty() && b.next_set_bit(0) == -1);
        b.set(3);
        b.set(200);
        assert!(b.get(3) && !b.get(4) && b.get(200) && !b.get(5000) && !b.get(-1));
        assert_eq!((b.next_set_bit(0), b.next_set_bit(4), b.next_set_bit(201)), (3, 200, -1));
        b.clear_bit(3);
        assert_eq!((b.next_set_bit(0), b.cardinality()), (200, 1));
    }

    #[test]
    fn a_negative_index_is_ignored() {
        let mut b = BitSet::new();
        b.set(-1);
        b.set_range(-3, 2);
        b.clear_bit(-1);
        assert_eq!((b.cardinality(), b.next_set_bit(0), b.words.len()), (2, 0, 1));
    }
}
