// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The lift after a vertical swipe on a key (ime-core's `KeySwipe`): each key has an up and a down slot, 上滑 and 下滑
//! each on or off. A character key swiped a way that is off or to an empty slot types itself here (a touch that left
//! its key is no tap); both ways off, a swipe off is how a press is taken back. A function key is left as it was. Swiped
//! and back is cancelled.

use youmo_engine::phrase::{Now, TextVariables};

use crate::glide::Ways;
use crate::shortcut::{KeyCommand, KeyShortcut};
use crate::swipe_slots::{SwipeOrientation, SwipeSlot, SwipeSlots, Way};

/// A key as its swipes see it. `has_first`: its long press has a first ([SwipeSlot::First]'s).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwipedKey {
    pub char: bool,
    /// It has a left and a right swipe: a character key, not ，。 ([crate::swipe_editor::sideways]).
    pub sideways: bool,
    pub up: SwipeSlot,
    pub down: SwipeSlot,
    pub left: SwipeSlot,
    pub right: SwipeSlot,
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
        Self { char: true, sideways: true, up, down, left: SwipeSlot::Empty, right: SwipeSlot::Empty, has_first }
    }

    pub fn slot(&self, way: Way) -> &SwipeSlot {
        match way {
            Way::Up => &self.up,
            Way::Down => &self.down,
            Way::Left => &self.left,
            Way::Right => &self.right,
        }
    }

    /// The ways it is swiped by: a function key's (，。 too) never left nor right.
    pub fn ways(&self, ways: Ways) -> Ways {
        if self.sideways { ways } else { ways.upright() }
    }
}

/// The ways of `key` the user set to a text or a command, of `ways` on: swiped so, the key's own wins over 笔画筛选's
/// stroke. Presets (长按首选, the key's shortcut) and empty slots leave the stroke drawn.
pub fn own_ways(slots: &SwipeSlots, key: &str, ways: Ways) -> Ways {
    let own = |way| {
        ways.on(way)
            && slots.is_set_way(key, way)
            && matches!(slots.resolve_way(key, way), SwipeSlot::Text { .. } | SwipeSlot::Command { .. })
    };
    Ways { up: own(Way::Up), down: own(Way::Down), left: own(Way::Left), right: own(Way::Right) }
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
#[derive(Clone, Copy, Debug, Default)]
pub struct Lift {
    pub total_x: i32,
    pub total_y: i32,
    pub swiped: bool,
    /// Reached a step across at some point.
    pub swiped_x: bool,
    pub consumed: bool,
    pub cancelled: bool,
}

impl Lift {
    /// Across where `sideways` and further across than down, a tie down; then the way, None back at 0 (or never
    /// moved), and whether it ever stepped that axis.
    pub fn way(&self, sideways: bool) -> (Option<Way>, bool) {
        if sideways && self.total_x.abs() > self.total_y.abs() {
            (Some(if self.total_x < 0 { Way::Left } else { Way::Right }), true)
        } else if sideways && self.total_y == 0 && !self.swiped {
            // swiped across and back: cancelled as one up and back is
            (None, self.swiped_x)
        } else {
            let way = match self.total_y {
                0 => None,
                ..0 => Some(Way::Up),
                _ => Some(Way::Down),
            };
            (way, self.swiped)
        }
    }
}

/// In a `password` field a command reading the field is not run; a variables text that fills nothing is an empty slot.
pub fn decide(key: &SwipedKey, ways: Ways, lift: Lift, password: bool, now: &dyn Fn() -> Now) -> Outcome {
    let ways = key.ways(ways);
    // up and down off is 0.5.0's 禁用: no swipe on a function key, its tap kept as a character key's is
    let off = if key.char { ways.chars_off() } else { ways.all_off() };
    if lift.consumed || lift.cancelled || off {
        return Outcome::None;
    }
    let (slot, on) = match lift.way(ways.sideways()) {
        (Some(way), _) => (key.slot(way), ways.on(way)),
        (None, true) => return Outcome::Cancel,
        (None, false) => return Outcome::None,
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

/// What its lift would do, the finger `total_x` across and `total_y` down now.
pub fn preview(
    key: &SwipedKey,
    ways: Ways,
    (total_x, total_y): (i32, i32),
    password: bool,
    now: &dyn Fn() -> Now,
) -> Preview {
    let lift = Lift { total_x, total_y, swiped: true, swiped_x: true, ..Lift::default() };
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
    let free = |way| ways.on(way) && !edits(&slots.resolve_way(key, way));
    Ways { up: free(Way::Up), down: free(Way::Down), left: free(Way::Left), right: free(Way::Right) }
}

/// Whether `key`'s swipe down, left or right, of `ways` on, does a command or types a text, presets too
/// (a/c/x/v/z/y's): with 只从没有下滑命令的键起笔 no stroke starts on it, 横 being a swipe across. 长按首选 and an empty
/// slot are none.
pub fn has_stroke_command(slots: &SwipeSlots, key: &str, ways: Ways) -> bool {
    [Way::Down, Way::Left, Way::Right].into_iter().any(|way| {
        ways.on(way) && matches!(slots.resolve_way(key, way), SwipeSlot::Text { .. } | SwipeSlot::Command { .. })
    })
}
