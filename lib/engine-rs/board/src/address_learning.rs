// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! When a left address field is learned (ime-core's `AddressLearning`): as another field starts, and only if the user changed
//! its text. The same field (keyboard reshown, screen turned, the app restarting it) is one of the same name with its last-seen
//! text: one view's fields share a name, so a jump between them is another field. App-filled text is not the user's. Addresses
//! forgotten in settings since the field started are not learned again. Nothing is kept of a field not learned from.

use youmo_scene::kt::trim;

use crate::address_book::AddressField;

/// `started`: the app's, not learned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Left {
    pub field: AddressField,
    pub text: String,
    pub started: String,
}

/// What was read of a field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Read {
    /// Nothing could be.
    Nothing,
    /// More than is read.
    TooLong,
    Text(String),
}

impl Read {
    fn text(self) -> Option<String> {
        if let Self::Text(text) = self { Some(text) } else { None }
    }
}

#[derive(Clone, Debug, Default)]
pub struct AddressLearning {
    // the field started last, as the context memory names it
    name: Option<String>,
    field: Option<AddressField>,
    started: Option<String>,
    seen: Option<String>,
    // nothing read yet of the field (the connection gave nothing): its first read is how it started
    unread: bool,
    // the settings' count of forgettings as the field started
    cleared: i32,
}

impl AddressLearning {
    /// `field` None for no address field or one not learned from. Returns the field before, if another, to learn.
    pub fn start(&mut self, name: &str, field: Option<AddressField>, read: Read, cleared: i32) -> Option<Left> {
        if self.same_field(name, field, &read) {
            // forgotten since the field started: what it holds now as if it had started with it
            if cleared != self.cleared {
                self.cleared = cleared;
                self.started = self.seen.clone();
            }
            self.seen(read);
            return None;
        }
        let left = self.left().filter(|_| cleared == self.cleared);
        let unread = field.is_some() && read == Read::Nothing;
        let started = read.text().filter(|_| field.is_some());
        *self = Self { name: Some(name.into()), field, seen: started.clone(), started, unread, cleared };
        left
    }

    /// The field started last, its text as last seen (or nothing read, now or before): not another.
    pub fn same_field(&self, name: &str, field: Option<AddressField>, read: &Read) -> bool {
        let same_text = match read {
            Read::Nothing => true,
            Read::TooLong => self.seen.is_none(),
            Read::Text(text) => self.seen.as_ref() == Some(text),
        };
        field.is_some() && field == self.field && self.name.as_deref() == Some(name) && (self.unread || same_text)
    }

    pub fn seen(&mut self, read: Read) {
        if self.field.is_none() || read == Read::Nothing {
            return;
        }
        self.seen = read.text();
        if std::mem::take(&mut self.unread) {
            self.started = self.seen.clone();
        }
    }

    /// Its text, changed by the user, and not blank.
    pub fn left(&self) -> Option<Left> {
        let text = self.seen.clone().filter(|t| !trim(t).is_empty() && self.seen != self.started)?;
        Some(Left { field: self.field?, text, started: self.started.clone().unwrap_or_default() })
    }

    /// [Self::left], nothing forgotten since the field started.
    pub fn held(&self, cleared: i32) -> Option<Left> {
        self.left().filter(|_| cleared == self.cleared)
    }

    /// The keyboard going away: the field as left, then none.
    pub fn end(&mut self, cleared: i32) -> Option<Left> {
        let left = self.held(cleared);
        *self = Self { unread: self.unread, cleared: self.cleared, ..Self::default() };
        left
    }
}
