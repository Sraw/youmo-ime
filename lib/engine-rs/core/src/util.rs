// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Java collections whose order reaches the engine's output.

use std::borrow::Borrow;
use std::collections::HashMap;
use std::hash::Hash;

/// `LinkedHashMap`: iterates in insertion order; putting a key again keeps its place.
#[derive(Clone, Debug)]
pub struct LinkedMap<K, V> {
    slots: Vec<Option<(K, V)>>,
    at: HashMap<K, usize>,
}

impl<K, V> Default for LinkedMap<K, V> {
    fn default() -> Self {
        LinkedMap { slots: Vec::new(), at: HashMap::new() }
    }
}

impl<K: Hash + Eq + Clone, V> LinkedMap<K, V> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.at.len()
    }

    pub fn is_empty(&self) -> bool {
        self.at.is_empty()
    }

    pub fn get<Q: Hash + Eq + ?Sized>(&self, k: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        self.at.get(k).and_then(|&i| self.slots[i].as_ref()).map(|(_, v)| v)
    }

    pub fn contains_key<Q: Hash + Eq + ?Sized>(&self, k: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.at.contains_key(k)
    }

    /// The value it had.
    pub fn insert(&mut self, k: K, v: V) -> Option<V> {
        if let Some(&i) = self.at.get(&k) {
            return self.slots[i].as_mut().map(|s| std::mem::replace(&mut s.1, v));
        }
        self.at.insert(k.clone(), self.slots.len());
        self.slots.push(Some((k, v)));
        None
    }

    /// `getOrPut`.
    pub fn entry_or(&mut self, k: K, v: impl FnOnce() -> V) -> &mut V {
        let i = match self.at.get(&k) {
            Some(&i) => i,
            None => {
                self.at.insert(k.clone(), self.slots.len());
                self.slots.push(Some((k, v())));
                self.slots.len() - 1
            }
        };
        &mut self.slots[i].as_mut().unwrap().1
    }

    pub fn remove(&mut self, k: &K) -> Option<V> {
        let i = self.at.remove(k)?;
        let v = self.slots[i].take().map(|(_, v)| v);
        if self.slots.len() > 32 && self.at.len() < self.slots.len() / 2 {
            self.compact();
        }
        v
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&K, &V) -> bool) {
        let gone: Vec<K> = self.iter().filter(|(k, v)| !keep(k, v)).map(|(k, _)| k.clone()).collect();
        for k in gone {
            self.remove(&k);
        }
    }

    fn compact(&mut self) {
        self.slots.retain(Option::is_some);
        for (i, s) in self.slots.iter().enumerate() {
            if let Some((k, _)) = s {
                *self.at.get_mut(k).unwrap() = i;
            }
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.slots.iter().filter_map(|s| s.as_ref().map(|(k, v)| (k, v)))
    }

    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.iter().map(|(k, _)| k)
    }

    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.iter().map(|(_, v)| v)
    }

    pub fn clear(&mut self) {
        self.slots.clear();
        self.at.clear();
    }
}

/// `java.util.Random`: its 48-bit generator, for a sample that must be the JVM's.
pub struct JavaRandom {
    seed: u64,
}

impl JavaRandom {
    const MULTIPLIER: u64 = 0x5_DEEC_E66D;
    const MASK: u64 = (1 << 48) - 1;

    pub fn new(seed: i64) -> Self {
        JavaRandom { seed: (seed as u64 ^ Self::MULTIPLIER) & Self::MASK }
    }

    fn next(&mut self, bits: u32) -> i32 {
        self.seed = (self.seed.wrapping_mul(Self::MULTIPLIER).wrapping_add(0xB)) & Self::MASK;
        (self.seed >> (48 - bits)) as i32
    }

    pub fn next_double(&mut self) -> f64 {
        let high = (self.next(26) as i64) << 27;
        (high + self.next(27) as i64) as f64 * (1.0 / (1u64 << 53) as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_random_doubles() {
        // new java.util.Random(42).nextDouble(), twice
        let mut r = JavaRandom::new(42);
        assert_eq!(r.next_double(), 0.7275636800328681);
        assert_eq!(r.next_double(), 0.6832234717598454);
    }

    #[test]
    fn keeps_insertion_order() {
        let mut m = LinkedMap::new();
        for i in 0..100 {
            m.insert(i, i);
        }
        for i in 0..90 {
            m.remove(&i);
        }
        m.insert(95, 0);
        m.insert(5, 5);
        assert_eq!(m.keys().copied().collect::<Vec<_>>(), [90, 91, 92, 93, 94, 95, 96, 97, 98, 99, 5]);
        assert_eq!(m.get(&95), Some(&0));
    }
}
