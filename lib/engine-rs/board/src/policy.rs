// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the keyboard may do with the field's text (ime-core's `FieldPolicy`): a sensitive field reads nothing for the
//! engine or the [ContextMemory]; a password gets nothing paired or spoken.

use crate::memory::ContextMemory;

/// The engine's `Action::Context` as the field tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToldContext {
    pub before: Vec<u16>,
    pub cleared: bool,
    pub host: bool,
    pub started: bool,
    pub after: Option<Vec<u16>>,
    pub selected: bool,
    pub said: bool,
}

#[derive(Default)]
pub struct FieldPolicy {
    pub memory: ContextMemory,
    password: bool,
    sensitive: bool,
    // no field between finish() and the next focus(): a read queued in the one before reads nothing
    focused: bool,
    field: Option<String>,
    input_method: Option<String>,
}

impl FieldPolicy {
    pub fn new(memory: ContextMemory) -> Self {
        Self { memory, ..Self::default() }
    }

    pub fn password(&self) -> bool {
        self.password
    }

    pub fn sensitive(&self) -> bool {
        self.sensitive
    }

    /// Whether the field's text is read for the engine; None with no field focused.
    pub fn reads(&self) -> Option<bool> {
        self.focused.then_some(!self.sensitive)
    }

    /// Whether it is another field; the same one again (a WebView restart, back from another app) is checked by the
    /// context.
    pub fn focus_another(&mut self, name: &str, password: bool, sensitive: bool) -> bool {
        self.password = password;
        self.sensitive = sensitive || password;
        self.focused = true;
        self.memory.focus((!self.sensitive).then(|| name.to_owned()));
        let another = self.field.as_deref() != Some(name);
        self.field = Some(name.to_owned());
        another
    }

    /// fcitx resets the session it activates, leaving its journal unverified, so the field is told anew; not with no
    /// field focused.
    pub fn input_method_changed(&mut self, im: &str) -> bool {
        let changed = self.focused && self.input_method.as_deref() != Some(im);
        self.input_method = Some(im.to_owned());
        changed
    }

    pub fn finish(&mut self) {
        self.focused = false;
        self.password = false;
        self.sensitive = false;
    }

    /// Not in a password, a raw-key editor, or a phone field (a dialler formats as typed).
    pub fn pairs(&self, auto_pairs: bool, raw_keys: bool, phone: bool) -> bool {
        auto_pairs && !self.password && !raw_keys && !phone
    }

    /// None with no field focused; empty where sensitive or unreadable, so the engine knows it does not know.
    /// `after` is asked only of a field with nothing before and something fresh remembered (a chat once sent).
    pub fn context(
        &mut self,
        now: i64,
        before: impl FnOnce() -> Option<Vec<u16>>,
        after: impl FnOnce() -> Option<Vec<u16>>,
    ) -> Option<Vec<u16>> {
        if !self.focused {
            return None;
        }
        if self.sensitive {
            return Some(Vec::new());
        }
        let Some(text) = before() else { return Some(Vec::new()) };
        Some(self.memory.context(&text, now, after))
    }

    /// [FieldPolicy::context] as told: `after` is read (once) on every report of a non-sensitive field, so what was
    /// written can be checked.
    pub fn told(
        &mut self,
        now: i64,
        before: impl FnOnce() -> Option<Vec<u16>>,
        after: impl FnOnce() -> Option<Vec<u16>>,
        started: bool,
        selected: bool,
    ) -> Option<ToldContext> {
        let mut read: Option<Option<Vec<u16>>> = None;
        let mut after = Some(after);
        let mut asked: Option<Option<Vec<u16>>> = None;
        let mut after_once = || asked.get_or_insert_with(|| after.take().and_then(|a| a())).clone();
        let context = self.context(
            now,
            || {
                let got = before();
                read = Some(got.clone());
                got
            },
            &mut after_once,
        )?;
        let following = if self.sensitive { None } else { after_once() };
        let read = read.flatten();
        Some(ToldContext {
            cleared: !context.is_empty() && read.as_ref().is_some_and(Vec::is_empty),
            before: context,
            host: true,
            started,
            after: following,
            selected,
            said: !self.sensitive && read.is_some(),
        })
    }

    /// This app's own dialogs are sensitive: typing a word to add it would otherwise learn its pieces.
    pub fn own_app(field_package: Option<&str>, own_package: &str) -> bool {
        field_package == Some(own_package)
    }
}
