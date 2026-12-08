// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `<app keyboard>|<id>@<stamp>` (ime-core's `KeyboardNames`): a replaced file is a new keyboard; switching goes by the
//! whole name.

use crate::im_keyboards::CustomChoice;

const SEPARATOR: char = '|';

/// `custom` None: the app's own layout.
pub fn of(name: &str, custom: Option<&CustomChoice>) -> String {
    custom.map_or_else(|| name.into(), |c| format!("{name}{SEPARATOR}{}@{}", c.id, c.stamp))
}

pub fn base(name: &str) -> &str {
    name.split_once(SEPARATOR).map_or(name, |(base, _)| base)
}

/// `id@stamp`; None for none.
pub fn custom(name: &str) -> Option<&str> {
    name.split_once(SEPARATOR).map(|(_, custom)| custom).filter(|c| !c.is_empty())
}

fn id(custom: &str) -> &str {
    custom.rsplit_once('@').map_or(custom, |(id, _)| id)
}

/// Any stamp.
pub fn same_layout(name: &str, other: &str) -> bool {
    custom(name).map(id) == Some(id(other))
}

/// Another stamp of the same id (replaced since); the same stamp stays, or a number board's pads would drop each other.
pub fn stale(name: &str, other: &str) -> bool {
    same_layout(name, other) && custom(name) != Some(other)
}
