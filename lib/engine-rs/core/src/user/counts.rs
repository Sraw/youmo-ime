// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

const INITIAL: usize = 64;
const EMPTY: i64 = i64::MIN;

/// Counts by a long key in open addressing (`Counts`): slot for slot as the Kotlin table, so what walks it ([for_each],
/// [any]) goes in the same order.
#[derive(Clone, Debug)]
pub struct Counts {
    keys: Vec<i64>,
    values: Vec<f32>,
    pub size: usize,
}

impl Default for Counts {
    fn default() -> Self {
        Counts { keys: vec![EMPTY; INITIAL], values: vec![0.0; INITIAL], size: 0 }
    }
}

impl Counts {
    pub fn new() -> Self {
        Counts::default()
    }

    pub fn get(&self, key: i64) -> f32 {
        self.get_or(key, 0.0)
    }

    pub fn get_or(&self, key: i64, default: f32) -> f32 {
        let mask = self.keys.len() - 1;
        let mut i = slot(key, mask);
        loop {
            let k = self.keys[i];
            if k == key {
                return self.values[i];
            }
            if k == EMPTY {
                return default;
            }
            i = (i + 1) & mask;
        }
    }

    pub fn add(&mut self, key: i64, count: f32) {
        // the slot first: taking it may resize
        let i = self.slot_of(key);
        self.values[i] += count;
    }

    pub fn set(&mut self, key: i64, count: f32) {
        let i = self.slot_of(key);
        self.values[i] = count;
    }

    fn slot_of(&mut self, key: i64) -> usize {
        assert!(key != EMPTY, "key {key}");
        if (self.size + 1) * 4 > self.keys.len() * 3 {
            self.resize(self.keys.len() * 2);
        }
        let mask = self.keys.len() - 1;
        let mut i = slot(key, mask);
        while self.keys[i] != EMPTY && self.keys[i] != key {
            i = (i + 1) & mask;
        }
        if self.keys[i] == EMPTY {
            self.keys[i] = key;
            self.size += 1;
        }
        i
    }

    pub fn any(&self, mut test: impl FnMut(i64) -> bool) -> bool {
        self.keys.iter().any(|&k| k != EMPTY && test(k))
    }

    pub fn for_each(&self, mut visit: impl FnMut(i64, f32)) {
        for (i, &k) in self.keys.iter().enumerate() {
            if k != EMPTY {
                visit(k, self.values[i]);
            }
        }
    }

    pub fn clear(&mut self) {
        *self = Counts::default();
    }

    /// Drops the counts [drop] says; seldom done, so a rebuild.
    pub fn remove_if(&mut self, mut drop: impl FnMut(i64) -> bool) {
        let len = self.keys.len();
        let keys = std::mem::replace(&mut self.keys, vec![EMPTY; len]);
        let values = std::mem::replace(&mut self.values, vec![0.0; keys.len()]);
        self.size = 0;
        for (i, &k) in keys.iter().enumerate() {
            if k != EMPTY && !drop(k) {
                self.add(k, values[i]);
            }
        }
    }

    fn resize(&mut self, capacity: usize) {
        let keys = std::mem::replace(&mut self.keys, vec![EMPTY; capacity]);
        let values = std::mem::replace(&mut self.values, vec![0.0; capacity]);
        self.size = 0;
        for (i, &k) in keys.iter().enumerate() {
            if k != EMPTY {
                self.add(k, values[i]);
            }
        }
    }
}

fn slot(key: i64, mask: usize) -> usize {
    // the golden ratio: spreads keys differing in low bits
    let h = key.wrapping_mul(-0x61c8_8646_80b5_83eb);
    ((h as u64 >> 32) as usize) & mask
}

#[cfg(test)]
mod tests {
    use super::Counts;

    #[test]
    fn counts_grow_and_drop() {
        let mut c = Counts::new();
        for k in 0..200i64 {
            c.add(k << 32 | k, 1.0);
        }
        c.add(5 << 32 | 5, 2.0);
        assert_eq!((c.size, c.get(5 << 32 | 5), c.get(7), c.get_or(7, f32::NAN).is_nan()), (200, 3.0, 0.0, true));
        c.remove_if(|k| k & 1 == 1);
        assert_eq!((c.size, c.get(4 << 32 | 4), c.get(5 << 32 | 5)), (100, 1.0, 0.0));
        let mut n = 0;
        c.for_each(|_, v| n += v as i32);
        assert!(n == 100 && c.any(|k| k == 2 << 32 | 2));
    }
}
