// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Whether what was written in each field is there still, as far as is known (ime-core's `FieldWritten`): one read empty
//! that held some was cleared by its app, a chat's message sent. A count for the last few fields, never the text, and
//! none of a sensitive field; not read back each key (a round trip each).

pub struct FieldWritten {
    apps: usize,
    /// Code points before the cursor, in order of use (Kotlin's access-ordered `LinkedHashMap`); past `apps`, the first
    /// goes.
    written: Vec<(String, usize)>,
    app: Option<String>,
}

impl Default for FieldWritten {
    fn default() -> Self {
        Self::new(Self::APPS)
    }
}

impl FieldWritten {
    pub const APPS: usize = 8;

    pub fn new(apps: usize) -> Self {
        Self { apps, written: Vec::new(), app: None }
    }

    /// What it says of itself tells apart the fields one view holds (Compose, a browser).
    pub fn field(app: Option<&str>, id: i32, kind: i32, name: Option<&str>, hint: Option<&str>) -> String {
        format!("{}#{id}#{kind}#{}#{}", app.unwrap_or("null"), name.unwrap_or(""), hint.unwrap_or(""))
    }

    /// None: one of which nothing is to be kept.
    pub fn focus(&mut self, app: Option<String>) {
        self.app = app;
    }

    /// Whether something written in the field, however long ago, is there still as far as is known.
    pub fn holds(&self) -> bool {
        self.written.iter().any(|(a, n)| Some(a) == self.app.as_ref() && *n > 0)
    }

    /// `before` is what the field says is before the cursor, not empty.
    pub fn shown(&mut self, before: &[u16]) {
        if let Some(n) = self.count() {
            *n = code_points(before);
        }
    }

    /// The cursor after its first `cursor` units (`text`'s end for -1).
    pub fn committed(&mut self, text: &[u16], cursor: i32) {
        let typed = match usize::try_from(cursor) {
            Ok(c) if c < text.len() => &text[..c],
            _ => text,
        };
        if typed.is_empty() {
            return;
        }
        if let Some(n) = self.count() {
            *n += code_points(typed);
        }
    }

    /// Of unknown length: nothing is known to be left.
    pub fn cut(&mut self) {
        self.written.retain(|(a, _)| Some(a) != self.app.as_ref());
    }

    pub fn deleted(&mut self, code_points: usize) {
        if self.holds() {
            if let Some(n) = self.count() {
                *n = n.saturating_sub(code_points);
            }
        }
    }

    /// The selection, or the code point before the cursor.
    pub fn backspace(&mut self, start: i32, end: i32) {
        if start != end {
            self.cut();
        } else if start > 0 {
            self.deleted(1);
        }
    }

    fn count(&mut self) -> Option<&mut usize> {
        let app = self.app.as_ref()?;
        let entry = match self.written.iter().position(|(a, _)| a == app) {
            Some(i) => self.written.remove(i),
            None => (app.clone(), 0),
        };
        self.written.push(entry);
        if self.written.len() > self.apps {
            self.written.remove(0);
        }
        self.written.last_mut().map(|(_, n)| n)
    }
}

fn code_points(text: &[u16]) -> usize {
    char::decode_utf16(text.iter().copied()).count()
}
