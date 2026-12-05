// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

/// `Pager`: the page of candidates a session shows, [size] to a page.
#[derive(Clone, Debug)]
pub struct Pager {
    pub size: i32,
    page: i32,
    /// The texts of the page as last shown, for a digit typed on it: the word it showed, though the list read on since.
    pub shown: std::cell::RefCell<Vec<String>>,
}

impl Pager {
    pub fn new(size: i32) -> Self {
        assert!(size >= 1, "page size {size}");
        Pager { size, page: 0, shown: Default::default() }
    }

    pub fn page(&self) -> i32 {
        self.page
    }

    pub fn from(&self) -> i32 {
        self.page * self.size
    }

    pub fn has_previous(&self) -> bool {
        self.page > 0
    }

    pub fn reset(&mut self) {
        self.page = 0;
    }

    /// `at`: where the candidate [on_page] of the page is among them all; -1 past the page.
    pub fn at(&self, on_page: i32) -> i32 {
        if (0..self.size).contains(&on_page) { self.from() + on_page } else { -1 }
    }

    /// `turn(to, has)`.
    pub fn turn_by(&mut self, to: i32, mut has: impl FnMut(i32) -> bool) -> bool {
        if to < 0 || !has(to.wrapping_mul(self.size)) {
            return false;
        }
        self.page = to;
        true
    }

    /// `turn(to, count)`.
    pub fn turn(&mut self, to: i32, count: i32) -> bool {
        self.turn_by(to, |i| i < count)
    }

    /// `keep(shown, has)`.
    pub fn keep_by(&mut self, shown: i32, mut has: impl FnMut(i32) -> bool) {
        self.page = if shown >= 0 && has(shown.wrapping_mul(self.size)) { shown } else { 0 };
    }

    /// `keep(shown, count)`.
    pub fn keep(&mut self, shown: i32, count: i32) {
        self.keep_by(shown, |i| i < count)
    }

    pub fn has_next(&self, count: i32) -> bool {
        self.from() + self.size < count
    }

    /// `of`: the page of [list].
    pub fn of<'a, T>(&self, list: &'a [T]) -> &'a [T] {
        let n = list.len() as i32;
        let a = self.from().min(n) as usize;
        let b = (self.from() + self.size).min(n) as usize;
        &list[a..b]
    }
}
