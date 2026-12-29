// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the keyboard may do with the field's text (ime-core's `FieldPolicy`): a sensitive field reads nothing for the
//! engine or the [FieldWritten]; a password gets nothing paired or spoken.

use crate::written::FieldWritten;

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
    pub written: FieldWritten,
    password: bool,
    sensitive: bool,
    // no field between finish() and the next focus(): a read queued in the one before reads nothing
    focused: bool,
    field: Option<String>,
    input_method: Option<String>,
}

impl FieldPolicy {
    pub fn new(written: FieldWritten) -> Self {
        Self { written, ..Self::default() }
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
        self.written.focus((!self.sensitive).then(|| name.to_owned()));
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

    /// None with no field focused; empty where sensitive or unreadable, so the engine knows it does not know. `before`
    /// and `after` are read on every report of a non-sensitive field, so what was written can be checked. Of a message
    /// sent only that it was is told (`cleared`), never its text: what stands in the field is all the context there is.
    pub fn told(
        &mut self,
        before: impl FnOnce() -> Option<Vec<u16>>,
        after: impl FnOnce() -> Option<Vec<u16>>,
        started: bool,
        selected: bool,
    ) -> Option<ToldContext> {
        if !self.focused {
            return None;
        }
        let (before, after) = if self.sensitive { (None, None) } else { (before(), after()) };
        let mut cleared = false;
        match (before.as_deref(), after.as_deref()) {
            (Some([]), Some([])) => cleared = self.written.holds(),
            (Some([]), Some(_)) => self.written.cut(),
            (Some([]) | None, _) => {}
            (Some(text), _) => self.written.shown(text),
        }
        Some(ToldContext {
            cleared,
            host: true,
            started,
            after,
            selected,
            said: before.is_some(),
            before: before.unwrap_or_default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    // (why, what is done after it was written, what is read before and after the cursor, what is told: before it, and
    // whether the field was cleared)
    // @Uat("PY-75")
    #[test]
    fn a_field_emptied_of_what_was_written_is_cleared_and_has_no_context() {
        type Meanwhile = fn(&mut FieldWritten);
        type Row<'a> = (&'a str, Meanwhile, (Option<&'a str>, Option<&'a str>), (&'a str, bool));
        let rows: [Row<'_>; 8] = [
            ("sent", |_| {}, (Some(""), Some("")), ("", true)),
            ("a selection deleted", |w| w.backspace(0, 2), (Some(""), Some("")), ("", false)),
            ("each deleted", |w| w.deleted(2), (Some(""), Some("")), ("", false)),
            ("one deleted", |w| w.backspace(2, 2), (Some(""), Some("")), ("", true)),
            ("text after the cursor", |_| {}, (Some(""), Some("好")), ("", false)),
            ("what is after not said", |_| {}, (Some(""), None), ("", false)),
            ("not said", |_| {}, (None, Some("")), ("", false)),
            ("there still", |_| {}, (Some("打了"), Some("")), ("打了", false)),
        ];
        for (why, meanwhile, (before, after), (context, cleared)) in rows {
            let mut p = FieldPolicy::default();
            p.focus_another("chat", false, false);
            p.written.committed(&u("打了"), -1);
            meanwhile(&mut p.written);
            let told = p.told(|| before.map(u), || after.map(u), false, false).unwrap();
            assert_eq!((told.before, told.cleared), (u(context), cleared), "{why}");
        }
    }

    #[test]
    fn the_text_of_a_password_or_private_field_is_not_even_read() {
        for (password, sensitive) in [(true, false), (false, true)] {
            let mut p = FieldPolicy::default();
            p.focus_another("login", password, sensitive);
            let read = || -> Option<Vec<u16>> { panic!("read: password {password}, sensitive {sensitive}") };
            let told = p.told(read, read, true, false).unwrap();
            assert_eq!((told.before, told.after, told.said), (u(""), None, false));
        }
    }
}
