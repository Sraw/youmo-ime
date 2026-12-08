// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Whether two starts are in one field (ime-core's `VoiceCommit.sameField` and `FieldTrack`).

/// As `ContextMemory`'s field is named, so the inputs one view holds (a WebView's) are told apart.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Field {
    pub package: Option<String>,
    pub id: i32,
    pub input_type: i32,
    pub name: Option<String>,
    pub hint: Option<String>,
}

const NO_ID: i32 = -1;

/// By app, view id and traits, not the editor's own object (a restart gives a new one); an unset id (0, -1) tells
/// nothing, the same object (`identical`) always does.
pub fn same_field(said: Option<&Field>, now: Option<&Field>, identical: bool) -> bool {
    identical || said.is_some_and(|f| now == Some(f) && f.id != 0 && f.id != NO_ID)
}

/// Whether the keys start in the field they last started in: by the same editor object, else by app, view id, input
/// type, field name and hint. An unset id (a WebView made in code) counts only so or on a restart with all of them
/// alike, so leaving such a view and coming back starts anew; a list's rows sharing one id are taken as one field.
#[derive(Default)]
pub struct FieldTrack {
    last: Option<Field>,
}

impl FieldTrack {
    /// `identical`: the same editor object as the last start.
    pub fn started(&mut self, field: Field, identical: bool, restarting: bool) -> bool {
        let same = same_field(self.last.as_ref(), Some(&field), identical)
            || (restarting && self.last.as_ref() == Some(&field));
        self.last = Some(field);
        same
    }
}
