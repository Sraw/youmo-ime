// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What was last written in each field (ime-core's `ContextMemory`): the engine's context where the field has none (a
//! chat's box cleared after sending), kept while fresh, for the last few fields, in memory only, never of a sensitive
//! field. Kept as read before the cursor plus commits less Backspace, not read back each key (a round trip each).

use crate::text::{is_high_surrogate, is_low_surrogate};

struct Written {
    text: Vec<u16>,
    at: i64,
}

pub struct ContextMemory {
    keep: usize,
    fresh: i64,
    apps: usize,
    /// In order of use (Kotlin's access-ordered `LinkedHashMap`); past `apps`, the first goes.
    written: Vec<(String, Written)>,
    app: Option<String>,
}

impl Default for ContextMemory {
    fn default() -> Self {
        Self::new(Self::KEEP, Self::FRESH_MILLIS, Self::APPS)
    }
}

impl ContextMemory {
    /// As much as the service reads (the engine's `Context::HOST_CHARS`): the context is as long as a field read
    /// whole, so English takes it as no field's start.
    pub const KEEP: usize = 64;

    /// A message answered within half an hour is still the conversation.
    pub const FRESH_MILLIS: i64 = 30 * 60 * 1000;

    pub const APPS: usize = 8;

    pub fn new(keep: usize, fresh: i64, apps: usize) -> Self {
        Self { keep, fresh, apps, written: Vec::new(), app: None }
    }

    /// What it says of itself tells apart the fields one view holds (Compose, a browser).
    pub fn field(app: Option<&str>, id: i32, kind: i32, name: Option<&str>, hint: Option<&str>) -> String {
        format!("{}#{id}#{kind}#{}#{}", app.unwrap_or("null"), name.unwrap_or(""), hint.unwrap_or(""))
    }

    /// None: one whose text is not to be kept.
    pub fn focus(&mut self, app: Option<String>) {
        self.app = app;
    }

    /// Else no need to ask if it is empty.
    pub fn remembers(&mut self, now: i64) -> bool {
        let Some(app) = self.app.clone() else { return false };
        let fresh = self.fresh;
        self.get(&app).is_some_and(|w| now - w.at <= fresh)
    }

    /// Whether something written in the field, however long ago, is there still as far as is known.
    pub fn holds(&self) -> bool {
        self.written.iter().any(|(a, w)| Some(a) == self.app.as_ref() && !w.text.is_empty())
    }

    /// `before` itself, or when empty what was written last, still fresh; `after` asked only then (a round trip).
    pub fn context(&mut self, before: &[u16], now: i64, after: impl FnOnce() -> Option<Vec<u16>>) -> Vec<u16> {
        let Some(app) = self.app.clone() else { return before.to_vec() };
        if !before.is_empty() {
            let keep = self.keep;
            let w = self.remember(&app, now);
            w.text.clear();
            w.text.extend_from_slice(&before[before.len().saturating_sub(keep)..]);
            return before.to_vec();
        }
        if self.remembers(now) {
            let Some(following) = after() else { return before.to_vec() };
            if following.is_empty() {
                return self.get(&app).map(|w| w.text.clone()).unwrap_or_default();
            }
        }
        self.remove(&app);
        before.to_vec()
    }

    /// The cursor after its first `cursor` units (`text`'s end for -1).
    pub fn committed(&mut self, text: &[u16], cursor: i32, now: i64) {
        let Some(app) = self.app.clone() else { return };
        let typed = match usize::try_from(cursor) {
            Ok(c) if c < text.len() => &text[..c],
            _ => text,
        };
        if typed.is_empty() {
            return;
        }
        let keep = self.keep;
        let last = &mut self.remember(&app, now).text;
        last.extend_from_slice(typed);
        if last.len() > keep {
            last.drain(..last.len() - keep);
        }
    }

    /// Of unknown length: what was kept no longer ends the text.
    pub fn cut(&mut self) {
        if let Some(app) = self.app.clone() {
            self.remove(&app);
        }
    }

    pub fn deleted(&mut self) {
        let Some(app) = self.app.clone() else { return };
        let Some(w) = self.get(&app) else { return };
        let last = &mut w.text;
        let n = last.len();
        if n == 0 {
            return;
        }
        let pair = n >= 2 && is_low_surrogate(last[n - 1]) && is_high_surrogate(last[n - 2]);
        last.truncate(n - if pair { 2 } else { 1 });
    }

    /// The selection, or the code point before the cursor.
    pub fn backspace(&mut self, start: i32, end: i32) {
        if start != end {
            self.cut();
        } else if start > 0 {
            self.deleted();
        }
    }

    /// A read counts as a use.
    fn get(&mut self, app: &str) -> Option<&mut Written> {
        let i = self.written.iter().position(|(a, _)| a == app)?;
        let entry = self.written.remove(i);
        self.written.push(entry);
        self.written.last_mut().map(|(_, w)| w)
    }

    fn remember(&mut self, app: &str, now: i64) -> &mut Written {
        if self.get(app).is_none() {
            self.written.push((app.to_owned(), Written { text: Vec::new(), at: now }));
            if self.written.len() > self.apps {
                self.written.remove(0);
            }
        }
        let w = &mut self.written.last_mut().expect("just used").1;
        w.at = now;
        w
    }

    fn remove(&mut self, app: &str) {
        self.written.retain(|(a, _)| a != app);
    }
}
