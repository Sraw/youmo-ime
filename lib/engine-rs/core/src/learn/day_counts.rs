// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use std::fmt;

/// Counts per typing day, oldest first (`DayCounts`).
#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub struct DayCounts {
    days: Vec<i32>,
    counts: Vec<i32>,
}

impl DayCounts {
    pub fn new() -> Self {
        DayCounts::default()
    }

    pub fn of(pairs: &[(i32, i32)]) -> Self {
        let mut c = DayCounts::new();
        for &(d, n) in pairs {
            c.add(d, n);
        }
        c
    }

    pub fn len(&self) -> usize {
        self.days.len()
    }

    pub fn is_empty(&self) -> bool {
        self.days.is_empty()
    }

    pub fn day(&self, i: usize) -> i32 {
        self.days[i]
    }

    pub fn count(&self, i: usize) -> i32 {
        self.counts[i]
    }

    /// Or `i32::MIN` for none.
    pub fn last_day(&self) -> i32 {
        self.days.last().copied().unwrap_or(i32::MIN)
    }

    /// Negative [n] takes back, never below zero; a day at zero is dropped.
    pub fn add(&mut self, day: i32, n: i32) {
        let mut i = self.days.len() as isize - 1;
        while i >= 0 && self.days[i as usize] > day {
            i -= 1;
        }
        if i >= 0 && self.days[i as usize] == day {
            let at = i as usize;
            self.counts[at] = self.counts[at].wrapping_add(n).clamp(0, i16::MAX as i32);
            if self.counts[at] == 0 {
                self.days.remove(at);
                self.counts.remove(at);
            }
            return;
        }
        if n <= 0 {
            return;
        }
        let at = (i + 1) as usize;
        self.days.insert(at, day);
        self.counts.insert(at, n.min(i16::MAX as i32));
    }

    pub fn sum_from(&self, from: i32) -> i32 {
        let mut sum = 0i32;
        for i in (0..self.days.len()).rev() {
            if self.days[i] < from {
                break;
            }
            sum = sum.wrapping_add(self.counts[i]);
        }
        sum
    }

    /// Returns what the dropped days counted.
    pub fn drop_before(&mut self, from: i32) -> i32 {
        let n = self.days.iter().take_while(|&&d| d < from).count();
        let sum = self.counts[..n].iter().fold(0i32, |a, &c| a.wrapping_add(c));
        self.days.drain(..n);
        self.counts.drain(..n);
        sum
    }
}

/// As Kotlin's `toString`: `[day:count,...]`.
impl fmt::Display for DayCounts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[")?;
        for i in 0..self.len() {
            if i > 0 {
                f.write_str(",")?;
            }
            write!(f, "{}:{}", self.days[i], self.counts[i])?;
        }
        f.write_str("]")
    }
}

impl fmt::Debug for DayCounts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}
