// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::pinyin::Touch;

const APOSTROPHE: u16 = b'\'' as u16;

/// The keys of the word being typed, each with its tap and Shift (`TypedKeys`), edited only here so they keep in
/// step. Keys are UTF-16 units.
#[derive(Clone, Debug, Default)]
pub struct TypedKeys {
    keys: Vec<u16>,
    touches: Vec<Option<Touch>>,
    // a BitSet's bits: past the end, clear
    upper: Vec<bool>,
}

impl TypedKeys {
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub fn keys(&self) -> &[u16] {
        &self.keys
    }

    /// Whether key [i] had Shift.
    pub fn upper(&self, i: usize) -> bool {
        self.upper.get(i).copied().unwrap_or(false)
    }

    /// The keys with Shift, as the BitSet's set bits.
    pub fn upper_bits(&self) -> Vec<usize> {
        (0..self.upper.len()).filter(|&i| self.upper[i]).collect()
    }

    fn set_upper(&mut self, i: usize, on: bool) {
        if i >= self.upper.len() {
            if !on {
                return;
            }
            self.upper.resize(i + 1, false);
        }
        self.upper[i] = on;
    }

    pub fn insert(&mut self, at: usize, c: u16, touch: Option<Touch>) {
        for i in (at + 1..=self.keys.len()).rev() {
            let shifted = self.upper(i - 1);
            self.set_upper(i, shifted);
        }
        self.set_upper(at, false);
        self.keys.insert(at, c);
        self.touches.insert(at, touch);
    }

    pub fn append(&mut self, c: u16, upper: bool, touch: Option<Touch>) {
        self.set_upper(self.keys.len(), upper);
        self.keys.push(c);
        self.touches.push(touch);
    }

    pub fn delete_at(&mut self, at: usize) {
        let length = self.keys.len();
        for i in at..length - 1 {
            let shifted = self.upper(i + 1);
            self.set_upper(i, shifted);
        }
        self.set_upper(length - 1, false);
        self.keys.remove(at);
        self.touches.remove(at);
    }

    pub fn set(&mut self, text: &[u16]) {
        self.upper.clear();
        self.keys = text.to_vec();
        self.touches = vec![None; text.len()];
    }

    pub fn clear(&mut self) {
        self.keys.clear();
        self.touches.clear();
        self.upper.clear();
    }

    /// `keyTouches`: each key's tap but an apostrophe's; None where no key has one.
    pub fn key_touches(&self) -> Option<Vec<Option<Touch>>> {
        if self.touches.iter().all(Option::is_none) {
            return None;
        }
        Some((0..self.keys.len()).filter(|&i| self.keys[i] != APOSTROPHE).map(|i| self.touches[i].clone()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(dx: f32) -> Option<Touch> {
        Some(Touch { dx, dy: 0.0, width_dp: 40.0, height_dp: 56.0, stacked: false, near: Vec::new() })
    }

    #[test]
    fn each_key_keeps_its_place_through_edits() {
        let mut keys = TypedKeys::default();
        keys.insert(0, b'd' as u16, at(0.1));
        keys.insert(1, b't' as u16, None);
        keys.insert(1, b'o' as u16, at(0.3));
        keys.insert(2, b'\'' as u16, None);
        assert_eq!(String::from_utf16_lossy(keys.keys()), "do't");
        assert_eq!(keys.key_touches(), Some(vec![at(0.1), at(0.3), None]));
        keys.delete_at(0);
        assert_eq!(keys.key_touches(), Some(vec![at(0.3), None]));
        keys.set(&"hello".encode_utf16().collect::<Vec<_>>());
        assert_eq!(keys.key_touches(), None);
        keys.clear();
        assert!(keys.is_empty() && keys.key_touches().is_none());
    }

    #[test]
    fn a_later_keys_shift_moves_with_it_as_keys_before_it_come_and_go() {
        let mut keys = TypedKeys::default();
        keys.append(b'4' as u16, false, None);
        keys.append(b'3' as u16, true, None);
        keys.delete_at(0);
        assert_eq!(keys.upper_bits(), vec![0]);
        keys.insert(0, b'9' as u16, None);
        assert_eq!(keys.upper_bits(), vec![1]);
        keys.set(&[b'h' as u16, b'i' as u16]);
        assert!(keys.upper_bits().is_empty());
    }
}
