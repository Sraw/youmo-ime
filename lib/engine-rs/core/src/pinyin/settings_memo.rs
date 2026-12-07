// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::Fuzzy;
use std::sync::{Arc, Mutex};

/// The last few values made per settings (`SettingsMemo`): every change of settings or words makes the sessions
/// anew, and a segmenter's tables take long to build.
pub(crate) struct SettingsMemo<K, V> {
    capacity: usize,
    // least recently used first
    held: Mutex<Vec<(K, Arc<V>)>>,
}

impl<K: PartialEq, V> SettingsMemo<K, V> {
    pub(crate) const fn new(capacity: usize) -> Self {
        SettingsMemo { capacity, held: Mutex::new(Vec::new()) }
    }

    /// Made under the lock: a caller waits for another thread's build rather than building twice.
    pub(crate) fn get(&self, key: K, make: impl FnOnce() -> V) -> Arc<V> {
        let mut held = self.held.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(i) = held.iter().position(|(k, _)| *k == key) {
            let e = held.remove(i);
            let v = e.1.clone();
            held.push(e);
            return v;
        }
        let v = Arc::new(make());
        held.push((key, v.clone()));
        if held.len() > self.capacity {
            held.remove(0);
        }
        v
    }
}

/// [fuzzy] as a set: a key the same in any order.
pub(crate) fn fuzzy_set(fuzzy: &[Fuzzy]) -> Vec<Fuzzy> {
    let mut f = fuzzy.to_vec();
    f.sort_unstable();
    f.dedup();
    f
}

#[cfg(test)]
mod tests {
    use super::SettingsMemo;
    use std::sync::Arc;

    #[test]
    fn keeps_the_last_used_few() {
        let memo = SettingsMemo::new(2);
        let one = memo.get(1, || "one");
        assert!(Arc::ptr_eq(&one, &memo.get(1, || "again")));
        memo.get(2, || "two");
        memo.get(1, || "again");
        memo.get(3, || "three");
        assert_eq!(*memo.get(1, || "again"), "one");
        assert_eq!(*memo.get(2, || "made anew"), "made anew");
    }
}
