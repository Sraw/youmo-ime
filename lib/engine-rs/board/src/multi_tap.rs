// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 连按 on the nine keys (ime-core's `MultiTap`): a key pressed again in time is its next letter, round again (4 4 is
//! h); the engine takes it as typed, not as keys (a learned 广告 overrode the h).

use youmo_scene::kt::OMap;

#[derive(Default)]
pub struct MultiTap {
    // ms; 0 is off
    timeout: i64,
    key: Option<u16>,
    count: usize,
    at: i64,
    /// Set by whoever commits it: the next press takes back this, not the letter mapped anew (1's marks remap after a
    /// commit).
    pub typed: String,
    /// The map the run's first press typed with, kept for the run (半角 after a digit would make 1's run , then 。).
    pub marks: OMap<String, String>,
}

impl MultiTap {
    /// 0 is off. Times are the touches'.
    pub fn new(timeout_ms: i64) -> Self {
        Self { timeout: timeout_ms, ..Self::default() }
    }

    /// None: the key, any of its letters; else the letter replacing the last press.
    pub fn press(&mut self, key: u16, letters: &[u16], time: i64) -> Option<u16> {
        self.count = self.count_at(key, time);
        if self.count <= 1 {
            self.typed.clear();
            self.marks.clear();
        }
        self.key = Some(key);
        self.at = time;
        letter(letters, self.count)
    }

    /// Nothing noted: for the key's preview.
    pub fn peek(&self, key: u16, letters: &[u16], time: i64) -> Option<u16> {
        letter(letters, self.count_at(key, time))
    }

    /// The next press is a key of its own.
    pub fn reset(&mut self) {
        *self = Self::new(self.timeout);
    }

    fn count_at(&self, key: u16, time: i64) -> usize {
        let again = self.timeout > 0 && self.key == Some(key) && (0..=self.timeout).contains(&(time - self.at));
        if again { self.count + 1 } else { 1 }
    }
}

fn letter(letters: &[u16], count: usize) -> Option<u16> {
    (count > 1 && !letters.is_empty()).then(|| letters[(count - 1) % letters.len()])
}
