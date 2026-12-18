// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A pack's key settings copied from old to new names as its layout is converted, the old kept (ime-core's
//! `RenamedKeys`); never over the user's; None where nothing changes or the text is not this version's.

use youmo_scene::keys::KeyId;

use crate::key_lists::KeyLists;
use crate::swipe_slots::{SwipeSlots, Way};

/// Old names and their new ones.
pub type Renames = [(String, String)];

/// Whole lists: items, first and marks.
pub fn key_lists(text: &str, renames: &Renames) -> Option<String> {
    let lists = KeyLists::parse(text, true)?;
    let out = renamed_lists(&lists, renames);
    (out != lists).then(|| out.serialize())
}

fn renamed_lists(lists: &KeyLists, renames: &Renames) -> KeyLists {
    let mut out = lists.clone();
    for (old, new) in renames {
        let new = KeyId(new.clone());
        if let Some(list) = lists.get(&KeyId(old.clone()))
            && out.get(&new).is_none()
        {
            out.put(new, list);
        }
    }
    out
}

/// Up and down apart.
pub fn key_swipes(text: &str, renames: &Renames) -> Option<String> {
    let slots = SwipeSlots::parse(text);
    let out = renamed_swipes(&slots, renames);
    (out != slots).then(|| out.serialize())
}

fn renamed_swipes(slots: &SwipeSlots, renames: &Renames) -> SwipeSlots {
    let mut out = slots.clone();
    for (old, new) in renames {
        for way in [Way::Up, Way::Down] {
            out.copy_way(slots, old, new, way);
        }
    }
    out
}

/// A keyboard whose keys got names of their own, the user's settings copied to them once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyCopy {
    /// 乱序17's, once the full keyboard's (`full/h`, now `luan17/h`).
    Luan17,
    /// 笔画's 3×3 by the nine key each sits on (`t9/1`, now `stroke/1`).
    Stroke,
    /// 笔画's 0 by the nine keys' (`fn/zero`, now `stroke/0`). A mark of its own: 0.7.0's test builds have `Stroke`'s from
    /// before 笔画 had a 0, and a 3×3 copied again would undo a reset.
    StrokeZero,
}

impl KeyCopy {
    fn mark(self) -> &'static str {
        match self {
            Self::Luan17 => "luan17",
            Self::Stroke => "stroke",
            Self::StrokeZero => "stroke0",
        }
    }

    fn renames(self) -> Vec<(String, String)> {
        let keys = |from: &str, to: &str, keys: &str| {
            keys.chars().map(|k| (format!("{from}/{k}"), format!("{to}/{k}"))).collect()
        };
        match self {
            Self::Luan17 => keys("full", "luan17", "hszbxmldywjncqgft"),
            Self::Stroke => keys("t9", "stroke", "123456789"),
            Self::StrokeZero => vec![("fn/zero".into(), "stroke/0".into())],
        }
    }

    /// The text to store, None where it stays (copied before, or a later version's). The mark is written even with
    /// nothing to copy, else later edits of the old keys would be copied at the next start.
    pub fn lists(self, text: &str) -> Option<String> {
        let lists = KeyLists::parse(text, true).filter(|l| !l.is_copied(self.mark()))?;
        let mut out = renamed_lists(&lists, &self.renames());
        out.mark_copied(self.mark());
        Some(out.serialize())
    }

    /// As `lists`.
    pub fn swipes(self, text: &str) -> Option<String> {
        if SwipeSlots::is_later(text) {
            return None;
        }
        let slots = Some(SwipeSlots::parse(text)).filter(|s| !s.is_copied(self.mark()))?;
        let mut out = renamed_swipes(&slots, &self.renames());
        out.mark_copied(self.mark());
        Some(out.serialize())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // as ime-core's
    #[test]
    fn a_later_versions_command_goes_along_to_the_new_name() {
        let renames = vec![("full/q".to_string(), "own/q".to_string())];
        let out = key_swipes("@1\tfirst-up\nfull/q.up\tnext_thing\nfull/q.up.look\ttext", &renames);
        let both =
            "@1\tfirst-up\nfull/q.up\tnext_thing\nfull/q.up.look\ttext\nown/q.up\tnext_thing\nown/q.up.look\ttext";
        assert_eq!(out.as_deref(), Some(both));
        assert_eq!(key_swipes("@1\tfirst-up\nfull/q.up\tnext_thing\nown/q.up\tnone", &renames), None, "the user's own");
        assert_eq!(
            key_swipes("@1\tfirst-up\nfull/q.up\tnone\nown/q.up\tnext_thing", &renames),
            None,
            "a later version's too"
        );
    }
}
