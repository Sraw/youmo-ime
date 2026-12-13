// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The lift after a vertical swipe on a key (ime-core's `KeySwipe`): each key has an up and a down slot, 上滑 and 下滑
//! each on or off. A character key swiped a way that is off or to an empty slot types itself here (a touch that left
//! its key is no tap); both ways off, a swipe off is how a press is taken back. A function key is left as it was. Swiped
//! and back is cancelled.

use youmo_engine::phrase::{Now, TextVariables};

use crate::glide::Ways;
use crate::shortcut::{KeyCommand, KeyShortcut};
use crate::swipe_slots::{SwipeOrientation, SwipeSlot, SwipeSlots};

/// A key as its swipes see it. `has_first`: its long press has a first ([SwipeSlot::First]'s).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwipedKey {
    pub char: bool,
    pub up: SwipeSlot,
    pub down: SwipeSlot,
    pub has_first: bool,
}

impl SwipedKey {
    /// A key no layout names (a panel's, 注音九键's ˉ): its first the way `orientation` puts presets, flipped with them;
    /// no corner.
    pub fn unnamed(orientation: SwipeOrientation, has_first: bool) -> Self {
        let (up, down) = match orientation {
            SwipeOrientation::FirstUp => (SwipeSlot::First, SwipeSlot::Empty),
            SwipeOrientation::FirstDown => (SwipeSlot::Empty, SwipeSlot::First),
        };
        Self { char: true, up, down, has_first }
    }
}

/// The ways of `key` the user set to a text or a command, of `ways` on: swiped so, the key's own wins over 笔画筛选's
/// stroke. Presets (长按首选, the key's shortcut) and empty slots leave the stroke drawn.
pub fn own_ways(slots: &SwipeSlots, key: &str, ways: Ways) -> Ways {
    let own = |up| {
        slots.is_set(key, up) && matches!(slots.resolve(key, up), SwipeSlot::Text { .. } | SwipeSlot::Command { .. })
    };
    Ways { up: ways.up && own(true), down: ways.down && own(false) }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Symbol,
    /// Never [KeyShortcut::None].
    Shortcut(KeyShortcut),
    Tap,
    /// The key's tap neither.
    Cancel,
    /// The key's own handling (a tap, or nothing) stands.
    None,
    /// Neither the swipe nor the tap: one that would edit while something is typed ([guard]).
    Swallowed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Preview {
    Own,
    Symbol,
    Shortcut(KeyShortcut),
}

impl Preview {
    pub(crate) fn is(&self, command: KeyCommand) -> bool {
        *self == Self::Shortcut(KeyShortcut::Command(command))
    }
}

/// A lift, as its touch's event has it.
#[derive(Clone, Copy, Debug)]
pub struct Lift {
    pub total_y: i32,
    pub swiped: bool,
    pub consumed: bool,
    pub cancelled: bool,
}

/// In a `password` field a command reading the field is not run; a variables text that fills nothing is an empty slot.
pub fn decide(key: &SwipedKey, ways: Ways, lift: Lift, password: bool, now: &dyn Fn() -> Now) -> Outcome {
    // both off is 0.5.0's 禁用: no swipe on any key, a function key's tap kept as a character key's is
    if lift.consumed || lift.cancelled || ways.all_off() || (!lift.swiped && lift.total_y == 0) {
        return Outcome::None;
    }
    let (slot, on) = match lift.total_y {
        0 => return Outcome::Cancel,
        ..0 => (&key.up, ways.up),
        _ => (&key.down, ways.down),
    };
    // a slot with nothing: a character key's tap, a function key as it was
    let nothing = if key.char { Outcome::Tap } else { Outcome::None };
    match slot {
        _ if !on => nothing,
        SwipeSlot::First if key.has_first => Outcome::Symbol,
        SwipeSlot::First | SwipeSlot::Empty => nothing,
        SwipeSlot::Text { text, variables: true, .. } if TextVariables::expand(text, &now()).is_empty() => nothing,
        SwipeSlot::Command { command, .. } if password && command.reads_field() => Outcome::Cancel,
        SwipeSlot::Text { .. } | SwipeSlot::Command { .. } => Outcome::Shortcut(slot.shortcut()),
    }
}

/// What its lift would do.
pub fn preview(key: &SwipedKey, ways: Ways, total_y: i32, password: bool, now: &dyn Fn() -> Now) -> Preview {
    let lift = Lift { total_y, swiped: true, consumed: false, cancelled: false };
    match decide(key, ways, lift, password, now) {
        Outcome::Symbol => Preview::Symbol,
        Outcome::Shortcut(shortcut) => Preview::Shortcut(shortcut),
        _ => Preview::Own,
    }
}

/// A slot that changes the text or the selection: typed text, a phrase, or an [KeyCommand::edits] command.
pub fn edits(slot: &SwipeSlot) -> bool {
    match slot {
        SwipeSlot::Text { .. } => true,
        SwipeSlot::Command { command, .. } => command.edits(),
        _ => false,
    }
}

/// `guarded`: something is typed (or just was) and the key is one a stroke starts on. A swipe that would edit does
/// nothing then: a stroke drawn a moment after a pick went to 全选 or 粘贴.
pub fn guard(outcome: Outcome, guarded: bool) -> Outcome {
    match outcome {
        Outcome::Shortcut(KeyShortcut::Text { .. }) if guarded => Outcome::Swallowed,
        Outcome::Shortcut(KeyShortcut::Command(command)) if guarded && command.edits() => Outcome::Swallowed,
        outcome => outcome,
    }
}

/// [preview] as [guard] leaves it: a guarded swipe shows the key itself, and opens no menu nor 滑选.
pub fn guard_preview(preview: Preview, guarded: bool) -> Preview {
    match preview {
        Preview::Shortcut(KeyShortcut::Text { .. }) if guarded => Preview::Own,
        Preview::Shortcut(KeyShortcut::Command(command)) if guarded && command.edits() => Preview::Own,
        preview => preview,
    }
}

/// Of `ways`, those of `key` that no [guard] takes: what a stroke gives way to while guarded.
pub fn unguarded_ways(slots: &SwipeSlots, key: &str, ways: Ways) -> Ways {
    let free = |up| !edits(&slots.resolve(key, up));
    Ways { up: ways.up && free(true), down: ways.down && free(false) }
}

/// Whether `key`'s swipe down, `down` on, does a command or types a text, presets too (a/c/x/v/z/y's): with
/// 只从没有下滑命令的键起笔 no stroke starts on it. 长按首选 and an empty slot are none.
pub fn has_down_command(slots: &SwipeSlots, key: &str, down: bool) -> bool {
    down && matches!(slots.resolve(key, false), SwipeSlot::Text { .. } | SwipeSlot::Command { .. })
}
